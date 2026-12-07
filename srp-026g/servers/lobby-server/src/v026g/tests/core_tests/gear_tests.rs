//! "Show player's information" outside the results screen (`gear`): the
//! kits of any account, as it is now, with the results screen's `93`.

use session::v026g::wire;
use survarium::v026g::lobby::client_model::Client;
use session::v026g::presets;
use survarium::v026g::lobby::{GEAR_BY_PLACE, GEAR_LOADOUT, PLAYER_SKILLS_PLACE};
use survarium::v026g::skills::BuildId;

use super::*;

/// The name and the kit count of each `93` the client took.
fn gear(world: &mut World, index: usize) -> Vec<(String, usize)> {
    world
        .take(index)
        .into_iter()
        .filter_map(|message| match message {
            Decoded::PlayerDetails { player, .. } => Some((player.name, player.kits.len())),
            _ => None,
        })
        .collect()
}

/// `count` accounts that never signed in since the start (as srp.db gives
/// them: offline, no match ever), best rated first: `Ranked0` above all.
fn ranked_accounts(world: &World, count: u32) -> Vec<String> {
    (0..count)
        .map(|i| {
            let name = format!("Ranked{i}");
            let (account, _) = world.accounts.sign_up(900_000 + i, &name);
            account.locked().rating = 5000 - i as u16;
            name
        })
        .collect()
}

/// A right-click on any row of the Rankings window (the owner's of
/// 2026-10-20: "for every single player"): the top of a long ranking, its
/// bottom, the asker's own row, offline accounts that never played a
/// match, each with its kits as they are now.
#[test]
fn every_row_of_the_ranking_shows_its_players_kits() {
    let mut world = World::new();
    let names = ranked_accounts(&world, 300);
    let alice = world.connect("Alice");
    world.account(alice).rating = 1;
    // The top 100, as the page opens.
    world.ask(alice, request::ranking(0, 100));
    world.take(alice);
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 1));
    let top = gear(&mut world, alice);
    let kits = world.accounts.get(900_000).unwrap().locked().kits.len();
    assert!(kits > 0);
    assert_eq!(top, [(names[0].clone(), kits)]);
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 100));
    assert_eq!(gear(&mut world, alice), [(names[99].clone(), kits)]);
    // "My place": the bottom of the ranking, Alice's own row last.
    world.ask(alice, request::ranking(201, 100));
    world.take(alice);
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 300));
    assert_eq!(gear(&mut world, alice), [(names[299].clone(), kits)]);
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 301));
    assert_eq!(gear(&mut world, alice), [("Alice".to_owned(), kits)]);
    // A place no page of hers was sent: the ranking's now.
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 150));
    assert_eq!(gear(&mut world, alice), [(names[149].clone(), kits)]);
    // No such place: no answer (no window opens).
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 0));
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 302));
    world.ask(alice, request::player_details(GEAR_BY_PLACE, u32::MAX));
    assert!(gear(&mut world, alice).is_empty());
    world.assert_clean();
}

/// The row clicked is the player the page showed there, though the ranking
/// moved since; its kits are those it has now (not a match's).
#[test]
fn a_row_is_the_player_the_page_showed_with_its_kits_now() {
    let mut world = World::new();
    let names = ranked_accounts(&world, 3);
    let alice = world.connect("Alice");
    world.ask(alice, request::ranking(0, 10));
    world.take(alice);
    // Ranked2 goes to the top after the page was drawn, and loses a kit.
    {
        let account = world.accounts.get(900_002).unwrap();
        let mut account = account.locked();
        account.rating = 9000;
        account.kits.pop();
    }
    let kits = world.accounts.get(900_002).unwrap().locked().kits.len();
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 3));
    assert_eq!(gear(&mut world, alice), [(names[2].clone(), kits)]);
    // The page opened again: the ranking as it is now.
    world.ask(alice, request::ranking(0, 10));
    world.take(alice);
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 1));
    assert_eq!(gear(&mut world, alice), [(names[2].clone(), kits)]);
    world.assert_clean();
}

/// The own place under the list is the asker, though another player has
/// taken that place since; a cached tab's rows are what that tab showed,
/// though a newer page of the other tab was sent since.
#[test]
fn the_own_place_and_a_cached_tab_are_what_they_showed() {
    let mut world = World::new();
    let names = ranked_accounts(&world, 300);
    let alice = world.connect("Alice");
    world.account(alice).rating = 1;
    // Top 100 (Alice is 301st, under the list), then the "My place" tab.
    world.ask(alice, request::ranking(0, 100));
    world.take(alice);
    world.ask(alice, request::ranking(201, 100));
    world.take(alice);
    // Alice goes to the top and Ranked0 to the bottom.
    world.account(alice).rating = 9000;
    world.accounts.get(900_000).unwrap().locked().rating = 0;
    let kits = world.accounts.get(900_000).unwrap().locked().kits.len();
    // The own place under the list (301) is Alice, not Ranked0 now there.
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 301));
    assert_eq!(gear(&mut world, alice), [("Alice".to_owned(), kits)]);
    // The cached Top 100 tab: place 1 is Ranked0, as it showed.
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 1));
    assert_eq!(gear(&mut world, alice), [(names[0].clone(), kits)]);
    // The "My place" tab, sent last: place 250 as it showed.
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 250));
    assert_eq!(gear(&mut world, alice), [(names[249].clone(), kits)]);
    world.assert_clean();
}

/// A session keeps its last pages only: a place of a page long gone is the
/// ranking's now.
#[test]
fn only_the_last_pages_are_kept() {
    let mut world = World::new();
    let names = ranked_accounts(&world, 300);
    let alice = world.connect("Alice");
    world.ask(alice, request::ranking(0, 10));
    world.take(alice);
    for page in 1..=10 {
        world.ask(alice, request::ranking(page * 20, 10));
        world.take(alice);
    }
    // Ranked0 drops to the bottom: place 1 is Ranked1 now.
    world.accounts.get(900_000).unwrap().locked().rating = 0;
    let kits = world.accounts.get(900_001).unwrap().locked().kits.len();
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 1));
    assert_eq!(gear(&mut world, alice), [(names[1].clone(), kits)]);
    // A page still kept: what it showed.
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 201));
    assert_eq!(gear(&mut world, alice), [(names[200].clone(), kits)]);
    world.assert_clean();
}

/// The ranks a `91` of `lobby::player_skills` carries (its header's count
/// checked), and whether a `93` came right after it.
fn skills_before_gear(decoded: &[Decoded]) -> Option<(Vec<(u16, u8)>, bool)> {
    let at = decoded.iter().position(|message| {
        matches!(message, Decoded::EloList(rows) if rows.first().is_some_and(|row| row.1 == PLAYER_SKILLS_PLACE))
    })?;
    let Decoded::EloList(rows) = &decoded[at] else {
        unreachable!()
    };
    let count: usize = rows[0].0.strip_prefix("G2;")?.split(';').next()?.parse().ok()?;
    let mut ranks = Vec::new();
    for (i, row) in rows.iter().enumerate().skip(1) {
        assert_eq!(row.1, PLAYER_SKILLS_PLACE + i as u32);
        for entry in row.0.split(',') {
            let (skill, points) = entry.split_once('.')?;
            ranks.push((skill.parse().ok()?, points.parse().ok()?));
        }
    }
    assert_eq!(ranks.len(), count);
    let gear_next = matches!(decoded.get(at + 1), Some(Decoded::PlayerDetails { .. }));
    Some((ranks, gear_next))
}

/// Another player's skills (the owner, 2026-12-06: "ppl skills can go into
/// the game"): right before the `93` of its kits, the ranks its account has
/// now, those its own skills window gets (`8C`) and the site's Skills tab
/// reads; a change shows at the next ask; no ranks, a header alone.
#[test]
fn a_players_skills_come_right_before_its_kits() {
    let mut world = World::new();
    ranked_accounts(&world, 1);
    {
        let account = world.accounts.get(900_000).unwrap();
        let mut account = account.locked();
        account.add_experience(500_000);
        rules::set_skills(&mut account, &[(101, 5), (102, 5), (201, 1)]).unwrap();
    }
    let alice = world.connect("Alice");
    world.ask(alice, request::ranking(0, 10));
    world.take(alice);
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 1));
    let own = world.accounts.get(900_000).unwrap().locked().skills().to_vec();
    let own_window = match wire::level_and_skills(&world.accounts.get(900_000).unwrap().locked()) {
        Ok(message) => Client::signed_in().receive(&message).unwrap(),
        Err(error) => panic!("{error}"),
    };
    assert!(matches!(&own_window, Decoded::Skills { skills, .. } if *skills == own), "{own_window:?}");
    assert_eq!(own.len(), 3);
    assert_eq!(skills_before_gear(&world.take(alice)), Some((own, true)));
    // Taken back since: the next ask shows it.
    {
        let account = world.accounts.get(900_000).unwrap();
        rules::set_skills(&mut account.locked(), &[(101, 5)]).unwrap();
    }
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 1));
    assert_eq!(skills_before_gear(&world.take(alice)), Some((vec![(101, 5)], true)));
    // Alice's own row: no skills, the header alone, still before the kits.
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 2));
    assert_eq!(skills_before_gear(&world.take(alice)), Some((vec![], true)));
    // No such place: neither.
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 3));
    assert!(world.take(alice).is_empty());
    world.assert_clean();
}

/// The header of the `91` of `lobby::player_skills` among `decoded`.
fn skills_header(decoded: &[Decoded]) -> Option<String> {
    decoded.iter().find_map(|message| match message {
        Decoded::EloList(rows) if rows.first().is_some_and(|row| row.1 == PLAYER_SKILLS_PLACE) => {
            Some(rows[0].0.clone())
        }
        _ => None,
    })
}

/// Another player's loadouts (the owner, 2026-12-07: "I don't see different equipments only
/// kits"): the header names the loadout shown and every loadout offered with its build and icon;
/// a loadout tab asks for one of the player last shown, answered with its own build's ranks and
/// its kits, the account itself unchanged; nothing for a loadout not offered, or before any.
#[test]
fn a_loadout_tab_shows_that_loadouts_kits_and_build() {
    let mut world = World::new();
    ranked_accounts(&world, 1);
    {
        let account = world.accounts.get(900_000).unwrap();
        let mut account = account.locked();
        account.add_experience(500_000);
        rules::set_skills(&mut account, &[(101, 5)]).unwrap();
        presets::choose(&mut account, 2, 0).unwrap();
        assert!(presets::choose_skill_build(&mut account, BuildId::ALL[1]));
        rules::set_skills(&mut account, &[(201, 3)]).unwrap();
    }
    let alice = world.connect("Alice");
    world.take(alice);
    world.ask(alice, request::player_details(GEAR_LOADOUT, 1));
    assert!(world.take(alice).is_empty(), "no player shown yet");
    world.ask(alice, request::ranking(0, 10));
    world.take(alice);
    world.ask(alice, request::player_details(GEAR_BY_PLACE, 1));
    let active = world.take(alice);
    assert_eq!(skills_header(&active).as_deref(), Some("G2;1;2;1.1.101,2.2.201"));
    assert_eq!(skills_before_gear(&active), Some((vec![(201, 3)], true)));
    world.ask(alice, request::player_details(GEAR_LOADOUT, 1));
    let first = world.take(alice);
    assert_eq!(skills_header(&first).as_deref(), Some("G2;1;1;1.1.101,2.2.201"));
    assert_eq!(skills_before_gear(&first), Some((vec![(101, 5)], true)));
    let kits = |decoded: &[Decoded]| {
        decoded.iter().find_map(|message| match message {
            Decoded::PlayerDetails { player, .. } => Some(player.kits.clone()),
            _ => None,
        })
    };
    assert_ne!(kits(&first), kits(&active), "loadout 1 keeps the starting kits, loadout 2 none");
    {
        let account = world.accounts.get(900_000).unwrap();
        let account = account.locked();
        assert_eq!(account.active_preset, 2);
        assert_eq!(account.skills(), [(201, 3)]);
    }
    world.ask(alice, request::player_details(GEAR_LOADOUT, 3));
    world.ask(alice, request::player_details(GEAR_LOADOUT, 0));
    assert!(world.take(alice).is_empty(), "loadouts not offered");
    world.assert_clean();
}
