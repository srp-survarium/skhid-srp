//! An account's rows in `g26_item_names` and `g26_loadout_names`: the names
//! it gave its weapons and armour, and its loadouts
//! (`super::super::item_names`). No row: the stock name.

use rusqlite::{Connection, params};
use survarium::v026g::lobby::presets::Loadout;

use crate::persist::PersistError;
use crate::v026g::account::Item;
use crate::v026g::item_names::{GivenName, ItemNames, LoadoutNames};

/// The schema step that adds the items' table.
pub(super) const MIGRATION: &str = "
    CREATE TABLE g26_item_names (
        account_id INTEGER NOT NULL REFERENCES g26_accounts(account_id) ON DELETE CASCADE,
        item_id    INTEGER NOT NULL,
        name       TEXT NOT NULL,
        PRIMARY KEY (account_id, item_id)
    );
    ";

/// The schema step that adds the loadouts' table: a row a loadout named,
/// `loadout` its number (1 to 5).
pub(super) const LOADOUTS_MIGRATION: &str = "
    CREATE TABLE g26_loadout_names (
        account_id INTEGER NOT NULL REFERENCES g26_accounts(account_id) ON DELETE CASCADE,
        loadout    INTEGER NOT NULL,
        name       TEXT NOT NULL,
        PRIMARY KEY (account_id, loadout)
    );
    ";

/// The account's names; a row whose name the rules no longer make (empty)
/// is the stock name.
pub(super) fn load(connection: &Connection, account_id: u32) -> Result<ItemNames, PersistError> {
    let mut statement = connection
        .prepare_cached("SELECT item_id, name FROM g26_item_names WHERE account_id = ?1")?;
    let rows = statement.query_map([account_id], |row| {
        Ok((row.get::<_, u32>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut names = ItemNames::default();
    for row in rows {
        let (item_id, name) = row?;
        names.set(item_id, GivenName::parse(&name));
    }
    Ok(names)
}

/// Replaces the account's names with those of the items it still owns.
pub(super) fn save(
    connection: &Connection,
    account_id: u32,
    names: &ItemNames,
    inventory: &[Item],
) -> Result<(), PersistError> {
    connection.execute("DELETE FROM g26_item_names WHERE account_id = ?1", [account_id])?;
    let mut statement = connection.prepare_cached(
        "INSERT INTO g26_item_names (account_id, item_id, name) VALUES (?1, ?2, ?3)",
    )?;
    for (item_id, name) in names.owned(inventory) {
        statement.execute(params![account_id, item_id, name.as_str()])?;
    }
    Ok(())
}

/// The account's loadouts' names; a row of no loadout, or whose name the
/// rules no longer make, is none.
pub(super) fn load_loadouts(connection: &Connection, account_id: u32) -> Result<LoadoutNames, PersistError> {
    let mut statement = connection
        .prepare_cached("SELECT loadout, name FROM g26_loadout_names WHERE account_id = ?1")?;
    let rows = statement.query_map([account_id], |row| {
        Ok((row.get::<_, u32>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut names = LoadoutNames::default();
    for row in rows {
        let (number, name) = row?;
        if let Some(loadout) = Loadout::from_number(number) {
            names.set(loadout, GivenName::parse(&name));
        }
    }
    Ok(names)
}

/// Replaces the account's loadouts' names.
pub(super) fn save_loadouts(
    connection: &Connection,
    account_id: u32,
    names: &LoadoutNames,
) -> Result<(), PersistError> {
    connection.execute("DELETE FROM g26_loadout_names WHERE account_id = ?1", [account_id])?;
    let mut statement = connection.prepare_cached(
        "INSERT INTO g26_loadout_names (account_id, loadout, name) VALUES (?1, ?2, ?3)",
    )?;
    for (loadout, name) in names.named() {
        statement.execute(params![account_id, loadout.number(), name.as_str()])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use survarium::v026g::dictionary::Dictionary;
    use survarium::v026g::lobby::presets::Loadout;

    use super::super::{GameRepository, SqliteGameRepository};
    use crate::v026g::account::Account;
    use crate::v026g::item_names::Renamable;
    use crate::v026g::rules;

    /// A name survives a reopen (a relog, a restart); one of an item sold
    /// is not kept. A loadout's name survives too.
    #[test]
    fn names_survive_a_reopen_and_go_with_their_items() {
        let path = std::env::temp_dir().join(format!(
            "item-names-{}-{:?}.db",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_file(&path);
        let mut account = Account::new("Namer");
        let dictionary = Dictionary::shared();
        let named: Vec<u32> = account
            .inventory
            .iter()
            .filter(|item| dictionary.item(item.dict_id).and_then(Renamable::of).is_some())
            .map(|item| item.item_id)
            .collect();
        rules::rename_item(&mut account, named[0], "перо").unwrap();
        rules::rename_item(&mut account, named[1], "feather").unwrap();
        let fifth = Loadout::from_number(5).unwrap();
        rules::rename_loadout(&mut account, fifth, "Bots");
        {
            let mut repository = SqliteGameRepository::open(&path).unwrap();
            repository.save(7, &account).unwrap();
        }
        let mut repository = SqliteGameRepository::open(&path).unwrap();
        assert_eq!(repository.load_all().unwrap(), vec![(7, account.clone())]);
        // The second item sold: its name goes at the next save.
        account.inventory.retain(|item| item.item_id != named[1]);
        repository.save(7, &account).unwrap();
        let loaded = repository.load_all().unwrap().remove(0).1;
        assert_eq!(loaded.item_names.get(named[0]).unwrap().as_str(), "перо");
        assert_eq!(loaded.item_names.get(named[1]), None);
        assert_eq!(loaded.loadout_names.get(fifth).unwrap().as_str(), "Bots");
        drop(repository);
        let _ = std::fs::remove_file(&path);
    }
}
