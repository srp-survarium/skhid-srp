//! Signing in: the first screen of the game.
//!
//! The game gives it the words, the account it remembers and a status
//! line, and may show the terms. It asks the game to sign in, to exit, and
//! for its sounds and cursors. Everything else is decided here.
#![forbid(unsafe_code)]

mod dialog;
mod form;
mod message;

use crate::Value;
use crate::events::{MouseButton, PhysicalKey, TextControlCode};
use crate::native::controls::{
    Button, DialogId, Dialogs, Event, Grip, Happened, Heard, TextInput, Typing,
};
use crate::native::focus::{self, Focus, Step};
use crate::native::game::{Cursor, Sound};
use crate::native::motion::Moment;
use crate::native::pointer::{Crossing, Pointer};
use crate::native::words::Words;
use crate::ui::{Act, Input, Item, Point, Scene, Screen, Stroke, Told, Touch};
use dialog::{Dialog, Part};
use form::Form;
use message::{Account, KEEP_PASSWORD, Message, Request};
use std::time::Duration;
use ui_model::{Fault, Reply};

/// The window's height the movie is drawn for.
const HEIGHT: f64 = 1080.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Field {
    Login,
    Password,
}

/// What takes the keys: on the form, or on the open dialog.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    Field(Field),
    Keep,
    SignIn,
    Accept,
    Cancel,
}

/// What the pointer can be over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Target {
    /// A field's frame, beside its text.
    Frame(Field),
    Letters(Field),
    Keep,
    SignIn,
    Backdrop,
    Dialog(DialogId, Part),
}

impl Target {
    fn cursor(self) -> Cursor {
        match self {
            Self::Letters(_) | Self::Dialog(_, Part::Letters) => Cursor::IBeam,
            Self::Keep
            | Self::SignIn
            | Self::Dialog(_, Part::Accept | Part::Cancel | Part::Track | Part::Thumb) => {
                Cursor::Button
            }
            Self::Frame(_) | Self::Backdrop | Self::Dialog(_, Part::Bar | Part::Box) => {
                Cursor::Arrow
            }
        }
    }
}

/// What the held left button does as the pointer moves.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Drag {
    /// Selects, from this letter of the field.
    Select(Field, usize),
    Scroll(DialogId, Grip),
}

/// The picture behind, larger than a window of the usual shapes. In a wider
/// one it grows from its top left corner.
struct Background {
    picture: Item,
    size: (f64, f64),
}

impl Background {
    fn cover(&self, scene: &Scene<'_>, (width, height): (f64, f64)) -> Reply<()> {
        let cover = (width / self.size.0).max(height / self.size.1).max(1.);
        scene.smooth(self.picture, cover > 1.)?;
        scene.scale(self.picture, cover)
    }
}

pub(crate) struct Login {
    words: Words,
    background: Background,
    form: Form,
    art: dialog::Art,
    dialogs: Dialogs<Dialog>,
    focus: Focus<Place>,
    /// Where the focus was before the first dialog.
    home: Focus<Place>,
    pointer: Pointer<Target>,
    drag: Option<Drag>,
    /// Shift, as the last key said. A press extends a selection with it.
    shift: bool,
    cursor: Cursor,
    /// The movie's last frame.
    frame: Moment,
}

pub(crate) fn open(scene: &Scene<'_>) -> Reply<Box<dyn Screen>> {
    let picture = scene.picture(scene.root(), scene.symbol("LoginBackground")?, "back")?;
    let mut words = Words::default();
    let panel = scene.spawn(scene.root(), scene.symbol("PanelContainer")?, "panel")?;
    let mut login = Login {
        background: Background {
            size: scene.size(picture),
            picture,
        },
        form: Form::new(scene, panel, &mut words)?,
        words,
        art: dialog::Art::read(scene)?,
        dialogs: Dialogs::new(scene, scene.symbol("BackBlack")?)?,
        focus: Focus::Page,
        home: Focus::Page,
        pointer: Pointer::default(),
        drag: None,
        shift: false,
        cursor: Cursor::default(),
        frame: Moment::now(scene),
    };
    login.arrange(scene)?;
    login.focus(scene, Focus::On(Place::SignIn))?;
    Ok(Box::new(login))
}

impl Login {
    fn arrange(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let (width, height) = scene.window_size();
        let (width, height) = (f64::from(width), f64::from(height));
        // By whole hundredths.
        let scale = (height / HEIGHT / 0.01).trunc() * 0.01;
        scene.scale(scene.root(), scale)?;
        self.background
            .cover(scene, (width / scale, height / scale))?;
        self.form.place(scene, width / scale)?;
        self.dialogs.resize(scene, scale)
    }

    /// Asks the game, and applies what it tells the movie meanwhile.
    fn ask(&mut self, scene: &Scene<'_>, request: Request) -> Reply<()> {
        let name = request.name();
        let answer = scene.ask(name, &request.arguments());
        for told in answer.told() {
            self.told(scene, Message::parse(told?)?)?;
        }
        Ok(())
    }

    fn told(&mut self, scene: &Scene<'_>, message: Message) -> Reply<()> {
        match message {
            Message::Words(dictionary) => {
                if self.words.install(scene, dictionary)? {
                    self.form.speak(scene, &self.words)?;
                }
                Ok(())
            }
            Message::Status(status) => self.form.set_status(scene, &status),
            Message::ShowTerms => {
                let terms = Dialog::terms(scene, self.dialogs.layer(), &self.art, &self.words)?;
                self.open(scene, terms)
            }
            Message::Login(login) => self.form.login.set_text(scene, login),
            Message::Password(password) => self.form.password.set_text(scene, password),
            Message::KeepPassword(keep) => self.form.keep.set_checked(scene, keep),
            Message::CanSignIn(enabled) => self
                .form
                .sign_in
                .on(scene, Event::Enable(enabled))
                .map(drop),
        }
    }

    fn field(&mut self, field: Field) -> &mut TextInput {
        match field {
            Field::Login => &mut self.form.login,
            Field::Password => &mut self.form.password,
        }
    }

    // The focus

    fn focus(&mut self, scene: &Scene<'_>, to: Focus<Place>) -> Reply<()> {
        if to == self.focus {
            return Ok(());
        }
        let from = std::mem::replace(&mut self.focus, to);
        if let Some(place) = from.on() {
            self.tell(scene, place, Event::Blur)?;
        }
        if let Some(place) = to.on() {
            self.tell(scene, place, Event::Focus)?;
        }
        scene.focus(match to {
            Focus::On(Place::Field(field)) => Some(self.field(field).label()),
            _ => None,
        });
        Ok(())
    }

    /// Tells the control at a place that the focus came or went, or a key.
    /// A field knows only the focus: its keys are letters and commands.
    fn tell(&mut self, scene: &Scene<'_>, place: Place, event: Event) -> Reply<Option<Happened>> {
        match place {
            Place::Field(field) => {
                let field = self.field(field);
                match event {
                    Event::Focus => field.focus(scene)?,
                    Event::Blur => field.blur(scene)?,
                    _ => (),
                }
                Ok(None)
            }
            Place::Keep => self.form.keep.on(scene, event),
            Place::SignIn => self.form.sign_in.on(scene, event),
            Place::Accept | Place::Cancel => match self.dialogs.open_mut() {
                Some(dialog) if place == Place::Accept => dialog.accept().on(scene, event),
                Some(dialog) => dialog.cancel().on(scene, event),
                None => Ok(None),
            },
        }
    }

    /// The controls the keys can go to now.
    fn places(&self) -> Vec<(Item, Place)> {
        let button =
            |button: &Button, place| button.enabled().then(|| (Item::from(button.clip()), place));
        if let Some(dialog) = self.dialogs.open() {
            let (accept, cancel) = dialog.buttons();
            return [button(accept, Place::Accept), button(cancel, Place::Cancel)]
                .into_iter()
                .flatten()
                .collect();
        }
        let form = &self.form;
        [
            Some((form.login.clip().into(), Place::Field(Field::Login))),
            Some((form.password.clip().into(), Place::Field(Field::Password))),
            Some((form.keep.clip().into(), Place::Keep)),
            button(&form.sign_in, Place::SignIn),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    // Dialogs

    fn open(&mut self, scene: &Scene<'_>, dialog: Dialog) -> Reply<()> {
        self.ask(scene, Request::Play(Sound::Message))?;
        if self.dialogs.open().is_none() {
            self.home = match self.focus {
                Focus::Lost => Focus::Page,
                focus => focus,
            };
            self.focus(scene, Focus::Page)?;
        }
        self.dialogs.ask(scene, dialog)
    }

    /// The focus goes back where it was before the dialogs, or to the one
    /// that waited for this.
    fn close(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.focus(scene, Focus::Page)?;
        self.dialogs.close(scene, self.frame)?;
        if self.dialogs.open().is_none() {
            self.focus(scene, self.home)?;
        }
        Ok(())
    }

    /// By a click or a key on the button, or Enter on the dialog itself.
    fn accept(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let account = self.account();
        match self.dialogs.open_mut() {
            Some(Dialog::Exit(_)) => {
                self.close(scene)?;
                self.ask(scene, Request::Exit)
            }
            Some(dialog @ Dialog::Terms(_)) if dialog.buttons().0.enabled() => {
                dialog.answered();
                self.ask(scene, Request::AcceptTerms(account))?;
                self.close(scene)
            }
            Some(Dialog::Terms(_)) | None => Ok(()),
        }
    }

    fn cancel(&mut self, scene: &Scene<'_>) -> Reply<()> {
        if let Some(dialog) = self.dialogs.open_mut()
            && dialog.unanswered()
        {
            dialog.answered();
            self.ask(scene, Request::DeclineTerms)?;
        }
        self.close(scene)
    }

    fn account(&self) -> Account {
        Account {
            login: self.form.login.text().to_owned(),
            password: self.form.password.text().to_owned(),
        }
    }

    fn sign_in(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.ask(scene, Request::SignIn(self.account()))?;
        self.form.wake_status(scene)
    }

    /// A button at a place was clicked, by the pointer or by a key.
    fn clicked(&mut self, scene: &Scene<'_>, place: Place) -> Reply<()> {
        match place {
            Place::SignIn => self.sign_in(scene),
            Place::Accept => self.accept(scene),
            Place::Cancel => self.cancel(scene),
            // It turned by itself, and a field is not clicked.
            Place::Keep | Place::Field(_) => Ok(()),
        }
    }

    // Keys

    fn key(&mut self, scene: &Scene<'_>, stroke: Stroke) -> Reply<()> {
        let place = self.focus.on();
        if let Some(Place::Field(field)) = place {
            if stroke.act != Act::Up {
                let heard = self.field(field).key(scene, stroke.key)?;
                self.hear(scene, heard)?;
            }
            if (stroke.key, stroke.act) == (PhysicalKey::Enter, Act::Down)
                && self.form.sign_in.enabled()
            {
                self.sign_in(scene)?;
            }
        } else if matches!(stroke.key, PhysicalKey::Enter | PhysicalKey::Space) {
            match (place, stroke.act) {
                (None, Act::Up)
                    if self.focus == Focus::Page && stroke.key == PhysicalKey::Enter =>
                {
                    self.accept(scene)?;
                }
                (Some(place), Act::Down) => {
                    self.tell(scene, place, Event::KeyDown)?;
                }
                (Some(place), Act::Up) => {
                    if self.tell(scene, place, Event::KeyUp)? == Some(Happened::Clicked) {
                        self.clicked(scene, place)?;
                    }
                }
                (None, _) | (Some(_), Act::Repeat) => (),
            }
        }
        if let Some(step) = Step::of(stroke) {
            self.step(scene, stroke, step)?;
        }
        if (stroke.key, stroke.act) == (PhysicalKey::Escape, Act::Down) {
            if self.dialogs.open().is_some() {
                self.close(scene)?;
            } else {
                let exit = Dialog::exit(scene, self.dialogs.layer(), &self.art, &self.words)?;
                self.open(scene, exit)?;
            }
        }
        Ok(())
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

    fn hear(&mut self, scene: &Scene<'_>, heard: Option<Heard>) -> Reply<()> {
        match heard {
            Some(Heard::Typed) => self.ask(scene, Request::Play(Sound::Type)),
            Some(Heard::Erased) => self.ask(scene, Request::Play(Sound::Erase)),
            None => Ok(()),
        }
    }

    fn typed(
        &mut self,
        scene: &Scene<'_>,
        typing: impl FnOnce(&mut TextInput) -> Reply<Typing>,
    ) -> Reply<bool> {
        let Focus::On(Place::Field(field)) = self.focus else {
            return Ok(false);
        };
        match typing(self.field(field))? {
            Typing::Refused => Ok(false),
            Typing::Kept => Ok(true),
            Typing::Changed(heard) => {
                self.hear(scene, heard)?;
                // Another account has another password.
                if field == Field::Login {
                    self.form.password.set_text(scene, String::new())?;
                }
                Ok(true)
            }
        }
    }

    fn edit(
        &mut self,
        scene: &Scene<'_>,
        command: TextControlCode,
        clipboard: &crate::desktop::Clipboard,
    ) -> Reply<bool> {
        self.typed(scene, |field| field.edit(scene, command, clipboard))
    }

    // The pointer

    fn target(&self, scene: &Scene<'_>, at: Point) -> Reply<Option<Target>> {
        let form = &self.form;
        let mut targets: Vec<(Item, Target)> = vec![
            (form.login.clip().into(), Target::Frame(Field::Login)),
            (form.login.label().into(), Target::Letters(Field::Login)),
            (form.password.clip().into(), Target::Frame(Field::Password)),
            (
                form.password.label().into(),
                Target::Letters(Field::Password),
            ),
            (form.keep.clip().into(), Target::Keep),
            (form.sign_in.clip().into(), Target::SignIn),
        ];
        targets.extend(self.dialogs.backdrop().map(|item| (item, Target::Backdrop)));
        for (id, dialog) in self.dialogs.shown() {
            let parts = dialog.parts(scene)?;
            targets.extend(
                parts
                    .into_iter()
                    .map(|(item, part)| (item, Target::Dialog(id, part))),
            );
        }
        Ok(scene.pick(at, &targets))
    }

    fn touch(&mut self, scene: &Scene<'_>, touch: Touch) -> Reply<()> {
        match touch {
            Touch::Move(at) => {
                self.point(scene, at)?;
                self.drag(scene, at)
            }
            Touch::Down(at, button) => {
                self.point(scene, at)?;
                self.press(scene, at, button)
            }
            Touch::Up(at, button) => {
                self.point(scene, at)?;
                if button == MouseButton::Left {
                    self.release(scene)
                } else {
                    Ok(())
                }
            }
            Touch::Wheel(lines) => self.wheel(scene, lines),
            Touch::Leave => {
                let crossing = self.pointer.leave();
                self.cross(scene, crossing)
            }
        }
    }

    fn point(&mut self, scene: &Scene<'_>, at: Point) -> Reply<()> {
        let target = self.target(scene, at)?;
        let crossing = self.pointer.move_to(at, target);
        self.cross(scene, crossing)
    }

    fn cross(&mut self, scene: &Scene<'_>, crossing: Crossing<Target>) -> Reply<()> {
        if let Some(target) = crossing.left {
            self.touch_target(scene, target, Event::Leave)?;
        }
        if let Some(target) = crossing.entered {
            let held = self.pointer.held();
            let happened = self.touch_target(scene, target, Event::Enter { held })?;
            if happened == Some(Happened::Hovered) {
                self.ask(scene, Request::Play(Sound::Hover))?;
            }
        }
        let cursor = self.pointer.over().map_or(Cursor::Arrow, Target::cursor);
        if std::mem::replace(&mut self.cursor, cursor) != cursor {
            self.ask(scene, Request::Point(cursor))?;
        }
        Ok(())
    }

    /// Tells the button under the pointer what the pointer does.
    fn touch_target(
        &mut self,
        scene: &Scene<'_>,
        target: Target,
        event: Event,
    ) -> Reply<Option<Happened>> {
        match target {
            Target::Keep => self.form.keep.on(scene, event),
            Target::SignIn => self.form.sign_in.on(scene, event),
            Target::Dialog(id, part) => {
                let held = matches!(self.drag, Some(Drag::Scroll(_, Grip::Thumb(_))));
                match (self.dialogs.get_mut(id), part) {
                    (Some(dialog), Part::Accept) => dialog.accept().on(scene, event),
                    (Some(dialog), Part::Cancel) => dialog.cancel().on(scene, event),
                    (Some(Dialog::Terms(terms)), Part::Thumb) if !held => {
                        terms.letters.over_thumb(scene, event)?;
                        Ok(None)
                    }
                    _ => Ok(None),
                }
            }
            Target::Frame(_) | Target::Letters(_) | Target::Backdrop => Ok(None),
        }
    }

    fn press(&mut self, scene: &Scene<'_>, at: Point, button: MouseButton) -> Reply<()> {
        let over = self.pointer.over();
        // Any button takes the keys to a field, and does nothing else.
        if let Some(Target::Frame(field) | Target::Letters(field)) = over {
            if button == MouseButton::Left {
                self.pointer.press();
                if over == Some(Target::Letters(field)) {
                    let shift = self.shift;
                    let anchor = self.field(field).point(scene, at, shift)?;
                    self.drag = Some(Drag::Select(field, anchor));
                }
            }
            return self.focus(scene, Focus::On(Place::Field(field)));
        }
        if button != MouseButton::Left {
            return Ok(());
        }
        self.pointer.press();
        let Some(target) = over else {
            return self.focus(scene, Focus::Lost);
        };
        self.touch_target(scene, target, Event::Press)?;
        let place = match target {
            Target::Keep => Some(Place::Keep),
            Target::SignIn => self.form.sign_in.enabled().then_some(Place::SignIn),
            Target::Dialog(id, part) => {
                if !self.dialogs.is_open(id) {
                    return Ok(());
                }
                self.grip(scene, id, part, at)?;
                self.dialogs.open().and_then(|dialog| {
                    let (accept, cancel) = dialog.buttons();
                    match part {
                        Part::Accept => accept.enabled().then_some(Place::Accept),
                        Part::Cancel => cancel.enabled().then_some(Place::Cancel),
                        _ => None,
                    }
                })
            }
            Target::Backdrop | Target::Frame(_) | Target::Letters(_) => None,
        };
        self.focus(scene, place.map_or(Focus::Lost, Focus::On))
    }

    /// The scroll bar's thumb or track, held.
    fn grip(&mut self, scene: &Scene<'_>, id: DialogId, part: Part, at: Point) -> Reply<()> {
        let shift = self.shift;
        let Some(Dialog::Terms(terms)) = self.dialogs.open_mut() else {
            return Ok(());
        };
        let mut grip = None;
        terms.scroll(scene, |letters| {
            grip = match part {
                Part::Thumb => Some(letters.grab_thumb(scene, at)?),
                Part::Track => Some(letters.press_track(scene, at, shift)?),
                _ => None,
            };
            Ok(())
        })?;
        self.drag = grip.map(|grip| Drag::Scroll(id, grip));
        Ok(())
    }

    fn drag(&mut self, scene: &Scene<'_>, at: Point) -> Reply<()> {
        match self.drag {
            Some(Drag::Select(field, anchor)) => self.field(field).drag(scene, at, anchor),
            Some(Drag::Scroll(id, Grip::Thumb(grab))) => match self.dialogs.get_mut(id) {
                Some(Dialog::Terms(terms)) => {
                    terms.scroll(scene, |letters| letters.drag(scene, at, grab))
                }
                Some(Dialog::Exit(_)) | None => Ok(()),
            },
            Some(Drag::Scroll(_, Grip::Track(_))) | None => Ok(()),
        }
    }

    fn release(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let click = self.pointer.release(scene.now());
        if let Some(Drag::Scroll(id, Grip::Thumb(_))) = self.drag.take() {
            let over = self.pointer.over() == Some(Target::Dialog(id, Part::Thumb));
            let event = if over { Event::Release } else { Event::Leave };
            self.touch_target(scene, Target::Dialog(id, Part::Thumb), event)?;
        }
        let Some(click) = click else {
            return Ok(());
        };
        let place = match click.on {
            Target::Keep => Place::Keep,
            Target::SignIn => Place::SignIn,
            Target::Dialog(id, part) if self.dialogs.is_open(id) => match part {
                Part::Accept => Place::Accept,
                Part::Cancel => Place::Cancel,
                _ => return Ok(()),
            },
            _ => return Ok(()),
        };
        if self.touch_target(scene, click.on, Event::Release)? != Some(Happened::Clicked) {
            return Ok(());
        }
        self.clicked(scene, place)?;
        // Not when the click just turned the button off.
        if place == Place::SignIn && !self.form.sign_in.enabled() {
            return Ok(());
        }
        self.ask(scene, Request::Play(Sound::Click))
    }

    fn wheel(&mut self, scene: &Scene<'_>, lines: f64) -> Reply<()> {
        let Some(Target::Dialog(id, part)) = self.pointer.over() else {
            return Ok(());
        };
        let Some(Dialog::Terms(terms)) = self.dialogs.get_mut(id) else {
            return Ok(());
        };
        match part {
            Part::Letters => terms.scroll(scene, |letters| letters.wheel(scene, lines)),
            Part::Track | Part::Thumb | Part::Bar => {
                terms.scroll(scene, |letters| letters.wheel_bar(scene, lines))
            }
            Part::Accept | Part::Cancel | Part::Box => Ok(()),
        }
    }

    /// The track repeats while it is held.
    fn hold(&mut self, scene: &Scene<'_>, now: Duration) -> Reply<()> {
        let (Some(at), Some(Drag::Scroll(id, Grip::Track(repeat)))) =
            (self.pointer.at(), &mut self.drag)
        else {
            return Ok(());
        };
        match self.dialogs.get_mut(*id) {
            Some(Dialog::Terms(terms)) => {
                terms.scroll(scene, |letters| letters.hold_track(scene, at, repeat, now))
            }
            Some(Dialog::Exit(_)) | None => Ok(()),
        }
    }
}

impl Screen for Login {
    fn call(&mut self, scene: &Scene<'_>, path: &str, args: &[Value]) -> Reply<Value> {
        self.told(scene, Message::parse(Told::Call(path, args))?)?;
        Ok(Value::Undefined)
    }

    fn set(&mut self, scene: &Scene<'_>, path: &str, value: &Value) -> Reply<()> {
        self.told(scene, Message::parse(Told::Set(path, value))?)
    }

    fn get(&self, path: &str) -> Reply<Value> {
        match path {
            KEEP_PASSWORD => Ok(self.form.keep.checked().into()),
            _ => Err(Fault::Target),
        }
    }

    fn input(&mut self, scene: &Scene<'_>, input: Input<'_>) -> Reply<bool> {
        match input {
            Input::Key(stroke) => {
                self.shift = stroke.shift;
                self.key(scene, stroke)?;
                Ok(true)
            }
            Input::Letter(letter) => self.typed(scene, |field| field.letter(scene, letter)),
            Input::Edit(command, clipboard) => self.edit(scene, command, clipboard),
            Input::Pointer(touch) => {
                self.touch(scene, touch)?;
                Ok(true)
            }
        }
    }

    fn resize(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.arrange(scene)
    }

    fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.frame = Moment::now(scene);
        self.form.frame(scene, self.frame)?;
        for dialog in self.dialogs.frame(scene, self.frame)? {
            if dialog.unanswered() {
                self.ask(scene, Request::DeclineTerms)?;
            }
        }
        Ok(())
    }

    fn tick(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.hold(scene, scene.now())
    }

    fn settle(&mut self, scene: &Scene<'_>) -> Reply<()> {
        match self.pointer.at() {
            Some(at) => self.point(scene, at),
            None => Ok(()),
        }
    }

    fn controls(&self) -> Vec<(crate::Control, Item)> {
        use crate::Control;
        let Some(dialog) = self.dialogs.open() else {
            return vec![(Control::SignIn, self.form.sign_in.clip().into())];
        };
        let (accept, cancel) = dialog.buttons();
        let mut controls = Vec::new();
        if let Dialog::Terms(terms) = dialog {
            controls.push((Control::TermsText, terms.letters.text().into()));
        }
        controls.extend([
            (
                if accept.enabled() {
                    Control::Confirm
                } else {
                    Control::ReadToEnd
                },
                accept.clip().into(),
            ),
            (Control::Cancel, cancel.clip().into()),
        ]);
        controls
    }
}
