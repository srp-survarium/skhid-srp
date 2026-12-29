//! The use prompt: what the player may do here, or how far they are with
//! it. The game, our patches' offers and Freeze Tag share its one line.
#![forbid(unsafe_code)]
use super::frame::{Frame, Interface, Slot, Texts};
use super::read::{exactly, int, text};
use crate::Value;
use crate::ui::{Clip, Label, Scene};
use std::num::NonZeroI32;
use ui_model::{Fault, Reply};

/// A line of the prompt, and how far what it says is done, in per cent.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub(super) struct Line {
    pub text: String,
    pub progress: Option<NonZeroI32>,
}

/// A pickup's text, by its key, with the value it names if it has one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Offer {
    pub key: String,
    pub value: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Message {
    /// The game's own line, also an empty one.
    Use(Line),
    /// Our patches' offer, over the game's text until it is taken back.
    Offer(Option<Offer>),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_context" => {
                // The time was the old movie's to ignore, too.
                let [words, progress, ms] = exactly(args)?;
                int(ms)?;
                Ok(Self::Use(Line {
                    text: text(words)?,
                    progress: NonZeroI32::new(int(progress)?),
                }))
            }
            "show_artefact_offer" => {
                let (key, value) = match args {
                    [key] => (text(key)?, None),
                    [key, value] => (text(key)?, Some(text(value)?)),
                    _ => return Err(Fault::Argument),
                };
                Ok(Self::Offer(
                    (!key.is_empty()).then_some(Offer { key, value }),
                ))
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}

/// Whose line the prompt has now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Says<'a> {
    /// The game's own.
    Use(&'a Line),
    Offer(&'a Offer),
    Mode(&'a Line),
}

/// All that was told, also what something else covers now: the game tells
/// each of them only when it changes.
#[derive(Default)]
struct Told {
    line: Line,
    offer: Option<Offer>,
    /// A mode's own line over both: Freeze Tag's.
    mode: Option<Line>,
}

impl Told {
    /// `None` hides the prompt. A mode's line and an offer wait while a line
    /// is typed, and an offer waits under the kits too.
    fn says(&self, interface: Interface) -> Option<Says<'_>> {
        match (&self.mode, &self.offer) {
            (Some(line), _) => (!interface.typing()).then_some(Says::Mode(line)),
            (None, Some(offer)) => {
                (!interface.typing() && !interface.kits()).then_some(Says::Offer(offer))
            }
            (None, None) => Some(Says::Use(&self.line)),
        }
    }
}

pub(super) struct Prompt {
    told: Told,
    art: Clip,
    words: Label,
    bar: Clip,
    /// The done part of the bar, which the art cuts by it.
    done: Clip,
}

impl Prompt {
    /// All of the bar, in its own units.
    const WHOLE: f64 = 111.;
    /// A mode's bar is as long as the one under the game's "Progress:
    /// 100%", and not as its own sentence.
    const MODE_BAR: f64 = 120.;

    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let art = scene.spawn(
            frame.slot(Slot::Prompt),
            scene.symbol("SrvContextInfo")?,
            "art",
        )?;
        // The art's second frame is its first with the bar.
        scene.stop_at(art, 1)?;
        let part = |parent, name| scene.clip(parent, name).ok_or(Fault::Artwork);
        let bar = part(art, "progress_indicator")?;
        let prompt = Self {
            told: Told::default(),
            art,
            words: scene.label(art, "contextText").ok_or(Fault::Artwork)?,
            bar,
            done: part(bar, "mask_")?,
        };
        prompt.draw(scene, frame)?;
        Ok(prompt)
    }

    pub fn handle(&mut self, scene: &Scene<'_>, frame: &Frame, message: Message) -> Reply<()> {
        match message {
            Message::Use(line) => self.told.line = line,
            Message::Offer(offer) => self.told.offer = offer,
        }
        self.draw(scene, frame)
    }

    /// A mode's line, or none any more.
    pub fn mode(&mut self, scene: &Scene<'_>, frame: &Frame, line: Option<Line>) -> Reply<()> {
        self.told.mode = line;
        self.draw(scene, frame)
    }

    /// The mode takes its own line back.
    pub fn new_match(&mut self, scene: &Scene<'_>, frame: &Frame) -> Reply<()> {
        self.told.line = Line::default();
        self.told.offer = None;
        self.draw(scene, frame)
    }

    /// Also when the kits, the chat or the texts change under it.
    pub fn draw(&self, scene: &Scene<'_>, frame: &Frame) -> Reply<()> {
        let says = self.told.says(frame.interface());
        scene.show(self.art, says.is_some())?;
        match says {
            None => Ok(()),
            Some(Says::Offer(offer)) => {
                scene.set_text(self.words, &offer.words(frame.texts()))?;
                scene.show(self.bar, false)
            }
            Some(Says::Use(line)) => {
                scene.set_text(self.words, &line.text)?;
                self.progress(scene, line, scene.text_width(self.words)? + 10.)
            }
            Some(Says::Mode(line)) => {
                scene.set_text(self.words, &line.text)?;
                self.progress(scene, line, Self::MODE_BAR)
            }
        }
    }

    fn progress(&self, scene: &Scene<'_>, line: &Line, width: f64) -> Reply<()> {
        scene.show(self.bar, line.progress.is_some())?;
        let Some(percent) = line.progress else {
            return Ok(());
        };
        scene.set_width(self.bar, width)?;
        scene.set_width(self.done, Self::WHOLE * (f64::from(percent.get()) / 100.))
    }
}

impl Offer {
    fn words(&self, texts: &Texts) -> String {
        texts.format(&self.key, &[self.value.as_deref().unwrap_or_default()])
    }
}

#[cfg(test)]
mod tests {
    use super::super::frame::Look;
    use super::*;

    fn line(text: &str) -> Line {
        Line {
            text: text.to_owned(),
            progress: None,
        }
    }

    #[test]
    fn one_line_at_a_time_and_none_of_them_is_lost() {
        let plain = Interface::default();
        let typing = plain.look(Look::Typing(true));
        let kits = plain.look(Look::Kits(true));
        let offer = Offer {
            key: "st_pickup_item".to_owned(),
            value: None,
        };
        let mut told = Told {
            line: line("Open"),
            offer: Some(offer.clone()),
            mode: Some(line("Frozen")),
        };
        // A mode's line stands over the kits, the pause's own.
        for (interface, says) in [
            (plain, Some(Says::Mode(&line("Frozen")))),
            (kits, Some(Says::Mode(&line("Frozen")))),
            (typing, None),
        ] {
            assert_eq!(told.says(interface), says);
        }
        told.mode = None;
        for (interface, says) in [
            (plain, Some(Says::Offer(&offer))),
            (kits, None),
            (typing, None),
        ] {
            assert_eq!(told.says(interface), says);
        }
        told.offer = None;
        for interface in [plain, kits, typing] {
            assert_eq!(told.says(interface), Some(Says::Use(&line("Open"))));
        }
    }
}
