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
use crate::events::{MouseButton, PhysicalKey};
use crate::native::controls::{DialogId, Dialogs, Event, Grip, Happened, Heard, Typing};
use crate::native::focus::Focus;
use crate::native::game::{Cursor, Sound};
use crate::native::motion::Moment;
use crate::native::pointer::{Crossing, Pointer};
use crate::native::words::Words;
use crate::ui::{Act, Input, Item, Point, Scene, Screen, Stroke, Told, Touch};
use dialog::{Accepted, Choice, Dialog};
use form::{Did, Field, Form};
use message::{Account, KEEP_PASSWORD, Message, Request};
use ui_model::{Fault, Reply};

/// The window's height the movie is drawn for.
const HEIGHT: f64 = 1080.;

/// What the pointer can be over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Target {
    Form(form::Part),
    Backdrop,
    Dialog(DialogId, dialog::Part),
}

impl Target {
    fn cursor(self) -> Cursor {
        use dialog::Part as Of;
        use form::Part;
        match self {
            Self::Form(Part::Letters(_)) | Self::Dialog(_, Of::Letters) => Cursor::IBeam,
            Self::Form(Part::Keep | Part::SignIn)
            | Self::Dialog(_, Of::Choice(_) | Of::Track | Of::Thumb) => Cursor::Button,
            Self::Form(Part::Frame(_)) | Self::Backdrop | Self::Dialog(_, Of::Bar | Of::Box) => {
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
    /// It has the keys while no dialog is open.
    form: Form,
    art: dialog::Art,
    dialogs: Dialogs<Dialog>,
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
        pointer: Pointer::default(),
        drag: None,
        shift: false,
        cursor: Cursor::default(),
        frame: Moment::now(scene),
    };
    login.arrange(scene)?;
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
            Message::Login(login) => self.form.set_text(scene, Field::Login, login),
            Message::Password(password) => self.form.set_text(scene, Field::Password, password),
            Message::KeepPassword(keep) => self.form.keep.set_checked(scene, keep),
            Message::CanSignIn(enabled) => self
                .form
                .sign_in
                .on(scene, Event::Enable(enabled))
                .map(drop),
        }
    }

    fn account(&self) -> Account {
        Account {
            login: self.form.text(Field::Login).to_owned(),
            password: self.form.text(Field::Password).to_owned(),
        }
    }

    fn sign_in(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.ask(scene, Request::SignIn(self.account()))?;
        self.form.wake_status(scene)
    }

    // Dialogs

    fn open(&mut self, scene: &Scene<'_>, dialog: Dialog) -> Reply<()> {
        self.ask(scene, Request::Play(Sound::Message))?;
        if self.dialogs.open().is_none() {
            self.form.sleep(scene)?;
        }
        self.dialogs.ask(scene, dialog)
    }

    /// The keys go to the dialog that waited for this, or to the form.
    fn close(&mut self, scene: &Scene<'_>) -> Reply<()> {
        if let Some(dialog) = self.dialogs.open_mut() {
            dialog.focus(scene, Focus::Page)?;
        }
        self.dialogs.close(scene, self.frame)?;
        if self.dialogs.open().is_none() {
            self.form.wake(scene)?;
        }
        Ok(())
    }

    fn chosen(&mut self, scene: &Scene<'_>, choice: Choice) -> Reply<()> {
        let Some(dialog) = self.dialogs.open_mut() else {
            return Ok(());
        };
        match choice {
            Choice::Accept => match dialog.accept() {
                Some(Accepted::Exit) => {
                    self.close(scene)?;
                    self.ask(scene, Request::Exit)
                }
                Some(Accepted::Terms) => {
                    self.ask(scene, Request::AcceptTerms(self.account()))?;
                    self.close(scene)
                }
                None => Ok(()),
            },
            Choice::Cancel => {
                if dialog.decline() {
                    self.ask(scene, Request::DeclineTerms)?;
                }
                self.close(scene)
            }
        }
    }

    // Keys

    fn key(&mut self, scene: &Scene<'_>, stroke: Stroke) -> Reply<()> {
        self.shift = stroke.shift;
        if let Some(dialog) = self.dialogs.open_mut() {
            if let Some(choice) = dialog.key(scene, stroke)? {
                self.chosen(scene, choice)?;
            }
        } else {
            match self.form.key(scene, stroke)? {
                Some(Did::Heard(heard)) => self.hear(scene, heard)?,
                Some(Did::SignIn) => self.sign_in(scene)?,
                None => (),
            }
        }
        if (stroke.key, stroke.act) != (PhysicalKey::Escape, Act::Down) {
            return Ok(());
        }
        if self.dialogs.open().is_some() {
            return self.close(scene);
        }
        let exit = Dialog::exit(scene, self.dialogs.layer(), &self.art, &self.words)?;
        self.open(scene, exit)
    }

    fn hear(&mut self, scene: &Scene<'_>, heard: Heard) -> Reply<()> {
        self.ask(
            scene,
            Request::Play(match heard {
                Heard::Typed => Sound::Type,
                Heard::Erased => Sound::Erase,
            }),
        )
    }

    /// Letters and commands go to the form's field. A dialog has none.
    fn typed(
        &mut self,
        scene: &Scene<'_>,
        typing: impl FnOnce(&mut Form) -> Reply<Typing>,
    ) -> Reply<bool> {
        if self.dialogs.open().is_some() {
            return Ok(false);
        }
        match typing(&mut self.form)? {
            Typing::Refused => Ok(false),
            Typing::Kept | Typing::Changed(None) => Ok(true),
            Typing::Changed(Some(heard)) => {
                self.hear(scene, heard)?;
                Ok(true)
            }
        }
    }

    // The pointer

    fn target(&self, scene: &Scene<'_>, at: Point) -> Reply<Option<Target>> {
        let mut targets: Vec<(Item, Target)> = self
            .form
            .parts()
            .map(|(item, part)| (item, Target::Form(part)))
            .into();
        targets.extend(self.dialogs.backdrop().map(|item| (item, Target::Backdrop)));
        for (id, dialog) in self.dialogs.shown() {
            targets.extend(
                dialog
                    .parts(scene)?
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
            Touch::Wheel(lines) => match self.pointer.over() {
                Some(Target::Dialog(id, part)) => match self.dialogs.get_mut(id) {
                    Some(dialog) => dialog.wheel(scene, part, lines),
                    None => Ok(()),
                },
                Some(Target::Form(_) | Target::Backdrop) | None => Ok(()),
            },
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
            self.show(scene, target, Event::Leave)?;
        }
        if let Some(target) = crossing.entered {
            let held = self.pointer.held();
            if self.show(scene, target, Event::Enter { held })? == Some(Happened::Hovered) {
                self.ask(scene, Request::Play(Sound::Hover))?;
            }
        }
        let cursor = self.pointer.over().map_or(Cursor::Arrow, Target::cursor);
        if std::mem::replace(&mut self.cursor, cursor) != cursor {
            self.ask(scene, Request::Point(cursor))?;
        }
        Ok(())
    }

    /// The button under the pointer shows what the pointer does. A held
    /// thumb stays pressed wherever the pointer goes.
    fn show(&mut self, scene: &Scene<'_>, target: Target, event: Event) -> Reply<Option<Happened>> {
        let dragged = matches!(self.drag, Some(Drag::Scroll(_, Grip::Thumb(_))));
        match target {
            Target::Form(part) => self.form.touch(scene, part, event),
            Target::Dialog(_, dialog::Part::Thumb) if dragged => Ok(None),
            Target::Dialog(id, part) => match self.dialogs.get_mut(id) {
                Some(dialog) => dialog.touch(scene, part, event),
                None => Ok(None),
            },
            Target::Backdrop => Ok(None),
        }
    }

    fn press(&mut self, scene: &Scene<'_>, at: Point, button: MouseButton) -> Reply<()> {
        let over = self.pointer.over();
        let left = button == MouseButton::Left;
        if left {
            self.pointer.press();
        }
        match over {
            // Any button takes the keys to a field, and only that.
            Some(Target::Form(part @ (form::Part::Frame(field) | form::Part::Letters(field)))) => {
                if left && part == form::Part::Letters(field) {
                    let anchor = self.form.point(scene, field, at, self.shift)?;
                    self.drag = Some(Drag::Select(field, anchor));
                }
                self.form.press(scene, part)
            }
            _ if !left => Ok(()),
            Some(Target::Form(part)) => self.form.press(scene, part),
            // One going away takes nothing any more.
            Some(Target::Dialog(id, _)) if !self.dialogs.is_open(id) => Ok(()),
            Some(Target::Dialog(id, part)) => {
                if let Some(dialog) = self.dialogs.open_mut() {
                    let grip = dialog.press(scene, part, at, self.shift)?;
                    self.drag = grip.map(|grip| Drag::Scroll(id, grip));
                }
                Ok(())
            }
            Some(Target::Backdrop) | None => match self.dialogs.open_mut() {
                Some(dialog) => dialog.focus(scene, Focus::Lost),
                None => self.form.focus(scene, Focus::Lost),
            },
        }
    }

    fn drag(&mut self, scene: &Scene<'_>, at: Point) -> Reply<()> {
        match self.drag {
            Some(Drag::Select(field, anchor)) => self.form.drag(scene, field, at, anchor),
            Some(Drag::Scroll(id, Grip::Thumb(grab))) => match self.dialogs.get_mut(id) {
                Some(dialog) => dialog.scroll(scene, |letters| letters.drag(scene, at, grab)),
                None => Ok(()),
            },
            Some(Drag::Scroll(_, Grip::Track(_))) | None => Ok(()),
        }
    }

    fn release(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let click = self.pointer.release(scene.now());
        if let Some(Drag::Scroll(id, Grip::Thumb(_))) = self.drag.take() {
            let thumb = Target::Dialog(id, dialog::Part::Thumb);
            let event = if self.pointer.over() == Some(thumb) {
                Event::Release
            } else {
                Event::Leave
            };
            self.show(scene, thumb, event)?;
        }
        match click.map(|click| click.on) {
            Some(Target::Form(part)) => {
                if self.form.touch(scene, part, Event::Release)? != Some(Happened::Clicked) {
                    return Ok(());
                }
                if part == form::Part::SignIn {
                    self.sign_in(scene)?;
                    // Silent when that just turned the button off.
                    if !self.form.sign_in.enabled() {
                        return Ok(());
                    }
                }
            }
            Some(target @ Target::Dialog(id, dialog::Part::Choice(choice)))
                if self.dialogs.is_open(id) =>
            {
                if self.show(scene, target, Event::Release)? != Some(Happened::Clicked) {
                    return Ok(());
                }
                self.chosen(scene, choice)?;
            }
            Some(Target::Dialog(..) | Target::Backdrop) | None => return Ok(()),
        }
        self.ask(scene, Request::Play(Sound::Click))
    }

    /// The scroll bar's track repeats while it is held.
    fn hold(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let (Some(at), Some(Drag::Scroll(id, Grip::Track(repeat)))) =
            (self.pointer.at(), &mut self.drag)
        else {
            return Ok(());
        };
        match self.dialogs.get_mut(*id) {
            Some(dialog) => dialog.scroll(scene, |letters| letters.hold_track(scene, at, repeat)),
            None => Ok(()),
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
            Input::Key(stroke) => self.key(scene, stroke).map(|()| true),
            Input::Letter(letter) => self.typed(scene, |form| form.letter(scene, letter)),
            Input::Edit(command, clipboard) => {
                self.typed(scene, |form| form.edit(scene, command, clipboard))
            }
            Input::Pointer(touch) => self.touch(scene, touch).map(|()| true),
        }
    }

    fn resize(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.arrange(scene)
    }

    fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.frame = Moment::now(scene);
        self.form.frame(scene, self.frame)?;
        for mut dialog in self.dialogs.frame(scene, self.frame)? {
            if dialog.decline() {
                self.ask(scene, Request::DeclineTerms)?;
            }
        }
        Ok(())
    }

    fn tick(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.hold(scene)
    }

    fn settle(&mut self, scene: &Scene<'_>) -> Reply<()> {
        match self.pointer.at() {
            Some(at) => self.point(scene, at),
            None => Ok(()),
        }
    }

    fn controls(&self) -> Vec<(crate::Control, Item)> {
        match self.dialogs.open() {
            Some(dialog) => dialog.controls(),
            None => vec![(crate::Control::SignIn, self.form.sign_in.clip().into())],
        }
    }
}
