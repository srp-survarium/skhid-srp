//! Every request of the client and its answer (`lobby_requests.md`).
//!
//! The client asks for almost nothing: an action is answered with its
//! `83` where the client has a handler for one, and always with the pushes
//! of what it changed (the inventory, the account and the money: the
//! client never asks for them). A refusal is `84 <op> 00 <key>` with the
//! game's own text; the client waits for the answer of an inventory or
//! shop request before it shows the result, so none of them goes
//! unanswered.
//!
//! What srp does not have is refused with the game's text for that
//! failure. Clans are `clans`, items' changes `items`, the premium shop,
//! the daily bonus, the tutorial and a nickname change `shop`.

use udp_transport::relay::Peer;
use std::time::Instant;

use session::LockExt;
use session::v026g::{quests, rules, tutorial, wire};
use survarium::v026g::lobby::requests::{ClientMessage, id};
use survarium::v026g::lobby::{self, Ranked, important};

use super::core::{Core, Greeting, Who};

/// The texts of the refusals the rules do not name themselves.
mod text {
    pub const DROP_CARD: &str = "st_cannot_use_drop_card";
    pub const RENAME: &str = "st_change_name_error";
    pub const COMMENT: &str = "st_error_during_storing_user_comment";
}

impl Core<'_> {
    /// One request of a signed-in client.
    pub(super) fn handle(&mut self, addr: Peer, message: ClientMessage, now: Instant) {
        use ClientMessage as M;
        let Some(who) = self.who(addr) else {
            return;
        };
        let who = &who;
        log::debug!("{}: {message:?}", who.name);
        // A player at the shooting range (or whose range is being prepared) is busy, as one in a
        // match: it starts nothing else (`range`).
        if self.at_range(who.session_id) && starts_something(&message) {
            log::info!("{}: {message:?} ignored: it is at the shooting range", who.name);
            return;
        }
        let unix = quests::now();
        match message {
            // The transport delivers a sign-in once; one on a signed-in
            // link is not the client's.
            M::SignIn { .. } => log::warn!("{} signed in twice on one link; ignored", who.name),
            // The echo of 0x80's flag: nothing is asked.
            M::AfterSignIn { .. } => {}

            M::Play { kit_id } => self.play(who, kit_id, now),
            M::ClanPlay { kit_id } => self.clan_play(who, kit_id),
            M::Leave { left_match, .. } => self.leave(who, left_match),

            // ---- queries ----
            M::QuerySquadMember { account_id, .. } => self.squad_member(who, account_id),
            M::QuerySkills => {
                let skills = wire::level_and_skills(&who.account.locked());
                self.send_made(addr, skills);
            }
            M::QueryReputations => {
                let reputations = wire::reputations(&who.account.locked());
                self.send_made(addr, reputations);
            }
            // A start no ranking page asks for is srp's own request, and
            // none of the ranking's.
            M::QueryRanking { start, count } if start >= lobby::RESERVED_START => {
                self.reserved_ranking(who, start, count, now);
            }
            M::QueryRanking { start, count } => self.ranking(who, start, count),
            M::QueryQuests => {
                let (list, notices) = {
                    let mut account = who.account.locked();
                    let notices = quests::refresh(&mut account, unix, &mut self.rng);
                    (wire::quests(&account, unix), notices)
                };
                self.accounts.mark_dirty(who.account_id);
                self.send(addr, list);
                self.notify(who, &notices);
            }
            M::QueryServices => {
                self.send(addr, wire::services());
            }
            M::QueryUnlockedFactions => {
                let mask = wire::unlocked_factions(&who.account.locked());
                self.send(addr, mask);
            }
            // `41 00 <match>`: the results screen again, for a player of
            // a match still kept.
            M::QueryMatchStats { match_id } => {
                let screen = self
                    .results
                    .find(match_id)
                    .and_then(|report| report.screen_for(who.account_id));
                match screen {
                    Some(screen) => {
                        // Its screen is open again: the report stays for
                        // the rows it may click (`3D`).
                        self.results.shown(who.account_id, match_id);
                        self.send_made(addr, screen);
                    }
                    // Not reached with a stock client: it asks only after a
                    // `#mstats [N]` chat line (0x225810), which srp never
                    // sends, and has nothing to show for "no such match".
                    None => log::info!(
                        "{} asked for the results of match {match_id:#x}: none kept for it",
                        who.name
                    ),
                }
            }
            // `3D 00 <REPLAY_ASK> <match>`: the History's "Watch replay"
            // (`replay`); no row of a results screen has that player.
            M::QueryPlayerDetails {
                player_id: lobby::REPLAY_ASK,
                match_id,
            } => self.replay_ask(who, match_id, now),
            // `3D 00 <GEAR_BY_PLACE> <place>`: the kits of a row of the
            // Rankings window (`gear`), any player's.
            M::QueryPlayerDetails {
                player_id: lobby::GEAR_BY_PLACE,
                match_id: place,
            } => self.ranked_gear(who, place),
            // `3D 00 <GEAR_BY_ACCOUNT> <account>`: the kits of a member of a
            // room the list shows (`rooms`); nobody else's.
            M::QueryPlayerDetails {
                player_id: lobby::GEAR_BY_ACCOUNT,
                match_id: account_id,
            } => self.listed_member_gear(who, account_id),
            // `3D 00 <GEAR_IN_ROOM> <place + 20 × check>`: the kits of a
            // member of the asker's room (`rooms`).
            M::QueryPlayerDetails {
                player_id: lobby::GEAR_IN_ROOM,
                match_id,
            } => self.room_member_gear(who, match_id),
            // `3D 00 <player> <match>`: the kits of a row of that screen,
            // for a player of the match.
            M::QueryPlayerDetails {
                player_id,
                match_id,
            } => {
                let report = self
                    .results
                    .find(match_id)
                    .filter(|report| report.player(who.account_id).is_some());
                let details = report.and_then(|report| {
                    let player = report.player_of_row(player_id)?;
                    Some((report.player_details(player_id)?, player.account_id, player.body.clone()))
                });
                match details {
                    Some((details, account_id, body)) => {
                        // The weapons' names of its kits of the match, as
                        // its account has them now (`item_names`), first.
                        let names = self
                            .accounts
                            .get(account_id)
                            .map(|account| super::item_names::viewed(&body, &account.locked().item_names))
                            .unwrap_or_default();
                        self.send_viewed_names(who, &names);
                        // Its skills as they are now, before its kits as the
                        // match left them (`gear::send_skills_of`); none for
                        // a bot (no account).
                        if account_id != 0 {
                            self.send_skills_of(who, account_id);
                        }
                        self.send_made(addr, details);
                    }
                    // Not from an open results screen: the report of a
                    // screen a client may have open is kept
                    // (`Results`, `SHOWN_FOR_SECONDS`), and the client has
                    // no "nothing to show" answer (0x93 is always a
                    // player's kits, 0x271A30).
                    None => log::info!(
                        "{} asked for player {player_id} of match {match_id:#x}: not kept",
                        who.name
                    ),
                }
            }
            // `42 00 <u32>`: not answered, on purpose (`results.md` §5.3).
            // The client's one sender of it (0x270000) is called only from
            // `lobby_menu::on_additional_drop_arrived` (0x2259D9), which
            // runs only for a chat line `[value][type]` of the statistics
            // service on channel 4 (0x26B7F4..0x26B84B). srp never sends
            // that line: its drops come in the results (`97`), the drop
            // card's answer (`98`) and the daily bonus (`99`). The sender
            // keeps nothing and nothing waits for an answer [PROVEN]; what
            // the original server answered is not in the client [`98` is
            // LIKELY: the one other message that carries a drop].
            M::QueryDrop { drop_id } => {
                log::info!(
                    "{} asked for drop {drop_id}, which srp never announced: not answered",
                    who.name
                );
            }
            // `43 00`: the daily bonus (`shop`).
            M::QueryDailyBonus => self.daily_bonus(who),
            // No video: the link stays hidden.
            M::QueryVideoLink { language } => {
                if let Some(player) = self.player_mut(addr) {
                    player.language = Some(language);
                }
                self.send(addr, lobby::video_link(false, ""));
            }

            // ---- the inventory (0x46) ----
            M::MoveItems { kit_id, moves } => {
                let moved = rules::move_items(&mut who.account.locked(), kit_id, &moves, unix);
                if let Err(error) = moved {
                    log::info!(
                        "{}: move refused: {error}; kit {kit_id}, asked: {}",
                        who.name,
                        moves
                            .iter()
                            .map(|m| format!(
                                "item {} (dict {}) slot {} -> {}, {} of {}",
                                m.item_id,
                                m.dict_id,
                                m.source_slot,
                                m.target_slot,
                                m.count,
                                m.count_in_inventory
                            ))
                            .collect::<Vec<_>>()
                            .join("; ")
                    );
                    self.deny(addr, id::INVENTORY, error.text_key());
                }
                // The client has no confirmation for a move: the inventory
                // and the account are it; after a refusal they put its
                // window right again.
                self.push_account(who);
                self.squads_dirty = true;
            }
            // Cosmetics, modifications and upgrades: `items`. The fields'
            // meanings are the client's (`lobby_requests.md`): `a0` the
            // item, `a1` the cosmetic, `a2` its slot.
            M::AttachUpgrade { a0, a1, a2, .. } => self.attach_upgrade(who, a0, a1, a2),
            M::DetachUpgrade {
                upgrade_item_id,
                host_item_id,
                ..
            } => self.detach_upgrade(who, host_item_id, upgrade_item_id),
            M::MatchReticle { seed, mark } => self.share_reticle(who, seed, mark),
            M::ApplyDecal {
                item_id, a, value, ..
            } => self.place_upgrade(who, item_id, a, value),
            M::UseDropCard { a0, a1 } => self.use_drop_card(who, a0, a1),
            M::OpenReroll { item_id } => self.open_reroll(who, item_id),
            M::RerollModifier {
                item_id,
                modification_id,
            } => self.reroll_modifier(who, item_id, modification_id),
            // The "new modification" is the place of the choice among the
            // three offered.
            M::ChooseModifier {
                item_id,
                old_modification_id,
                new_modification_id,
            } => self.choose_modifier(who, item_id, old_modification_id, new_modification_id),
            // The item and its donor.
            M::Craft { a0, a1 } => self.craft(who, a0, a1),
            M::SwitchForm { item_id } => self.switch_form(who, item_id),
            M::RenameItem { item_id, name } => self.rename_item(who, item_id, &name),
            M::RenameLoadout { loadout, name } => self.rename_loadout(who, loadout, &name),
            // No client runs the tutorial (`session::v026g::tutorial`): its
            // steps are not answered.
            M::TutorialWeaponChosen | M::TutorialStep { .. } | M::SkipTutorial => {
                log::info!("{}: a tutorial step, but there is no tutorial", who.name);
            }

            // ---- the shop (0x47) ----
            M::Buy {
                dict_id,
                count,
                faction,
                target_slot,
                kit_id,
            } => {
                // A premium item is sold one by one (`shop`).
                if session::v026g::premium::sells(dict_id) {
                    self.buy_premium_item(who, dict_id, count, target_slot, kit_id);
                    return;
                }
                let bought = rules::buy(
                    &mut who.account.locked(),
                    dict_id,
                    count,
                    faction,
                    target_slot,
                    kit_id,
                    unix,
                );
                match bought {
                    Ok(bought) => {
                        self.send_made(addr, lobby::permitted_bought(&bought));
                        self.push_account(who);
                    }
                    Err(error) => {
                        self.refuse_purchase(who, &error, error.text_key(), target_slot);
                    }
                }
            }
            M::Sell { item_id, amount } => {
                let (sold, silver) = {
                    let mut account = who.account.locked();
                    let sold = rules::sell(&mut account, item_id, amount);
                    (sold, account.generic_money)
                };
                match sold {
                    Ok(sold) => {
                        log::info!(
                            "{} (account {}) sold {} of dict {} (item {}) for {} silver; now {} \
                             silver",
                            who.name,
                            who.account_id,
                            sold.amount,
                            sold.dict_id,
                            sold.item_id,
                            sold.money,
                            silver
                        );
                        self.send(addr, lobby::permitted_sold(sold.item_id, sold.amount));
                        self.push_account(who);
                        self.squads_dirty = true;
                    }
                    Err(error) => {
                        log::info!("{}: sale refused: {error}", who.name);
                        self.deny(addr, id::SHOP, error.text_key());
                    }
                }
            }
            // The premium shop's bundles (`shop`).
            M::BuyOffer { offer_id } => self.buy_offer(who, offer_id),

            // ---- skills (0x48): the client has no `83 48`; 0x8C is the
            // answer, and the kits carry the skills' modifiers ----
            M::SetSkills { skills, set } => {
                let set = rules::set_skills(&mut who.account.locked(), &skills, &set);
                self.skills_answer(who, set.map(drop));
            }
            M::ResetSkills { branch } => {
                let reset = rules::reset_skills(&mut who.account.locked(), branch);
                self.skills_answer(who, reset.map(drop));
            }

            // ---- kits and the account (0x49) ----
            M::RenameKit { kit_id, name } => {
                let renamed = rules::rename_kit(&mut who.account.locked(), kit_id, &name);
                if renamed.is_err() {
                    self.deny(addr, id::PROFILE, text::RENAME);
                }
                self.push_account(who);
            }
            M::SetActiveKit { kit_id } => {
                let set = rules::set_active_kit(&mut who.account.locked(), kit_id, unix);
                match set {
                    Ok(()) => {
                        self.accounts.mark_dirty(who.account_id);
                        self.send(addr, lobby::permitted_active_kit(kit_id));
                        // The squad mates see the kit played.
                        self.squads_dirty = true;
                    }
                    Err(error) => {
                        self.deny(addr, id::PROFILE, error.text_key());
                        // The kit the account plays, as it is.
                        self.push_account(who);
                    }
                }
            }
            M::CheckNickname { nickname } => {
                let refusal = self.nickname_refusal(&nickname, who.account_id);
                self.send(addr, lobby::permitted_nickname_check(&nickname, refusal));
            }
            M::ChangeNickname { nickname } => self.change_nickname(who, &nickname),
            M::CommentAboutUser { nickname, comment } => {
                self.comment_about_user(who, &nickname, comment, unix);
            }
            M::SetChatMute { nickname, mode } => self.set_chat_mute(who, &nickname, mode, now),
            M::HideVideoLink => {}
            M::Clan(request) => self.clan_request(who, &request, now),

            // ---- squads (0x4A) ----
            M::DisbandSquad
            | M::AddSquadMember { .. }
            | M::DropSquadMember { .. }
            | M::LeaveSquad => self.squad_action(who, &message),

            // ---- quests and the tutorial (0x4B) ----
            M::ChooseQuestFaction { faction } => {
                let chosen = {
                    let mut account = who.account.locked();
                    quests::choose_faction(&mut account, faction).map(|()| {
                        let notices = quests::refresh(&mut account, unix, &mut self.rng);
                        (wire::reputations(&account), notices)
                    })
                };
                match chosen {
                    Ok((reputations, notices)) => {
                        self.accounts.mark_dirty(who.account_id);
                        // The faction byte travels in 0x8E; then `83 4B`
                        // makes the client ask for its quests and services.
                        self.send_made(addr, reputations);
                        self.send(addr, lobby::permitted_quest_faction());
                        self.notify(who, &notices);
                    }
                    // The client shows nothing for a denied 0x4B.
                    Err(error) => {
                        log::info!("{}: faction {faction} refused: {error}", who.name);
                        self.deny(addr, id::QUEST, error.text_key());
                    }
                }
            }

            // ---- chat, friends (0x4C..=0x50) ----
            M::ChatText {
                receiver,
                channel,
                body,
                ..
            } => self.chat(who, &receiver, channel, &body, now),
            // A clan or clan-team invite the server permitted (`clans`).
            M::Important {
                target_name,
                kind: kind @ (important::CLAN_INVITE | important::CLAN_TEAM_INVITE),
                ..
            } => self.clan_important(who, &target_name, kind),
            M::Important {
                target_name,
                kind,
                text,
                ..
            } => self.important(who, &target_name, kind, &text, now),
            M::Friendship(action) => self.friendship(who, &action, now),
            M::RoomCreate(create) => self.room_create_text(who, create, now),
            M::RangeAsk(ask) => self.range_ask(who, ask, now),
            M::Subscribe {
                channel_ids,
                language,
            } => {
                let Some(player) = self.player_mut(addr) else {
                    return;
                };
                player.channel_ids = channel_ids;
                player.language = Some(language);
                // A game's first subscription follows its sign-in: it shows
                // the general chat, and its language is known.
                if std::mem::replace(&mut player.greeting, Greeting::Given) == Greeting::Owed {
                    self.game_night_greeting(addr, Some(language), now, unix);
                }
            }
            M::ImportantRead { message_id, answer } => self.important_read(who, message_id, answer),
        }
    }

    pub(super) fn refuse_comment(&mut self, addr: Peer) {
        self.deny(addr, id::PROFILE, text::COMMENT);
    }

    fn comment_about_user(
        &mut self,
        who: &Who,
        nickname: &str,
        comment: survarium::v026g::lobby::requests::PlayerComment,
        at: u64,
    ) {
        // Resolve the displayed nickname, including offline players; the
        // authenticated session supplies the sender. Self-comments are excluded.
        let target = self
            .account_named(nickname, who.account_id)
            .and_then(|id| self.name_of(id).map(|name| (id, name)));
        let Some((target_id, target_name)) = target else {
            self.deny(who.addr, id::PROFILE, "st_player_not_found");
            return;
        };
        let record = session::v026g::comments::StoredComment {
            at,
            sender_id: who.account_id,
            sender_name: who.name.clone(),
            target_id,
            target_name,
            comment,
        };
        match self.accounts.save_player_comment(&record) {
            Ok(()) => {
                self.send(who.addr, lobby::permitted_player_comment());
            }
            Err(error) => {
                log::warn!("{}: player comment was not stored: {error}", who.name);
                self.refuse_comment(who.addr);
            }
        }
    }

    /// The answer to a skills request: a refusal's text, then the skills as
    /// they are, and once changed the account, whose kits carry the skills'
    /// modifiers (and the money a reset cost).
    fn skills_answer(&mut self, who: &Who, result: Result<(), rules::ActionError>) {
        let changed = result.is_ok();
        if let Err(error) = result {
            log::info!("{}: skills refused: {error}", who.name);
            self.deny(who.addr, id::SKILLS, error.text_key());
        }
        let skills = wire::level_and_skills(&who.account.locked());
        self.send_made(who.addr, skills);
        if changed {
            self.push_account(who);
            self.squads_dirty = true;
        }
    }

    /// `46 03 <a> <b>`: a drop card used from the results screen's stash
    /// map: `98` with what it gave, then the inventory, the account and the
    /// money (a used-up card and silver are not in `98`). `a` is
    /// the match and `b` the card's item id [PROVEN: the screen calls
    /// `use_drop_card(match id, voucher id)`, and 0x288D00 writes the two
    /// in that order; `results.md` §3]. One card for each player of a
    /// kept match, and only of a match it played in (`rewards::Results::
    /// use_drop_card`, `drop_cards.md`); anything else is the game's
    /// refusal and changes nothing. The other order is still tried after.
    fn use_drop_card(&mut self, who: &Who, a: u32, b: u32) {
        let mut refused = None;
        let used = {
            let mut account = who.account.locked();
            [(b, a), (a, b)].into_iter().find_map(|(card, match_id)| {
                match self.results.use_drop_card(
                    match_id,
                    who.account_id,
                    &mut account,
                    card,
                    &mut self.rng,
                ) {
                    Ok((level, used)) => Some((match_id, card, level, used)),
                    Err(why) => {
                        // The proven order's reason is the one told.
                        refused.get_or_insert(why);
                        None
                    }
                }
            })
        };
        match used {
            Some((match_id, card, level, Ok(used))) => {
                log::info!(
                    "{} (account {}) used drop card {card} on match {match_id:#x} (level \
                     {level}): {} x dict {} (item {}, rarity {}); {} cards left",
                    who.name,
                    who.account_id,
                    used.dropped.count,
                    used.dropped.dict_id,
                    used.dropped.item_id,
                    used.dropped.rarity,
                    used.cards_left
                );
                self.send(who.addr, used.message);
                self.push_account(who);
            }
            Some((match_id, card, level, Err(error))) => {
                // The card is spent and the item given: the pushes say so.
                log::error!(
                    "{} (account {}) used drop card {card} on match {match_id:#x} (level \
                     {level}); its drop could not be sent: {error}",
                    who.name,
                    who.account_id
                );
                self.push_account(who);
            }
            None => {
                log::info!(
                    "{} (account {}): drop card refused for {a:#x} / {b} ({})",
                    who.name,
                    who.account_id,
                    refused.map_or_else(String::new, |why| why.to_string())
                );
                self.deny(who.addr, id::INVENTORY, text::DROP_CARD);
            }
        }
    }

    /// `3B 00 <start> <count>`: the rows of the Players page (the stock
    /// ranking page) it asks for, each with its favourite weapon
    /// (`GameAccounts::ranking`). The page opens with `start` 0: the count and the account's own row were
    /// sent at sign-in, and players who signed up or moved since have
    /// changed them.
    fn ranking(&mut self, who: &Who, start: u32, count: u8) {
        // With no account locked: the ranking locks each in turn.
        let ranking = self.accounts.ranking(quests::now());
        let from = (start as usize).min(ranking.len());
        let to = (from + usize::from(count)).min(ranking.len());
        if start == 0 {
            self.send(who.addr, lobby::base_info(ranking.len() as u32, &who.name));
            // The client hands the count to the page only in its `9D`
            // handler (0x274D72..0x274D8E, the one caller of 0x227700), and
            // the page shows no row past the count it has: a player who
            // came after this one signed in pushed its last rows out. `9D`
            // with `show` off stores the same flags and runs no tutorial
            // (0x27136E).
            let recount = tutorial::message(false);
            self.send(who.addr, recount);
            if let Some(player) = self.player_mut(who.addr) {
                player.ranked_sent = ranking.len() as u32;
            }
            if let Some(place) = ranking.iter().position(|row| row.account_id == who.account_id) {
                let own = wire::OwnRow {
                    place: place as u32 + 1,
                    favourite: ranking[place].favourite,
                };
                self.send(who.addr, wire::player_row(own));
                // The own place under the list: a right-click on it is the
                // asker, however the ranking moves.
                self.ranked_shown(who, place as u32, vec![who.account_id]);
            }
        }
        let rows: Vec<Ranked> = ranking[from..to]
            .iter()
            .map(|row| Ranked {
                name: row.name.clone(),
                favourite: row.favourite,
            })
            .collect();
        // Who each row of the page is: a right-click on it asks for that
        // account's kits by its place (`gear`), whatever moved since.
        let shown = ranking[from..to].iter().map(|row| row.account_id).collect();
        self.ranked_shown(who, from as u32, shown);
        self.send_made(who.addr, lobby::ranking_list(from as u32, &rows));
    }

    /// `3B 00 <start> <count>` with a start of [`lobby::RESERVED_START`] or
    /// more: srp's own requests, which only its changed lobby movie makes
    /// (the stock ranking page asks for no index past the count of ranked
    /// players). [`lobby::PVB_STATUS_START`] and
    /// a start from [`lobby::PVB_CHOOSE_BASE`] to
    /// [`lobby::PVB_CHOOSE_LAST`] with the status and the choice of a
    /// match against bots (`pvb`), a rooms' start (`lobby::rooms::ROOMS_FIRST`
    /// to `ROOMS_LAST`) with a room request (`rooms`),
    /// [`lobby::REPLAY_START`] with the asker's
    /// own "Watch replay" answer (`replay`), a presets start
    /// (`lobby::presets::PRESETS_FIRST` to `PRESETS_LAST`) with the kit
    /// presets (`presets`), a lobby pick (`lobby::lobby_pick::LOBBY_PICK_BASE`
    /// and its id: kept, shown back in `0xA1`), the shop's "Hide owned" box
    /// (`lobby::shop_filter::SHOP_FILTER_FIRST` and the next two: `shop`),
    /// a faces start (`lobby::faces::FACES_FIRST` to `FACES_LAST`) with the
    /// face (`faces`), and the action mark with its acknowledgement;
    /// any other gets no answer.
    /// Nothing of the ranking is read, sent or kept for them.
    fn reserved_ranking(&mut self, who: &Who, start: u32, count: u8, now: Instant) {
        // Every request the client sent before the mark is handled by now,
        // its pushes or refusal queued first (`lobby-prediction.md`).
        if start == lobby::REROLL_PREVIEW {
            if let Some(player) = self.player_mut(who.addr) {
                player.item_rolls.get_or_insert_with(Default::default);
            }
            self.sync_item_rolls(who, None);
            return;
        }
        if start == lobby::ACTION_MARK_START {
            self.send_made(who.addr, lobby::action_answer(lobby::ActionAnswer::Done));
            return;
        }
        // The movie, started anew, asks for the items' and loadouts' names.
        if start == lobby::item_names::OWN_NAMES {
            self.reset_names(who);
            return;
        }
        if let Some(pick) = lobby::lobby_pick::LobbyPick::of_start(start) {
            self.lobby_pick(who, pick);
            return;
        }
        if let Some(request) = lobby::shop_filter::shop_filter_request(start) {
            self.shop_filter(who, request);
            return;
        }
        if let Some(request) = lobby::presets::preset_request(start) {
            self.preset_request(who, request);
            return;
        }
        if let Some(request) =
            lobby::faces::face_request(start, survarium::v026g::faces::Faces::shared())
        {
            self.face_request(who, request);
            return;
        }
        if let Some(request) = lobby::rooms::room_request(start, count) {
            self.room_request(who, request, now);
            return;
        }
        if start == lobby::PVB_STATUS_START {
            self.pvb_status(who, count, now);
            return;
        }
        if (lobby::PVB_CHOOSE_BASE..=lobby::PVB_CHOOSE_LAST).contains(&start) {
            self.pvb_choose(who, start, now);
            return;
        }
        if start == lobby::REPLAY_START {
            self.replay_poll(who, now);
            return;
        }
        if start == lobby::range::RANGE_START {
            self.range_poll(who, now);
            return;
        }
        log::debug!(
            "{} asked for the reserved ranking start {start}: not answered",
            who.name
        );
    }
}

/// Whether a request starts a match, a wait, a room or a squad: what a player at the shooting
/// range may not do, as a player in a match cannot (`range`). A room's own requests and a choice
/// against bots refuse such a player by their rules (`rooms::room_fit_of`, `pvb::pvb_fit`).
fn starts_something(message: &ClientMessage) -> bool {
    matches!(
        message,
        ClientMessage::Play { .. }
            | ClientMessage::ClanPlay { .. }
            | ClientMessage::RoomCreate(_)
            | ClientMessage::AddSquadMember { .. }
            | ClientMessage::Important {
                kind: important::SQUAD_INVITE | important::SQUAD_INVITE_ACCEPTED,
                ..
            }
    )
}
