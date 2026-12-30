use srp_validate::{
    mode,
    world::{self, Context, Section},
};
use survarium::v026g::match_msgs::snapshot as native;

fn context(places: usize, game_mode: u8, batteries: usize) -> Context<'static> {
    Context {
        time: 5000,
        places,
        game_mode,
        batteries,
        respawn_points: Some(3),
        team_2_points: None,
        profiles: None,
        artefacts: None,
        objects: None,
        inventory: None,
        dict_ids: None,
        artefact_hunt: None,
        catch_the_battery: None,
        desk: srp_validate::world::Desk::Off,
        clips: None,
    }
}

#[test]
fn current_statistics_include_battery_progress_and_sparse_held_steps() {
    for places in [1, 20] {
        for game_mode in [
            mode::BATTERIES,
            mode::TIMED_BATTERIES,
            mode::TEAM_DEATHMATCH,
            mode::RESEARCH,
        ] {
            let batteries = if mode::WITH_BATTERIES.contains(&game_mode) {
                2
            } else {
                0
            };
            let context = context(places, game_mode, batteries);
            let stats = native::Statistics {
                players: vec![native::PlayerStatistics::default(); places],
                victory_items: vec![
                    native::VictoryItemStatus {
                        progress: [5, 9],
                        held: vec![
                            native::HeldSteps { cell: 0, steps: 4 },
                            native::HeldSteps { cell: 2, steps: 7 }
                        ],
                        ..native::VictoryItemStatus::default()
                    };
                    batteries
                ],
                tail: native::StatisticsTail::default(),
                weapons: None,
                deaths: None,
                departed: None,
            };
            let bytes = stats.encode();
            assert_eq!(
                world::statistics(
                    &Section {
                        at: 0,
                        bytes: &bytes
                    },
                    &context
                ),
                Ok(())
            );
            for len in 0..bytes.len() {
                assert!(
                    world::statistics(
                        &Section {
                            at: 0,
                            bytes: &bytes[..len]
                        },
                        &context
                    )
                    .is_err()
                );
            }
            if batteries != 0 {
                // The native last taker (#1155): a place, none, or not recorded.
                for taker in [Some(19), None] {
                    let mut taken = stats.clone();
                    for status in &mut taken.victory_items {
                        status.last_taker =
                            native::BatteryTaker::Saved(taker.and_then(native::BatteryPlace::new));
                    }
                    let mut bytes = taken.encode();
                    let section = |bytes: &[u8]| world::statistics(&Section { at: 0, bytes }, &context);
                    assert_eq!(section(&bytes), Ok(()));
                    // The last battery's taker byte: before its two held cells and the tail.
                    let at = bytes.len() - 11 - 4 - 1;
                    bytes[at] = 20;
                    assert!(section(&bytes).is_err());
                }
                for held in [
                    vec![native::HeldSteps { cell: 60, steps: 1 }],
                    vec![native::HeldSteps { cell: 0, steps: 0 }],
                    vec![native::HeldSteps { cell: 1, steps: 1 }; 2],
                ] {
                    let mut bad = stats.clone();
                    bad.victory_items[0].held = held;
                    assert!(
                        world::statistics(
                            &Section {
                                at: 0,
                                bytes: &bad.encode()
                            },
                            &context
                        )
                        .is_err()
                    );
                }
            }
        }
    }
}

#[test]
fn current_tdm_rules_and_time_are_checked() {
    let context = context(2, mode::TEAM_DEATHMATCH, 0);
    let rules = native::Rules {
        timelimit: native::Timelimit {
            start: Some(0),
            current: 5000,
            players_mask: 3,
            state: 3,
        },
        respawn: Some(native::Respawn {
            times: vec![],
            seed: 42,
            points: vec![[0, 0]; 3],
        }),
        gather: None,
        tdm: Some(native::Tdm {
            tickets: [97, 100],
            alive_players_mask: 3,
            active_players_mask: 3,
        }),
        research: None,
        free_for_all: None,
        freeze_tag: None,
        artefact_hunt: None,
        catch_the_battery: None,
        arms_race: None,
        kills_deaths: vec![
            native::KillsDeaths {
                kills: 0,
                deaths: 0,
                online: true
            };
            2
        ],
        team_respawn: [true, true],
    };
    let bytes = rules.to_bytes();
    assert_eq!(
        world::rules(
            &Section {
                at: 0,
                bytes: &bytes
            },
            &context
        ),
        Ok(())
    );
    let mut wrong = context;
    wrong.time += 50;
    assert!(
        world::rules(
            &Section {
                at: 0,
                bytes: &bytes
            },
            &wrong
        )
        .is_err()
    );
}

#[test]
fn semantic_views_reuse_the_shipped_frame_and_keep_player_offsets() {
    let mut body = 1u32.to_le_bytes().to_vec();
    body.extend([2, 0, 0, 1, 0]); // state length, kit bytes, no animation
    body.extend([0; 12]);
    let frame = world::frame(&body, 1).unwrap();
    let block = frame.blocks().next().unwrap();
    assert_eq!((block.place, block.at, block.state), (0, 6, &[0, 1][..]));
    assert_eq!(frame.native().slots().mask(), 1);
    body.push(0);
    assert!(world::frame(&body, 1).is_err());
}

#[test]
fn player_fields_follow_the_current_pickup_record() {
    use survarium::v026g::match_msgs::players::{self, PlayerState};
    let head = PlayerState {
        current_index: 0,
        target_index: 0,
        pickup: weapon_pickup::Record::EMPTY,
        items: vec![0],
        alive: true,
        has_to_die: false,
        look_pitch: 0.0,
        rotation_y: 0.0,
        actions_mask: 0,
        effects: 0,
    };
    let mut tail = vec![0; 4]; // no hit effects
    tail.extend([0xff, 0xff]); // no active objects
    tail.extend([0; 29]); // stamina
    tail.extend([0; 5]); // weight and inventory bool
    tail.extend([0xff, 0, 0, 0]); // no carried item or artefacts
    let mut bytes = players::state_bytes(&head, &tail);
    let profiles = [world::Profile {
        usable_kits: 1,
        items: 1,
        ..world::Profile::default()
    }];
    let mut context = context(1, mode::TEAM_DEATHMATCH, 0);
    context.profiles = Some(&profiles);
    let block = world::Block {
        place: 0,
        at: 6,
        state: &bytes,
    };
    assert_eq!(world::player_head(&block, &context), Ok(()));
    assert_eq!(world::player_tail(&block, &context), Ok(()));
    bytes[2] = 0; // invalid pickup record version
    assert!(
        world::player_head(
            &world::Block {
                place: 0,
                at: 6,
                state: &bytes,
            },
            &context
        )
        .is_err()
    );
}

/// A tree of one node whose one interval is clip 700 (`world_frame`'s tests' `one_node_tree(&[700])`).
const TREE_NAMING_700: &str = "003e04200005780000000100000000011000000000000000000000000000000000000000000000\
                               000000000000000000000000000000000000000000000000000000000000000000000000000000\
                               00000000000000";

#[test]
fn the_context_bounds_the_clip_ids_by_the_registered_pairs() {
    use srp_validate::world::Clips;
    use srp_validate::{Part, Reason, Refusal};
    let tree: Vec<u8> = (0..TREE_NAMING_700.len() / 2)
        .map(|i| u8::from_str_radix(&TREE_NAMING_700[2 * i..2 * i + 2], 16).unwrap())
        .collect();
    let mut body = 1u32.to_le_bytes().to_vec();
    body.extend(4u16.to_le_bytes());
    body.extend([0; 4]);
    body.push(1);
    let at = body.len();
    body.extend(&tree);
    body.extend([0; 12]);
    let past = Refusal::new(Part::Player(0), at, Reason::ClipPastRegistry { id: 700, clips: 700 });
    let with = |clips| Context { clips, ..context(1, mode::TEAM_DEATHMATCH, 0) };
    // Past 700 pairs: refused before the state is read. Within 701, or with no count (the game's,
    // which bounds it by its own registry), the walk goes on to the state.
    assert_eq!(world::validate(&body, &with(Some(Clips::registered(700)))), Err(past));
    assert_eq!(past.to_string(), format!("player 0 at {at:#x}: clip id 700, past the 700 pairs the match registered"));
    for clips in [Some(Clips::registered(701)), None] {
        let refused = world::validate(&body, &with(clips)).unwrap_err();
        assert_ne!(refused.reason, past.reason);
    }
}

#[test]
fn a_bad_note_of_a_place_that_is_out_is_told_and_refuses_nothing() {
    use srp_validate::world::{BadNote, Kept, Stored, departed_block::Table};
    use srp_validate::Place;
    // Two places, place 0 in the world; the note is of `place`.
    let world = |place: u8, kit: u8, items: &[u32]| {
        let mut left = Table::NONE;
        let stored = Stored::of(items.iter().copied()).unwrap();
        let kit = weapon_pickup::Kit::new(kit).unwrap();
        left.note(Place::new(place).unwrap(), Kept::new(kit, weapon_pickup::Record::EMPTY, stored));
        let statistics = native::Statistics {
            players: vec![native::PlayerStatistics::default(); 2],
            weapons: Some(vec![Vec::new(); 2]),
            deaths: Some(vec![world::PlaceDeaths::NONE; 2]),
            departed: Some(Box::new(left)),
            ..native::Statistics::default()
        }
        .encode();
        let mut body = 1u32.to_le_bytes().to_vec();
        body.extend([2, 0, 0, 1, 0]); // place 0: state length, kit bytes, no animation
        body.extend([0; 2]); // no bullets
        body.extend((statistics.len() as u16).to_le_bytes());
        body.extend(statistics);
        body.extend([0; 8]);
        body
    };
    let profiles = [1, 3].map(|items| world::Profile { usable_kits: 1, items, ..world::Profile::default() });
    let told = |body: &[u8], profiles| {
        let context = Context { profiles, ..context(2, mode::TEAM_DEATHMATCH, 0) };
        let frame = world::frame(body, 2).unwrap();
        assert_eq!(world::statistics(&frame.statistics(), &context), Ok(()));
        world::bad_note(&frame, &context)
    };
    let known = Some(&profiles[..]);
    let one = Place::new(1).unwrap();
    assert_eq!(told(&world(1, 0, &[100_000, 1, 0]), known), None);
    // A game knows no profile here: the server does.
    for (body, bad) in [(world(1, 0, &[100_000]), BadNote::Items(one)), (world(1, 2, &[100_000, 1, 0]), BadNote::Kit(one))] {
        assert_eq!((told(&body, None), told(&body, known)), (None, Some(bad)));
    }
    let both = world(0, 0, &[100_000]);
    for profiles in [None, known] {
        assert_eq!(told(&both, profiles), Some(BadNote::InTheWorld(Place::FIRST)));
    }
    // Every byte of the note broken, one at a time: the statistics are taken.
    let good = world(1, 0, &[100_000, 1, 0]);
    let section = world::frame(&good, 2).unwrap().statistics();
    let end = section.at + section.bytes.len();
    for at in end - (3 + 32 + 12)..end {
        let mut broken = good.clone();
        broken[at] ^= 0xFF;
        told(&broken, known);
    }
}
