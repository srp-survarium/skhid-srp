//! Each player's spawns in a match recording, as its uploaded worlds show them:
//! `respawns --data <server-game-data.db> <recording>`.
//!
//! For every upload, every place with a block: one line `time uploader place team name alive
//! inserted_ms x y z` (the controller's `m_last_pos`, a living player's only), then the respawn
//! rule's `times` (each waiting place's next spawn, ms) and the timelimit's phase. A spawn is a
//! place's `inserted_ms`; the upload nearest after it gives where the player stood then.
use std::path::Path;

use match_server::v026g::world_check;
use match_server::v026g::world_validation::with_contexts;
use srp_validate::world::{self, PlayerState, Rules};

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(flag), Some(data), Some(path)) = (args.next(), args.next(), args.next()) else {
        eprintln!("usage: respawns --data <server-game-data.db> <recording>");
        std::process::exit(2);
    };
    assert_eq!(flag, "--data");
    survarium::v026g::game_data::init_from(Path::new(&data)).expect("game data");
    let recording = world_check::read_recording(Path::new(&path)).expect("recording");
    let roster = recording.roster().expect("no options");
    let map = roster.map.map();
    println!("map {} {} mode {} points {}", map.id, map.name, map.mode.rules().number(), map.respawn_points);
    for (place, profile) in roster.profiles.iter().enumerate() {
        println!("place {place} team {} name {}", profile.team, profile.name);
    }
    let places = recording.places();
    for upload in &recording.uploads {
        with_contexts(upload.time, places, roster, |contexts| {
            let Some(context) = contexts.first() else { return };
            let Ok(frame) = world::frame(&upload.body, places) else {
                println!("upload {} p{}: no frame", upload.time, upload.place);
                return;
            };
            if let Ok(rules) = Rules::read(&frame.rules(), context) {
                let respawn = rules.respawn();
                let times: Vec<String> = respawn
                    .waiting()
                    .iter()
                    .filter_map(|place| Some(format!("{}:{}", place.get(), respawn.time_ms(place)?)))
                    .collect();
                println!(
                    "upload {} p{} phase {:?} seed {:08x} times [{}]",
                    upload.time,
                    upload.place,
                    rules.timelimit().phase(),
                    respawn.seed(),
                    times.join(" ")
                );
            }
            for block in frame.blocks() {
                let Some(profile) = roster.profiles.get(usize::from(block.place)) else { continue };
                let Ok(state) = PlayerState::read(block.state, profile.items.len(), context.artefacts) else {
                    continue;
                };
                let rest = state.items_and_rest(block.place, context).ok().flatten();
                let rest = rest.as_ref().map(|r| r.rest());
                let inserted = rest.and_then(|r| r.inserted_time_ms());
                let pos = rest.and_then(|r| r.controller()).map(|c| c.last_pos().map(|v| v.get()));
                println!(
                    "  {} p{} place {} team {} {} alive {} inserted {} pos {}",
                    upload.time,
                    upload.place,
                    block.place,
                    profile.team,
                    profile.name,
                    state.head().alive(),
                    inserted.map_or("-".into(), |t| t.to_string()),
                    pos.map_or("-".into(), |p| format!("{:.2} {:.2} {:.2}", p[0], p[1], p[2])),
                );
            }
        });
    }
}
