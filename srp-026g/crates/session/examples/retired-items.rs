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
//! Per copy: its items and accounts, and its look (a retired copy's own
//! camouflage) given and put on. Then the look given once after the start
//! (`looks_once::MP7_LEGEND`, `GameAccounts::give_look_once`): to how many
//! of its listed accounts, and how many own it already or are not there.
//! Last the match history's rows the start makes plain once
//! (`persist::history::retired_to_plain`): per copy, its matches and rows.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use session::v026g::items_rules;
use session::v026g::looks_once::{self, LookGrant};
use session::v026g::persist::history::CopyToPlain;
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
    let wal = PathBuf::from(format!("{db}-wal"));
    if wal.exists() {
        std::fs::copy(&wal, dir.join("srp.db-wal")).expect("the copy's log");
    }
    let dictionary = Dictionary::shared();
    let mut repository = SqliteGameRepository::open(&copy).expect("the copy opens");
    let accounts = repository.load_all().expect("the accounts");
    let started = std::time::Instant::now();
    let history = repository
        .history_retired_to_plain_once(&CopyToPlain::of(dictionary))
        .expect("the history's rows made plain");
    let took = started.elapsed();
    drop(repository);
    let _ = std::fs::remove_dir_all(&dir);

    let name = |dict_id: u16| dictionary.item(dict_id).map_or("?", |item| item.name.as_str());
    let (mut players, mut items, mut both, mut kept_kits, mut again, mut refused) = (0, 0, 0, 0, 0, 0);
    let (mut replaced_rolls, mut lost_upgrades) = (0, 0);
    // By (copy, plain): items, accounts, items with modifications or upgrades.
    let mut by_item: BTreeMap<(u16, u16), (usize, usize, usize)> = BTreeMap::new();
    // By look: accounts given it, given anew, items it went on, accounts it went on none of.
    let mut by_look: BTreeMap<u16, (usize, usize, usize, usize)> = BTreeMap::new();
    let grant = &looks_once::MP7_LEGEND;
    let grant_look = grant.look_in(dictionary).expect("the game data has the look given once");
    let mut listed = grant.accounts();
    // Given, owned already.
    let (mut grant_given, mut grant_owned) = (0, 0);
    for (account_id, mut account) in accounts {
        let plain_owned: Vec<u16> = account.inventory.iter().map(|item| item.dict_id).collect();
        let worn: Vec<u32> = account
            .kits
            .iter()
            .flat_map(|kit| kit.slots.iter().flatten().map(|slot| slot.item_id))
            .collect();
        let retirement = items_rules::retired_items_to_plain(&mut account);
        if let Some(at) = listed.iter().position(|&listed| listed == account_id) {
            listed.swap_remove(at);
            match LookGrant::give(&mut account.clone(), grant_look) {
                Some(_) => grant_given += 1,
                None => grant_owned += 1,
            }
        }
        if retirement.is_empty() {
            continue;
        }
        let made = &retirement.made;
        for look in &retirement.looks {
            let entry = by_look.entry(look.dict_id).or_default();
            entry.0 += 1;
            entry.1 += usize::from(!look.owned);
            entry.2 += look.worn_by.len();
            entry.3 += usize::from(look.worn_by.is_empty());
        }
        let mut copies: Vec<(u16, u16)> = made.iter().map(|change| (change.old, change.new)).collect();
        copies.sort_unstable();
        copies.dedup();
        for copy in copies {
            by_item.entry(copy).or_default().1 += 1;
        }
        players += 1;
        items += made.len();
        if !items_rules::retired_items_to_plain(&mut account).is_empty() {
            again += 1;
        }
        for change in made {
            let modded = account
                .item(change.item_id)
                .is_some_and(|item| !item.modifications.is_empty() || !item.upgrades.is_empty());
            let entry = by_item.entry((change.old, change.new)).or_default();
            entry.0 += 1;
            entry.2 += usize::from(modded);
            if plain_owned.contains(&change.new) {
                both += 1;
            }
            if worn.contains(&change.item_id) {
                kept_kits += 1;
            }
        }
        let before = account.clone();
        match items_rules::replace_retired_rolls(&mut account) {
            Err((item_id, why)) => {
                refused += 1;
                println!("REFUSED account {account_id} item {item_id}: {why}");
                continue;
            }
            Ok(replaced) => {
                for change in replaced.iter().filter(|change| made.iter().any(|made| made.item_id == change.item_id)) {
                    println!("account {account_id}: item {}: modification {} -> {:?}", change.item_id, change.old, change.new);
                    replaced_rolls += 1;
                }
            }
        }
        account.uncover_kits();
        account.merge_pockets();
        account.repair();
        for (host, record, why) in items_rules::upgrades_taken_off(&before, &account) {
            if made.iter().any(|change| change.item_id == host) {
                println!("account {account_id}: item {host}: upgrade dict {} taken off: {why}", record.a);
                lost_upgrades += 1;
            }
        }
        for change in made {
            let worn_after = account
                .kits
                .iter()
                .any(|kit| kit.slots.iter().flatten().any(|slot| slot.item_id == change.item_id));
            if worn.contains(&change.item_id) && !worn_after {
                println!("account {account_id}: item {} taken out of its kit", change.item_id);
            }
        }
    }
    let cost = |dict_id: u16| dictionary.item(dict_id).map_or(0, |item| i64::from(item.base_cost));
    let look_of = |dict_id: u16| dictionary.item(dict_id).and_then(|item| item.retired_for).and_then(|retired| retired.look);
    println!("items\taccounts\tmodded\tcopy\tplain\tsell value each (copy -> plain)\tlook\tlook given (new)\tput on items\taccounts with it on none");
    for ((old, new), (count, accounts, modded)) in &by_item {
        let look = look_of(*old);
        let (given, fresh, worn, none) = look.and_then(|look| by_look.get(&look)).copied().unwrap_or_default();
        println!(
            "{count}\t{accounts}\t{modded}\t{} ({old})\t{} ({new})\t{} -> {}\t{}\t{given} ({fresh})\t{worn}\t{none}",
            name(*old),
            name(*new),
            cost(*old) / 4,
            cost(*new) / 4,
            look.map_or("-".to_owned(), |look| format!("{} ({look})", name(look))),
        );
    }
    println!(
        "{items} item(s) of {players} player(s) made plain; {both} of an account that owned the \
         plain item too; {kept_kits} in a kit; {lost_upgrades} upgrade(s) taken off; \
         {replaced_rolls} modification(s) replaced; {} look(s) given, {} put on; {again} account(s) \
         changed by a second run; {refused} account(s) refused",
        by_look.values().map(|look| look.0).sum::<usize>(),
        by_look.values().map(|look| look.2).sum::<usize>(),
    );
    println!(
        "{} ({grant_look}) given once: {grant_given} account(s) given it, {grant_owned} owning it \
         already, {} listed account(s) with no 0.26g account",
        grant.look,
        listed.len(),
    );
    match &history {
        None => println!("match history: its retired copies were made plain before"),
        Some(made) => {
            println!(
                "matches\tweapon rows\tadded to the plain item's\tkit items\tweapon totals\titem totals\tcopy\tplain"
            );
            for (pair, rows) in made {
                println!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{} ({})\t{} ({})",
                    rows.matches,
                    rows.weapon_rows,
                    rows.weapon_rows_added,
                    rows.kit_items,
                    rows.weapon_totals,
                    rows.item_totals,
                    name(pair.copy),
                    pair.copy,
                    name(pair.plain),
                    pair.plain,
                );
            }
            println!("match history: the rows of {} retired copies made plain in {took:.1?}", made.len());
        }
    }
    if refused > 0 || again > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
