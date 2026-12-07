//! The dry run of `items_rules::retired_items_to_plain`: what srp's next
//! start would make of the owned copies no longer in the game, in a copy of
//! srp.db, with the server game data it will run on.
//!
//! ```text
//! cargo run --release -p session --example retired-items -- <srp.db> <server-game-data.db>
//! ```
//!
//! The file given is never written: it is copied into a temporary folder,
//! which is brought to this srp's schema and read there. Each account then
//! goes through the start's other steps on the item (`replace_retired_rolls`
//! and the repairs), and what those would take off a made item is printed.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use session::v026g::items_rules;
use session::v026g::persist::{GameRepository, SqliteGameRepository};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::game_data;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [db, data] = &args[..] else {
        eprintln!("usage: retired-items <srp.db> <server-game-data.db>");
        return ExitCode::FAILURE;
    };
    if let Err(error) = game_data::init_from(&PathBuf::from(data)) {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    let dir = std::env::temp_dir().join(format!("retired-items-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temporary folder");
    let copy = dir.join("srp.db");
    std::fs::copy(db, &copy).expect("the copy");
    let accounts = SqliteGameRepository::open(&copy)
        .and_then(|mut repository| repository.load_all())
        .expect("the accounts");
    let _ = std::fs::remove_dir_all(&dir);

    let dictionary = Dictionary::shared();
    let name = |dict_id: u16| dictionary.item(dict_id).map_or("?", |item| item.name.as_str());
    let (mut players, mut items, mut both, mut kept_kits, mut again, mut refused) = (0, 0, 0, 0, 0, 0);
    let mut by_item: BTreeMap<(u16, u16), (usize, usize)> = BTreeMap::new();
    let mut taken_off: BTreeMap<&'static str, usize> = BTreeMap::new();
    for (account_id, mut account) in accounts {
        let plain_owned: Vec<u16> = account.inventory.iter().map(|item| item.dict_id).collect();
        let worn: Vec<u32> = account
            .kits
            .iter()
            .flat_map(|kit| kit.slots.iter().flatten().map(|slot| slot.item_id))
            .collect();
        let made = items_rules::retired_items_to_plain(&mut account);
        if made.is_empty() {
            continue;
        }
        players += 1;
        items += made.len();
        if !items_rules::retired_items_to_plain(&mut account).is_empty() {
            again += 1;
        }
        for change in &made {
            let modded = account
                .item(change.item_id)
                .is_some_and(|item| !item.modifications.is_empty() || !item.upgrades.is_empty());
            let entry = by_item.entry((change.old, change.new)).or_default();
            entry.0 += 1;
            entry.1 += usize::from(modded);
            if plain_owned.contains(&change.new) {
                both += 1;
            }
            if worn.contains(&change.item_id) {
                kept_kits += 1;
            }
        }
        let before = account.clone();
        if let Err((item_id, why)) = items_rules::replace_retired_rolls(&mut account) {
            refused += 1;
            println!("REFUSED account {account_id} item {item_id}: {why}");
            continue;
        }
        account.uncover_kits();
        account.merge_pockets();
        account.repair();
        for (host, record, why) in items_rules::upgrades_taken_off(&before, &account) {
            if made.iter().any(|change| change.item_id == host) {
                println!("account {account_id}: item {host}: upgrade dict {} taken off: {why}", record.a);
                *taken_off.entry(why).or_default() += 1;
            }
        }
        for change in &made {
            let worn_after = account
                .kits
                .iter()
                .any(|kit| kit.slots.iter().flatten().any(|slot| slot.item_id == change.item_id));
            if worn.contains(&change.item_id) && !worn_after {
                println!("account {account_id}: item {} taken out of its kit", change.item_id);
            }
        }
    }
    for ((old, new), (count, modded)) in &by_item {
        println!("{count:4}  {} ({old}) -> {} ({new}); {modded} with modifications or upgrades", name(*old), name(*new));
    }
    println!(
        "{items} item(s) of {players} player(s) made plain; {both} of an account that owned the \
         plain item too; {kept_kits} in a kit; {} upgrade(s) taken off; {again} account(s) changed \
         by a second run; {refused} account(s) refused",
        taken_off.values().sum::<usize>()
    );
    if refused > 0 || again > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
