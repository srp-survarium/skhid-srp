//! A scenario builder for the plays' tests (`player_bots_research.md` B8
//! point 2): a small map, places on it, the knowledge and signals a play
//! reads, and a [`Ctx`] over them. Each play's tests live in its own file
//! and build on this.
//!
//! ```ignore
//! let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
//! s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
//! s.enemy(1, 1, Vec3::new(60.0, 0.0, 10.0));
//! s.time_left(90.0).points(2, 3);
//! let cx = s.cx(0);
//! let mut out = Vec::new();
//! late_denial::candidates(&cx, &mut out);
//! ```

use std::sync::Arc;

use mapdata::Vec3;

use super::*;
use crate::v026g::bots::body::Carried;
use crate::v026g::bots::know::{Percept, Source, TeamKnowledge};
use crate::v026g::bots::side::{MatchShape, Scope, Team};
use crate::v026g::bots::signals::{LifeSkill, MatchSignals, Mods, TacticsSkill};
use crate::v026g::bots::tactics::tests::{field_with, solo_points};
use crate::v026g::bots::tactics::{Tactics, TacticsBase};
use crate::v026g::bots::tuning::Tuning;
use crate::v026g::bots::objective::{Mode, TeamMode};
use crate::v026g::bots::view::{BatteryState, ContainerView, HuntShown, MatchTime, MatchView, PlaceView, Standing};

/// The tactics of a match of `mode` on `world`, as `root/map_load.rs` makes a match's.
fn tactics_of(world: Arc<mapdata::World>, mode: Mode) -> Tactics {
    let tactics = Tactics::of(Arc::new(TacticsBase::build(world, 1.0)), mode.shape());
    // A party's bodies come in where the match has them.
    let needs_points = mode.shape() != MatchShape::Parties;
    assert!(!needs_points || !tactics.spawns.points().is_empty(), "nobody can spawn in {mode:?} on this map");
    tactics
}

/// A match in miniature for one play's test.
pub(crate) struct Scenario {
    pub(crate) view: MatchView,
    pub(super) memory: Memory,
    pub(crate) team: TeamKnowledge,
    pub(super) sig: MatchSignals,
    pub(super) mods: Mods,
    pub(crate) tactics: Tactics,
    pub(crate) tuning: Tuning,
    /// `Ctx::memo`: a test that changes `tactics` after a question asked
    /// makes it anew.
    pub(super) memo: super::memo::Memo,
    pub(super) side: Option<i32>,
    pub(super) current: Option<(PlayKind, TargetRef, u32)>,
    /// The slot of the bot's play (the assignment's), which `run` starts it with.
    pub(super) slot: Option<SlotKey>,
    pub(super) last_ran: Vec<(PlayKind, u32)>,
    /// `BotFacts::duty`.
    pub(super) duty: Option<super::duty::Duty>,
    /// `BotFacts::at_peace`.
    pub(super) at_peace: bool,
    /// `BotFacts::in_scene`.
    pub(super) in_scene: bool,
    pub(super) hit_ms: Option<u32>,
    /// `BotFacts::errand`.
    pub(super) errand: Option<crate::v026g::bots::alert::Errand>,
    pub(super) withdrawal: Option<crate::v026g::bots::think::alert::Withdrawal>,
    /// `BotFacts::hunters`.
    pub(super) ground: Option<crate::v026g::bots::alert::Ground>,
    pub(super) hunters: Vec<Vec3>,
    /// `BotFacts::at_ease`.
    pub(super) at_ease: bool,
    /// `BotFacts::is_unarmed`.
    pub(super) is_unarmed: bool,
    /// `BotFacts::keeps_to_post`.
    pub(super) keeps_to_post: bool,
    /// `BotFacts::ducks`.
    pub(super) ducks: bool,
    /// `BotFacts::gaps`.
    pub(super) gaps: Vec<(Vec3, crate::v026g::bots::alert::Gap)>,
    pub(super) partner: Option<Place>,
    /// Whether the partner has it for partner too (`BotFacts::paired`).
    pub(super) paired: bool,
    pub(super) personality: usize,
    pub(super) skill: TacticsSkill,
    /// The kind of the bot's weapon 1; none: its personality's name as a role.
    pub(super) weapon: Option<WeaponKind>,
    pub(super) pantry: Pantry,
    pub(super) pools: Option<Pools>,
    pub(super) zone_armour: std::sync::Arc<crate::v026g::bots::zone_cost::ZoneArmour>,
    pub(super) no_way_to: Vec<(Vec3, u32)>,
    /// Whose proofs those are: its own, or its crew's.
    pub(super) no_ways_are_the_crews: bool,
    pub(super) no_way: Option<(Vec3, u32)>,
    /// `BotFacts::set_aside`.
    pub(super) set_aside: Vec<(PlayKind, TargetRef, u32)>,
    pub(super) dry: bool,
    /// `BotFacts::hit` (item 15).
    pub(super) hit: Option<crate::v026g::bots::concede::Hit>,
    /// `BotFacts::ammo`.
    pub(super) ammo: crate::v026g::bots::guns::Ammo,
    /// `BotFacts::failed_stands`.
    pub(super) failed_stands: Vec<super::collect::FailedStand>,
    /// `BotFacts::prowling`.
    pub(super) prowling: super::prowl::Prowling,
    /// `BotFacts::at_stay`.
    pub(super) at_stay: Option<Box<super::at_stay::AtStay>>,
    /// `BotFacts::use_pressed`.
    pub(super) use_pressed: Option<super::collect::UsePresses>,
    /// `BotFacts::crossing`.
    pub(super) crossing: Option<Vec3>,
    pub(super) held_choke: Option<(Place, Vec3, u32)>,
    pub(super) in_take: Option<TargetRef>,
    /// `BotFacts::capture_arriving`.
    pub(super) capture_arriving: Option<TargetRef>,
    pub(super) shut_landings: Vec<crate::v026g::bots::stuck::Shut>,
}

impl Scenario {
    /// The 80 x 40 m field of `tactics::tests::field` (side 0 spawns at
    /// x = 5, side 1 at x = 75, a wall across x = 40 up to z = 25), with
    /// a container of team 0 at (12, 0, 30) and of team 1 at (68, 0, 30),
    /// at 600 s left of 900. The batteries a test places are known to the
    /// bot (the battery cheat on); the fair battery knowledge has its own
    /// tests (`collect`, `know`, `sense`). In Artifact Hunt a round is played, and the bases stand at (16, 0, 30) and
    /// (64, 0, 30). In a lone mode every place is a side of its own, whatever team a test names, the four
    /// spawn points are solo points, and there is no container and no map side.
    pub(crate) fn field(mode: Mode) -> Self {
        // The two containers have their use boxes (a metre over each), as
        // the maps' do.
        let use_box = |position: Vec3| mapdata::Shape {
            kind: mapdata::ShapeKind::Box,
            center: position + Vec3::new(0.0, 1.0, 0.0),
            rotation: mapdata::Rotation::IDENTITY,
            half: Vec3::new(1.0, 0.85, 0.65),
        };
        let world = field_with(|map| match mode {
            Mode::Teams(_) => {
                for (id, team, x) in [(0, 0, 12.0), (1, 1, 68.0)] {
                    let position = Vec3::new(x, 0.0, 30.0);
                    map.containers.push(mapdata::Container { position, team, id, use_shapes: vec![use_box(position)] });
                }
            }
            Mode::Mission => {}
            Mode::Lone(_) => solo_points(map),
        });
        let tactics = tactics_of(world, mode);
        let container = |id, team, x| ContainerView { id, team, at: Vec3::new(x, 0.0, 30.0), batteries: 0 };
        let (containers, map_side) = match mode {
            Mode::Teams(_) => (vec![container(0, Team::First, 12.0), container(1, Team::Second, 68.0)], Some(0)),
            Mode::Mission | Mode::Lone(_) => (Vec::new(), None),
        };
        let view = MatchView {
            mode,
            standing: Standing::start(&mode.into(), survarium::v026g::match_msgs::MAX_PLAYERS),
            containers,
            hunt: (mode == Mode::Teams(TeamMode::ArtefactHunt))
                .then(|| HuntShown::awaited_for_test(300_000, [Vec3::new(16.0, 0.0, 30.0), Vec3::new(64.0, 0.0, 30.0)])),
            world_time: 299_000,
            ..MatchView::for_test(300_000, Vec::new())
        };
        // The bots as they were, an option on where a test says so (the owner's set is the defaults).
        let mut tuning = Tuning::all_off();
        tuning.cheats.batteries = true;
        let mut s = Self {
            view,
            memory: Memory::default(),
            team: TeamKnowledge::default(),
            sig: MatchSignals::default(),
            mods: Mods::default(),
            tactics,
            tuning,
            memo: Default::default(),
            side: map_side,
            current: None,
            slot: None,
            last_ran: Vec::new(),
            duty: None,
            at_peace: true,
            in_scene: false,
            hit_ms: None,
            errand: None,
            withdrawal: None,
            ground: None,
            hunters: Vec::new(),
            at_ease: false,
            is_unarmed: false,
            keeps_to_post: false,
            ducks: false,
            gaps: Vec::new(),
            partner: None,
            paired: true,
            personality: 0,
            // [fix-team 5] The skill where every advanced tactic is as today.
            skill: LifeSkill::even(0.6).tactics,
            weapon: None,
            pantry: Pantry::standard(),
            pools: None,
            zone_armour: Default::default(),
            no_way_to: Vec::new(),
            no_ways_are_the_crews: false,
            no_way: None,
            set_aside: Vec::new(),
            dry: false,
            hit: None,
            ammo: Default::default(),
            failed_stands: Vec::new(),
            prowling: Default::default(),
            at_stay: None,
            use_pressed: None,
            crossing: None,
            held_choke: None,
            in_take: None,
            capture_arriving: None,
            shut_landings: Vec::new(),
        };
        s.signals();
        s
    }

    /// The scenario on the map of `world` (`tactics::tests::field_with`) instead; a lone mode's needs its solo points
    /// (`tactics::tests::solo_points`).
    pub(crate) fn play_on(&mut self, world: Arc<mapdata::World>) {
        self.tactics = tactics_of(world, self.view.mode);
        self.memo = Default::default();
    }

    fn place(&mut self, place: Place, team: u8, feet: Vec3, bot: bool) -> &mut PlaceView {
        while self.view.places.len() <= place {
            let n = self.view.places.len();
            self.view.places.push(PlaceView {
                place: n,
                side: Side::FIRST,
                part: crate::v026g::bots::side::Part::Whole,
                bot: false,
                present: false,
                alive: false,
                feet: Vec3::ZERO,
                yaw: 0.0,
                pitch: 0.0,
                velocity: [0.0, 0.0],
                keys: 0,
                health: 1.0,
                spawned: 0,
                kills: 0,
                deaths: 0,
                streak: 0,
                carried: Carried::Nothing,
                seen_at: 0,
                late_ms: 0,
                known_at: 0,
                quiet_steps: 0.0,
                capsule_crouched: false,
                seat_height_m: None,
                fix_feet: None,
                colliding_with_player: false,
                by_night: Default::default(),
            });
        }
        let p = &mut self.view.places[place];
        p.side = match self.view.mode {
            Mode::Teams(_) => Side::of_byte(team),
            Mode::Mission => Side::party(team),
            Mode::Lone(_) => Side::Lone(place),
        };
        p.bot = bot;
        p.present = true;
        p.alive = true;
        p.feet = feet;
        p
    }

    /// A bot at `place` of `team` standing at `feet`.
    /// A number of a play's tuning (a switch is 1.0).
    pub(super) fn number(&mut self, number: Num, value: f32) {
        self.tuning
            .plays
            .entry(number.kind())
            .or_insert_with(|| super::default_tuning(number.kind()))
            .numbers
            .insert(number.name().into(), value);
    }

    pub(crate) fn bot(&mut self, place: Place, team: u8, feet: Vec3) -> &mut PlaceView {
        self.place(place, team, feet, true)
    }

    /// A human at `place`.
    pub(crate) fn human(&mut self, place: Place, team: u8, feet: Vec3) -> &mut PlaceView {
        self.place(place, team, feet, false)
    }

    /// An enemy human at `place`, known to the bot as `source` says (or not
    /// at all with `None`).
    pub(super) fn enemy(
        &mut self,
        place: Place,
        team: u8,
        feet: Vec3,
        source: Option<Source>,
    ) -> &mut Self {
        self.place(place, team, feet, false);
        if let Some(source) = source {
            let now = self.view.clock;
            self.memory.update(
                &[Percept {
                    who: place,
                    at: feet,
                    error_m: 0.0,
                    time: now - 400,
                    source,
                    busy: false,
                }],
                now - 400,
                |_| 200,
                3_000,
                20_000,
            );
            self.memory.update(
                &[Percept {
                    who: place,
                    at: feet,
                    error_m: 0.0,
                    time: now,
                    source,
                    busy: false,
                }],
                now,
                |_| 200,
                3_000,
                20_000,
            );
        }
        self
    }

    pub(crate) fn battery(&mut self, state: BatteryState) -> &mut Self {
        self.view.batteries.push(state);
        self
    }

    pub(crate) fn container_count(&mut self, id: u8, batteries: usize) -> &mut Self {
        if let Some(c) = self.view.containers.iter_mut().find(|c| c.id == id) {
            c.batteries = batteries;
        }
        self
    }

    pub(super) fn time_left(&mut self, s: f32) -> &mut Self {
        self.view.time = MatchTime::before_the_end(s, 900.0);
        self.signals();
        self
    }

    /// Team 0's points and team 1's.
    pub(crate) fn points(&mut self, ours: u32, theirs: u32) -> &mut Self {
        self.view.standing.set_points([ours, theirs]);
        self.signals();
        self
    }

    /// The signals of team 0 as the view now has them, and the modifiers
    /// settled to them.
    pub(super) fn signals(&mut self) {
        let side = match self.view.mode {
            Mode::Teams(_) => Side::FIRST,
            Mode::Mission => Side::party(0),
            Mode::Lone(_) => Side::Lone(0),
        };
        self.sig = MatchSignals::read(&self.view, Scope::whole(side), 1e6, |_| false);
        for _ in 0..40 {
            self.mods.update(&self.sig, &self.tuning.mods);
        }
    }

    /// The context of the bot at `place`.
    pub(crate) fn cx(&self, place: Place) -> Ctx<'_> {
        Ctx {
            now: self.view.clock,
            view: &self.view,
            me: &self.view.places[place],
            bot: BotFacts {
                personality: &self.tuning.personalities[self.personality],
                skill: self.skill,
                weapon: self.weapon.or_else(|| {
                    WeaponKind::of_role(&self.tuning.personalities[self.personality].name)
                }),
                map_side: self.side,
                current: self.current,
                slot: self.slot,
                last_ran: &self.last_ran,
                duty: self.duty.as_ref(),
                at_peace: self.at_peace,
                in_scene: self.in_scene,
                resumes: None,
                hit_ms: self.hit_ms,
                errand: self.errand,
                withdrawal: self.withdrawal.as_ref(),
                ground: self.ground.as_ref(),
                hunters: &self.hunters,
                at_ease: self.at_ease,
                is_unarmed: self.is_unarmed,
                keeps_to_post: self.keeps_to_post,
                ducks: self.ducks,
                gaps: &self.gaps,
                partner: self.partner,
                paired: self.paired,
                pantry: &self.pantry,
                pools: self.pools,
                zone_armour: &self.zone_armour,
                no_way_to: &self.no_way_to,
                own_no_way_to: if self.no_ways_are_the_crews { &[] } else { &self.no_way_to },
                no_way: self.no_way,
                set_aside: &self.set_aside,
                failed_stands: &self.failed_stands,
                prowling: &self.prowling,
                at_stay: self.at_stay.as_deref(),
                use_pressed: self.use_pressed,
                dry: self.dry,
                hit: self.hit,
                ammo: self.ammo,
                hands: crate::v026g::bots::guns::HandTimes::default(),
                crossing: self.crossing,
                held_choke: self.held_choke,
                in_take: self.in_take,
                capture_arriving: self.capture_arriving,
                shut_landings: &self.shut_landings,
            },
            memory: &self.memory,
            team: &self.team,
            sig: &self.sig,
            mods: &self.mods,
            tactics: &self.tactics,
            tuning: &self.tuning,
            memo: &self.memo,
            lines: Default::default(),
            offers: Default::default(),
            grab: Default::default(),
        }
    }

    /// Every play's candidates for the bot at `place`, best first.
    pub(super) fn candidates(&self, place: Place) -> Vec<Candidate> {
        let mut out = Vec::new();
        candidates(&self.cx(place), &mut out);
        out.sort_by(|a, b| {
            b.rank
                .cmp(&a.rank)
                .then(b.score.get().total_cmp(&a.score.get()))
        });
        out
    }

    /// Runs a play from its start for `steps` steps of `ms` each, the bot
    /// moving straight to where each intent goes at `speed` m/s; returns
    /// the steps.
    pub(super) fn run(
        &mut self,
        place: Place,
        kind: PlayKind,
        target: TargetRef,
        steps: usize,
        ms: u32,
        speed: f32,
    ) -> Vec<Step> {
        let mut rng = crate::v026g::bots::rng::Rng::new(11);
        self.current = Some((kind, target, self.view.clock));
        let mut running = start(kind, target, self.slot, &self.cx(place), &mut rng);
        let mut out = Vec::new();
        for _ in 0..steps {
            let s = step(&mut running, target, &self.cx(place), &mut rng);
            let done = !matches!(s, Step::Continue(_));
            if let Step::Continue(Intent {
                go: Go::To { at, .. },
                ..
            }) = &s
            {
                let me = self.view.places[place].feet;
                let (dx, dz) = (at.x - me.x, at.z - me.z);
                let d = dx.hypot(dz);
                let reach = speed * ms as f32 / 1000.0;
                let t = if d <= reach { 1.0 } else { reach / d };
                self.view.places[place].feet = Vec3::new(me.x + dx * t, me.y, me.z + dz * t);
            }
            out.push(s);
            self.view.clock += ms;
            if done {
                break;
            }
        }
        out
    }
}

#[test]
fn late_denial_is_taken_behind_late_and_never_two_ahead() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.bot(0, 0, Vec3::new(30.0, 0.0, 30.0));
    s.container_count(1, 3).time_left(90.0).points(2, 3);
    let best = s.candidates(0);
    assert!(
        best.iter().any(|c| c.kind == PlayKind::LateDenial),
        "{best:#?}"
    );
    s.points(5, 3);
    assert!(
        s.candidates(0)
            .iter()
            .all(|c| c.kind != PlayKind::LateDenial)
    );
    s.points(2, 3).time_left(600.0);
    assert!(
        s.candidates(0)
            .iter()
            .all(|c| c.kind != PlayKind::LateDenial)
    );
}

#[test]
fn late_denial_goes_there_steals_and_drops() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.bot(0, 0, Vec3::new(60.0, 0.0, 30.0));
    s.container_count(1, 2).time_left(90.0).points(2, 3);
    let steps = s.run(
        0,
        PlayKind::LateDenial,
        TargetRef::Container(1),
        40,
        300,
        3.5,
    );
    let pressed: u32 = steps
        .iter()
        .filter_map(|s| match s {
            Step::Continue(intent) => Some(intent.press),
            _ => None,
        })
        .fold(0, |a, b| a | b);
    assert_ne!(pressed & crate::v026g::drive::key::USE, 0, "{steps:?}");
    // It never takes more than its tries of use when nothing comes of it.
    let uses = steps
        .iter()
        .filter(|s| matches!(s, Step::Continue(i) if i.press & crate::v026g::drive::key::USE != 0))
        .count();
    assert!(uses <= 4, "{uses}");
    assert!(
        matches!(steps.last(), Some(Step::Failed(_))),
        "{:?}",
        steps.last()
    );
}

/// A dry bot (nothing to fire) takes no play that seeks a fight: no hunt
/// of the last enemy; it still collects a battery and roams.
#[test]
fn a_dry_bot_takes_no_fight_play_and_still_collects() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    s.enemy(1, 1, Vec3::new(60.0, 0.0, 30.0), Some(Source::Heard));
    s.view.standing.set_can_respawn([true, false]);
    assert_eq!(s.candidates(0)[0].kind, PlayKind::Hunt);
    s.dry = true;
    let best = s.candidates(0);
    assert!(best.iter().all(|c| !c.kind.seeks_fight()), "{best:#?}");
    let mut b = Scenario::field(Mode::Teams(TeamMode::Batteries));
    b.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    b.battery(BatteryState::Free(Vec3::new(30.0, 0.0, 35.0)));
    b.dry = true;
    let best = b.candidates(0);
    assert_eq!(best[0].kind, PlayKind::Collect, "{best:#?}");
    assert!(best.iter().any(|c| c.kind == PlayKind::Roam));
}

#[test]
fn collect_fetches_a_known_battery_and_roam_heads_for_an_exit() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    s.battery(BatteryState::Free(Vec3::new(30.0, 0.0, 35.0)));
    let best = s.candidates(0);
    assert_eq!(best[0].kind, PlayKind::Collect, "{best:#?}");
    assert!(best.iter().any(|c| c.kind == PlayKind::Roam));
    let at = Vec3::new(30.0, 0.0, 35.0);
    let steps = s.run(0, PlayKind::Collect, TargetRef::Battery(0), 60, 300, 3.5);
    // [take.press_on_meet] At the battery the play stands looking at it and asks the drive for USE on every tick the view
    // ray meets the box (`drive::press_on_meet`); it presses nothing itself. This scenario runs no drive, so no press is
    // made and the take ends unpressed: the test checks the ask, the drive's own tests check the presses.
    assert!(
        steps.iter().any(|s| matches!(s, Step::Continue(i)
            if matches!(i.go, Go::Stay) && matches!(i.look, Look::Use(_)) && i.use_on_meet == Some(UseOn::Battery(at)))),
        "{steps:?}"
    );
    assert!(
        steps.iter().all(
            |s| !matches!(s, Step::Continue(i) if i.press & crate::v026g::drive::key::USE != 0)
        ),
        "{steps:?}"
    );
    let feet = s.view.places[0].feet;
    assert!(
        feet.distance_xz(at) <= crate::v026g::bots::tactics::BATTERY_USE_REACH_M,
        "{feet:?}"
    );
}


/// One teammate covers one threat: two threats he alone sees leave one
/// free; a second teammate for the other covers both; a teammate who
/// sees both and one who sees one are matched so both are covered.
#[test]
fn each_threat_needs_a_teammate_of_his_own() {
    assert_eq!(cover_each(&[]), None);
    assert_eq!(cover_each(&[vec![]]), Some(0));
    assert_eq!(cover_each(&[vec![true]]), None);
    assert_eq!(cover_each(&[vec![true], vec![true]]), Some(1));
    assert_eq!(cover_each(&[vec![true, false], vec![false, true]]), None);
    assert_eq!(cover_each(&[vec![true, true], vec![true, false]]), None);
    assert_eq!(cover_each(&[vec![false, false], vec![true, true]]), Some(0));
}

/// What `FriendsNearTarget` counts for a slot's holder and for a teammate
/// who would take it (a Cut at one point): living teammates within 25 m of
/// the target, the bot itself not counted, the dead, the absent and the
/// enemies not counted. So each of the two counts the other when the other
/// is near the target: the holder standing at it makes the claimant's
/// count one higher, and a claimant already near it makes the holder's one
/// higher. Who is near the target, not how crowded it will be once the
/// slot has changed hands, decides that difference (`team::takes_held`
/// compares the two without it).
#[test]
fn friends_near_a_held_target_count_the_other_contender() {
    let at = Vec3::new(20.0, 0.0, 10.0);
    let target = TargetRef::Point(at);
    let friends = |s: &Scenario, place| {
        s.cx(place)
            .input(Input::FriendsNearTarget, PlayKind::Cut, target)
    };
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    // A third teammate near the target; a dead one and an absent one at it;
    // an enemy at it.
    s.bot(2, 0, Vec3::new(25.0, 0.0, 10.0));
    s.bot(3, 0, at).alive = false;
    s.bot(4, 0, at).present = false;
    s.enemy(5, 1, at, None);
    // The holder at the target, the claimant 40 m off.
    s.bot(0, 0, at);
    s.bot(1, 0, Vec3::new(60.0, 0.0, 10.0));
    assert_eq!(friends(&s, 0), 1.0, "the holder: the third teammate");
    assert_eq!(friends(&s, 1), 2.0, "the claimant: the holder, the third");
    // The holder still on its way, the claimant near the target.
    s.view.places[0].feet = Vec3::new(60.0, 0.0, 10.0);
    s.view.places[1].feet = Vec3::new(22.0, 0.0, 10.0);
    assert_eq!(friends(&s, 0), 2.0, "the holder: the claimant, the third");
    assert_eq!(friends(&s, 1), 1.0, "the claimant: the third");
    // Both near it: each counts the other.
    s.view.places[0].feet = at;
    assert_eq!(friends(&s, 0), 2.0);
    assert_eq!(friends(&s, 1), 2.0);
}

/// design-p1c §3 (`threat.concede`): an objective play aimed into a conceded area (or like the last failed try there)
/// is weighed (item 13: never refused), while a roam play is not refused; the same line not conceded, or the switch off,
/// changes nothing.
#[test]
fn a_conceded_area_weighs_the_objective() {
    use crate::v026g::bots::threat::{HeldLine, Picture};
    use crate::v026g::bots::tuning::Concede;
    let battery = Vec3::new(30.0, 0.0, 35.0);
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    // Late enough for a try 40 s before.
    s.view.clock = s.view.clock.max(60_000);
    s.tuning.threat.concede = Some(Concede::default());
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    s.battery(BatteryState::Free(battery));
    let collect = |s: &Scenario| {
        s.candidates(0)
            .into_iter()
            .find(|c| c.kind == PlayKind::Collect && c.target == TargetRef::Battery(0))
            .map(|c| c.score.get())
    };
    let roam = |s: &Scenario| s.cx(0).candidate(PlayKind::Roam, TargetRef::Point(battery), None).map(|c| c.score.get());
    let clear = collect(&s).expect("a Collect of the battery");
    let roam_clear = roam(&s).expect("a Roam to the battery's place");
    // A shooter 15 m past the battery killed a bot by it: his lane runs over the battery.
    let line = HeldLine::for_test(7, 15, Vec3::new(40.0, 0.0, 46.0), &[battery], Some(s.view.clock));
    assert!(line.covers(battery));
    s.team.orders.threat = Arc::new(Picture { held: vec![line.clone()], ..Picture::default() });
    assert_eq!(collect(&s), Some(clear), "held, not conceded");
    assert_eq!(roam(&s), Some(roam_clear));
    let concede = crate::v026g::bots::concede::Offers { conceded: vec![7], tried: Vec::new() };
    s.team.orders.threat = Arc::new(Picture { held: vec![line.clone()], concede, ..Picture::default() });
    let weighed = collect(&s).expect("weighed, not refused");
    assert!((weighed - clear * Concede::default().objective_weight()).abs() < 1e-4, "{weighed} vs {clear}");
    assert_eq!(roam(&s), Some(roam_clear), "objectives only");
    // Tried, not conceded: his last victim died on this lane 10 s ago, so the Collect is weighed; 40 s after, it differs
    // by its time.
    let now = s.view.clock;
    let last = crate::v026g::bots::concede::Try {
        kind: crate::v026g::bots::concede::TryKind::Peek,
        bearing: crate::v026g::bots::geom::compass_deg(line.at, battery),
        at: now.saturating_sub(10_000),
    };
    let concede = crate::v026g::bots::concede::Offers { conceded: Vec::new(), tried: vec![(7, last)] };
    s.team.orders.threat = Arc::new(Picture { held: vec![line.clone()], concede, ..Picture::default() });
    assert_eq!(roam(&s), Some(roam_clear));
    assert!(collect(&s).is_some_and(|w| (w - weighed).abs() < 1e-4));
    let concede = crate::v026g::bots::concede::Offers { conceded: Vec::new(), tried: vec![(7, crate::v026g::bots::concede::Try { at: now.saturating_sub(40_000), ..last })] };
    s.team.orders.threat = Arc::new(Picture { held: vec![line.clone()], concede, ..Picture::default() });
    assert_eq!(collect(&s), Some(clear), "30 s past it");
    assert_eq!(roam(&s), Some(roam_clear));
    // Off: as it was.
    s.tuning.threat.concede = None;
    assert_eq!(collect(&s), Some(clear));
    assert_eq!(roam(&s), Some(roam_clear));
}

/// #25b (`threat.sniper_memory`): a remembered sniper's lanes on the straight way to a battery score its Collect down by
/// the metres in them, never under the floor; with the switch off, or the bot carrying, the score is as it was.
#[test]
fn a_remembered_snipers_lanes_on_the_way_score_an_objective_down_not_out() {
    use crate::v026g::bots::threat::Picture;
    use crate::v026g::bots::tuning::SniperMemory;
    let battery = Vec3::new(30.0, 0.0, 35.0);
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    // The scenarios start from every switch off (`Tuning::all_off`): the memory on, as by default.
    s.tuning.threat.sniper_memory = Some(SniperMemory::default());
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    s.battery(BatteryState::Free(battery));
    let collect = |s: &Scenario| {
        s.candidates(0)
            .into_iter()
            .find(|c| c.kind == PlayKind::Collect && c.target == TargetRef::Battery(0))
            .map(|c| c.score.get())
    };
    let clear = collect(&s).expect("a Collect of the battery");
    // His lanes see the whole field.
    let regions: Vec<u32> = (0..s.tactics.regions().len() as u32).collect();
    s.team.orders.threat = Arc::new(Picture { sniper_regions: regions, ..Picture::default() });
    let way = s.cx(0).sniper_way_m(battery);
    assert!(way > 25.0 && way <= Vec3::new(10.0, 0.0, 10.0).distance_xz(battery) + 0.01, "{way}");
    let down = collect(&s).expect("scored down, not out");
    let weight = SniperMemory::default().way_weight(way);
    assert!((0.5..1.0).contains(&weight));
    assert!((down - clear * weight).abs() < 1e-4, "{down} vs {clear} x {weight}");
    // Off: as it was.
    let mut off = s.tuning.clone();
    off.threat.sniper_memory = None;
    let tuning = std::mem::replace(&mut s.tuning, off);
    assert_eq!(collect(&s), Some(clear));
    s.tuning = tuning;
    assert_eq!(SniperMemory::default().way_weight(500.0), 0.5, "a cost, never a block");
    assert_eq!(SniperMemory::default().way_weight(0.0), 1.0);
}

#[test]
fn tdm_behind_late_does_not_zero_holds_or_penalize_holding_when_behind_holds_is_on() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s.tuning.tdm = Tuning::default().tdm;
    assert!(s.tuning.tdm.behind_holds.is_some());
    s.bot(0, 0, Vec3::new(20.0, 0.0, 20.0));
    s.bot(2, 0, Vec3::new(25.0, 0.0, 20.0));
    s.enemy(1, 1, Vec3::new(50.0, 0.0, 30.0), Some(Source::Seen));
    // 60%+ match time gone and 5 tickets behind: BehindLate >= 0.8 and aggression high.
    s.view.time = MatchTime::before_the_end(250.0, 900.0);
    s.view.standing.set_points([10, 15]);
    s.sig = MatchSignals::read_full_at(
        &s.view,
        Scope::FIRST,
        1e6,
        |_| false,
        s.tuning.gap_full(s.view.mode.into()),
    );
    assert!(s.sig.behind_late() >= 0.8, "behind_late={}", s.sig.behind_late());
    s.mods.aggression = 0.95;

    let cx = s.cx(0);
    // `not_behind_late` evaluates to 1.0 in TDM instead of 0.0.
    let nbl_in = cx.input(Input::BehindLate, PlayKind::Crossfire, TargetRef::Place(1));
    assert_eq!(nbl_in, 0.0);
    assert_eq!(considerations::not_behind_late().eval(nbl_in).get(), 1.0);
    // `holding()` bypasses the behind aggression penalty (clamped at even-match 0.5) when `tdm.behind_holds` is on.
    let hold_aggr = cx.input(Input::Aggression, PlayKind::Crossfire, TargetRef::Place(1));
    assert_eq!(hold_aggr, 0.5);
    assert!((considerations::holding().eval(hold_aggr).get() - 0.85).abs() < 1e-5);
    // Pushing plays like Flank still receive the high aggression.
    assert_eq!(cx.input(Input::Aggression, PlayKind::Flank, TargetRef::Place(1)), 0.95);
    // Hold plays (Crossfire, HoldExit, Cut) survive candidate scoring instead of being deleted.
    let cands = s.candidates(0);
    assert!(
        cands.iter().any(|c| matches!(c.kind, PlayKind::Crossfire | PlayKind::HoldExit)),
        "expected TDM hold candidates when behind late: {cands:#?}"
    );
    // In Batteries mode, `BehindLate` still zeroes `not_behind_late()` as designed.
    let mut b = Scenario::field(Mode::Teams(TeamMode::Batteries));
    b.bot(0, 0, Vec3::new(20.0, 0.0, 20.0));
    b.time_left(100.0).points(0, 3);
    let b_in = b.cx(0).input(Input::BehindLate, PlayKind::Crossfire, TargetRef::Point(Vec3::new(40.0, 0.0, 30.0)));
    assert!(b_in >= 0.8, "batteries behind_late={b_in}");
    assert_eq!(considerations::not_behind_late().eval(b_in).get(), 0.0);
}

#[test]
fn lone_into_cued_exempts_threat_spot_jobs() {
    use crate::v026g::bots::threat::{HeldLine, Picture};
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s.tuning.threat.no_lone_m = Some(10.0);
    s.bot(0, 0, Vec3::new(10.0, 0.0, 20.0));
    s.enemy(15, 1, Vec3::new(40.0, 0.0, 20.0), Some(Source::Seen));
    let mut line = HeldLine::for_test(7, 15, Vec3::new(40.0, 0.0, 20.0), &[Vec3::new(10.0, 0.0, 20.0)], Some(s.view.clock));
    line.kills = 2;
    s.team.orders.threat = Arc::new(Picture { held: vec![line], ..Picture::default() });
    let cx = s.cx(0);
    // Solo counter-play aimed at his place is still suppressed when alone.
    assert!(cx.lone_into_cued(PlayKind::PairUp, TargetRef::Place(15)));
    assert!(cx.lone_into_cued(PlayKind::Flank, TargetRef::Place(15)));
    // K2 team threat jobs targeting ThreatSpot are exempt.
    assert!(!cx.lone_into_cued(PlayKind::Flank, TargetRef::ThreatSpot(7)));
    assert!(!cx.lone_into_cued(PlayKind::Crossfire, TargetRef::ThreatSpot(7)));
}

#[test]
fn lane_goal_weight_skips_set_aside_alternative_battery() {
    use crate::v026g::bots::know::KnownBattery;
    use crate::v026g::bots::threat::{HeldLine, Picture};
    use crate::v026g::bots::view::BatteryState;
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.tuning.threat.lane_goal_weight = Some(0.4);
    s.bot(0, 0, Vec3::new(15.0, 0.0, 20.0));
    let bat0 = Vec3::new(30.0, 0.0, 20.0); // in held line lanes
    let bat1 = Vec3::new(25.0, 0.0, 35.0); // safe outside held line lanes
    s.view.batteries = vec![BatteryState::Free(bat0), BatteryState::Free(bat1)];
    s.team.set_battery(0, Some(KnownBattery { at: bat0, time: s.view.clock, hud: false }));
    s.team.set_battery(1, Some(KnownBattery { at: bat1, time: s.view.clock, hud: false }));
    let mut line = HeldLine::for_test(7, 15, Vec3::new(55.0, 0.0, 20.0), &[bat0], Some(s.view.clock));
    line.kills = 2;
    s.team.orders.threat = Arc::new(Picture { held: vec![line], ..Picture::default() });
    assert_eq!(s.cx(0).lane_goal_weight(PlayKind::Collect, TargetRef::Battery(0)), 0.4);

    // Once safe alternative bat1 is set_aside(Collect), Collect on bat0 must NOT be penalized.
    let aside = [(PlayKind::Collect, TargetRef::Battery(1), s.view.clock + 10_000)];
    let mut cx = s.cx(0);
    cx.bot.set_aside = &aside;
    assert_eq!(cx.lane_goal_weight(PlayKind::Collect, TargetRef::Battery(0)), 1.0);
}

/// The list of the plays and their table: `ALL` is the enum's order, each row is its kind's, and each fact holds for these plays
/// and no other.
#[test]
fn the_table_answers_for_every_play() {
    use PlayKind::*;
    for (k, kind) in PlayKind::ALL.into_iter().enumerate() {
        assert_eq!(kind as usize, k);
        assert_eq!(PLAYS[k].kind, kind);
    }
    let of = |fact: fn(PlayKind) -> bool| PlayKind::ALL.into_iter().filter(|&kind| fact(kind)).collect::<Vec<_>>();
    assert_eq!(of(|k| k.family() == Family::Hold), [Ambush, Crossfire, HoldExit, GuardLead, Cut]);
    assert_eq!(of(|k| k.family() == Family::Push), [Intercept, LateDenial, Trade, Hunt, Breach, Prowl]);
    assert_eq!(of(|k| k.family() == Family::Sneak), [Sneak, Flank, Raid]);
    assert_eq!(of(|k| k.family() == Family::Support), [Escort, CoverHuman, PairUp, Buddy]);
    assert_eq!(of(|k| k.family() == Family::None), [Roam, Collect, Retreat, Heal, Station, Resupply, TrapSpot, Capture, Contest, Grab, Evade, Strike, Bring, Sentry, LookInto, Round, Follow, Lead, Carry, Shelter]);
    assert_eq!(
        of(PlayKind::seeks_fight),
        [Ambush, Intercept, Flank, Crossfire, PairUp, HoldExit, GuardLead, Trade, Hunt, Cut, Breach, Contest, Prowl]
    );
    assert_eq!(of(PlayKind::holds_angle), [Ambush, Crossfire, HoldExit, GuardLead, Cut]);
    assert_eq!(of(PlayKind::takes_post), [Crossfire, HoldExit, Cut]);
    assert_eq!(of(PlayKind::keeps_alive), [Retreat, Heal, Evade, Shelter]);
    assert_eq!(of(PlayKind::attacks_container), [Sneak, LateDenial, Raid]);
    assert_eq!(of(|k| k.play().needs == Has::Itself), [Roam, Heal, TrapSpot, Grab, Evade, Strike, Prowl, Sentry, LookInto, Round, Follow, Lead, Carry, Shelter]);
    assert_eq!(of(|k| k.play().needs == Has::Mates), [Intercept, Flank, Crossfire, CoverHuman, PairUp, Trade, Buddy, Breach]);
}

/// A party's bot is offered what needs its mates, and nothing that needs a base.
#[test]
fn a_partys_bot_is_offered_what_its_mates_make_possible() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s.bot(0, 0, Vec3::new(60.0, 0.0, 30.0)).side = Side::party(1);
    s.bot(1, 0, Vec3::new(20.0, 0.0, 30.0)).side = Side::party(1);
    (s.partner, s.side) = (Some(0), None);
    let needs: Vec<Has> = s.candidates(1).iter().map(|candidate| candidate.kind.play().needs).collect();
    assert!(needs.contains(&Has::Mates) && !needs.contains(&Has::Base), "{needs:?}");
}
