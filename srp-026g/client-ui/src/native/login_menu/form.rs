//! The panel to sign in with: account, password, whether to keep it, the
//! button, and the line under it.
#![forbid(unsafe_code)]
use crate::desktop::Clipboard;
use crate::events::{PhysicalKey, TextControlCode};
use crate::native::controls::{Button, CheckBox, Event, Happened, Heard, TextInput, Typing};
use crate::native::focus::{self, Focus, Step};
use crate::native::motion::{Moment, Motion, Progress};
use crate::native::words::Words;
use crate::ui::{Act, Canvas, Clip, Face, Height, Item, Label, Point, Scene, Stroke};
use ui_model::{Fault, Reply};

/// The longest account name and password.
const LONGEST: usize = 120;
/// The line under the button, before the first sign-in.
const QUIET: f64 = 0.2;
/// From the window's right edge, in the movie's units.
const EDGE: f64 = 40.;

const HINT: Face = Face {
    family: "Calibri",
    size: 18.,
    rgb: 0xFFFFFF,
    bold: false,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Field {
    Login,
    Password,
}

/// What takes the keys.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Place {
    Field(Field),
    Keep,
    SignIn,
}

/// What the pointer can be over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Part {
    /// A field's frame, beside its text.
    Frame(Field),
    Letters(Field),
    Keep,
    SignIn,
}

/// What a key did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Did {
    Heard(Heard),
    SignIn,
}

/// The panel comes in half a second after the movie opens.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Entrance {
    Coming(Motion),
    There,
}

pub(super) struct Form {
    panel: Clip,
    entrance: Entrance,
    login: TextInput,
    password: TextInput,
    pub keep: CheckBox,
    pub sign_in: Button,
    status: Label,
    /// Kept while a dialog has the keys, and shown again after it.
    focus: Focus<Place>,
}

impl Form {
    /// The button has the keys first.
    pub fn new(scene: &Scene<'_>, panel: Clip, words: &mut Words) -> Reply<Self> {
        let clip = |name| scene.clip(panel, name).ok_or(Fault::Artwork);
        let login = TextInput::new(scene, clip("login_input")?, LONGEST, false)?;
        // There is no registration: an account is made at its first
        // sign-in, which a hint says where the button was.
        let register = clip("register_btn")?;
        scene.show(register, false)?;
        let hint = scene.paragraph(
            panel.into(),
            "hint",
            HINT,
            scene.size(login.clip()).0,
            Height::Fixed(56.),
        )?;
        scene.place(
            hint,
            scene.position(login.clip())?.x,
            scene.position(register)?.y,
        )?;
        words.bind(scene, hint, "st_srp_login_account_hint")?;
        let status = scene.label(panel, "status").ok_or(Fault::Artwork)?;
        scene.fade(status, QUIET)?;
        scene.center_text(status)?;
        account_icon(scene, panel, clip("spriteMail")?)?;
        scene.fade(panel, 0.)?;
        let mut form = Self {
            panel,
            entrance: Entrance::Coming(Motion::new(Moment::now(scene), 0.5, 0.8)),
            login,
            password: TextInput::new(scene, clip("password_input")?, LONGEST, true)?,
            keep: CheckBox::new(scene, clip("save_checkbox")?)?,
            sign_in: Button::new(scene, clip("sign_in_btn")?)?,
            status,
            focus: Focus::Page,
        };
        form.focus(scene, Focus::On(Place::SignIn))?;
        Ok(form)
    }

    pub fn speak(&mut self, scene: &Scene<'_>, words: &Words) -> Reply<()> {
        self.login
            .set_hint(scene, words.say("login_default_text"))?;
        self.password
            .set_hint(scene, words.say("password_default_text"))?;
        self.keep
            .set_caption(scene, words.say("save_password_str"))?;
        self.sign_in
            .set_caption(scene, words.say("login_label").to_uppercase())
    }

    pub fn text(&self, field: Field) -> &str {
        match field {
            Field::Login => self.login.text(),
            Field::Password => self.password.text(),
        }
    }

    pub fn set_text(&mut self, scene: &Scene<'_>, field: Field, text: String) -> Reply<()> {
        self.field(field).set_text(scene, text)
    }

    fn field(&mut self, field: Field) -> &mut TextInput {
        match field {
            Field::Login => &mut self.login,
            Field::Password => &mut self.password,
        }
    }

    pub fn set_status(&self, scene: &Scene<'_>, status: &str) -> Reply<()> {
        scene.set_text(self.status, status)
    }

    /// From the first sign-in on the line is as bright as the rest.
    pub fn wake_status(&self, scene: &Scene<'_>) -> Reply<()> {
        scene.fade(self.status, 1.)
    }

    /// At the right edge of a window this many of the movie's units wide.
    pub fn place(&self, scene: &Scene<'_>, width: f64) -> Reply<()> {
        scene.place(self.panel, width - scene.size(self.panel).0 - EDGE, 0.)
    }

    pub fn frame(&mut self, scene: &Scene<'_>, frame: Moment) -> Reply<()> {
        let Entrance::Coming(motion) = self.entrance else {
            return Ok(());
        };
        let progress = motion.at(frame);
        if progress == Progress::Done {
            self.entrance = Entrance::There;
        }
        scene.fade(self.panel, progress.between(0., 1.))
    }

    // The keys

    pub fn focus(&mut self, scene: &Scene<'_>, to: Focus<Place>) -> Reply<()> {
        if to == self.focus {
            return Ok(());
        }
        self.show_focus(scene, false)?;
        self.focus = to;
        self.show_focus(scene, true)
    }

    /// A dialog takes the keys.
    pub fn sleep(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.show_focus(scene, false)?;
        if self.focus == Focus::Lost {
            self.focus = Focus::Page;
        }
        Ok(())
    }

    /// The last dialog gave them back.
    pub fn wake(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.show_focus(scene, true)
    }

    fn show_focus(&mut self, scene: &Scene<'_>, shown: bool) -> Reply<()> {
        let event = if shown { Event::Focus } else { Event::Blur };
        let mut caret = None;
        match self.focus.on() {
            Some(Place::Field(field)) if shown => {
                let field = self.field(field);
                field.focus(scene)?;
                caret = Some(field.label());
            }
            Some(Place::Field(field)) => self.field(field).blur(scene)?,
            Some(Place::Keep) => drop(self.keep.on(scene, event)?),
            Some(Place::SignIn) => drop(self.sign_in.on(scene, event)?),
            None => (),
        }
        scene.focus(caret);
        Ok(())
    }

    /// The controls the keys can go to now.
    fn places(&self) -> Vec<(Item, Place)> {
        let mut places = vec![
            (self.login.clip().into(), Place::Field(Field::Login)),
            (self.password.clip().into(), Place::Field(Field::Password)),
            (self.keep.clip().into(), Place::Keep),
        ];
        if self.sign_in.enabled() {
            places.push((self.sign_in.clip().into(), Place::SignIn));
        }
        places
    }

    pub fn key(&mut self, scene: &Scene<'_>, stroke: Stroke) -> Reply<Option<Did>> {
        let mut did = None;
        match self.focus.on() {
            Some(Place::Field(field)) => {
                if stroke.act != Act::Up {
                    let heard = self.field(field).key(scene, stroke.key)?;
                    did = heard.map(Did::Heard);
                }
                if (stroke.key, stroke.act) == (PhysicalKey::Enter, Act::Down)
                    && self.sign_in.enabled()
                {
                    did = Some(Did::SignIn);
                }
            }
            Some(Place::Keep) => {
                if let Some(event) = Event::of_key(stroke) {
                    self.keep.on(scene, event)?;
                }
            }
            Some(Place::SignIn) => {
                if let Some(event) = Event::of_key(stroke)
                    && self.sign_in.on(scene, event)? == Some(Happened::Clicked)
                {
                    did = Some(Did::SignIn);
                }
            }
            None => (),
        }
        if let Some(step) = Step::of(stroke) {
            self.step(scene, stroke, step)?;
        }
        Ok(did)
    }

    fn step(&mut self, scene: &Scene<'_>, stroke: Stroke, step: Step) -> Reply<()> {
        if let Focus::On(Place::Field(field)) = self.focus
            && self.field(field).keeps(scene, stroke)?
        {
            return Ok(());
        }
        match focus::step(scene, &self.places(), self.focus, step) {
            Some(place) => self.focus(scene, Focus::On(place)),
            None => Ok(()),
        }
    }

    pub fn letter(&mut self, scene: &Scene<'_>, letter: char) -> Reply<Typing> {
        self.typed(scene, |field| field.letter(scene, letter))
    }

    pub fn edit(
        &mut self,
        scene: &Scene<'_>,
        command: TextControlCode,
        clipboard: &Clipboard,
    ) -> Reply<Typing> {
        self.typed(scene, |field| field.edit(scene, command, clipboard))
    }

    fn typed(
        &mut self,
        scene: &Scene<'_>,
        typing: impl FnOnce(&mut TextInput) -> Reply<Typing>,
    ) -> Reply<Typing> {
        let Focus::On(Place::Field(field)) = self.focus else {
            return Ok(Typing::Refused);
        };
        let typing = typing(self.field(field))?;
        // Another account has another password.
        if field == Field::Login && matches!(typing, Typing::Changed(_)) {
            self.password.set_text(scene, String::new())?;
        }
        Ok(typing)
    }

    // The pointer

    pub fn parts(&self) -> [(Item, Part); 6] {
        [
            (self.login.clip().into(), Part::Frame(Field::Login)),
            (self.login.label().into(), Part::Letters(Field::Login)),
            (self.password.clip().into(), Part::Frame(Field::Password)),
            (self.password.label().into(), Part::Letters(Field::Password)),
            (self.keep.clip().into(), Part::Keep),
            (self.sign_in.clip().into(), Part::SignIn),
        ]
    }

    /// The pointer comes, goes, presses or clicks. The buttons show it.
    pub fn touch(
        &mut self,
        scene: &Scene<'_>,
        part: Part,
        event: Event,
    ) -> Reply<Option<Happened>> {
        match part {
            Part::Keep => self.keep.on(scene, event),
            Part::SignIn => self.sign_in.on(scene, event),
            Part::Frame(_) | Part::Letters(_) => Ok(None),
        }
    }

    /// The left button went down here: the keys come to what takes them.
    pub fn press(&mut self, scene: &Scene<'_>, part: Part) -> Reply<()> {
        self.touch(scene, part, Event::Press)?;
        let place = match part {
            Part::Frame(field) | Part::Letters(field) => Some(Place::Field(field)),
            Part::Keep => Some(Place::Keep),
            Part::SignIn => self.sign_in.enabled().then_some(Place::SignIn),
        };
        self.focus(scene, place.map_or(Focus::Lost, Focus::On))
    }

    /// Puts the caret into a field's text, and says where a drag of the
    /// pointer selects from.
    pub fn point(
        &mut self,
        scene: &Scene<'_>,
        field: Field,
        at: Point,
        extend: bool,
    ) -> Reply<usize> {
        self.field(field).point(scene, at, extend)
    }

    pub fn drag(&mut self, scene: &Scene<'_>, field: Field, at: Point, anchor: usize) -> Reply<()> {
        self.field(field).drag(scene, at, anchor)
    }
}

/// A person, for the account's name, where the art has a letter: players
/// sign in with a name and not an address. A white outline a pixel wide,
/// half as bright as the text.
fn account_icon(scene: &Scene<'_>, panel: Clip, letter: Clip) -> Reply<Canvas> {
    let icon = scene.canvas(panel.into(), "account")?;
    scene.pose_like(icon, letter)?;
    scene.show(letter, false)?;
    scene.draw(icon, |pen| {
        // Each outline is a fill with a hole, not a stroke.
        pen.fill(0xFFFFFF, 0.5);
        pen.circle(9., 3., 4.);
        pen.circle(9., 3., 3.);
        pen.move_to(2., 14.);
        pen.curve_to(2., 9., 9., 9.);
        pen.curve_to(16., 9., 16., 14.);
        pen.line_to(2., 14.);
        pen.move_to(3., 13.);
        pen.curve_to(3., 10., 9., 10.);
        pen.curve_to(15., 10., 15., 13.);
        pen.line_to(3., 13.);
        pen.end_fill();
    })?;
    Ok(icon)
}
