//! The slots of the protective device: each team's artefacts fill them from
//! its end, and beside the row is how many it brought.
#![forbid(unsafe_code)]
use super::caption::Caption;
use crate::native::hud::modes::values::Points;
use crate::ui::{Clip, Scene, Symbol};
use ui_model::{Fault, Reply};

/// What lies in a slot, by the art's frames.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Holds {
    Nothing,
    Own,
    Enemy,
}

/// Slot `at` of a row of `slots`. The own team fills it from the left.
fn holds(at: u32, slots: u32, points: Points) -> Holds {
    if slots - at <= points.enemy {
        Holds::Enemy
    } else if at < points.own {
        Holds::Own
    } else {
        Holds::Nothing
    }
}

pub(super) struct SlotRow {
    row: Clip,
    art: Symbol,
    slots: Vec<Clip>,
    own: Caption,
    enemy: Caption,
}

impl SlotRow {
    const STEP: f64 = 20.;
    /// From the row to the end of the own count, and to the start of the
    /// other.
    const GAPS: (f64, f64) = (20., 14.);

    pub fn new(scene: &Scene<'_>, bar: Clip) -> Reply<Self> {
        // Two names nobody writes. The bar is centred by its width, and
        // theirs is in it.
        for name in ["team_1", "team_2"] {
            scene.show(Caption::boxed(scene, bar, name)?.clip(), false)?;
        }
        Ok(Self {
            row: scene.clip(bar, "art_teams").ok_or(Fault::Artwork)?,
            art: scene.symbol("ArtifactMC")?,
            slots: Vec::new(),
            own: Caption::boxed(scene, bar, "team_1_progress")?,
            enemy: Caption::boxed(scene, bar, "team_2_progress")?,
        })
    }

    pub fn draw(&mut self, scene: &Scene<'_>, slots: u32, points: Points) -> Reply<()> {
        while self.slots.len() > slots as usize {
            if let Some(slot) = self.slots.pop() {
                scene.remove(slot)?;
            }
        }
        while self.slots.len() < slots as usize {
            let slot = scene.spawn(self.row.into(), self.art, "slot")?;
            scene.place_x(slot, self.slots.len() as f64 * Self::STEP)?;
            self.slots.push(slot);
        }
        for (at, &slot) in (0..slots).zip(&self.slots) {
            scene.stop_at(slot, holds(at, slots, points) as usize)?;
        }
        self.own.tell(scene, &points.own.to_string())?;
        self.enemy.tell(scene, &points.enemy.to_string())?;

        let left = -f64::from(slots) * Self::STEP / 2.;
        scene.place_x(self.row, left)?;
        scene.place_x(self.own.clip(), left - Self::GAPS.0)?;
        // A filled slot at either end shines over it, and the count makes
        // room.
        let right = left + scene.size(self.row).0;
        scene.place_x(self.enemy.clip(), right + Self::GAPS.1)
    }

    pub fn show(&self, scene: &Scene<'_>, shown: bool) -> Reply<()> {
        [self.row, self.own.clip(), self.enemy.clip()]
            .into_iter()
            .try_for_each(|part| scene.show(part, shown))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_team_fills_the_row_from_its_end() {
        let row = |own, enemy| (0..5).map(move |at| holds(at, 5, Points { own, enemy }));
        use Holds::{Enemy, Nothing, Own};
        assert!(row(0, 0).eq([Nothing; 5]));
        assert!(row(2, 1).eq([Own, Own, Nothing, Nothing, Enemy]));
        assert!(row(0, 5).eq([Enemy; 5]));
        assert!(row(7, 0).eq([Own; 5]));
        // The movie drew the enemy's over the own where both reach.
        assert!(row(4, 3).eq([Own, Own, Enemy, Enemy, Enemy]));
    }
}
