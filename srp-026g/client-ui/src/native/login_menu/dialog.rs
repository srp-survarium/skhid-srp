//! The login's two dialogs: leaving the game, and the terms, which can be
//! accepted once they were scrolled to their end.
#![forbid(unsafe_code)]
use crate::events::PhysicalKey;
use crate::native::controls::{
    Body, Button, Confirm, ConfirmArt, ConfirmWords, Event, Grip, Happened, Keep, ScrollText, Skin,
};
use crate::native::focus::{self, Focus, Step};
use crate::native::words::Words;
use crate::ui::{Act, Item, Point, Scene, Stroke, Symbol};
use ui_model::{Fault, Reply};

/// The two buttons of every dialog.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Choice {
    Accept,
    Cancel,
}

/// A part of a dialog the pointer can be over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Part {
    Choice(Choice),
    /// The terms' own text, where the wheel scrolls by the line.
    Letters,
    Track,
    Thumb,
    Bar,
    Box,
}

pub(super) struct Art {
    confirm: ConfirmArt,
    accept: Symbol,
    terms: Symbol,
    letters: Symbol,
    bar: Symbol,
    title: Symbol,
}

impl Art {
    pub fn read(scene: &Scene<'_>) -> Reply<Self> {
        Ok(Self {
            confirm: ConfirmArt {
                background: scene.symbol("MessageSmallBackground")?,
                button: scene.symbol("SrvButtonSkinned")?,
            },
            accept: scene.symbol("SvButton1Focused")?,
            terms: scene.symbol("BackgroundEULA")?,
            letters: scene.symbol("EulaTextArea")?,
            bar: scene.symbol("SrvScrollBarSkinned")?,
            title: scene.symbol("BigLabel")?,
        })
    }
}

/// The player's word on the terms. Closing them without one declines.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Answer {
    Awaited,
    Given,
}

struct TermsWords {
    title: String,
    text: String,
}

struct Terms {
    node: Item,
    background: Item,
    title: Skin,
    letters: ScrollText,
    accept: Button,
    cancel: Button,
    words: TermsWords,
    answer: Answer,
}

impl Terms {
    fn new(scene: &Scene<'_>, layer: Item, art: &Art, words: &Words) -> Reply<Self> {
        let node = scene.group(layer, "terms")?;
        let background = scene.spawn(node, art.terms, "background")?;
        let (width, height) = scene.size(background);
        let bar = scene.spawn(node, art.bar, "bar")?;
        scene.place(bar, width - 20., 70.)?;
        let letters = scene.spawn(node, art.letters, "letters")?;
        scene.place(letters, 22., 66.)?;
        let letters = ScrollText::new(
            scene,
            letters,
            (width - 55., height - 135.),
            bar,
            height - 140.,
        )?;
        let title = scene.spawn(node, art.title, "title")?;
        scene.place(title, 18., 5.)?;
        let mut accept = Button::new(scene, scene.spawn(node, art.accept, "accept")?)?;
        accept.on(scene, Event::Enable(false))?;
        accept.set_caption(scene, words.say("accept"))?;
        let mut cancel = Button::new(scene, scene.spawn(node, art.confirm.button, "cancel")?)?;
        cancel.set_caption(scene, words.say("cancel").to_uppercase())?;
        let y = height - accept.size().1 - 12.;
        let x = width / 2. + 3.;
        scene.place(cancel.clip(), x, y)?;
        scene.place(accept.clip(), x - cancel.size().0 - 3., y)?;
        Ok(Self {
            node,
            background: background.into(),
            title: Skin::read(scene, title, Keep::All)?,
            letters,
            accept,
            cancel,
            words: TermsWords {
                title: words.say("EULA_label"),
                text: words.say("EULA"),
            },
            answer: Answer::Awaited,
        })
    }

    fn fill(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let title = self.title.show(scene, 0)?.ok_or(Fault::Artwork)?;
        scene.set_text(title, &self.words.title)?;
        self.letters.set_text(scene, &self.words.text)?;
        self.read_on(scene)
    }

    /// Once the last line was shown they can be accepted.
    fn read_on(&mut self, scene: &Scene<'_>) -> Reply<()> {
        if !self.accept.enabled() && self.letters.at_end(scene)? {
            self.accept.on(scene, Event::Enable(true))?;
        }
        Ok(())
    }
}

enum Kind {
    Exit(Box<Confirm>),
    Terms(Box<Terms>),
}

/// What accepting a dialog means.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Accepted {
    Exit,
    Terms,
}

pub(super) struct Dialog {
    kind: Kind,
    focus: Focus<Choice>,
}

impl Dialog {
    pub fn exit(scene: &Scene<'_>, layer: Item, art: &Art, words: &Words) -> Reply<Self> {
        let words = ConfirmWords {
            question: words.say("exit_game_confirm_text"),
            accept: words.say("exit_game_confirm_accept"),
            cancel: words.say("exit_game_confirm_cancel"),
        };
        Ok(Self {
            kind: Kind::Exit(Box::new(Confirm::new(
                scene,
                layer,
                "exit",
                &art.confirm,
                words,
            )?)),
            focus: Focus::Page,
        })
    }

    pub fn terms(scene: &Scene<'_>, layer: Item, art: &Art, words: &Words) -> Reply<Self> {
        Ok(Self {
            kind: Kind::Terms(Box::new(Terms::new(scene, layer, art, words)?)),
            focus: Focus::Page,
        })
    }

    fn button(&self, choice: Choice) -> &Button {
        match (&self.kind, choice) {
            (Kind::Exit(confirm), Choice::Accept) => &confirm.accept,
            (Kind::Exit(confirm), Choice::Cancel) => &confirm.cancel,
            (Kind::Terms(terms), Choice::Accept) => &terms.accept,
            (Kind::Terms(terms), Choice::Cancel) => &terms.cancel,
        }
    }

    fn button_mut(&mut self, choice: Choice) -> &mut Button {
        match (&mut self.kind, choice) {
            (Kind::Exit(confirm), Choice::Accept) => &mut confirm.accept,
            (Kind::Exit(confirm), Choice::Cancel) => &mut confirm.cancel,
            (Kind::Terms(terms), Choice::Accept) => &mut terms.accept,
            (Kind::Terms(terms), Choice::Cancel) => &mut terms.cancel,
        }
    }

    pub fn controls(&self) -> Vec<(crate::Control, Item)> {
        use crate::Control;
        let accept = self.button(Choice::Accept);
        let mut controls = vec![
            (
                if accept.enabled() {
                    Control::Confirm
                } else {
                    Control::ReadToEnd
                },
                accept.clip().into(),
            ),
            (Control::Cancel, self.button(Choice::Cancel).clip().into()),
        ];
        if let Kind::Terms(terms) = &self.kind {
            controls.push((Control::TermsText, terms.letters.text().into()));
        }
        controls
    }

    /// `None` for terms not read to their end.
    pub fn accept(&mut self) -> Option<Accepted> {
        match &mut self.kind {
            Kind::Exit(_) => Some(Accepted::Exit),
            Kind::Terms(terms) if terms.accept.enabled() => {
                terms.answer = Answer::Given;
                Some(Accepted::Terms)
            }
            Kind::Terms(_) => None,
        }
    }

    /// Whether this declines the terms. It does once.
    pub fn decline(&mut self) -> bool {
        match &mut self.kind {
            Kind::Terms(terms) => {
                std::mem::replace(&mut terms.answer, Answer::Given) == Answer::Awaited
            }
            Kind::Exit(_) => false,
        }
    }

    // The keys

    pub fn focus(&mut self, scene: &Scene<'_>, to: Focus<Choice>) -> Reply<()> {
        if to == self.focus {
            return Ok(());
        }
        if let Some(choice) = std::mem::replace(&mut self.focus, to).on() {
            self.button_mut(choice).on(scene, Event::Blur)?;
        }
        if let Some(choice) = to.on() {
            self.button_mut(choice).on(scene, Event::Focus)?;
        }
        Ok(())
    }

    /// The answer a key gave: by the button it is on, or Enter by itself.
    pub fn key(&mut self, scene: &Scene<'_>, stroke: Stroke) -> Reply<Option<Choice>> {
        let chosen = match self.focus {
            Focus::On(choice) => match Event::of_key(stroke) {
                Some(event) => (self.button_mut(choice).on(scene, event)?
                    == Some(Happened::Clicked))
                .then_some(choice),
                None => None,
            },
            Focus::Page => ((stroke.key, stroke.act) == (PhysicalKey::Enter, Act::Up))
                .then_some(Choice::Accept),
            Focus::Lost => None,
        };
        if let Some(step) = Step::of(stroke) {
            let places: Vec<_> = [Choice::Accept, Choice::Cancel]
                .into_iter()
                .filter(|&choice| self.button(choice).enabled())
                .map(|choice| (Item::from(self.button(choice).clip()), choice))
                .collect();
            if let Some(choice) = focus::step(scene, &places, self.focus, step) {
                self.focus(scene, Focus::On(choice))?;
            }
        }
        Ok(chosen)
    }

    // The pointer

    pub fn parts(&self, scene: &Scene<'_>) -> Reply<Vec<(Item, Part)>> {
        let mut parts: Vec<_> = [Choice::Accept, Choice::Cancel]
            .map(|choice| (self.button(choice).clip().into(), Part::Choice(choice)))
            .into();
        match &self.kind {
            Kind::Exit(confirm) => parts.push((confirm.background(), Part::Box)),
            Kind::Terms(terms) => {
                parts.extend([
                    (terms.letters.letters().into(), Part::Letters),
                    (terms.letters.bar().into(), Part::Bar),
                    (terms.background, Part::Box),
                ]);
                if let Some((track, thumb)) = terms.letters.grips(scene)? {
                    parts.extend([(track, Part::Track), (thumb, Part::Thumb)]);
                }
            }
        }
        Ok(parts)
    }

    /// The pointer comes, goes, presses or clicks. The buttons show it.
    pub fn touch(
        &mut self,
        scene: &Scene<'_>,
        part: Part,
        event: Event,
    ) -> Reply<Option<Happened>> {
        match (part, &mut self.kind) {
            (Part::Choice(choice), _) => self.button_mut(choice).on(scene, event),
            (Part::Thumb, Kind::Terms(terms)) => {
                terms.letters.over_thumb(scene, event)?;
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    /// The left button went down here. What of the scroll bar it holds.
    pub fn press(
        &mut self,
        scene: &Scene<'_>,
        part: Part,
        at: Point,
        shift: bool,
    ) -> Reply<Option<Grip>> {
        let mut grip = None;
        let mut to = Focus::Lost;
        match part {
            Part::Choice(choice) => {
                self.touch(scene, part, Event::Press)?;
                if self.button(choice).enabled() {
                    to = Focus::On(choice);
                }
            }
            Part::Thumb => {
                self.scroll(scene, |letters| {
                    grip = Some(letters.grab_thumb(scene, at)?);
                    Ok(())
                })?;
            }
            Part::Track => {
                self.scroll(scene, |letters| {
                    grip = Some(letters.press_track(scene, at, shift)?);
                    Ok(())
                })?;
            }
            Part::Letters | Part::Bar | Part::Box => (),
        }
        self.focus(scene, to)?;
        Ok(grip)
    }

    pub fn wheel(&mut self, scene: &Scene<'_>, part: Part, lines: f64) -> Reply<()> {
        match part {
            Part::Letters => self.scroll(scene, |letters| letters.wheel(scene, lines)),
            Part::Track | Part::Thumb | Part::Bar => {
                self.scroll(scene, |letters| letters.wheel_bar(scene, lines))
            }
            Part::Choice(_) | Part::Box => Ok(()),
        }
    }

    /// Scrolls the terms. A question has nothing to scroll.
    pub fn scroll(
        &mut self,
        scene: &Scene<'_>,
        scroll: impl FnOnce(&mut ScrollText) -> Reply<()>,
    ) -> Reply<()> {
        let Kind::Terms(terms) = &mut self.kind else {
            return Ok(());
        };
        scroll(&mut terms.letters)?;
        terms.read_on(scene)
    }
}

impl Body for Dialog {
    fn node(&self) -> Item {
        match &self.kind {
            Kind::Exit(confirm) => confirm.node,
            Kind::Terms(terms) => terms.node,
        }
    }

    fn fill(&mut self, scene: &Scene<'_>) -> Reply<()> {
        match &mut self.kind {
            Kind::Exit(confirm) => confirm.fill(scene),
            Kind::Terms(terms) => terms.fill(scene),
        }
    }
}
