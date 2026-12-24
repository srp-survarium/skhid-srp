//! Artifact Hunt's line of a match, `hunt story:`, which `scripts/bot-bench/hunt_read.py` reads: how the match ended, and what became of its
//! rounds and artefacts. Times are ms of the stand-in's clock, places in metres.

use artefact_hunt_rule::{Outcome, Reason};
use serde_json::{Value, json};

use super::super::super::objective::BASE_KEEP_M;
use super::super::super::plays::roam::GROUND_M;
use super::super::super::side::TEAMS;
use super::super::super::view::HuntMap;
use super::super::standin_hunt::{CarryEnd, Gone, Story};
use super::*;
use super::game::map_row;
use super::report::Report;

/// The line; nothing in a match of another mode.
pub(super) fn hunt_story(m: &mut MatchBench, _: &mut Report) {
    let played_s = m.played_s();
    let MatchBench { run: &Run { seed, .. }, map: &MapBench { ref project, level, mode, .. }, ref room, ref seats, ref game, ref bots, .. } = *m;
    let Some(hunt) = &game.hunt else {
        return;
    };
    let result = hunt.result().map(|(outcome, over)| {
        let won = match outcome {
            Outcome::Winner(team) => Some(team as u8),
            Outcome::Draw => None,
        };
        let why = match over.reason() {
            Reason::Collected => "collected",
            Reason::TimeOut => "time out",
            Reason::Wiped => "wiped",
        };
        json!({"won": won, "why": why, "at": over.at().ms()})
    });
    let params = hunt.params();
    let map = HuntMap::of_map(map_row(level, mode)).expect("a map of the hunt");
    let points: Vec<Value> = (0..params.spawner_count()).filter_map(|k| params.spawner(k)).map(|at| metres(at.metres())).collect();
    let line = json!({
        "map": format!("{project}-{room}"),
        "seed": seed,
        "tier": bench_tier(),
        "played_s": played_s,
        "teams": seats.iter().map(|seat| seat.side.byte()).collect::<Vec<_>>(),
        // The places of the stand-in people: the one the bots' dial reads, and the one who holds the artefact.
        "human": bots.bench_human,
        "holder": bots.bench_camper.as_ref().and_then(BenchCamper::keeper),
        "points": points,
        "ground_m": GROUND_M,
        // Where each base's box stands, as the bots keep off it.
        "bases": TEAMS.map(|team| metres(map.put_by(team).base().to_array())),
        "base_keep_m": BASE_KEEP_M,
        "goal": params.goal(),
        "score": hunt.score(),
        "result": result,
        "held_inputs": hunt.held_inputs,
        "story": story(&hunt.story),
        // Where it lay, and for how long of that a bot was near and none was sent (`holds.rs`).
        "lying": bots.features.holds.json().map(|holds| holds["lying"].clone()),
    });
    say_whole(&format!("  hunt story: {line}"));
}

fn metres(at: [f32; 3]) -> Value {
    at.map(|c| (f64::from(c) * 100.0).round() / 100.0).into_iter().collect()
}

/// A thing under way at the match's end has a null for its end.
fn story(story: &Story) -> Value {
    let rounds = story.rounds.iter().map(|round| {
        let won = round.won.map(|(at, side)| json!({"at": at, "team": side.byte()}));
        json!({"from": round.from, "won": won})
    });
    let appearances = story.appearances.iter().map(|artefact| {
        let gone = artefact.gone.map(|(at, how)| {
            let how = match how {
                Gone::Delivered => "delivered",
                Gone::Untaken => "untaken",
                Gone::LeftLying => "left lying",
            };
            json!({"at": at, "how": how})
        });
        json!({"from": artefact.from, "lies": metres(artefact.at.to_array()), "gone": gone})
    });
    let carries = story.carries.iter().map(|carry| {
        let end = carry.end.map(|(at, end)| {
            let (how, lies) = match end {
                CarryEnd::Delivered => ("delivered", None),
                CarryEnd::Died(lies) => ("died", Some(metres(lies.to_array()))),
                CarryEnd::Dropped(lies) => ("dropped", Some(metres(lies.to_array()))),
            };
            json!({"at": at, "how": how, "lies": lies})
        });
        json!({"artefact": carry.artefact, "by": carry.by, "from": carry.from, "lay": metres(carry.at.to_array()), "end": end})
    });
    let returns = story.returns.iter().map(|man| json!({"by": man.by, "wave": man.wave, "walks": man.walks}));
    json!({
        "rounds": rounds.collect::<Value>(),
        "appearances": appearances.collect::<Value>(),
        "carries": carries.collect::<Value>(),
        "returns": returns.collect::<Value>(),
        "sudden_death": story.sudden_death,
    })
}

#[cfg(test)]
mod tests {
    use mapdata::Vec3;

    use super::super::super::super::side::Side;
    use super::super::super::standin_hunt::{Appearance, Carry, Return, RoundPlayed};
    use super::*;

    /// The names `hunt_read.py` reads (`test_hunt_read.py` has the same ones).
    #[test]
    fn a_story_is_told_by_the_readers_names() {
        let (point, fell) = (Vec3::new(1.0, 2.0, 3.0), Vec3::new(4.004, 0.0, -6.0));
        let told = story(&Story {
            rounds: vec![RoundPlayed { from: 0, won: Some((95_000, Side::of_byte(1))) }, RoundPlayed { from: 104_000, won: None }],
            appearances: vec![
                Appearance { from: 60_000, at: point, gone: Some((95_000, Gone::Delivered)) },
                Appearance { from: 170_000, at: point, gone: None },
            ],
            carries: vec![
                Carry { artefact: 0, by: 3, from: 70_000, at: point, end: Some((80_000, CarryEnd::Died(fell))) },
                Carry { artefact: 0, by: 9, from: 82_000, at: fell, end: Some((95_000, CarryEnd::Delivered)) },
                Carry { artefact: 1, by: 3, from: 175_000, at: point, end: None },
            ],
            returns: vec![Return { by: 3, wave: 100_000, walks: Some(100_300) }],
            sudden_death: None,
        });
        let expected = json!({
            "rounds": [{"from": 0, "won": {"at": 95_000, "team": 1}}, {"from": 104_000, "won": null}],
            "appearances": [
                {"from": 60_000, "lies": [1.0, 2.0, 3.0], "gone": {"at": 95_000, "how": "delivered"}},
                {"from": 170_000, "lies": [1.0, 2.0, 3.0], "gone": null},
            ],
            "carries": [
                {"artefact": 0, "by": 3, "from": 70_000, "lay": [1.0, 2.0, 3.0],
                 "end": {"at": 80_000, "how": "died", "lies": [4.0, 0.0, -6.0]}},
                {"artefact": 0, "by": 9, "from": 82_000, "lay": [4.0, 0.0, -6.0], "end": {"at": 95_000, "how": "delivered", "lies": null}},
                {"artefact": 1, "by": 3, "from": 175_000, "lay": [1.0, 2.0, 3.0], "end": null},
            ],
            "returns": [{"by": 3, "wave": 100_000, "walks": 100_300}],
            "sudden_death": null,
        });
        assert_eq!(told, expected);
    }
}
