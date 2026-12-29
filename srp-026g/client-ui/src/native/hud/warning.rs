//! The warning that the server does not answer.
#![forbid(unsafe_code)]
use super::frame::{Frame, Slot};
use super::read::{exactly, text, uint};
use crate::Value;
use crate::ui::{Clip, Label, Scene};
use std::time::Duration;
use ui_model::{Fault, Reply};

/// Told again and again while it lasts. It goes `hold` after the last.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Message {
    pub text: String,
    pub hold: Duration,
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        if name != "set_warning_message" {
            return Err(Fault::UnknownMethod);
        }
        let [words, ms] = exactly(args)?;
        Ok(Self {
            text: text(words)?,
            hold: Duration::from_millis(uint(ms)?.into()),
        })
    }
}

/// Where the warning is on its way in and out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Life {
    /// Not told yet. The slot hangs by the art's own words.
    Untold,
    Coming {
        until: Duration,
    },
    Up {
        until: Duration,
    },
    Going,
    Gone,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Event {
    /// To stay until then, `anew` in other words than before.
    Told {
        until: Duration,
        anew: bool,
    },
    /// The movie's next frame is due and this one of the art's is shown.
    Frame(usize),
    /// The view's clock.
    Clock(Duration),
    NewMatch,
}

/// What a step does with the clip.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Act {
    Enter,
    Stand,
    Leave,
    Vanish,
}

impl Life {
    /// The frame the art comes in to.
    const IN: usize = 8;
    /// Its last frame. Nothing is left of the warning there.
    const OUT: usize = 16;

    fn on(self, event: Event) -> (Self, Option<Act>) {
        use Event::*;
        match (self, event) {
            (_, Told { until, anew: true }) | (Self::Untold | Self::Gone, Told { until, .. }) => {
                (Self::Coming { until }, Some(Act::Enter))
            }
            (Self::Coming { .. }, Told { until, .. }) => (Self::Coming { until }, None),
            (Self::Up { .. }, Told { until, .. }) => (Self::Up { until }, None),
            // It goes all the way, and the next word brings it back.
            (Self::Going, Told { .. }) => (self, None),
            (Self::Coming { until }, Frame(Self::IN)) => (Self::Up { until }, Some(Act::Stand)),
            // The step after this would bring the last frame.
            (Self::Going, Frame(frame)) if frame + 1 == Self::OUT => {
                (Self::Gone, Some(Act::Vanish))
            }
            (Self::Coming { until } | Self::Up { until }, Clock(now)) if now > until => {
                (Self::Going, Some(Act::Leave))
            }
            (Self::Coming { .. } | Self::Up { .. } | Self::Going, NewMatch) => {
                (Self::Gone, Some(Act::Vanish))
            }
            (_, Frame(_) | Clock(_) | NewMatch) => (self, None),
        }
    }
}

pub(super) struct Warning {
    life: Life,
    clip: Clip,
    /// The art's frame it leaves from.
    leaves: usize,
    /// The ground with the words and the sign on it.
    board: Clip,
    words: Label,
    sign: Clip,
    /// The board's width in the art, and the room left and right of the
    /// words there.
    width: f64,
    left: f64,
    right: f64,
}

impl Warning {
    /// The board is this much wider than its text.
    const BORDER: f64 = 40.;

    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let clip = scene.spawn(
            frame.slot(Slot::Warning),
            scene.symbol("SrvWarningMessage")?,
            "art",
        )?;
        let part = |parent, name| scene.clip(parent, name).ok_or(Fault::Artwork);
        let board = part(part(clip, "mc_text")?, "mc_text_w")?;
        let words = scene.label(board, "contextText").ok_or(Fault::Artwork)?;
        scene.keep_look(words)?;
        let (width, _) = scene.size(board);
        let (left, _) = scene.position(words)?;
        let warning = Self {
            life: Life::Untold,
            clip,
            leaves: scene.frame_named(clip, "hide").ok_or(Fault::Artwork)?,
            board,
            words,
            sign: part(board, "icon")?,
            width,
            left,
            right: width - left - scene.size(words).0,
        };
        warning.act(scene, Act::Vanish)?;
        Ok(warning)
    }

    pub fn handle(&mut self, scene: &Scene<'_>, frame: &Frame, message: &Message) -> Reply<()> {
        frame.raise(scene, Slot::Warning)?;
        if self.life == Life::Gone {
            // The movie had taken it off the screen, and lays everything
            // out again for what comes onto it.
            frame.reflow(scene)?;
        }
        let anew = scene.rewrite(self.words, &message.text)?;
        if anew {
            self.fit(scene)?;
        }
        let until = scene.now() + message.hold;
        self.step(scene, Event::Told { until, anew })
    }

    /// Stretches the ground to its text. What stands on it keeps its shape.
    fn fit(&self, scene: &Scene<'_>) -> Reply<()> {
        let width = (scene.text_width(self.words)? + Self::BORDER).trunc();
        let stretch = width / self.width;
        let back = 1. / stretch;
        scene.stretch(self.board, (stretch, 1.))?;
        scene.stretch(self.words, (back, 1.))?;
        scene.place_x(self.words, self.left * back)?;
        scene.set_field_width(self.words, width - self.left - self.right)?;
        scene.stretch(self.sign, (back, 1.))?;
        let sign = scene.size(self.sign).0;
        scene.place_x(self.sign, width * 0.5 * back - sign * 0.5)
    }

    fn step(&mut self, scene: &Scene<'_>, event: Event) -> Reply<()> {
        let (life, act) = self.life.on(event);
        self.life = life;
        act.map_or(Ok(()), |act| self.act(scene, act))
    }

    fn act(&self, scene: &Scene<'_>, act: Act) -> Reply<()> {
        match act {
            Act::Enter => {
                scene.show(self.clip, true)?;
                scene.play_from(self.clip, 0)
            }
            Act::Stand => scene.stop(self.clip),
            Act::Leave => scene.play_from(self.clip, self.leaves),
            Act::Vanish => {
                scene.show(self.clip, false)?;
                scene.stop_at(self.clip, 0)
            }
        }
    }

    pub fn new_match(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.step(scene, Event::NewMatch)
    }

    pub fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.step(scene, Event::Frame(scene.frame(self.clip)?))
    }

    pub fn tick(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.step(scene, Event::Clock(scene.now()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const fn at(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn told(ms: u64) -> Event {
        Event::Told {
            until: at(ms + 1000),
            anew: false,
        }
    }

    /// The life after these events, and what they did.
    fn after(mut life: Life, events: &[Event]) -> (Life, Vec<Act>) {
        let mut acts = Vec::new();
        for &event in events {
            let (next, act) = life.on(event);
            life = next;
            acts.extend(act);
        }
        (life, acts)
    }

    #[test]
    fn it_stays_as_long_as_it_is_told() {
        use Event::{Clock, Frame};
        let (up, acts) = after(
            Life::Untold,
            &[told(0), Frame(0), told(40), Frame(7), Frame(8), told(900)],
        );
        assert_eq!(up, Life::Up { until: at(1900) });
        assert_eq!(acts, [Act::Enter, Act::Stand]);
        // Not at the time itself, only past it.
        assert_eq!(after(up, &[Clock(at(1900))]), (up, vec![]));
        let (gone, acts) = after(up, &[Clock(at(1901)), Frame(9), Frame(14), Frame(15)]);
        assert_eq!((gone, acts), (Life::Gone, vec![Act::Leave, Act::Vanish]));
        assert_eq!(after(gone, &[told(3000)]).1, [Act::Enter]);
    }

    #[test]
    fn it_can_go_before_it_is_up() {
        let coming = Life::Coming { until: at(1000) };
        let slow = after(coming, &[Event::Frame(3), Event::Clock(at(1200))]);
        assert_eq!(slow, (Life::Going, vec![Act::Leave]));
    }

    #[test]
    fn told_while_it_goes_it_still_goes_but_other_words_come_at_once() {
        assert_eq!(after(Life::Going, &[told(0)]), (Life::Going, vec![]));
        let anew = Event::Told {
            until: at(1000),
            anew: true,
        };
        for life in [Life::Going, Life::Up { until: at(5) }] {
            let coming = Life::Coming { until: at(1000) };
            assert_eq!(after(life, &[anew]), (coming, vec![Act::Enter]));
        }
    }

    #[test]
    fn a_new_match_begins_without_it() {
        let up = Life::Up { until: at(1000) };
        assert_eq!(after(up, &[Event::NewMatch]).0, Life::Gone);
        let never = after(Life::Untold, &[Event::NewMatch]);
        assert_eq!(never, (Life::Untold, vec![]));
    }
}
