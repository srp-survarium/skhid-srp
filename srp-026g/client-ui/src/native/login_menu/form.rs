//! The panel to sign in with: account, password, whether to keep it, the
//! button, and the line under it.
#![forbid(unsafe_code)]
use crate::native::controls::{Button, CheckBox, TextInput};
use crate::native::motion::{Moment, Motion, Progress};
use crate::native::words::Words;
use crate::ui::{Canvas, Clip, Face, Height, Item, Label, Scene};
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

/// The panel comes in half a second after the movie opens.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Entrance {
    Coming(Motion),
    There,
}

pub(super) struct Form {
    panel: Clip,
    entrance: Entrance,
    pub login: TextInput,
    pub password: TextInput,
    pub keep: CheckBox,
    pub sign_in: Button,
    status: Label,
}

impl Form {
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
        Ok(Self {
            panel,
            entrance: Entrance::Coming(Motion::new(Moment::now(scene), 0.5, 0.8)),
            login,
            password: TextInput::new(scene, clip("password_input")?, LONGEST, true)?,
            keep: CheckBox::new(scene, clip("save_checkbox")?)?,
            sign_in: Button::new(scene, clip("sign_in_btn")?)?,
            status,
        })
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
}

/// A person, for the account's name, where the art has a letter: players
/// sign in with a name and not an address. A white outline a pixel wide,
/// half as bright as the text.
fn account_icon(scene: &Scene<'_>, panel: Clip, letter: Clip) -> Reply<Canvas> {
    let icon = scene.canvas(Item::from(panel), "account")?;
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
