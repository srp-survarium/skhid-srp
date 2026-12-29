//! One script of game calls, clock steps and input, run on a movie's
//! converted panels and on its screen in work, compared after every step:
//! the call's answer, what each asked of the game, and the picture.
//! A finished screen keeps its script with a digest of its frames instead.
#![forbid(unsafe_code)]
#![allow(dead_code, reason = "each test uses a part of it")]
use crate::support::{live_movies, shot};
use skhid_ui::{
    Callbacks, Effect, Movie, Stage, Value, Viewport,
    events::{PlayerEvent, TextControlCode},
};
use std::{cell::RefCell, rc::Rc, time::Duration};

pub enum Step {
    Call(&'static str, Vec<Value>),
    Set(&'static str, Value),
    /// Milliseconds of the game's clock.
    Advance(u64),
    /// What the game does between two pictures: only the last is compared,
    /// with every answer. For a match's start, whose half told states no
    /// player sees.
    AtOnce(Vec<Step>),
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

/// Which of a movie's programs a side runs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Program {
    Panels,
    InWork,
    /// The screen players get.
    Finished,
}

struct Recorded {
    movie: Movie,
    program: Program,
    asked: Asked,
    game: Game,
}

/// What a movie's panels still call out and the host drops, since the game
/// has no such action there (`src/game.rs`). The next movie's go here. It
/// hides nothing a screen does: its calls are all compared.
fn dropped(movie: Movie, call: &str) -> bool {
    matches!(
        (movie, call),
        (_, "__handleEvent") | (Movie::Hud, "chat_enter_start" | "chat_enter_cancel")
    )
}

impl Callbacks for Recorded {
    fn call(&self, name: &str, args: &[Value]) -> Value {
        if self.program == Program::Panels && dropped(self.movie, name) {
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

/// A side of a region from the screen's near edge, its middle or its far
/// edge, in the unit the movie is laid out in: a part hangs from the same
/// line at every size of the screen.
#[derive(Clone, Copy)]
pub enum From {
    Start(f64),
    Middle(f64),
    End(f64),
}

impl From {
    /// The pixels from this line on, rounded outward and cut to the screen.
    fn pixels(self, side: u32, unit: f64, size: f64) -> (u32, u32) {
        let near = match self {
            Self::Start(at) => at * unit,
            Self::Middle(at) => f64::from(side) / 2. + at * unit,
            Self::End(at) => f64::from(side) + at * unit,
        };
        let within = |pixel: f64| pixel.clamp(0., side.into()) as u32;
        let (first, last) = (within(near.floor()), within((near + size * unit).ceil()));
        (first, last - first)
    }
}

/// A rectangle of the HUD in its own unit, a pixel at 1920 x 1080, on a
/// screen of this size.
pub fn hud_area(
    screen: (u32, u32),
    (across, width): (From, f64),
    (down, height): (From, f64),
) -> Region {
    let (w, h) = (f64::from(screen.0), f64::from(screen.1));
    let unit = if w / h < 1.85 { w / 1920. } else { h / 1080. };
    let (x, w) = across.pixels(screen.0, unit, width);
    let (y, h) = down.pixels(screen.1, unit, height);
    [x, y, w, h]
}

struct Side {
    stage: Stage,
    asked: Asked,
    /// Paths of what is kept off the picture.
    unseen: Vec<String>,
}

impl Side {
    fn open(program: Program, movie: Movie, bytes: &[u8], (w, h): (u32, u32), game: Game) -> Self {
        let asked = Asked::default();
        let callbacks = Recorded {
            movie,
            program,
            asked: asked.clone(),
            game,
        };
        let viewport = Viewport::new(w, h).unwrap();
        let stage = match program {
            Program::InWork => Stage::open_in_work(movie, bytes, viewport, callbacks),
            Program::Panels | Program::Finished => Stage::open(movie, bytes, viewport, callbacks),
        }
        .unwrap();
        Self {
            stage,
            asked,
            unseen: Vec::new(),
        }
    }

    /// Keeps these members of the panels' root off the picture, whatever the
    /// movie does with them.
    fn without(mut self, parts: &[&str]) -> Self {
        self.unseen = parts
            .iter()
            .map(|part| format!("root.{part}.visible"))
            .collect();
        self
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
            Step::AtOnce(steps) => steps.iter().map(|step| self.step(step)).collect(),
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
        for shown in &self.unseen {
            self.stage.set(shown, false.into()).unwrap();
        }
        format!("{answer} asked {:?}", self.asked.take())
    }
}

/// The whole screen but these rectangles: the parts a screen in work does
/// not have yet.
pub fn around((width, height): (u32, u32), holes: &[Region]) -> Vec<Region> {
    let mut rows: Vec<u32> = holes
        .iter()
        .flat_map(|&[_, y, _, h]| [y, y + h])
        .chain([0, height])
        .collect();
    rows.sort_unstable();
    let mut regions = Vec::new();
    for band in rows.windows(2).filter(|band| band[0] < band[1]) {
        let (top, height) = (band[0], band[1] - band[0]);
        let mut across: Vec<_> = holes
            .iter()
            .filter(|&&[_, y, _, h]| y <= top && top < y + h)
            .map(|&[x, _, w, _]| (x, x + w))
            .chain([(width, width)])
            .collect();
        across.sort_unstable();
        let mut left = 0;
        for (from, to) in across {
            if from > left {
                regions.push([left, top, from - left, height]);
            }
            left = left.max(to);
        }
    }
    regions
}

/// What of these rectangles lies in one of them.
pub fn within([x, y, w, h]: Region, regions: &[Region]) -> Vec<Region> {
    let cut = |from: u32, size: u32, near: u32, room: u32| {
        let (first, last) = (from.max(near), (from + size).min(near + room));
        (first, last.saturating_sub(first))
    };
    regions
        .iter()
        .map(|&[left, top, width, height]| {
            let ((left, width), (top, height)) = (cut(left, width, x, w), cut(top, height, y, h));
            [left, top, width, height]
        })
        .filter(|&[_, _, width, height]| width > 0 && height > 0)
        .collect()
}

fn describe(step: &Step) -> String {
    match step {
        Step::Call(path, _) => format!("call {path}"),
        Step::Set(path, _) => format!("set {path}"),
        Step::Advance(ms) => format!("advance {ms} ms"),
        Step::AtOnce(steps) => steps.iter().map(describe).collect::<Vec<_>>().join(", "),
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

fn pixels(frame: &skhid_ui::Frame, regions: &[Region]) -> Vec<u8> {
    let (width, height) = frame.dimensions();
    let mut out = Vec::new();
    for &[x, y, w, h] in regions {
        let (right, bottom) = ((x + w).min(width), (y + h).min(height));
        for row in y.min(bottom)..bottom {
            let at = |column: u32| ((row * width + column) * 4) as usize;
            out.extend_from_slice(&frame.rgba()[at(x.min(right))..at(right)]);
        }
    }
    out
}

/// Panics when the two frames hand the host other planes for the game's own
/// picture. It composes them with the scene, so the interface's pixels do
/// not show them.
fn same_planes(new: &[Effect], old: &[Effect], at: &str) {
    let kinds = |planes: &[Effect]| -> Vec<_> {
        planes
            .iter()
            .map(|plane| (plane.blend(), plane.dimensions(), plane.opacity()))
            .collect()
    };
    assert_eq!(kinds(new), kinds(old), "{at}: planes of the scene");
    for (n, (new, old)) in new.iter().zip(old).enumerate() {
        let sides = |plane: &Effect| <[f32; 4]>::from(plane.rect());
        // The movie's scale is a product of two singles, a screen's a double
        // cut to one: they part in its last bit.
        let near = sides(new)
            .iter()
            .zip(sides(old))
            .all(|(a, b)| (a - b).abs() < 0.001);
        assert!(
            near,
            "{at}: plane {n} at {:?}, not {:?}",
            new.rect(),
            old.rect()
        );
        assert!(
            new.rgba() == old.rgba(),
            "{at}: pixels of the scene's plane {n}"
        );
    }
}

pub struct Outcome {
    pub frames: usize,
    /// Frames with anything drawn in the compared region.
    pub drawn: usize,
    /// Planes for the game's own picture, over all frames.
    pub planes: usize,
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
    let regions = |(w, h)| vec![region.unwrap_or([0, 0, w, h])];
    against_panels_in(kind, sizes, regions, game, script)
}

/// The same over regions that follow the screen's size, which a script may
/// change (`hud_area`).
pub fn against_panels_in(
    kind: Movie,
    sizes: &[(u32, u32)],
    regions: impl Fn((u32, u32)) -> Vec<Region>,
    game: Game,
    script: impl Fn() -> Vec<Step>,
) -> Outcome {
    against_panels_without(kind, &[], sizes, regions, game, script)
}

/// The same with some members of the panels' root kept off their picture:
/// parts the screen does not have yet that lie over the one compared.
pub fn against_panels_without(
    kind: Movie,
    missing: &[&str],
    sizes: &[(u32, u32)],
    regions: impl Fn((u32, u32)) -> Vec<Region>,
    game: Game,
    script: impl Fn() -> Vec<Step>,
) -> Outcome {
    let movies = live_movies(&[kind]);
    let mut outcome = Outcome {
        frames: 0,
        drawn: 0,
        planes: 0,
    };
    for &size in sizes {
        let open = |program| Side::open(program, kind, &movies[&kind], size, game);
        let mut panels = open(Program::Panels).without(missing);
        let mut screen = open(Program::InWork);
        for (i, step) in script().iter().enumerate() {
            let at = format!("step {i} ({}) at {}x{}", describe(step), size.0, size.1);
            assert_eq!(screen.step(step), panels.step(step), "{at}: answers");
            let old = panels.stage.render().unwrap();
            let new = screen.stage.render().unwrap();
            assert_eq!(new.dimensions(), old.dimensions(), "{at}");
            same_planes(new.effects(), old.effects(), &at);
            outcome.planes += new.effects().len();
            let regions = regions(new.dimensions());
            let (a, b) = (pixels(&old, &regions), pixels(&new, &regions));
            if let Step::Differs(..) = step {
                assert!(a != b, "{at}: they do not differ");
                continue;
            }
            if a != b {
                let test = std::thread::current();
                let name = format!("{}-{}-{i}", test.name().unwrap_or("main"), size.0);
                shot(&format!("{name}-panels"), &old);
                shot(&format!("{name}-screen"), &new);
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
    let mut screen = Side::open(Program::Finished, kind, &movies[&kind], size, game);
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
