// SPDX-License-Identifier: GPL-3.0-or-later
//! Which level of detail a model is drawn at.

use game_files::model::LevelRule;
use scene::draws::Level;
use scene::space::WorldBox;

use crate::camera::Camera;

/// The game's setting "Distance detail".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Detail {
    /// By the model's own rule.
    Normal,
    /// By the same rule, each level reaching 1.5 times as far.
    High,
    /// Every model at level 0, however far it is.
    #[default]
    Maximum,
}

/// Half the picture's height a metre ahead of the eye at the angle for which the authors chose their shares, 65
/// degrees.
const AUTHORS_REACH: f64 = 0.637_070_260_807_493_2;

/// The level at which a camera sees the model that fills `placed`.
///
/// 1 past the rule's first number and 2 past its second (0x16EEC0). Past the third, where the game leaves it to chance
/// whether a model is still there, it stays at 2.
pub fn level(rule: &LevelRule, placed: &WorldBox, camera: &Camera, detail: Detail) -> Level {
    let further = match detail {
        Detail::Normal => 1.0,
        Detail::High => 1.5,
        Detail::Maximum => return Level::Zero,
    };
    match rule {
        LevelRule::Distance([one, two, _]) => {
            let [x, y, z] = std::array::from_fn(|i| {
                f64::from(placed.middle[i]) - f64::from(camera.eye.at.0[i])
            });
            let far = x.hypot(y).hypot(z) / further;
            if far < f64::from(one.0) {
                Level::Zero
            } else if far < f64::from(two.0) {
                Level::One
            } else {
                Level::Two
            }
        }
        // It falls, so the numbers are asked from the last to the first.
        LevelRule::ShareOfScreen([one, two, three]) => {
            let Some(outline) = camera.outline(placed) else {
                return Level::Zero;
            };
            // A wider angle than the authors' makes everything smaller, but one stands no farther away (fov_lod.md).
            let wider = (camera.lens.reach()[1] / AUTHORS_REACH).max(1.0);
            let share = outline * wider * further;
            if share < f64::from(two.0.max(three.0)) {
                Level::Two
            } else if share < f64::from(one.0) {
                Level::One
            } else {
                Level::Zero
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use game_files::model::{LevelRule, ScreenShare};
    use game_files::space::Metres;
    use scene::draws::Level;
    use scene::space::{World, WorldBox};
    use shaders::surface::Radians;

    use super::{Detail, level};
    use crate::camera::{Camera, Eye, Lens, Size};

    /// A cube of 2 m, `ahead` metres away, through an angle of `angle` degrees.
    fn at(rule: &LevelRule, ahead: f32, angle: f64, detail: Detail) -> Level {
        let camera = Camera {
            eye: Eye::looking(World([5.0, 0.0, 0.0]), [0.0, 0.0, 1.0]).expect("a direction"),
            lens: Lens::new(
                Size::new(1600, 900).expect("a size"),
                Radians(angle.to_radians()),
            )
            .expect("an angle"),
        };
        let cube = WorldBox {
            middle: [5.0, 0.0, ahead],
            half: [1.0; 3],
        };
        level(rule, &cube, &camera, detail)
    }

    #[test]
    fn a_level_takes_over_at_its_number() {
        let metres = LevelRule::Distance([20.0, 40.0, 240.0].map(Metres));
        for (ahead, normal, high) in [
            (19.9, Level::Zero, Level::Zero),
            (20.1, Level::One, Level::Zero),
            (40.1, Level::Two, Level::One),
            (60.1, Level::Two, Level::Two),
            (1000.0, Level::Two, Level::Two),
        ] {
            assert_eq!(at(&metres, ahead, 65.0, Detail::Normal), normal, "{ahead}");
            assert_eq!(at(&metres, ahead, 65.0, Detail::High), high, "{ahead}");
            assert_eq!(at(&metres, ahead, 65.0, Detail::Maximum), Level::Zero);
        }

        // The cube's near side is the outline: 1 / (0.637 (ahead - 1)) of the picture's half.
        let share = LevelRule::ShareOfScreen([0.4, 0.2, 0.001].map(ScreenShare));
        for angle in [65.0, 100.0] {
            for (ahead, normal) in [
                (0.5, Level::Zero),
                (4.8, Level::Zero),
                (5.0, Level::One),
                (8.7, Level::One),
                (8.9, Level::Two),
                (3000.0, Level::Two),
            ] {
                // A wider angle changes nothing.
                assert_eq!(at(&share, ahead, angle, Detail::Normal), normal, "{ahead}");
            }
        }
        // A narrower one brings it nearer.
        assert_eq!(at(&share, 8.9, 40.0, Detail::Normal), Level::One);
    }
}
