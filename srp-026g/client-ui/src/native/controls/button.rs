//! A push button: the pointer over it, pressed, disabled, and the same by
//! Enter and Space while it has the focus.
//!
//! Of the CLIK button it leaves out what no movie with a screen uses:
//! groups, tooltips, a focus frame of its own, repeats, other alignments.
use super::skin::{Keep, Skin};
use crate::events::PhysicalKey;
use crate::ui::{Act, Clip, Label, Scene, Stroke};
use ui_model::Reply;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Look {
    Up,
    Over,
    Down,
    Disabled,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Event {
    /// The pointer came over it, its left button held or not.
    Enter {
        held: bool,
    },
    Leave,
    Press,
    /// Released on the button it was pressed on.
    Release,
    Focus,
    Blur,
    KeyDown,
    KeyUp,
    Enable(bool),
}

impl Event {
    /// What a key does to a button that has the focus.
    pub fn of_key(stroke: Stroke) -> Option<Self> {
        match (stroke.key, stroke.act) {
            (PhysicalKey::Enter | PhysicalKey::Space, Act::Down) => Some(Self::KeyDown),
            (PhysicalKey::Enter | PhysicalKey::Space, Act::Up) => Some(Self::KeyUp),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Happened {
    Hovered,
    Clicked,
}

/// Whether a focused button still shows the pointer coming and going. It
/// is lit already.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Focused {
    FollowsPointer,
    StaysLit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct State {
    pub look: Look,
    focused: bool,
    /// Held down by its key.
    key: bool,
}

impl State {
    pub const UP: Self = Self {
        look: Look::Up,
        focused: false,
        key: false,
    };

    pub fn enabled(self) -> bool {
        self.look != Look::Disabled
    }

    /// The look it rests in.
    fn rest(self) -> Look {
        if self.focused { Look::Over } else { Look::Up }
    }

    pub fn on(self, event: Event, manner: Focused) -> (Self, Option<Happened>) {
        let look = |look| Self { look, ..self };
        let lit = self.focused && manner == Focused::StaysLit;
        match event {
            Event::Enable(true) => (look(self.rest()), None),
            Event::Enable(false) => (look(Look::Disabled), None),
            // It keeps the focus while disabled, and is lit again after.
            Event::Focus | Event::Blur if !self.enabled() => (
                Self {
                    focused: event == Event::Focus,
                    ..self
                },
                None,
            ),
            _ if !self.enabled() => (self, None),
            Event::Enter { held: true } if self.focused => {
                (look(Look::Down), Some(Happened::Hovered))
            }
            Event::Enter { held: false } if lit => (self, Some(Happened::Hovered)),
            Event::Enter { .. } => (look(Look::Over), Some(Happened::Hovered)),
            Event::Leave if lit => (look(Look::Over), None),
            Event::Leave => (look(Look::Up), None),
            Event::Press => (look(Look::Down), None),
            Event::Release => (look(Look::Over), Some(Happened::Clicked)),
            Event::Focus => (
                Self {
                    look: Look::Over,
                    focused: true,
                    ..self
                },
                None,
            ),
            Event::Blur => (Self::UP, None),
            Event::KeyDown => (
                Self {
                    look: Look::Down,
                    key: true,
                    ..self
                },
                None,
            ),
            Event::KeyUp if self.key => (
                Self {
                    look: Look::Over,
                    key: false,
                    ..self
                },
                Some(Happened::Clicked),
            ),
            Event::KeyUp => (self, None),
        }
    }
}

/// The frames of the four looks.
pub(super) struct Looks([usize; 4]);

impl Looks {
    pub fn read(scene: &Scene<'_>, skin: &Skin, prefix: &str) -> Reply<Self> {
        let frame = |state| skin.frame(scene, &format!("{prefix}{state}"));
        Ok(Self([
            frame("up")?,
            frame("over")?,
            frame("down")?,
            frame("disabled")?,
        ]))
    }

    pub fn frame(&self, look: Look) -> usize {
        self.0[look as usize]
    }
}

pub(crate) struct Button {
    skin: Skin,
    looks: Looks,
    label: Option<Label>,
    /// Without one it shows the art's own text.
    caption: Option<String>,
    state: State,
}

impl Button {
    pub fn new(scene: &Scene<'_>, clip: Clip) -> Reply<Self> {
        let skin = Skin::read(scene, clip, Keep::Sides)?;
        let mut button = Self {
            looks: Looks::read(scene, &skin, "")?,
            skin,
            label: None,
            caption: None,
            state: State::UP,
        };
        button.show(scene)?;
        Ok(button)
    }

    pub fn clip(&self) -> Clip {
        self.skin.clip
    }

    pub fn enabled(&self) -> bool {
        self.state.enabled()
    }

    pub fn size(&self) -> (f64, f64) {
        self.skin.size()
    }

    fn show(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.label = self.skin.show(scene, self.looks.frame(self.state.look))?;
        self.write(scene)
    }

    fn write(&self, scene: &Scene<'_>) -> Reply<()> {
        match (self.label, &self.caption) {
            (Some(label), Some(caption)) => scene.set_text(label, caption),
            _ => Ok(()),
        }
    }

    pub fn set_caption(&mut self, scene: &Scene<'_>, caption: String) -> Reply<()> {
        self.caption = Some(caption);
        self.write(scene)
    }

    pub fn on(&mut self, scene: &Scene<'_>, event: Event) -> Reply<Option<Happened>> {
        let (state, happened) = self.state.on(event, Focused::FollowsPointer);
        if state != self.state {
            self.state = state;
            self.show(scene)?;
        }
        Ok(happened)
    }

    /// As wide as its caption when that does not fit. Whether it changed.
    pub fn widen_to_caption(&mut self, scene: &Scene<'_>) -> Reply<bool> {
        let Some(label) = self.label else {
            return Ok(false);
        };
        if scene.text_size(label)?.0 <= scene.size(label).0 {
            return Ok(false);
        }
        let width = self.skin.width_of_text(scene, label)?;
        self.set_width(scene, width)?;
        Ok(true)
    }

    pub fn set_width(&mut self, scene: &Scene<'_>, width: f64) -> Reply<()> {
        let (_, height) = self.skin.size();
        self.skin.resize(scene, (width, height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(state: State, manner: Focused, events: &[Event]) -> (State, Vec<Happened>) {
        let mut happened = Vec::new();
        let state = events.iter().fold(state, |state, &event| {
            let (next, what) = state.on(event, manner);
            happened.extend(what);
            next
        });
        (state, happened)
    }

    #[test]
    fn a_click_lights_it_and_leaving_does_not() {
        use Event::*;
        let follows = Focused::FollowsPointer;
        let (state, happened) = run(
            State::UP,
            follows,
            &[Enter { held: false }, Press, Focus, Release],
        );
        assert_eq!(state.look, Look::Over);
        assert_eq!(happened, [Happened::Hovered, Happened::Clicked]);
        assert_eq!(run(state, follows, &[Leave]).0.look, Look::Up);
        assert_eq!(run(state, Focused::StaysLit, &[Leave]).0.look, Look::Over);
        assert_eq!(run(state, follows, &[Blur]).0, State::UP);
    }

    #[test]
    fn a_key_clicks_only_when_it_went_down_here() {
        use Event::*;
        let follows = Focused::FollowsPointer;
        let (focused, _) = run(State::UP, follows, &[Focus]);
        assert_eq!(run(focused, follows, &[KeyUp]), (focused, vec![]));
        let (state, happened) = run(focused, follows, &[KeyDown]);
        assert_eq!((state.look, happened.len()), (Look::Down, 0));
        assert_eq!(
            run(state, follows, &[KeyUp]),
            (focused, vec![Happened::Clicked])
        );
        // The focus left in between.
        assert_eq!(run(state, follows, &[Blur, Focus, KeyUp]).1, []);
    }

    #[test]
    fn a_disabled_button_does_nothing_and_remembers_the_focus() {
        use Event::*;
        let follows = Focused::FollowsPointer;
        let (state, happened) = run(
            State::UP,
            follows,
            &[
                Focus,
                Enable(false),
                Enter { held: false },
                Press,
                Release,
                KeyDown,
                KeyUp,
                Leave,
            ],
        );
        assert!(!state.enabled());
        assert_eq!(happened, []);
        assert_eq!(run(state, follows, &[Enable(true)]).0.look, Look::Over);
        assert_eq!(run(state, follows, &[Blur, Enable(true)]).0, State::UP);
    }
}
