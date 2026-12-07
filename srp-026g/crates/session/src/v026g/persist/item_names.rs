//! An account's rows in `g26_item_names`: the names it gave its weapons
//! (`super::super::item_names`). No row: the stock name.

use rusqlite::{Connection, params};

use crate::persist::PersistError;
use crate::v026g::account::Item;
use crate::v026g::item_names::{ItemName, ItemNames};

/// The schema step that adds the table.
pub(super) const MIGRATION: &str = "
    CREATE TABLE g26_item_names (
        account_id INTEGER NOT NULL REFERENCES g26_accounts(account_id) ON DELETE CASCADE,
        item_id    INTEGER NOT NULL,
        name       TEXT NOT NULL,
        PRIMARY KEY (account_id, item_id)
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
        names.set(item_id, ItemName::parse(&name));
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

#[cfg(test)]
mod tests {
    use super::super::{GameRepository, SqliteGameRepository};
    use crate::v026g::account::Account;
    use crate::v026g::rules;

    /// A name survives a reopen (a relog, a restart); one of an item sold
    /// is not kept.
    #[test]
    fn names_survive_a_reopen_and_go_with_their_items() {
        let path = std::env::temp_dir().join(format!(
            "item-names-{}-{:?}.db",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_file(&path);
        let mut account = Account::new("Namer");
        let weapons: Vec<u32> = account
            .inventory
            .iter()
            .filter(|item| crate::v026g::items_rules::is_weapon(item.dict_id))
            .map(|item| item.item_id)
            .collect();
        rules::rename_item(&mut account, weapons[0], "перо").unwrap();
        rules::rename_item(&mut account, weapons[1], "feather").unwrap();
        {
            let mut repository = SqliteGameRepository::open(&path).unwrap();
            repository.save(7, &account).unwrap();
        }
        let mut repository = SqliteGameRepository::open(&path).unwrap();
        assert_eq!(repository.load_all().unwrap(), vec![(7, account.clone())]);
        // The second weapon sold: its name goes at the next save.
        account.inventory.retain(|item| item.item_id != weapons[1]);
        repository.save(7, &account).unwrap();
        let loaded = repository.load_all().unwrap().remove(0).1;
        assert_eq!(loaded.item_names.get(weapons[0]).unwrap().as_str(), "перо");
        assert_eq!(loaded.item_names.get(weapons[1]), None);
        drop(repository);
        let _ = std::fs::remove_file(&path);
    }
}
