//! The login's two dialogs: leaving the game, and the terms, which can be
//! accepted once they were scrolled to their end.
#![forbid(unsafe_code)]
use crate::native::controls::{Body, Button, Confirm, ConfirmArt, ConfirmWords, Event, ScrollText};
use crate::native::words::Words;
use crate::ui::{Item, Scene, Symbol};
use ui_model::{Fault, Reply};

/// A part of a dialog the pointer can be over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Part {
    Accept,
    Cancel,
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

pub(super) struct Terms {
    node: Item,
    background: Item,
    title: Title,
    pub letters: ScrollText,
    accept: Button,
    cancel: Button,
    text: String,
    answer: Answer,
}

/// The player's word on the terms. Closing them without one declines.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Answer {
    Awaited,
    Given,
}

struct Title {
    skin: crate::native::controls::Skin,
    text: String,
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
            title: Title {
                skin: crate::native::controls::Skin::read(
                    scene,
                    title,
                    crate::native::controls::Keep::All,
                )?,
                text: words.say("EULA_label"),
            },
            letters,
            accept,
            cancel,
            text: words.say("EULA"),
            answer: Answer::Awaited,
        })
    }

    /// The last line was shown: it can be accepted from now on.
    fn read_on(&mut self, scene: &Scene<'_>) -> Reply<()> {
        if !self.accept.enabled() && self.letters.at_end(scene)? {
            self.accept.on(scene, Event::Enable(true))?;
        }
        Ok(())
    }

    pub fn scroll(
        &mut self,
        scene: &Scene<'_>,
        scroll: impl FnOnce(&mut ScrollText) -> Reply<()>,
    ) -> Reply<()> {
        scroll(&mut self.letters)?;
        self.read_on(scene)
    }
}

pub(super) enum Dialog {
    Exit(Confirm),
    Terms(Terms),
}

impl Dialog {
    pub fn exit(scene: &Scene<'_>, layer: Item, art: &Art, words: &Words) -> Reply<Self> {
        let words = ConfirmWords {
            question: words.say("exit_game_confirm_text"),
            accept: words.say("exit_game_confirm_accept"),
            cancel: words.say("exit_game_confirm_cancel"),
        };
        Confirm::new(scene, layer, "exit", &art.confirm, words).map(Self::Exit)
    }

    pub fn terms(scene: &Scene<'_>, layer: Item, art: &Art, words: &Words) -> Reply<Self> {
        Terms::new(scene, layer, art, words).map(Self::Terms)
    }

    pub fn accept(&mut self) -> &mut Button {
        match self {
            Self::Exit(confirm) => &mut confirm.accept,
            Self::Terms(terms) => &mut terms.accept,
        }
    }

    pub fn cancel(&mut self) -> &mut Button {
        match self {
            Self::Exit(confirm) => &mut confirm.cancel,
            Self::Terms(terms) => &mut terms.cancel,
        }
    }

    pub fn buttons(&self) -> (&Button, &Button) {
        match self {
            Self::Exit(confirm) => (&confirm.accept, &confirm.cancel),
            Self::Terms(terms) => (&terms.accept, &terms.cancel),
        }
    }

    /// Whether the terms went away with nothing said to them.
    pub fn unanswered(&self) -> bool {
        matches!(self, Self::Terms(terms) if terms.answer == Answer::Awaited)
    }

    pub fn answered(&mut self) {
        if let Self::Terms(terms) = self {
            terms.answer = Answer::Given;
        }
    }

    pub fn parts(&self, scene: &Scene<'_>) -> Reply<Vec<(Item, Part)>> {
        let (accept, cancel) = self.buttons();
        let mut parts = vec![
            (accept.clip().into(), Part::Accept),
            (cancel.clip().into(), Part::Cancel),
        ];
        match self {
            Self::Exit(confirm) => parts.push((confirm.background(), Part::Box)),
            Self::Terms(terms) => {
                parts.extend([
                    (terms.letters.letters().into(), Part::Letters),
                    (terms.letters.text().into(), Part::Box),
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
}

impl Body for Dialog {
    fn node(&self) -> Item {
        match self {
            Self::Exit(confirm) => confirm.node,
            Self::Terms(terms) => terms.node,
        }
    }

    fn fill(&mut self, scene: &Scene<'_>) -> Reply<()> {
        match self {
            Self::Exit(confirm) => confirm.fill(scene),
            Self::Terms(terms) => {
                let title = &terms.title;
                let label = title.skin.show(scene, 0)?.ok_or(Fault::Artwork)?;
                scene.set_text(label, &title.text)?;
                terms.letters.set_text(scene, &terms.text)?;
                terms.read_on(scene)
            }
        }
    }
}
