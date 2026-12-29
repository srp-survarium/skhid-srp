//! The red marks round the middle of the screen, each on the side a shot
//! came from. A mark goes round as the player turns, and with its clip's
//! end.
#![forbid(unsafe_code)]
use crate::ui::{Clip, Item, Scene, Symbol};
use std::f64::consts::FRAC_PI_2;
use ui_model::Reply;

struct Mark {
    clip: Clip,
    /// Where the shot came from, as the player stood then.
    direction: f64,
    /// The player's turn then.
    turn: f64,
}

pub(super) struct Hits {
    layer: Item,
    art: Symbol,
    /// The player's turn now, in radians on the ground.
    turn: f64,
    marks: Vec<Mark>,
}

impl Hits {
    /// In HUD units.
    const RADIUS: f64 = 230.;
    /// The mark's last frame, which is empty.
    const END: usize = 48;
    /// The game tells the turn each tick. Less than this is no turn.
    const LEAST_TURN: f64 = 0.0001;

    pub fn new(scene: &Scene<'_>, layer: Item) -> Reply<Self> {
        Ok(Self {
            layer,
            art: scene.symbol("DirectionHitMark")?,
            turn: 0.,
            marks: Vec::new(),
        })
    }

    pub fn hit(&mut self, scene: &Scene<'_>, direction: f64) -> Reply<()> {
        let mark = Mark {
            clip: scene.spawn(self.layer, self.art, "mark")?,
            direction,
            turn: self.turn,
        };
        self.place(scene, &mark)?;
        self.marks.push(mark);
        Ok(())
    }

    fn place(&self, scene: &Scene<'_>, mark: &Mark) -> Reply<()> {
        let (x, y) = scene.window_centre(self.layer);
        // Counter-clockwise from the right, as the ground is seen from above.
        let angle = mark.turn - self.turn + mark.direction;
        scene.place(
            mark.clip,
            x + angle.cos() * Self::RADIUS,
            y - angle.sin() * Self::RADIUS,
        )?;
        scene.turn(mark.clip, (FRAC_PI_2 - angle).to_degrees())
    }

    pub fn turn(&mut self, scene: &Scene<'_>, turn: f64) -> Reply<()> {
        if (turn - self.turn).abs() <= Self::LEAST_TURN {
            return Ok(());
        }
        self.turn = turn;
        self.marks
            .iter()
            .try_for_each(|mark| self.place(scene, mark))
    }

    pub fn clear(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.marks
            .drain(..)
            .try_for_each(|mark| scene.remove(mark.clip))
    }

    /// The step after this would bring a mark's end.
    pub fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        for mark in std::mem::take(&mut self.marks) {
            if scene.frame(mark.clip)? + 1 == Self::END {
                scene.remove(mark.clip)?;
            } else {
                self.marks.push(mark);
            }
        }
        Ok(())
    }
}
