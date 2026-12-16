//! The requests about one item (`lobby_requests.md`): its cosmetics
//! (`46 01`, `02`, `05`), changing a modification (`46 06`..`08`),
//! upgrading it with a donor (`46 09`). The rules
//! are `session::v026g::items_rules`; here is what the client is sent for
//! each, and what it needs to get out of the state its window is in:
//!
//! | request | done | refused |
//! |---|---|---|
//! | `46 01` attach | `83 46 01`, then the inventory and the account; on a weapon the inventory and the account alone | `84 46` `st_cannot_upgrade_item`, then the inventory and the account (the window showed the cosmetic in its slot already) |
//! | `46 02` detach | `83 46 02`, then the same (also for a cosmetic that is gone: sold, Flash's `on_item_sold` asks after the sale); on a weapon the inventory and the account alone | the same |
//! | `46 05` place a decal | nothing: the client wrote the value itself and has no handler for an answer; on a weapon the inventory and the account (patch 47: the lobby builds the weapon again with it); a scope item's reticle (host = upgrade = the scope item) the reticles (`A9`), the inventory and the account | `84 46`, then the same |
//! | `46 06` window opened | `83 46 06`, and `83 46 07` again for a change not chosen yet | `84 46` `st_cannot_select_rerolled_modification` |
//! | `46 07` reroll | `83 46 07` and the money | `84 46`, then `83 46 06`: the window is locked until it is filled again |
//! | `46 08` choose | `83 46 08` (the client changes its copies itself; keeping the old one: the old one into itself) | `84 46`, then `83 46 06` (and `07`) |
//! | `46 09` craft | `83 46 09`, then the inventory, the account and the money | `83 46 09 FE`: the window waits for a result, and shows `st_cannot_craft_item` for this one |
//!
//! There is no repair (the owner, 2026-11-08): `47 03` is not read
//! (`core`'s unreadable request, `84 47 st_cannot_buy_item`).
//!
//! A weapon's upgrades are the weapon kit's (`items_rules`,
//! `survarium::v026g::weapon_kit`): up to six, sent packed into three
//! records. The client's own copy of an attach or a detach (`83 46 01`,
//! `83 46 02`) would write a record of a logical slot into its item, a
//! fourth beside the decals and the kit (the client's fatal assert), or
//! take the kit off for its own; so a weapon's change is answered with the
//! inventory and the account alone, which the client takes as they are
//! (patch 48's preview waits for the account).

use session::LockExt;
use session::v026g::items_rules::{self, Detached, ItemError, Placed, RerollWindow};
use session::v026g::wire;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::modifications::{Modifications, item_mods};
use survarium::v026g::lobby::requests::id;
use survarium::v026g::lobby::{self, Crafted};

use super::core::{Core, Who};

impl Core<'_> {
    /// Cosmetics travel on the ordered lobby link. Both teams can take a
    /// drop. Only a seated session can publish, and only with its own place.
    pub(super) fn share_reticle(&mut self, who: &Who, seed: u32, mark: lobby::reticles::Mark) {
        let Some(id) = self.player(who.addr).and_then(|p| p.in_match) else { return };
        let Some(game) = self.matches.get_mut(&id) else { return };
        if seed != (game.ticket.match_id | 0x8000_0000) {
            return;
        }
        let Some(place) = game.seats.iter().position(|&(session, _)| session == who.session_id) else { return };
        let Some(shared) = lobby::reticles::Shared::checked(place, mark) else { return };
        // A late join needs the installed copy in each slot and the
        // latest drop, even after its holder has respawned.
        use lobby::reticles::Location;
        if mark.location == Location::Dropped {
            game.reticles.retain(|old| {
                old.place != shared.place || old.mark.location != Location::Dropped || old.mark.copy == mark.copy
            });
        }
        let same = |old: &&mut lobby::reticles::Shared| {
            old.place == shared.place && old.mark.location == mark.location
                && old.mark.copy.slot == mark.copy.slot && old.mark.sight == mark.sight
        };
        if let Some(old) = game.reticles.iter_mut().find(same) {
            if *old == shared {
                return;
            }
            *old = shared;
        } else {
            game.reticles.push(shared);
        }
        let message = shared.message(seed);
        for addr in self.players() {
            if addr != who.addr && self.player(addr).is_some_and(|p| p.in_match == Some(id)) {
                self.send(addr, message.clone());
            }
        }
    }

    fn refuse_item(&mut self, who: &Who, op: u8, what: &str, error: ItemError) {
        log::info!("{}: {what} refused: {error}", who.name);
        self.deny(who.addr, op, error.text_key());
    }

    /// The account's kits or what they wear changed in a way its squad
    /// mates see.
    fn item_changed(&mut self, who: &Who) {
        self.push_account(who);
        self.squads_dirty = true;
    }

    /// `host` is a weapon of the account: its upgrades are the weapon
    /// kit's, answered with the inventory and the account alone.
    fn is_weapon(&self, who: &Who, host: u32) -> bool {
        who.account
            .locked()
            .item(host)
            .is_some_and(|item| items_rules::is_weapon(item.dict_id))
    }

    // ------------------------------------------------------- cosmetics

    /// The queued loadout must keep its model and reload cycle.
    fn busy_body_fit(&self, who: &Who, host: u32, upgrade: u32) -> bool {
        if !self.player(who.addr).is_some_and(|p| p.queued_since.is_some()
            || p.in_match.is_some_and(|id| self.matches.contains_key(&id))) {
            return false;
        }
        let account = who.account.locked();
        let (Some(item), Some(part)) = (account.item(host), account.item(upgrade)) else { return false };
        Dictionary::shared().body_fit(item.dict_id, part.dict_id).is_some()
            && account.kits.iter().any(|kit| kit.slot_of(host).is_some())
    }

    /// `46 01 <kit> <host> <upgrade> <slot> <u64 0>`.
    pub(super) fn attach_upgrade(&mut self, who: &Who, host: u32, upgrade: u32, slot: u8) {
        if self.busy_body_fit(who, host, upgrade) {
            self.item_changed(who);
            return;
        }
        let attached =
            items_rules::attach_upgrade(&mut who.account.locked(), host, upgrade, slot);
        let weapon = self.is_weapon(who, host);
        match attached {
            Ok(_) if weapon => None,
            Ok(attached) => self.send(
                who.addr,
                lobby::permitted_upgrade_attached(
                    attached.host_item_id,
                    attached.upgrade_item_id,
                    attached.slot,
                    attached.value,
                    attached.detach_first,
                ),
            ),
            Err(error) => {
                self.refuse_item(who, id::INVENTORY, "an upgrade", error);
                None
            }
        };
        self.item_changed(who);
    }

    /// `46 02 <kit> <upgrade> <host>` (the host is patch 30's).
    pub(super) fn detach_upgrade(&mut self, who: &Who, host: u32, upgrade: u32) {
        let weapon = self.is_weapon(who, host);
        if self.busy_body_fit(who, host, upgrade) {
            self.item_changed(who);
            return;
        }
        let detached = items_rules::detach_upgrade(&mut who.account.locked(), host, upgrade);
        match detached {
            Ok(_) if weapon => {}
            // Gone: Flash's on_item_sold, after the sale's answer (the
            // cosmetic came off every item with it). It is off: a refusal
            // would show the player an error for the sale.
            Ok(Detached::Off | Detached::Gone) => {
                self.send(who.addr, lobby::permitted_upgrade_detached(upgrade, host));
            }
            Err(error) => self.refuse_item(who, id::INVENTORY, "taking an upgrade off", error),
        }
        self.item_changed(who);
    }

    /// `46 05 <kit> <host> <upgrade> <u64>`: the decal editor's value. The
    /// client has written it into its own copy and reads no answer. A
    /// weapon's: the account too, which builds the weapon of the lobby's
    /// view again with the decal's new place (patch 47; the stock editor
    /// baked an armour's itself). A scope item's reticle (host and upgrade
    /// the scope item, `session::v026g::reticles`): the account, whose `A9`
    /// the movie's steppers redraw from; nobody else sees it.
    pub(super) fn place_upgrade(&mut self, who: &Who, host: u32, upgrade: u32, value: u64) {
        // An item can only be its own upgrade for a reticle. Lobby edits
        // persist. Ignore an older client's in-match presses before they
        // can replace the copy's saved choice.
        if host == upgrade && self.player(who.addr).is_some_and(|p| p.in_match.is_some()) {
            return;
        }
        let placed = items_rules::place_upgrade(&mut who.account.locked(), host, upgrade, value);
        match placed {
            Ok(Placed::Upgrade { weapon: true }) => self.item_changed(who),
            Ok(Placed::Reticle) => self.push_account(who),
            Ok(Placed::Upgrade { weapon: false }) => {
                self.accounts.mark_dirty(who.account_id);
                self.squads_dirty = true;
            }
            Err(error) => {
                self.refuse_item(who, id::INVENTORY, "a decal's place", error);
                // The client's copy, as it is here.
                self.push_account(who);
            }
        }
    }

    // ---------------------------------------------------------- reroll

    pub(super) fn sync_item_rolls(&mut self, who: &Who, selected: Option<u32>) {
        let Some(known) = self.player_mut(who.addr).and_then(|p| p.item_rolls.as_mut()) else {
            return;
        };
        let account = who.account.locked();
        let mut current = std::collections::BTreeMap::new();
        let mut rows = Vec::new();
        for item in &account.inventory {
            if selected.is_some_and(|id| id != item.item_id)
                || !item_mods(item.dict_id).is_some_and(|params| params.modifications != 0)
            {
                continue;
            }
            let cost = Modifications::shared().reroll.price(items_rules::item_level(item.dict_id));
            let cursor = (item.roll_seed, cost, item.reroll.offer.is_some());
            if selected.is_some() || known.get(&item.item_id) != Some(&cursor) {
                rows.push((item.item_id, cursor.0, cursor.1, cursor.2));
            }
            current.insert(item.item_id, cursor);
        }
        if selected.is_some() {
            known.append(&mut current);
        } else {
            *known = current;
        }
        drop(account);
        for page in rows.chunks(24) {
            self.send_made(who.addr, lobby::item_rolls(page, selected.is_some()));
        }
    }

    /// `83 46 06`, and `83 46 07` for a change that waits for its choice.
    fn send_reroll_window(&mut self, who: &Who, window: &RerollWindow) {
        self.sync_item_rolls(who, Some(window.item_id));
        self.send(
            who.addr,
            lobby::permitted_reroll_window(
                window.item_id,
                window.cost,
                // Nothing is paid in gold.
                0,
                window.changed,
            ),
        );
        if let Some(choices) = window.offer {
            let wait = window.changed.map_or(0, |(_, seconds)| seconds);
            self.send(
                who.addr,
                lobby::permitted_reroll_result(window.item_id, choices, wait),
            );
        }
    }

    /// The window as it is, after a refusal: the client's is locked until
    /// it is filled again.
    fn refill_reroll_window(&mut self, who: &Who, item_id: u32) {
        let window = items_rules::reroll_window(&who.account.locked(), item_id);
        if let Ok(window) = window {
            self.send_reroll_window(who, &window);
        }
    }

    /// `46 06 <item>`.
    pub(super) fn open_reroll(&mut self, who: &Who, item_id: u32) {
        let window = items_rules::reroll_window(&who.account.locked(), item_id);
        match window {
            Ok(window) => self.send_reroll_window(who, &window),
            Err(error) => self.refuse_item(
                who,
                id::INVENTORY,
                &format!("a reroll window for item {item_id}"),
                error,
            ),
        }
    }

    /// `46 07 <item> <modification>`.
    pub(super) fn reroll_modifier(&mut self, who: &Who, item_id: u32, modification: u32) {
        let rolled = {
            let mut account = who.account.locked();
            items_rules::reroll(
                &mut account,
                item_id,
                modification,
            )
            .map(|rolled| (rolled, wire::money(&account)))
        };
        match rolled {
            Ok((rolled, money)) => {
                if rolled.again {
                    log::info!(
                        "{} asks to change modification {modification} of item {item_id}: \
                         the pending offer for {} is shown again, nothing charged",
                        who.name,
                        rolled.replaced
                    );
                } else {
                    log::info!(
                        "{} changes modification {modification} of item {item_id} for {} silver",
                        who.name,
                        rolled.paid
                    );
                }
                self.accounts.mark_dirty(who.account_id);
                self.sync_item_rolls(who, Some(item_id));
                self.send(
                    who.addr,
                    lobby::permitted_reroll_result(item_id, rolled.choices, rolled.reroll_seconds),
                );
                self.send(who.addr, money);
                if let Some(player) = self.player_mut(who.addr) {
                    let account = who.account.locked();
                    player.money_sent = account.generic_money;
                }
            }
            Err(error) => {
                self.refuse_item(
                    who,
                    id::INVENTORY,
                    &format!("a reroll of item {item_id}"),
                    error,
                );
                self.refill_reroll_window(who, item_id);
            }
        }
    }

    /// `46 08 <item> <old modification> <choice>`. Keeping the old one
    /// is answered as a change of it into itself: the client's copies stay
    /// as they are and the window shows the change over.
    pub(super) fn choose_modifier(&mut self, who: &Who, item_id: u32, old: u32, choice: u32) {
        let chosen = items_rules::choose_modifier(
            &mut who.account.locked(),
            item_id,
            old,
            choice,
        );
        match chosen {
            Ok(chosen) => {
                self.accounts.mark_dirty(who.account_id);
                if chosen.new_modification == chosen.old_modification {
                    log::info!("{} keeps modification {old} of item {item_id}", who.name);
                } else {
                    self.squads_dirty = true;
                }
                let window = chosen.window;
                self.sync_item_rolls(who, Some(window.item_id));
                let (changed, wait) = window.changed.unwrap_or((chosen.new_modification, 0));
                debug_assert_eq!(changed, chosen.new_modification);
                self.send(
                    who.addr,
                    lobby::permitted_modifier_chosen(
                        item_id,
                        chosen.old_modification,
                        chosen.new_modification,
                        [window.cost, 0, wait],
                    ),
                );
                // The client changes its copies of the item, but shows a kit's ammo bags, pockets
                // and weight again only with the account (`on_profile_changed` 0x222330): a
                // worn item's change is sent with it, as a move is.
                let worn = who
                    .account
                    .locked()
                    .kits
                    .iter()
                    .any(|kit| kit.slot_of(item_id).is_some());
                if worn && chosen.new_modification != chosen.old_modification {
                    self.item_changed(who);
                }
            }
            Err(error) => {
                self.refuse_item(who, id::INVENTORY, "a modification's choice", error);
                self.refill_reroll_window(who, item_id);
            }
        }
    }

    // ----------------------------------------------------------- craft

    /// `46 0B <item>`: the item switched to its other form; the account
    /// answers it, as after a move. Not for a worn item while the account
    /// waits for or plays a match (`visor-switch.md`: the lobby only).
    pub(super) fn switch_form(&mut self, who: &Who, item_id: u32) {
        let busy = self.player(who.addr).is_some_and(|player| {
            player.queued_since.is_some()
                || player.in_match.is_some_and(|id| self.matches.contains_key(&id))
        });
        let switched = items_rules::switch_form(
            &mut who.account.locked(),
            Dictionary::shared(),
            item_id,
            busy,
        );
        match switched {
            Ok(form) => log::info!("{} switched item {item_id} to dict {form}", who.name),
            Err(why) => log::info!("{}: a switch of item {item_id} refused: {why}", who.name),
        }
        self.item_changed(who);
    }

    /// `46 09 <item> <donor>`.
    pub(super) fn craft(&mut self, who: &Who, item_id: u32, donor: u32) {
        let queued = self
            .player(who.addr)
            .is_some_and(|player| player.queued_since.is_some());
        let crafted = items_rules::craft(
            &mut who.account.locked(),
            item_id,
            donor,
            queued,
        );
        match crafted {
            Ok(crafted) => {
                log::info!("{} upgraded item {item_id} with {donor}: {crafted:?}", who.name);
                self.sync_item_rolls(who, Some(item_id));
                self.send(who.addr, lobby::permitted_crafted(item_id, crafted));
                self.item_changed(who);
            }
            Err(why) => {
                self.sync_item_rolls(who, Some(item_id));
                log::info!("{}: an upgrade of item {item_id} refused: {why}", who.name);
                self.sync_item_rolls(who, Some(item_id));
                self.send(who.addr, lobby::permitted_crafted(item_id, Crafted::Failed));
            }
        }
    }
}
