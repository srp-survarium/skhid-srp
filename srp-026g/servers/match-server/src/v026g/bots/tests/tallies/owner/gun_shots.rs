//! The owner counts of a gun's shots, by the gun and by who fires it (the stand-in camper, A182, or a bot), to read the bench's
//! hits per shot against the live humans' (`hit_marks.py`: the statistics counters' fire and hit per 5 s interval whose fire ticks
//! all aim within 10 degrees of an enemy), and to find why they differ: where the shot goes (the distance of the target, the
//! aim's state, the cone the spread gives, how far the line is off his chest), whether the shooter or the target moves, and the
//! rhythm (the length of a burst, the pause between two). A shot is counted when it has a target ([`ShotFact::target`]) and its
//! line is within 10 degrees of his chest (the humans' view test); `shots_all` counts every shot at a target.

use std::any::Any;
use std::collections::BTreeMap;

use super::*;
use crate::v026g::bots::plays::PlayKind;
use crate::v026g::bots::reflex::{LegsWhy, StrafeStats};
use crate::v026g::bots::tests::tallies::fight_tally::stance;

/// The live humans' distance bands, metres (upper edges; the last takes the rest): 0-20, 20-40, 40-65, 65-80, 80-105, 105+.
const BANDS_M: [f32; 5] = [20.0, 40.0, 65.0, 80.0, 105.0];
/// The shot's line is on the target when within this of his chest, degrees (the humans' test on the view).
const ON_DEG: f32 = 10.0;
/// A shot follows the one before in the same burst when within this many of the gun's cycles (and at least [`MIN_GAP_MS`]).
const CYCLES: u32 = 2;
const MIN_GAP_MS: u32 = 150;
/// "On him" is the live analysis's (`miss.py` F, `fighting.md` 3d): the shot line within this sideways of the chest point
/// and between this far under and over it, m. Those shots are expected to hit; the share that does is what the game's
/// registration, kick and spread leave of an aimed shot.
const ON_HIM_SIDE_M: f32 = 0.3;
const ON_HIM_UNDER_M: f32 = 0.9;
const ON_HIM_OVER_M: f32 = 0.45;
/// The distance bands of the on-him counts, m (upper edges, the last takes the rest): 0-20, 20-40, 40 and more.
const ON_HIM_BANDS_M: [f32; 2] = [20.0, 40.0];
/// The target's crossing speeds binned, m/s (upper edges): 0.5, 1.5, 2.5, 3.5, more.
const LATERAL_MPS: [f32; 4] = [0.5, 1.5, 2.5, 3.5];
/// A target counts as still below this ground speed, m/s (the humans' "stood still while shot at").
const STILL_MPS: f32 = 0.5;
/// What a target is doing when it is shot at: crouched, aimed in, or on foot (moving, or still for how long). The cause of a
/// slow crossing is read from these (A182).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TargetState {
    Crouched,
    AimedIn,
    Moving,
    /// Still for less than 150 ms (a step just ended), 150-450 ms (the rest after a step), longer.
    StillBrief,
    StillRest,
    StillLong,
}

impl TargetState {
    const COUNT: usize = 6;

    /// From his keys, his ground speed and how long he has been below [`STILL_MPS`], ms.
    fn of(keys: u32, speed: f32, still_ms: u32) -> Self {
        if keys & key::CROUCH != 0 {
            Self::Crouched
        } else if keys & key::AIM != 0 {
            Self::AimedIn
        } else if speed >= STILL_MPS {
            Self::Moving
        } else if still_ms < 150 {
            Self::StillBrief
        } else if still_ms < 450 {
            Self::StillRest
        } else {
            Self::StillLong
        }
    }
}

/// The first shot of a run of the fire key, by what the shooter had done before it: how long the aim key had been held unbroken
/// and how long the view had been within [`DWELL_DEG`] of an enemy unbroken (the humans' definitions, `aim_to_shot.py`: the
/// recordings' bolt and VSK-94 first shots, 190 recordings). Bins by ms (upper edges, the last takes the rest):
/// 100, 200, 300, 500, 750, 1,000, 1,500, 2,000, 3,000, 4,000, 5,000, 7,500, 10,000, 15,000, more.
const WAIT_BINS_MS: [u32; 14] = [100, 200, 300, 500, 750, 1_000, 1_500, 2_000, 3_000, 4_000, 5_000, 7_500, 10_000, 15_000];
/// The distance bands of those counts, m (upper edges, the last takes the rest): 0-20, 20-40, 40-80, 80 and more.
const WAIT_BANDS_M: [f32; 3] = [20.0, 40.0, 80.0];
/// The view is on an enemy within this of his bearing, degrees (horizontal, as the recordings' reading of the humans).
const DWELL_DEG: f32 = 10.0;

fn wait_bin(ms: u32) -> usize {
    WAIT_BINS_MS.iter().position(|&edge| ms < edge).unwrap_or(WAIT_BINS_MS.len())
}

/// The burst lengths binned: 1, 2-3, 4-6, 7-10, 11 and more shots.
const BURST_BINS: [u32; 4] = [1, 3, 6, 10];
/// The bands of the pace tallies, m (upper edges, the last takes the rest): <=5, 5-20, 20-40, 40+ (the bar is above the top quarter
/// under 20 m and below it beyond: register C2).
const PACE_BANDS_M: [f32; 3] = [5.0, 20.0, 40.0];
/// The pause between two bursts at the same target (a press again within 2 s), ms, binned by upper edge: the best players' pause is
/// read at q1 / median / q3 (100 / 200 / 450 ms for a rifle).
const PACE_PAUSE_MS: [u32; 13] = [100, 150, 200, 250, 300, 350, 400, 450, 500, 600, 700, 850, 1_000];
/// A fire run (first shot to last of a burst), ms, binned by upper edge.
const PACE_RUN_MS: [u32; 9] = [50, 100, 150, 200, 300, 400, 500, 750, 1_000];

/// The pauses and runs of a class by band (see the constants): pause counts by [`PACE_PAUSE_MS`] (the last cell takes up to 2 s),
/// run counts by [`PACE_RUN_MS`] (the last takes more), the runs, the runs that ended with the target dead, the shots in them.
#[derive(Default, Clone)]
struct Pace {
    pause: [[u32; 14]; 4],
    run: [[u32; 10]; 4],
    runs: [u32; 4],
    killed: [u32; 4],
    shots: [u32; 4],
}

fn pace_band(distance: f32) -> usize {
    PACE_BANDS_M.iter().position(|&edge| distance <= edge).unwrap_or(PACE_BANDS_M.len())
}

/// The pauses between bursts binned, ms (upper edges): 0.3 s, 1 s, 3 s, more.
const PAUSE_BINS_MS: [u32; 3] = [300, 1_000, 3_000];

#[derive(Default, Clone)]
struct Acc {
    shots_all: u32,
    /// On the target's chest line (within [`ON_DEG`]): shots and hits (a bullet landed on an enemy).
    shots: u32,
    hits: u32,
    by_band: [[u32; 2]; 6],
    /// The same by the SHOOTER's team (0, 1): a head-to-head's ON side is one team (C2: the far hits of the ON side).
    by_band_team: [[[u32; 2]; 6]; 2],
    /// Hip, aiming in, aimed in.
    by_aim: [[u32; 2]; 3],
    /// The shooter holding a move key / not; the target holding one / not.
    by_shooter_moving: [[u32; 2]; 2],
    by_target_moving: [[u32; 2]; 2],
    by_crouch: [[u32; 2]; 2],
    /// The cone of the spread, degrees, summed over the shots, and how far the line was off the chest.
    cone_sum: f64,
    off_sum: f64,
    /// Shots whose line is on him (see [`ON_HIM_SIDE_M`]) and hits among them, by [`ON_HIM_BANDS_M`].
    on_him: [[u32; 2]; 3],
    /// The target's speed across the line from the shooter (the ground displacement of his last step, perpendicular to the line
    /// between the two, m/s), summed over the shots by [`BANDS_M`] (the counts are `by_band`), and the shots and hits by
    /// [`LATERAL_MPS`] (the live humans' strafe at range is about 2.6 m/s).
    lateral_sum: [f64; 6],
    /// His whole ground speed at the shot, m/s, summed the same way (the humans' `hit_marks.py` `tspd`: mean 2.8 / 2.7 / 2.6 /
    /// 2.5 m/s in the first four bands, 190 recordings).
    speed_sum: [f64; 6],
    by_lateral: [[u32; 2]; 5],
    /// A bot target's shots, hits and crossing speed summed, by what it was doing and what drove it: the state and the
    /// reflex's legs or the play it ran (`Moving/Range`, `Moving/play:Roam`, `AimedIn/strafe`, ...): why a bot is aimed in or
    /// moves along the line (register #24).
    by_driver: BTreeMap<String, (u32, u32, f64)>,
    /// By the target's team (0, 1), then by [`TargetState`]: shots on his line, hits, and his crossing speed summed (a
    /// head-to-head's ON side is one team: what its movement does to the shots at it, register #24).
    by_target_team: [[[f64; 3]; TargetState::COUNT]; 2],
    /// Shots at a target aimed in (not crouched), by whether he held a side key (LEFT or RIGHT) at the shot (0: none, 1: one),
    /// by his team: shots, hits, crossing speed summed. The share with a side key is the aimed-in strafe's duty.
    aimed_side: [[[f64; 3]; 2]; 2],
    /// Aimed-in shots at a target holding one side key: by the ticks that key has been held ([`RUN_BINS_TICKS`]) and whether
    /// forward or back is held too (diagonal): shots, ground speed summed, crossing speed summed, and the target's speed
    /// level against the aimed side cap is read from the sums. Why a held side key crosses at 1.3 m/s and not 2.0.
    aimed_run: [[[f64; 3]; 2]; 5],
    /// Shots and hits by what the target was doing ([`TargetState`]), and his crossing speed summed over them.
    by_state: [[u32; 2]; TargetState::COUNT],
    state_across: [f64; TargetState::COUNT],
    /// The first shots of a run of the fire key (with a target) by distance band ([`WAIT_BANDS_M`]) and wait bin
    /// ([`WAIT_BINS_MS`]): the aim held before them, and the dwell on an enemy before them.
    first_aim: [[u32; 15]; 4],
    first_dwell: [[u32; 15]; 4],
    /// By the burst the shot was in (its length): bursts, shots, hits.
    by_burst: [[u32; 3]; 5],
    /// [range-fire] Shots and hits by the target's distance band ([`ON_HIM_BANDS_M`]: 0-20, 20-40, 40+ m) and the shot's place
    /// in its burst ([`BURST_BINS`]: the 1st, 2nd-3rd, 4th-6th, 7th-10th, 11th and later): whether the later shots of a burst
    /// fall off at range (the rifle range trace).
    by_nth: [[[u32; 2]; 5]; 3],
    /// Pauses between bursts, by [`PAUSE_BINS_MS`].
    pauses: [u32; 4],
}

/// A shooter's burst so far: its gun, the tick of its last shot, shots and hits in it, and the bin keys.
#[derive(Clone)]
struct Burst {
    key: String,
    last: u32,
    shots: u32,
    hits: u32,
    /// The first shot's tick, the class, the target and his distance at the last shot, and whether he was dead at some tick of it.
    first: u32,
    class: &'static str,
    target: Option<Place>,
    distance: f32,
    dead: bool,
}

/// The ticks a side key has been held, binned (upper edges): 3 (150 ms, inside the blend), 6, 12, 24, more.
const RUN_BINS_TICKS: [u32; 4] = [3, 6, 12, 24];

pub(super) struct GunShots {
    groups: BTreeMap<String, Acc>,
    /// The pace tallies by class (and who fires).
    pace: BTreeMap<String, Pace>,
    /// The side key each body holds (LEFT or RIGHT, 0: none or both) and for how many ticks in a row.
    side_key: Vec<u32>,
    side_ticks: Vec<u32>,
    open: Vec<Option<Burst>>,
    /// Ticks each body has been below [`STILL_MPS`] in a row.
    still: Vec<u32>,
    /// What drives each bot this tick ([`Driver`]), read in [`Topic::read`].
    driver: Vec<Option<Driver>>,
    /// Each bot's side-step reasons so far (cumulative; the latest read), summed by team in the parts.
    strafe: Vec<Option<StrafeStats>>,
    /// Since when (game ms) each body's aim key has been held unbroken, and its view has been on an enemy unbroken; whether
    /// its fire key was down the tick before.
    aim_since: Vec<Option<u32>>,
    on_since: Vec<Option<u32>>,
    was_firing: Vec<bool>,
}

/// What moves a bot: the reflex's legs, else the play it runs (and whether the play is going somewhere), read from the bot.
#[derive(Clone, Copy, Debug)]
struct Driver {
    legs: Option<LegsWhy>,
    play: Option<PlayKind>,
    going: bool,
}

impl Driver {
    fn name(self) -> String {
        match (self.legs, self.play) {
            (Some(why), _) => format!("legs:{why:?}"),
            (None, Some(play)) if self.going => format!("play:{play:?}"),
            (None, Some(play)) => format!("hold:{play:?}"),
            (None, None) => "none".to_owned(),
        }
    }
}

impl GunShots {
    pub(super) fn new(n: usize) -> Self {
        Self {
            groups: BTreeMap::new(),
            pace: BTreeMap::new(),
            side_key: vec![0; n],
            side_ticks: vec![0; n],
            open: vec![None; n],
            still: vec![0; n],
            aim_since: vec![None; n],
            on_since: vec![None; n],
            was_firing: vec![false; n],
            driver: vec![None; n],
            strafe: vec![None; n],
        }
    }

    fn close(&mut self, place: Place) {
        let Some(b) = self.open[place].take() else { return };
        if b.target.is_some() {
            let band = pace_band(b.distance);
            let p = self.pace.entry(format!("{}/{}", b.class, b.key.rsplit('/').next().unwrap_or("bots"))).or_default();
            let ms = b.last.saturating_sub(b.first);
            p.run[band][PACE_RUN_MS.iter().position(|&edge| ms <= edge).unwrap_or(PACE_RUN_MS.len())] += 1;
            p.runs[band] += 1;
            p.killed[band] += u32::from(b.dead);
            p.shots[band] += b.shots;
        }
        let bin = BURST_BINS.iter().position(|&edge| b.shots <= edge).unwrap_or(BURST_BINS.len());
        let cell = &mut self.groups.entry(b.key).or_default().by_burst[bin];
        cell[0] += 1;
        cell[1] += b.shots;
        cell[2] += b.hits;
    }
}

impl Topic for GunShots {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn read(&mut self, place: Place, bot: Option<&Bot>, _tick: u32) {
        if let Some(bot) = bot {
            self.strafe[place] = Some(bot.reflex.strafe_stats());
        }
        self.driver[place] = bot.map(|bot| Driver {
            legs: bot.bench.bench_legs_why,
            play: bot.playing.assignment.as_ref().map(|a| a.kind),
            going: matches!(bot.playing.intent.go, Go::To { .. }),
        });
    }

    fn begin(&mut self, run: &Run, game: &mut Game) {
        for (still, body) in self.still.iter_mut().zip(&game.bodies) {
            let speed = body.step_vec.length() / TICK_S;
            *still = if speed < STILL_MPS { *still + 1 } else { 0 };
        }
        for (place, body) in game.bodies.iter().enumerate().take(self.side_key.len()) {
            let lr = body.keys & (key::LEFT | key::RIGHT);
            let held = if lr == key::LEFT || lr == key::RIGHT { lr } else { 0 };
            if held != 0 && held == self.side_key[place] {
                self.side_ticks[place] += 1;
            } else {
                self.side_ticks[place] = u32::from(held != 0);
            }
            self.side_key[place] = held;
        }
        // What each body has been doing without a break: the aim key held, the view on an enemy.
        let now = game.tick;
        for place in 0..game.bodies.len().min(self.aim_since.len()) {
            let body = &game.bodies[place];
            if !body.alive {
                (self.aim_since[place], self.on_since[place]) = (None, None);
                continue;
            }
            self.aim_since[place] = if body.keys & key::AIM != 0 { self.aim_since[place].or(Some(now)) } else { None };
            let on = game.bodies.iter().any(|other| {
                other.alive
                    && other.team != body.team
                    && crate::v026g::bots::kin::wrap(
                        crate::v026g::bots::kin::yaw_of([other.feet.x - body.feet.x, other.feet.z - body.feet.z]) - body.yaw,
                    )
                    .abs()
                    .to_degrees()
                        <= DWELL_DEG
            });
            self.on_since[place] = if on { self.on_since[place].or(Some(now)) } else { None };
        }
        for b in self.open.iter_mut().flatten() {
            if let Some(t) = b.target
                && game.bodies.get(t).is_some_and(|body| !body.alive)
            {
                b.dead = true;
            }
        }
        let facts: Vec<_> = game.shot_facts.clone();
        for fact in facts {
            let Some(body) = game.bodies.get(fact.shooter) else { continue };
            let who = if run.camper == Some(fact.shooter) { "camper" } else { "bots" };
            let key = format!("{}/{who}", body.gun.item);
            let hit = fact.landed.on_enemy > 0;
            // The burst: this shot continues the shooter's last when it came soon enough.
            let gap_ms = (CYCLES * 60_000 / body.gun.rpm.max(1)).max(MIN_GAP_MS);
            let (shooter, tick) = (fact.shooter, fact.tick);
            if let Some(b) = &self.open[shooter] {
                let gap = tick.saturating_sub(b.last);
                if b.key != key || gap > gap_ms {
                    // [C2] A press again at the same target within 2 s is a pause of this class, in the band of his distance.
                    if b.key == key
                        && gap <= 2_000
                        && b.target.is_some()
                        && b.target == fact.target.map(|(t, _, _)| t)
                    {
                        let band = pace_band(b.distance);
                        let ms = gap;
                        let class = format!("{}/{}", b.class, who);
                        let bin = PACE_PAUSE_MS.iter().position(|&edge| ms <= edge).unwrap_or(PACE_PAUSE_MS.len());
                        self.pace.entry(class).or_default().pause[band][bin] += 1;
                    }
                    if b.key == key {
                        let bin = PAUSE_BINS_MS.iter().position(|&edge| gap <= edge).unwrap_or(PAUSE_BINS_MS.len());
                        self.groups.entry(key.clone()).or_default().pauses[bin] += 1;
                    }
                    self.close(shooter);
                }
            }
            let b = self.open[shooter].get_or_insert(Burst {
                key: key.clone(),
                last: tick,
                shots: 0,
                hits: 0,
                first: tick,
                class: body.gun.class(),
                target: None,
                distance: 0.0,
                dead: false,
            });
            if let Some((target, distance, _)) = fact.target {
                b.target = Some(target);
                b.distance = distance;
            }
            b.last = tick;
            b.shots += 1;
            b.hits += u32::from(hit);
            let nth = BURST_BINS.iter().position(|&edge| b.shots <= edge).unwrap_or(BURST_BINS.len());
            let Some((target, distance, off)) = fact.target else { continue };
            let a = self.groups.entry(key).or_default();
            if off <= ON_DEG && !self.was_firing.get(shooter).copied().unwrap_or(true) {
                let band = WAIT_BANDS_M.iter().position(|&edge| distance < edge).unwrap_or(WAIT_BANDS_M.len());
                let held = |since: Option<u32>| since.map_or(0, |since| tick.saturating_sub(since));
                a.first_aim[band][wait_bin(held(self.aim_since[shooter]))] += 1;
                a.first_dwell[band][wait_bin(held(self.on_since[shooter]))] += 1;
            }
            a.shots_all += 1;
            if off > ON_DEG {
                continue;
            }
            let h = usize::from(hit);
            let tally = |cell: &mut [u32; 2]| {
                cell[0] += 1;
                cell[1] += h as u32;
            };
            a.shots += 1;
            a.hits += h as u32;
            let band = BANDS_M.iter().position(|&edge| distance < edge).unwrap_or(BANDS_M.len());
            tally(&mut a.by_band[band]);
            tally(&mut a.by_nth[ON_HIM_BANDS_M.iter().position(|&edge| distance < edge).unwrap_or(ON_HIM_BANDS_M.len())][nth]);
            if let Some(shooter) = game.bodies.get(fact.shooter) {
                tally(&mut a.by_band_team[usize::from(shooter.team != 0)][band]);
            }
            if let (Some(t), Some(s)) = (game.bodies.get(target), game.bodies.get(fact.shooter)) {
                let velocity = t.step_vec * (1.0 / TICK_S);
                let across = across_speed(s.feet, t.feet, velocity);
                a.speed_sum[band] += f64::from(velocity.x.hypot(velocity.z));
                a.lateral_sum[band] += f64::from(across);
                tally(&mut a.by_lateral[LATERAL_MPS.iter().position(|&edge| across < edge).unwrap_or(LATERAL_MPS.len())]);
                let state = TargetState::of(t.keys, velocity.x.hypot(velocity.z), self.still[target] * TICK_MS) as usize;
                tally(&mut a.by_state[state]);
                a.state_across[state] += f64::from(across);
                if state == TargetState::AimedIn as usize && self.side_key[target] != 0 {
                    let bin = RUN_BINS_TICKS.iter().position(|&edge| self.side_ticks[target] <= edge).unwrap_or(RUN_BINS_TICKS.len());
                    let diagonal = usize::from(t.keys & (key::FORWARD | key::BACK) != 0 && t.keys & (key::FORWARD | key::BACK) != (key::FORWARD | key::BACK));
                    let cell = &mut a.aimed_run[bin][diagonal];
                    cell[0] += 1.0;
                    cell[1] += f64::from(velocity.x.hypot(velocity.z));
                    cell[2] += f64::from(across);
                }
                if state == TargetState::AimedIn as usize {
                    let side = usize::from((t.keys & (key::LEFT | key::RIGHT)).count_ones() == 1);
                    let cell = &mut a.aimed_side[usize::from(t.team != 0)][side];
                    cell[0] += 1.0;
                    cell[1] += h as f64;
                    cell[2] += f64::from(across);
                }
                let cell = &mut a.by_target_team[usize::from(t.team != 0)][state];
                cell[0] += 1.0;
                cell[1] += h as f64;
                cell[2] += f64::from(across);
                if run.camper != Some(target)
                    && let Some(driver) = self.driver.get(target).copied().flatten()
                {
                    let cell = a.by_driver.entry(format!("{:?}/{}", TargetState::of(t.keys, velocity.x.hypot(velocity.z), self.still[target] * TICK_MS), driver.name())).or_default();
                    cell.0 += 1;
                    cell.1 += h as u32;
                    cell.2 += f64::from(across);
                }
            }
            tally(&mut a.by_aim[fact.aim_state as usize]);
            tally(&mut a.by_shooter_moving[usize::from(fact.moving)]);
            tally(&mut a.by_crouch[usize::from(fact.crouched)]);
            let target_moving = game.bodies.get(target).is_some_and(|t| stance(t.keys).0);
            tally(&mut a.by_target_moving[usize::from(target_moving)]);
            if let Some(line) = fact.offset.and_then(|o| o.line)
                && line.lateral.abs() <= ON_HIM_SIDE_M
                && (-ON_HIM_UNDER_M..=ON_HIM_OVER_M).contains(&line.vertical)
            {
                tally(&mut a.on_him[ON_HIM_BANDS_M.iter().position(|&edge| distance < edge).unwrap_or(ON_HIM_BANDS_M.len())]);
            }
            a.cone_sum += f64::from(fact.cone);
            a.off_sum += f64::from(off);
        }
        for (firing, body) in self.was_firing.iter_mut().zip(&game.bodies) {
            *firing = body.alive && body.keys & key::FIRE != 0;
        }
    }

    fn parts(&mut self, _run: &Run, game: &Game, _scale: &Scale, _shared: &Shared) -> Vec<(&'static str, Part)> {
        for place in 0..self.open.len() {
            self.close(place);
        }
        let mut json = serde_json::Map::new();
        let mut lines = Vec::new();
        // The side step's reasons in aimed fights, by team (register #24).
        let mut by_team = [StrafeStats::default(); 2];
        for (place, stats) in self.strafe.iter().enumerate() {
            let (Some(s), Some(body)) = (stats, game.bodies.get(place)) else { continue };
            let t = &mut by_team[usize::from(body.team != 0)];
            t.ticks += s.ticks;
            t.running += s.running;
            t.stopped += s.stopped;
            t.not_for_target += s.not_for_target;
            t.bolt_holds += s.bolt_holds;
            t.legs_no_weave += s.legs_no_weave;
            t.friend_away += s.friend_away;
            t.stand += s.stand;
        }
        json.insert(
            "pace_by_class".to_owned(),
            serde_json::json!(self.pace.iter().map(|(k, p)| (k.clone(), serde_json::json!({
                "pause": p.pause, "run": p.run, "runs": p.runs, "killed": p.killed, "shots": p.shots,
            }))).collect::<BTreeMap<_, _>>()),
        );
        json.insert(
            "strafe_by_team".to_owned(),
            serde_json::json!(by_team.iter().map(|t| [t.ticks, t.running, t.stopped, t.not_for_target, t.bolt_holds, t.legs_no_weave, t.friend_away, t.stand]).collect::<Vec<_>>()),
        );
        for (key, a) in &self.groups {
            if a.shots_all == 0 {
                continue;
            }
            json.insert(
                key.clone(),
                serde_json::json!({
                    "shots_all": a.shots_all,
                    "shots": a.shots,
                    "hits": a.hits,
                    "by_band": a.by_band,
                    "by_band_team": a.by_band_team,
                    "by_aim": a.by_aim,
                    "by_shooter_moving": a.by_shooter_moving,
                    "by_target_moving": a.by_target_moving,
                    "by_crouch": a.by_crouch,
                    "cone_deg_sum": a.cone_sum,
                    "off_deg_sum": a.off_sum,
                    "on_him": a.on_him,
                    "first_aim": a.first_aim,
                    "first_dwell": a.first_dwell,
                    "lateral_sum": a.lateral_sum,
                    "speed_sum": a.speed_sum,
                    "by_state": a.by_state,
                    "state_across": a.state_across,
                    "by_lateral": a.by_lateral,
                    "by_driver": a.by_driver,
                    "by_target_team": a.by_target_team,
                    "aimed_side": a.aimed_side,
                    "aimed_run": a.aimed_run,
                    "by_burst": a.by_burst,
                    "by_nth": a.by_nth,
                    "pauses": a.pauses,
                }),
            );
            let pct = |h: u32, s: u32| if s == 0 { 0.0 } else { 100.0 * f64::from(h) / f64::from(s) };
            lines.push(format!(
                "{key}: {} shots at a target, {} on his line, {:.1} % hit (mean cone {:.2} deg, off the chest {:.2} deg)",
                a.shots_all,
                a.shots,
                pct(a.hits, a.shots),
                if a.shots == 0 { 0.0 } else { a.cone_sum / f64::from(a.shots) },
                if a.shots == 0 { 0.0 } else { a.off_sum / f64::from(a.shots) },
            ));
        }
        vec![("gun_shots", Part::new(serde_json::json!({ "gun_shots": json }), format!("owner-test gun shots: {}", lines.join("; "))))]
    }
}

/// How fast a target at `target` moving at the horizontal velocity `v` crosses the line from `shooter` to him, m/s: the part of
/// `v` perpendicular to that line, as a magnitude.
fn across_speed(shooter: Vec3, target: Vec3, v: Vec3) -> f32 {
    let line = Vec3::new(target.x - shooter.x, 0.0, target.z - shooter.z);
    let length = line.length();
    if length < 1e-3 {
        return v.x.hypot(v.z);
    }
    ((v.x * line.z - v.z * line.x) / length).abs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::guns::gun;
    use crate::v026g::bots::tests::tallies::fight_tally::{Landed, ShotFact};

    fn shot(game: &Game, hit: bool) -> ShotFact {
        ShotFact {
            shooter: 0,
            tick: game.tick,
            hit: hit.then_some(1),
            target: Some((1, 30.0, 2.0)),
            moving: false,
            aimed: true,
            crouched: false,
            aim_state: Default::default(),
            cone: 0.4,
            offset: None,
            rise: None,
            landed: Landed { fired: 1, on_enemy: u8::from(hit), parts: [0; 4] },
        }
    }

    /// A target walking straight at or away from the shooter crosses the line at 0; one walking across it at its own speed.
    #[test]
    fn a_target_crosses_the_line_at_the_part_of_his_speed_across_it() {
        let (shooter, target) = (Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 30.0));
        assert!(across_speed(shooter, target, Vec3::new(0.0, 0.0, 4.0)) < 1e-4);
        assert!((across_speed(shooter, target, Vec3::new(-2.6, 0.0, 0.0)) - 2.6).abs() < 1e-4);
        let diagonal = across_speed(shooter, target, Vec3::new(3.0, 0.0, 3.0));
        assert!((diagonal - 3.0).abs() < 1e-4, "{diagonal}");
    }

    /// A target is crouched or aimed in whatever its speed, else moving, else still for how long.
    #[test]
    fn a_target_is_read_as_crouched_aimed_moving_or_still_for_how_long() {
        assert_eq!(TargetState::of(key::CROUCH | key::AIM, 3.0, 0), TargetState::Crouched);
        assert_eq!(TargetState::of(key::AIM, 0.0, 900), TargetState::AimedIn);
        assert_eq!(TargetState::of(key::LEFT, 2.6, 0), TargetState::Moving);
        assert_eq!(TargetState::of(0, 0.1, 100), TargetState::StillBrief);
        assert_eq!(TargetState::of(0, 0.1, 300), TargetState::StillRest);
        assert_eq!(TargetState::of(0, 0.1, 450), TargetState::StillLong);
    }

    /// The first shot of a run of the fire key is counted with the time the aim key had been held and the time the view had been on
    /// an enemy: a shooter aiming at one 30 m ahead from tick 0, firing from tick 40 (2 s), is a first shot after 2 s in both; the second
    /// shot of the same run is not a first shot.
    #[test]
    fn the_first_shot_of_a_run_is_counted_with_the_aim_held_and_the_dwell_on_an_enemy() {
        let (mut game, mut tally) = made_up(&[0, 1]);
        play(&mut game, &mut tally, 60, |k, game| {
            let fire = if k >= 40 { key::FIRE } else { 0 };
            put(game, 0, 10.0, 10.0, key::AIM | fire);
            put(game, 1, 10.0, 40.0, 0);
            game.bodies[0].yaw = 0.0; // facing +z, at the enemy
            game.bodies[0].gun = gun("vsk_94").expect("a gun");
            game.shot_facts.clear();
            if k == 40 || k == 42 {
                game.shot_facts.push(shot(game, false));
            }
            vec![bot_now(); 2]
        });
        let (_, json) = tally.finish(&game);
        let g = &json["gun_shots"]["vsk_94/bots"];
        // The shooter put its aim key down at tick 0 (50 ms) and fires from tick 40 (2,050 ms): 2,000 ms of aim held and of dwell on the
        // enemy 30 m away (band 20-40 m), in the bin 2,000-3,000 ms; the shot at tick 42 is in the same run.
        let bin = wait_bin(2_000);
        assert_eq!(g["first_aim"][1][bin], 1, "{json}");
        assert_eq!(g["first_dwell"][1][bin], 1, "{json}");
        let first: u64 = g["first_aim"].as_array().unwrap().iter().flat_map(|band| band.as_array().unwrap()).map(|n| n.as_u64().unwrap()).sum();
        assert_eq!(first, 1, "one first shot, not two: {json}");
    }

    /// Three shots of a 600 rpm rifle (two hit), 2 s of quiet, then a single shot: a burst of 3 with 2 hits, a
    /// burst of 1 with none and one pause of 1-3 s, all in the group of the gun and the bots.
    #[test]
    fn a_burst_is_shots_close_together_and_a_pause_is_the_gap_between_two() {
        let (mut game, mut tally) = made_up(&[0, 1]);
        play(&mut game, &mut tally, 100, |k, game| {
            put(game, 0, 10.0, 10.0, 0);
            put(game, 1, 10.0, 40.0, 0);
            game.bodies[0].gun = gun("vsk_94").expect("a gun");
            game.shot_facts.clear();
            match k {
                20 | 24 => game.shot_facts.push(shot(game, true)),
                22 | 64 => game.shot_facts.push(shot(game, false)),
                _ => {}
            }
            vec![bot_now(); 2]
        });
        let (_, json) = tally.finish(&game);
        let g = &json["gun_shots"]["vsk_94/bots"];
        assert_eq!(g["shots"], 4, "{json}");
        assert_eq!(g["hits"], 2, "{json}");
        assert_eq!(g["by_burst"][1], serde_json::json!([1, 3, 2]), "{json}");
        assert_eq!(g["by_burst"][0], serde_json::json!([1, 1, 0]), "{json}");
        assert_eq!(g["pauses"], serde_json::json!([0, 0, 1, 0]), "{json}");
        // By the place in the burst at 30 m (band 20-40): the 1st shots (one hit, one not), the 2nd and 3rd (one hit).
        assert_eq!(g["by_nth"][1], serde_json::json!([[2, 1], [2, 1], [0, 0], [0, 0], [0, 0]]), "{json}");
        assert_eq!(g["by_nth"][0], serde_json::json!([[0, 0], [0, 0], [0, 0], [0, 0], [0, 0]]), "{json}");
    }
}
