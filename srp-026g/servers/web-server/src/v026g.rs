//! The page over the 0.26g stack (`srp::v026g`): the admin acts on the
//! 0.26g accounts ([`GameAccounts`]) and tells the lobby, so an open game
//! shows the change.
//!
//! - There is no gold (the owner, 2026-11-08): everything is bought with
//!   silver. `GET /exchange`, which the SHOP button of the launchers already
//!   in players' hands opens, says so in the launcher's language
//!   ([`no_gold`]); nothing else of an exchange is left.
//! - The admin's tabs: money and items taken away (`crate::moderation`: a
//!   reason, a preview and a confirm), the account (experience or level,
//!   reputation; no premium time: there is no premium account), an item by
//!   its `items_dict` id or name, the operator's text (`A5` / `A6`) for
//!   everyone in the lobby, and the bots' tuning (`crate::bots`: the match
//!   server's knobs, from the next match, audited, with a reset to the
//!   defaults).
//!   Bans, maintenance and registration are the store's, which the 0.26g
//!   login server and lobby read: they are the same code as for 0.21d.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use session::LockExt;
use session::v026g::GameAccounts;
use session::v026g::account::{self, Account, MAX_LEVEL};
use session::v026g::game_night::GameNight;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::lobby::FULL_CONDITION;

use super::{Form, Lang, Named, Request, Response, Stats, Web, apply, delta, page};

/// Where the Discord bot tells the players' next game night
/// (`docs/notes/game-night.md`): a form with [`Game::game_night_token`].
pub(crate) const GAME_NIGHT: &str = "/api/game-night";

/// What the page tells the 0.26g lobby. srp joins it to the lobby's inbox
/// (`lobby_server::v026g::Inbox`); this crate does not know the lobby.
pub trait LobbyLink: Send + Sync {
    /// The account was changed here: its client, if it is in the lobby, is
    /// sent the account again.
    fn account_changed(&self, account_id: u32);
    /// The operator's two lines for every client (`A5`), until cleared.
    fn set_admin_text(&self, first: &str, second: &str);
    /// Takes them away (`A6`).
    fn clear_admin_text(&self);
    /// The lines that stand.
    fn admin_text(&self) -> Option<(String, String)>;
    /// The players' next game night, or that none is planned
    /// ([`GAME_NIGHT`]): a game that starts is told it.
    fn game_night(&self, night: Option<GameNight>);
}

/// The match server's matches created and not yet ended.
pub trait MatchCounter: Send + Sync {
    fn active_matches(&self) -> usize;
    /// Each of them as it is now, the oldest first.
    fn live_matches(&self) -> Vec<LiveMatch>;
    /// The admin takes the account out of the match it plays (the match
    /// server removes its game and gives its place up): the match, or `None`
    /// if the account has no seat in one.
    fn remove_player(&self, account_id: u32) -> Option<u32>;
}

/// How far a match is: the lobby's list of the matches has the same, and
/// with it the rules of what is listed (`session::v026g::matches_now`).
pub use session::v026g::matches_now::Phase as LivePhase;

/// Who a match is for: a release waits for the normal ones alone with
/// `release/publish` (`GET /api/stats`).
pub use session::v026g::match_kind::MatchKind as LiveKind;

/// A match as the launcher's page shows it: no player is named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveMatch {
    /// The `maps_dict` id: the map and the mode.
    pub map_id: survarium::v026g::maps::MapId,
    /// Who it is for, as the lobby made it.
    pub kind: LiveKind,
    pub phase: LivePhase,
    /// Each team's players who have not left.
    pub players: [u8; 2],
    /// Since play began.
    pub played: Option<Duration>,
    /// Until the time limit; the match can end sooner.
    pub time_left: Option<Duration>,
    pub standing: Option<LiveStanding>,
}

/// What a match is taken to last when its map is not known: the time all
/// playable modes have (`maps::MapMode`: 900 s, a 20 s countdown, a 5 s
/// wait).
const UNKNOWN_MAP_LASTS: Duration = Duration::from_secs(900 + 20 + 5);

impl LiveMatch {
    /// The most the match can still last, which `GET /api/stats` gives as
    /// `last_match_ends_in`: once the countdown began, its time left (the
    /// launcher's "Time left"); before that, while its players load, its
    /// map's whole wait, countdown and match time (the loading itself may
    /// take a little longer); nothing once it has its result. It can end
    /// sooner (the tickets, the batteries, everyone leaving).
    pub fn ends_within(&self) -> Duration {
        if !self.phase.is_listed() {
            return Duration::ZERO;
        }
        self.time_left.unwrap_or_else(|| {
            survarium::v026g::maps::map_mode(self.map_id).map_or(UNKNOWN_MAP_LASTS, |map| {
                Duration::from_secs(u64::from(
                    map.wait_time + map.countdown_time + map.match_time,
                ))
            })
        })
    }
}

/// The score the match server last trusted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveStanding {
    /// Batteries brought, tickets left in a Team Deathmatch, or points in
    /// Research, by team.
    pub points: [u16; 2],
    /// The team that leads; `None` for a draw.
    pub leader: Option<usize>,
    /// How old the world is that said so.
    pub age: Duration,
}

/// What makes the page a 0.26g one.
#[derive(Clone)]
pub struct Game {
    pub accounts: Arc<GameAccounts>,
    pub lobby: Arc<dyn LobbyLink>,
    pub matches: Arc<dyn MatchCounter>,
    /// What the players' updater is told to fetch (`GET /patches`, `GET
    /// /game`): the patches of `resources.db` the server's game data was
    /// made of and the game's archive it names, with the mirrors of
    /// `mirrors.tsv` after their URLs.
    pub downloads: Arc<crate::Downloads>,
    /// `SRP_GAME_NIGHT_TOKEN`: what the Discord bot proves itself with at
    /// [`GAME_NIGHT`]; `None`: that address is "not found".
    pub game_night_token: Option<String>,
    /// `SRP_MIN_PATCH_REVISION`: the least game revision the login server
    /// lets in, which `/api/client-files` says (`min-revision`), so that the
    /// updater keeps PLAY off for an older game (0: none).
    pub min_patch_revision: u8,
    /// "Watch replay": the tokens the lobby gives, which `/replays/<token>`
    /// takes (`session::v026g::replays`); `None`: every such request is
    /// "not found".
    pub replays: Option<Arc<session::v026g::replays::Replays>>,
    /// The shooting range's tokens the lobby gives, which `/range/<token>` takes
    /// (`session::v026g::range_desk`, [`crate::range`]); `None`: every such request is "not found".
    pub ranges: Option<Arc<session::v026g::range_desk::RangeDesk>>,
    /// The admin's Bots tab: the bots' tuning of the match server (`crate::bots`); `None`: the tab says it is not
    /// on this server.
    pub bots: Option<Arc<dyn session::v026g::bot_desk::BotDesk>>,
    /// The matches the lobby keeps the results of: what a match gives now,
    /// for the skills page's levels ([`crate::skills`]).
    pub results: Arc<session::v026g::rewards::Results>,
    /// Where the rooms offer each map (the lobby's pools), for the wiki's
    /// modes ([`crate::modes`]).
    pub pools: crate::Pools,
    /// The bots' data files of the maps offered against bots (`GET /bot-data`,
    /// [`crate::BotData`]), for `srp_offline`.
    pub bot_data: Arc<crate::BotData>,
}

/// The longest line of the operator's text: the client's buffers are 64
/// bytes (`social.md` §5).
pub(crate) const MAX_TEXT_LEN: usize = 63;
/// The most of an item the admin gives at once: items that are no stack,
/// and units of a stack.
const MAX_GIVEN_ITEMS: u32 = 8;
const MAX_GIVEN_UNITS: u32 = 100_000;
/// The factions the lobby shows a reputation for.
const FACTIONS: std::ops::RangeInclusive<u8> = 1..=4;

/// Where the experience of `level` starts.
fn level_start(level: u8) -> u32 {
    let mut total = 0;
    loop {
        let (at, start, next) = account::level_at(total);
        if at >= level || next <= total {
            return start;
        }
        total = next;
    }
}

/// The most points any skill build spends (`skill-loadouts.md`): each is spent from the level.
fn spent_skill_points(account: &Account) -> u32 {
    account.skill_builds.most_spent()
}

impl Web {
    pub(crate) fn route_026g(&self, request: &Request, peer: &str) -> Response {
        let lang = request.lang;
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/") => page(
                lang,
                Form::Home(Stats {
                    registered: self.store.registered_accounts(),
                    online: self.store.players_present(),
                    maintenance: self.store.minutes_to_maintenance(),
                    registrations_open: self.store.registrations_open(),
                    launcher: crate::launcher::offers_launcher(),
                    installs_game: crate::launcher::offers_game_install(),
                }),
                "",
            ),
            ("GET", "/exchange") => page(lang, Form::InTheGame26(launcher_code(request)), ""),
            ("GET", path) if self.is_admin_page(path, request) => {
                page(lang, Form::Admin(Box::default()), "")
            }
            ("POST", path) if self.is_admin_page(path, request) => self.admin(request, peer),
            ("POST", GAME_NIGHT) if self.game.game_night_token.is_some() => {
                self.game_night(request)
            }
            // (`serve` answers `/admin` itself, with its header lines.)
            ("GET" | "POST", super::admin_auth::PATH) => self.admin_page(request).response,
            _ => Response {
                status: "404 Not Found",
                content_type: super::ContentType::Html,
                body: page(lang, Form::None26, &lang.t("Not found.")).body,
            },
        }
    }

    /// The Discord bot's word of the next game night: `403` without the
    /// token, `400` for a form [`GameNight::parse`] does not take. A wrong
    /// token is not logged: anyone can send one.
    fn game_night(&self, request: &Request) -> Response {
        let text = |status, body: &str| Response {
            status,
            content_type: super::ContentType::Text,
            body: body.to_owned(),
        };
        let token = self.game.game_night_token.as_deref().unwrap_or_default();
        if token.is_empty() || !super::same(request.field("token").as_bytes(), token.as_bytes()) {
            return text("403 Forbidden", "wrong token\n");
        }
        let night = GameNight::parse(
            request.field("state"),
            request.field("start"),
            request.field("signed_up"),
        );
        match night {
            Ok(night) => {
                self.game.lobby.game_night(night);
                text("200 OK", "ok\n")
            }
            Err(reason) => text("400 Bad Request", &format!("{reason}\n")),
        }
    }

    /// The 0.26g account the admin means by `text` ([`Web::resolve_account`]).
    pub(crate) fn find_026g(
        &self,
        game: &Game,
        lang: Lang,
        text: &str,
    ) -> Result<(Named, Arc<Mutex<Account>>), String> {
        let named = self.resolve_account(text).map_err(|unresolved| unresolved.to_string())?;
        match game.accounts.get(named.id) {
            Some(account) => Ok((named, account)),
            None => Err(lang.t("That account has not signed in to the 0.26g lobby yet: it has nothing to change.")),
        }
    }

    /// The account was changed: written soon, and its open game is told.
    fn changed_026g(&self, game: &Game, account_id: u32) {
        game.accounts.mark_dirty(account_id);
        game.lobby.account_changed(account_id);
    }

    /// Experience or level, reputation: each field that is filled is
    /// applied; nothing is when one of them is wrong.
    pub(crate) fn admin_account_026g(&self, request: &Request, peer: &str) -> String {
        let lang = request.lang;
        let game = &self.game;
        let user = request.field("acc_user");
        let (named, account) = match self.find_026g(game, lang, user) {
            Ok(found) => found,
            Err(message) => return message,
        };
        let account_id = named.id;
        let bad = lang.tf("Experience and reputation are whole numbers, + or -; the level is 0 to {MAX_LEVEL}; the faction is 1 to 4.", &[("MAX_LEVEL", &MAX_LEVEL)]);
        let (Some(experience), Some(reputation)) = (
            delta(request.field("experience")),
            delta(request.field("reputation")),
        ) else {
            return bad;
        };
        let level = match request.field("level") {
            "" => None,
            text => match text.parse::<u8>() {
                Ok(level) if level <= MAX_LEVEL => Some(level),
                _ => return bad,
            },
        };
        let faction = match request.field("faction") {
            "" if reputation == 0 => None,
            text => match text.parse::<u8>() {
                Ok(faction) if FACTIONS.contains(&faction) => Some(faction),
                _ => return bad,
            },
        };
        let summary = {
            let mut account = account.locked();
            let mut changed = account.clone();
            // The level, then the experience on top of it.
            if let Some(level) = level {
                changed.exp_total = level_start(level);
            }
            changed.exp_total = apply(changed.exp_total, experience);
            if u32::from(changed.level()) < spent_skill_points(&changed) {
                return lang.t("That level is under the skill points the account has spent; reset its skills in the game first.");
            }
            if let Some(faction) = faction {
                if reputation >= 0 {
                    changed.add_reputation(faction, reputation as u32);
                } else if let Some(entry) = changed
                    .reputations
                    .iter_mut()
                    .find(|(id, _)| *id == faction)
                {
                    entry.1 = apply(entry.1, reputation);
                }
            }
            *account = changed;
            (
                account.level(),
                account.exp_total,
                faction.map(|faction| (faction, account.reputation(faction))),
            )
        };
        self.changed_026g(game, account_id);
        let (level_now, exp_now, reputation_now) = summary;
        log::info!(target: "admin",
            "Admin {peer}: {named} experience {experience:+}, level {level:?}, reputation \
             {reputation:+} with {faction:?} (now level {level_now}, {exp_now} experience)"
        );
        let mut message = lang.tf("{user}: level {level_now} ({exp_now} experience).", &[("user", &named), ("level_now", &level_now), ("exp_now", &exp_now)]);
        if let Some((faction, points)) = reputation_now {
            message += &lang.tf(" Reputation with faction {faction}: {points}.", &[("faction", &faction), ("points", &points)]);
        }
        message
    }

    /// An item of the 0.26g dictionary, by its id or its name: new and
    /// whole, into the inventory.
    pub(crate) fn admin_item_026g(&self, request: &Request, peer: &str) -> String {
        let lang = request.lang;
        let game = &self.game;
        let user = request.field("item_user");
        let (named, account) = match self.find_026g(game, lang, user) {
            Ok(found) => found,
            Err(message) => return message,
        };
        let account_id = named.id;
        let dictionary = Dictionary::shared();
        let wanted = request.field("item");
        // Only an id the dictionary has: the client crashes on any other.
        let item = match wanted.parse::<u16>() {
            Ok(dict_id) => dictionary.item(dict_id),
            Err(_) => dictionary.item_named(wanted),
        };
        let Some(item) = item else {
            return lang.t("No such item in the 0.26g dictionary (give its id or its exact name).");
        };
        if session::v026g::rounds::is_ammo(item.dict_id) {
            return lang.t("Every account has every round: ammunition is not given.");
        }
        let most = if item.is_stack {
            MAX_GIVEN_UNITS
        } else {
            MAX_GIVEN_ITEMS
        };
        let count = match request.field("count") {
            "" => 1,
            text => match text.parse::<u32>() {
                Ok(count) if (1..=most).contains(&count) => count,
                _ => {
                    return lang.tf("The count for this item is 1 to {most}.", &[("most", &most)]);
                }
            },
        };
        {
            let mut account = account.locked();
            if item.is_stack {
                // A stack is one instance: its count grows.
                let dict_id = item.dict_id;
                let owned = account
                    .inventory
                    .iter_mut()
                    .find(|owned| owned.dict_id == dict_id);
                match owned {
                    Some(owned) => {
                        let Some(total) = owned.condition_or_stack.checked_add(count) else {
                            return lang.t("That stack would overflow.");
                        };
                        owned.condition_or_stack = total;
                    }
                    None => {
                        account.add_item(dict_id, count);
                    }
                }
            } else {
                for _ in 0..count {
                    account.add_item(item.dict_id, FULL_CONDITION);
                }
            }
            account.sync_kits();
        }
        self.changed_026g(game, account_id);
        log::info!(target: "admin",
            "Admin {peer}: {named} given {count} of item {} ({})",
            item.dict_id,
            item.name
        );
        lang.tf("{user}: given {count} of {0} (id {1}).", &[("user", &named), ("count", &count), ("0", &item.name), ("1", &item.dict_id)])
    }

    /// The operator's text for everyone in the lobby: set, or cleared.
    pub(crate) fn admin_text_026g(&self, request: &Request, peer: &str) -> String {
        let lang = request.lang;
        let game = &self.game;
        if !request.field("clear_text").is_empty() {
            game.lobby.clear_admin_text();
            log::warn!(target: "admin","Admin {peer}: cleared the text for all players");
            return lang.t("The text is cleared.");
        }
        let (first, second) = (request.field("line1"), request.field("line2"));
        if first.is_empty() && second.is_empty() {
            return String::new();
        }
        let fits = |line: &str| line.len() <= MAX_TEXT_LEN && !line.chars().any(char::is_control);
        if !fits(first) || !fits(second) {
            return lang.tf("Each line is at most {MAX_TEXT_LEN} bytes (a Cyrillic letter is 2) with no control characters.", &[("MAX_TEXT_LEN", &MAX_TEXT_LEN)]);
        }
        game.lobby.set_admin_text(first, second);
        log::warn!(target: "admin","Admin {peer}: text for all players: {first:?} / {second:?}");
        lang.t("The text is shown to everyone in the lobby, and to who signs in, until cleared.")
    }
}

/// The language of `/exchange?lang=<code>` as the launcher's SHOP button
/// sends it: `ru`, `de` and `pl` as they are (this page has its text in
/// them too), else the page's own ([`Lang::pick`]: `ua`, `uk`, `en`, the
/// browser's).
pub(crate) fn launcher_code(request: &Request) -> &'static str {
    let query = request
        .target
        .split_once('?')
        .map_or("", |(_, query)| query);
    let chosen = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == "lang")
        .map_or("", |(_, value)| value);
    match chosen.to_ascii_lowercase().as_str() {
        "ru" => "ru",
        "de" => "de",
        "pl" => "pl",
        _ => request.lang.code(),
    }
}

/// `/exchange`: there is no gold to exchange; everything is bought with
/// silver. The launchers already in players' hands open this address with
/// their SHOP button, so it answers in the launcher's five languages (`code`
/// of [`launcher_code`]).
pub(crate) fn no_gold(code: &str) -> String {
    let (code, title, text) = match code {
        "uk" => (
            "uk",
            "Лише срібло",
            "Золота більше немає: усе в грі купується за срібло.",
        ),
        "ru" => (
            "ru",
            "Только серебро",
            "Золота больше нет: всё в игре покупается за серебро.",
        ),
        "de" => (
            "de",
            "Nur Silber",
            "Gold gibt es nicht mehr: Im Spiel wird alles mit Silber gekauft.",
        ),
        "pl" => (
            "pl",
            "Tylko srebro",
            "Złota już nie ma: w grze wszystko kupuje się za srebro.",
        ),
        _ => (
            "en",
            "Silver only",
            "There is no gold any more: everything in the game is bought with silver.",
        ),
    };
    format!("<section class=card lang={code}><h1>{title}</h1><p>{text}</p></section>")
}

#[cfg(test)]
mod tests;
