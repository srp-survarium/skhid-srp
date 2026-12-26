//! How far a calm man goes in each tick of the game, for the match server, which reckons where he is.
//!
//! His body goes as far as the clip that he plays takes it, so this is the clip's metres over its
//! time, measured on the clips and held to two walks of the game (runs/walks.txt). The game plays a clip
//! of a man who walks by his speed, and one of a man who stands, the stop among them, as it is.

use crate::{Clip, Doing, Playing, Plays, Step, next_calm};

/// A tick of the game, seconds.
const TICK: f32 = 0.05;

/// A step of the walk: its seconds, 19 frames, and its metres.
const STEP: f32 = 19.0 / 30.0;
const STEP_METRES: f32 = 0.9256;
const PACE: f32 = STEP_METRES / STEP;

/// A step of the jog: 12 frames, and its metres.
const JOG_STEP: f32 = 12.0 / 30.0;
const JOG_STEP_METRES: f32 = 1.4;
const JOG_PACE: f32 = JOG_STEP_METRES / JOG_STEP;

/// How fast the game plays the clips of a man who walks and whose own factor is 1: his speed forward,
/// 3.71 m/s, over the 3.5 m/s that the game takes such a clip to go.
const WALKING_RATE: f32 = 3.71 / 3.5;

/// The metres at every tenth of a second. Setting off, until he goes at the walk's pace:
const SETS_OFF: [f32; 12] = [
    0.0, 0.013, 0.044, 0.092, 0.154, 0.229, 0.319, 0.419, 0.533, 0.659, 0.796, 0.942,
];
/// Stopping, from where he leaves the walk's pace until he stands:
const STOPS: [f32; 22] = [
    1.315, 1.457, 1.587, 1.705, 1.813, 1.910, 1.998, 2.076, 2.145, 2.205, 2.258, 2.303, 2.341,
    2.372, 2.398, 2.419, 2.434, 2.446, 2.453, 2.458, 2.460, 2.461,
];
const STOPS_FROM: f32 = 0.9;

/// The metres that one who comes out of the jog goes more than the walk takes him, while the one gives way to the
/// other: the difference of their paces over half of 0.3 s, less the half tick that the change begins with.
const SLOWS_DOWN: f32 = (JOG_PACE * WALKING_RATE - PACE) * 2.5 * TICK;

fn sampled(table: &[f32], seconds: f32) -> f32 {
    let at = seconds * 10.0;
    let last = table.len() - 1;
    let below = (at as usize).min(last);
    let above = (below + 1).min(last);
    table[below] + (table[above] - table[below]) * (at - below as f32).min(1.0)
}

/// The seconds of a clip's two pieces.
const fn pieces(clip: Clip) -> [f32; 2] {
    match clip {
        Clip::Stand => [13.3, 13.3],
        Clip::Walk => [STEP, STEP],
        Clip::Start => [2.0483, STEP],
        Clip::Stop => [STEP, 3.4634],
        Clip::Jog => [JOG_STEP, JOG_STEP],
    }
}

/// The metres a clip has taken him after so many seconds of it.
fn metres(clip: Clip, seconds: f32) -> f32 {
    const AT_PACE: f32 = (SETS_OFF.len() - 1) as f32 / 10.0;
    match clip {
        Clip::Stand => 0.0,
        Clip::Walk => PACE * seconds,
        Clip::Jog => JOG_PACE * seconds,
        Clip::Start if seconds < AT_PACE => sampled(&SETS_OFF, seconds),
        Clip::Start => SETS_OFF[SETS_OFF.len() - 1] + PACE * (seconds - AT_PACE),
        Clip::Stop if seconds < STOPS_FROM => PACE * seconds,
        Clip::Stop => sampled(&STOPS, seconds - STOPS_FROM),
    }
}

/// The calm clip that a man plays, and how far it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gait {
    clip: Clip,
    seconds: f32,
}

/// What a tick of his gait asks of his body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stride {
    /// Straight ahead, m/s.
    pub speed: f32,
    /// He goes over to it from what he did before, as a man does between any two moves. If not, he goes
    /// on in step.
    pub anew: bool,
}

impl Gait {
    /// Of a man who has just been made calm and does this. One who runs goes over to the walk in the
    /// step that he is in, which nobody here knows: it is taken for the first.
    pub fn of(doing: Doing) -> Gait {
        let clip = match doing {
            Doing::Stands | Doing::Halts | Doing::Crouches => Clip::Stand,
            Doing::Walks => Clip::Walk,
            Doing::Jogs => Clip::Jog,
        };
        Gait { clip, seconds: 0.0 }
    }

    /// A tick of the game in which he does this. `factor`: his own, of what he wears and holds and of his
    /// skills.
    pub fn tick(&mut self, doing: Doing, factor: f32) -> Stride {
        let anew = self.goes_over(next_calm(doing, Plays::Calm(self.playing())));
        let rate = match doing {
            Doing::Stands | Doing::Halts | Doing::Crouches => 1.0,
            Doing::Walks | Doing::Jogs => WALKING_RATE * factor,
        };
        let before = metres(self.clip, self.seconds);
        self.seconds += TICK * rate;
        let speed = (metres(self.clip, self.seconds) - before) / TICK;
        let [first, second] = pieces(self.clip);
        if self.seconds >= first + second {
            self.seconds -= first + second;
        }
        Stride { speed, anew }
    }

    /// Whether he stands and goes nowhere.
    pub fn stands(&self) -> bool {
        self.clip == Clip::Stand
    }

    /// Whether to let the key go now, for a point so many metres straight ahead. He stops only from a
    /// walk's first step, so he comes to stand up to a step beside the point, if it is as far as he needs
    /// to stop: 5.7 m from where he stood. A nearer one he passes. One who jogs slows down first, in any step, and comes to
    /// stand a step beside the point at most, as one who walks does.
    pub fn lets_go(&self, ahead: f32) -> bool {
        match next_calm(Doing::Stands, Plays::Calm(self.playing())) {
            Clip::Stop => ahead - self.left_to_go() < STEP_METRES,
            Clip::Walk if self.clip == Clip::Jog => ahead - self.left_after_the_jog() < STEP_METRES,
            _ => false,
        }
    }

    /// The metres he still goes if he stops now.
    fn left_to_go(&self) -> f32 {
        STOPS[STOPS.len() - 1] - metres(Clip::Stop, self.seconds)
    }

    /// The metres that one who jogs still goes if he lets the key go now: he walks on until a first step
    /// begins, and stops with it.
    fn left_after_the_jog(&self) -> f32 {
        let mut walks = *self;
        let mut metres = SLOWS_DOWN;
        while walks.clip != Clip::Stop {
            metres += walks.tick(Doing::Stands, 1.0).speed * TICK;
        }
        metres + walks.left_to_go()
    }

    fn playing(&self) -> Playing {
        let [first, second] = pieces(self.clip);
        let left = first + second - self.seconds;
        if self.seconds < first {
            Playing {
                clip: self.clip,
                step: Step::First,
                step_left: first - self.seconds,
                left,
            }
        } else {
            Playing {
                clip: self.clip,
                step: Step::Second,
                step_left: left,
                left,
            }
        }
    }

    /// He plays `clip` from now on. Whether that is a new move.
    fn goes_over(&mut self, clip: Clip) -> bool {
        if clip == self.clip {
            return false;
        }
        let Playing {
            step, step_left, ..
        } = self.playing();
        let in_step = matches!(
            (self.clip, clip),
            (Clip::Start, Clip::Walk) | (Clip::Walk, Clip::Stop)
        );
        // A walking clip that joins others takes over their step and how far it has got. The jog that a man falls into
        // from where he stands begins with its second step, as the game's own forward clips do.
        self.seconds = match (step, clip) {
            (_, Clip::Stand | Clip::Start) => 0.0,
            (_, Clip::Jog) if self.clip == Clip::Stand => JOG_STEP,
            (step, Clip::Walk | Clip::Stop | Clip::Jog) => {
                let at = step as usize;
                let begun = 1.0 - step_left / pieces(self.clip)[at];
                pieces(clip)[..at].iter().sum::<f32>() + begun * pieces(clip)[at]
            }
        };
        self.clip = clip;
        !in_step
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ticks that a move takes to come in (0.3 s).
    const COMES_IN: f32 = 6.0;

    /// Two calm walks of the game on flat ground, tick by tick: what his keys said, and how far he was
    /// after it (docs/notes/calm_walk.md).
    fn walks() -> Vec<Vec<(Doing, f32)>> {
        let tick = |line: &str| {
            let (doing, metres) = line.split_once(' ').unwrap();
            (
                if doing == "walks" {
                    Doing::Walks
                } else {
                    Doing::Stands
                },
                metres.parse().unwrap(),
            )
        };
        let ticks = |walk: &str| {
            walk.lines()
                .filter(|line| !line.starts_with('#'))
                .map(tick)
                .collect()
        };
        include_str!("../runs/walks.txt")
            .split("\n\n")
            .map(ticks)
            .collect()
    }

    #[test]
    fn he_is_where_the_game_has_him() {
        for walk in walks() {
            let (mut gait, mut at, mut since) = (Gait::of(Doing::Stands), 0.0, COMES_IN);
            for (tick, (doing, metres)) in walk.into_iter().enumerate() {
                let Stride { speed, anew } = gait.tick(doing, 1.0);
                since = if anew { 1.0 } else { since + 1.0 };
                at += speed * TICK * (since / COMES_IN).min(1.0);
                assert!(
                    (at - metres).abs() < 0.03,
                    "tick {tick}: {at} m, in the game {metres} m"
                );
            }
            assert!(gait.stands());
        }
    }

    /// How far beside a point he comes to stand who lets the key go by `lets_go`.
    fn beside(point: f32) -> f32 {
        let (mut gait, mut at) = (Gait::of(Doing::Stands), 0.0);
        let mut doing = Doing::Walks;
        for _ in 0..1000 {
            if gait.lets_go(point - at) {
                doing = Doing::Stands;
            }
            at += gait.tick(doing, 1.0).speed * TICK;
            if doing == Doing::Stands && gait.stands() {
                return at - point;
            }
        }
        panic!("he never stands")
    }

    #[test]
    fn he_comes_to_stand_a_step_beside_a_point_at_most() {
        for tenth in 57..300 {
            let point = tenth as f32 / 10.0;
            assert!(
                beside(point).abs() < STEP_METRES + 0.1,
                "{point} m: {}",
                beside(point)
            );
        }
    }

    /// The shortest walk of a man with this factor: its ticks and its metres.
    fn shortest(factor: f32) -> (u32, f32) {
        let (mut gait, mut at) = (Gait::of(Doing::Stands), 0.0);
        let mut doing = Doing::Walks;
        for tick in 1..1000 {
            if gait.lets_go(0.0) {
                doing = Doing::Stands;
            }
            at += gait.tick(doing, factor).speed * TICK;
            if doing == Doing::Stands && gait.stands() {
                return (tick, at);
            }
        }
        panic!("he never stands")
    }

    #[test]
    fn a_slower_man_takes_longer_and_goes_as_far() {
        let ((ticks, metres), (slow_ticks, slow_metres)) = (shortest(1.0), shortest(0.8));
        assert!(slow_ticks > ticks, "{slow_ticks} and {ticks} ticks");
        assert!(
            (slow_metres - metres).abs() < 0.01,
            "{slow_metres} and {metres} m"
        );
    }

    /// The table that the clips' pack is made by (scripts/calm-walk/calm_clips.py) has the same numbers.
    #[test]
    fn the_clips_are_those_of_the_pack() {
        const FRAMES_A_SECOND: f32 = 30.0;
        let table = include_str!("../../../scripts/calm-walk/calm_clips.py");
        for (name, clip) in [
            ("stand", Clip::Stand),
            ("walk", Clip::Walk),
            ("start", Clip::Start),
            ("stop", Clip::Stop),
            ("jog", Clip::Jog),
        ] {
            let row = table
                .lines()
                .find_map(|line| line.trim().strip_prefix(&format!("'{name}': Clip(")))
                .unwrap();
            let row: Vec<&str> = row.trim_end_matches("),").split(", ").collect();
            let number = |column: usize| row[column].parse::<f32>().unwrap();
            let [first, second] = pieces(clip);
            assert_eq!(number(0), clip.slot() as f32, "{name}'s slot");
            for (what, ours, packs, apart) in [
                (
                    "frames",
                    (first + second) * FRAMES_A_SECOND,
                    number(2),
                    0.01,
                ),
                ("second piece", first * FRAMES_A_SECOND, number(3), 0.01),
                ("metres", metres(clip, first + second), number(4), 0.001),
            ] {
                assert!(
                    (ours - packs).abs() < apart,
                    "{name}'s {what}: {ours}, the pack's {packs}"
                );
            }
        }
    }

    /// How far beside a point he comes to stand who jogs to it and lets the key go by `lets_go`. The game lets one clip give
    /// way to the next over [`COMES_IN`] ticks, and so does his speed here.
    fn beside_after_a_jog(point: f32) -> f32 {
        let (mut gait, mut at) = (Gait::of(Doing::Stands), 0.0);
        let (mut doing, mut from, mut now, mut since) = (Doing::Jogs, 0.0, 0.0, COMES_IN);
        for _ in 0..1000 {
            if gait.lets_go(point - at) {
                doing = Doing::Stands;
            }
            let Stride { speed, anew } = gait.tick(doing, 1.0);
            if anew {
                (from, since) = (now, 0.0);
            }
            since += 1.0;
            now = from + (speed - from) * (since / COMES_IN).min(1.0);
            at += now * TICK;
            if doing == Doing::Stands && gait.stands() {
                return at - point;
            }
        }
        panic!("he never stands")
    }

    #[test]
    fn he_jogs_as_fast_as_a_player_walks_and_comes_to_stand_by_the_point() {
        let mut gait = Gait::of(Doing::Jogs);
        assert!((gait.tick(Doing::Jogs, 1.0).speed - 3.71).abs() < 0.001);
        for tenth in 80..300 {
            let point = tenth as f32 / 10.0;
            let beside = beside_after_a_jog(point);
            assert!(beside.abs() < STEP_METRES + 0.1, "{point} m: {beside}");
        }
    }

    #[test]
    fn made_calm_while_he_runs_he_walks_on() {
        let mut gait = Gait::of(Doing::Walks);
        let Stride { speed, .. } = gait.tick(Doing::Walks, 1.0);
        assert!((speed - 1.55).abs() < 0.01, "{speed}");
    }
}
