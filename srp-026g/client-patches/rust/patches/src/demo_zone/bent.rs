//! `srp_demo bent`, `bent-away` and `deep` (#5081): space in the zone is not flat. sm_4_0/demo/bent.ps follows each
//! pixel's line of sight through it and reads the finished picture where the line meets the scene; what the picture
//! does not hold there takes the colours of bent_soft.ps's small layer. bent_show.ps lays it on the screen.

use super::{Shown, level};
use crate::vostok::Thread;
use crate::vostok::demo_zone::{Layer, Onto, Painting, Program, Seen};

/// The size of bent_soft.ps's layer (its SOFT).
const SOFT: [u32; 2] = [160, 90];
/// R16G16B16A16_FLOAT: a colour, and in alpha the view depth or how much is bent.
const FORMAT: u32 = 10;
/// The seconds in which `deep` grows to its length: one sees it begin.
const GROWS: f32 = 2.0;

/// What is done to space in the zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bend {
    /// Lines of sight bend to its middle, as light does by a heavy thing.
    Towards,
    /// They bend away from it.
    Away,
    /// It is longer inside than outside, along the way one looks when that begins.
    Deep,
}

impl Bend {
    /// bent.ps's `much` at a strength of 1: the natural logarithm of how many metres long one is in the zone's middle,
    /// for `Deep` how many more there are of one.
    const fn much(self) -> f32 {
        match self {
            Bend::Towards => 1.0,
            Bend::Away => -0.3,
            // Some 5 m more a metre of the radius: seen from the zone's edge, the end of a corridor of 15 to 30 m looks 3.3
            // to 2.2 times as far in a zone of 8 m, 2.5 to 1.7 times in one of 5 m.
            Bend::Deep => 5.0,
        }
    }
}

/// The way a zone is stretched along, and since when.
#[derive(Clone, Copy)]
struct Aim {
    centre: [f32; 3],
    along: [f32; 3],
    since: f32,
}

pub(super) struct Bent {
    bend: Bend,
    /// Kept while the zone stays in its place.
    aim: Option<Aim>,
    soft: Layer,
    /// The bent picture, at the picture's size.
    whole: Option<Layer>,
    soften: Program,
    follow: Program,
    show: Program,
}

impl Bent {
    pub(super) fn make(thread: &Thread, bend: Bend) -> Option<Bent> {
        Some(Bent {
            bend,
            aim: None,
            soft: Layer::make(thread, SOFT, FORMAT)?,
            whole: None,
            soften: Program::make(thread, include_bytes!("bent_soft.ps.dxbc"))?,
            follow: Program::make(thread, include_bytes!("bent.ps.dxbc"))?,
            show: Program::make(thread, include_bytes!("bent_show.ps.dxbc"))?,
        })
    }

    pub(super) fn bend(&self) -> Bend {
        self.bend
    }

    /// bent.ps's `demo_own()` for this frame: the way it stretches along (none: 0), and how much.
    pub(super) fn own(&mut self, shown: &Shown, seen: &Seen) -> [f32; 4] {
        let much = self.bend.much() * shown.strength;
        match self.bend {
            Bend::Towards | Bend::Away => [0.0, 0.0, 0.0, much],
            Bend::Deep => {
                let kept = self.aim.filter(|aim| aim.centre == shown.centre);
                let aim = kept.unwrap_or_else(|| Aim { centre: shown.centre, along: level(seen.look()), since: seen.time });
                self.aim = Some(aim);
                let [x, y, z] = aim.along;
                [x, y, z, much * grown(seen.time - aim.since)]
            }
        }
    }

    /// None: the device refused the layer.
    pub(super) fn paint(&mut self, thread: &Thread, painting: &Painting<'_>) -> Option<()> {
        let kept = self.whole.take().filter(|whole| whole.size() == painting.size());
        let whole = self.whole.insert(kept.or_else(|| Layer::make(thread, painting.size(), FORMAT))?);
        painting.draw(&self.soften, Onto::Layer(&self.soft), &[]);
        painting.draw(&self.follow, Onto::Layer(whole), &[self.soft.view()]);
        painting.draw(&self.show, Onto::Picture, &[whole.view()]);
        Some(())
    }
}

/// How much of its length `deep` has so many seconds after it began.
fn grown(seconds: f32) -> f32 {
    let part = (seconds / GROWS).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corridor_grows_to_its_length_and_stays() {
        assert_eq!([grown(0.0), grown(GROWS / 2.0), grown(GROWS), grown(100.0)], [0.0, 0.5, 1.0, 1.0]);
    }
}
