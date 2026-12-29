//! The view of a dead player: while the respawn is counted down it loses
//! its brightness and colour under a dark rim that narrows, with three
//! faint dims like a slowing heartbeat, and clears at once when the count is
//! gone (docs/notes/death-eyes.md). Over that, plain black when the corpse
//! was shot (docs/notes/corpse-shot-dark.md).
//!
//! It lies in screen pixels under the interface, so the count and the kits
//! stay readable, and hiding the interface leaves it.
#![forbid(unsafe_code)]
use crate::native::hud::modes::values::{Millis, Moment};
use crate::ui::{Area, Canvas, Item, Pen, Scene, Stop};
use std::f64::consts::PI;
use std::num::NonZeroU32;
use ui_model::Reply;

/// The time left in the game's line, the `MM:SS` at its end. The game
/// rounds it up to whole seconds and writes no line at 0.
fn seconds_left(line: &str) -> Option<NonZeroU32> {
    let (before, seconds) = line.rsplit_once(':')?;
    let digit = |c: char| c.is_ascii_digit();
    let minutes = &before[before.trim_end_matches(digit).len()..];
    let seconds = seconds.parse::<u32>().ok()?;
    let minutes = minutes.parse::<u32>().ok()?.checked_mul(60)?;
    NonZeroU32::new(minutes.checked_add(seconds)?)
}

/// How far a countdown is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Count {
    left: NonZeroU32,
    began: Moment,
    /// When the game last told another number, from the beginning.
    told: Millis,
    /// The end as it is known since then, from the beginning.
    whole: Millis,
}

impl Count {
    /// The game tells a number a second. When one is later than this, the
    /// count stands (a stopped world, a match's end) and so does the view.
    const PATIENCE: u32 = 1100;

    /// The numbers change as the time left reaches them, so each says the
    /// end anew. The first is right only for a respawn of whole seconds.
    fn told(count: Option<Self>, left: NonZeroU32, now: Moment) -> Self {
        let began = count.map_or(now, |count| count.began);
        let told = now.since(began);
        let whole = left.get().saturating_mul(1000).saturating_add(told.get());
        Self {
            left,
            began,
            told,
            whole: Millis::new(whole),
        }
    }

    /// The share of the count that is over.
    fn gone(self, now: Moment) -> f64 {
        let latest = self.told.get().saturating_add(Self::PATIENCE);
        let gone = now.since(self.began).get().min(latest);
        (f64::from(gone) / f64::from(self.whole.get())).min(1.)
    }
}

/// How dark the view is at a share of the count.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Shade(f64);

impl Shade {
    /// Each dim: its middle and its half width, as shares of the count, and
    /// how dark it gets.
    const DIMS: [(f64, f64, f64); 3] = [(0.22, 0.03, 0.1), (0.48, 0.035, 0.1), (0.74, 0.04, 0.12)];

    fn dim(self) -> f64 {
        Self::DIMS
            .into_iter()
            .map(|(middle, half, depth)| ((self.0 - middle) / half, depth))
            .filter(|(off, _)| off.abs() < 1.)
            .map(|(off, depth)| depth * 0.5 * (1. + (PI * off).cos()))
            .sum()
    }

    fn wash(self) -> f64 {
        0.6 * self.0.powf(1.2)
    }

    /// The wash, the rim that closes in from outside the screen, and a
    /// shadow from the top.
    fn draw(self, pen: &mut Pen<'_>, (width, height): (f64, f64)) {
        let gone = self.0;
        let black = |at, alpha| Stop { at, rgb: 0, alpha };
        let screen = Area {
            x: 0.,
            y: 0.,
            width,
            height,
        };
        pen.fill(0x161616, self.wash());
        pen.rect(screen);

        let dim = self.dim();
        let clear = 255. * (0.58 - 0.33 * gone);
        let rim = (0.85 * gone.sqrt()).max(dim);
        let around = Area {
            x: -width * 0.15,
            y: -height * 0.3,
            width: width * 1.3,
            height: height * 1.6,
        };
        let edge = (clear + 107.).min(255.);
        pen.fill_outward(
            around,
            &[black(0., dim), black(clear, dim), black(edge, rim)],
        );
        pen.rect(screen);

        let top = Area {
            height: height * 0.6,
            ..screen
        };
        pen.fill_down(top, &[black(0., 0.2 * gone), black(255., 0.)]);
        pen.rect(top);
        pen.end_fill();
    }
}

pub(super) struct DeathView {
    shade: Canvas,
    /// The respawn's countdown. Without one the player lives, or no respawn
    /// is coming.
    count: Option<Count>,
    /// What the shade's canvas has now, and for which size of the screen.
    drawn: Option<(Shade, (u32, u32))>,
    black: Canvas,
}

impl DeathView {
    pub fn new(scene: &Scene<'_>, slot: Item) -> Reply<Self> {
        let view = Self {
            shade: scene.canvas(slot, "shade")?,
            count: None,
            drawn: None,
            black: scene.canvas(slot, "black")?,
        };
        scene.show(view.shade, false)?;
        scene.show(view.black, false)?;
        view.fill_black(scene)?;
        Ok(view)
    }

    /// The line of the countdown, as it stands: empty without one.
    pub fn respawn(&mut self, scene: &Scene<'_>, line: &str) -> Reply<()> {
        let left = seconds_left(line);
        if left == self.count.map(|count| count.left) {
            return Ok(());
        }
        let now = Moment::at(scene.now());
        self.count = left.map(|left| Count::told(self.count, left, now));
        self.frame(scene)
    }

    /// The whole view black, whatever the countdown does.
    pub fn set_black(&mut self, scene: &Scene<'_>, black: bool) -> Reply<()> {
        scene.show(self.black, black)?;
        self.frame(scene)
    }

    pub fn resize(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.fill_black(scene)?;
        self.frame(scene)
    }

    pub fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let now = Moment::at(scene.now());
        let size = scene.window_size();
        let next = self.count.map(|count| (Shade(count.gone(now)), size));
        if next == self.drawn {
            return Ok(());
        }
        self.drawn = next;
        if let Some((shade, size)) = next {
            let size = (size.0.into(), size.1.into());
            scene.draw(self.shade, |pen| shade.draw(pen, size))?;
        }
        scene.show(self.shade, next.is_some())
    }

    fn fill_black(&self, scene: &Scene<'_>) -> Reply<()> {
        let (width, height) = scene.window_size();
        scene.draw(self.black, |pen| {
            pen.fill(0, 1.);
            pen.rect(Area {
                x: 0.,
                y: 0.,
                width: width.into(),
                height: height.into(),
            });
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(ms: u64) -> Moment {
        Moment::at(Duration::from_millis(ms))
    }

    fn seconds(n: u32) -> NonZeroU32 {
        NonZeroU32::new(n).unwrap()
    }

    #[test]
    fn the_time_is_the_end_of_the_line_in_any_language() {
        for (line, left) in [
            ("Respawn in 00:05", Some(5)),
            ("Відродження через: 01:10", Some(70)),
            ("12:00", Some(720)),
            ("", None),
            ("Respawn in 00:00", None),
            ("Respawn in", None),
            ("Respawn: 5", None),
            ("Respawn in 00:05 s", None),
        ] {
            assert_eq!(seconds_left(line), left.map(seconds), "{line}");
        }
    }

    #[test]
    fn a_count_ends_when_its_last_number_says() {
        let first = Count::told(None, seconds(5), at(1000));
        assert_eq!(first.gone(at(1000)), 0.);
        assert_eq!(first.gone(at(2000)), 0.2);
        // It was 4.6 s when the first number came.
        let second = Count::told(Some(first), seconds(4), at(1600));
        assert_eq!(second.gone(at(1600)), 600. / 4600.);
        let last = Count::told(Some(second), seconds(1), at(4600));
        assert_eq!(last.gone(at(5600)), 1.);
        assert_eq!(last.gone(at(5700)), 1.);
    }

    #[test]
    fn a_late_number_stops_the_view_where_it_is() {
        let count = Count::told(None, seconds(5), at(0));
        let late = count.gone(at(1100));
        assert_eq!(late, 0.22);
        assert_eq!(count.gone(at(9000)), late);
        // The next one goes on from the time that passed.
        let next = Count::told(Some(count), seconds(4), at(3000));
        assert_eq!(next.gone(at(3000)), 3000. / 7000.);
    }

    #[test]
    fn the_view_darkens_but_for_three_dims_and_never_to_black() {
        let open = |gone: f64| (1. - Shade(gone).wash()) * (1. - Shade(gone).dim());
        assert_eq!(open(0.), 1.);
        for (gone, middle) in [(0.25, 0.89), (0.5, 0.71), (0.75, 0.52), (1., 0.4)] {
            assert!((open(gone) - middle).abs() < 0.03, "{gone}: {}", open(gone));
        }
        assert_eq!(Shade(0.35).dim(), 0.);
        assert!((Shade(0.48).dim() - 0.1).abs() < 1e-12);
    }
}
