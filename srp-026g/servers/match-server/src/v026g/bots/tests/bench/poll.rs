//! A poll of the bots: the notes it wrote to the tallies, its inputs to the stand-in game.

use super::*;

pub(super) fn poll(m: &mut MatchBench) {
    let (made, notes) = polled(m);
    for note in notes {
        read(m, &note);
        takes_a_play(m, &note);
        stands_given_up(m, &note);
        count_by_first_words(m, &note);
    }
    inputs(m, made);
}

/// The poll itself, timed.
fn polled(m: &mut MatchBench) -> (Vec<Made>, Vec<Note>) {
    let MatchBench { map: &MapBench { limit_s, .. }, ref mut bots, limit_ms, clock, ref mut times, ref mut raids, ref mut lone, .. } = *m;
    let clock_now = Clock {
        clock,
        time_left_s: (limit_ms - clock) as f32 / 1000.0,
        total_s: limit_s as f32,
        match_runs: true,
    };
    let (made, notes) = timed_poll(bots, clock_now, times);
    raids.polled(bots, &notes, &made);
    if let Some(lone) = lone {
        lone.polled(bots, clock);
    }
    (made, notes)
}

/// A note to the tallies that read them all.
fn read(m: &mut MatchBench, note: &Note) {
    let MatchBench {
        ref bots, ref game, ref mut decisions, ref mut fight, ref mut events, ref mut carry, ref mut push, ref mut owner,
        lives: Lives { ref mut threat_changes, .. },
        ..
    } = *m;
    let push = push.as_mut().unwrap();
    decisions.note(note);
    owner.note(note, game);
    fight.note(note);
    events.note(note);
    carry.note(note);
    push.note(note, bots);
    if note.text.contains(": threat spots keep ") {
        *threat_changes += 1;
    }
}

fn takes_a_play(m: &mut MatchBench, note: &Note) {
    let MatchBench {
        ref seats,
        takes: Takes { ref mut takes_all, .. },
        by: ByPlay { ref mut by_play, ref mut by_team, ref mut last_take, .. },
        ..
    } = *m;
    if let Some(rest) = note.text.strip_prefix("takes ") {
        *takes_all += 1;
        let kind = rest.split(' ').next().unwrap_or("").to_owned();
        let score: f32 = rest
            .split("(score ")
            .nth(1)
            .and_then(|s| s.split(':').next())
            .and_then(|s| s.parse().ok())
            .unwrap_or(1.0);
        let is_attack = matches!(kind.as_str(), "Raid" | "Sneak" | "LateDenial");
        let side = &mut by_team[seats[note.place].crew.index()];
        if is_attack {
            side[0] += 1;
        }
        if let Some((true, at)) = last_take[note.place]
            && note.time < at + 10_000
        {
            side[6] += 1;
        }
        last_take[note.place] = Some((is_attack, note.time));
        let row = by_play.entry(kind).or_default();
        row[0] += 1;
        row[1] += u32::from(score < 0.05);
    }
}

fn stands_given_up(m: &mut MatchBench, note: &Note) {
    let MatchBench {
        ref game,
        takes: Takes { ref mut take_ends, ref mut stands_given_up, ref mut stands_stale, ref mut theft_looks, .. },
        ..
    } = *m;
    if note.text.contains("its thief no longer carrying it") {
        *theft_looks += 1;
    }
    if note.text.starts_with("ends Collect: could not take it") {
        *take_ends += 1;
    } else if note.text.starts_with("took no battery") {
        *stands_given_up += 1;
        // Aimed at a belief the battery had left (it lies
        // over 0.2 m from the spot the note gives).
        let believed = note
            .text
            .split("believed at (")
            .nth(1)
            .and_then(|s| s.split(')').next())
            .map(|s| s.split(", ").filter_map(|v| v.parse::<f32>().ok()).collect::<Vec<_>>());
        let battery = note
            .text
            .strip_prefix("took no battery ")
            .and_then(|s| s.split(' ').next())
            .and_then(|s| s.parse::<usize>().ok());
        if let (Some([x, y, z]), Some(battery)) = (believed.as_deref(), battery)
            && let Some(Lying::Free(at, _)) = game.batteries.get(battery)
            && (*at - Vec3::new(*x, *y, *z)).length() > 0.2
        {
            *stands_stale += 1;
            if bench_settings().var("SRP_BENCH_SHOW_STALE").is_ok() {
                println!("  stale stand at {} ms: lies at {at:?}; {}", note.time, note.text);
            }
        }
    }
}

fn count_by_first_words(m: &mut MatchBench, note: &Note) {
    let MatchBench { by: ByPlay { ref mut plays, .. }, .. } = *m;
    let key: String = note
        .text
        .split(|c: char| c == '(' || c == ':' || c.is_ascii_digit())
        .next()
        .unwrap_or("")
        .to_owned();
    *plays.entry(key).or_default() += 1;
}

/// The poll's inputs, to the decisions and the stand-in's bodies.
fn inputs(m: &mut MatchBench, made: Vec<Made>) {
    let MatchBench { ref bots, ref mut game, clock, ref mut decisions, ref mut fingerprint, .. } = *m;
    for made in made {
        decisions.made(&made);
        let r = made.input.rotation;
        let turn = (
            half_value(u16::from_le_bytes([r[0], r[1]])),
            half_value(u16::from_le_bytes([r[2], r[3]])),
        );
        let bot = bots.bots[made.place].as_ref();
        let target = bot.and_then(|bot| bot.reflex.target());
        let gun = bot.map_or(Arms::fallback().primary.0, |bot| bot.reflex.held_gun());
        game.inputs[made.place].push_back((
            made.time,
            made.input.actions,
            turn,
            target,
            gun,
        ));
    }
    fingerprint.tick(clock, game, bots);
}
