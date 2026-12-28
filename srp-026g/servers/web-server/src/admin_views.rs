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
use crate::{Lang, Request, Unresolved, Web, ban_end, clock_utc, date_utc, escape, game_log, launcher, moderation, networks};

/// The most of a log read for a view.
const WINDOW: u64 = 2 << 20;
/// Lines a page of a log shows, or reports of the game logs.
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

    /// Whether a line's text is about the account `id` (user name `login`).
    fn names(self, text: &str, id: u32, login: &str) -> bool {
        match self {
            Self::SignUps => text
                .strip_prefix(SIGNED_UP)
                .is_some_and(|name| name.trim().to_lowercase() == login.to_lowercase()),
            Self::SignIns => SignIn::of(text).is_some_and(|sign_in| match sign_in.who {
                Who::Account(account) => account == id,
                Who::Name(name) => name.eq_ignore_ascii_case(login),
                Who::Nobody => false,
            }),
            // The admin log names an account by id, or by its user name quoted.
            Self::Actions => {
                text.contains(&format!("{login:?}"))
                    || [format!("({id})"), format!("account {id}"), format!("account {id:#x}"), format!("#{id} ")]
                        .iter()
                        .any(|name| text.contains(name.as_str()))
            }
            Self::Game => text.contains(&format!("(account {id})")),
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

/// Whose sign-in a line is about.
#[derive(Debug, PartialEq, Eq)]
enum Who<'a> {
    /// One that went through: the account.
    Account(u32),
    /// One that did not: the user name it asked for.
    Name(&'a str),
    Nobody,
}

/// A sign-in line read back (the login server writes them): whose, from
/// which address, through the relay or not, and what came of it.
#[derive(Debug, PartialEq, Eq)]
struct SignIn<'a> {
    who: Who<'a>,
    from: Option<IpAddr>,
    relayed: bool,
    outcome: String,
}

impl<'a> SignIn<'a> {
    /// `Sign-in: account=0x<id> from <peer> session=…` (signed in), or
    /// `Sign-in [of [banned account|new user name] <name>] [from [banned
    /// address] <peer>] <what came of it>`; a peer is `<address>[ via relay
    /// <address>]`. `None`: a line of neither form.
    fn of(text: &'a str) -> Option<Self> {
        let words: Vec<&str> = text.split(' ').collect();
        let (signed_in, mut rest) = match words.split_first()? {
            (&"Sign-in:", rest) => (true, rest),
            (&"Sign-in", rest) => (false, rest),
            _ => return None,
        };
        let next = |rest: &mut &[&'a str]| {
            let (word, left) = rest.split_first()?;
            *rest = left;
            Some(*word)
        };
        let mut notes = Vec::new();
        let who = if signed_in {
            Who::Account(u32::from_str_radix(next(&mut rest)?.strip_prefix("account=0x")?, 16).ok()?)
        } else if after(&mut rest, &["of"]) {
            for note in [&["banned", "account"][..], &["new", "user", "name"]] {
                if after(&mut rest, note) {
                    notes.push(note.join(" "));
                }
            }
            Who::Name(next(&mut rest)?)
        } else {
            Who::Nobody
        };
        let mut relayed = false;
        let from = if after(&mut rest, &["from"]) {
            if after(&mut rest, &["banned", "address"]) {
                notes.push("banned address".to_owned());
            }
            let peer = next(&mut rest)?;
            if after(&mut rest, &["via", "relay"]) {
                relayed = true;
                next(&mut rest)?;
            }
            address(peer.trim_end_matches(':'))
        } else {
            None
        };
        let outcome = if signed_in {
            "signed in".to_owned()
        } else {
            notes.push(rest.join(" "));
            notes.join(": ")
        };
        Some(Self { who, from, relayed, outcome })
    }
}

/// Whether `words` start with `first`, which is then taken off them.
fn after<'a>(words: &mut &[&'a str], first: &[&'a str]) -> bool {
    match words.strip_prefix(first) {
        Some(rest) => {
            *words = rest;
            true
        }
        None => false,
    }
}

/// What the admin page shows: its forms, or a view beside them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum View {
    Moderation,
    Online,
    Player,
    Feed(Feed),
}

/// The admin page's links (the view shown marked), the sign-out and the
/// player search, over every view of it.
pub(crate) fn nav(admin: &SignedIn, shown: View) -> String {
    let link = |view: View, to: &str, title: &str| {
        let current = if view == shown { " aria-current=page" } else { "" };
        format!("<a href=\"/admin{to}\"{current}>{title}</a>")
    };
    let feeds: String = Feed::ALL
        .into_iter()
        .map(|feed| link(View::Feed(feed), &format!("?view={}", feed.code()), feed.title()))
        .collect();
    format!(
        "<div class=admin-nav><nav aria-label=Admin>{}{}{feeds}</nav>\
         <form method=post action=\"/admin\"><input type=hidden name=do value=sign_out>{}\
         <button class=plain>Sign out ({})</button></form>\
         <form method=get action=\"/admin\" class=find><input type=hidden name=view value=player>\
         <input name=who maxlength=99 placeholder=\"Player: #id, user name, name or address\" aria-label=Player><button class=quiet>Find</button></form></div>",
        link(View::Moderation, "", "Moderation"),
        link(View::Online, "?view=online", "Online"),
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
        let view = match query(request, "view").as_str() {
            "online" => View::Online,
            "player" => View::Player,
            code => View::Feed(Feed::of(code)?),
        };
        let body = match view {
            View::Moderation => return None,
            View::Online => self.online(request.lang, admin),
            View::Player => self.player(request.lang, admin, &query(request, "who")),
            View::Feed(feed) => self.feed(feed, &query(request, "q"), &query(request, "page")),
        };
        Some(nav(admin, view) + &body)
    }

    /// A log, the newest lines first, a page of them. `filter`: the lines of
    /// the account it names ([`Web::resolve_account`]), else those with it
    /// in them (any case); several accounts it names are listed instead.
    fn feed(&self, feed: Feed, filter: &str, page: &str) -> String {
        let key = filter.to_lowercase();
        let page = page.parse::<usize>().unwrap_or(1).max(1);
        let account = match self.resolve_account(filter) {
            Ok(named) => Some(named),
            Err(Unresolved::NoMatch) => None,
            Err(several) => {
                return self.feed_page(feed, filter, &format!("<p>{}</p>", escape(&several.to_string())), "");
            }
        };
        let all = lines(feed);
        // Each line with its text as the filter reads it.
        let rows: Vec<(&Line, String)> = all
            .iter()
            .filter(|line| match &account {
                Some(named) => feed.names(&line.text, named.id, &named.login),
                None => true,
            })
            .map(|line| (line, self.annotated(feed, &line.text)))
            .filter(|(_, text)| account.is_some() || key.is_empty() || text.to_lowercase().contains(&key))
            .collect();
        // A page of them, and whether older ones are left.
        let (shown, older) = match feed {
            Feed::Game => {
                let holders = game_log::Holders::of(all.iter().map(|line| line.text.as_str()));
                let reports = game_log::shown(rows.iter().map(|(line, _)| (line.at.as_str(), line.text.as_str())));
                let shown: String = reports.iter().skip((page - 1) * PAGE).take(PAGE).map(|report| report.html(&holders)).collect();
                (shown, reports.len() > page * PAGE)
            }
            Feed::SignIns => {
                let shown = self.sign_in_table(rows.iter().skip((page - 1) * PAGE).take(PAGE).map(|(line, _)| *line));
                (shown, rows.len() > page * PAGE)
            }
            Feed::SignUps => {
                let shown: String = rows
                    .iter()
                    .skip((page - 1) * PAGE)
                    .take(PAGE)
                    .map(|(line, _)| self.sign_up_row(line))
                    .collect();
                let shown = if shown.is_empty() {
                    shown
                } else {
                    format!("<div class=scroll><table class=signins><tr><th>When</th><th>Player</th><th>Last address</th></tr>{shown}</table></div>")
                };
                (shown, rows.len() > page * PAGE)
            }
            Feed::Actions => {
                let shown: String = rows
                    .iter()
                    .skip((page - 1) * PAGE)
                    .take(PAGE)
                    .map(|(line, text)| format!("<tr><td class=at>{}</td><td class=line>{}</td></tr>", escape(&line.at), escape(text)))
                    .collect();
                let shown = if shown.is_empty() { shown } else { format!("<div class=scroll><table class=log>{shown}</table></div>") };
                (shown, rows.len() > page * PAGE)
            }
        };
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
        if older {
            pages += &link(page + 1, "Older &rarr;");
        }
        let table = if shown.is_empty() { "<p class=empty>None</p>".to_owned() } else { shown };
        let of = account.map_or_else(String::new, |named| format!("<p>Lines of {}.</p>", escape(&named.to_string())));
        self.feed_page(feed, filter, &(of + &table), &pages)
    }

    /// A log's page: its filter, then `body` and its links to more.
    fn feed_page(&self, feed: Feed, filter: &str, body: &str, pages: &str) -> String {
        format!(
            "<section class=card><h1>{}</h1>\
             <form method=get action=\"/admin\" class=find><input type=hidden name=view value={}>\
             <input name=q maxlength=99 value=\"{}\" placeholder=\"Account, address or any text\" aria-label=Filter><button class=quiet>Filter</button></form>\
             {body}<p class=pages>{pages}</p></section>",
            feed.title(),
            feed.code(),
            escape(filter),
        )
    }

    /// A line as the page shows it: a sign-up with its account's last
    /// address, a sign-in with its account's user name; an address of a
    /// known VPN or hosting network with its name (`networks`).
    fn annotated(&self, feed: Feed, text: &str) -> String {
        let network = match feed {
            Feed::SignIns => SignIn::of(text).and_then(|sign_in| sign_in.from).map_or_else(String::new, networks::note),
            Feed::SignUps | Feed::Game | Feed::Actions => String::new(),
        };
        self.with_account(feed, text) + &network
    }

    /// The sign-in lines as a table: when, who, from where (the address's
    /// country and known network with it) and what came of it. Nothing for
    /// no lines.
    fn sign_in_table<'a>(&self, lines: impl Iterator<Item = &'a Line>) -> String {
        let rows: String = lines
            .map(|line| {
                let Some(sign_in) = SignIn::of(&line.text) else {
                    return format!("<tr><td class=at>{}</td><td colspan=3>{}</td></tr>", escape(&line.at), escape(&line.text));
                };
                let who = match sign_in.who {
                    Who::Account(id) => self
                        .store
                        .account(id)
                        .map_or_else(|| format!("#{id}"), |account| player_link(id, &account.locked().login, "")),
                    Who::Name(name) => match self.store.account_id_by_name(name) {
                        Some(id) => player_link(id, name, ""),
                        None => escape(name),
                    },
                    Who::Nobody => "-".to_owned(),
                };
                let from = match sign_in.from {
                    Some(ip) => networks::address_html(ip) + if sign_in.relayed { "<br><small>through the relay</small>" } else { "" },
                    None => "-".to_owned(),
                };
                format!(
                    "<tr><td class=at>{}</td><td>{who}</td><td class=nowrap>{from}</td><td>{}</td></tr>",
                    escape(&line.at),
                    escape(&sign_in.outcome)
                )
            })
            .collect();
        if rows.is_empty() {
            return rows;
        }
        format!("<div class=scroll><table class=signins><tr><th>When</th><th>Player</th><th>Address</th><th>What</th></tr>{rows}</table></div>")
    }

    /// A sign-up line as a row: when, the new account, and the address it
    /// was last seen from (the log has none for a sign-up).
    fn sign_up_row(&self, line: &Line) -> String {
        let name = line.text.strip_prefix(SIGNED_UP).unwrap_or(&line.text).trim();
        let account = self.store.account_id_by_name(name).and_then(|id| Some((id, self.store.account(id)?.locked().last_ip)));
        let (who, from) = match account {
            Some((id, last_ip)) => (player_link(id, name, ""), last_ip.map_or_else(|| "never seen".to_owned(), networks::address_html)),
            None => (escape(name), "no such account now".to_owned()),
        };
        format!("<tr><td class=at>{}</td><td>{who}</td><td class=nowrap>{from}</td></tr>", escape(&line.at))
    }

    /// A sign-up line with its account's last address, a sign-in line with
    /// its account's user name.
    fn with_account(&self, feed: Feed, text: &str) -> String {
        let account = match feed {
            Feed::SignUps => text
                .strip_prefix(SIGNED_UP)
                .and_then(|login| self.store.account_id_by_name(login.trim())),
            Feed::SignIns => SignIn::of(text).and_then(|sign_in| match sign_in.who {
                Who::Account(id) => Some(id),
                Who::Name(_) | Who::Nobody => None,
            }),
            Feed::Game | Feed::Actions => None,
        };
        let Some(account) = account.and_then(|id| self.store.account(id)) else {
            return text.to_owned();
        };
        let account = account.locked();
        match feed {
            Feed::SignUps => match account.last_ip {
                Some(ip) => format!("{text} (#{}, last from {ip}{})", account.id, networks::note(ip)),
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
                        quick(admin, "kick", &[("kick_id", &format!("#{id}"))], "Take out of the match")
                    ),
                    None => "lobby".to_owned(),
                };
                format!(
                    "<tr><td class=nowrap>{}</td><td class=nowrap>{}</td><td>{playing}</td></tr>",
                    player_link(id, &login, &character),
                    last_ip.map_or_else(|| "never seen".to_owned(), networks::address_html),
                )
            })
            .collect();
        let players = if rows.is_empty() {
            "<p class=empty>Nobody</p>".to_owned()
        } else {
            format!("<div class=scroll><table><tr><th>Player</th><th>Address</th><th>Where</th></tr>{rows}</table></div>")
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
            "<p class=empty>None</p>".to_owned()
        } else {
            format!("<div class=scroll><table class=nowrap><tr><th>Map</th><th>Kind</th><th>Phase</th><th>Players</th><th>Played</th><th>Left</th></tr>{matches}</table></div>")
        };
        let left_out = missions_left_out(&self.game.missions_left_out);
        format!(
            "{left_out}<section class=card><h1>Online</h1>{players}<h2>Matches</h2>{matches}</section>"
        )
    }

    /// One player's page: the account, its bans and chat mute, its
    /// addresses and the other accounts last seen on them, and its lines in
    /// the logs.
    fn player(&self, lang: Lang, admin: &SignedIn, who: &str) -> String {
        let who = who.trim();
        // An address: the accounts last seen on it.
        if let Some(ip) = address(who) {
            return format!(
                "<section class=card><h1>{}</h1>{}</section>",
                networks::address_html(ip),
                self.accounts_on(&[ip], None)
            );
        }
        let found = self
            .resolve_account(who)
            .and_then(|named| self.store.account(named.id).map(|account| (named.id, account)).ok_or(Unresolved::NoMatch));
        let (id, account) = match found {
            Ok(found) => found,
            Err(unresolved) => {
                return format!(
                    "<section class=card><h1>Player</h1><p>{}</p></section>",
                    escape(&unresolved.to_string())
                );
            }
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
            .filter(|line| Feed::SignIns.names(&line.text, id, &login))
            .collect();
        let mut addresses: Vec<IpAddr> = last_ip.into_iter().collect();
        for line in &sign_ins {
            if let Some(ip) = SignIn::of(&line.text).and_then(|sign_in| sign_in.from)
                && !addresses.contains(&ip)
            {
                addresses.push(ip);
            }
        }
        let now = crate::unix_now();
        let ban = match self.store.account_ban(id) {
            Some(ban) => format!(
                "Banned {}. Note: {}. The player sees: {}. {}",
                escape(&ban_end(lang, &ban)),
                escape(&ban.reason),
                escape(ban.told.map_or("from the note", crate::ban_text)),
                quick(admin, "unban", &[("unban_user", &format!("#{id}"))], "Lift the ban")
            ),
            None => "Not banned".to_owned(),
        };
        let mute = match self.store.chat_ban(id).filter(|ban| ban.holds(now)) {
            Some(ban) => format!(
                "Chat muted {} ({}) {}",
                escape(&ban_end(lang, &ban)),
                escape(&ban.reason),
                quick(admin, "mute", &[("unmute_id", &format!("#{id}"))], "Lift the mute")
            ),
            None => "Chat not muted".to_owned(),
        };
        let address_bans: String = addresses
            .iter()
            .filter_map(|ip| self.store.ip_ban(*ip))
            .map(|ban| {
                format!(
                    "<br>Address {}{} banned {}. Note: {}. {}",
                    ban.net,
                    escape(&networks::note(ban.net.address)),
                    escape(&ban_end(lang, &ban.ban)),
                    escape(&ban.ban.reason),
                    quick(admin, "unban", &[("unban_user", &ban.net.to_string())], "Lift the ban")
                )
            })
            .collect();
        let playing = match self.store.matchmaking().seated_match(id) {
            Some(_) => format!(
                "in a match {}",
                quick(admin, "kick", &[("kick_id", &format!("#{id}"))], "Take out of the match")
            ),
            None if self.store.is_online(id) => "in the lobby".to_owned(),
            None => "offline".to_owned(),
        };
        let last = last_sign_in.map_or_else(
            || "unknown".to_owned(),
            |at| format!("{} {} UTC", date_utc(at), clock_utc(at)),
        );
        let reset = format!(
            "<form method=post action=\"/admin\" class=inline>{}<input type=hidden name=tab value=password>\
             <input type=hidden name=reset_user value=\"#{id}\"><button class=quiet>Reset password</button></form>",
            form_token(admin),
        );
        let actions: Vec<Line> = lines(Feed::Actions)
            .into_iter()
            .filter(|line| Feed::Actions.names(&line.text, id, &login))
            .collect();
        let game_lines = lines(Feed::Game);
        let holders = game_log::Holders::of(game_lines.iter().map(|line| line.text.as_str()));
        let reports: String = game_log::shown(
            game_lines
                .iter()
                .filter(|line| Feed::Game.names(&line.text, id, &login))
                .take(PLAYER_LINES)
                .map(|line| (line.at.as_str(), line.text.as_str())),
        )
        .iter()
        .map(|report| report.html(&holders))
        .collect();
        let reports = if reports.is_empty() { "<p class=empty>None</p>".to_owned() } else { reports };
        format!(
            "<section class=card><h1>{} <small>#{id}</small></h1>\
             <table><tr><th class=nowrap>User name</th><td>{}</td></tr><tr><th class=nowrap>Where</th><td>{playing}</td></tr>\
             <tr><th class=nowrap>Last sign-in</th><td>{}</td></tr><tr><th class=nowrap>Bans</th><td>{ban}<br>{mute}{address_bans}</td></tr></table>\
             <p>{reset}</p>\
             <h2>Addresses</h2>{}<h2>Sign-ins</h2>{}<h2>Admin actions</h2>{}<h2>Game logs</h2>{}</section>",
            escape(if character.is_empty() { &login } else { &character }),
            escape(&login),
            escape(&last),
            self.accounts_on(&addresses, Some(id)),
            match self.sign_in_table(sign_ins.iter().take(PLAYER_LINES)) {
                table if table.is_empty() => "<p class=empty>None</p>".to_owned(),
                table => table,
            },
            line_table(&actions),
            reports,
        )
    }

    /// Each address, and the accounts whose last sign-in came from it
    /// (`except` left out).
    fn accounts_on(&self, addresses: &[IpAddr], except: Option<u32>) -> String {
        if addresses.is_empty() {
            return "<p class=empty>None</p>".to_owned();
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
                    "<tr><td class=nowrap>{}{banned}</td><td>{}</td></tr>",
                    networks::address_html(*ip),
                    if others.is_empty() { "-".to_owned() } else { others.join(", ") }
                )
            })
            .collect();
        format!("<table><tr><th>Address</th><th>Other accounts last seen there</th></tr>{rows}</table>")
    }
}

/// A player as one link to their page: the user name, and the character
/// name when it differs.
/// The missions that the server does not offer, each with why. Nothing when it offers all of its folder.
fn missions_left_out(why: &[String]) -> String {
    if why.is_empty() {
        return String::new();
    }
    let lines: String = why.iter().map(|why| format!("<li>{}</li>", escape(why))).collect();
    format!("<section class=card><h1>Missions not offered</h1><ul>{lines}</ul></section>")
}

fn player_link(id: u32, login: &str, character: &str) -> String {
    let link = format!("<a href=\"/admin?view=player&amp;who={id}\">{}</a>", escape(login));
    if character.is_empty() || character.eq_ignore_ascii_case(login) {
        link
    } else {
        format!("{link} <small>{}</small>", escape(character))
    }
}

/// A player's lines of a log, the newest first.
fn line_table(lines: &[Line]) -> String {
    if lines.is_empty() {
        return "<p class=empty>None</p>".to_owned();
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
        let named = match self.resolve_account(request.field("kick_id")) {
            Ok(named) => named,
            Err(unresolved) => return unresolved.to_string(),
        };
        let (id, login) = (named.id, &named.login);
        match self.game.matches.remove_player(id) {
            Some(match_id) => {
                log::warn!(target: "admin", "Admin {who}: took account {login:?} ({id}) out of match {match_id:#x}");
                format!("{named} is taken out of match {match_id:#x}.")
            }
            None => format!("{named} is not in a match being played."),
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
        let named = match self.resolve_account(target) {
            Ok(named) => named,
            Err(unresolved) => return unresolved.to_string(),
        };
        let (id, login) = (named.id, named.login.clone());
        match self.store.set_role(id, role) {
            Err(RoleRefused::LastAdmin) => format!("{named} is the last admin: make another one first."),
            Err(RoleRefused::NoAccount) => "No such user.".to_owned(),
            Ok(changed) if changed.before == role => match role {
                Role::Admin => format!("{named} is an admin already."),
                Role::Player => format!("{named} is not an admin."),
            },
            Ok(changed) => {
                moderation::log_write(who, "admin role", &changed.written);
                match role {
                    Role::Admin => {
                        log::warn!(target: "admin", "Admin {who}: made account {login:?} ({id}) an admin");
                        format!("{named} is an admin now.")
                    }
                    Role::Player => {
                        self.admin.end_sessions_of(id);
                        log::warn!(target: "admin", "Admin {who}: account {login:?} ({id}) is no longer an admin");
                        format!("{named} is no longer an admin.")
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
                 <td><button class=quiet name=admin_off value=\"#{id}\">Remove</button></td></tr>",
                escape(login),
            )
        })
        .collect();
    format!(
        "<div class=\"panel p-admins\"><table><tr><th>Id</th><th>Admin</th><th></th></tr>{rows}</table>\
         <label for=admin-user>{}</label><input id=admin-user name=admin_user maxlength=99>\
         <button>Make admin</button></div>",
        crate::ACCOUNT_FIELD,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_missions_left_out_are_listed_with_why_and_nothing_stands_when_none_is() {
        assert_eq!(super::missions_left_out(&[]), "");
        let card = super::missions_left_out(&["the mission '<yard>' has nobody".to_owned()]);
        assert!(card.contains("<li>the mission '&lt;yard&gt;' has nobody</li>"), "{card}");
    }

    #[test]
    fn a_sign_in_line_reads_back_into_who_from_where_and_what_came_of_it() {
        let ip = |text: &str| text.parse::<IpAddr>().ok();
        let read = |text| SignIn::of(text).map(|sign_in| (sign_in.who, sign_in.from, sign_in.relayed, sign_in.outcome));
        assert_eq!(
            read("Sign-in: account=0x41e from 185.213.154.10:51000 session=0x158623b4, sent to the lobby at UDP 127.0.0.1:2235"),
            Some((Who::Account(0x41e), ip("185.213.154.10"), false, "signed in".to_owned()))
        );
        assert_eq!(
            read("Sign-in: account=0x1c6 from 198.51.100.4:54321 via relay 203.0.113.8 session=0x1, sent to the lobby at UDP 127.0.0.1:2235"),
            Some((Who::Account(0x1c6), ip("198.51.100.4"), true, "signed in".to_owned()))
        );
        assert_eq!(
            read("Sign-in of Bob from 198.51.100.4:54321 via relay 203.0.113.8 refused: WrongPassword"),
            Some((Who::Name("Bob"), ip("198.51.100.4"), true, "refused: WrongPassword".to_owned()))
        );
        assert_eq!(
            read("Sign-in of banned account Bob from 198.51.100.4:5 refused"),
            Some((Who::Name("Bob"), ip("198.51.100.4"), false, "banned account: refused".to_owned()))
        );
        assert_eq!(
            read("Sign-in of new user name Bob from 198.51.100.4:5: registration is closed"),
            Some((Who::Name("Bob"), ip("198.51.100.4"), false, "new user name: registration is closed".to_owned()))
        );
        assert_eq!(
            read("Sign-in of Bob from banned address 198.51.100.4:5 (198.51.100.0/24) refused"),
            Some((Who::Name("Bob"), ip("198.51.100.4"), false, "banned address: (198.51.100.0/24) refused".to_owned()))
        );
        assert_eq!(
            read("Sign-in from 198.51.100.4:5 refused: user name too long"),
            Some((Who::Nobody, ip("198.51.100.4"), false, "refused: user name too long".to_owned()))
        );
        assert_eq!(read("Sign-ins of games older than patch revision 90 are refused"), None);
    }
}
