//! What a man of a mission's group makes of a mate who dies: he hears his cry, sees him fall, or finds him where he lies. A man whom
//! nobody saw or heard die is at his post for his group until then ([`Group::known`]), or until he who walks or sits with him misses him.
//! A dead man of another group on his side, or on an allied one, tells him something only if he sees him.

use mapdata::Vec3;
use mission::cast::Patrol;

use super::super::super::alert::{Event, Eyes, GroupAlarm, GroupEvent, Known, Noise, Shot, Sign, SignKind, Time, Where};
use super::super::super::sense::Senses;
use super::super::super::view::{Death, MatchView, Place, PlaceView, Sound, SoundKind};
use super::super::Due;
use super::Watch;

/// A man who died, and where he lies: for as long as the match lasts, or until his body is given to another man.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fallen {
    pub(super) whose: Whose,
    pub(super) man: Place,
    pub(super) at: Vec3,
    /// Who killed him, for the match alone: no man of the group goes by it.
    pub(super) by: Option<Place>,
    /// True when the death followed no loud gunshot (silent takedown / melee / silenced weapon).
    pub(super) quiet: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Whose {
    /// A man of the group: what it knows of him is [`Group::known`].
    ItsOwn,
    /// A man of another group that stands with this one. `is_found`: a man of this group has told the others of him.
    OfItsAllies { is_found: bool },
    /// Nobody's: his body is another man's now.
    Gone,
}

/// In metres over the place where a man died: the middle of him as he falls, and as he lies.
const FALLS_AT: f32 = 1.0;
const LIES_AT: f32 = 0.3;

/// Whoever dies to a gun does so at most this long after its shot, ms.
const SHOT_KILLS_WITHIN_MS: u32 = 1_000;

/// What everybody could hear of a death at this time at the hands of `killers`.
fn shot_heard(killers: &[Place], died: u32, view: &MatchView) -> Shot {
    let is_of_it = |sound: &&Sound| {
        sound.kind == SoundKind::Shot && killers.contains(&sound.from) && died.checked_sub(sound.time).is_some_and(|ago| ago <= SHOT_KILLS_WITHIN_MS)
    };
    if view.sounds.iter().filter(is_of_it).any(|sound| !sound.is_quiet_shot()) { Shot::Loud } else { Shot::Quiet }
}

impl Watch {
    /// The death of one of its men at the hands of `killers`, as the match has it: how loud it was, and where he lies.
    pub(crate) fn learns_of(&mut self, death: &Death, killers: &[Place], view: &MatchView) {
        let to = shot_heard(killers, death.time, view);
        let fallen = Fallen { whose: Whose::ItsOwn, man: death.place, at: death.at, by: killers.first().copied(), quiet: to == Shot::Quiet };
        self.falls(fallen, death.time, to);
    }

    /// The death of a man of another group that stands with this one, at the hands of `killers`.
    pub(crate) fn has_an_ally_dead(&mut self, death: &Death, killers: &[Place]) {
        let whose = Whose::OfItsAllies { is_found: false };
        self.fallen.push(Fallen { whose, man: death.place, at: death.at, by: killers.first().copied(), quiet: true });
    }

    /// One of its men has told the others that this man is dead.
    pub(super) fn has_found(&mut self, man: Place) {
        for fallen in self.fallen.iter_mut().filter(|fallen| fallen.man == man) {
            if let Whose::OfItsAllies { is_found } = &mut fallen.whose {
                *is_found = true;
            }
        }
    }

    /// Whether nobody of it has found or missed the dead man of this place yet, be he its own or one of its allies.
    pub(crate) fn can_still_find(&self, man: Place) -> bool {
        let is_unfound = |fallen: &Fallen| fallen.man == man && fallen.whose == Whose::OfItsAllies { is_found: false };
        self.group.counts_on(man) || self.fallen.iter().any(is_unfound)
    }

    /// The body of the dead man of this place goes. What a man has learnt of him he knows; nobody finds him any more.
    pub(crate) fn has_no_more(&mut self, man: Place) {
        self.group.has_no_more(man);
        for fallen in self.fallen.iter_mut().filter(|fallen| fallen.man == man) {
            fallen.whose = Whose::Gone;
        }
    }

    /// One of its men died.
    pub(super) fn falls(&mut self, fallen: Fallen, died: u32, to: Shot) {
        self.group.step(Time::of_clock(died), GroupEvent::Fell { man: fallen.man, to }, &self.numbers);
        self.fallen.push(fallen);
    }

    /// Whose doing it is that a man learns this of a mate.
    pub(super) fn killer_in(&self, event: &Event) -> Option<Place> {
        let mate = match event {
            Event::Sign(Sign { kind: SignKind::MateFell(mate) | SignKind::Body(mate) | SignKind::Heard(Noise::Cry(mate)), .. }) => mate,
            Event::Silent { mate, .. } => mate,
            _ => return None,
        };
        self.fallen.iter().rfind(|fallen| fallen.man == *mate)?.by
    }
}

/// The mates with whom a man walks or sits by the word of his mission.
#[derive(Clone, Copy, Debug)]
pub(super) struct Company<'a> {
    pub(super) beside: &'a [Place],
    /// The one of them whom he walks behind now.
    pub(super) follows: Option<Place>,
}

impl Company<'_> {
    /// Where he looks for this mate, who gives him no answer: where he fell, if that is near enough to be with him, or here, where he should
    /// be with the man who follows him. None: he does not miss him.
    fn misses(self, fallen: &Fallen, stands: Vec3) -> Option<Where> {
        if !self.beside.contains(&fallen.man) {
            return None;
        }
        let is_near = f64::from(stands.distance_xz(fallen.at)) <= Patrol::PAIR_APART.0;
        let here = (self.follows == Some(fallen.man)).then_some(stands);
        is_near.then_some(fallen.at).or(here).map(Where::At)
    }
}

/// What a man of the group who sees by `eyes` learns of the dead in this think. `had`: of how many of the dead he had news before.
pub(super) fn events(due: &Due, eyes: Option<&Eyes>, watch: &Watch, with: Company, had: usize) -> Vec<Event> {
    let sees = Sees { due, senses: Senses::by(eyes, due.tuning) };
    let of_one = |(nth, fallen): (usize, &Fallen)| {
        let is_news = nth >= had;
        if fallen.man == due.me.place {
            return None;
        }
        let is_known = match fallen.whose {
            Whose::ItsOwn => watch.group.known(fallen.man) == Some(Known::Dead),
            Whose::OfItsAllies { is_found } => is_found,
            Whose::Gone => return None,
        };
        if is_known {
            return Some(Event::Dead(fallen.man));
        }
        let away = due.me.feet.distance_xz(fallen.at);
        let away_3d = (due.me.feet - fallen.at).length();
        let cry_clear = due.tactics.world.sight.visible(due.me.eye(), fallen.at + Vec3::new(0.0, FALLS_AT, 0.0));
        let base_cry = due.tuning.alert.hears.cry_m.get();
        let cry_reach = match (fallen.quiet, cry_clear) {
            (true, true) => base_cry.min(3.0),
            (true, false) => 0.0,
            (false, true) => base_cry,
            (false, false) => base_cry * 0.5,
        };
        let hears_him = fallen.whose == Whose::ItsOwn && away_3d <= cry_reach;
        let kind = if is_news && hears_him {
            SignKind::Heard(Noise::Cry(fallen.man))
        } else if is_news && sees.him_fall(fallen) {
            SignKind::MateFell(fallen.man)
        } else if sees.him_lie(fallen) {
            SignKind::Body(fallen.man)
        } else {
            // The men of a group that fights call to each other: whoever is in reach of a call answers.
            let is_called = matches!(watch.group.alarm(), GroupAlarm::Raised { .. }) && away <= due.tuning.alert.shout_m.get();
            let called = is_called.then_some(Where::At(fallen.at));
            let misses = with.misses(fallen, due.me.feet).or(called).filter(|_| watch.group.counts_on(fallen.man));
            return misses.map(|at| Event::Silent { mate: fallen.man, at });
        };
        Some(Event::Sign(Sign { kind, at: Where::At(fallen.at), time: Time::of_clock(due.now) }))
    };
    watch.fallen.iter().enumerate().filter_map(of_one).collect()
}

/// What a man can see of a mate at his death and after it.
struct Sees<'a> {
    due: &'a Due<'a>,
    senses: Senses,
}

impl Sees<'_> {
    /// As far as he sees any man.
    fn him_fall(&self, fallen: &Fallen) -> bool {
        let Some(him) = self.due.view.place(fallen.man) else {
            return false;
        };
        self.senses.reach(self.due.me, &PlaceView { feet: fallen.at, ..him.clone() }) && self.in_clear_line(fallen.at, FALLS_AT)
    }

    /// A man who lies there does not move: he is seen only near by, and in grass nearer still.
    fn him_lie(&self, fallen: &Fallen) -> bool {
        let Due { me, tactics, tuning, .. } = *self.due;
        let bodies = &tuning.alert.bodies;
        let away = me.feet.distance_xz(fallen.at);
        if away > bodies.seen_m.get() {
            return false;
        }
        let Some(him) = self.due.view.place(fallen.man) else {
            return false;
        };
        let mut by_night = him.by_night;
        if let Some(lit) = by_night.lit {
            by_night.lit = Some(lit);
        }
        let lie_body = PlaceView {
            feet: fallen.at,
            velocity: [0.0, 0.0],
            keys: crate::v026g::drive::key::CROUCH,
            by_night,
            ..him.clone()
        };
        self.senses.reach(me, &lie_body)
            && self.in_clear_line(fallen.at, LIES_AT)
            && (away <= bodies.seen_in_grass_m.get() || tactics.leaves.hidden(me.eye(), fallen.at, true) < bodies.grass_hides.get())
    }

    fn in_clear_line(&self, at: Vec3, up: f32) -> bool {
        let Due { view, me, tactics, tuning, .. } = *self.due;
        let (eye, him) = (me.eye(), at + Vec3::new(0.0, up, 0.0));
        !view.smoke.veil(view.clock, &tuning.smoke).hides(eye, him) && tactics.world.sight.visible(eye, him)
    }
}

#[cfg(test)]
mod tests {
    use mission::words::Alert;

    use super::super::super::super::alert::Kind;
    use super::super::super::super::leaves::Leaves;
    use super::super::super::super::objective::{Mode, TeamMode};
    use super::super::super::super::plays::tests::Scenario;
    use super::super::super::super::tuning::Tuning;
    use super::*;

    const MATE: Place = 1;

    /// He looks straight at the place, and it is no news to him that his mate is gone.
    #[test]
    fn a_man_who_lies_there_is_found_from_near_by_and_in_grass_from_nearer_still() {
        for (away_m, hidden, is_found) in [(14.9, 0.0, true), (15.1, 0.0, false), (14.9, 0.6, true), (14.9, 0.8, false), (2.9, 0.8, true)] {
            let stands = Vec3::new(20.0, 0.0, 15.0);
            let lies = stands + Vec3::new(0.0, 0.0, away_m);
            let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
            s.bot(0, 0, stands).yaw = 0.0;
            s.bot(MATE, 0, lies);
            s.tactics.leaves = Leaves::hiding(hidden);
            let mut watch = Watch::for_test([0, MATE]);
            watch.falls(Fallen { whose: Whose::ItsOwn, man: MATE, at: lies, by: None, quiet: true }, 0, Shot::Quiet);
            let due = Due { now: 60_000, view: &s.view, me: &s.view.places[0], tactics: &s.tactics, tuning: &Tuning::default() };
            let found = Sign { kind: SignKind::Body(MATE), at: Where::At(lies), time: Time::of_clock(due.now) };
            let want = if is_found { vec![Event::Sign(found)] } else { vec![] };
            assert_eq!(events(&due, None, &watch, Company { beside: &[], follows: None }, 1), want, "{away_m} m away, {hidden} of him hidden");
        }
    }

    /// The others' man falls 6 m in front of the man or behind his back, and fights and pairs change nothing: he is no mate of his.
    #[test]
    fn a_dead_man_of_the_allies_is_seen_and_neither_heard_nor_missed() {
        let stands = Vec3::new(20.0, 0.0, 15.0);
        for (ahead_m, sees_him) in [(6.0, true), (-6.0, false)] {
            let at = stands + Vec3::new(0.0, 0.0, ahead_m);
            let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
            s.bot(0, 0, stands).yaw = 0.0;
            s.bot(MATE, 0, at);
            let mut watch = Watch::for_test([0]);
            watch.has_an_ally_dead(&Death { place: MATE, at, time: 0 }, &[]);
            watch.group.step(Time::of_clock(500), GroupEvent::EnemyAbout, &watch.numbers);
            let tuning = Tuning::default();
            let due = Due { now: 1_000, view: &s.view, me: &s.view.places[0], tactics: &s.tactics, tuning: &tuning };
            let eyes = Eyes::of(Alert::Calm, &Kind::ANY_MAN, watch.numbers.notice, &tuning.alert.eyes);
            let learns = |watch: &Watch, had| events(&due, eyes.as_ref(), watch, Company { beside: &[MATE], follows: None }, had);
            let sign = |kind| Event::Sign(Sign { kind, at: Where::At(at), time: Time::of_clock(due.now) });
            let seen = |kind| Vec::from_iter(sees_him.then_some(sign(kind)));
            assert_eq!(learns(&watch, 0), seen(SignKind::MateFell(MATE)), "{ahead_m} m ahead");
            assert_eq!(learns(&watch, 1), seen(SignKind::Body(MATE)), "{ahead_m} m ahead");
            assert!(watch.can_still_find(MATE));
            watch.has_found(MATE);
            assert!(!watch.can_still_find(MATE));
            assert_eq!(learns(&watch, 1), [Event::Dead(MATE)]);
        }
    }

    /// He falls behind the man's back, to a gun that nobody hears.
    #[test]
    fn whoever_is_with_a_man_or_calls_to_him_in_a_fight_is_struck_by_his_silence() {
        let stands = Vec3::new(20.0, 0.0, 15.0);
        let (behind, here) = (|away_m: f32| stands - Vec3::new(0.0, 0.0, away_m), stands);
        for (away_m, beside, follows, fights, looks) in [
            (9.9, vec![MATE], None, false, Some(behind(9.9))),
            (10.1, vec![MATE], None, false, None),
            (9.9, vec![], None, false, None),
            (9.9, vec![MATE], Some(MATE), false, Some(behind(9.9))),
            (14.0, vec![MATE], Some(MATE), false, Some(here)),
            (9.9, vec![], None, true, Some(behind(9.9))),
            (14.9, vec![], None, true, Some(behind(14.9))),
        ] {
            let falls = behind(away_m);
            let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
            s.bot(0, 0, stands).yaw = 0.0;
            s.bot(MATE, 0, falls);
            let mut watch = Watch::for_test([0, MATE]);
            watch.falls(Fallen { whose: Whose::ItsOwn, man: MATE, at: falls, by: None, quiet: true }, 0, Shot::Quiet);
            if fights {
                watch.group.step(Time::of_clock(500), GroupEvent::EnemyAbout, &watch.numbers);
            }
            let tuning = Tuning::default();
            let due = Due { now: 1_000, view: &s.view, me: &s.view.places[0], tactics: &s.tactics, tuning: &tuning };
            let eyes = Eyes::of(Alert::Calm, &Kind::ANY_MAN, watch.numbers.notice, &tuning.alert.eyes);
            let learns = |had| events(&due, eyes.as_ref(), &watch, Company { beside: &beside, follows }, had);
            let silent = looks.map(|at| Event::Silent { mate: MATE, at: Where::At(at) });
            for had in [0, 1] {
                assert_eq!(learns(had), Vec::from_iter(silent), "{away_m} m away, beside {beside:?}, behind {follows:?}, in a fight: {fights}");
            }
        }
    }

    #[test]
    fn a_silent_kill_cry_is_muted_by_walls_distance_and_elevation() {
        let stands = Vec3::new(0.0, 0.0, 0.0);
        let tuning = Tuning::default();
        let make_wall = |z: f32| {
            mapdata::RayTree::from_corners([
                [Vec3::new(-4.0, -1.0, z), Vec3::new(4.0, -1.0, z), Vec3::new(4.0, 4.0, z)],
                [Vec3::new(-4.0, -1.0, z), Vec3::new(4.0, 4.0, z), Vec3::new(-4.0, 4.0, z)],
            ])
        };
        let check = |at: Vec3, quiet: bool, wall_z: Option<f32>| {
            let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
            s.bot(0, 0, stands).yaw = std::f32::consts::PI; // facing away so LOS never triggers MateFell
            s.bot(MATE, 0, at);
            if let Some(z) = wall_z {
                s.tactics.world = std::sync::Arc::new(mapdata::World {
                    map: s.tactics.world.map.clone(),
                    grid: s.tactics.world.grid.clone(),
                    sight: std::sync::Arc::new(make_wall(z)),
                });
            }
            let mut watch = Watch::for_test([0, MATE]);
            watch.falls(Fallen { whose: Whose::ItsOwn, man: MATE, at, by: None, quiet }, 0, Shot::Quiet);
            let due = Due { now: 1_000, view: &s.view, me: &s.view.places[0], tactics: &s.tactics, tuning: &tuning };
            let eyes = Eyes::of(Alert::Calm, &Kind::ANY_MAN, watch.numbers.notice, &tuning.alert.eyes);
            events(&due, eyes.as_ref(), &watch, Company { beside: &[], follows: None }, 0)
        };
        assert!(check(Vec3::new(0.0, 0.0, 2.5), true, None).iter().any(|e| matches!(e, Event::Sign(Sign { kind: SignKind::Heard(Noise::Cry(_)), .. }))));
        assert!(check(Vec3::new(0.0, 0.0, 5.0), true, None).is_empty(), "silent kill > 3 m must not cry");
        assert!(check(Vec3::new(0.0, 0.0, 2.5), true, Some(1.2)).is_empty(), "silent kill behind wall must not cry");
        assert!(check(Vec3::new(0.0, 3.5, 2.5), true, None).is_empty(), "silent kill on another floor must not cry");
        assert!(check(Vec3::new(0.0, 0.0, 5.0), false, None).iter().any(|e| matches!(e, Event::Sign(Sign { kind: SignKind::Heard(Noise::Cry(_)), .. }))));
    }

    #[test]
    fn a_lying_body_below_a_low_sill_is_seen_at_lies_height() {
        let stands = Vec3::new(0.0, 0.0, 0.0);
        let lies = Vec3::new(0.0, 0.0, 8.0);
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, stands).yaw = 0.0;
        s.bot(MATE, 0, lies);
        // Hanging strip at z = 6.5 blocking y in [0.7, 1.6] (blocks FALLS_AT=1.0 ray at y=1.11, leaves LIES_AT=0.3 ray at y=0.54 clear).
        let sight = mapdata::RayTree::from_corners([
            [Vec3::new(-4.0, 0.7, 6.5), Vec3::new(4.0, 0.7, 6.5), Vec3::new(4.0, 1.6, 6.5)],
            [Vec3::new(-4.0, 0.7, 6.5), Vec3::new(4.0, 1.6, 6.5), Vec3::new(-4.0, 1.6, 6.5)],
        ]);
        s.tactics.world = std::sync::Arc::new(mapdata::World {
            map: s.tactics.world.map.clone(),
            grid: s.tactics.world.grid.clone(),
            sight: std::sync::Arc::new(sight),
        });
        let mut watch = Watch::for_test([0, MATE]);
        watch.falls(Fallen { whose: Whose::ItsOwn, man: MATE, at: lies, by: None, quiet: true }, 0, Shot::Quiet);
        let due = Due { now: 60_000, view: &s.view, me: &s.view.places[0], tactics: &s.tactics, tuning: &Tuning::default() };
        let found = events(&due, None, &watch, Company { beside: &[], follows: None }, 1);
        assert!(matches!(found.as_slice(), [Event::Sign(Sign { kind: SignKind::Body(MATE), .. })]), "{found:?}");
    }
}
