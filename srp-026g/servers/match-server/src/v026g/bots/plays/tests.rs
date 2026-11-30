//! A scenario builder for the plays' tests (`player_bots_research.md` B8
//! point 2): a small map, places on it, the knowledge and signals a play
//! reads, and a [`Ctx`] over them. Each play's tests live in its own file
//! and build on this.
//!
//! ```ignore
//! let mut s = Scenario::field(Mode::Batteries);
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
use crate::v026g::bots::know::{Percept, Source, TeamKnowledge};
use crate::v026g::bots::signals::{MatchSignals, Mods};
use crate::v026g::bots::tactics::Tactics;
use crate::v026g::bots::tuning::Tuning;
use crate::v026g::bots::view::{BatteryState, ContainerView, MatchView, Mode, PlaceView};

/// A match in miniature for one play's test.
pub struct Scenario {
    pub view: MatchView,
    pub memory: Memory,
    pub team: TeamKnowledge,
    pub sig: MatchSignals,
    pub mods: Mods,
    pub tactics: Tactics,
    pub tuning: Tuning,
    /// `Ctx::memo`: a test that changes `tactics` after a question asked
    /// makes it anew.
    pub memo: super::memo::Memo,
    pub side: Option<i32>,
    pub current: Option<(PlayKind, TargetRef, u32)>,
    /// The slot `run` starts the play with (the assignment's).
    pub slot: Option<SlotKey>,
    pub last_ran: Vec<(PlayKind, u32)>,
    pub partner: Option<Place>,
    /// Whether the partner has it for partner too (`BotFacts::paired`).
    pub paired: bool,
    pub personality: usize,
    /// The kind of the bot's weapon 1; none: its personality's name as a role.
    pub weapon: Option<WeaponKind>,
    /// `BotFacts::weapons`: every place's weapon 1 as the match knows it.
    pub weapons: Vec<Option<WeaponKind>>,
    pub medkits_used: u8,
    pub pantry: Pantry,
    pub pools: Option<Pools>,
    pub zone_armour: std::sync::Arc<crate::v026g::bots::zone_cost::ZoneArmour>,
    pub no_way_to: Vec<(Vec3, u32)>,
    pub dry: bool,
    /// `BotFacts::hit` (item 15).
    pub hit: Option<crate::v026g::bots::concede::Hit>,
    /// `BotFacts::ammo`.
    pub ammo: crate::v026g::bots::guns::Ammo,
    /// `BotFacts::failed_stands`.
    pub failed_stands: Vec<super::collect::FailedStand>,
    /// `BotFacts::world_feet`.
    pub world_feet: Option<(Vec3, u32)>,
    /// `BotFacts::use_pressed`.
    pub use_pressed: Option<(Vec3, u32)>,
    /// `BotFacts::crossing`.
    pub crossing: Option<Vec3>,
    pub held_choke: Option<(Place, Vec3, u32)>,
    /// [A320] `BotFacts::route_left_m`.
    pub route_left_m: Option<f32>,
    /// [A320] `BotFacts::route_total_m`.
    pub route_total_m: Option<f32>,
}

impl Scenario {
    /// The 80 x 40 m field of `tactics::tests::field` (side 0 spawns at
    /// x = 5, side 1 at x = 75, a wall across x = 40 up to z = 25), with
    /// a container of team 0 at (12, 0, 30) and of team 1 at (68, 0, 30),
    /// at 600 s left of 900. The batteries a test places are known to the
    /// bot (the battery cheat on); the fair battery knowledge has its own
    /// tests (`collect`, `know`, `sense`).
    pub fn field(mode: Mode) -> Self {
        // The two containers have their use boxes (a metre over each), as
        // the maps' do.
        let world = crate::v026g::bots::tactics::tests::field_with(|map| {
            for (id, team, x) in [(0, 0, 12.0), (1, 1, 68.0)] {
                let position = Vec3::new(x, 0.0, 30.0);
                map.containers.push(mapdata::Container {
                    position,
                    team,
                    id,
                    use_shapes: vec![mapdata::Shape {
                        kind: mapdata::ShapeKind::Box,
                        center: position + Vec3::new(0.0, 1.0, 0.0),
                        rotation: mapdata::Rotation::IDENTITY,
                        half: Vec3::new(1.0, 0.85, 0.65),
                    }],
                });
            }
        });
        let tactics = Tactics::new(world, 1.0);
        let view = MatchView {
            clock: 300_000,
            mode,
            time_left_s: 600.0,
            total_s: 900.0,
            points: [0, 0],
            places: Vec::new(),
            batteries: Vec::new(),
            marks: vec![],
            containers: vec![
                ContainerView {
                    id: 0,
                    team: 0,
                    at: Vec3::new(12.0, 0.0, 30.0),
                    batteries: 0,
                },
                ContainerView {
                    id: 1,
                    team: 1,
                    at: Vec3::new(68.0, 0.0, 30.0),
                    batteries: 0,
                },
            ],
            sounds: Vec::new(),
            deaths: Vec::new(),
            world_time: 299_000,
            can_respawn: [true, true],
            next_battery: None,
            grenades: Vec::new(),
            smoke: Default::default(),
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
            side: Some(0),
            current: None,
            slot: None,
            last_ran: Vec::new(),
            partner: None,
            paired: true,
            personality: 0,
            weapon: None,
            weapons: Vec::new(),
            medkits_used: 0,
            pantry: Pantry::standard(),
            pools: None,
            zone_armour: Default::default(),
            no_way_to: Vec::new(),
            dry: false,
            hit: None,
            ammo: Default::default(),
            failed_stands: Vec::new(),
            world_feet: None,
            use_pressed: None,
            crossing: None,
            held_choke: None,
            route_left_m: None,
            route_total_m: None,
        };
        s.signals();
        s
    }

    fn place(&mut self, place: Place, team: u8, feet: Vec3, bot: bool) -> &mut PlaceView {
        while self.view.places.len() <= place {
            let n = self.view.places.len();
            self.view.places.push(PlaceView {
                place: n,
                team: 0,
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
                carrying: None,
                seen_at: 0,
                late_ms: 0,
                known_at: 0,
                quiet_steps: 0.0,
            });
        }
        let p = &mut self.view.places[place];
        p.team = team;
        p.bot = bot;
        p.present = true;
        p.alive = true;
        p.feet = feet;
        p
    }

    /// A bot at `place` of `team` standing at `feet`.
    /// A number of a play's tuning (a switch is 1.0).
    pub fn number(&mut self, kind: PlayKind, name: &str, value: f32) {
        self.tuning
            .plays
            .entry(kind)
            .or_insert_with(|| super::default_tuning(kind))
            .numbers
            .insert(name.into(), value);
    }

    pub fn bot(&mut self, place: Place, team: u8, feet: Vec3) -> &mut PlaceView {
        self.place(place, team, feet, true)
    }

    /// A human at `place`.
    pub fn human(&mut self, place: Place, team: u8, feet: Vec3) -> &mut PlaceView {
        self.place(place, team, feet, false)
    }

    /// An enemy human at `place`, known to the bot as `source` says (or not
    /// at all with `None`).
    pub fn enemy(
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

    pub fn battery(&mut self, state: BatteryState) -> &mut Self {
        self.view.batteries.push(state);
        self
    }

    pub fn container_count(&mut self, id: u8, batteries: usize) -> &mut Self {
        if let Some(c) = self.view.containers.iter_mut().find(|c| c.id == id) {
            c.batteries = batteries;
        }
        self
    }

    pub fn time_left(&mut self, s: f32) -> &mut Self {
        self.view.time_left_s = s;
        self.signals();
        self
    }

    /// Team 0's points and team 1's.
    pub fn points(&mut self, ours: u32, theirs: u32) -> &mut Self {
        self.view.points = [ours, theirs];
        self.signals();
        self
    }

    /// The signals of team 0 as the view now has them, and the modifiers
    /// settled to them.
    pub fn signals(&mut self) {
        self.sig = MatchSignals::read(&self.view, 0, 1e6, |_| false);
        for _ in 0..40 {
            self.mods.update(&self.sig, &self.tuning.mods);
        }
    }

    /// The context of the bot at `place`.
    pub fn cx(&self, place: Place) -> Ctx<'_> {
        Ctx {
            now: self.view.clock,
            view: &self.view,
            me: &self.view.places[place],
            bot: BotFacts {
                personality: &self.tuning.personalities[self.personality],
                // [fix-team 5] The skill where every advanced tactic is as today.
                skill: 0.6,
                weapon: self.weapon.or_else(|| {
                    WeaponKind::of_role(&self.tuning.personalities[self.personality].name)
                }),
                weapons: &self.weapons,
                side: self.side,
                current: self.current,
                last_ran: &self.last_ran,
                partner: self.partner,
                paired: self.paired,
                medkits_used: self.medkits_used,
                pantry: &self.pantry,
                pools: self.pools,
                zone_armour: &self.zone_armour,
                no_way_to: &self.no_way_to,
                set_aside: &[],
                failed_stands: &self.failed_stands,
                world_feet: self.world_feet,
                use_pressed: self.use_pressed,
                dry: self.dry,
                hit: self.hit,
                ammo: self.ammo,
                crossing: self.crossing,
                held_choke: self.held_choke,
                route_left_m: self.route_left_m,
                route_total_m: self.route_total_m,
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
        }
    }

    /// Every play's candidates for the bot at `place`, best first.
    pub fn candidates(&self, place: Place) -> Vec<Candidate> {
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
    pub fn run(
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

/// The Arc type the field map comes in, for tests that need it.
pub type Shared<T> = Arc<T>;

#[test]
fn late_denial_is_taken_behind_late_and_never_two_ahead() {
    let mut s = Scenario::field(Mode::Batteries);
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
    let mut s = Scenario::field(Mode::Batteries);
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
    let mut s = Scenario::field(Mode::TeamDeathmatch);
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    s.enemy(1, 1, Vec3::new(60.0, 0.0, 30.0), Some(Source::Heard));
    s.view.can_respawn = [true, false];
    assert_eq!(s.candidates(0)[0].kind, PlayKind::Hunt);
    s.dry = true;
    let best = s.candidates(0);
    assert!(best.iter().all(|c| !c.kind.seeks_fight()), "{best:#?}");
    let mut b = Scenario::field(Mode::Batteries);
    b.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    b.battery(BatteryState::Free(Vec3::new(30.0, 0.0, 35.0)));
    b.dry = true;
    let best = b.candidates(0);
    assert_eq!(best[0].kind, PlayKind::Collect, "{best:#?}");
    assert!(best.iter().any(|c| c.kind == PlayKind::Roam));
}

#[test]
fn collect_fetches_a_known_battery_and_roam_heads_for_an_exit() {
    let mut s = Scenario::field(Mode::Batteries);
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    s.battery(BatteryState::Free(Vec3::new(30.0, 0.0, 35.0)));
    let best = s.candidates(0);
    assert_eq!(best[0].kind, PlayKind::Collect, "{best:#?}");
    assert!(best.iter().any(|c| c.kind == PlayKind::Roam));
    let steps = s.run(0, PlayKind::Collect, TargetRef::Battery(0), 60, 300, 3.5);
    assert!(
        steps.iter().any(
            |s| matches!(s, Step::Continue(i) if i.press & crate::v026g::drive::key::USE != 0)
        ),
        "{steps:?}"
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
    let mut s = Scenario::field(Mode::Batteries);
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

/// design-p1c §3 (`threat.concede`): a play aimed into a conceded area is refused when it is a fight or roam play and
/// weighed when it is the objective's (item 13: never refused); the same line not conceded, or the switch off, changes
/// nothing.
#[test]
fn a_conceded_area_refuses_a_roam_into_it_and_weighs_the_objective() {
    use crate::v026g::bots::threat::{HeldLine, Picture};
    use crate::v026g::bots::tuning::{Concede, RefuseFights};
    let battery = Vec3::new(30.0, 0.0, 35.0);
    let mut s = Scenario::field(Mode::Batteries);
    // Late enough for a try 40 s before.
    s.view.clock = s.view.clock.max(60_000);
    // With the fight side (off in the default).
    s.tuning.threat.concede = Some(Concede { refuse_fights: Some(RefuseFights::default()), ..Concede::default() });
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
    s.team.threat = Arc::new(Picture { held: vec![line.clone()], ..Picture::default() });
    assert_eq!(collect(&s), Some(clear), "held, not conceded");
    assert_eq!(roam(&s), Some(roam_clear));
    let concede = crate::v026g::bots::concede::Offers { conceded: vec![7], tried: Vec::new() };
    s.team.threat = Arc::new(Picture { held: vec![line.clone()], concede, ..Picture::default() });
    let weighed = collect(&s).expect("weighed, not refused");
    assert!((weighed - clear * Concede::default().objective_weight()).abs() < 1e-4, "{weighed} vs {clear}");
    assert_eq!(roam(&s), None, "a roam into his lane is refused");
    // Tried, not conceded: his last victim died on this lane 10 s ago, so a roam into it is like the last try and refused,
    // the Collect weighed; 40 s after, it differs by its time.
    let now = s.view.clock;
    let last = crate::v026g::bots::concede::Try {
        kind: crate::v026g::bots::concede::TryKind::Peek,
        bearing: crate::v026g::bots::concede::bearing(line.at, battery),
        at: now.saturating_sub(10_000),
    };
    let concede = crate::v026g::bots::concede::Offers { conceded: Vec::new(), tried: vec![(7, last)] };
    s.team.threat = Arc::new(Picture { held: vec![line.clone()], concede, ..Picture::default() });
    assert_eq!(roam(&s), None, "like the last try");
    assert!(collect(&s).is_some_and(|w| (w - weighed).abs() < 1e-4));
    let concede = crate::v026g::bots::concede::Offers { conceded: Vec::new(), tried: vec![(7, crate::v026g::bots::concede::Try { at: now.saturating_sub(40_000), ..last })] };
    s.team.threat = Arc::new(Picture { held: vec![line.clone()], concede, ..Picture::default() });
    assert_eq!(roam(&s), Some(roam_clear), "30 s past it");
    // [A256 P1] The fight side off: conceded, the roam is not refused and the Collect still weighed.
    let concede = crate::v026g::bots::concede::Offers { conceded: vec![7], tried: Vec::new() };
    s.team.threat = Arc::new(Picture { held: vec![line.clone()], concede, ..Picture::default() });
    s.tuning.threat.concede = Some(Concede::default());
    assert_eq!(roam(&s), Some(roam_clear), "objectives only");
    assert!(collect(&s).is_some_and(|w| (w - weighed).abs() < 1e-4));
    // Off: as it was.
    s.tuning.threat.concede = None;
    assert_eq!(collect(&s), Some(clear));
    assert_eq!(roam(&s), Some(roam_clear));
}

/// design-p1c item 15 (`threat.concede.lone_peek`): a lone bot hit lately by a held spot's shooter is refused a roam back into
/// the lane it was hit from; with a mate within 10 m, or 12 s after the hit, or from another side, it goes.
#[test]
fn a_lone_bot_hit_from_a_lane_makes_no_second_peek_into_it() {
    use crate::v026g::bots::concede::Hit;
    use crate::v026g::bots::threat::{HeldLine, Picture};
    use crate::v026g::bots::tuning::{Concede, LonePeek, RefuseFights};
    let mut s = Scenario::field(Mode::Batteries);
    s.view.clock = s.view.clock.max(60_000);
    // Off by default (its bench: `Concede::lone_peek`); on here, with the fight side it refuses through.
    s.tuning.threat.concede = Some(Concede { lone_peek: Some(LonePeek::default()), refuse_fights: Some(RefuseFights::default()), ..Concede::default() });
    let me = Vec3::new(10.0, 0.0, 10.0);
    s.bot(0, 0, me);
    // His spot 25 m east of the bot; he killed someone 10 m north of the bot (a held line, nothing conceded or tried).
    let spot = Vec3::new(35.0, 0.0, 10.0);
    let lane = Vec3::new(14.0, 0.0, 10.0);
    let line = HeldLine::for_test(7, 15, spot, &[Vec3::new(12.0, 0.0, 10.0)], Some(s.view.clock));
    assert!(line.covers(lane));
    s.team.threat = Arc::new(Picture { held: vec![line], ..Picture::default() });
    let roam = |s: &Scenario| s.cx(0).candidate(PlayKind::Roam, TargetRef::Point(lane), None).map(|c| c.score.get());
    let clear = roam(&s).expect("no hit: a roam into his lane");
    let now = s.view.clock;
    s.hit = Some(Hit { shooter_at: spot, from: me, at: now - 2_000 });
    assert_eq!(roam(&s), None, "hit 2 s ago from that lane, alone");
    s.hit = Some(Hit { shooter_at: spot, from: me, at: now - 13_000 });
    assert_eq!(roam(&s), Some(clear), "13 s after the hit");
    s.hit = Some(Hit { shooter_at: spot, from: Vec3::new(35.0, 0.0, 40.0), at: now - 2_000 });
    assert_eq!(roam(&s), Some(clear), "hit from another side (90 deg off)");
    s.hit = Some(Hit { shooter_at: Vec3::new(80.0, 0.0, 80.0), from: me, at: now - 2_000 });
    assert_eq!(roam(&s), Some(clear), "hit by someone else, no held spot of his");
    s.hit = Some(Hit { shooter_at: spot, from: me, at: now - 2_000 });
    s.bot(1, 0, me + Vec3::new(4.0, 0.0, 0.0));
    assert!(roam(&s).is_some(), "a mate 4 m off: they go together");
}

/// #25b (`threat.sniper_memory`): a remembered sniper's lanes on the straight way to a battery score its Collect down by
/// the metres in them, never under the floor; with the switch off, or the bot carrying, the score is as it was.
#[test]
fn a_remembered_snipers_lanes_on_the_way_score_an_objective_down_not_out() {
    use crate::v026g::bots::threat::Picture;
    use crate::v026g::bots::tuning::SniperMemory;
    let battery = Vec3::new(30.0, 0.0, 35.0);
    let mut s = Scenario::field(Mode::Batteries);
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
    s.team.threat = Arc::new(Picture { sniper_regions: regions, ..Picture::default() });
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

/// [A310 `tdm.squad`] A member farther than 20 m from its living leader walks back beside him, and its holds near him count
/// more than far ones; the leader itself, a member within the radius, a dead leader and the switch off change nothing.
#[test]
fn a_squad_member_keeps_near_its_leader_and_holds_by_him() {
    let mut s = Scenario::field(Mode::TeamDeathmatch);
    s.tuning.tdm.squad = Some(crate::v026g::bots::tuning::Squad::default());
    s.bot(0, 0, Vec3::new(10.0, 0.0, 10.0));
    s.bot(1, 0, Vec3::new(50.0, 0.0, 10.0));
    s.team.squad_leaders = vec![(0, 1)];
    assert_eq!(squad_return(&s.cx(0)), Some(Vec3::new(44.0, 0.0, 10.0)), "6 m beside the leader, on its own side");
    assert_eq!(squad_return(&s.cx(1)), None, "the leader");
    let hold = |at: Vec3| Candidate {
        kind: PlayKind::Cut,
        target: TargetRef::Point(at),
        rank: Rank::Fight,
        score: Score::new(0.4),
        why: Default::default(),
        slot: None,
    };
    let mut c = vec![hold(Vec3::new(55.0, 0.0, 10.0)), hold(Vec3::new(10.0, 0.0, 80.0))];
    squad_holds(&s.cx(0), &mut c);
    assert!((c[0].score.get() - 0.6).abs() < 1e-5 && (c[1].score.get() - 0.2).abs() < 1e-5, "{:?}", c.iter().map(|c| c.score).collect::<Vec<_>>());
    s.team.losses.push(crate::v026g::bots::know::Loss { at: Vec3::new(52.0, 0.0, 10.0), time: s.view.clock, spawner: None });
    assert_eq!(squad_return(&s.cx(0)), None, "not onto a fresh death by the leader");
    s.team.losses.clear();
    s.view.places[0].feet = Vec3::new(40.0, 0.0, 10.0);
    assert_eq!(squad_return(&s.cx(0)), None, "within 20 m");
    s.view.places[0].feet = Vec3::new(10.0, 0.0, 10.0);
    s.view.places[1].alive = false;
    assert_eq!(squad_return(&s.cx(0)), None, "a dead leader");
    s.view.places[1].alive = true;
    s.tuning.tdm.squad = None;
    assert_eq!(squad_return(&s.cx(0)), None, "off");
}

#[test]
fn tdm_behind_late_does_not_zero_holds_or_penalize_holding_when_behind_holds_is_on() {
    let mut s = Scenario::field(Mode::TeamDeathmatch);
    s.tuning.tdm = Tuning::default().tdm;
    assert!(s.tuning.tdm.behind_holds.is_some());
    s.bot(0, 0, Vec3::new(20.0, 0.0, 20.0));
    s.bot(2, 0, Vec3::new(25.0, 0.0, 20.0));
    s.enemy(1, 1, Vec3::new(50.0, 0.0, 30.0), Some(Source::Seen));
    // 60%+ match time gone and 5 tickets behind: BehindLate >= 0.8 and aggression high.
    s.view.time_left_s = 250.0;
    s.view.points = [10, 15];
    s.sig = MatchSignals::read_full_at(
        &s.view,
        0,
        1e6,
        |_| false,
        s.tuning.tdm.gap_full_tickets.map(|t| t.get()),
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
    let mut b = Scenario::field(Mode::Batteries);
    b.bot(0, 0, Vec3::new(20.0, 0.0, 20.0));
    b.time_left(100.0).points(0, 3);
    let b_in = b.cx(0).input(Input::BehindLate, PlayKind::Crossfire, TargetRef::Point(Vec3::new(40.0, 0.0, 30.0)));
    assert!(b_in >= 0.8, "batteries behind_late={b_in}");
    assert_eq!(considerations::not_behind_late().eval(b_in).get(), 0.0);
}

#[test]
fn lone_into_cued_exempts_threat_spot_jobs() {
    use crate::v026g::bots::threat::{HeldLine, Picture};
    let mut s = Scenario::field(Mode::TeamDeathmatch);
    s.tuning.threat.no_lone_m = Some(10.0);
    s.bot(0, 0, Vec3::new(10.0, 0.0, 20.0));
    s.enemy(15, 1, Vec3::new(40.0, 0.0, 20.0), Some(Source::Seen));
    let mut line = HeldLine::for_test(7, 15, Vec3::new(40.0, 0.0, 20.0), &[Vec3::new(10.0, 0.0, 20.0)], Some(s.view.clock));
    line.kills = 2;
    s.team.threat = Arc::new(Picture { held: vec![line], ..Picture::default() });
    let cx = s.cx(0);
    // Solo counter-play aimed at his place is still suppressed when alone.
    assert!(cx.lone_into_cued(PlayKind::PairUp, TargetRef::Place(15)));
    assert!(cx.lone_into_cued(PlayKind::Flank, TargetRef::Place(15)));
    // K2 team threat jobs targeting ThreatSpot are exempt.
    assert!(!cx.lone_into_cued(PlayKind::Flank, TargetRef::ThreatSpot(7)));
    assert!(!cx.lone_into_cued(PlayKind::Crossfire, TargetRef::ThreatSpot(7)));
}
