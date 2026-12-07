//! Who may use the admin page: an account's [`Role`], kept with it (the
//! `accounts.role` column). An admin signs in to the page with the user
//! name and password of their game account; a banned admin cannot, and the
//! last admin cannot be made a player again.

use crate::{LockExt, Password, ResetWrite, SessionStore, UserName, password, unix_now};

/// What an account may do beyond playing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    Player,
    /// Signs in to the admin page.
    Admin,
}

impl Role {
    /// Its `accounts.role` value.
    pub(crate) fn column(self) -> &'static str {
        match self {
            Self::Player => "player",
            Self::Admin => "admin",
        }
    }

    /// The role of an `accounts.role` value (the column's check allows no
    /// other).
    pub(crate) fn of_column(text: &str) -> Option<Self> {
        [Self::Player, Self::Admin]
            .into_iter()
            .find(|role| role.column() == text)
    }
}

/// Why a role was not changed ([`SessionStore::set_role`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleRefused {
    NoAccount,
    /// It is the last admin: nobody could sign in to the page any more.
    LastAdmin,
}

/// A role changed: what it was, and whether the database has it.
#[derive(Debug)]
pub struct RoleChanged {
    pub before: Role,
    pub written: ResetWrite,
}

impl SessionStore {
    /// The admin page's sign-in: the account of `user_name` if it is an
    /// admin, not banned, and `digest` is what its game sends for its
    /// password ([`Self::sign_in_with_digest_from`]), checked against the
    /// same hash. An account whose password is not set yet is refused (only
    /// a game's sign-in sets it). An unknown name takes as long as a known
    /// one. The caller limits how often an address and a name may try.
    pub fn admin_sign_in(&self, user_name: &str, digest: &[u8]) -> Option<u32> {
        let account_id = user_name
            .parse::<UserName>()
            .ok()
            .and_then(|user_name| self.account_id_of(&user_name));
        let account = account_id.and_then(|id| self.account(id));
        let stored = account.as_ref().and_then(|account| match &account.locked().password {
            Password::Hash(hash) => Some(hash.clone()),
            Password::Unset | Password::Unclaimed { .. } => None,
        });
        let Some(stored) = stored else {
            static NOBODY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
            let hash = NOBODY.get_or_init(|| password::hash(b"nobody").unwrap_or_default());
            password::verify(hash, digest);
            return None;
        };
        let checked = password::is_sha1_digest(digest) && password::verify(&stored, digest);
        let account_id = account_id?;
        (checked && self.is_admin(account_id)).then_some(account_id)
    }

    /// Whether the account is an admin now: its role, and no ban holds.
    pub fn is_admin(&self, account_id: u32) -> bool {
        self.account(account_id).is_some_and(|account| {
            let account = account.locked();
            account.role == Role::Admin && account.ban_at(unix_now()).is_none()
        })
    }

    /// The admins, by id: id and user name.
    pub fn admins(&self) -> Vec<(u32, String)> {
        let accounts: Vec<_> = self.accounts.locked().values().cloned().collect();
        let mut admins: Vec<(u32, String)> = accounts
            .iter()
            .filter_map(|account| {
                let account = account.locked();
                (account.role == Role::Admin).then(|| (account.id, account.login.clone()))
            })
            .collect();
        admins.sort_unstable();
        admins
    }

    /// Give the account `role`, written at once. The last admin stays one.
    /// Role changes are one at a time (under the name lock), so two cannot
    /// both take the last two admins away.
    pub fn set_role(&self, account_id: u32, role: Role) -> Result<RoleChanged, RoleRefused> {
        let logins = self.logins.locked();
        let account = self.account(account_id).ok_or(RoleRefused::NoAccount)?;
        let before = account.locked().role;
        if before == Role::Admin && role != Role::Admin && self.admins().len() <= 1 {
            return Err(RoleRefused::LastAdmin);
        }
        account.locked().role = role;
        drop(logins);
        drop(account);
        self.mark_dirty(account_id);
        let written = self.write_now(account_id, &[]);
        Ok(RoleChanged { before, written })
    }

    /// The first admin, while there is none: the account of `user_name`
    /// (srp's `SRP_FIRST_ADMIN`, read at start). Once an admin exists it
    /// changes nothing. `Some` with the account made an admin.
    pub fn grant_first_admin(&self, user_name: &str) -> Option<(u32, ResetWrite)> {
        if !self.admins().is_empty() {
            return None;
        }
        let account_id = self.account_id_by_name(user_name)?;
        let changed = self.set_role(account_id, Role::Admin).ok()?;
        Some((account_id, changed.written))
    }
}
