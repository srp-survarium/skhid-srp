//! The dry run of `items_rules::replace_retired_rolls`: what srp's next start
//! would replace in a copy of srp.db, with the server game data it will run on.
//!
//! ```text
//! cargo run --release -p session --example retired-rolls -- <srp.db> <server-game-data.db>
//! ```
//!
//! The file given is never written: it is copied into a temporary folder,
//! which is brought to this srp's schema and read there.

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
        eprintln!("usage: retired-rolls <srp.db> <server-game-data.db>");
        return ExitCode::FAILURE;
    };
    if let Err(error) = game_data::init_from(&PathBuf::from(data)) {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    let dir = std::env::temp_dir().join(format!("retired-rolls-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temporary folder");
    let copy = dir.join("srp.db");
    std::fs::copy(db, &copy).expect("the copy");
    let accounts = SqliteGameRepository::open(&copy)
        .and_then(|mut repository| repository.load_all())
        .expect("the accounts");
    let _ = std::fs::remove_dir_all(&dir);

    let dictionary = Dictionary::shared();
    let (mut players, mut items, mut refused) = (0, 0, 0);
    let mut by_item: BTreeMap<(String, u32, u32), usize> = BTreeMap::new();
    for (account_id, mut account) in accounts {
        match items_rules::replace_retired_rolls(&mut account) {
            Ok(replaced) if replaced.is_empty() => {}
            Ok(replaced) => {
                players += 1;
                let mut ids: Vec<u32> = replaced.iter().map(|change| change.item_id).collect();
                ids.dedup();
                items += ids.len();
                for items_rules::Replaced { item_id, old, new } in replaced {
                    let name = account
                        .item(item_id)
                        .and_then(|item| dictionary.item(item.dict_id))
                        .map_or_else(|| "?".into(), |entry| entry.name.clone());
                    *by_item.entry((name, old, new)).or_default() += 1;
                }
            }
            Err((item_id, why)) => {
                refused += 1;
                println!("REFUSED account {account_id} item {item_id}: {why}");
            }
        }
    }
    for ((name, old, new), count) in &by_item {
        println!("{count:5}  {name}  {old} -> {new}");
    }
    println!("{items} item(s) of {players} player(s) changed; {refused} account(s) refused");
    if refused > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
