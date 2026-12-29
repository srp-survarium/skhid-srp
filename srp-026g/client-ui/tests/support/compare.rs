//! One script of game calls, clock steps and input, run on a movie's
//! converted panels and on its screen in work, compared after every step:
//! the call's answer, what each asked of the game, and the picture.
//! A finished screen keeps its script with a digest of its frames instead.
#![forbid(unsafe_code)]
#![allow(dead_code, reason = "each test uses a part of it")]
use crate::support::{live_movies, shot};
use skhid_ui::{
    Callbacks, Movie, Stage, Value, Viewport,
    events::{PlayerEvent, TextControlCode},
};
use std::{cell::RefCell, rc::Rc, time::Duration};

pub enum Step {
    Call(&'static str, Vec<Value>),
    Set(&'static str, Value),
    /// Milliseconds of the game's clock.
    Advance(u64),
    Input(PlayerEvent),
    /// An editing command, with this in the clipboard. What it copied is
    /// part of the answer.
    Edit(TextControlCode, &'static str),
    Resize(u32, u32),
    /// Steps the game sends at once, with no picture between them: a key
    /// and the editing command it stands for.
    Together(Vec<Step>),
    /// A step after which the two are known to look different, for the
    /// reason given here and in the plan's Differences. What they answer
    /// and ask is still compared, and equal pictures fail: the reason is
    /// gone then.
    Differs(&'static str, Box<Step>),
}

/// The game's side: its answer to a call of the movie.
pub type Game = fn(&str, &[Value]) -> Value;

pub fn silent(_: &str, _: &[Value]) -> Value {
    Value::Undefined
}

type Asked = Rc<RefCell<Vec<(String, Vec<Value>)>>>;

struct Recorded {
    asked: Asked,
    game: Game,
    /// Calls of the panels the game has no handler for in this movie, so
    /// the screen does not make them.
    unheard: &'static [&'static str],
}

impl Callbacks for Recorded {
    fn call(&self, name: &str, args: &[Value]) -> Value {
        if self.unheard.contains(&name) {
            return Value::Undefined;
        }
        self.asked
            .borrow_mut()
            .push((name.to_owned(), args.to_vec()));
        (self.game)(name, args)
    }
}

/// Left, top, width and height of the pixels compared. A part of a movie
/// is compared before the parts around it exist.
pub type Region = [u32; 4];

struct Side {
    stage: Stage,
    asked: Asked,
}

impl Side {
    fn open(
        kind: Movie,
        bytes: &[u8],
        (w, h): (u32, u32),
        game: Game,
        unheard: &'static [&'static str],
        in_work: bool,
    ) -> Self {
        let asked = Asked::default();
        let callbacks = Recorded {
            asked: asked.clone(),
            game,
            unheard,
        };
        let viewport = Viewport::new(w, h).unwrap();
        let stage = if in_work {
            Stage::open_in_work(kind, bytes, viewport, callbacks)
        } else {
            Stage::open(kind, bytes, viewport, callbacks)
        }
        .unwrap();
        Self { stage, asked }
    }

    /// The step's own answer, reduced to what both sides must agree on.
    fn step(&mut self, step: &Step) -> String {
        let answer = match step {
            Step::Call(path, args) => format!("{:?}", self.stage.invoke(path, args.clone()).ok()),
            Step::Set(path, value) => format!("{:?}", self.stage.set(path, value.clone()).ok()),
            Step::Advance(ms) => {
                self.stage.advance(Duration::from_millis(*ms)).unwrap();
                String::new()
            }
            Step::Input(event) => format!("{:?}", self.stage.input(*event).ok()),
            Step::Edit(code, clipboard) => {
                format!("{:?}", self.stage.edit(*code, clipboard).ok())
            }
            Step::Resize(w, h) => {
                self.stage.resize(Viewport::new(*w, *h).unwrap()).unwrap();
                String::new()
            }
            Step::Together(steps) => {
                return steps.iter().map(|step| self.step(step)).collect();
            }
            Step::Differs(_, step) => return self.step(step),
        };
        format!("{answer} asked {:?}", self.asked.take())
    }
}

fn describe(step: &Step) -> String {
    match step {
        Step::Call(path, _) => format!("call {path}"),
        Step::Set(path, _) => format!("set {path}"),
        Step::Advance(ms) => format!("advance {ms} ms"),
        Step::Input(event) => format!("input {event:?}"),
        Step::Edit(code, _) => format!("edit {code:?}"),
        Step::Resize(w, h) => format!("resize {w}x{h}"),
        Step::Together(steps) => {
            let steps: Vec<_> = steps.iter().map(describe).collect();
            steps.join(", ")
        }
        Step::Differs(why, step) => format!("{}, known to differ: {why}", describe(step)),
    }
}

fn pixels(frame: &skhid_ui::Frame, region: Option<Region>) -> Vec<u8> {
    let (width, height) = frame.dimensions();
    let [x, y, w, h] = region.unwrap_or([0, 0, width, height]);
    let (right, bottom) = ((x + w).min(width), (y + h).min(height));
    let mut out = Vec::new();
    for row in y.min(bottom)..bottom {
        let at = |column: u32| ((row * width + column) * 4) as usize;
        out.extend_from_slice(&frame.rgba()[at(x.min(right))..at(right)]);
    }
    out
}

pub struct Outcome {
    pub frames: usize,
    /// Frames with anything drawn in the compared region.
    pub drawn: usize,
}

/// Panics at the first step where the two differ, naming it. With
/// `SKHID_UI_SHOTS` set, both pictures of that step are written there.
pub fn against_panels(
    kind: Movie,
    sizes: &[(u32, u32)],
    region: Option<Region>,
    game: Game,
    script: impl Fn() -> Vec<Step>,
) -> Outcome {
    against_panels_except(kind, sizes, region, game, &[], script)
}

/// The same, without the panels' calls the game would not have heard.
pub fn against_panels_except(
    kind: Movie,
    sizes: &[(u32, u32)],
    region: Option<Region>,
    game: Game,
    unheard: &'static [&'static str],
    script: impl Fn() -> Vec<Step>,
) -> Outcome {
    let movies = live_movies(&[kind]);
    let mut outcome = Outcome {
        frames: 0,
        drawn: 0,
    };
    for &size in sizes {
        let open = |in_work| Side::open(kind, &movies[&kind], size, game, unheard, in_work);
        let (mut panels, mut screen) = (open(false), open(true));
        for (i, step) in script().iter().enumerate() {
            let at = format!("step {i} ({}) at {}x{}", describe(step), size.0, size.1);
            assert_eq!(screen.step(step), panels.step(step), "{at}: answers");
            let old = panels.stage.render().unwrap();
            let new = screen.stage.render().unwrap();
            assert_eq!(new.dimensions(), old.dimensions(), "{at}");
            let (a, b) = (pixels(&old, region), pixels(&new, region));
            if let Step::Differs(..) = step {
                assert!(a != b, "{at}: they do not differ");
                continue;
            }
            if a != b {
                shot(&format!("{kind:?}-{}-{i}-panels", size.0), &old);
                shot(&format!("{kind:?}-{}-{i}-screen", size.0), &new);
                let differ = a
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(b.as_chunks::<4>().0)
                    .filter(|(x, y)| x != y)
                    .count();
                panic!("{at}: {differ} pixels differ");
            }
            outcome.frames += 1;
            outcome.drawn += usize::from(a.as_chunks::<4>().0.iter().any(|p| p[3] != 0));
        }
    }
    assert_eq!(skhid_ui::unhandled_errors(), 0);
    outcome
}

/// A finished screen's script: every frame and answer folded into one
/// number, kept beside the script. It changes only when the picture does.
pub fn digest(kind: Movie, size: (u32, u32), game: Game, script: Vec<Step>) -> u64 {
    let movies = live_movies(&[kind]);
    let mut screen = Side::open(kind, &movies[&kind], size, game, &[], false);
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut fold = |bytes: &[u8]| {
        for &byte in bytes {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for step in &script {
        fold(screen.step(step).as_bytes());
        let frame = screen.stage.render().unwrap();
        fold(frame.rgba());
    }
    assert_eq!(skhid_ui::unhandled_errors(), 0);
    hash
}
