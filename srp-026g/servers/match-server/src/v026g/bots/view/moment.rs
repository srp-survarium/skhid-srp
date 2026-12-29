//! The match at one moment as the layers above read it ([`MatchView`]): its places, sounds, deaths, batteries and containers, and where a
//! body's eye is ([`eye_height`]).

use mapdata::Vec3;

use crate::v026g::drive::key;
use super::{ArtefactOnMap, Blasts, HuntShown, LoneShown, MatchTime, Place, PlayNow, PutRule, QuietShot, Recent, RoundClock, RoundShown, Sounds, SparedThing, ThingStrike};
use super::super::body::Carried;
use super::super::live_grenades::LiveGrenade;
use super::super::geom::view_dir;
use super::super::kin::forward;
use super::super::objective::{Mode, ModeRules, ObjectiveMap};
use super::super::side::{Part, Relations, Scope, Side, Team};
use super::super::smoke::Clouds;

/// Where the game's bullet starts, over the feet, metres: the player's head
/// matrix (`player+0x44C`, the Head locator of its animation), which
/// `weapon_core::instant_fire` (0x2E23A0) copies as the bullet's transform
/// and `detect_usable_object` (0x2D84C0) takes the use ray from (PROVEN, the
/// exe). It is an animated bone, so the height depends on the pose. Live
/// bullets of 23 recorded matches (`fact-own-eye.md` 3, 2,591 of them, the
/// body's world position of the same tick):
///
/// - standing: 1.470 m level (sd 0.03), 1.460 + 0.160 sin(pitch) over the
///   2,053 rows (PROVEN); the same running, walking and still;
/// - crouched and moving: 1.14 + 0.22 sin(pitch) over the 385 rows under
///   1.3 m (PROVEN for the height, LIKELY for the pitch term: the sample is
///   small; the 0.30 of all 493 rows holds the 17 % of rows above 1.3 m,
///   the capsule flag flipping before the head follows);
/// - crouched and still: 1.04 m (n = 24, PROVEN for the height; the pitch
///   term is the moving one's, GUESS), 1.11 m at 0.1-0.5 m/s.
///
/// The old 1.6 and 0.95 m (GUESS from the capsule) were 0.13 m too high
/// standing and 0.1-0.19 m too low crouched.
const EYE_STANDING_M: f32 = 1.46;
/// A sitting man's hips and trunk are this far behind where his boots are (measured on the sitting clips).
const SEAT_BACK_M: f32 = 0.55;
/// On a seat this high a sitting man's head and chest are as high as a crouched man's (a choice).
const CROUCH_IS_SEAT_M: f32 = 0.38;
const EYE_STANDING_PITCH_M: f32 = 0.16;
const EYE_CROUCHED_M: f32 = 1.14;
const EYE_CROUCHED_STILL_M: f32 = 1.04;
const EYE_CROUCHED_PITCH_M: f32 = 0.22;
/// Slower than this a crouched body counts as still, m/s (the data's
/// class: 24 rows under 0.1 m/s sit at 1.04, those at 0.1-0.5 m/s at 1.11).
const EYE_STILL_MPS: f32 = 0.1;

/// The height of the eyes (the bullet's origin) over the feet: `crouched`
/// or standing, at `speed` (m/s, ground) with the view at `pitch` (radians,
/// up is positive). The one place the crate gets an eye from: a body's own
/// ([`PlaceView::eye`]), a target's head in a sight test, a cover spot's.
pub(crate) fn eye_height(crouched: bool, speed: f32, pitch: f32) -> f32 {
    let sin = pitch.sin();
    if !crouched {
        EYE_STANDING_M + EYE_STANDING_PITCH_M * sin
    } else if speed < EYE_STILL_MPS {
        EYE_CROUCHED_STILL_M + EYE_CROUCHED_PITCH_M * sin
    } else {
        EYE_CROUCHED_M + EYE_CROUCHED_PITCH_M * sin
    }
}

/// The eye of a body at `feet` that holds still and looks level, standing
/// or `crouched`: a cover spot, a stand, a track (nothing is known of its
/// pose).
pub(crate) fn still_eye(feet: Vec3, crouched: bool) -> Vec3 {
    feet + Vec3::new(0.0, eye_height(crouched, 0.0, 0.0), 0.0)
}
/// The chest, where a shot is aimed.
pub(crate) const CHEST: f32 = 1.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SoundKind {
    Shot,
    Sprint,
    Reload,
    Switch,
    Use,
    Jump,
    /// A grenade pin pull (`Pocketed::Frag` or `Pocketed::Smoke`).
    PinPull,
    /// The stock of a gun, swung.
    StockBlow,
    /// A bear trap went off under a body (`Tracker::snap`): the sound is the
    /// body's, heard at the loudness of its steps.
    Trap,
    /// A mission door was opened (`game/story.rs`): heard farther than a quiet item pickup.
    Door,
}

/// A sound a player made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sound {
    pub(crate) from: Place,
    pub(crate) kind: SoundKind,
    pub(crate) at: Vec3,
    pub(crate) time: u32,
    /// A shot's reach by the weapon that fired it, metres
    /// ([`super::shot_reach`]), where the shooter's weapon 1 is known.
    pub(crate) reach_m: Option<f32>,
}

/// Something that went off at a place: a frag grenade, or a blast that the story sets off. It is no sound of a player's, and only
/// a man who goes by an alarm listens for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Blast {
    pub(crate) at: Vec3,
    pub(crate) time: u32,
    /// Who threw it; none: the story set it off.
    pub(crate) by: Option<Place>,
}

/// The game ends the shot of a gun with a silencer before this, metres; any other is heard from more than twice as far.
const QUIET_WITHIN_M: f32 = 100.0;

impl Sound {
    /// A shot of a gun with a silencer, as far as the shooter's gun is known.
    pub(crate) fn is_quiet_shot(&self) -> bool {
        self.kind == SoundKind::Shot && is_silenced(self.reach_m)
    }
}

/// Whether a gun that is heard so far has a silencer. One of which nobody knows how far has none.
pub(super) fn is_silenced(reach_m: Option<f32>) -> bool {
    reach_m.is_some_and(|reach| reach < QUIET_WITHIN_M)
}

/// A death seen in a world's statistics: who, where last reckoned, when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Death {
    pub(crate) place: Place,
    pub(crate) at: Vec3,
    pub(crate) time: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BatteryState {
    /// Lying at a place (a spawner, or dropped).
    Free(Vec3),
    /// Carried; by whom, as far as can be told.
    Carried(Option<Place>),
    /// In a container, by its id.
    Home(u8),
}

/// One place of the match.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlaceView {
    pub(crate) place: Place,
    pub(crate) side: Side,
    /// The part of its side that it stands in.
    pub(crate) part: Part,
    pub(crate) bot: bool,
    /// Entered and not left.
    pub(crate) present: bool,
    pub(crate) alive: bool,
    pub(crate) feet: Vec3,
    pub(crate) yaw: f32,
    /// The view's pitch: the base pitch and, for a bot, its weapon's kick
    /// (`body::Estimate::view_pitch`).
    pub(crate) pitch: f32,
    pub(crate) velocity: [f32; 2],
    /// The keys held now.
    pub(crate) keys: u32,
    /// Part 0's health, `[0, 1]` (LIKELY the player's).
    pub(crate) health: f32,
    /// When this life began (`m_inserted_time_in_ms`).
    pub(crate) spawned: u32,
    pub(crate) kills: u32,
    pub(crate) deaths: u32,
    pub(crate) streak: u32,
    /// What it has taken up.
    pub(crate) carried: Carried,
    /// The time of the world (or input) the body was last put right by.
    pub(crate) seen_at: u32,
    /// For a player: how late his inputs reach the server, ms (a running
    /// mean over his last accepted inputs, `Tracker::lateness`); 0 for a
    /// bot and until his first input. Not the world's age (`seen_at`).
    pub(crate) late_ms: u32,
    /// The time (ms) `feet` and `velocity` are for: a bot's last decided
    /// tick (up to [`super::encode::LEAD_TICKS`] past the clock), a human's
    /// reckoning to the clock. A bot's input for a tick runs then, so what
    /// it aims at is led from this to that tick (`reflex`, `lead_target`).
    pub(crate) known_at: u32,
    /// Active kit's `srp_quiet_steps_modifier` (`#2937`, mods `1410..1414`), clamped `0.0..=0.5`:
    /// shrinks audible footstep and landing range linearly by `(1.0 - quiet_steps)`.
    pub(crate) quiet_steps: f32,
    /// Whether the body's physical capsule or broken-legs state forces crouch even when
    /// `key::CROUCH` is not held (`capsule_crouch` under low cover / `LegGate::Stand`).
    pub(crate) capsule_crouched: bool,
    /// The height of the seat on which a mission's man sits; his `feet` are then where his boots are, before it.
    pub(crate) seat_height_m: Option<f32>,
    /// Feet from the last authoritative alive world snapshot (`BodyTrack::fix`), at [`Self::seen_at`].
    pub(crate) fix_feet: Option<Vec3>,
    /// Whether the last world snapshot's controller reported overlapping an enemy body
    /// (`m_colliding_with_player`).
    pub(crate) colliding_with_player: bool,
    /// What the night of a mission is to him. Default: by day.
    pub(crate) by_night: super::super::night::ByNight,
}

/// Maximum age of an authoritative world fix for point-blank smoke/collision drift recovery, ms.
const CLOSE_FIX_MAX_AGE_MS: u32 = 1_200;
/// Maximum timestamp skew between two players' world fixes for [`close_fix_contact`], ms.
const CLOSE_FIX_SKEW_MS: u32 = 1_000;
/// Maximum physical chest-to-chest capsule contact separation (two standing capsules ~0.8 m diameter).
const CLOSE_FIX_BODY_M: f32 = 1.25;

/// Detects when two living enemies were physically colliding chest-to-chest (`<= min(max_m, 1.25 m)`)
/// in their fresh authoritative world fixes (`fix_feet`), while dead-reckoning drifted them past
/// `max_m` because of enemy-to-enemy body collision (which `BodyTrack` does not simulate between
/// worlds). Intended strictly for smoke-vision fallback (`Miss::Smoke` / `PartsLook::Smoke`).
pub(crate) fn close_fix_contact(
    me: &PlaceView,
    enemy: &PlaceView,
    clock: u32,
    max_m: f32,
) -> Option<(Vec3, Vec3)> {
    if !(me.colliding_with_player || enemy.colliding_with_player) {
        return None;
    }
    let (my_fix, their_fix) = (me.fix_feet?, enemy.fix_feet?);
    if clock.saturating_sub(me.seen_at) > CLOSE_FIX_MAX_AGE_MS
        || clock.saturating_sub(enemy.seen_at) > CLOSE_FIX_MAX_AGE_MS
        || me.seen_at.abs_diff(enemy.seen_at) > CLOSE_FIX_SKEW_MS
    {
        return None;
    }
    let fix_dist = (my_fix - their_fix).length();
    if fix_dist > max_m.min(CLOSE_FIX_BODY_M) {
        return None;
    }
    let est_dist = (me.feet - enemy.feet).length();
    if est_dist <= max_m {
        return None;
    }
    let delta = their_fix - my_fix;
    let my_drift = me.feet - my_fix;
    let their_drift = enemy.feet - their_fix;
    let pushed_into = my_drift.x * delta.x + my_drift.z * delta.z > 0.0
        || their_drift.x * (-delta.x) + their_drift.z * (-delta.z) > 0.0;
    pushed_into.then_some((my_fix, their_fix))
}

impl PlaceView {
    /// Whom the one here shares what it knows with.
    pub(crate) fn scope(&self) -> Scope {
        Scope::of(self.side, self.part)
    }

    pub(crate) fn crouched(&self) -> bool {
        self.keys & key::CROUCH != 0
    }

    /// Actual stance for grenade/smoke release height: crouched when either the crouch key is
    /// held or the body's capsule / broken-legs state forces crouch. Kept separate from
    /// [`Self::crouched`] so friendly-fire height checks and standing-stance checks keep using
    /// the key stance.
    pub(crate) fn throw_crouched(&self) -> bool {
        self.keys & key::CROUCH != 0 || self.capsule_crouched
    }

    /// Hypothetical standing copy of this view (clearing both crouch key and capsule crouch),
    /// used when evaluating whether standing up clears an obstacle for a throw.
    pub(crate) fn as_standing(&self) -> Self {
        Self {
            keys: self.keys & !key::CROUCH,
            capsule_crouched: false,
            seat_height_m: None,
            ..self.clone()
        }
    }

    pub(crate) fn eye(&self) -> Vec3 {
        let up = eye_height(self.crouched(), self.speed(), self.pitch);
        self.drawn_at(self.feet) + Vec3::new(0.0, up, 0.0)
    }

    /// Where the body is drawn and hit who stands at `feet`: there, but a sitting man behind it on his seat, and higher by
    /// as much as his seat is higher than the one at which his parts are where a crouched man has them.
    pub(crate) fn drawn_at(&self, feet: Vec3) -> Vec3 {
        let Some(seat) = self.seat_height_m else {
            return feet;
        };
        let [x, z] = forward(self.yaw);
        feet + Vec3::new(-x * SEAT_BACK_M, seat - CROUCH_IS_SEAT_M, -z * SEAT_BACK_M)
    }

    /// Where the body looks, a vector one metre long.
    pub(crate) fn ahead(&self) -> Vec3 {
        view_dir(self.yaw, self.pitch)
    }

    pub(crate) fn chest(&self) -> Vec3 {
        let up = if self.crouched() { CHEST * 0.6 } else { CHEST };
        self.drawn_at(self.feet) + Vec3::new(0.0, up, 0.0)
    }

    pub(crate) fn speed(&self) -> f32 {
        self.velocity[0].hypot(self.velocity[1])
    }
}

/// Timed batteries: what a player sees of the rule (`HUD-LEDGER.md`, `NextBattery`): the match's start (the clock), the
/// period and its give (the mode's config: `vi_spawn_time`, `vi_spawn_variation`), the batteries the mode has, and how many
/// came so far (a message to everyone at each). Not the rule's due time, which no HUD shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BatteryClock {
    /// The rule's start (`m_match_start_time_ms`), match ms.
    pub(crate) start: u32,
    pub(crate) every_ms: u32,
    pub(crate) give_ms: u32,
    /// The batteries announced so far (`m_available_victory_items_count`), and all the mode has.
    pub(crate) placed: u32,
    pub(crate) total: u32,
}

impl BatteryClock {
    /// The clock a player reads off the Timed rule's fields (`timed`) once the rule started, `total` the batteries the
    /// mode has: the map's `victory_items_count` (the server's map data), so a world with no statistics section still
    /// gives the clock.
    pub(crate) fn of_rule(timed: &survarium::v026g::match_msgs::snapshot::Timed, total: u32) -> Option<Self> {
        timed.started.then_some(Self {
            start: timed.match_start,
            every_ms: timed.spawn_time,
            give_ms: timed.spawn_variation,
            placed: timed.available,
            total,
        })
    }

    /// The next battery's mark: it comes within `give_ms` of `placed + 1` periods after the start (the rule's tick:
    /// `docs/notes/rules_and_score.md`, the stations); `None` once all came.
    pub(crate) fn next_mark(self) -> Option<u32> {
        (self.placed < self.total).then(|| self.start.saturating_add(self.every_ms.saturating_mul(self.placed + 1)))
    }
}

/// Timed batteries: the charging stations in play, by station in the map's order (`MapData::stations`): the minimap's
/// station icons, which every player sees from the match's start (`HUD-LEDGER.md`, `Minimap`). The game shows at most 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StationsInPlay(u8);

impl StationsInPlay {
    /// `in_play` by station; a station past the eighth is never in play (no map has more than 5).
    pub(crate) fn of(in_play: &[bool]) -> Self {
        debug_assert!(in_play.len() <= 8, "more stations than the mask holds: {}", in_play.len());
        Self(in_play.iter().take(8).enumerate().filter(|&(_, &on)| on).fold(0, |mask, (i, _)| mask | 1 << i))
    }

    pub(crate) fn has(self, station: usize) -> bool {
        station < 8 && self.0 & (1 << station) != 0
    }
}

/// A container and its count.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ContainerView {
    pub(crate) id: u8,
    /// The team it belongs to.
    pub(crate) team: Team,
    pub(crate) at: Vec3,
    pub(crate) batteries: usize,
}

impl ContainerView {
    /// Whether it is `side`'s. A lone side has none.
    pub(crate) fn is_of(&self, side: Side) -> bool {
        Side::Team(self.team) == side
    }
}

/// What the score display shows (`HUD-LEDGER.md`, `ScoreBar`), kept up by the tracker from the worlds' word. Each place's own
/// kills are its [`PlaceView::kills`] (the Tab list), in every match.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Standing {
    /// Two teams, by [`Team::index`]: each one's points (the batteries home, the tickets left in Team Deathmatch, Research's
    /// whole points), and whether its dead may still respawn (Team Deathmatch clears a team's when its tickets are out).
    Teams { points: [u32; 2], can_respawn: [bool; 2] },
    /// A mission: nothing is scored.
    Mission,
    /// Every player alone: the score bar shows no team, the Tab list and the minimap show the lone rule's own.
    Lone(LoneShown),
}

/// A team's points and its enemy's, as the score bar shows them to it ([`Standing::points`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct TeamPoints {
    pub(crate) ours: u32,
    pub(crate) theirs: u32,
}

impl TeamPoints {
    /// Ours less theirs.
    pub(crate) fn gap(self) -> f32 {
        self.ours as f32 - self.theirs as f32
    }
}

impl Standing {
    /// The standing of a match by `rules` with `places` places before any world: two teams level, both may respawn; every
    /// player alone, nobody ahead. A mission's is this one to its end.
    pub(crate) fn start(rules: &ModeRules, places: usize) -> Self {
        match *rules {
            ModeRules::Teams { .. } => Self::Teams { points: [0, 0], can_respawn: [true, true] },
            ModeRules::Mission => Self::Mission,
            ModeRules::Lone { goal, .. } => Self::Lone(LoneShown::start(goal, places)),
        }
    }

    /// A world's word on the score: by team as the world keeps it (`WorldFacts::points`, `WorldFacts::can_respawn`), or what a lone
    /// rule shows (`WorldFacts::lone`). Where it says nothing, its last word stands; the other shape's word means nothing.
    pub(crate) fn read(&mut self, points: Option<[u32; 2]>, can_respawn: Option<[bool; 2]>, lone: Option<LoneShown>) {
        match self {
            Self::Teams { points: kept, can_respawn: kept_respawn } => {
                if let Some(points) = points {
                    *kept = points;
                }
                if let Some(can_respawn) = can_respawn {
                    *kept_respawn = can_respawn;
                }
            }
            Self::Mission => {}
            Self::Lone(kept) => {
                if let Some(shown) = lone {
                    *kept = shown;
                }
            }
        }
    }

    /// `side`'s points and its one enemy's; none for a party and a lone side, which have no one enemy to be ahead of or behind.
    pub(crate) fn points(&self, side: Side) -> Option<TeamPoints> {
        match (self, side) {
            (Self::Teams { points, .. }, Side::Team(team)) => {
                Some(TeamPoints { ours: points[team.index()], theirs: points[team.other().index()] })
            }
            (_, Side::Party(_)) | (Self::Lone(_), Side::Lone(_)) => None,
            (Self::Teams { .. }, Side::Lone(_)) | (Self::Mission, Side::Team(_) | Side::Lone(_)) | (Self::Lone(_), Side::Team(_)) => {
                self.other_shape(side)
            }
        }
    }

    /// Whether `side`'s dead may still respawn, as the score shows it: a team's until Team Deathmatch's tickets are out; a lone
    /// side's always (no lone rule ends a life for good); not a party's, whose return no score shows.
    pub(crate) fn may_respawn(&self, side: Side) -> bool {
        match (self, side) {
            (Self::Teams { can_respawn, .. }, Side::Team(team)) => can_respawn[team.index()],
            (_, Side::Party(_)) => false,
            (Self::Lone(_), Side::Lone(_)) => true,
            (Self::Teams { .. }, Side::Lone(_)) | (Self::Mission, Side::Team(_) | Side::Lone(_)) | (Self::Lone(_), Side::Team(_)) => {
                self.other_shape(side)
            }
        }
    }

    /// Whether `place` holds what its lone rule is won with, as the HUD shows everyone: Catch the Artifact's artefact
    /// ([`ArtefactOnMap::carrier`]), Arms Race's battery ([`LoneShown::battery_in_hands`]). Nobody in the plain free-for-all, in a mission,
    /// nor in a team mode, whose carriers are [`PlaceView::carried`]'s.
    pub(crate) fn holds_the_prize(&self, place: Place) -> bool {
        match self {
            Self::Teams { .. } | Self::Mission | Self::Lone(LoneShown::Kills { .. }) => false,
            Self::Lone(LoneShown::Catch { artefact, .. }) => artefact.and_then(ArtefactOnMap::carrier) == Some(place),
            Self::Lone(shown @ LoneShown::Race { .. }) => shown.battery_in_hands(place),
        }
    }

    /// A side of another shape than the match's: the mode and every side are made by the same [`MatchShape`](super::super::side::MatchShape),
    /// so this is an error of the match's setup, and it stops the match.
    pub(crate) fn other_shape(&self, side: Side) -> ! {
        panic!("{side} came to the standing of a match of another shape: {self:?}")
    }
}

/// The tests' score by team, as the worlds would give it.
#[cfg(test)]
impl Standing {
    pub(crate) fn set_points(&mut self, by_team: [u32; 2]) {
        match self {
            Self::Teams { points, .. } => *points = by_team,
            Self::Mission | Self::Lone(_) => panic!("a match without teams has no team points"),
        }
    }

    pub(crate) fn set_can_respawn(&mut self, by_team: [bool; 2]) {
        match self {
            Self::Teams { can_respawn, .. } => *can_respawn = by_team,
            Self::Mission | Self::Lone(_) => panic!("a match without teams has no team respawns"),
        }
    }
}

/// A body that lies fallen: out of the fight, and still in the way of its foes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lying {
    pub(crate) side: Side,
    pub(crate) at: Vec3,
}

/// The match at one moment.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MatchView {
    pub(crate) clock: u32,
    pub(crate) mode: Mode,
    /// By the clock on the screen: sudden death's own once it is on.
    pub(crate) time: MatchTime,
    /// What the score display shows.
    pub(crate) standing: Standing,
    /// Who fights whom.
    pub(crate) relations: Relations,
    pub(crate) places: Vec<PlaceView>,
    pub(crate) lying: Vec<Lying>,
    pub(crate) batteries: Vec<BatteryState>,
    /// By battery number: the HUD masks that came with the batteries
    /// (`WorldFacts::marks`); empty when that world gave none.
    pub(crate) marks: Vec<u32>,
    pub(crate) containers: Vec<ContainerView>,
    /// The sounds of the last few seconds.
    pub(crate) sounds: Sounds,
    /// The shots of silenced guns in the same time.
    pub(crate) quiet_shots: Recent<QuietShot>,
    /// What has gone off in the same time.
    pub(crate) blasts: Blasts,
    pub(crate) spared_things: Vec<SparedThing>,
    pub(crate) thing_strikes: Recent<ThingStrike>,
    /// The deaths of the last half minute.
    pub(crate) deaths: Vec<Death>,
    /// The time of the newest world.
    pub(crate) world_time: u32,
    /// Timed batteries: what the HUD and the messages show of the rule; `None` before the rule started.
    pub(crate) battery_clock: Option<BatteryClock>,
    /// Research: what the HUD shows of the units, the same for both teams but for each team's own roster
    /// ([`super::UnitsShown`]); `None` outside Research or before a world said.
    pub(crate) research: Option<super::UnitsShown>,
    /// Artifact Hunt: the map's numbers, its round and its artefact as both teams' screens show them; `None` in another mode.
    pub(crate) hunt: Option<HuntShown>,
    /// Timed batteries: the stations in play (the minimap); `None` when the server could not draw them (map data older
    /// than version 9), so every station may be.
    pub(crate) stations_in_play: Option<StationsInPlay>,
    /// The fragmentation grenades thrown and not yet gone off, from the
    /// throw keys the server saw ([`super::live_grenades`]).
    pub(crate) grenades: Vec<LiveGrenade>,
    /// The smoke clouds thrown and not yet gone, from the same keys ([`super::smoke`]): those still in the air
    /// have a cloud to come, with no smoke yet.
    pub(crate) smoke: Clouds,
}

impl MatchView {
    pub(crate) fn place(&self, place: Place) -> Option<&PlaceView> {
        self.places.get(place)
    }

    /// The questions about what this match is won by.
    pub(crate) fn objective(&self) -> ObjectiveMap {
        self.mode.objective()
    }

    /// What puts the mode's artefact into `team`'s base, which the maps show; none in a mode that brings it to no base.
    pub(crate) fn put_by(&self, team: Team) -> Option<PutRule> {
        self.hunt.map(|hunt| hunt.map.put_by(team))
    }

    /// The places where Artifact Hunt's artefact appears; none in another mode.
    pub(crate) fn hunt_places(&self) -> Vec<Vec3> {
        self.hunt.map_or_else(Vec::new, |hunt| hunt.map.take_rule().places())
    }

    /// The mode's artefact while everyone's maps show it: Catch the Artifact's or Artifact Hunt's. None in a mode without one, and while
    /// it is on no map.
    pub(crate) fn artefact(&self) -> Option<ArtefactOnMap> {
        match self.standing {
            Standing::Lone(LoneShown::Catch { artefact, .. }) => artefact,
            Standing::Mission | Standing::Lone(LoneShown::Kills { .. } | LoneShown::Race { .. }) => None,
            Standing::Teams { .. } => self.hunt.and_then(|hunt| hunt.round.artefact()),
        }
    }

    /// Whether the games take the players' input at this moment ([`PlayNow`]). `match_runs`: the game's time rule runs
    /// ([`super::Clock::match_runs`]).
    pub(crate) fn play_now(&self, match_runs: bool) -> PlayNow {
        super::rounds::play_now(match_runs, self.hunt.as_ref().map(|hunt| &hunt.round), self.clock)
    }

    /// Whether the players are held at `step`, match ms ([`RoundShown::held_at`]). A bot's input is asked about for the step it is made for,
    /// which lies ahead of the view's moment: one made just before a fade is for a step inside it.
    pub(crate) fn held_at(&self, step: u32) -> bool {
        self.hunt.is_some_and(|hunt| hunt.round.held_at(step))
    }

    /// Whether who falls now, or in the round this countdown counts to, is out for good: sudden death's rule, in a mode of rounds.
    pub(crate) fn sudden_death(&self) -> bool {
        self.hunt.is_some_and(|hunt| hunt.round.sudden_death_left_ms(self.clock).is_some())
    }

    /// The clock of the round that is played; none before the first, between two and after the last, and in a mode without rounds.
    pub(crate) fn round_clock(&self) -> Option<RoundClock> {
        match self.hunt?.round {
            RoundShown::Play { clock, .. } => Some(clock),
            RoundShown::NotBegun | RoundShown::Restart(_) | RoundShown::Over => None,
        }
    }

    /// Who has the mode's artefact ([`Self::artefact`]), if anyone.
    pub(crate) fn artefact_carrier(&self) -> Option<Place> {
        self.artefact().and_then(ArtefactOnMap::carrier)
    }

    /// Whether `him` is a foe of `side`: whom its bots sense as an enemy, aim at, and lay a trap for.
    pub(crate) fn is_foe(&self, side: Side, him: &PlaceView) -> bool {
        self.relations.foes(side, him.side)
    }

    /// The living who are no foes of `side`, its own and whoever leaves it alone: whom its bots' shots, grenades and traps must miss,
    /// and who stands in their way. Not whom a play counts on: [`Self::mates_of`].
    pub(crate) fn spared_by(&self, side: Side) -> impl Iterator<Item = &PlaceView> {
        self.places
            .iter()
            .filter(move |p| p.present && p.alive && !self.is_foe(side, p))
    }

    /// The things that `side`'s shots and grenades must miss: its own and its allies'.
    pub(crate) fn things_spared_by(&self, side: Side) -> impl Iterator<Item = &SparedThing> {
        self.spared_things.iter().filter(move |thing| self.relations.are_allies(side, thing.of))
    }

    /// Where the foes of `side` lie fallen.
    pub(crate) fn lying_foes(&self, side: Side) -> impl Iterator<Item = Vec3> + '_ {
        self.lying.iter().filter(move |body| self.relations.foes(side, body.side)).map(|body| body.at)
    }

    /// The living of `scope`: each knows where the others are and what they do, so a play may count on them. Not everybody a shot must
    /// miss: [`Self::spared_by`].
    pub(crate) fn mates_of(&self, scope: Scope) -> impl Iterator<Item = &PlaceView> {
        self.places
            .iter()
            .filter(move |p| p.present && p.alive && p.scope() == scope)
    }

    /// The living foes of `side`.
    pub(crate) fn enemies_of(&self, side: Side) -> impl Iterator<Item = &PlaceView> {
        self.places
            .iter()
            .filter(move |p| p.present && p.alive && self.is_foe(side, p))
    }

    pub(crate) fn container_of(&self, team: Team) -> Option<&ContainerView> {
        self.containers.iter().find(|c| c.team == team)
    }
}
