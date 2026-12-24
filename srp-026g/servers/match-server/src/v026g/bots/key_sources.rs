//! [keys] Where each change of a bot's walk keys and crouch key comes from: the stage of the drive tick that last set them
//! (`drive::drive_tick`). A debug trace that decides nothing.
//!
//! A tick's keys start as one origin's (the motor's pick of the eight-way set, another motor walk, an unstick replay) and pass
//! the drive's stages in their order (the side step, the step apart, the queue, the lip guard, the own-trap guard, the stance,
//! the reflex's keys, lining up, the riser, the jump, the carry, the legs). [`Tick`] notes the last stage that changed the walk
//! set (FORWARD, BACK, LEFT, RIGHT) and the last that changed the crouch key. [`Trail`] compares the sent keys with the last
//! tick's: a change of the walk set is counted by the owner of the set before and after it (a stage's own change, or a
//! hand-over: the lip guard let go and the motor's set came back), and so is a crouch key held for one tick only.
//! A chatter is the owner's recording measure: the walk set changing 6 or more times within 2 s; each is counted once for
//! every stage that owned a set in it.
//!
//! The counts are summed over every bot of the server and written at the match end ([`line`]); with the bot's trace on, each
//! chatter and each one-tick crouch is a trace record too ([`Trail::sent`]).

use std::collections::VecDeque;

use mapdata::Vec3;

use crate::v026g::drive::key;

use super::counters::{Count, here, parts, take_all};

/// The walk keys.
const WALK: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;
/// A chatter: this many changes of the walk set …
const CHATTER_CHANGES: usize = 6;
/// … within this long, ms (the recording measure of the owner's matches, `h3_rec_measures_v3.py`).
const CHATTER_MS: u32 = 2_000;

/// The drive tick's sources of keys, in the order they act.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Stage {
    /// The unstick replay's keys (`drive::unstick_replay`).
    Unstick,
    /// The motor's eight-way set nearest the way to go (`Motor::pick_keys`).
    MotorPick,
    /// Another motor walk: a jump's line (forward only), a step by keys, a landing's cancel, a stand.
    MotorOther,
    /// The side step or the weave of an aimed walk.
    SideStep,
    /// The step apart from a teammate inside the body, or its ease.
    Apart,
    /// The queue behind a teammate.
    Queue,
    /// A calm man's straight walk, and the key let go for his stop.
    Calm,
    /// The lip guard's swap or brake.
    LipGuard,
    /// The own-trap guard.
    OwnTrap,
    /// The play's crouch or sneak.
    Stance,
    /// The reflex's keys (its crouch to fire, its sights) and the play's held keys and presses.
    Reflex,
    /// Lining up for a jump: the crouch let go.
    LiningUp,
    /// The riser's walk.
    Riser,
    /// The jump's press and hold (a press from a crouch holds it).
    Jump,
    /// The reflex's keys at a shot's clip end.
    Sent,
    /// The carry of a route jump through its clip.
    Carry,
    /// The legs: the creep of both legs broken and the legs' gate.
    Legs,
}

const STAGES: usize = Stage::Legs as usize + 1;

impl Stage {
    const ALL: [Stage; STAGES] = [
        Stage::Unstick,
        Stage::MotorPick,
        Stage::MotorOther,
        Stage::SideStep,
        Stage::Apart,
        Stage::Queue,
        Stage::Calm,
        Stage::LipGuard,
        Stage::OwnTrap,
        Stage::Stance,
        Stage::Reflex,
        Stage::LiningUp,
        Stage::Riser,
        Stage::Jump,
        Stage::Sent,
        Stage::Carry,
        Stage::Legs,
    ];

    fn word(self) -> &'static str {
        match self {
            Stage::Unstick => "unstick",
            Stage::MotorPick => "motor pick",
            Stage::MotorOther => "motor other",
            Stage::SideStep => "side step",
            Stage::Apart => "apart",
            Stage::Queue => "queue",
            Stage::Calm => "calm",
            Stage::LipGuard => "lip guard",
            Stage::OwnTrap => "own trap",
            Stage::Stance => "stance",
            Stage::Reflex => "reflex",
            Stage::LiningUp => "lining up",
            Stage::Riser => "riser",
            Stage::Jump => "jump",
            Stage::Sent => "clip end",
            Stage::Carry => "carry",
            Stage::Legs => "legs",
        }
    }
}

/// [F5] How the motor steered on a tick its walk keys came from (`Motor::steer`), for the chatter records: the way it wanted, the
/// view, the point it steered at and the route there. A trace that decides nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Steer {
    /// The heading the walk wanted (rad, the game's yaw), the view's yaw after the tick's turn, and the way off the view (rad).
    pub(super) heading: f32,
    pub(super) yaw: f32,
    pub(super) relative: f32,
    /// The point steered at and its flat distance from the feet, m.
    pub(super) target: Vec3,
    pub(super) dist: f32,
    /// The route's progress at the feet (m) and the leg it is on (`Route::segment`).
    pub(super) s: f32,
    pub(super) leg: usize,
    /// Whether the motor walks (not stopped to turn on the spot, `Feel::stop_turn`), the walk aimed (the view the aim's, the keys
    /// by the way), and the walk on a jump's line.
    pub(super) walking: bool,
    pub(super) aimed: bool,
    pub(super) lined: bool,
    /// Which motor branch chose `target` (e.g. `jump`, `flown_drop`, `precise_line`, `aim_clear_laned`, `aim_clear_step_cap`, `aim_clear`, `aim_unclear`).
    pub(super) source: &'static str,
}

impl Steer {
    fn json(&self) -> serde_json::Value {
        let r2 = |v: f32| (v * 100.0).round() / 100.0;
        serde_json::json!({
            "heading": r2(self.heading),
            "yaw": r2(self.yaw),
            "rel": r2(self.relative),
            "target": [r2(self.target.x), r2(self.target.y), r2(self.target.z)],
            "dist": r2(self.dist),
            "s": r2(self.s),
            "leg": self.leg,
            "walking": self.walking,
            "aimed": self.aimed,
            "lined": self.lined,
            "source": self.source,
        })
    }
}

/// One tick's keys as the stages pass them on.
#[derive(Clone, Copy, Debug)]
pub(super) struct Tick {
    /// The keys after the last stage noted, and the origin's; none before the origin is noted.
    at: Option<(u32, Stage)>,
    walk_by: Stage,
    crouch_by: Stage,
    /// [F5] The motor's steering this tick, if its walk made the keys ([`Self::steered`]).
    steer: Option<Steer>,
}

impl Default for Tick {
    fn default() -> Self {
        Self { at: None, walk_by: Stage::MotorOther, crouch_by: Stage::MotorOther, steer: None }
    }
}

impl Tick {
    /// The tick's keys as their origin made them.
    pub(super) fn begin(&mut self, origin: Stage, keys: u32) {
        *self = Self { at: Some((keys, origin)), walk_by: origin, crouch_by: origin, steer: None };
    }

    /// [F5] The motor's steering of this tick (`Motor::steer`): kept on each walk-set change of a chatter record.
    pub(super) fn steered(&mut self, steer: Option<Steer>) {
        self.steer = steer;
    }

    /// The keys after `stage`: it owns the walk set or the crouch key if it changed them.
    pub(super) fn after(&mut self, stage: Stage, keys: u32) {
        let Some((before, origin)) = self.at else {
            return;
        };
        if keys & WALK != before & WALK {
            self.walk_by = stage;
        }
        if keys & key::CROUCH != before & key::CROUCH {
            self.crouch_by = stage;
        }
        self.at = Some((keys, origin));
    }

    /// Begun (an origin noted) or begun now by `origin` with `keys`.
    pub(super) fn begun_or(&mut self, origin: Stage, keys: u32) {
        if self.at.is_none() {
            self.begin(origin, keys);
        }
    }
}

/// One bot's sent keys over the ticks.
#[derive(Clone, Debug)]
pub(super) struct Trail {
    sent: u32,
    walk_by: Stage,
    /// The walk set's changes within [`CHATTER_MS`]: their time, their owners before and after, and the motor's steering then.
    recent: VecDeque<(u32, Stage, Stage, Option<Steer>)>,
    /// The crouch key held since this tick, by this stage, for this many ticks.
    crouch: Option<(u32, Stage, u32)>,
    /// The last tick's time: a gap (dead, not driven) starts the trail again.
    last: Option<u32>,
}

impl Default for Trail {
    fn default() -> Self {
        Self { sent: 0, walk_by: Stage::MotorOther, recent: VecDeque::new(), crouch: None, last: None }
    }
}

/// A drive tick is 50 ms; a longer gap than this, ms, is not the next tick.
const NEXT_TICK_MS: u32 = 120;

impl Trail {
    /// The keys sent this tick (`tick` the stages' owners): counted, and for a traced bot the records of a chatter or a one-tick
    /// crouch.
    pub(super) fn sent(&mut self, tick: &Tick, keys: u32, time: u32, firing: bool, place: usize, traced: Option<&mut Vec<serde_json::Value>>) {
        let next = self.last.is_some_and(|last| time.wrapping_sub(last) <= NEXT_TICK_MS);
        self.last = Some(time);
        if !next {
            *self = Self { sent: keys, walk_by: tick.walk_by, last: Some(time), ..Self::default() };
            self.crouch = (keys & key::CROUCH != 0).then_some((time, tick.crouch_by, 1));
            return;
        }
        let mut records = Vec::new();
        if keys & WALK != self.sent & WALK {
            count_change(self.walk_by, tick.walk_by, firing);
            self.recent.push_back((time, self.walk_by, tick.walk_by, tick.steer));
            while self.recent.front().is_some_and(|&(at, _, _, _)| time.wrapping_sub(at) > CHATTER_MS) {
                self.recent.pop_front();
            }
            if self.recent.len() >= CHATTER_CHANGES {
                let mut owners = [false; STAGES];
                for &(_, before, after, _) in &self.recent {
                    owners[before as usize] = true;
                    owners[after as usize] = true;
                }
                count_chatter(&owners, firing);
                let words: Vec<&str> = Stage::ALL.iter().filter(|stage| owners[**stage as usize]).map(|stage| stage.word()).collect();
                let changes: Vec<String> = self.recent.iter().map(|&(at, before, after, _)| format!("{at} {}>{}", before.word(), after.word())).collect();
                // [F5] The motor's steering at each change (null where its walk did not make the keys), in the changes' order.
                let steer: Vec<serde_json::Value> = self.recent.iter().map(|(_, _, _, steer)| steer.map_or(serde_json::Value::Null, |s| s.json())).collect();
                records.push(serde_json::json!({ "t": time, "bot": place, "key_chatter": words, "changes": changes, "steer": steer, "firing": firing }));
                self.recent.clear();
            }
        }
        self.walk_by = tick.walk_by;
        let crouched = keys & key::CROUCH != 0;
        self.crouch = match (self.crouch, crouched) {
            (None, true) => Some((time, tick.crouch_by, 1)),
            (Some((at, by, ticks)), true) => Some((at, by, ticks + 1)),
            (Some((at, by, 1)), false) => {
                count_blip(by);
                records.push(serde_json::json!({ "t": at, "bot": place, "crouch_blip": by.word(), "keys": format!("{:#x}>{:#x}", self.sent & 0x3ff, keys & 0x3ff) }));
                None
            }
            (Some(_), false) | (None, false) => None,
        };
        self.sent = keys;
        if let Some(traced) = traced {
            traced.extend(records);
        }
    }
}

parts! {
    /// The walk set's changes, by the owner before and after, not firing.
    changes: [Count; STAGES * STAGES],
    /// The changes with the trigger held.
    changes_firing: Count,
    /// Chatters not firing, and for each stage those it owned a set in.
    chatters: Count,
    chatter_by: [Count; STAGES],
    chatters_firing: Count,
    /// One-tick crouches by the stage that set the key.
    blips: [Count; STAGES],
    /// The motor's pick: sets changed after the hold (the nearest set moved on), at once (the way swung over
    /// `motor::KEY_FORCE_RAD`), and picks begun with no set held.
    picks: [Count; 3],
}

fn count_change(before: Stage, after: Stage, firing: bool) {
    here(|c| {
        if firing {
            c.key_sources.changes_firing.add(1);
        } else {
            c.key_sources.changes[before as usize * STAGES + after as usize].add(1);
        }
    });
}

fn count_chatter(owners: &[bool; STAGES], firing: bool) {
    here(|c| {
        if firing {
            c.key_sources.chatters_firing.add(1);
            return;
        }
        c.key_sources.chatters.add(1);
        for (count, owned) in c.key_sources.chatter_by.iter().zip(owners) {
            count.add(u64::from(*owned));
        }
    });
}

fn count_blip(by: Stage) {
    here(|c| c.key_sources.blips[by as usize].add(1));
}

/// How the motor's pick changed its set ([`pick`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    /// The nearest set moved on after the set was held its ticks.
    AfterHold,
    /// The way swung too far from the held set: let go at once.
    Forced,
    /// No set held (a walk begun, a gap): the nearest set.
    Fresh,
}

/// A change of the motor's picked set.
pub(super) fn pick(how: Pick) {
    here(|c| c.key_sources.picks[how as usize].add(1));
}

/// The match-end lines, and the counts zero again.
pub(super) fn lines() -> Vec<String> {
    here(|c| lines_of(&c.key_sources))
}

fn lines_of(counts: &Parts) -> Vec<String> {
    let changes = take_all(&counts.changes);
    let total: u64 = changes.iter().sum();
    let mut pairs: Vec<(u64, usize)> = changes.iter().copied().enumerate().filter(|&(_, n)| n > 0).map(|(i, n)| (n, i)).collect();
    pairs.sort_by(|a, b| b.cmp(a));
    let pairs: Vec<String> = pairs
        .iter()
        .map(|&(n, i)| {
            let (before, after) = (Stage::ALL[i / STAGES], Stage::ALL[i % STAGES]);
            if before == after { format!("{} {n}", before.word()) } else { format!("{}>{} {n}", before.word(), after.word()) }
        })
        .collect();
    let firing = counts.changes_firing.take();
    let chatters = counts.chatters.take();
    let chatter_by: Vec<String> = Stage::ALL
        .iter()
        .filter_map(|stage| {
            let n = counts.chatter_by[*stage as usize].take();
            (n > 0).then(|| format!("{} {n}", stage.word()))
        })
        .collect();
    let chatters_firing = counts.chatters_firing.take();
    let blips: Vec<String> = Stage::ALL
        .iter()
        .filter_map(|stage| {
            let n = counts.blips[*stage as usize].take();
            (n > 0).then(|| format!("{} {n}", stage.word()))
        })
        .collect();
    let [after_hold, forced, fresh] = take_all(&counts.picks);
    vec![
        format!(
            "walk key changes in this match, not firing: {total}, by owner before>after: {}; firing: {firing}; the motor's pick changed its set {after_hold} after the hold, {forced} at once (the way swung), {fresh} with none held",
            pairs.join(", ")
        ),
        format!(
            "walk key chatters ({CHATTER_CHANGES}+ changes in {CHATTER_MS} ms) in this match, not firing: {chatters}, a stage owning a set in it: {}; firing: {chatters_firing}",
            chatter_by.join(", ")
        ),
        format!("crouch keys held one tick in this match, by the stage that set it: {}", blips.join(", ")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stage_owns_what_it_changed_and_a_hand_over_is_counted_by_both_owners() {
        let mut trail = Trail::default();
        let mut traced = Vec::new();
        let mut tick = Tick::default();
        // Walking forward by the motor's pick for a few ticks.
        for t in 0..3 {
            tick.begin(Stage::MotorPick, key::FORWARD | key::LEFT);
            trail.sent(&tick, key::FORWARD | key::LEFT, t * 50, false, 1, Some(&mut traced));
        }
        // The lip guard takes the side key away and adds the crouch for one tick.
        tick.begin(Stage::MotorPick, key::FORWARD | key::LEFT);
        tick.after(Stage::SideStep, key::FORWARD | key::LEFT);
        tick.after(Stage::LipGuard, key::FORWARD | key::CROUCH);
        assert_eq!((tick.walk_by, tick.crouch_by), (Stage::LipGuard, Stage::LipGuard));
        trail.sent(&tick, key::FORWARD | key::CROUCH, 150, false, 1, Some(&mut traced));
        // The motor's set comes back.
        tick.begin(Stage::MotorPick, key::FORWARD | key::LEFT);
        trail.sent(&tick, key::FORWARD | key::LEFT, 200, false, 1, Some(&mut traced));
        assert_eq!(traced.len(), 1, "{traced:?}");
        assert_eq!(traced[0]["crouch_blip"], "lip guard");
        assert_eq!(trail.recent.iter().map(|&(_, b, a, _)| (b, a)).collect::<Vec<_>>(), [(Stage::MotorPick, Stage::LipGuard), (Stage::LipGuard, Stage::MotorPick)]);
    }

    #[test]
    fn six_changes_in_two_seconds_are_a_chatter_and_a_gap_starts_again() {
        let mut trail = Trail::default();
        let mut traced = Vec::new();
        let mut tick = Tick::default();
        let sets = [key::FORWARD, key::FORWARD | key::LEFT];
        for i in 0..7u32 {
            tick.begin(Stage::MotorPick, sets[i as usize % 2]);
            trail.sent(&tick, sets[i as usize % 2], 1_000 + i * 100, false, 3, Some(&mut traced));
        }
        assert_eq!(traced.len(), 1, "{traced:?}");
        assert_eq!(traced[0]["key_chatter"], serde_json::json!(["motor pick"]));
        assert_eq!(traced[0]["steer"].as_array().map(Vec::len), Some(6), "one steering entry a change (null: none noted)");
        // A gap: no change is counted across it.
        tick.begin(Stage::MotorPick, key::BACK);
        trail.sent(&tick, key::BACK, 10_000, false, 3, Some(&mut traced));
        assert!(trail.recent.is_empty());
    }
}
