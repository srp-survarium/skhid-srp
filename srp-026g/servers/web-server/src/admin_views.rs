//! The admin page's views beside its forms: who is on the server now,
//! srp's logs (sign-ups, sign-ins, game logs, the admins' own actions), and
//! one player's page. The logs are read as srp writes them (`SRP_LOG_DIR`,
//! default `logs`: `srp.log`, `login.log`, `modules.log`, `admin.log`), from
//! their end by seek, [`WINDOW`] bytes of each at most, the rotated file
//! before it too when the current one is shorter. Nothing new is logged
//! for them but the admins' actions (target `admin`).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;

use session::{LockExt, Role, RoleRefused};
use survarium::v026g::maps;

use crate::admin_auth::SignedIn;
use crate::{Lang, Request, Web, ban_end, clock_utc, date_utc, escape, launcher, moderation};

/// The most of a log read for a view.
const WINDOW: u64 = 2 << 20;
/// Lines a page of a log shows.
const PAGE: usize = 100;
/// Lines a player's page shows of each log.
const PLAYER_LINES: usize = 30;

/// A log the page shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Feed {
    /// New accounts (`srp.log`).
    SignUps,
    /// Sign-ins and refused ones (`login.log`).
    SignIns,
    /// The games' own reports (`modules.log`).
    Game,
    /// What the admins did (`admin.log`).
    Actions,
}

impl Feed {
    const ALL: [Self; 4] = [Self::SignUps, Self::SignIns, Self::Game, Self::Actions];

    fn of(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|feed| feed.code() == code)
    }

    fn code(self) -> &'static str {
        match self {
            Self::SignUps => "signups",
            Self::SignIns => "signins",
            Self::Game => "game",
            Self::Actions => "actions",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::SignUps => "Sign-ups",
            Self::SignIns => "Sign-ins",
            Self::Game => "Game logs",
            Self::Actions => "Admin log",
        }
    }

    fn file(self) -> &'static str {
        match self {
            Self::SignUps => "srp.log",
            Self::SignIns => "login.log",
            Self::Game => "modules.log",
            Self::Actions => "admin.log",
        }
    }

    /// Whether a line's text (after its time and level) is one of this
    /// feed's.
    fn keeps(self, text: &str) -> bool {
        match self {
            Self::SignUps => text.starts_with(SIGNED_UP),
            Self::SignIns => text.starts_with("Sign-in"),
            Self::Game | Self::Actions => true,
        }
    }
}

/// How `session` logs a new account.
const SIGNED_UP: &str = "Registered new account ";

/// A log line: its time (UTC, as logged) and its text.
struct Line {
    at: String,
    text: String,
}

/// The feed's lines in the read, the newest first.
fn lines(feed: Feed) -> Vec<Line> {
    let dir = match std::env::var("SRP_LOG_DIR") {
        Ok(dir) if dir.trim().is_empty() || dir.trim().eq_ignore_ascii_case("off") => {
            return Vec::new();
        }
        Ok(dir) => PathBuf::from(dir.trim()),
        Err(_) => PathBuf::from("logs"),
    };
    let path = dir.join(feed.file());
    let mut rotated = path.clone().into_os_string();
    rotated.push(".1");
    let newest = tail(&path, WINDOW);
    let mut text = if (newest.len() as u64) < WINDOW {
        tail(&PathBuf::from(rotated), WINDOW - newest.len() as u64)
    } else {
        Vec::new()
    };
    text.extend_from_slice(&newest);
    String::from_utf8_lossy(&text)
        .lines()
        .rev()
        .filter_map(|line| {
            let (at, rest) = line.split_once(' ')?;
            // `[LEVEL] text`.
            let text = rest.split_once("] ").map_or(rest, |(_, text)| text);
            feed.keeps(text).then(|| Line {
                at: at.get(..19).unwrap_or(at).replace('T', " "),
                text: text.to_owned(),
            })
        })
        .collect()
}

/// The whole lines of the last `bytes` of a file (none if it is not there).
fn tail(path: &PathBuf, bytes: u64) -> Vec<u8> {
    let Ok(mut file) = File::open(path) else {
        return Vec::new();
    };
    let size = file.metadata().map_or(0, |meta| meta.len());
    let start = size.saturating_sub(bytes);
    let mut data = Vec::new();
    if file.seek(SeekFrom::Start(start)).is_err() || file.read_to_end(&mut data).is_err() {
        return Vec::new();
    }
    if start > 0 {
        let first = data.iter().position(|b| *b == b'\n').map_or(data.len(), |at| at + 1);
        data.drain(..first);
    }
    data
}

/// The address of a logged peer (`1.2.3.4:5678`, `[::1]:5678`, or an
/// address alone), as canonical.
fn address(peer: &str) -> Option<IpAddr> {
    peer.parse::<SocketAddr>()
        .map(|socket| socket.ip())
        .or_else(|_| peer.parse::<IpAddr>())
        .ok()
        .map(|ip| ip.to_canonical())
}

/// The account id of a sign-in line (`account=0x…`).
fn signed_in_account(text: &str) -> Option<u32> {
    let hex = text.split("account=0x").nth(1)?;
    let end = hex.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(hex.len());
    u32::from_str_radix(&hex[..end], 16).ok()
}

/// The address a sign-in line names (`… from <peer> …`).
fn signed_in_from(text: &str) -> Option<IpAddr> {
    address(text.split(" from ").nth(1)?.split_whitespace().next()?)
}

/// The admin page's links, its player search and the sign-out, over every
/// view of it.
pub(crate) fn nav(admin: &SignedIn) -> String {
    let feeds: String = [Feed::SignUps, Feed::SignIns, Feed::Game, Feed::Actions]
        .into_iter()
        .map(|feed| format!("<a href=\"/admin?view={}\">{}</a>", feed.code(), feed.title()))
        .collect();
    format!(
        "<div class=admin-nav><nav><a href=\"/admin\">Actions</a><a href=\"/admin?view=online\">Online</a>{feeds}</nav>\
         <form method=get action=\"/admin\" class=find><input type=hidden name=view value=player>\
         <input name=who maxlength=99 placeholder=\"Player: id, name or address\" aria-label=Player><button class=quiet>Find</button></form>\
         <form method=post action=\"/admin\"><input type=hidden name=do value=sign_out>{}\
         <button class=quiet>Sign out {}</button></form></div>",
        form_token(admin),
        escape(&admin.login),
    )
}

/// The hidden field that lets a form of the page act (`admin_auth`).
pub(crate) fn form_token(admin: &SignedIn) -> String {
    format!("<input type=hidden name=form_token value=\"{}\">", escape(&admin.form_token))
}

/// A one-button form: a tab of the forms with its fields.
fn quick(admin: &SignedIn, tab: &str, fields: &[(&str, &str)], label: &str) -> String {
    let fields: String = fields
        .iter()
        .map(|(name, value)| format!("<input type=hidden name={name} value=\"{}\">", escape(value)))
        .collect();
    format!(
        "<form method=post action=\"/admin\" class=inline>{}<input type=hidden name=tab value={tab}>{fields}\
         <button class=quiet>{}</button></form>",
        form_token(admin),
        escape(label),
    )
}

/// The sign-in form.
pub(crate) fn sign_in() -> String {
    "<h1>Admin</h1><form method=post action=\"/admin\" class=card>\
     <input type=hidden name=do value=sign_in>\
     <label for=an>Name</label><input id=an name=admin_name required maxlength=32 autocomplete=username>\
     <label for=ap>Password</label><input id=ap name=admin_password type=password required autocomplete=current-password>\
     <button>Sign in</button></form>"
        .to_owned()
}

/// A query of the page's address: its value, decoded.
fn query(request: &Request, name: &str) -> String {
    request
        .target
        .split_once('?')
        .map_or("", |(_, query)| query)
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| crate::decode(value).trim().to_owned())
        .unwrap_or_default()
}

impl Web {
    /// The view a signed-in admin's `GET` asks for (`view=`), or `None`
    /// for the forms.
    pub(crate) fn admin_view_page(&self, request: &Request, admin: &SignedIn) -> Option<String> {
        let view = query(request, "view");
        let body = match view.as_str() {
            "online" => self.online(request.lang, admin),
            "player" => self.player(request.lang, admin, &query(request, "who")),
            code => self.feed(Feed::of(code)?, &query(request, "q"), &query(request, "page")),
        };
        Some(nav(admin) + &body)
    }

    /// A log, the newest lines first, a page of them, those with `filter`
    /// in them (any case) only.
    fn feed(&self, feed: Feed, filter: &str, page: &str) -> String {
        let key = filter.to_lowercase();
        let page = page.parse::<usize>().unwrap_or(1).max(1);
        let rows: Vec<(String, String)> = lines(feed)
            .into_iter()
            .map(|line| {
                let text = self.annotated(feed, &line.text);
                (line.at, text)
            })
            .filter(|(_, text)| key.is_empty() || text.to_lowercase().contains(&key))
            .collect();
        let shown: String = rows
            .iter()
            .skip((page - 1) * PAGE)
            .take(PAGE)
            .map(|(at, text)| format!("<tr><td class=at>{}</td><td class=line>{}</td></tr>", escape(at), escape(text)))
            .collect();
        let link = |page: usize, label: &str| {
            format!(
                "<a href=\"/admin?view={}&amp;q={}&amp;page={page}\">{label}</a>",
                feed.code(),
                escape(&encode(filter)),
            )
        };
        let mut pages = String::new();
        if page > 1 {
            pages += &link(page - 1, "&larr; Newer");
        }
        if rows.len() > page * PAGE {
            pages += &link(page + 1, "Older &rarr;");
        }
        let table = if shown.is_empty() {
            format!("<p><small>Nothing in the last {} MiB of {}.</small></p>", WINDOW >> 20, feed.file())
        } else {
            format!("<div class=scroll><table class=log>{shown}</table></div>")
        };
        format!(
            "<section class=card><h1>{}</h1>\
             <form method=get action=\"/admin\" class=find><input type=hidden name=view value={}>\
             <input name=q maxlength=99 value=\"{}\" placeholder=\"Name or address\" aria-label=Filter><button class=quiet>Filter</button></form>\
             <p><small>{} line(s), newest first; page {page}.</small></p>{table}<p class=pages>{pages}</p></section>",
            feed.title(),
            feed.code(),
            escape(filter),
            rows.len(),
        )
    }

    /// A line as the page shows it: a sign-up with its account's last
    /// address, a sign-in with its account's user name.
    fn annotated(&self, feed: Feed, text: &str) -> String {
        let account = match feed {
            Feed::SignUps => text
                .strip_prefix(SIGNED_UP)
                .and_then(|login| self.store.account_id_by_name(login.trim())),
            Feed::SignIns => signed_in_account(text),
            Feed::Game | Feed::Actions => None,
        };
        let Some(account) = account.and_then(|id| self.store.account(id)) else {
            return text.to_owned();
        };
        let account = account.locked();
        match feed {
            Feed::SignUps => match account.last_ip {
                Some(ip) => format!("{text} (#{}, last from {ip})", account.id),
                None => format!("{text} (#{})", account.id),
            },
            _ => format!("{} {text}", account.login),
        }
    }

    /// Who is on the server now, and the matches being played.
    fn online(&self, lang: Lang, admin: &SignedIn) -> String {
        let rows: String = self
            .store
            .present_accounts()
            .into_iter()
            .map(|id| {
                let (login, last_ip) = self.store.account(id).map_or_else(
                    || (String::new(), None),
                    |account| {
                        let account = account.locked();
                        (account.login.clone(), account.last_ip)
                    },
                );
                let character = self
                    .game
                    .accounts
                    .get(id)
                    .map(|account| account.locked().name.clone())
                    .unwrap_or_default();
                let playing = match self.store.matchmaking().seated_match(id) {
                    Some(_) => format!(
                        "in a match {}",
                        quick(admin, "kick", &[("kick_id", &id.to_string())], "Take out of the match")
                    ),
                    None => "lobby".to_owned(),
                };
                format!(
                    "<tr><td><a href=\"/admin?view=player&amp;who={id}\">#{id}</a></td><td>{}<br><small>{}</small></td><td>{}</td><td>{playing}</td></tr>",
                    escape(&character),
                    escape(&login),
                    last_ip.map(|ip| ip.to_string()).unwrap_or_default(),
                )
            })
            .collect();
        let players = if rows.is_empty() {
            "<p><small>Nobody.</small></p>".to_owned()
        } else {
            format!("<div class=scroll><table><tr><th>Id</th><th>Player</th><th>Address</th><th>Where</th></tr>{rows}</table></div>")
        };
        let matches: String = self
            .game
            .matches
            .live_matches()
            .iter()
            .map(|live| {
                let map = maps::map_mode(live.map_id).map_or_else(
                    || format!("map {}", live.map_id.get()),
                    |map| format!("{} · {}", launcher::map_name(lang, map), launcher::mode_name(lang, map)),
                );
                let minutes = |time: Option<std::time::Duration>| {
                    time.map_or_else(|| "-".to_owned(), |time| format!("{} min", time.as_secs() / 60))
                };
                format!(
                    "<tr><td>{}</td><td>{:?}</td><td>{:?}</td><td>{} : {}</td><td>{}</td><td>{}</td></tr>",
                    escape(&map),
                    live.kind,
                    live.phase,
                    live.players[0],
                    live.players[1],
                    minutes(live.played),
                    minutes(live.time_left),
                )
            })
            .collect();
        let matches = if matches.is_empty() {
            "<p><small>None.</small></p>".to_owned()
        } else {
            format!("<div class=scroll><table><tr><th>Map</th><th>Kind</th><th>Phase</th><th>Players</th><th>Played</th><th>Left</th></tr>{matches}</table></div>")
        };
        format!(
            "<section class=card><h1>Online</h1>{players}</section>\
             <section class=card><h2>Matches</h2>{matches}\
             <p><small>Taking a player out ends their game's place in the match: Play queues them for another one.</small></p></section>"
        )
    }

    /// One player's page: the account, its bans and chat mute, its
    /// addresses and the other accounts last seen on them, and its lines in
    /// the logs.
    fn player(&self, lang: Lang, admin: &SignedIn, who: &str) -> String {
        let who = who.trim();
        let by_address = address(who);
        let id = who
            .trim_start_matches('#')
            .parse::<u32>()
            .ok()
            .filter(|id| self.store.account(*id).is_some())
            .or_else(|| self.store.find_account(who));
        let Some((id, account)) = id.and_then(|id| Some((id, self.store.account(id)?))) else {
            // An address: the accounts last seen on it.
            if let Some(ip) = by_address {
                return format!(
                    "<section class=card><h1>{}</h1>{}</section>",
                    escape(&ip.to_string()),
                    self.accounts_on(&[ip], None)
                );
            }
            return format!(
                "<section class=card><h1>Player</h1><p>No account is {}: a user name, a character name only one account has, an id, or an address.</p></section>",
                escape(who)
            );
        };
        let (login, last_ip, last_sign_in) = {
            let account = account.locked();
            (account.login.clone(), account.last_ip, account.last_sign_in)
        };
        let character = self
            .game
            .accounts
            .get(id)
            .map(|account| account.locked().name.clone())
            .unwrap_or_default();
        let sign_ins: Vec<Line> = lines(Feed::SignIns)
            .into_iter()
            .filter(|line| {
                signed_in_account(&line.text) == Some(id)
                    || line.text.starts_with(&format!("Sign-in of {login} "))
            })
            .collect();
        let mut addresses: Vec<IpAddr> = last_ip.into_iter().collect();
        for line in &sign_ins {
            if let Some(ip) = signed_in_from(&line.text)
                && !addresses.contains(&ip)
            {
                addresses.push(ip);
            }
        }
        let now = crate::unix_now();
        let ban = match self.store.account_ban(id) {
            Some(ban) => format!(
                "Banned {} ({}) {}",
                escape(&ban_end(lang, &ban)),
                escape(&ban.reason),
                quick(admin, "unban", &[("unban_user", &login)], "Lift the ban")
            ),
            None => "not banned".to_owned(),
        };
        let mute = match self.store.chat_ban(id).filter(|ban| ban.holds(now)) {
            Some(ban) => format!(
                "muted {} ({}) {}",
                escape(&ban_end(lang, &ban)),
                escape(&ban.reason),
                quick(admin, "mute", &[("mute_user", &login), ("unmute", "1")], "Lift the mute")
            ),
            None => "not muted".to_owned(),
        };
        let address_bans: String = addresses
            .iter()
            .filter_map(|ip| self.store.ip_ban(*ip))
            .map(|ban| {
                format!(
                    "<br>Address {} banned {} ({}) {}",
                    ban.net,
                    escape(&ban_end(lang, &ban.ban)),
                    escape(&ban.ban.reason),
                    quick(admin, "unban", &[("unban_user", &ban.net.to_string())], "Lift it")
                )
            })
            .collect();
        let playing = match self.store.matchmaking().seated_match(id) {
            Some(_) => format!(
                "in a match {}",
                quick(admin, "kick", &[("kick_id", &id.to_string())], "Take out of the match")
            ),
            None if self.store.is_online(id) => "in the lobby".to_owned(),
            None => "offline".to_owned(),
        };
        let last = last_sign_in.map_or_else(
            || "not since srp started".to_owned(),
            |at| format!("{} {} UTC", date_utc(at), clock_utc(at)),
        );
        let reset = format!(
            "<form method=post action=\"/admin\" class=inline>{}<input type=hidden name=tab value=password>\
             <input type=hidden name=reset_user value=\"{}\"><button class=quiet>Reset the password…</button></form>",
            form_token(admin),
            escape(&login),
        );
        // The admin log names an account by id, or by its user name quoted.
        let quoted = format!("{login:?}");
        let named = [format!("({id})"), format!("account {id}"), format!("account {id:#x}"), format!("#{id} ")];
        let actions: Vec<Line> = lines(Feed::Actions)
            .into_iter()
            .filter(|line| line.text.contains(&quoted) || named.iter().any(|name| line.text.contains(name.as_str())))
            .collect();
        let game = format!("(account {id})");
        let game_lines: Vec<Line> = lines(Feed::Game)
            .into_iter()
            .filter(|line| line.text.contains(&game))
            .collect();
        format!(
            "<section class=card><h1>{} <small>#{id}</small></h1>\
             <table><tr><th>User name</th><td>{}</td></tr><tr><th>Now</th><td>{playing}</td></tr>\
             <tr><th>Last sign-in</th><td>{}</td></tr><tr><th>Standing</th><td>{ban}<br>{mute}{address_bans}</td></tr></table>\
             <p>{reset}</p></section>\
             <section class=card><h2>Addresses</h2>{}</section>\
             <section class=card><h2>Sign-ins</h2>{}</section>\
             <section class=card><h2>Admin actions</h2>{}</section>\
             <section class=card><h2>Game logs</h2>{}</section>",
            escape(if character.is_empty() { &login } else { &character }),
            escape(&login),
            escape(&last),
            self.accounts_on(&addresses, Some(id)),
            line_table(&sign_ins),
            line_table(&actions),
            line_table(&game_lines),
        )
    }

    /// Each address, and the accounts whose last sign-in came from it
    /// (`except` left out).
    fn accounts_on(&self, addresses: &[IpAddr], except: Option<u32>) -> String {
        if addresses.is_empty() {
            return "<p><small>None known.</small></p>".to_owned();
        }
        let rows: String = addresses
            .iter()
            .map(|ip| {
                let others: Vec<String> = self
                    .store
                    .accounts_last_from(*ip)
                    .into_iter()
                    .filter(|(id, _)| Some(*id) != except)
                    .map(|(id, login)| {
                        let banned = if self.store.account_ban(id).is_some() { " (banned)" } else { "" };
                        format!("<a href=\"/admin?view=player&amp;who={id}\">{}</a>{banned}", escape(&login))
                    })
                    .collect();
                let banned = self
                    .store
                    .ip_ban(*ip)
                    .map_or_else(String::new, |ban| format!(" <small>banned as {}</small>", ban.net));
                format!(
                    "<tr><td>{ip}{banned}</td><td>{}</td></tr>",
                    if others.is_empty() { "-".to_owned() } else { others.join(", ") }
                )
            })
            .collect();
        format!("<table><tr><th>Address</th><th>Other accounts last seen there</th></tr>{rows}</table>")
    }
}

/// A player's lines of a log, the newest first.
fn line_table(lines: &[Line]) -> String {
    if lines.is_empty() {
        return format!("<p><small>None in the last {} MiB of the log.</small></p>", WINDOW >> 20);
    }
    let rows: String = lines
        .iter()
        .take(PLAYER_LINES)
        .map(|line| format!("<tr><td class=at>{}</td><td class=line>{}</td></tr>", escape(&line.at), escape(&line.text)))
        .collect();
    format!("<div class=scroll><table class=log>{rows}</table></div>")
}

/// A value for an address's query.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (byte as char).to_string(),
            byte => format!("%{byte:02X}"),
        })
        .collect()
}

impl Web {
    /// The Online view's button (`tab=kick`, `kick_id`): the account taken
    /// out of the match it plays, logged; the line the page shows.
    pub(crate) fn admin_kick(&self, request: &Request, who: &str) -> String {
        let Ok(id) = request.field("kick_id").parse::<u32>() else {
            return String::new();
        };
        let login = self
            .store
            .account(id)
            .map(|account| account.locked().login.clone())
            .unwrap_or_default();
        match self.game.matches.remove_player(id) {
            Some(match_id) => {
                log::warn!(target: "admin", "Admin {who}: took account {login:?} ({id}) out of match {match_id:#x}");
                format!("{login} is taken out of match {match_id:#x}.")
            }
            None => format!("{login} is not in a match being played."),
        }
    }
}

impl Web {
    /// The Admins tab: an account made an admin (`admin_user`), or one
    /// made a player again (`admin_off`), logged; the last admin stays one.
    /// One made a player is signed out of the page at once.
    pub(crate) fn admin_roles(&self, request: &Request, who: &str) -> String {
        let (target, role) = match (request.field("admin_off"), request.field("admin_user")) {
            ("", "") => return String::new(),
            ("", target) => (target, Role::Admin),
            (target, _) => (target, Role::Player),
        };
        let Some(id) = self.store.find_account(target) else {
            return "No such user. A name several accounts share needs the user name they sign in with.".to_owned();
        };
        let login = self
            .store
            .account(id)
            .map(|account| account.locked().login.clone())
            .unwrap_or_default();
        match self.store.set_role(id, role) {
            Err(RoleRefused::LastAdmin) => format!("{login} is the last admin: make another one first."),
            Err(RoleRefused::NoAccount) => "No such user.".to_owned(),
            Ok(changed) if changed.before == role => match role {
                Role::Admin => format!("{login} is an admin already."),
                Role::Player => format!("{login} is not an admin."),
            },
            Ok(changed) => {
                moderation::log_write(who, "admin role", &changed.written);
                match role {
                    Role::Admin => {
                        log::warn!(target: "admin", "Admin {who}: made account {login:?} ({id}) an admin");
                        format!("{login} is an admin now: they sign in here with their game account.")
                    }
                    Role::Player => {
                        self.admin.end_sessions_of(id);
                        log::warn!(target: "admin", "Admin {who}: account {login:?} ({id}) is no longer an admin");
                        format!("{login} is no longer an admin.")
                    }
                }
            }
        }
    }
}

/// The Admins tab's panel: the admins, each with its button, and an
/// account to make one.
pub(crate) fn admins_panel(admins: &[(u32, String)]) -> String {
    let rows: String = admins
        .iter()
        .map(|(id, login)| {
            format!(
                "<tr><td><a href=\"/admin?view=player&amp;who={id}\">#{id}</a></td><td>{}</td>\
                 <td><button class=quiet name=admin_off value=\"{}\">Remove</button></td></tr>",
                escape(login),
                escape(login),
            )
        })
        .collect();
    format!(
        "<div class=\"panel p-admins\"><table><tr><th>Id</th><th>Admin</th><th></th></tr>{rows}</table>\
         <label for=admin-user>Make an admin: the user name of their game account</label>\
         <input id=admin-user name=admin_user maxlength=99>\
         <p><small>An admin signs in here with the user name and password of their game account. \
         A banned admin cannot; the last admin cannot be removed.</small></p><button>Make an admin</button></div>"
    )
}
