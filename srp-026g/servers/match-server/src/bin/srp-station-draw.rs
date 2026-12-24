//! What the Timed batteries' recordings say of the stations' draw (`docs/notes/rules_and_score.md`, the stations):
//! for each mode-3 recording, its match id (the options' seed), its map, and from its uploads the mode rule's
//! generator (`m_spawner_random`) with the batteries placed so far at each world, and where each battery was first
//! seen lying. A bench tool for the bots' station knowledge; the server never runs it.
//!
//! ```text
//! SRP_GAME_DATA=<server game data db> srp-station-draw <out.jsonl> <file or folder>...
//! ```
//!
//! One JSON line per mode-3 recording: `file`, `match_id`, `map_id`, `revisions`, `gens` (`[time, generator,
//! placed]` at each world where the pair changed, the first world's included), `first_seen` (`[battery, time, x, y,
//! z, spotted mask]` the first world each battery lies free in, with its HUD mark then: bit 0 team 0, bit 1 team 1),
//! `first_marked` (`[battery, time, mask]` the first world it lies free with a mark).

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use match_server::v026g::record::{self, NOTE};
use match_server::v026g::world_check;
use survarium::v026g::maps::{MapId, MatchMap, RuleMode};
use survarium::v026g::match_msgs::snapshot::{self, Battery, BatteryRecords};
use survarium::v026g::match_msgs::static_info::Kind;

fn header(path: &Path) -> Option<serde_json::Value> {
    let mut header = None;
    record::read_each(path, |record| {
        if record.kind != NOTE || header.is_some() {
            return;
        }
        if let Ok(note) = serde_json::from_slice::<serde_json::Value>(record.bytes)
            && note["note"] == "header"
        {
            header = Some(note);
        }
    })
    .ok()?;
    header
}

fn files(args: &[String]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for arg in args {
        let path = PathBuf::from(arg);
        if path.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&path) {
                let mut found: Vec<PathBuf> = entries
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|p| p.extension().is_some_and(|e| e == "srprec"))
                    .collect();
                found.sort();
                out.extend(found);
            }
        } else {
            out.push(path);
        }
    }
    out
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: srp-station-draw <out.jsonl> <file or folder>...");
        return ExitCode::from(2);
    }
    let Ok(out) = File::create(&args[0]) else {
        eprintln!("cannot write {}", args[0]);
        return ExitCode::from(2);
    };
    let mut out = BufWriter::new(out);
    let (mut timed, mut read) = (0usize, 0usize);
    for path in files(&args[1..]) {
        read += 1;
        let Some(header) = header(&path) else { continue };
        if header["mode"].as_u64() != Some(3) {
            continue;
        }
        let map_id = header["map_id"].as_u64().unwrap_or(0) as u16;
        let Some(map) = MatchMap::of(MapId::new(map_id)) else { continue };
        let Ok(recording) = world_check::read_recording(&path) else { continue };
        // The options the games were given carry the match id (`registry::static_id` of the file's); an old recording's
        // options may not read with today's game data (its items), so the id is taken from the file's name.
        // (`registry::static_id`: the file's id with its top bit set).
        let Some(match_id) = recording.match_id.map(|id| id | 0x8000_0000) else { continue };
        if let Some(options) = recording.options.as_ref()
            && options.match_id != match_id
        {
            eprintln!("{}: the options' match id {:#x} is not the file's {match_id:#x}", path.display(), options.match_id);
            continue;
        }
        let batteries = map.map().victory_items_count as usize;
        // The roster: the options' when they read, else the header's first players, else any size the world reads with.
        let known = recording.options.as_ref().map(|_| recording.places()).or(recording.initial_players);
        let sizes: Vec<usize> = known.into_iter().chain(1..=survarium::v026g::match_msgs::MAX_PLAYERS).collect();
        let mut uploads: Vec<&world_check::Upload> = recording.uploads.iter().collect();
        uploads.sort_by_key(|upload| upload.time);
        let mut gens: Vec<(u32, u32, u32)> = Vec::new();
        let mut first_seen: BTreeMap<usize, (u32, [f32; 3], u32)> = BTreeMap::new();
        let mut first_marked: BTreeMap<usize, (u32, u32)> = BTreeMap::new();
        let mut last_time = None;
        for upload in uploads {
            if last_time == Some(upload.time) {
                continue;
            }
            let decoded = sizes.iter().find_map(|&players| {
                [BatteryRecords::Patch92, BatteryRecords::BeforePatch92].into_iter().find_map(|layout| {
                    snapshot::decode_as(upload.time, &upload.body, players, RuleMode::TimedBatteries, batteries, Kind::Plain, layout)
                        .and_then(|decoded| decoded.rules)
                        .and_then(|rules| rules.gather)
                })
            });
            let Some(gather) = decoded else { continue };
            last_time = Some(upload.time);
            let placed = gather.timed.map_or(0, |timed| timed.available);
            if gens.last().is_none_or(|&(_, seed, count)| (seed, count) != (gather.seed, placed)) {
                gens.push((upload.time, gather.seed, placed));
            }
            for (index, battery) in gather.batteries.iter().enumerate() {
                if let Battery::Free { position, spotted_mask, .. } = battery {
                    first_seen.entry(index).or_insert((upload.time, *position, *spotted_mask));
                    if *spotted_mask != 0 {
                        first_marked.entry(index).or_insert((upload.time, *spotted_mask));
                    }
                }
            }
        }
        timed += 1;
        let line = serde_json::json!({
            "file": path.file_name().map(|n| n.to_string_lossy().into_owned()),
            "match_id": match_id,
            "map_id": map_id,
            "project": map.map().project,
            "stations": map.map().spawn_points_count,
            "revisions": recording.revisions.iter().collect::<Vec<_>>(),
            "gens": gens,
            "first_seen": first_seen
                .iter()
                .map(|(index, (time, [x, y, z], mask))| serde_json::json!([index, time, x, y, z, mask]))
                .collect::<Vec<_>>(),
            "first_marked": first_marked
                .iter()
                .map(|(index, (time, mask))| serde_json::json!([index, time, mask]))
                .collect::<Vec<_>>(),
        });
        if writeln!(out, "{line}").is_err() {
            return ExitCode::from(1);
        }
    }
    let _ = out.flush();
    eprintln!("{read} recordings read, {timed} of Timed batteries written");
    ExitCode::SUCCESS
}
