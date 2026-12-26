//! What a man leaves his duty for by what he thinks is going on ([`Errand`]). Who of a group goes on one is the group's choice.

use mapdata::Vec3;

use super::{Awareness, LookPhase, Tell, Where};

/// Something other than his duty, and other than a fight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Errand {
    /// He stops where he is and turns to it.
    Faces(Where),
    /// He goes to look at this place.
    GoesTo(Vec3),
    /// He is there and looks round, first at this.
    LooksRound(Where),
    /// An enemy was here, and he goes round to find him.
    Searches(Vec3),
    /// The same, but others of his group go: he stays at his post and faces it.
    StandsTo(Vec3),
    /// The trouble is there, or he is off the ground that he holds: he goes to a cover on it and faces the place.
    Holds(Where),
    /// He runs there to ring the bell.
    Rings(Vec3),
    /// It is his turn at a thing that he is to wreck: he runs to it and works at it.
    Wrecks(Vec3),
    /// He runs to the radio there to call for help.
    CallsHelp(Vec3),
    /// He goes to the radio there and speaks.
    Calls(Vec3),
}

impl Errand {
    /// What it is to a man who goes to no place but those that `has`: of one elsewhere he only turns to it.
    pub(crate) fn kept_to(self, has: impl Fn(Vec3) -> bool) -> Self {
        let goes_to = match self {
            Self::GoesTo(at) | Self::Searches(at) | Self::Rings(at) | Self::Wrecks(at) | Self::CallsHelp(at) | Self::Calls(at) => Some(at),
            Self::LooksRound(Where::At(at)) => Some(at),
            // Where he stands, or a cover on his own ground.
            Self::LooksRound(Where::Towards(_)) | Self::Faces(_) | Self::StandsTo(_) | Self::Holds(_) => None,
        };
        goes_to.filter(|&at| !has(at)).map_or(self, |at| Self::Faces(Where::At(at)))
    }

    /// The place where he would look, when he would go there.
    pub(crate) fn looked_for_at(self) -> Option<Vec3> {
        match self {
            Self::GoesTo(at) | Self::Searches(at) => Some(at),
            Self::Faces(_) | Self::LooksRound(_) | Self::StandsTo(_) | Self::Holds(_) | Self::Rings(_) | Self::Wrecks(_) | Self::CallsHelp(_) | Self::Calls(_) => None,
        }
    }

    /// What it is to a man who goes toward the places where he would look only as far as `goes_toward` says. Where it says
    /// nothing of a place he only turns to it.
    pub(crate) fn drawn_in(self, goes_toward: impl Fn(Vec3) -> Option<Vec3>) -> Self {
        let drawn = |at, goes: fn(Vec3) -> Self| goes_toward(at).map_or(Self::Faces(Where::At(at)), goes);
        match self {
            Self::GoesTo(at) => drawn(at, Self::GoesTo),
            Self::Searches(at) => drawn(at, Self::Searches),
            Self::Faces(_) | Self::LooksRound(_) | Self::StandsTo(_) | Self::Holds(_) | Self::Rings(_) | Self::Wrecks(_) | Self::CallsHelp(_) | Self::Calls(_) => self,
        }
    }

    /// What it is to a man whom his group does not have go to a trouble.
    pub(crate) fn at_his_post(self) -> Self {
        match self {
            Self::Searches(at) => Self::StandsTo(at),
            Self::Faces(_) | Self::GoesTo(_) | Self::LooksRound(_) | Self::StandsTo(_) | Self::Holds(_) | Self::Rings(_) | Self::Wrecks(_) | Self::CallsHelp(_) | Self::Calls(_) => self,
        }
    }
}

impl Awareness {
    /// None for a man at his post, and for one who fights and has told: he does what every bot does.
    pub(crate) fn errand(&self) -> Option<Errand> {
        match self {
            Self::AtPost { .. } | Self::Fighting { tell: Tell::Told, .. } => None,
            Self::Suspicious { of: sign, .. } | Self::Looking { into: sign, phase: LookPhase::Facing, .. } => Some(Errand::Faces(sign.at)),
            Self::Looking { into, phase: LookPhase::Going { .. }, .. } => Some(or_faces(into.at, Errand::GoesTo)),
            Self::Looking { phase: LookPhase::There { faces }, .. } => Some(Errand::LooksRound(*faces)),
            Self::Searching { round: at, tell: Tell::Startled { .. }, .. } | Self::Fighting { enemy: at, tell: Tell::Startled { .. }, .. } => {
                Some(Errand::Faces(*at))
            }
            Self::Searching { round, tell: Tell::Told, .. } => Some(or_faces(*round, Errand::Searches)),
        }
    }
}

/// `goes` for a place. Nobody goes the way that a thing came from when he does not know the place.
fn or_faces(at: Where, goes: fn(Vec3) -> Errand) -> Errand {
    match at {
        Where::At(place) => goes(place),
        Where::Towards(_) => Errand::Faces(at),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Soldier, place, sign, trouble};
    use super::super::{Bearing, Event, News, Noise, SignKind};
    use super::*;

    fn at(x: f32) -> Vec3 {
        Vec3::new(x, 0.0, 0.0)
    }

    /// The camp ends 30 m along; what he would go to farther off he only turns to.
    #[test]
    fn of_a_place_off_his_ground_he_only_turns_to_it() {
        let kept = |errand: Errand| errand.kept_to(|place| place.x <= 30.0);
        let faces = |x| Errand::Faces(Where::At(at(x)));
        let goes: [fn(Vec3) -> Errand; 6] = [Errand::GoesTo, Errand::Searches, Errand::Rings, Errand::Wrecks, Errand::CallsHelp, Errand::Calls];
        for errand in goes {
            assert_eq!((kept(errand(at(20.0))), kept(errand(at(53.0)))), (errand(at(20.0)), faces(53.0)));
        }
        assert_eq!(kept(Errand::LooksRound(Where::At(at(53.0)))), faces(53.0));
        // Neither of these takes him there.
        for errand in [Errand::StandsTo(at(53.0)), Errand::Holds(Where::At(at(53.0)))] {
            assert_eq!(kept(errand), errand);
        }
    }

    /// Each man's story, a second and an event a row, and what he is on then.
    #[test]
    fn what_a_man_leaves_his_duty_for() {
        let step = |s: f32| sign(SignKind::Heard(Noise::Step), s);
        let far = Where::Towards(Bearing(0.7));
        let stories: [Vec<(f32, Event, Option<Errand>)>; 4] = [
            vec![
                (1.0, Event::Quiet, None),
                (2.0, Event::Sign(step(2.0)), Some(Errand::Faces(place(2.0)))),
                (4.0, Event::Sent(step(2.0)), Some(Errand::GoesTo(at(2.0)))),
                (9.0, Event::Arrived, Some(Errand::LooksRound(place(2.0)))),
                (18.0, Event::Quiet, None),
            ],
            vec![
                (1.0, Event::Enemy(place(5.0)), Some(Errand::Faces(place(5.0)))),
                (3.0, Event::Quiet, None),
                (9.0, Event::Quiet, Some(Errand::Searches(at(5.0)))),
                (39.0, Event::Quiet, None),
            ],
            // He was hit from there, and saw nobody.
            vec![(1.0, Event::Enemy(far), Some(Errand::Faces(far))), (9.0, Event::Quiet, Some(Errand::Faces(far)))],
            // A mate called out that he sees an enemy.
            vec![(1.0, Event::Heard { by: 3, call: trouble(News::Enemy, place(7.0)) }, Some(Errand::Searches(at(7.0))))],
        ];
        for story in stories {
            let mut man = Soldier::calm();
            for (s, event, errand) in story {
                man.gets(s, event);
                assert_eq!(man.is.awareness().errand(), errand, "at {s} s, after {event:?}");
            }
        }
    }
}
