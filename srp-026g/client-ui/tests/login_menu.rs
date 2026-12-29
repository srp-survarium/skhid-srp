//! The login's whole interface in one script: every message of the game
//! and everything a player does with keys and mouse. Its frames, answers
//! and calls were equal to the converted panels' before those were deleted
//! (the work log, 2026-12-29), but for the steps marked as differing. The
//! digests hold the picture still while the view under the screens changes.
//! They changed once: since the painter fades a picture at its cut edges too
//! (`Target::fade`). Without that alone the old one returns.
#![forbid(unsafe_code)]
#[path = "support/compare.rs"]
mod compare;
mod support;

use compare::Step::{self, Advance, Call, Differs, Edit, Input, Resize, Set, Together};
use skhid_ui::events::{
    KeyDescriptor, KeyLocation, LogicalKey, MouseButton, MouseWheelDelta, PhysicalKey as Key,
    PlayerEvent, TextControlCode as Command,
};
use skhid_ui::{Movie, Value};

/// Where the form and the dialogs stand in a window of one size.
#[derive(Clone, Copy)]
struct Window {
    size: (f64, f64),
    scale: f64,
    panel: f64,
}

impl Window {
    fn new((width, height): (u32, u32)) -> Self {
        let size = (f64::from(width), f64::from(height));
        let scale = f64::from((size.1 / 1080. / 0.01) as u32) * 0.01;
        Self {
            size,
            scale,
            panel: size.0 / scale - 573. - 40.,
        }
    }

    fn form(self, x: f64, y: f64) -> (f64, f64) {
        ((self.panel + x) * self.scale, y * self.scale)
    }

    /// A point of a dialog this large before its words are in.
    fn dialog(self, (width, height): (f64, f64), x: f64, y: f64) -> (f64, f64) {
        (
            self.size.0 / 2. + (x - width / 2.) * self.scale,
            self.size.1 / 2. + (y - height / 2.) * self.scale,
        )
    }

    fn exit(self, x: f64, y: f64) -> (f64, f64) {
        self.dialog((300., 170.), x, y)
    }

    fn terms(self, x: f64, y: f64) -> (f64, f64) {
        self.dialog((532., 684.), x, y)
    }
}

const LOGIN: (f64, f64) = (300., 705.);
const PASSWORD: (f64, f64) = (300., 747.);
const KEEP: (f64, f64) = (290., 788.);
const SIGN_IN: (f64, f64) = (360., 835.);
const STATUS: (f64, f64) = (360., 914.);
const NOTHING: (f64, f64) = (-300., 200.);

const EXIT_YES: (f64, f64) = (88., 104.);
const EXIT_NO: (f64, f64) = (210., 104.);
const EXIT_WORDS: (f64, f64) = (150., 44.);
const EXIT_BOX: (f64, f64) = (15., 70.);

const TERMS_YES: (f64, f64) = (207., 654.);
const TERMS_NO: (f64, f64) = (328., 654.);
const TERMS_TEXT: (f64, f64) = (260., 340.);
const TERMS_TITLE: (f64, f64) = (260., 25.);
const TERMS_BAR: f64 = 518.;

struct Script {
    window: Window,
    steps: Vec<Step>,
}

impl Script {
    fn key(&mut self, key: Key, down: bool) {
        let key = KeyDescriptor {
            physical_key: key,
            logical_key: LogicalKey::Unknown,
            key_location: KeyLocation::Standard,
        };
        self.steps.push(Input(if down {
            PlayerEvent::KeyDown { key }
        } else {
            PlayerEvent::KeyUp { key }
        }));
    }

    /// The panels take a second change of the focus within one frame for
    /// their own echo of the first, so a frame follows each key.
    fn press(&mut self, key: Key) {
        self.key(key, true);
        self.key(key, false);
        self.frames(1);
    }

    fn together(&mut self, what: impl FnOnce(&mut Self)) {
        let first = self.steps.len();
        what(self);
        let together = self.steps.split_off(first);
        self.steps.push(Together(together));
    }

    /// A key with its editing command, as the keyboard sends them.
    fn command(&mut self, key: Key, command: Command) {
        self.keyed(key, command, "");
    }

    fn keyed(&mut self, key: Key, command: Command, clipboard: &'static str) {
        self.together(|s| {
            s.key(key, true);
            s.edit(command, clipboard);
        });
        self.key(key, false);
    }

    fn with(&mut self, held: Key, what: impl FnOnce(&mut Self)) {
        self.key(held, true);
        what(self);
        self.key(held, false);
    }

    fn edit(&mut self, command: Command, clipboard: &'static str) {
        self.steps.push(Edit(command, clipboard));
    }

    fn type_text(&mut self, text: &str) {
        for codepoint in text.chars() {
            self.steps.push(Input(PlayerEvent::TextInput { codepoint }));
        }
    }

    fn move_to(&mut self, (x, y): (f64, f64)) {
        self.steps.push(Input(PlayerEvent::MouseMove { x, y }));
    }

    fn down(&mut self, (x, y): (f64, f64)) {
        self.steps.push(Input(PlayerEvent::MouseDown {
            x,
            y,
            button: MouseButton::Left,
            index: None,
        }));
    }

    fn up(&mut self, (x, y): (f64, f64)) {
        self.steps.push(Input(PlayerEvent::MouseUp {
            x,
            y,
            button: MouseButton::Left,
        }));
    }

    fn differs(&mut self, why: &'static str, what: impl FnOnce(&mut Self)) {
        what(self);
        let step = self.steps.pop().unwrap();
        self.steps.push(Differs(why, Box::new(step)));
    }

    /// Any other button than the left.
    fn click_with(&mut self, button: MouseButton, (x, y): (f64, f64)) {
        self.move_to((x, y));
        self.steps.push(Input(PlayerEvent::MouseDown {
            x,
            y,
            button,
            index: None,
        }));
        self.steps
            .push(Input(PlayerEvent::MouseUp { x, y, button }));
        self.frames(1);
    }

    fn click(&mut self, at: (f64, f64)) {
        self.move_to(at);
        self.down(at);
        self.up(at);
        self.frames(1);
    }

    fn wheel(&mut self, lines: f64) {
        self.steps.push(Input(PlayerEvent::MouseWheel {
            delta: MouseWheelDelta::Lines(lines),
        }));
    }

    fn frames(&mut self, count: usize) {
        self.steps.extend((0..count).map(|_| Advance(40)));
    }

    fn form(&self, (x, y): (f64, f64)) -> (f64, f64) {
        self.window.form(x, y)
    }

    fn resize(&mut self, size: (u32, u32)) {
        self.window = Window::new(size);
        self.steps.push(Resize(size.0, size.1));
    }

    fn words(&mut self, words: &[(&str, &str)]) {
        self.steps.push(Call(
            "root.set_localization_data",
            vec![Value::Object(
                words
                    .iter()
                    .map(|&(key, word)| (key.to_owned(), Value::from(word)))
                    .collect(),
            )],
        ));
    }
}

const ENGLISH: &[(&str, &str)] = &[
    ("login_label", "Sign in"),
    ("exit", "Exit"),
    ("registration_str", "Registration"),
    ("save_password_str", "Remember me"),
    ("login_default_text", "Name"),
    ("password_default_text", "Password"),
    (
        "st_srp_login_account_hint",
        "A new name and password make an account at the first sign-in",
    ),
    ("exit_game_confirm_text", "Exit the game?"),
    ("exit_game_confirm_accept", "Yes"),
    ("exit_game_confirm_cancel", "No"),
    ("EULA_label", "Terms of use"),
    ("accept", "I agree"),
    ("label_cancel", "I agree"),
    ("cancel", "I do not"),
    ("ok", "ok"),
];

const UKRAINIAN: &[(&str, &str)] = &[
    ("login_label", "Увійти"),
    ("save_password_str", "Запам'ятати мене"),
    ("login_default_text", "Нікнейм"),
    ("password_default_text", "Пароль"),
    (
        "st_srp_login_account_hint",
        "Обліковий запис створюється під час першого входу",
    ),
    (
        "exit_game_confirm_text",
        "Ви справді хочете вийти з гри просто зараз, не попрощавшись із загоном?",
    ),
    ("exit_game_confirm_accept", "Так, вийти з гри негайно"),
    ("exit_game_confirm_cancel", "Ні"),
    ("EULA_label", "Умови"),
    ("EULA", "Коротко."),
    ("accept", "Приймаю"),
    ("label_cancel", "Приймаю"),
    ("cancel", "Ні"),
];

fn script(size: (u32, u32)) -> Vec<Step> {
    let terms = "Línea de prueba, längere Zeile, die umbrochen wird, weil sie nicht in eine \
                 Zeile passt. Тэставы радок. Próbasor.\nÄnd.\n"
        .repeat(60);
    let mut english = ENGLISH.to_vec();
    english.push(("EULA", &terms));
    let mut s = Script {
        window: Window::new(size),
        steps: Vec::new(),
    };
    let string = |text: &str| Value::from(text);
    // The game fills in the last account, then gives the words.
    s.steps.extend([
        Advance(40),
        Set("root.login_input.text", string("Гравець %2$s")),
        Set("root.password_input.text", string("secret")),
        Set("root.save_checkbox.selected", true.into()),
    ]);
    s.words(&english);
    s.words(&english);
    s.steps
        .push(Call("root.set_status", vec![string("Offline")]));
    // The panel comes in.
    s.steps.push(Advance(5));
    s.frames(36);
    // Keys around the form, both ways, by Tab and by the arrows.
    for _ in 0..5 {
        s.press(Key::Tab);
    }
    s.with(Key::ShiftLeft, |s| {
        for _ in 0..5 {
            s.press(Key::Tab);
        }
    });
    for key in [
        Key::ArrowDown,
        Key::ArrowUp,
        Key::ArrowUp,
        Key::ArrowUp,
        Key::ArrowRight,
        Key::ArrowLeft,
    ] {
        s.press(key);
    }
    s.frames(1);
    // The mouse over everything, and beside it.
    let [login, password, keep, sign_in, status, nothing] =
        [LOGIN, PASSWORD, KEEP, SIGN_IN, STATUS, NOTHING].map(|at| s.form(at));
    let frame = s.form((228., 692.));
    for at in [login, frame, password, keep, sign_in, status, nothing] {
        s.move_to(at);
        s.frames(1);
    }
    // A click selects the text, a drag a part of it, Shift extends.
    s.click(login);
    s.frames(2);
    s.type_text("Player");
    s.type_text("Ґ1 ą");
    s.down(login);
    s.move_to((login.0 - 12., login.1));
    s.move_to((login.0 - 30., login.1 + 2.));
    s.up((login.0 - 30., login.1 + 2.));
    s.with(Key::ShiftRight, |s| s.click((login.0 - 5., login.1)));
    s.click(frame);
    s.click(password);
    s.click(login);
    // Moving and erasing.
    s.command(Key::End, Command::MoveRightLine);
    s.command(Key::Backspace, Command::Backspace);
    s.command(Key::Home, Command::MoveLeftLine);
    s.command(Key::Delete, Command::Delete);
    s.command(Key::Backspace, Command::Backspace);
    s.command(Key::ArrowRight, Command::MoveRight);
    s.command(Key::ArrowLeft, Command::MoveLeft);
    s.with(Key::ShiftLeft, |s| {
        s.command(Key::ArrowRight, Command::SelectRight);
        s.command(Key::ArrowRight, Command::SelectRight);
        s.command(Key::End, Command::SelectRightLine);
        s.command(Key::ArrowLeft, Command::SelectLeft);
        s.command(Key::Home, Command::SelectLeftLine);
        s.command(Key::ArrowRight, Command::SelectRight);
        s.command(Key::ArrowRight, Command::SelectRight);
    });
    s.command(Key::Backspace, Command::Backspace);
    s.with(Key::ControlLeft, |s| {
        s.command(Key::ArrowRight, Command::MoveRightWord);
        s.command(Key::ArrowRight, Command::MoveRightWord);
        s.command(Key::ArrowLeft, Command::MoveLeftWord);
        s.command(Key::KeyA, Command::SelectAll);
        // The clipboard, with a test's own in place of the system's.
        s.edit(Command::Copy, "");
        s.edit(Command::Cut, "");
        s.edit(Command::Paste, "pasted\nname\t%1$s");
        s.edit(Command::Copy, "");
        s.command(Key::KeyA, Command::SelectAll);
        s.edit(Command::Paste, "Кириця");
        s.command(Key::Backspace, Command::BackspaceWord);
    });
    let long = "0123456789abcdef".repeat(9);
    s.type_text(&long[..40]);
    s.edit(Command::Paste, "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef");
    s.command(Key::Home, Command::MoveLeftLine);
    s.command(Key::End, Command::MoveRightLine);
    s.command(Key::KeyA, Command::SelectAll);
    s.type_text("Володар");
    // The arrows leave a field only at its ends.
    s.command(Key::ArrowLeft, Command::MoveLeft);
    s.command(Key::ArrowRight, Command::MoveRight);
    s.press(Key::ArrowRight);
    s.press(Key::ArrowLeft);
    // Another name cleared the password. It never gives its text.
    s.click(password);
    s.type_text("test-input");
    s.command(Key::KeyA, Command::SelectAll);
    s.edit(Command::Copy, "");
    s.edit(Command::Cut, "");
    s.command(Key::End, Command::MoveRightLine);
    s.edit(Command::Paste, "z");
    s.command(Key::Backspace, Command::Backspace);
    s.command(Key::Enter, Command::Enter);
    s.steps.push(Set("root.sign_in_btn.enabled", false.into()));
    s.steps
        .push(Call("root.set_status", vec![string("Signing in...")]));
    s.command(Key::Enter, Command::Enter);
    s.frames(14);
    // No sign-in while one runs.
    s.click(sign_in);
    s.press(Key::Enter);
    s.click(login);
    s.press(Key::Tab);
    s.press(Key::Tab);
    s.press(Key::Tab);
    s.press(Key::Tab);
    s.steps.push(Call(
        "root.set_status",
        vec![string(
            "This account is banned until 31.12.2026 23:59 for a reason that takes more than one \
             line, and one more: contact the administration",
        )],
    ));
    s.steps.push(Set("root.sign_in_btn.enabled", true.into()));
    s.frames(1);
    // The status line takes no keys either.
    s.click(password);
    s.click(status);
    s.type_text("!");
    // The button: pressed and left, pressed and released, by its keys.
    s.move_to(sign_in);
    s.down(sign_in);
    s.move_to(nothing);
    s.move_to(sign_in);
    s.move_to(nothing);
    s.up(nothing);
    s.frames(1);
    s.click(sign_in);
    s.move_to(nothing);
    s.press(Key::Enter);
    s.press(Key::Space);
    s.key(Key::Enter, true);
    s.press(Key::Tab);
    s.key(Key::Enter, false);
    // Another button takes the keys to a field and does nothing else.
    s.click_with(MouseButton::Right, password);
    s.click_with(MouseButton::Middle, login);
    s.click_with(MouseButton::Right, nothing);
    s.wheel(-1.);
    s.press(Key::Tab);
    // Turned off and on under the keys and the pointer.
    s.click(sign_in);
    for enabled in [false, true] {
        s.steps
            .push(Set("root.sign_in_btn.enabled", enabled.into()));
        s.frames(1);
    }
    s.press(Key::Enter);
    // The check box, by both.
    s.click(keep);
    s.move_to(nothing);
    s.click(keep);
    s.press(Key::Space);
    s.press(Key::Enter);
    s.down(keep);
    s.move_to(nothing);
    s.up(nothing);
    for keep in [false, true] {
        s.steps
            .push(Set("root.save_checkbox.selected", keep.into()));
    }
    s.click(nothing);
    s.move_to(keep);
    for keep in [false, true, true] {
        s.steps
            .push(Set("root.save_checkbox.selected", keep.into()));
    }
    // Nothing has the keys.
    s.click(nothing);
    s.press(Key::Enter);
    s.type_text("lost");
    // Leaving the game, asked by Escape. No by the mouse and by a key.
    s.press(Key::Escape);
    s.frames(2);
    let [yes, no, question, side] =
        [EXIT_YES, EXIT_NO, EXIT_WORDS, EXIT_BOX].map(|(x, y)| s.window.exit(x, y));
    s.move_to(yes);
    s.move_to(question);
    s.move_to(side);
    s.move_to(login);
    s.click(no);
    s.frames(5);
    s.press(Key::Tab);
    s.click(nothing);
    s.press(Key::Escape);
    s.frames(1);
    s.press(Key::Tab);
    s.press(Key::Tab);
    s.press(Key::Tab);
    s.press(Key::ArrowRight);
    s.press(Key::ArrowLeft);
    s.with(Key::ShiftLeft, |s| s.press(Key::Tab));
    s.press(Key::ArrowUp);
    s.press(Key::Enter);
    s.frames(5);
    s.click(nothing);
    s.press(Key::Escape);
    s.frames(1);
    s.press(Key::Escape);
    s.frames(5);
    // Yes, by Enter on the dialog, by the mouse, and by its button.
    s.click(nothing);
    s.press(Key::Escape);
    s.frames(1);
    s.press(Key::Enter);
    s.frames(5);
    s.click(nothing);
    s.press(Key::Escape);
    s.frames(1);
    s.click(question);
    s.click(yes);
    s.frames(5);
    s.click(nothing);
    s.press(Key::Escape);
    s.frames(1);
    s.click(side);
    s.press(Key::Enter);
    s.down(yes);
    s.move_to(no);
    s.up(no);
    s.click(no);
    s.frames(5);
    // The focus comes back to the field it was in.
    s.click(login);
    s.differs(LATE, |s| s.key(Key::Escape, true));
    s.differs(LATE, |s| s.key(Key::Escape, false));
    s.frames(2);
    s.press(Key::Escape);
    s.frames(5);
    s.type_text("Back");
    // The terms wait for the dialog before them, and are read to the end.
    s.click(nothing);
    s.press(Key::Escape);
    s.frames(1);
    s.steps.push(Call("root.show_eula_wnd", vec![]));
    s.frames(1);
    s.move_to(no);
    s.down(no);
    s.differs(THUMB, |s| s.up(no));
    s.frames(6);
    let bar = |s: &Script, y: f64| s.window.terms(TERMS_BAR, 70. + y);
    let [agree, refuse, text, title] =
        [TERMS_YES, TERMS_NO, TERMS_TEXT, TERMS_TITLE].map(|(x, y)| s.window.terms(x, y));
    for at in [agree, refuse, text, title] {
        s.move_to(at);
        s.frames(1);
    }
    s.press(Key::Enter);
    s.click(agree);
    s.move_to(text);
    for lines in [-3., -3., 1., -7., 40.] {
        s.wheel(lines);
        s.frames(1);
    }
    // The bar: the wheel, the thumb dragged past both ends, the track.
    let at = bar(&s, 30.);
    s.move_to(at);
    s.wheel(-3.);
    s.wheel(1.);
    s.down(at);
    for y in [60., 90.5, 91., -100., 40.] {
        let at = bar(&s, y);
        s.move_to(at);
        s.frames(1);
    }
    let at = bar(&s, 40.);
    s.up(at);
    s.move_to(text);
    let at = bar(&s, 500.);
    s.move_to(at);
    s.down(at);
    // By the picture's own steps, which land between the repeats.
    s.steps.extend((0..80).map(|_| Advance(17)));
    s.up(at);
    s.frames(8);
    let at = bar(&s, 2.);
    s.down(at);
    s.up(at);
    s.move_to(text);
    // With Shift the track takes the thumb to the pointer.
    s.with(Key::ShiftLeft, |s| {
        let at = bar(s, 400.);
        s.move_to(at);
        s.down(at);
        s.frames(1);
    });
    let at = bar(&s, 300.);
    s.move_to(at);
    s.up(at);
    s.frames(1);
    s.move_to(text);
    s.frames(1);
    // The end of the text lets the button be pressed.
    s.wheel(-400.);
    s.frames(1);
    s.wheel(3.);
    s.press(Key::Tab);
    s.click(text);
    s.move_to(agree);
    s.click(agree);
    s.frames(5);
    // Declined by its button, then by closing it.
    s.click(nothing);
    s.differs(THUMB, |s| {
        s.steps.push(Call("root.show_eula_wnd", vec![]));
    });
    s.frames(2);
    s.click(refuse);
    s.frames(5);
    s.click(nothing);
    s.differs(THUMB, |s| {
        s.steps.push(Call("root.show_eula_wnd", vec![]));
    });
    s.frames(1);
    s.press(Key::Escape);
    s.frames(6);
    // Another language keeps what was typed.
    s.words(UKRAINIAN);
    s.frames(1);
    s.click(login);
    s.command(Key::KeyA, Command::SelectAll);
    s.command(Key::Delete, Command::Delete);
    s.click(nothing);
    // A long question and a wide answer, in windows of other shapes.
    s.press(Key::Escape);
    s.frames(1);
    for other in [(1024, 768), (2560, 1080), (800, 600), size] {
        s.resize(other);
        s.frames(1);
    }
    s.press(Key::Escape);
    s.frames(1);
    s.resize((1366, 768));
    s.frames(5);
    let [login, password] = [LOGIN, PASSWORD].map(|at| s.form(at));
    s.click(login);
    s.type_text("Нова назва");
    let nothing = s.form(NOTHING);
    s.click(nothing);
    // Terms with nothing to scroll.
    s.steps.push(Call("root.show_eula_wnd", vec![]));
    s.frames(2);
    let agree = s.window.terms(TERMS_YES.0, TERMS_YES.1);
    s.click(agree);
    s.frames(5);
    // A password the game fills in after its hint was drawn.
    s.differs(PLAIN, |s| {
        s.steps
            .push(Set("root.password_input.text", string("kept")));
    });
    s.differs(PLAIN, |s| s.frames(1));
    s.differs(PLAIN, |s| s.move_to(password));
    s.down(password);
    s.up(password);
    s.frames(1);
    s.click(nothing);
    // Refused by both.
    s.steps.extend([
        Call("root.no_such_function", vec![]),
        Set("root.login_input.nothing.text", string("x")),
        Input(PlayerEvent::MouseLeave),
        Advance(3000),
        Advance(40),
    ]);
    s.steps
}

const LATE: &str = "a field gives up the focus as the dialog opens, not a frame later";
const PLAIN: &str = "a password is never drawn in plain letters";
const THUMB: &str = "the terms' thumb is there in their first picture, not in the second";

/// The frames were equal at 1280 x 720, 1920 x 1080 and 1600 x 1200 too.
/// One small window keeps the test short.
#[test]
fn the_login_script_draws_what_it_drew() {
    let size = (640, 360);
    assert_eq!(script(size).len(), 886);
    let digest = compare::digest(Movie::LoginMenu, size, compare::silent, script(size));
    assert_eq!(digest, 0xc398_58ff_392d_576f, "{digest:#018x}");
}
