//! The dry run of `items_rules::replace_retired_rolls`: what srp's next start
//! would replace in a copy of srp.db, with the server game data it will run on,
//! then the start's whole load of that copy (`GameAccounts::with_repository`:
//! the check of what the data lacks, the replacements, the repairs).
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
use session::v026g::{Account, GameAccounts};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::game_data;
use survarium::v026g::modifications::{MAX_RANK, Modifications};
use survarium::v026g::retired_rolls;

/// The items of `account` whose own modifications hold a kind twice.
fn twice(account: &Account) -> usize {
    let table = Modifications::shared();
    account
        .inventory
        .iter()
        .filter(|item| {
            let mut kinds: Vec<u8> = items_rules::own_modifications(item)
                .iter()
                .filter_map(|&id| table.modification(id).map(|row| row.kind))
                .collect();
            let all = kinds.len();
            kinds.sort_unstable();
            kinds.dedup();
            kinds.len() != all
        })
        .count()
}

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

    let dictionary = Dictionary::shared();
    let (mut players, mut items, mut refused) = (0, 0, 0);
    let mut by_item: BTreeMap<(String, u32, Option<u32>), usize> = BTreeMap::new();
    // Own bonuses of a removed kind: replaced or taken off; the items that
    // held one among MAX_RANK (gold), and those of them that still hold
    // MAX_RANK; the waiting offers of items that held or were offered one.
    let (mut kind_replaced, mut kind_taken_off) = (0, 0);
    let (mut gold_before, mut gold_after) = (0, 0);
    let (mut offers, mut offers_kept, mut doubled) = (0, 0, 0);
    for (account_id, mut account) in accounts {
        // The start makes a retired copy its plain item first: its rolls are judged on that.
        items_rules::retired_items_to_plain(&mut account);
        let before = account.clone();
        let replaced = match items_rules::replace_retired_rolls(&mut account) {
            Ok(replaced) => replaced,
            Err((item_id, why)) => {
                refused += 1;
                println!("REFUSED account {account_id} item {item_id}: {why}");
                continue;
            }
        };
        for item in &before.inventory {
            let own = items_rules::own_modifications(item);
            let holds = own.iter().any(|&id| retired_rolls::of_removed_kind(id));
            let after = account.item(item.item_id).expect("the item");
            if holds && own.len() >= MAX_RANK {
                gold_before += 1;
                gold_after += usize::from(items_rules::rank(after) >= MAX_RANK);
            }
            if let Some((_, choices)) = item.reroll.offer
                && (holds || choices.ids().iter().any(|&id| retired_rolls::of_removed_kind(id)))
            {
                offers += 1;
                offers_kept += usize::from(after.reroll.offer.is_some());
            }
        }
        doubled += twice(&account);
        if replaced.is_empty() {
            continue;
        }
        players += 1;
        let mut ids: Vec<u32> = replaced.iter().map(|change| change.item_id).collect();
        ids.dedup();
        items += ids.len();
        for items_rules::Replaced { item_id, old, new } in replaced {
            if retired_rolls::of_removed_kind(old) {
                match new {
                    Some(_) => kind_replaced += 1,
                    None => kind_taken_off += 1,
                }
            }
            let name = account
                .item(item_id)
                .and_then(|item| dictionary.item(item.dict_id))
                .map_or_else(|| "?".into(), |entry| entry.name.clone());
            *by_item.entry((name, old, new)).or_default() += 1;
        }
    }
    for ((name, old, new), count) in &by_item {
        let new = new.map_or_else(|| "taken off".to_owned(), |new| new.to_string());
        println!("{count:5}  {name}  {old} -> {new}");
    }
    println!("{items} item(s) of {players} player(s) changed; {refused} account(s) refused");
    println!(
        "removed kinds: {kind_replaced} bonus(es) replaced, {kind_taken_off} taken off (no kind \
         left); {gold_before} item(s) held one among {MAX_RANK} bonuses (gold, which removal \
         alone would take), {gold_after} of them still hold {MAX_RANK}; {offers} waiting offer(s) \
         of such items drawn again, {offers_kept} still waiting; {doubled} item(s) hold a kind \
         twice"
    );

    // The start itself, on the copy.
    let started = SqliteGameRepository::open(&copy)
        .and_then(|repository| GameAccounts::with_repository(Box::new(repository)));
    let _ = std::fs::remove_dir_all(&dir);
    match started {
        Ok(store) => println!("the start loads the copy: {} account(s)", store.len()),
        Err(error) => {
            println!("the start REFUSES the copy: {error}");
            refused += 1;
        }
    }
    if refused > 0 || doubled > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
