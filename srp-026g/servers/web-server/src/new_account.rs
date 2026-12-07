//! The admin's new account (`docs/notes/password-reset.md`): an account
//! made from the page, whether sign-ups are open or not, with the password
//! the admin gives (`SessionStore::set_first_password`) or none: then the
//! player's first sign-in with its user name sets it, as after a reset
//! (`SessionStore::create_account`). An account nobody signs in to within
//! `session::UNCLAIMED_LIMIT` signs in no more; the panel lists them.

use session::v026g::moderation::{AdminAction, clean_reason};
use session::v026g::names::Nickname;
use session::{CreateAccountError, NewAccount, UNCLAIMED_LIMIT, UserName};

use crate::{Lang, Request, Web, clock_utc, date_utc, escape, moderation, unix_now};

impl Web {
    /// The New account tab's form: the user name, the shown name (empty:
    /// as a registration makes it) and the reason. Audited and logged.
    pub(crate) fn admin_new_account(&self, request: &Request, peer: &str) -> String {
        let lang = request.lang;
        let login = request.field("new_login");
        let name = request.field("new_name").trim();
        let reason = request.field("new_reason");
        let password = request.field("new_password");
        if login.is_empty() && name.is_empty() && reason.is_empty() {
            return String::new();
        }
        let name = if name.is_empty() {
            None
        } else {
            let Ok(name) = Nickname::parse(name) else {
                return lang.t("Invalid nickname: at least 3 characters, at most 63 UTF-8 bytes, no spaces or control characters.");
            };
            Some(name)
        };
        let Some(reason) = clean_reason(reason) else {
            return lang.t("A reason is required.");
        };
        // The user name as sign-in takes it.
        let Ok(login) = login.parse::<UserName>() else {
            return lang.t("A user name: 1 to 99 bytes, no control or invisible characters.");
        };
        // What the 0.26g client sends for a password: the SHA-1 of its bytes,
        // in lower-case hex (`SessionStore::sign_in_with_digest_from`). Plain
        // ASCII only: the game's own code page decides other letters' bytes.
        let digest = if password.is_empty() {
            None
        } else if password.len() <= 64 && password.bytes().all(|b| b.is_ascii_graphic()) {
            Some(crate::admin_auth::client_digest(password))
        } else {
            return "A password: 1 to 64 plain ASCII characters, no spaces (or empty: the first sign-in sets it).".to_owned();
        };
        let made = match self.store.create_account(&login, name.as_ref()) {
            Ok(made) => made,
            Err(CreateAccountError::UserNameTaken) => {
                return lang.t("An account signs in with that user name already.");
            }
            Err(CreateAccountError::NameTaken) => {
                return lang.t("That nickname or a Cyrillic/Latin lookalike is already taken.");
            }
        };
        let NewAccount {
            id,
            login,
            name,
            until,
            written,
        } = made;
        // With a password the account is the player's at once; else its
        // first sign-in before `until` sets one.
        let claimed = digest.is_some_and(|digest| self.store.set_first_password(id, digest.as_bytes()));
        let state = if claimed {
            "with its password".to_owned()
        } else {
            format!("unclaimed until {until}")
        };
        let action = AdminAction {
            at: unix_now(),
            admin: peer.to_owned(),
            account_id: id,
            account: name.clone(),
            kind: "account".to_owned(),
            change: "account made".to_owned(),
            reason,
            before: String::new(),
            after: format!("{login}, {state}"),
        };
        log::warn!(target: "admin",
            "Admin {peer}: made account {id} {login:?} shown as {name:?}, {state}; reason {:?}",
            action.reason,
        );
        let audit = self.game.accounts.write_admin(id, action);
        moderation::log_write(peer, "new account", &written);
        moderation::log_write(peer, "new account audit", &audit);
        let made = if claimed {
            format!("Account #{id} made: user name {login}, shown as {name}, with the password given.")
        } else {
            let at = format!("{} {}", date_utc(until), clock_utc(until));
            lang.tf("Account #{account_id} made: user name {login}, shown as {name}. Its first sign-in sets the password; unused, it expires at {at} UTC.", &[("account_id", &id), ("login", &login), ("name", &name), ("at", &at)])
        };
        made + &moderation::written_note(lang, &written) + &moderation::written_note(lang, &audit)
    }
}

/// The New account tab's panel, with the accounts made that nobody signed
/// in to yet.
pub(crate) fn panel(lang: Lang, view: &crate::AdminView) -> String {
    let now = unix_now();
    let rows: String = view
        .unclaimed
        .iter()
        .map(|(id, login, name, until)| {
            let until = *until;
            let at = format!("{} {}", date_utc(until), clock_utc(until));
            let state = if now < until {
                lang.tf("until {0} UTC", &[("0", &at)])
            } else {
                lang.tf("expired {0} UTC", &[("0", &at)])
            };
            format!(
                "<tr><td>{id}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                escape(login),
                escape(name),
                escape(&state)
            )
        })
        .collect();
    let waiting = if rows.is_empty() {
        String::new()
    } else {
        format!(
            "<p>{}</p><div class=scroll><table><tr><th>{}</th><th>{}</th><th>{}</th><th></th></tr>{rows}</table></div>",
            lang.t("Not signed in yet"),
            lang.t("Account id"),
            lang.tc("sign-in", "User name"),
            lang.t("Character"),
        )
    };
    let hours = UNCLAIMED_LIMIT.as_secs() / 3600;
    let note = format!("Makes the account even while sign-ups are closed. With a password (plain ASCII), the player signs in with it. Without one, the player's first sign-in with this user name sets it; unused for {hours} hours, it expires and nobody can sign in to it.");
    format!(
        "<div class=\"panel p-new\">\
         <label for=new-login>{}</label><input id=new-login name=new_login maxlength=99>\
         <label for=new-name>{}</label><input id=new-name name=new_name maxlength=63>\
         <label for=new-password>Password (empty: the first sign-in sets it)</label><input id=new-password name=new_password type=password maxlength=64 autocomplete=new-password>\
         <label for=new-reason>{}</label><input id=new-reason name=new_reason maxlength=300>\
         <p><small>{}</small></p><button>{}</button>{waiting}</div>",
        lang.t("User name the player will sign in with"),
        lang.t("Shown name (empty: from the user name)"),
        lang.t("Reason (admin history only)"),
        note,
        lang.t("Create"),
    )
}
