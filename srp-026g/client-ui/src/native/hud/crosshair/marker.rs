//! The marker of a hit of the player's: up to three strokes in each corner
//! round the crosshair, the more the harder the hit. It holds, then the art
//! fades it out. A kill's has its outermost stroke in red.
#![forbid(unsafe_code)]
use super::HitMarkers;
use crate::native::motion::Deadline;
use crate::ui::{Clip, Scene, Section, Then};
use std::time::Duration;
use ui_model::{Fault, Reply};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Blow {
    Hit,
    Kill,
}

impl HitMarkers {
    fn has(self, blow: Blow) -> bool {
        match self {
            Self::All => true,
            Self::Kills => blow == Blow::Kill,
            Self::None => false,
        }
    }
}

/// How many strokes a corner has, in thirds of the strength.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Strokes {
    One = 1,
    Two,
    Three,
}

impl Strokes {
    /// `None` for a blow of no strength.
    fn of(strength: f64) -> Option<Self> {
        match (strength * 3.).ceil() {
            ..=0. => None,
            ..=1. => Some(Self::One),
            ..=2. => Some(Self::Two),
            _ => Some(Self::Three),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Clear,
    /// Drawn in full until then.
    Held {
        blow: Blow,
        strokes: Strokes,
        until: Deadline,
    },
    /// The strokes it held go out, frame by frame.
    Fading(Blow),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Event {
    Struck {
        blow: Blow,
        strokes: Strokes,
        hold: Duration,
    },
    /// A blow of no strength, and another match.
    Nothing,
    /// The player chose other markers.
    Chosen,
    /// The view's clock moved.
    Tick,
    /// The fade is over.
    Faded,
}

impl State {
    fn step(self, event: Event, now: Duration) -> Self {
        match (self, event) {
            // A kill's marker is seen to its end: only another kill takes
            // its place.
            (
                Self::Held {
                    blow: Blow::Kill, ..
                }
                | Self::Fading(Blow::Kill),
                Event::Nothing
                | Event::Struck {
                    blow: Blow::Hit, ..
                },
            ) => self,
            (
                _,
                Event::Struck {
                    blow,
                    strokes,
                    hold,
                },
            ) => Self::Held {
                blow,
                strokes,
                until: Deadline::after(now, hold),
            },
            (_, Event::Nothing | Event::Chosen) | (Self::Fading(_), Event::Faded) => Self::Clear,
            (Self::Held { blow, until, .. }, Event::Tick) if until.passed(now) => {
                Self::Fading(blow)
            }
            (_, Event::Tick | Event::Faded) => self,
        }
    }
}

pub(super) struct Marker {
    /// The four corners together, with the frames of the fade.
    fade: Clip,
    /// Each corner's strokes from the inside out: white, then red.
    corners: [[Clip; 3]; 4],
    markers: HitMarkers,
    state: State,
}

impl Marker {
    /// The strokes are gone in its last frame.
    const FADE: Section = Section::new(0, 19);

    pub fn new(scene: &Scene<'_>, fade: Clip) -> Reply<Self> {
        let part = |parent, name| scene.clip(parent, name).ok_or(Fault::Artwork);
        let corners = part(fade, "barsContainer")?;
        let corner = |name| {
            let corner = part(corners, name)?;
            // The art adds a stroke a frame, and its last has them all.
            scene.stop_at(corner, 3)?;
            Ok([
                part(corner, "part_1")?,
                part(corner, "part_2")?,
                part(corner, "part_3")?,
            ])
        };
        let marker = Self {
            fade,
            corners: [
                corner("damage1")?,
                corner("damage2")?,
                corner("damage3")?,
                corner("damage4")?,
            ],
            markers: HitMarkers::All,
            state: State::Clear,
        };
        marker.draw(scene)?;
        Ok(marker)
    }

    pub fn hit(
        &mut self,
        scene: &Scene<'_>,
        blow: Blow,
        strength: f64,
        hold: Duration,
    ) -> Reply<()> {
        match Strokes::of(strength) {
            None => self.step(scene, Event::Nothing),
            Some(strokes) if self.markers.has(blow) => self.step(
                scene,
                Event::Struck {
                    blow,
                    strokes,
                    hold,
                },
            ),
            Some(_) => Ok(()),
        }
    }

    pub fn clear(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.step(scene, Event::Nothing)
    }

    pub fn set(&mut self, scene: &Scene<'_>, markers: HitMarkers) -> Reply<()> {
        if markers == self.markers {
            return Ok(());
        }
        self.markers = markers;
        self.step(scene, Event::Chosen)
    }

    pub fn tick(&mut self, scene: &Scene<'_>) -> Reply<()> {
        if !scene.playing(self.fade)? {
            // Only a fade takes this for its end.
            self.step(scene, Event::Faded)?;
        }
        self.step(scene, Event::Tick)
    }

    fn step(&mut self, scene: &Scene<'_>, event: Event) -> Reply<()> {
        let next = self.state.step(event, scene.now());
        if next == self.state {
            return Ok(());
        }
        self.state = next;
        self.draw(scene)
    }

    fn draw(&self, scene: &Scene<'_>) -> Reply<()> {
        let (blow, strokes) = match self.state {
            State::Clear => (Blow::Hit, 0),
            State::Held { blow, strokes, .. } => (blow, strokes as usize),
            State::Fading(_) => return scene.play(self.fade, Self::FADE, Then::Stay),
        };
        scene.stop_at(self.fade, 0)?;
        for corner in self.corners {
            for (stroke, n) in corner.into_iter().zip(1..) {
                let red = blow == Blow::Kill && n == strokes;
                scene.stop_at(stroke, red.into())?;
                scene.show(stroke, n <= strokes)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOLD: Duration = Duration::from_millis(200);

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn struck(blow: Blow, strokes: Strokes) -> Event {
        Event::Struck {
            blow,
            strokes,
            hold: HOLD,
        }
    }

    #[test]
    fn the_harder_the_hit_the_more_strokes() {
        for (strength, strokes) in [
            (0., None),
            (0.01, Some(Strokes::One)),
            (1. / 3., Some(Strokes::One)),
            (0.34, Some(Strokes::Two)),
            (0.7, Some(Strokes::Three)),
            (1., Some(Strokes::Three)),
            // More than the victim had left.
            (1.3, Some(Strokes::Three)),
        ] {
            assert_eq!(Strokes::of(strength), strokes, "{strength}");
        }
    }

    #[test]
    fn a_hit_holds_and_fades_and_the_next_starts_over() {
        let hit = State::Clear.step(struck(Blow::Hit, Strokes::Two), ms(50));
        assert_eq!(hit.step(Event::Tick, ms(250)), hit, "its time is not over");
        let fading = hit.step(Event::Tick, ms(251));
        assert_eq!(fading, State::Fading(Blow::Hit));
        assert_eq!(fading.step(Event::Tick, ms(900)), fading);
        assert_eq!(fading.step(Event::Faded, ms(900)), State::Clear);
        let again = fading.step(struck(Blow::Hit, Strokes::One), ms(300));
        let until = Deadline::after(ms(300), HOLD);
        assert_eq!(
            again,
            State::Held {
                blow: Blow::Hit,
                strokes: Strokes::One,
                until
            }
        );
        assert_eq!(again.step(Event::Nothing, ms(310)), State::Clear);
    }

    #[test]
    fn a_kill_is_seen_to_its_end() {
        let kill = State::Clear.step(struck(Blow::Kill, Strokes::Three), ms(0));
        let fading = kill.step(Event::Tick, ms(201));
        for state in [kill, fading] {
            for ignored in [struck(Blow::Hit, Strokes::Three), Event::Nothing] {
                assert_eq!(state.step(ignored, ms(100)), state);
            }
            // Another kill, or another choice of markers.
            let next = state.step(struck(Blow::Kill, Strokes::Three), ms(210));
            assert!(
                matches!(next, State::Held { until, .. } if until == Deadline::after(ms(210), HOLD))
            );
            assert_eq!(state.step(Event::Chosen, ms(210)), State::Clear);
        }
        assert_eq!(fading.step(Event::Faded, ms(800)), State::Clear);
    }

    #[test]
    fn the_setting_says_which_blows_are_marked() {
        use HitMarkers::{All, Kills, None};
        let marked = |markers: HitMarkers| [Blow::Hit, Blow::Kill].map(|blow| markers.has(blow));
        assert_eq!(marked(All), [true, true]);
        assert_eq!(marked(Kills), [false, true]);
        assert_eq!(marked(None), [false, false]);
    }
}
