//! An account's row in `g26_animation_sets`: the animation set it chose in
//! the lobby (`docs/notes/weapon-handling-021.md`). No row: 0.26g's, every
//! account's of before.

use rusqlite::{Connection, OptionalExtension, params};
use srp_modifier_kinds::AnimationSet;

use crate::persist::PersistError;

/// The schema step that adds the table.
pub(super) const MIGRATION: &str = "
    CREATE TABLE g26_animation_sets (
        account_id    INTEGER PRIMARY KEY REFERENCES g26_accounts(account_id) ON DELETE CASCADE,
        animation_set INTEGER NOT NULL CHECK(animation_set BETWEEN 1 AND 255)
    );
    ";

/// The account's animation set: 0.26g's for none kept.
pub(super) fn load(connection: &Connection, account_id: u32) -> Result<AnimationSet, PersistError> {
    let kept: Option<u8> = connection
        .query_row(
            "SELECT animation_set FROM g26_animation_sets WHERE account_id = ?1",
            [account_id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(code) = kept else {
        return Ok(AnimationSet::V026);
    };
    AnimationSet::of_code(code)
        .ok_or_else(|| PersistError::BadRow(account_id, format!("animation set {code}")))
}

/// Replaces the account's animation set; 0.26g's keeps no row.
pub(super) fn save(
    connection: &Connection,
    account_id: u32,
    animations: AnimationSet,
) -> Result<(), PersistError> {
    if animations == AnimationSet::V026 {
        connection.execute("DELETE FROM g26_animation_sets WHERE account_id = ?1", [account_id])?;
        return Ok(());
    }
    connection.execute(
        "INSERT INTO g26_animation_sets (account_id, animation_set) VALUES (?1, ?2)
         ON CONFLICT(account_id) DO UPDATE SET animation_set = excluded.animation_set",
        params![account_id, animations.code()],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{GameRepository, SqliteGameRepository, offline};
    use super::*;
    use crate::v026g::account::Account;

    #[test]
    fn a_chosen_set_survives_a_reopen_and_the_offline_copy() {
        let path = std::env::temp_dir().join(format!(
            "animation-sets-{}-{:?}.db",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_file(&path);
        let mut account = Account::new("Sets");
        assert_eq!(account.animations, AnimationSet::V026);
        account.animations = AnimationSet::V021;
        {
            let mut repository = SqliteGameRepository::open(&path).unwrap();
            repository.save(7, &account).unwrap();
        }
        let mut repository = SqliteGameRepository::open(&path).unwrap();
        assert_eq!(repository.load_all().unwrap(), vec![(7, account.clone())]);
        // srp_offline plays on a copy of the account, its choice in it.
        let copy = offline::account_copy(&account).unwrap();
        assert_eq!(offline::read_account_copy(&copy).unwrap().animations, AnimationSet::V021);
        // 0.26g's again: no row.
        account.animations = AnimationSet::V026;
        repository.save(7, &account).unwrap();
        assert_eq!(repository.load_all().unwrap(), vec![(7, account)]);
        drop(repository);
        let connection = Connection::open(&path).unwrap();
        let rows: u32 = connection
            .query_row("SELECT COUNT(*) FROM g26_animation_sets", [], |row| row.get(0))
            .unwrap();
        assert_eq!(rows, 0);
        drop(connection);
        let _ = std::fs::remove_file(&path);
    }
}
