//! Where the story has had a man look while he stands: by a `face` step, and for the while of a gesture that points. A turn is
//! the game's own: he turns as he does to one who talks to him.

#![forbid(unsafe_code)]

use std::time::Duration;

use mapdata::Vec3;
use mission::Name;

use super::super::kin::forward;
use super::super::view::{MatchView, Place, PlaceView};
use super::Time;

/// What a man is turned to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Faced {
    Point(Vec3),
    Man(Place),
    /// The player who is nearest to him as he turns.
    NearestPlayer,
}

/// So far from where he stood with it, what he was told to face there is done with, metres (a choice).
const LEFT_HIS_SPOT_M: f32 = 1.0;

/// He points once what he points at is no further aside than this: the cosine of 20 degrees (a choice).
const BEFORE_HIM: f32 = 0.94;

/// A point that is told to him and lies less than this over his feet is on the ground: he looks its way level, not down
/// at it (a choice).
const ON_THE_GROUND_M: f32 = 0.5;

/// How long he may take to turn before he points all the same (a choice).
const TURNS_WITHIN: Duration = Duration::from_millis(1500);

#[derive(Clone, Debug, Default)]
pub(crate) struct Turns {
    faced: Option<Facing>,
    pointing: Option<Pointing>,
    /// What all of it has him look at now: the view goes to this point itself.
    look: Option<Vec3>,
}

#[derive(Clone, Debug)]
struct Facing {
    to: Faced,
    /// Where he stood as he first turned to it. None: he has not stood since he was told.
    stood: Option<Vec3>,
}

/// The turn of a gesture that points: over everything else while it lasts.
#[derive(Clone, Debug)]
struct Pointing {
    to: Faced,
    /// The gesture, until he makes it, and by when he does.
    waits: Option<(Name, Time)>,
    until: Time,
}

impl Turns {
    /// He is to look there for as long as he stands where he stands. A gesture that he has made already does not keep
    /// him turned to what it pointed at.
    pub(crate) fn face(&mut self, to: Faced) {
        self.pointing = self.pointing.take().filter(|pointing| pointing.waits.is_some());
        self.faced = Some(Facing { to, stood: None });
    }

    /// He is to turn there and then make the gesture, which lasts `lasts`.
    pub(crate) fn point(&mut self, to: Faced, gesture: Name, now: Time, lasts: Duration) {
        let by = now.after(TURNS_WITHIN);
        self.pointing = Some(Pointing { to, waits: Some((gesture, by)), until: by.after(lasts) });
    }

    /// Forgets what a `face` told: he has another order, or somebody has come to talk with him.
    pub(crate) fn unface(&mut self) {
        self.faced = None;
    }

    pub(crate) fn is_told_nothing(&self) -> bool {
        self.faced.is_none() && self.pointing.is_none() && self.look.is_none()
    }

    pub(crate) fn look(&self) -> Option<Vec3> {
        self.look
    }

    /// Whether a gesture that points has him turned now.
    pub(crate) fn is_pointing(&self) -> bool {
        self.pointing.is_some()
    }

    /// Takes the turns on to this moment, for the man `me`. `is_player`: whether a player has the place.
    pub(crate) fn go_on(&mut self, me: &PlaceView, view: &MatchView, now: Time, stands: bool, is_player: &dyn Fn(Place) -> bool) {
        let nearest = || {
            let players = view.places.iter().filter(|one| one.alive && is_player(one.place));
            let nearest = players.min_by(|one, other| me.feet.distance_xz(one.feet).total_cmp(&me.feet.distance_xz(other.feet)));
            nearest.map(|player| Faced::Man(player.place))
        };
        if let Some(facing) = &mut self.faced {
            if facing.to == Faced::NearestPlayer {
                facing.to = nearest().unwrap_or(Faced::NearestPlayer);
            }
            if stands && facing.stood.is_none() {
                facing.stood = Some(me.feet);
            }
            if facing.stood.is_some_and(|stood| stood.distance_xz(me.feet) > LEFT_HIS_SPOT_M) {
                self.faced = None;
            }
        }
        if let Some(pointing) = &mut self.pointing
            && pointing.to == Faced::NearestPlayer
        {
            pointing.to = nearest().unwrap_or(Faced::NearestPlayer);
        }
        self.pointing = self.pointing.take().filter(|pointing| now < pointing.until);
        let to = self.pointing.as_ref().map(|pointing| pointing.to).or(self.faced.as_ref().map(|facing| facing.to));
        self.look = to.and_then(|to| place_of(to, me, view));
    }

    /// The gesture that he makes now, having turned to what he points at.
    pub(crate) fn gesture_due(&mut self, me: &PlaceView, view: &MatchView, now: Time) -> Option<Name> {
        let pointing = self.pointing.as_mut()?;
        let (_, by) = pointing.waits.as_ref()?;
        let is_turned = place_of(pointing.to, me, view).is_some_and(|at| is_before(me, at));
        if !is_turned && now < *by {
            return None;
        }
        pointing.waits.take().map(|(gesture, _)| gesture)
    }
}

/// Where the eyes of `me` go for this: to the eyes of a man, and level to a place on the ground.
fn place_of(to: Faced, me: &PlaceView, view: &MatchView) -> Option<Vec3> {
    match to {
        Faced::Point(at) if at.y - me.feet.y < ON_THE_GROUND_M => Some(Vec3::new(at.x, me.eye().y, at.z)),
        Faced::Point(at) => Some(at),
        Faced::Man(place) => view.place(place).filter(|man| man.alive).map(PlaceView::eye),
        Faced::NearestPlayer => None,
    }
}

fn is_before(me: &PlaceView, at: Vec3) -> bool {
    let [ahead_x, ahead_z] = forward(me.yaw);
    let (x, z) = (at.x - me.feet.x, at.z - me.feet.z);
    x * ahead_x + z * ahead_z >= x.hypot(z) * BEFORE_HIM
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::side::Side;

    /// The man of place 0 where he stands, looking ahead: towards +z.
    fn man(x: f32, z: f32) -> PlaceView {
        PlaceView::for_test(0, Side::of_byte(0), Vec3::new(x, 0.0, z))
    }

    /// The point of this place on the ground as the eyes of a man who stands at the start look its way.
    fn level(at: Vec3) -> Option<Vec3> {
        Some(Vec3::new(at.x, man(0.0, 0.0).eye().y, at.z))
    }

    fn go_on(turns: &mut Turns, me: &PlaceView, at_ms: u32) {
        let view = MatchView::for_test(at_ms, vec![me.clone()]);
        turns.go_on(me, &view, Time::of_clock(at_ms), true, &|_| false);
    }

    #[test]
    fn a_face_that_follows_a_gesture_made_turns_him_at_once() {
        let mut turns = Turns::default();
        let (aside, behind) = (Vec3::new(5.0, 0.0, 0.0), Vec3::new(-5.0, 0.0, 0.0));
        let me = man(0.0, 0.0);
        turns.point(Faced::Point(aside), Name::new("halt").expect("a name"), Time::of_clock(0), Duration::from_secs(2));
        go_on(&mut turns, &me, 100);
        let view = MatchView::for_test(2000, vec![me.clone()]);
        assert!(turns.gesture_due(&me, &view, Time::of_clock(2000)).is_some(), "the gesture is made");
        turns.face(Faced::Point(behind));
        go_on(&mut turns, &me, 2100);
        assert_eq!(turns.look(), level(behind));
    }

    #[test]
    fn a_man_faces_what_he_was_told_to_until_he_leaves_his_spot() {
        let mut turns = Turns::default();
        let gully = Vec3::new(5.0, 0.0, 0.0);
        turns.face(Faced::Point(gully));
        go_on(&mut turns, &man(0.0, 0.0), 100);
        assert_eq!(turns.look(), level(gully));
        go_on(&mut turns, &man(0.5, 0.0), 200);
        assert_eq!(turns.look(), level(gully), "a step aside is the same spot");
        go_on(&mut turns, &man(2.0, 0.0), 300);
        assert_eq!(turns.look(), None);
        assert!(turns.is_told_nothing());
    }

    #[test]
    fn he_makes_a_gesture_that_points_once_he_has_turned_and_looks_there_while_it_lasts() {
        let gesture = Name::new("point").expect("a name");
        let aside = Vec3::new(5.0, 0.0, 0.0);
        let mut turns = Turns::default();
        turns.point(Faced::Point(aside), gesture.clone(), Time::of_clock(0), Duration::from_secs(2));
        let me = man(0.0, 0.0);
        let view = MatchView::for_test(100, vec![me.clone()]);
        assert_eq!(turns.gesture_due(&me, &view, Time::of_clock(100)), None, "it is beside him");
        // Turned to it: he looks towards +x.
        let turned = PlaceView { yaw: -std::f32::consts::FRAC_PI_2, ..me };
        assert_eq!(turns.gesture_due(&turned, &view, Time::of_clock(200)), Some(gesture));
        assert_eq!(turns.gesture_due(&turned, &view, Time::of_clock(300)), None, "once");
        go_on(&mut turns, &turned, 3000);
        assert_eq!(turns.look(), level(aside));
        go_on(&mut turns, &turned, 4000);
        assert_eq!(turns.look(), None);
    }

    #[test]
    fn a_man_who_cannot_turn_to_it_points_all_the_same() {
        let gesture = Name::new("point").expect("a name");
        let mut turns = Turns::default();
        let behind = Faced::Point(Vec3::new(0.0, 0.0, -5.0));
        turns.point(behind, gesture.clone(), Time::of_clock(0), Duration::from_secs(2));
        let me = man(0.0, 0.0);
        let view = MatchView::for_test(1600, vec![me.clone()]);
        assert_eq!(turns.gesture_due(&me, &view, Time::of_clock(1600)), Some(gesture));
    }
}
