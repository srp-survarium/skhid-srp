//! A nickname change (`49 03` check, `49 04` change;
//! `docs/notes/lobby_requests.md` §2.1, §4.1).
//!
//! The lobby's rename window (`MessageEnterName`) checks a name as it is
//! typed (`49 03`, answered `83 49 03 <name> <ok> [reason]`) and sends
//! `49 04 <name> <u32>`. The u32 was the item id of the rename voucher the
//! player paid with, or 0 for money (`change_player_nickname(name,
//! radioButtonPremium.selected ? 0 : voucherId)`; PROVEN): the vouchers are
//! gone (the owner, 2026-11-08: "for renames remove rename ticket too"), so
//! the price in silver is 0x8D's fourth value
//! (`root.set_change_name_cost`), and the u32 is not kept. The answer is
//! `83 49 04 0` (no voucher taken). The new name itself reaches the client
//! in `8F`.
//!
//! What a name is in srp: an account signs in with its **login** (the
//! user name it registered, `crate::Account::login`) and is shown by its
//! **name** (`crate::Account::name`, copied to the 0.26g account), which
//! starts as the login's part before an `@`. A rename changes the name
//! only: the sign-in is not touched. [choice] A new name must be shown by
//! no other account and be no other account's login (so nobody can pose as
//! the owner of a login). The shared store serializes registration and
//! renaming, rechecking availability before charging. Renames are free
//! unless the operator sets a silver price with `SRP_RENAME_COST`.

use super::account::{Account, cap_name};
use super::premium::Settings;

/// A nickname that fits the client's buffers and holds no blank or unprintable
/// character ([`crate::client_text::is_unprintable`]).
pub struct Nickname(String);

impl Nickname {
    pub fn parse(name: &str) -> Result<Self, survarium::v026g::lobby::NameRefusal> {
        use survarium::v026g::lobby::{NameRefusal, limits};
        if name.chars().count() < 3 {
            return Err(NameRefusal::Short);
        }
        if name.chars().any(char::is_whitespace) {
            return Err(NameRefusal::Space);
        }
        if name
            .chars()
            .any(|c| crate::client_text::is_unprintable(c) || c == char::REPLACEMENT_CHARACTER)
        {
            return Err(NameRefusal::WrongSymbol);
        }
        if name.len() > limits::NAME {
            return Err(NameRefusal::Pattern);
        }
        Ok(Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why a rename is refused once the name itself is good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenameError {
    Taken,
    NoAccount,
    NotEnoughMoney,
}

impl RenameError {
    /// The game's own text for the refusal.
    pub fn text_key(&self) -> &'static str {
        match self {
            Self::Taken | Self::NoAccount => "st_change_name_error",
            Self::NotEnoughMoney => "st_not_enougth_money",
        }
    }
}

/// `49 04`: pay for the rename in silver and take the name (cut to what the
/// client's buffers hold). Returns the silver paid. The caller has checked
/// the name.
pub(crate) fn rename(
    account: &mut Account,
    settings: &Settings,
    name: &str,
) -> Result<u32, RenameError> {
    if account.generic_money < settings.rename_cost {
        return Err(RenameError::NotEnoughMoney);
    }
    account.generic_money -= settings.rename_cost;
    account.name = cap_name(name);
    Ok(settings.rename_cost)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nickname_parsing_preserves_the_wire_validation_rules() {
        use survarium::v026g::lobby::NameRefusal;
        for (name, refusal) in [
            ("ab", NameRefusal::Short),
            ("a b", NameRefusal::Space),
            ("ab\u{0001}", NameRefusal::WrongSymbol),
            ("ab\u{fffd}", NameRefusal::WrongSymbol),
            ("ab\u{200b}", NameRefusal::WrongSymbol),
        ] {
            assert_eq!(Nickname::parse(name).err(), Some(refusal));
        }
        assert_eq!(Nickname::parse(&"я".repeat(32)).err(), Some(NameRefusal::Pattern));
        assert_eq!(Nickname::parse("Сталкер").unwrap().as_str(), "Сталкер");
    }

    #[test]
    fn a_rename_is_free_by_default_even_with_no_silver() {
        let mut account = Account::new("Alice");
        account.generic_money = 0;
        assert_eq!(rename(&mut account, &Settings::default(), "Alisa"), Ok(0));
        assert_eq!(account.name, "Alisa");
        assert_eq!(account.generic_money, 0);
    }

    #[test]
    fn a_configured_rename_price_is_paid_in_silver() {
        let settings = Settings {
            rename_cost: 25_000,
            ..Settings::default()
        };
        let mut account = Account::new("Alice");
        account.generic_money = settings.rename_cost + 5_000;
        assert_eq!(rename(&mut account, &settings, "Alisa"), Ok(settings.rename_cost));
        assert_eq!(
            (account.name.as_str(), account.generic_money),
            ("Alisa", 5_000)
        );
        // Not the silver for a second one: refused, the name stays.
        assert_eq!(
            rename(&mut account, &settings, "Alice"),
            Err(RenameError::NotEnoughMoney)
        );
        assert_eq!(account.name, "Alisa");
        // The name is cut to the client's buffer.
        account.generic_money = settings.rename_cost;
        rename(&mut account, &settings, &"x".repeat(100)).unwrap();
        assert_eq!(account.name.len(), 63);
    }

    #[test]
    fn the_refusal_has_the_games_text() {
        assert_eq!(
            RenameError::NotEnoughMoney.text_key(),
            "st_not_enougth_money"
        );
    }
}
