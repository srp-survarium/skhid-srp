//! The senses of a man who neither searches nor fights ([`Senses::unalarmed`]). They are the same for every man at his level, however
//! well he fights: a player who sneaks learns them by eye and by ear, and they must not change under him. So neither a bot's skill nor
//! the cheats have a part in them.

use super::super::alert::{Act, Eyes, Figure, Stance};
use super::super::tuning::{AlertTuning, HearingTuning, Parts, SenseTuning, Tuning};
use super::super::view::PlaceView;
use super::{Hearing, Senses, SightShape, hearing_distance};
use crate::v026g::drive::key;

impl Senses {
    /// Those of a man who sees by `eyes`, and with none those of every bot.
    pub(in super::super) fn by(eyes: Option<&Eyes>, tuning: &Tuning) -> Self {
        match eyes {
            Some(eyes) => Self::unalarmed(eyes, &tuning.alert, &tuning.sense),
            None => Self::of(&tuning.sense, &tuning.cheats),
        }
    }

    /// Whether `me` can see a man where `him` stands, before any ray.
    pub(in super::super) fn reach(&self, me: &PlaceView, him: &PlaceView) -> bool {
        self.far(me, him).is_some()
    }

    /// If so how far off he is for `me`: 0 close to him, 1 as far as he sees in that direction.
    pub(in super::super) fn far(&self, me: &PlaceView, him: &PlaceView) -> Option<f32> {
        self.sight.reaches(me, him).ok()
    }

    /// Whether `me` hears the steps of a man who goes where `him` is as `him` does.
    pub(in super::super) fn hears_him_walk(&self, me: &PlaceView, him: &PlaceView, sense: &SenseTuning) -> bool {
        let carries = self.hearing.steps(him).filter(|_| him.speed() > sense.step_speed);
        carries.is_some_and(|carries| hearing_distance(me.feet, him.feet) <= carries.to_m)
    }

    /// Those of a man who sees by `eyes`. What is so near that he feels it, and a gun nobody knows, are to him what they are to every
    /// bot (`sense`).
    pub(in super::super) fn unalarmed(eyes: &Eyes, alert: &AlertTuning, sense: &SenseTuning) -> Self {
        let sight = SightShape {
            view_deg: alert.eyes.cone_deg.get(),
            touch_m: sense.touch_m,
            sight_m: eyes.ahead_m.get(),
            edge_m: eyes.edge_m.get(),
            step_mps: sense.step_speed,
            sprint_mps: sense.sprint_body_mps,
            // Whoever hides from him can judge for himself whether his cover hides these.
            parts: Parts::ChestAndHead,
        };
        Self { sight, hearing: Hearing::unalarmed(&alert.hears, sense) }
    }
}

impl Hearing {
    fn unalarmed(hears: &HearingTuning, sense: &SenseTuning) -> Self {
        Self {
            keen: 1.0,
            sprint_m: hears.run_m.get(),
            reload_m: hears.handling_m.get(),
            use_m: hears.use_m.get(),
            stock_blow_m: hears.stock_blow_m.get(),
            trap_m: hears.trap_snap_m.get(),
            step_m: hears.step_m.get(),
            crouch_step_m: hears.crouched_step_m.get(),
            unknown_shot_m: sense.shots.unknown_m,
            quiet_shot_m: Some(hears.silenced_shot_m.get()),
        }
    }
}

/// How `him` is to be seen. `fires`: he fired a moment ago. He is on the move when his steps are heard, and sprints when his sprint is.
pub(in super::super) fn figure(him: &PlaceView, fires: bool, sense: &SenseTuning) -> Figure {
    let speed = him.speed();
    let act = if fires {
        Act::Fires
    } else if him.keys & key::SPRINT != 0 && speed >= sense.sprint_body_mps {
        Act::Sprints
    } else if speed > sense.step_speed {
        Act::Walks
    } else {
        Act::KeepsStill
    };
    Figure { stance: if him.crouched() { Stance::Crouched } else { Stance::Upright }, act }
}

#[cfg(test)]
mod tests {
    use mapdata::Vec3;
    use mission::words::Alert;

    use super::super::super::alert::Kind;
    use super::super::super::kin::forward;
    use super::super::super::know::Miss;
    use super::super::super::tuning::Positive;
    use super::super::super::view::{Sound, SoundKind};
    use super::super::tests::place;
    use super::*;

    fn senses(level: Alert) -> Senses {
        let alert = AlertTuning::default();
        let eyes = Eyes::of(level, &Kind::ANY_MAN, Positive::of(1.0), &alert.eyes).expect("he neither searches nor fights");
        Senses::unalarmed(&eyes, &alert, &SenseTuning::default())
    }

    #[test]
    fn he_sees_far_ahead_and_less_far_to_the_side_and_goes_by_chest_and_head() {
        let me = place(0, 0, Vec3::ZERO, 0.0);
        let sees = |level: Alert, off_deg: f32, away_m: f32| {
            let [x, z] = forward(off_deg.to_radians());
            senses(level).sight.reaches(&me, &place(1, 1, Vec3::new(x * away_m, 0.0, z * away_m), 0.0))
        };
        for (level, off_deg, range_m) in [
            (Alert::Calm, 0.0, 70.0),
            (Alert::Calm, 30.0, 40.0),
            (Alert::Calm, 50.0, 20.0),
            (Alert::Wary, 0.0, 70.0),
            (Alert::Wary, 44.0, 34.0),
        ] {
            for part in [0.25, 0.5, 0.999] {
                let far = sees(level, off_deg, part * range_m).expect("within his range");
                assert!((far - part).abs() < 0.001, "{level:?}, {off_deg} degrees off, {part} of {range_m} m: {far}");
            }
            assert_eq!(sees(level, off_deg, range_m + 0.1), Err(Miss::Range), "{level:?}, {off_deg} degrees off");
        }
        assert_eq!(sees(Alert::Calm, 56.0, 5.0), Err(Miss::Cone));
        assert_eq!(sees(Alert::Calm, 180.0, 1.9), Ok(0.0), "he feels who stands at his back");
        assert_eq!(senses(Alert::Calm).sight.parts, Parts::ChestAndHead);
    }

    #[test]
    fn of_what_a_man_does_the_thing_that_shows_most_counts() {
        let sense = SenseTuning::default();
        let sprints = key::SPRINT | key::FORWARD;
        for (speed, keys, fires, stance, act) in [
            (0.0, 0, false, Stance::Upright, Act::KeepsStill),
            (0.0, key::CROUCH, false, Stance::Crouched, Act::KeepsStill),
            (2.0, key::CROUCH, false, Stance::Crouched, Act::Walks),
            (3.5, key::FORWARD, false, Stance::Upright, Act::Walks),
            (6.0, sprints, false, Stance::Upright, Act::Sprints),
            // He runs against a wall.
            (3.5, sprints, false, Stance::Upright, Act::Walks),
            (6.0, sprints, true, Stance::Upright, Act::Fires),
            (0.0, key::CROUCH, true, Stance::Crouched, Act::Fires),
        ] {
            let him = PlaceView { velocity: [speed, 0.0], keys, ..place(1, 1, Vec3::ZERO, 0.0) };
            assert_eq!(figure(&him, fires, &sense), Figure { stance, act }, "{speed} m/s, keys {keys:#x}, fires: {fires}");
        }
    }

    #[test]
    fn each_sound_carries_to_him_as_far_as_the_design_has_it() {
        let hearing = senses(Alert::Calm).hearing;
        let him = place(1, 1, Vec3::ZERO, 0.0);
        let carries = |kind, reach_m| hearing.sound(&Sound { from: 1, kind, at: him.feet, time: 0, reach_m }, &him).to_m;
        for (kind, to_m) in [
            (SoundKind::Sprint, 17.0),
            (SoundKind::Jump, 17.0),
            (SoundKind::Reload, 9.0),
            (SoundKind::Switch, 9.0),
            (SoundKind::PinPull, 9.0),
            (SoundKind::Trap, 10.0),
            (SoundKind::Use, 5.0),
            (SoundKind::StockBlow, 4.0),
        ] {
            assert_eq!(carries(kind, None), to_m, "{kind:?}");
        }
        // A rifle, a gun nobody knows, a silenced one, and one whose own sound ends sooner than a man hears a silenced one.
        for (reach_m, to_m) in [(Some(240.0), 240.0), (None, 150.0), (Some(80.0), 20.0), (Some(12.0), 12.0)] {
            assert_eq!(carries(SoundKind::Shot, reach_m), to_m, "a shot heard to {reach_m:?}");
        }
        let steps = |keys| hearing.steps(&PlaceView { keys, ..him.clone() }).map(|carries| carries.to_m);
        assert_eq!([steps(0), steps(key::CROUCH)], [Some(9.0), Some(3.0)]);
    }

    #[test]
    fn unalarmed_hearing_attenuates_through_solid_walls() {
        use super::super::super::rng::Rng;
        use super::super::super::smoke::Veil;
        use super::super::super::view::MatchView;
        use super::super::{LookFrom, RayBudget, Source, sense_looks};

        let me = place(0, 0, Vec3::ZERO, std::f32::consts::PI);
        let wall = mapdata::RayTree::from_corners([
            [Vec3::new(-5.0, -1.0, 2.0), Vec3::new(5.0, -1.0, 2.0), Vec3::new(5.0, 4.0, 2.0)],
            [Vec3::new(-5.0, -1.0, 2.0), Vec3::new(5.0, 4.0, 2.0), Vec3::new(-5.0, 4.0, 2.0)],
        ]);
        let open = mapdata::RayTree::build(&[]);
        let unalarmed = senses(Alert::Calm);
        let sense_tuning = SenseTuning::default();

        // Walking enemy at 6 m (normal step range 9 m, halved behind wall to 4.5 m).
        let walker = PlaceView { velocity: [2.5, 0.0], ..place(1, 1, Vec3::new(0.0, 0.0, 6.0), 0.0) };
        let view = MatchView::for_test(1_000, vec![me.clone(), walker]);
        let heard = |sight| {
            sense_looks(
                &LookFrom { me: &me, view: &view, sight, veil: Veil::Clear, tuning: &sense_tuning },
                &unalarmed,
                &view.sounds,
                &[1],
                |_, _, _| true,
                &mut RayBudget::new(10),
                &mut Rng::new(1),
            )
            .0
            .iter()
            .any(|p| p.source == Source::Heard)
        };
        assert!(heard(&open), "clear footsteps at 6 m heard");
        assert!(!heard(&wall), "walled footsteps at 6 m muffled");

        // Silenced shot at 14 m (normal 20 m, halved behind wall to 10 m).
        let shooter = place(1, 1, Vec3::new(0.0, 0.0, 14.0), 0.0);
        let mut sview = MatchView::for_test(1_000, vec![me.clone(), shooter]);
        sview.sounds.push(Sound { from: 1, kind: SoundKind::Shot, at: Vec3::new(0.0, 0.0, 14.0), time: 950, reach_m: Some(80.0) });
        let heard_shot = |sight, v: &MatchView| {
            sense_looks(
                &LookFrom { me: &me, view: v, sight, veil: Veil::Clear, tuning: &sense_tuning },
                &unalarmed,
                &v.sounds,
                &[1],
                |_, _, _| true,
                &mut RayBudget::new(10),
                &mut Rng::new(1),
            )
            .0
            .iter()
            .any(|p| p.source == Source::Heard)
        };
        assert!(heard_shot(&open, &sview), "clear silenced shot at 14 m heard");
        assert!(!heard_shot(&wall, &sview), "walled silenced shot at 14 m muffled");

        // Loud shot at 150 m (normal 240 m, walled 0.75x = 180 m -> still heard).
        let far = place(1, 1, Vec3::new(0.0, 0.0, 150.0), 0.0);
        let mut lview = MatchView::for_test(1_000, vec![me.clone(), far]);
        lview.sounds.push(Sound { from: 1, kind: SoundKind::Shot, at: Vec3::new(0.0, 0.0, 150.0), time: 950, reach_m: Some(240.0) });
        assert!(heard_shot(&wall, &lview), "loud shot at 150 m still heard at 0.75x behind wall");
    }
}
