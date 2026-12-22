//! The habit of one bot: its states and their one transition ([`step`]), the gate that lets it plan ([`gate`]), and the kit, the
//! pocket and the counts it keeps ([`Habit`]).

use mapdata::Vec3;
use survarium::v026g::match_msgs::static_info::{MAX_KITS, MatchProfile};

use super::super::guns::loaded_kits;
use super::super::plays::PlayKind;
use super::super::tuning::TrapTuning;
use super::aim::{Down, PRESS_SLACK, STEEPEST};

/// What a bot carries: how many, and the key that puts one down (its quick
/// use bit: `key::QUICK[n]`, the trap's rank among the filled pockets,
/// boosters not counted).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TrapKit {
    pub(crate) count: u8,
    pub(crate) key: u32,
}

/// What the habit is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum State {
    Idle,
    /// Looking down along `yaw` for the floor point `spot`, since `since`; `last` is the last thing that kept the
    /// press from being made.
    Looking {
        yaw: f32,
        spot: Vec3,
        since: u32,
        last: Option<Why>,
    },
    /// The key is down this tick; let go the next, with the pose of the press (`crouched`) held.
    Down {
        yaw: f32,
        spot: Vec3,
        crouched: bool,
    },
    /// Done or given up; not again until `until`.
    Cooling {
        until: u32,
    },
}

/// Why a look has not pressed (yet), the last of them when it gives up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// The view is not on the yaw yet.
    Yaw,
    /// The view is not on the look's steepness (still turning down, or past it).
    Pitch,
    /// A trap let go of now would land nearer the feet than `press_landing_m`.
    TooNear,
    /// ... on the bot's own route ahead (the lateral rule).
    OnRoute,
    /// ... nowhere: the head ray ends in the air.
    NoFloor,
    /// No look of the pose reaches the floor (the spot is too far below, or the ray too short).
    NoLook,
    /// [A324] The head ray meets ground too steep for the client to place on (`TrapRelease::Client`).
    Slope,
    /// [A324] ... or a known trap's sensor (`TrapRelease::Client`).
    OnTrap,
    /// ... where players spawn, every player being alone (`spot::may_lie_at_a_solo_point`).
    AtSpawn,
}

impl Why {
    pub(crate) const ALL: [Self; 9] =
        [Self::Yaw, Self::Pitch, Self::TooNear, Self::OnRoute, Self::NoFloor, Self::NoLook, Self::Slope, Self::OnTrap, Self::AtSpawn];

    pub(crate) const fn index(self) -> usize {
        match self {
            Self::Yaw => 0,
            Self::Pitch => 1,
            Self::TooNear => 2,
            Self::OnRoute => 3,
            Self::NoFloor => 4,
            Self::NoLook => 5,
            Self::Slope => 6,
            Self::OnTrap => 7,
            Self::AtSpawn => 8,
        }
    }

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Yaw => "yaw",
            Self::Pitch => "pitch",
            Self::TooNear => "too near",
            Self::OnRoute => "on route",
            Self::NoFloor => "no floor",
            Self::NoLook => "no look",
            Self::Slope => "slope",
            Self::OnTrap => "on a trap",
            Self::AtSpawn => "at a spawn point",
        }
    }
}

/// Whether a trap let go of now would land where the tuning wants it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    Ready,
    Wait(Why),
}

/// How the habit looks and presses this tick, from the pose the bot has now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Aim {
    /// `press_landing_m` off: the steepest look, a press as soon as the view is on it (the habit as it was).
    #[cfg_attr(not(test), expect(dead_code, reason = "only tests make it now: its switch is gone"))]
    Steepest,
    /// The look the pose reaches: how steep, and whether a press now lands right.
    Look { pitch: Down, press: Press },
    /// No look of the pose reaches the floor: nothing to press with.
    NoLook,
}

/// One tick of the habit's state machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tick {
    pub(super) now: u32,
    /// The view: yaw and pitch, radians (a look down is a negative pitch, as
    /// everywhere in the bots).
    pub(super) yaw: f32,
    pub(super) pitch: f32,
    /// Nothing calls the bot away: no enemy seen, the reflex aims at none.
    pub(super) calm: bool,
    /// The pose the body will have in this tick's input: crouched or not (held from the press to the release).
    pub(super) crouched: bool,
    /// How steeply to look, and whether a trap let go of now would land where it is wanted.
    pub(super) aim: Aim,
}

/// How a look ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ended {
    /// The trap was let go of.
    Placed,
    /// An enemy or a shot called the bot away.
    CalledAway,
    /// The look time ran out; `Some` the last thing that kept the press back.
    GaveUp(Option<Why>),
}

/// What a tick asks of the body.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Out {
    /// Look down along this yaw.
    pub(super) look_yaw: Option<f32>,
    /// The key is down this tick.
    pub(super) key_down: bool,
    /// The trap was let go of: put down at this point.
    pub(super) placed: Option<Vec3>,
    /// The pose to hold through the press and the release (the crouch key as it was at the press).
    pub(super) hold_crouch: Option<bool>,
    /// The look ended this tick.
    pub(super) ended: Option<Ended>,
}

/// The shortest turn from `a` to `b`, radians.
pub(super) fn turn(a: f32, b: f32) -> f32 {
    let d = (b - a).rem_euclid(std::f32::consts::TAU);
    if d > std::f32::consts::PI {
        d - std::f32::consts::TAU
    } else {
        d
    }
}

/// What keeps the press back at this tick, if anything: the view not on the yaw or the look's steepness, or a trap let
/// go of now landing wrong.
fn kept_back(yaw: f32, tick: &Tick, t: &TrapTuning) -> Option<Why> {
    if turn(tick.yaw, yaw).abs() > t.tolerance_rad {
        return Some(Why::Yaw);
    }
    let down = Down::of_view(tick.pitch);
    match tick.aim {
        Aim::Steepest => ((down.0 - STEEPEST.0).abs() > PRESS_SLACK).then_some(Why::Pitch),
        Aim::NoLook => Some(Why::NoLook),
        Aim::Look { pitch, press } => {
            if (down.0 - pitch.0).abs() > PRESS_SLACK {
                Some(Why::Pitch)
            } else if let Press::Wait(why) = press {
                Some(why)
            } else {
                None
            }
        }
    }
}

/// The transition: the state and a tick give the new state and what the body
/// does. Total over the states.
pub(super) fn step(state: State, tick: Tick, t: &TrapTuning) -> (State, Out) {
    let cooldown = |now: u32, scale: f32| State::Cooling {
        until: now + (t.cooldown_s * scale * 1000.0) as u32,
    };
    match state {
        State::Idle => (State::Idle, Out::default()),
        State::Looking { yaw, spot, since, last } => {
            if !tick.calm {
                // Called away: no harm done, soon again.
                return (
                    cooldown(tick.now, 0.25),
                    Out {
                        ended: Some(Ended::CalledAway),
                        ..Out::default()
                    },
                );
            }
            if tick.now.saturating_sub(since) > t.look_ms {
                return (
                    cooldown(tick.now, 0.5),
                    Out {
                        ended: Some(Ended::GaveUp(last)),
                        ..Out::default()
                    },
                );
            }
            match kept_back(yaw, &tick, t) {
                None => (
                    State::Down {
                        yaw,
                        spot,
                        crouched: tick.crouched,
                    },
                    Out {
                        look_yaw: Some(yaw),
                        key_down: true,
                        hold_crouch: Some(tick.crouched),
                        ..Out::default()
                    },
                ),
                why => (
                    State::Looking {
                        yaw,
                        spot,
                        since,
                        last: why,
                    },
                    Out {
                        look_yaw: Some(yaw),
                        ..Out::default()
                    },
                ),
            }
        }
        State::Down { yaw, spot, crouched } => (
            cooldown(tick.now, 1.0),
            Out {
                look_yaw: Some(yaw),
                key_down: false,
                placed: Some(spot),
                hold_crouch: Some(crouched),
                ended: Some(Ended::Placed),
            },
        ),
        State::Cooling { until } => {
            if tick.now >= until {
                (State::Idle, Out::default())
            } else {
                (state, Out::default())
            }
        }
    }
}

/// Why the habit does not place now (for the trace and the tests).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    NoTrap,
    LifeSpent,
    Busy,
    Play(PlayKind),
    Carrying,
    Health,
    Enemy,
    Hit,
    Reloading,
    Jump,
    CrewCap,
    /// [fix-team 5 T8 `skill.tactics.traps`] Not a life its skill gives traps of its own.
    Skill,
}

/// What the gate reads: all the bot's own state at a think.
#[derive(Clone, Copy, Debug)]
pub(super) struct Facts {
    pub(super) now: u32,
    pub(super) play: Option<PlayKind>,
    /// The bot waits at its play's post (`plays::Running::at_post`): an urgent play leaves it the time.
    pub(super) at_post: bool,
    pub(super) carrying: bool,
    pub(super) health: f32,
    /// An enemy seen now, or sensed within `enemy_quiet_s`, or known within
    /// `enemy_near_m` (the caller reads its memory).
    pub(super) enemy: bool,
    pub(super) last_hit: Option<u32>,
    pub(super) reloading: bool,
    /// A jump or crossing of the route within `jump_ahead_m`.
    pub(super) jump_ahead: bool,
    /// Traps of the crew counted standing.
    pub(super) crew_standing: usize,
}

/// Plays that call the bot to a task or a fight: the habit waits for
/// another (`design`: tasks first).
pub(super) fn urgent(play: PlayKind) -> bool {
    match play {
        PlayKind::Collect | PlayKind::Intercept | PlayKind::Escort | PlayKind::Raid | PlayKind::Station
        | PlayKind::Retreat | PlayKind::Heal | PlayKind::Hunt | PlayKind::Trade | PlayKind::LateDenial | PlayKind::Capture
        | PlayKind::Contest | PlayKind::Grab | PlayKind::Evade | PlayKind::Strike => true,
        PlayKind::Roam | PlayKind::Ambush | PlayKind::Sneak | PlayKind::Flank | PlayKind::Crossfire
        | PlayKind::CoverHuman | PlayKind::PairUp | PlayKind::HoldExit | PlayKind::GuardLead | PlayKind::Buddy
        | PlayKind::Cut | PlayKind::Resupply | PlayKind::Breach | PlayKind::TrapSpot | PlayKind::Prowl => false,
    }
}

/// Whether a bot at a think may place one: `Ok`, or the first reason not.
pub(super) fn gate(f: &Facts, t: &TrapTuning) -> Result<(), Refusal> {
    if let Some(play) = f.play.filter(|play| urgent(*play) && !f.at_post) {
        return Err(Refusal::Play(play));
    }
    if f.carrying {
        return Err(Refusal::Carrying);
    }
    if f.health < t.min_health {
        return Err(Refusal::Health);
    }
    if f.enemy {
        return Err(Refusal::Enemy);
    }
    if f.last_hit
        .is_some_and(|hit| f.now < hit + (t.hit_quiet_s * 1000.0) as u32)
    {
        return Err(Refusal::Hit);
    }
    if f.reloading {
        return Err(Refusal::Reloading);
    }
    if f.jump_ahead {
        return Err(Refusal::Jump);
    }
    if f.crew_standing >= usize::from(t.cap_crew) {
        return Err(Refusal::CrewCap);
    }
    Ok(())
}

/// The habit of one bot.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Habit {
    kit: Option<TrapKit>,
    /// The traps of each issued kit, by its number. `None` for a bot armed by its role's table: it goes by its first kit's in
    /// every kit.
    issued: Option<[Option<TrapKit>; MAX_KITS]>,
    /// Traps left in the pocket this life.
    pub(super) left: u8,
    /// [Gap 11] When it last let go of one this life (the tick's time); `None`: not yet. A world made before
    /// `stock::PRESS_LAG_MS` after it is no word on that trap ([`Habit::read`]).
    pub(super) counted: Option<u32>,
    placed_life: u8,
    pub(super) state: State,
    /// Traps let go of in all its lives, and lives that ended while it was placing one (looking or pressing).
    placed_total: u32,
    died_placing: u32,
    /// [Gap 11] What the worlds' trap stacks did ([`PlaceCounts::world_read`]).
    world_read: u32,
    world_changed: u32,
    outcomes: LookOutcomes,
}

/// How the looks ended, over all the lives of a habit (or summed over habits): one outcome for every look, the last
/// thing that kept the press back for the ones that gave up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LookOutcomes {
    pub(crate) placed: u32,
    pub(crate) called_away: u32,
    /// Gave up, by the last [`Why`] ([`Why::index`]).
    pub(crate) gave_up: [u32; Why::ALL.len()],
    /// Gave up with nothing to name (the look ran out before a tick of it was judged).
    gave_up_unjudged: u32,
}

impl LookOutcomes {
    pub(super) fn record(&mut self, ended: Ended) {
        match ended {
            Ended::Placed => self.placed += 1,
            Ended::CalledAway => self.called_away += 1,
            Ended::GaveUp(Some(why)) => self.gave_up[why.index()] += 1,
            Ended::GaveUp(None) => self.gave_up_unjudged += 1,
        }
    }

    #[cfg(test)]
    pub(super) fn add(&mut self, other: &Self) {
        self.placed += other.placed;
        self.called_away += other.called_away;
        self.gave_up_unjudged += other.gave_up_unjudged;
        for (a, b) in self.gave_up.iter_mut().zip(&other.gave_up) {
            *a += b;
        }
    }

    #[cfg(test)]
    pub(super) fn looks(&self) -> u32 {
        self.placed + self.called_away + self.gave_up_unjudged + self.gave_up.iter().sum::<u32>()
    }

    /// One text line: `looks N: placed N, called away N, gave up N (yaw N, pitch N, ...)`.
    #[cfg(test)]
    pub(crate) fn line(&self) -> String {
        let why = Why::ALL
            .iter()
            .map(|why| format!("{} {}", why.name(), self.gave_up[why.index()]))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "looks {}: placed {}, called away {}, gave up {} ({why}, unjudged {})",
            self.looks(),
            self.placed,
            self.called_away,
            self.gave_up.iter().sum::<u32>() + self.gave_up_unjudged,
            self.gave_up_unjudged,
        )
    }
}

/// What a bot's habit did in all its lives (the bench's activity and harm counts).
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlaceCounts {
    pub(crate) placed: u32,
    pub(crate) died_placing: u32,
    /// Bots that carry traps (their habit was told them).
    pub(crate) armed: u32,
    /// [Gap 11] Worlds whose trap stack the pocket took ([`Habit::read`]), and of them those that changed the count.
    pub(super) world_read: u32,
    pub(super) world_changed: u32,
}

#[cfg(test)]
impl PlaceCounts {
    #[cfg(test)]
    pub(crate) fn add(&mut self, other: &PlaceCounts) {
        self.placed += other.placed;
        self.died_placing += other.died_placing;
        self.armed += other.armed;
        self.world_read += other.world_read;
        self.world_changed += other.world_changed;
    }
}

impl Default for Habit {
    fn default() -> Self {
        Self::none()
    }
}

impl Habit {
    /// A bot with no traps.
    pub(super) fn none() -> Self {
        Self {
            kit: None,
            issued: None,
            left: 0,
            counted: None,
            placed_life: 0,
            state: State::Idle,
            placed_total: 0,
            died_placing: 0,
            world_read: 0,
            world_changed: 0,
            outcomes: LookOutcomes::default(),
        }
    }

    /// A bot told it carries `kit`.
    pub(crate) fn carry(kit: TrapKit) -> Self {
        Self {
            kit: Some(kit),
            left: kit.count,
            ..Self::none()
        }
    }

    /// Read the issued pockets of the kits the match loads, including the quick key each kit actually assigns. It begins with
    /// the lowest of them, as the bot does.
    pub(crate) fn issued(profile: &MatchProfile) -> Self {
        use super::super::pockets::{ProfilePockets, quick_use_of};
        use crate::v026g::drive::key;

        let pockets = ProfilePockets::of_profile(profile, true);
        let trap_of = |number: usize| {
            let kit = pockets.as_ref()?.kits().get(number)?;
            let trap = kit.iter().flatten().find(|p| p.name == survarium::v026g::loadouts::BOT_TRAP.name)?;
            Some(TrapKit {
                key: key::QUICK[quick_use_of(kit, trap.slot)?],
                count: trap.units.min(u16::from(u8::MAX)) as u8,
            })
        };
        let mut kits = [None; MAX_KITS];
        for number in loaded_kits(profile) {
            kits[number] = trap_of(number);
        }
        let first = loaded_kits(profile).next().and_then(|first| kits[first]);
        Self { issued: Some(kits), ..first.map_or_else(Self::none, Self::carry) }
    }

    /// A spawn or the world's correction of the kit in use: its traps, whole, where they are not the last kit's. Keep the match
    /// totals.
    pub(crate) fn wear(&mut self, kit: usize) {
        let Some(issued) = self.issued else { return };
        let trap = issued.get(kit).copied().flatten();
        if trap != self.kit {
            self.kit = trap;
            self.left = self.kit.map_or(0, |trap| trap.count);
            self.counted = None;
            self.state = State::Idle;
        }
    }

    /// A bot's habit from the traps its kit carries: `(count, quick-use bit)` of
    /// [`survarium::v026g::loadouts::bot_trap`]; none carried is [`Habit::none`].
    pub(crate) fn of_kit(trap: Option<(u32, u8)>) -> Self {
        trap.map_or_else(Self::none, |(count, bit)| {
            Self::carry(TrapKit {
                count: count.min(u32::from(u8::MAX)) as u8,
                key: 1 << bit,
            })
        })
    }

    /// How its looks ended so far.
    #[cfg(test)]
    pub(crate) fn outcomes(&self) -> LookOutcomes {
        self.outcomes
    }

    /// A look ended ([`Out::ended`]).
    pub(super) fn record(&mut self, ended: Ended) {
        self.outcomes.record(ended);
    }

    /// What it did so far.
    #[cfg(test)]
    pub(crate) fn counts(&self) -> PlaceCounts {
        PlaceCounts {
            placed: self.placed_total,
            died_placing: self.died_placing,
            armed: u32::from(self.kit.is_some()),
            world_read: self.world_read,
            world_changed: self.world_changed,
        }
    }

    /// A new life: the pocket is full again, nothing placed.
    pub(super) fn new_life(&mut self) {
        let Self {
            // The match's: read here.
            kit,
            issued: _,
            left,
            counted,
            placed_life,
            state,
            died_placing,
            // Counted over all its lives.
            placed_total: _,
            world_read: _,
            world_changed: _,
            outcomes: _,
        } = self;
        // A life that ended in the middle of placing one (looking down, or the key down): the harm count. Not one that ended in
        // the cooldown after a look (`cooldown_s`: 20 s after a press, 10 s after a give-up, 5 s after a call-away): the #2081
        // bench counted those as placing, 10 of 10 in its first match (the looks' own records: no death in a look or a press).
        if matches!(state, State::Looking { .. } | State::Down { .. }) {
            *died_placing += 1;
        }
        *left = kit.map_or(0, |kit| kit.count);
        *counted = None;
        *placed_life = 0;
        *state = State::Idle;
    }

    /// Traps left in the pocket now.
    #[cfg(test)]
    pub(super) fn left(&self) -> u8 {
        self.left
    }

    /// [Gap 11] A world made at `time` shows `in_hand` traps in the pocket: the pocket holds them, unless one it let go
    /// of less than `stock::PRESS_LAG_MS` before (the world may not show it yet: the count stands). The client takes a
    /// trap only at a placement that succeeds (`booby_trap_set_core::action` 0x306720: the stack - 1 only when the
    /// placement 0x305EA0 returns true), so a release on a slope or on a trap's sensor is so undone. Returns whether
    /// the count changed; `None`: held, or no trap carried.
    pub(crate) fn read(&mut self, time: u32, in_hand: u16) -> Option<bool> {
        self.kit?;
        if self.counted.is_some_and(|at| time < at.saturating_add(super::super::stock::PRESS_LAG_MS)) {
            return None;
        }
        let left = in_hand.min(u16::from(u8::MAX)) as u8;
        let changed = left != self.left;
        self.left = left;
        self.world_read += 1;
        self.world_changed += u32::from(changed);
        Some(changed)
    }

    pub(crate) fn state(&self) -> State {
        self.state
    }

    pub(crate) fn kit(&self) -> Option<TrapKit> {
        self.kit
    }

    pub(crate) fn placed_this_life(&self) -> u8 {
        self.placed_life
    }

    /// Whether it may plan one at all now (the gate's cheap part: no kit,
    /// none left, the life's number placed, or busy).
    pub(super) fn may_plan(&self, t: &TrapTuning) -> Result<(), Refusal> {
        if self.kit.is_none() || self.left == 0 {
            return Err(Refusal::NoTrap);
        }
        if self.placed_life >= t.per_life {
            return Err(Refusal::LifeSpent);
        }
        if self.state != State::Idle {
            return Err(Refusal::Busy);
        }
        Ok(())
    }

    /// A spot chosen: look down along `yaw` for it.
    pub(super) fn plan(&mut self, yaw: f32, spot: Vec3, now: u32) {
        self.state = State::Looking {
            yaw,
            spot,
            since: now,
            last: None,
        };
    }

    /// One tick: the keys and the look it asks of the body. A trap let go of
    /// counts at once.
    pub(super) fn tick(&mut self, tick: Tick, t: &TrapTuning) -> Out {
        let (state, out) = step(self.state, tick, t);
        self.state = state;
        if out.placed.is_some() {
            self.left = self.left.saturating_sub(1);
            self.counted = Some(tick.now);
            self.placed_life += 1;
            self.placed_total += 1;
        }
        out
    }
}
