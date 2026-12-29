//! Whether a player alone is stuck beyond doubt ([`Nowhere`]): it then gives its life up after [`GIVES_UP_MS`] of trying in vain, and not
//! only after a bot's longer wait with nothing left to try ([`super::Stuck::hopeless`], `UnstickTuning::suicide_after_ms`). Whatever is not
//! clear counts as not stuck, and that wait holds.
//!
//! Beyond doubt is, all from one place it has not left by [`AWAY_M`]: it held walk keys for its goal for so long ([`Shown::tries`]: no
//! fight, no hit, no drug, sound legs, no way out of a pocket under way), its play stepped back and then went by the keys, and one of the two
//! proofs ([`Proof`]): two ways failed it ([`super::Stuck::ways_failed`], the router's "no way" for one) and no zone about it opens a way by
//! itself ([`way_opens`]); or no key moved the body at all. For the second the keys need not be held all that time ([`HELD_KEYS_MS`]): on the
//! live server a held body's bot sends none for about half of it, since the reckoning gets to the end of each step and a new way is asked for.
//!
//! The body is the worlds' ([`BodySeen`]), and time counts once a newer world shows it again ([`ByWorlds`]): between two worlds a bot's feet
//! are the server's own reckoning of its keys, which walks on where the game holds the body, and with no world coming every body stands still.

use mapdata::{NodeId, Vec3};

use super::super::dead_links::FailedLink;
use super::super::side::Side;
use super::super::tactics::{NoGate, Tactics};
use super::Stuck;
use crate::v026g::drive::key;

const GIVES_UP_MS: u32 = 30_000;
/// A body so far from the place, across or up or down, got somewhere, metres; a jump on the spot does not.
const AWAY_M: f32 = 3.0;
/// The time after an enemy's hit does not count for so long, ms.
const HIT_MS: u32 = 5_000;
/// Zones farther along a way than this do not hold the bot here, metres.
pub(in super::super) const ROUND_M: f32 = 15.0;
const WAYS_FAILED: usize = 2;
/// A body the keys move less than this is held where it is (half through a handrail), metres. A free one walks as far in the first moment of
/// them, so [`HELD_KEYS_MS`] of them within the [`GIVES_UP_MS`] say it.
const HELD_M: f32 = 0.1;
const HELD_KEYS_MS: u32 = 10_000;
const STEPS_BACK: u32 = 2;
const MOVES: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;
/// Two links given up that end this near each other are one way, metres: the jumps up one ledge side by side, the steps along one wall.
const ONE_WAY_M: f32 = 1.0;
/// The failed links kept, the latest ones (a walk given up is several steps).
const FAILS_KEPT: usize = 32;

/// A body as the latest world shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct BodySeen {
    pub(in super::super) feet: Vec3,
    /// That world's time, ms.
    pub(in super::super) world_ms: u32,
    /// Another's body stands against it ([`super::BESIDE_M`]): enemies hold each other in the game, and either may step away at any moment.
    pub(in super::super) beside: bool,
}

/// Time that counts once a newer world shows the body again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct ByWorlds {
    world_ms: u32,
    unseen_ms: u32,
}

impl ByWorlds {
    pub(in super::super) fn new(world_ms: u32) -> Self {
        Self { world_ms, unseen_ms: 0 }
    }

    /// `ms` more of trying at a think whose latest world is of `world_ms`: what counts now. A think that does not try leaves it for the next.
    pub(in super::super) fn count(&mut self, ms: u32, tries: bool, world_ms: u32) -> u32 {
        self.unseen_ms += ms;
        if !tries || world_ms <= self.world_ms {
            return 0;
        }
        self.world_ms = world_ms;
        std::mem::take(&mut self.unseen_ms)
    }
}

/// What a think of a bot's shows of it.
#[derive(Clone, Copy, Debug)]
pub(in super::super) struct Shown {
    pub(in super::super) side: Side,
    pub(in super::super) now: u32,
    pub(in super::super) body: BodySeen,
    /// It is in a run of the play that steps back when it gets nowhere (Prowl), and whether that sends it by the keys alone now.
    pub(in super::super) prowls: bool,
    pub(in super::super) by_keys: bool,
    /// The keys its drive sent last.
    pub(in super::super) keys: u32,
    pub(in super::super) man_in_sight: bool,
    pub(in super::super) aims_at_one: bool,
    pub(in super::super) last_hit_ms: Option<u32>,
    /// A drug it took is still at work.
    pub(in super::super) heals: bool,
    /// Its legs take every key: no wound, no hard landing.
    pub(in super::super) sound_legs: bool,
    /// It tries the ways out of a pocket (`escape.rs`), or gave them up, which has its own rule.
    pub(in super::super) in_pocket: bool,
}

impl Shown {
    /// Whether it means to get on from here and nothing else has it stay.
    fn wants(&self) -> bool {
        matches!(self.side, Side::Lone(_))
            && self.prowls
            && !self.man_in_sight
            && !self.aims_at_one
            && !self.heals
            && self.sound_legs
            && !self.in_pocket
            && !self.body.beside
            && self.last_hit_ms.is_none_or(|at| self.now >= at.saturating_add(HIT_MS))
    }

    /// Whether it tries to: with a walk key held.
    fn tries(&self) -> bool {
        self.wants() && self.keys & MOVES != 0
    }
}

/// The time between two thinks that both found it so, counted [`ByWorlds`].
#[derive(Clone, Copy, Debug)]
struct Time {
    ms: u32,
    /// Whether the latest think found it so.
    runs: bool,
    seen: ByWorlds,
}

impl Time {
    fn new(runs: bool, world_ms: u32) -> Self {
        Self { ms: 0, runs, seen: ByWorlds::new(world_ms) }
    }

    /// A think `ms` after the one before, with the body in the world of `world_ms`.
    fn think(&mut self, runs: bool, ms: u32, world_ms: u32) {
        self.ms += self.seen.count(if runs && self.runs { ms } else { 0 }, runs, world_ms);
        self.runs = runs;
    }

    /// Whether it goes on now and has for so long.
    fn is_over(&self, ms: u32) -> bool {
        self.runs && self.ms >= ms
    }
}

/// The clock of a player alone that gets nowhere.
#[derive(Clone, Debug, Default)]
pub(in super::super) struct Nowhere {
    stay: Option<Stay>,
}

#[derive(Clone, Copy, Debug)]
struct Stay {
    at: Vec3,
    since: u32,
    /// Its latest think there.
    thought: u32,
    /// How long it has tried there.
    tried: Time,
    by_keys: bool,
    /// The router had no way for it from there.
    no_way: bool,
    held: Held,
}

/// The point the body has not moved from by [`HELD_M`] across (a hop gets it nowhere), how long it has meant to get on since it is there, how
/// long of that with a walk key held, and whether by the keys alone too.
#[derive(Clone, Copy, Debug)]
struct Held {
    at: Vec3,
    wanted: Time,
    tried: Time,
    by_keys: bool,
}

impl Held {
    fn new(shown: &Shown) -> Self {
        let BodySeen { feet, world_ms, .. } = shown.body;
        Self { at: feet, wanted: Time::new(shown.wants(), world_ms), tried: Time::new(shown.tries(), world_ms), by_keys: false }
    }
}

/// Why it is stuck beyond doubt.
#[derive(Clone, Debug, PartialEq)]
pub(in super::super) enum Proof {
    /// These ways failed it, and the router had none (`no_way`).
    WaysFailed { links: Vec<FailedLink>, no_way: bool },
    /// No key moved the body: no zone does that and none ends it.
    Held,
}

/// What a player alone tried in vain, for the log's line.
#[derive(Clone, Debug)]
pub(in super::super) struct GivesUp {
    pub(in super::super) tried_ms: u32,
    pub(in super::super) there_ms: u32,
    pub(in super::super) proof: Proof,
    steps_back: u32,
}

impl Nowhere {
    /// A think of the bot's. `no_way_at`: when its drive's search last found no way to its goal.
    pub(in super::super) fn think(&mut self, shown: &Shown, no_way_at: Option<u32>) {
        let (tries, BodySeen { feet, world_ms, .. }) = (shown.tries(), shown.body);
        match &mut self.stay {
            Some(stay) if stay.at.distance_xz(feet) < AWAY_M && (stay.at.y - feet.y).abs() < AWAY_M => {
                let ms = shown.now.saturating_sub(stay.thought);
                let by_keys = tries && shown.by_keys;
                stay.tried.think(tries, ms, world_ms);
                stay.by_keys |= by_keys;
                if stay.held.at.distance_xz(feet) > HELD_M {
                    stay.held = Held::new(shown);
                } else {
                    stay.held.wanted.think(shown.wants(), ms, world_ms);
                    stay.held.tried.think(tries, ms, world_ms);
                }
                stay.held.by_keys |= by_keys;
                stay.no_way |= no_way_at.is_some_and(|at| at >= stay.since);
                stay.thought = shown.now;
            }
            stay => {
                let since = shown.now;
                *stay = Some(Stay { at: feet, since, thought: since, tried: Time::new(tries, world_ms), by_keys: false, no_way: false, held: Held::new(shown) });
            }
        }
    }

    /// Whether it is stuck beyond doubt, but for the zones ([`way_opens`]). `steps_back`: how often its play stepped back at this place.
    pub(in super::super) fn gives_up(&self, stuck: &Stuck, steps_back: u32) -> Option<GivesUp> {
        let stay = self.stay.filter(|_| steps_back >= STEPS_BACK)?;
        let held = stay.held;
        let (tried_ms, proof) = if held.wanted.is_over(GIVES_UP_MS) && held.tried.ms >= HELD_KEYS_MS && held.by_keys {
            (held.tried.ms, Proof::Held)
        } else if stay.tried.is_over(GIVES_UP_MS) && stay.by_keys {
            let (links, no_way) = (stuck.ways_failed(stay.since), stay.no_way);
            if links.len() + usize::from(no_way) < WAYS_FAILED {
                return None;
            }
            (stay.tried.ms, Proof::WaysFailed { links, no_way })
        } else {
            return None;
        };
        Some(GivesUp { tried_ms, there_ms: stay.thought.saturating_sub(stay.since), proof, steps_back })
    }

    /// A way opens by itself: its trying begins anew.
    pub(in super::super) fn waits(&mut self) {
        if let Some(stay) = &mut self.stay {
            stay.tried.ms = 0;
        }
    }
}

impl GivesUp {
    /// What failed, for the log.
    pub(in super::super) fn text(&self) -> String {
        let at = |p: Vec3| format!("({:.1}, {:.1}, {:.1})", p.x, p.y, p.z);
        let failed = match &self.proof {
            Proof::WaysFailed { links, no_way } => {
                let mut ways: Vec<String> = links.iter().map(|w| format!("{:?} {} to {}", w.kind, at(w.take_off), at(w.landing))).collect();
                ways.extend(no_way.then(|| "the router found no way".to_owned()));
                format!("failed: {}", ways.join(", "))
            }
            Proof::Held => "no key moved the body".to_owned(),
        };
        format!("{failed}, stepped back {} times, by the keys too", self.steps_back)
    }
}

impl Stuck {
    /// Keeps a link the body gave up at `time`.
    pub(super) fn keep_fail(&mut self, time: u32, link: FailedLink) {
        if self.fails.len() >= FAILS_KEPT {
            self.fails.remove(0);
        }
        self.fails.push((time, link));
    }

    /// The ways that failed the body since `since`, one link of each: the links given up at one time are one way, and so are two that end
    /// side by side ([`ONE_WAY_M`]).
    pub(super) fn ways_failed(&self, since: u32) -> Vec<FailedLink> {
        let one_way = |a: &FailedLink, b: &FailedLink| (a.landing - b.landing).length() < ONE_WAY_M;
        let fails: Vec<(u32, FailedLink)> = self.fails.iter().copied().filter(|&(at, _)| at >= since).collect();
        let mut ways = Vec::new();
        for (k, (at, link)) in fails.iter().enumerate() {
            let earlier = &fails[..k];
            let together = fails[k..].iter().take_while(|(time, _)| time == at);
            let known = |(_, link): &(u32, FailedLink)| earlier.iter().any(|(_, old)| one_way(old, link));
            if earlier.last().is_none_or(|(time, _)| time != at) && !together.clone().any(known) {
                ways.push(*link);
            }
        }
        ways
    }

    /// Whether a hard landing still locks the body at `now`.
    pub(in super::super) fn fall_locked(&self, now: u32) -> bool {
        now < self.fall_lock_until
    }
}

/// Whether a way from `feet` to one of `ends`, over none of the `failed` links, is shut near the bot ([`ROUND_M`]) by zones that switch off by
/// themselves, or may be: one whose schedule is not known counts too.
pub(in super::super) fn way_opens(tactics: &Tactics, feet: Vec3, ends: &[Vec3], failed: &[FailedLink], now: u32, side: Option<i32>) -> bool {
    let grid = &tactics.world.grid;
    let shut = |node: NodeId| failed.iter().any(|link| super::Shut::for_match(super::ShutKind::Jump, link.landing).covers(grid.position(node)));
    ends.iter().any(|&end| match tactics.gate_walk_past(feet, end, now, side, (&shut, ROUND_M)) {
        Ok(opens) => opens > now,
        Err(NoGate::At { at, .. }) => !grid.locate(at, 1.0).is_some_and(|node| tactics.hazards.only_fixed_at(node)),
        Err(NoGate::NoWay) => false,
    })
}

#[cfg(test)]
mod tests {
    use super::super::super::dead_links::FailedKind;
    use super::super::super::tactics::tests::ringed_island;
    use super::*;
    use crate::v026g::bots::anomalies::Control;
    use crate::v026g::bots::hazards::Activity;

    const HERE: Vec3 = Vec3::new(62.5, 23.2, 74.9);

    /// A player alone that means to get on, and moves about the place as it tries; a world shows it at every think.
    fn trying(now: u32) -> Shown {
        let turn = now as f32 / 700.0;
        Shown {
            side: Side::Lone(0),
            now,
            body: BodySeen { feet: HERE + Vec3::new(turn.sin(), 0.0, turn.cos()) * 0.5, world_ms: now, beside: false },
            prowls: true,
            by_keys: now % 12_000 >= 6_000,
            keys: key::FORWARD,
            man_in_sight: false,
            aims_at_one: false,
            last_hit_ms: None,
            heals: false,
            sound_legs: true,
            in_pocket: false,
        }
    }

    /// The landings of the jumps that failed.
    fn with_failed_jumps(landings: &[Vec3]) -> Stuck {
        let mut stuck = Stuck::default();
        for (k, &landing) in landings.iter().enumerate() {
            stuck.failed_jump(2_000 + 5_000 * k as u32, HERE, Some(landing));
        }
        stuck
    }

    /// Two jumps up the rock.
    fn two_jumps() -> Stuck {
        with_failed_jumps(&[HERE + Vec3::new(1.0, 0.9, 2.2), HERE + Vec3::new(1.2, 1.1, 0.8)])
    }

    /// What makes the body shown at a think another one.
    type Edit = fn(&mut Shown);

    /// When it gives its life up in 60 s of thinks each 250 ms, each as `edit` leaves it.
    fn gives_up_at(stuck: &Stuck, no_way_at: Option<u32>, edit: impl Fn(&mut Shown)) -> Option<u32> {
        let mut nowhere = Nowhere::default();
        (0..240).map(|k| 1_000 + 250 * k).find(|&now| {
            let mut shown = trying(now);
            edit(&mut shown);
            nowhere.think(&shown, no_way_at);
            nowhere.gives_up(stuck, 2).is_some()
        })
    }

    #[test]
    fn two_ways_failed_and_thirty_seconds_of_trying_give_the_life_up() {
        assert_eq!(gives_up_at(&two_jumps(), None, |_| ()), Some(31_000));
        // The router's word stands for one of the two.
        assert_eq!(gives_up_at(&with_failed_jumps(&[HERE + Vec3::new(1.0, 0.9, 2.2)]), Some(9_000), |_| ()), Some(31_000));
    }

    #[test]
    fn one_way_failed_does_not_however_often() {
        let up = HERE + Vec3::new(1.0, 0.9, 2.2);
        assert_eq!(gives_up_at(&with_failed_jumps(&[up]), None, |_| ()), None);
        assert_eq!(gives_up_at(&with_failed_jumps(&[up, up, up]), None, |_| ()), None);
        let beside = Vec3::new(0.3, 0.1, -0.7);
        assert_eq!(gives_up_at(&with_failed_jumps(&[up, up + beside]), None, |_| ()), None, "one ledge");
        assert_eq!(gives_up_at(&Stuck::default(), Some(9_000), |_| ()), None, "a zone may shut the router's way");
    }

    /// Steps of the grid along one wall, given up side by side and one after the other, are one way.
    #[test]
    fn the_steps_along_one_wall_are_one_way() {
        let step = |x: f32| FailedLink { kind: FailedKind::Walk, take_off: Vec3::new(x, 0.0, 0.0), landing: Vec3::new(x, 0.0, 0.25) };
        let mut stuck = Stuck::default();
        for (time, x) in [(1_000, 0.0), (1_000, 0.25), (6_000, 0.5), (6_000, 0.75)] {
            stuck.keep_fail(time, step(x));
        }
        assert_eq!(stuck.ways_failed(0).len(), 1);
        stuck.keep_fail(9_000, step(4.0));
        assert_eq!(stuck.ways_failed(0).len(), 2);
        assert_eq!(stuck.ways_failed(9_000).len(), 1, "only what failed since it came");
    }

    #[test]
    fn a_bot_that_stays_for_a_reason_does_not() {
        let stuck = two_jumps();
        let never: [(&str, Edit); 10] = [
            ("heals", |s| s.heals = true),
            ("aims at one", |s| s.aims_at_one = true),
            ("a man in sight", |s| s.man_in_sight = true),
            ("hit each 4 s", |s| s.last_hit_ms = Some(s.now / 4_000 * 4_000)),
            ("no walk key: it waits, reloads or lays a trap", |s| s.keys = key::CROUCH),
            ("another play", |s| s.prowls = false),
            ("a wounded leg", |s| s.sound_legs = false),
            ("in a pocket, whose ways out it tries", |s| s.in_pocket = true),
            ("a body stands against it", |s| s.body.beside = true),
            ("a team's bot", |s| s.side = Side::FIRST),
        ];
        for (why, edit) in never {
            assert_eq!(gives_up_at(&stuck, None, edit), None, "{why}");
            let held = |s: &mut Shown| {
                edit(s);
                s.body.feet = HERE;
            };
            assert_eq!(gives_up_at(&stuck, None, held), None, "{why}, and no key moves it");
        }
        // It never went by the keys, or got on.
        assert_eq!(gives_up_at(&stuck, None, |s| s.by_keys = false), None);
        assert_eq!(gives_up_at(&stuck, None, |s| s.body.feet.x += s.now as f32 / 5_000.0), None);
        assert_eq!(gives_up_at(&stuck, None, |s| s.body.feet.y += s.now as f32 / 5_000.0), None, "up a stair");
    }

    /// A body no key moves needs no way that failed; one that the keys move a little is not held, nor one that presses none.
    #[test]
    fn a_body_no_key_moves_gives_up_without_a_failed_way() {
        let nothing_failed = Stuck::default();
        assert_eq!(gives_up_at(&nothing_failed, None, |s| s.body.feet = HERE), Some(31_000));
        assert_eq!(gives_up_at(&nothing_failed, None, |s| s.body.feet = HERE + Vec3::new(0.0, (s.now / 500 % 2) as f32, 0.0)), Some(31_000), "hops");
        assert_eq!(gives_up_at(&nothing_failed, None, |s| s.body.feet = HERE + Vec3::new(0.2 * (s.now / 10_000 % 2) as f32, 0.0, 0.0)), None);
        assert_eq!(gives_up_at(&nothing_failed, None, |s| (s.body.feet, s.keys) = (HERE, 0)), None);
        assert_eq!(gives_up_at(&nothing_failed, None, |s| (s.body.feet, s.by_keys) = (HERE, false)), None);
        assert_eq!(gives_up_at(&nothing_failed, None, |s| (s.body.feet, s.side) = (HERE, Side::FIRST)), None);
    }

    /// Held keys or not, a held body does not move: ten seconds of them in the thirty say so, fewer do not. The ways that failed need all of it.
    #[test]
    fn a_held_body_need_not_press_all_the_time() {
        let presses = |s: &mut Shown, ms: u32| s.keys = if s.now % 6_000 < ms { key::FORWARD } else { 0 };
        let held = |ms: u32| {
            gives_up_at(&Stuck::default(), None, |s| {
                s.body.feet = HERE;
                presses(s, ms);
            })
        };
        assert_eq!(held(3_000), Some(31_000));
        assert_eq!(held(750), None, "a few keys in a minute");
        assert_eq!(gives_up_at(&two_jumps(), None, |s| presses(s, 3_000)), None, "no body held");
    }

    /// A match shows a world every second or two: the time between two counts when the second shows the body still there. With none coming every
    /// bot would seem held, and none gives up; when they come again it goes on.
    #[test]
    fn only_the_worlds_say_that_it_is_still_there() {
        let last_world = |now: u32| now / 2_000 * 2_000;
        for (stuck, held) in [(two_jumps(), false), (Stuck::default(), true)] {
            let show = |s: &mut Shown, world_ms: u32| {
                s.body.world_ms = world_ms;
                if held {
                    s.body.feet = HERE;
                }
            };
            assert_eq!(gives_up_at(&stuck, None, |s| show(s, last_world(s.now))), Some(32_000), "held: {held}");
            assert_eq!(gives_up_at(&stuck, None, |s| show(s, last_world(s.now).min(20_000))), None, "held: {held}, no world after 20 s");
        }
    }

    /// A fight stops the clock and takes nothing back.
    #[test]
    fn ten_seconds_of_a_fight_make_it_ten_seconds_later() {
        let fights = |s: &mut Shown| s.man_in_sight = (10_000..20_000).contains(&s.now);
        let at = gives_up_at(&two_jumps(), None, fights).expect("still stuck");
        assert!((41_000..=41_500).contains(&at), "{at}");
    }

    /// Shut in by zones: it waits for one that switches off, and for one whose schedule is not known; not for one that stays on.
    #[test]
    fn a_zone_that_opens_the_way_by_itself_is_waited_for() {
        let mut tactics = Tactics::new(ringed_island(), 1.0);
        let (island, outside) = (Vec3::new(25.0, 0.0, 32.0), Vec3::new(30.0, 0.0, 10.0));
        let opens = |tactics: &Tactics, now: u32| way_opens(tactics, island, &[outside], &[], now, None);
        for zone in &mut tactics.hazards.zones {
            zone.control = Control::Timer;
            zone.activity = Activity::Spans(vec![(0, 50_000)]);
        }
        assert!(opens(&tactics, 30_000));
        assert!(!opens(&tactics, 60_000), "open: nothing to wait for");
        // From the open ground the way to the pen's far side meets it only at its end.
        assert!(!way_opens(&tactics, Vec3::new(75.0, 0.0, 10.0), &[island], &[], 30_000, None), "far off along the way");
        for zone in &mut tactics.hazards.zones {
            zone.activity = Activity::Always;
        }
        assert!(opens(&tactics, 30_000), "it switches, but when is not known");
        for zone in &mut tactics.hazards.zones {
            zone.control = Control::Static;
        }
        assert!(!opens(&tactics, 30_000), "on all match");
    }
}
