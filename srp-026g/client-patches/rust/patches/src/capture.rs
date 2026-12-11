//! Patch 176: a capture run (`docs/notes/capture.md`). With
//! `SKHID_CAPTURE=<script>` in the game's environment the game puts its
//! camera at the script's poses and saves each one's picture, then ends;
//! without it nothing happens. Started with `-match_replay=` of a map's
//! replay with nobody in it (`srp-map-sur`), the game goes from its start
//! straight into the map: no server, sign-in, lobby or click
//! (`scripts/capture/capture.py` does all of it).
//!
//! The script, a line each (`#` a comment):
//!
//! ```text
//! folder Z:\path\to\pictures
//! wait 15000                       # ms from the world's first tick to pose 1
//! pose <name> <x> <y> <z> <fx> <fy> <fz> <fov> <near> <far> <settle ms>
//! burst <frames> <walk m/s> <strafe m/s> <turn deg/s> <frame ms>
//! ```
//!
//! A pose is the eye's place, the direction it looks (any length, not
//! straight up or down), the vertical field of view in degrees and the
//! depth range; the aspect is the game's own. The camera is at pose 1 from
//! the world's first tick, so its surroundings stream in during the wait;
//! each pose is held its settle time, then the next frame's scene, before
//! the interface is drawn over it (F12's, patch 152), is saved as
//! `<folder>\<name>.png`. A `burst` line makes the pose before it a burst:
//! from its settle time on, every frame the game draws is saved, `frames` of
//! them, as `<name>-000.png` and on, no rest between them, while the camera
//! moves one step a frame: `frame ms` of a walk along the pose's level
//! forward, a strafe to its right (negative: back, left) and a turn about
//! the vertical (positive: to the right), the pitch kept. A step is a frame,
//! not a time, so the path is the same however long a picture takes to save;
//! each frame's own camera, as the frame was drawn with it, is in the log
//! (the first frame or two can still be the pose's, drawn before the first
//! step was). After the last the game exits with 0; a script it
//! cannot read, or a picture not saved, ends it with 2 or 1, the reason in
//! `srp_patches.log`.
//!
//! The camera is the one base_game_scene::apply_camera draws the scene from
//! (`camera.apply`): its director's transform and projection, written there
//! every frame. Nothing a match computes: the picture only. The projection's
//! temporal anti-aliasing jitter is not ours: renderer::render adds it later
//! (push_jittering 0x1BE4A0), so a run with it on draws it as a game does.

#![forbid(unsafe_code)]

use core::f32::math::sqrt;
use core::sync::atomic::{AtomicU8, Ordering};

use ragdoll::math::sin_cos;

use crate::screenshot;
use crate::vostok::back_buffer::Output;
use crate::vostok::camera::{self, Director, Drawn};
use crate::vostok::clock;
use crate::vostok::files::{File, Path};
use crate::vostok::log::{self, Piece};
use crate::vostok::renderer;
use crate::vostok::system;
use crate::vostok::trig;
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};

/// The most poses a script has.
pub const MOST: usize = 64;
/// The longest pose name, and the longest folder.
const NAME: usize = 48;
const FOLDER: usize = 200;
/// The longest script.
const SCRIPT: usize = 16 * 1024;
/// The most frames a burst saves (three digits in a name).
const FRAMES: u32 = 999;
/// A picture's path: the folder, `\`, the name, `-000.png` and a NUL.
const PATH: usize = FOLDER + 1 + NAME + 9;

/// A burst's path, one step a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    frames: u32,
    /// Metres a second along the pose's level forward and to its right.
    walk: f32,
    strafe: f32,
    /// Degrees a second about the vertical, to the right.
    turn: f32,
    /// Seconds a step.
    step_s: f32,
}

/// What a pose saves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shot {
    /// One frame after its settle time.
    Still,
    /// Consecutive frames from its settle time on, the camera moving.
    Burst(Burst),
}

/// One pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    name: [u8; NAME],
    name_len: usize,
    eye: [f32; 3],
    forward: [f32; 3],
    /// Vertical, degrees.
    fov: f32,
    /// 1 / tan(fov / 2).
    cotangent: f32,
    near: f32,
    far: f32,
    settle_ms: u32,
    shot: Shot,
}

impl Pose {
    const NONE: Pose = Pose {
        name: [0; NAME],
        name_len: 0,
        eye: [0.0; 3],
        forward: [0.0, 0.0, 1.0],
        fov: 60.0,
        cotangent: 1.0,
        near: 0.1,
        far: 1000.0,
        settle_ms: 0,
        shot: Shot::Still,
    };

    fn name(&self) -> &[u8] {
        &self.name[..self.name_len]
    }

    /// The camera at a burst's `step` (the pose itself at 0 and for a
    /// still): moved `step` times along the path from the pose's eye, turned
    /// about the vertical from its forward.
    fn at(&self, step: u32) -> Pose {
        let Shot::Burst(burst) = self.shot else { return *self };
        let t = step as f32 * burst.step_s;
        let [x, y, z] = self.forward;
        let level = sqrt(x * x + z * z);
        let (ahead, right) = ([x / level, z / level], [z / level, -x / level]);
        let [ex, ey, ez] = self.eye;
        let eye = [
            ex + t * (burst.walk * ahead[0] + burst.strafe * right[0]),
            ey,
            ez + t * (burst.walk * ahead[1] + burst.strafe * right[1]),
        ];
        let (sin, cos) = sin_cos(burst.turn * t * (core::f32::consts::PI / 180.0));
        let forward = [
            level * (ahead[0] * cos + right[0] * sin),
            y,
            level * (ahead[1] * cos + right[1] * sin),
        ];
        Pose { eye, forward, ..*self }
    }

    /// The camera's transform (rows right, up, forward, place) and the
    /// projection at `aspect` (width / height), D3D's left-handed one.
    fn matrices(&self, aspect: f32) -> ([f32; 16], [f32; 16]) {
        let [x, y, z] = self.forward;
        let n = sqrt(x * x + y * y + z * z);
        let (x, y, z) = (x / n, y / n, z / n);
        let h = sqrt(x * x + z * z);
        let (rx, rz) = (z / h, -x / h);
        let [px, py, pz] = self.eye;
        let view = [
            rx, 0.0, rz, 0.0, //
            y * rz, z * rx - x * rz, -y * rx, 0.0, //
            x, y, z, 0.0, //
            px, py, pz, 1.0,
        ];
        let cotangent = self.cotangent;
        let depth = self.far / (self.far - self.near);
        let mut projection = [0.0; 16];
        projection[0] = cotangent / aspect;
        projection[5] = cotangent;
        projection[10] = depth;
        projection[11] = 1.0;
        projection[14] = -self.near * depth;
        (view, projection)
    }
}

/// The script, read once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Script {
    folder: [u8; FOLDER],
    folder_len: usize,
    wait_ms: u32,
    poses: [Pose; MOST],
    count: usize,
}

/// Why a script is refused: what is wrong, and the line (from 1) it is
/// on, or none for the script as a whole (no folder, no pose).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused {
    pub line: Option<u32>,
    pub why: &'static str,
}

impl Script {
    const EMPTY: Script = Script { folder: [0; FOLDER], folder_len: 0, wait_ms: 0, poses: [Pose::NONE; MOST], count: 0 };

    fn poses(&self) -> &[Pose] {
        &self.poses[..self.count]
    }

    /// A picture's path: `<folder>\<name>.png`, or a burst's frame's
    /// `<folder>\<name>-<nnn>.png`, and a NUL.
    fn path(&self, pose: &Pose, frame: Option<u32>) -> [u8; PATH] {
        let mut path = [0; PATH];
        let digits = frame.map(|n| [b'-', b'0' + (n / 100 % 10) as u8, b'0' + (n / 10 % 10) as u8, b'0' + (n % 10) as u8]);
        let number: &[u8] = match &digits {
            Some(digits) => digits,
            None => &[],
        };
        let parts: [&[u8]; 5] = [&self.folder[..self.folder_len], b"\\", pose.name(), number, b".png"];
        for (slot, &byte) in path.iter_mut().zip(parts.into_iter().flatten()) {
            *slot = byte;
        }
        path
    }

    /// Parse, don't validate: every line is a folder, a wait, a pose, a
    /// comment or empty, else the whole script is refused.
    pub fn parse(text: &[u8]) -> Result<Script, Refused> {
        let mut script = Script::EMPTY;
        for (index, line) in text.split(|&c| c == b'\n').enumerate() {
            let at = |why| Refused { line: Some(index as u32 + 1), why };
            let line = line.split(|&c| c == b'#').next().unwrap_or(&[]).trim_ascii();
            let mut words = line.split(|c| c.is_ascii_whitespace()).filter(|w| !w.is_empty());
            match words.next() {
                None => {}
                Some(b"folder") => {
                    let folder = line[b"folder".len()..].trim_ascii();
                    if folder.is_empty() || folder.len() > FOLDER || folder.iter().any(|c| !(b' '..=b'~').contains(c)) {
                        return Err(at("a folder of 1 to 200 printable ASCII bytes"));
                    }
                    script.folder[..folder.len()].copy_from_slice(folder);
                    script.folder_len = folder.len();
                }
                Some(b"wait") => {
                    script.wait_ms = words.next().and_then(whole).ok_or(at("wait <ms>"))?;
                    if words.next().is_some() {
                        return Err(at("wait <ms>"));
                    }
                }
                Some(b"burst") => {
                    let at = at("burst <frames 1..999> <walk m/s> <strafe m/s> <turn deg/s> <frame ms> after a pose");
                    let last = script.count.checked_sub(1).ok_or(at)?;
                    let pose = &mut script.poses[last];
                    if pose.shot != Shot::Still {
                        return Err(at);
                    }
                    pose.shot = Shot::Burst(burst(&mut words).ok_or(at)?);
                }
                Some(b"pose") => {
                    if script.count == MOST {
                        return Err(at("more than 64 poses"));
                    }
                    let pose = pose(&mut words).ok_or(at(
                        "pose <name> <x> <y> <z> <fx> <fy> <fz> <fov 1..170> <near> <far> <settle ms>",
                    ))?;
                    if script.poses().iter().any(|p| p.name() == pose.name()) {
                        return Err(at("a pose name twice"));
                    }
                    script.poses[script.count] = pose;
                    script.count += 1;
                }
                Some(_) => return Err(at("a line is folder, wait, pose or burst")),
            }
        }
        if script.folder_len == 0 {
            return Err(Refused { line: None, why: "no folder" });
        }
        if script.count == 0 {
            return Err(Refused { line: None, why: "no pose" });
        }
        Ok(script)
    }
}

fn pose<'a>(words: &mut impl Iterator<Item = &'a [u8]>) -> Option<Pose> {
    let name = words.next()?;
    let named = |c: &u8| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.');
    if name.is_empty() || name.len() > NAME || name[0] == b'.' || !name.iter().all(named) {
        return None;
    }
    let mut values = [0.0f32; 9];
    for value in &mut values {
        *value = number(words.next()?)?;
    }
    let settle_ms = whole(words.next()?)?;
    if words.next().is_some() {
        return None;
    }
    let [x, y, z, fx, fy, fz, fov, near, far] = values;
    let level = sqrt(fx * fx + fz * fz);
    let length = sqrt(fx * fx + fy * fy + fz * fz);
    if level <= length * 1e-4 || !(1.0..=170.0).contains(&fov) || near <= 0.0 || far <= near {
        return None;
    }
    let half = fov * (core::f32::consts::PI / 360.0);
    let cotangent = trig::cos(half)? / trig::sin(half)?;
    let mut pose = Pose { eye: [x, y, z], forward: [fx, fy, fz], fov, cotangent, near, far, settle_ms, ..Pose::NONE };
    pose.name[..name.len()].copy_from_slice(name);
    pose.name_len = name.len();
    Some(pose)
}

fn burst<'a>(words: &mut impl Iterator<Item = &'a [u8]>) -> Option<Burst> {
    let frames = whole(words.next()?).filter(|n| (1..=FRAMES).contains(n))?;
    let mut values = [0.0f32; 4];
    for value in &mut values {
        *value = number(words.next()?)?;
    }
    let [walk, strafe, turn, frame_ms] = values;
    if words.next().is_some() || frame_ms <= 0.0 {
        return None;
    }
    Some(Burst { frames, walk, strafe, turn, step_s: frame_ms / 1000.0 })
}

/// A decimal: an optional sign, digits, an optional point and digits.
fn number(word: &[u8]) -> Option<f32> {
    let (sign, digits) = match word.first()? {
        b'-' => (-1.0, &word[1..]),
        b'+' => (1.0, &word[1..]),
        _ => (1.0, word),
    };
    let (whole_part, fraction) = match digits.iter().position(|&c| c == b'.') {
        Some(at) => (&digits[..at], &digits[at + 1..]),
        None => (digits, &[][..]),
    };
    if whole_part.is_empty() && fraction.is_empty() || whole_part.len() > 9 || fraction.len() > 9 {
        return None;
    }
    let mut value = 0.0f64;
    for &c in whole_part {
        value = value * 10.0 + f64::from(c.is_ascii_digit().then(|| c - b'0')?);
    }
    let mut scale = 0.1f64;
    for &c in fraction {
        value += f64::from(c.is_ascii_digit().then(|| c - b'0')?) * scale;
        scale *= 0.1;
    }
    Some(sign * value as f32)
}

/// Digits only, at most 9.
fn whole(word: &[u8]) -> Option<u32> {
    if word.is_empty() || word.len() > 9 || !word.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(word.iter().fold(0, |n, &c| n * 10 + u32::from(c - b'0')))
}

/// Where a run is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capture {
    /// The environment not looked at yet (the world's first tick does).
    Unread,
    /// No `SKHID_CAPTURE`: the game's own camera, nothing else, ever.
    Off,
    /// The world is in since `since` (ms); the camera at pose 0 while it
    /// streams in.
    Waiting { since: u32 },
    /// At `pose` since `since`, held its settle time.
    Settling { pose: usize, since: u32 },
    /// The next frame's scene is the picture of `pose`.
    Asked { pose: usize },
    /// A burst: the camera at `step` of `pose`'s path, `saved` of its frames
    /// saved.
    Bursting { pose: usize, step: u32, saved: u32 },
    /// The run is over: the game's thread ends the process with `code` at its
    /// next tick.
    Over { code: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The world's tick at `now` ms.
    Tick { now: u32 },
    /// The camera was put at the burst's step.
    Placed,
    /// The asked picture was saved, at `now` ms.
    Saved { now: u32 },
    /// It was not.
    NotSaved,
}

impl Capture {
    /// The run after `event`, and whether the process ends now (its code).
    pub fn step(self, script: &Script, event: Event) -> (Capture, Option<u32>) {
        let poses = script.poses();
        match (self, event) {
            (Capture::Waiting { since }, Event::Tick { now }) if now.wrapping_sub(since) >= script.wait_ms => {
                (Capture::Settling { pose: 0, since: now }, None)
            }
            (Capture::Settling { pose, since }, Event::Tick { now })
                if now.wrapping_sub(since) >= poses[pose].settle_ms =>
            {
                match poses[pose].shot {
                    Shot::Still => (Capture::Asked { pose }, None),
                    Shot::Burst(_) => (Capture::Bursting { pose, step: 0, saved: 0 }, None),
                }
            }
            (Capture::Bursting { pose, step, saved }, Event::Placed) => {
                (Capture::Bursting { pose, step: step + 1, saved }, None)
            }
            (Capture::Bursting { pose, step, saved }, Event::Saved { .. })
                if matches!(poses[pose].shot, Shot::Burst(burst) if saved + 1 < burst.frames) =>
            {
                (Capture::Bursting { pose, step, saved: saved + 1 }, None)
            }
            (Capture::Asked { pose } | Capture::Bursting { pose, .. }, Event::Saved { now }) if pose + 1 < poses.len() => {
                (Capture::Settling { pose: pose + 1, since: now }, None)
            }
            (Capture::Asked { .. } | Capture::Bursting { .. }, Event::Saved { .. }) => (Capture::Over { code: 0 }, None),
            (Capture::Asked { .. } | Capture::Bursting { .. }, Event::NotSaved) => (Capture::Over { code: 1 }, None),
            (Capture::Over { code }, Event::Tick { .. }) => (self, Some(code)),
            _ => (self, None),
        }
    }

    /// The pose the camera is at, and the step of its burst.
    fn pose(self) -> Option<(usize, u32)> {
        match self {
            Capture::Waiting { .. } => Some((0, 0)),
            Capture::Settling { pose, .. } | Capture::Asked { pose } => Some((pose, 0)),
            Capture::Bursting { pose, step, .. } => Some((pose, step)),
            Capture::Unread | Capture::Off | Capture::Over { .. } => None,
        }
    }

    /// The picture the next frame's scene is: its pose, and its number in a
    /// burst.
    fn asked(self) -> Option<(usize, Option<u32>)> {
        match self {
            Capture::Asked { pose } => Some((pose, None)),
            Capture::Bursting { pose, saved, .. } => Some((pose, Some(saved))),
            _ => None,
        }
    }
}

struct Run {
    capture: Capture,
    script: Script,
}

/// The game's thread ticks and places the camera, the drawing thread saves.
static RUN: Lock<Run> = Lock::new(Run { capture: Capture::Unread, script: Script::EMPTY });

/// Whether there is a run, for the hooks' first look: [`UNREAD`] until the
/// world's first tick, then [`OFF`] for good, or [`ON`] once [`RUN`] holds
/// it (written by the game's thread alone). Off, no hook takes the lock.
static STARTED: AtomicU8 = AtomicU8::new(UNREAD);
const UNREAD: u8 = 0;
const OFF: u8 = 1;
const ON: u8 = 2;

/// The world's first tick: the run, from the environment and its script.
fn start(thread: &Thread, now: u32) -> (Capture, Script) {
    if !renderer::environment_set(thread, c"SKHID_CAPTURE") {
        return (Capture::Off, Script::EMPTY);
    }
    let mut room = [0u8; 1024];
    let len = renderer::get_environment(thread, c"SKHID_CAPTURE", &mut room);
    if len == 0 {
        log::line(&[Piece::Text("capture: SKHID_CAPTURE is longer than 1023 bytes")]);
        return (Capture::Over { code: 2 }, Script::EMPTY);
    }
    let mut text = [0u8; SCRIPT];
    let read = Path::new(&room[..=len]).and_then(File::open).and_then(|mut file| file.read(&mut text));
    let Some(read) = read.filter(|&n| (n as usize) < SCRIPT) else {
        log::line(&[Piece::Text("capture: SKHID_CAPTURE names no script the game can read (16 KiB at most)")]);
        return (Capture::Over { code: 2 }, Script::EMPTY);
    };
    match Script::parse(&text[..read as usize]) {
        Ok(script) => {
            log::line(&[Piece::Text("capture: "), Piece::Dec(script.count as u32), Piece::Text(" poses")]);
            (Capture::Waiting { since: now }, script)
        }
        Err(refused) => {
            match refused.line {
                Some(line) => log::line(&[
                    Piece::Text("capture: the script is refused, line "),
                    Piece::Dec(line),
                    Piece::Text(": "),
                    Piece::Text(refused.why),
                ]),
                None => log::line(&[Piece::Text("capture: the script is refused: "), Piece::Text(refused.why)]),
            }
            (Capture::Over { code: 2 }, Script::EMPTY)
        }
    }
}

/// `game_world.after_move`: every tick of a world.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let now = clock::milliseconds(thread);
    match STARTED.load(Ordering::Acquire) {
        OFF => return Flow::Continue,
        UNREAD => {
            let (capture, script) = start(thread, now);
            let on = capture != Capture::Off;
            if on {
                RUN.with(thread, |run| (run.capture, run.script) = (capture, script));
            }
            STARTED.store(if on { ON } else { OFF }, Ordering::Release);
            if !on {
                return Flow::Continue;
            }
        }
        _ => {}
    }
    let exit = RUN.with(thread, |run| {
        let (next, exit) = run.capture.step(&run.script, Event::Tick { now });
        run.capture = next;
        exit
    });
    if let Some(code) = exit {
        log::line(&[Piece::Text("capture: over, exit code "), Piece::Dec(code)]);
        system::exit(thread, code);
    }
    Flow::Continue
}

/// `camera.apply`: the scene is drawn from the pose.
pub fn on_camera(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    if STARTED.load(Ordering::Acquire) != ON {
        return Flow::Continue;
    }
    let Some(mut director) = Director::at_apply(ctx) else { return Flow::Continue };
    let placed = RUN.with(ctx.thread(), |run| {
        let (pose, step) = run.capture.pose()?;
        let camera = run.script.poses[pose].at(step);
        run.capture = run.capture.step(&run.script, Event::Placed).0;
        Some(camera)
    });
    let Some(pose) = placed else { return Flow::Continue };
    let native = director.projection();
    let aspect = if native[0] > 0.0 && native[5] > 0.0 { native[5] / native[0] } else { 16.0 / 9.0 };
    let (view, projection) = pose.matrices(aspect);
    director.look(view, projection);
    Flow::Continue
}

/// The camera the frame being drawn was drawn with (`postprocess.view_kept`,
/// the render thread's), for the burst's log.
static DRAWN: Lock<Option<Drawn>> = Lock::new(None);

/// `postprocess.view_kept`: the frame's camera, kept for its picture.
pub fn on_drawn(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    if STARTED.load(Ordering::Acquire) != ON {
        return Flow::Continue;
    }
    let drawn = camera::drawn(ctx);
    DRAWN.with(ctx.thread(), |slot| *slot = drawn);
    Flow::Continue
}

/// `render.flash_ui`: the scene of the frame, before its interface.
pub fn on_scene(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    if STARTED.load(Ordering::Acquire) != ON {
        return Flow::Continue;
    }
    let thread = ctx.thread();
    let drawn = DRAWN.with(thread, |slot| slot.take());
    let asked = RUN.with(thread, |run| {
        let (pose, frame) = run.capture.asked()?;
        let pose = run.script.poses[pose];
        Some((pose, frame, run.script.path(&pose, frame)))
    });
    let Some((pose, frame, path)) = asked else { return Flow::Continue };
    let event = match save(ctx, &path) {
        Ok((width, height)) => {
            let name = core::str::from_utf8(pose.name()).unwrap_or("?");
            match frame {
                None => log::line(&[
                    Piece::Text("capture: "),
                    Piece::Text(name),
                    Piece::Text(".png, "),
                    Piece::Dec(width),
                    Piece::Text(" x "),
                    Piece::Dec(height),
                ]),
                Some(frame) => log_frame(name, frame, drawn, thread),
            }
            Event::Saved { now: clock::milliseconds(thread) }
        }
        Err(why) => {
            log::line(&[
                Piece::Text("capture: "),
                Piece::Text(core::str::from_utf8(pose.name()).unwrap_or("?")),
                Piece::Text(" not saved: "),
                Piece::Text(why),
            ]);
            Event::NotSaved
        }
    };
    RUN.with(thread, |run| run.capture = run.capture.step(&run.script, event).0);
    Flow::Continue
}

/// A burst frame's line: its number, the time, and the camera it was drawn
/// with (each float's bits): the eye, the forward and the projection's
/// third row's x and y (temporal anti-aliasing's jitter, in clip units).
fn log_frame(name: &str, frame: u32, drawn: Option<Drawn>, thread: &Thread) {
    let head =
        [Piece::Text("capture: frame "), Piece::Text(name), Piece::Text(" "), Piece::Dec(frame), Piece::Text(" ms ")];
    let now = clock::milliseconds(thread);
    let Some(drawn) = drawn else {
        return log::line(&[head[0], head[1], head[2], head[3], head[4], Piece::Dec(now), Piece::Text(" camera unknown")]);
    };
    let [x, y, z] = drawn.eye.map(f32::to_bits);
    let [fx, fy, fz] = drawn.forward.map(f32::to_bits);
    let [jx, jy] = drawn.jitter.map(f32::to_bits);
    log::line(&[
        head[0], head[1], head[2], head[3], head[4], Piece::Dec(now), Piece::Text(" camera"),
        Piece::Text(" "), Piece::Hex(x), Piece::Text(" "), Piece::Hex(y), Piece::Text(" "), Piece::Hex(z),
        Piece::Text(" "), Piece::Hex(fx), Piece::Text(" "), Piece::Hex(fy), Piece::Text(" "), Piece::Hex(fz),
        Piece::Text(" "), Piece::Hex(jx), Piece::Text(" "), Piece::Hex(jy),
    ]);
}

fn save(ctx: &Context<'_>, path: &[u8]) -> Result<(u32, u32), &'static str> {
    let output = Output::before_interface(ctx).ok_or("the frame has no render output")?;
    let picture = output.read().map_err(|_| "the back buffer was not read")?;
    let path = Path::new(path).ok_or("no path")?;
    let mut file = File::create_always(path).ok_or("the file could not be made")?;
    screenshot::write_png(ctx.thread(), &picture, &mut file).map_err(screenshot::Refusal::text)?;
    Ok((picture.width(), picture.height()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &[u8] = b"# a run\nfolder Z:\\tmp\\out dir\r\nwait 15000\n\
        pose nw-high -72 26 66 0.6 -0.2 -0.5 73.7 0.1 1500 6000\n\
        pose s.2 1.5 -2.25 +3 0 0 1 60 .1 500 0 # last\n";

    #[test]
    fn a_script_parses() {
        let script = Script::parse(TEXT).unwrap();
        assert_eq!((script.count, script.wait_ms), (2, 15000));
        let first = script.poses[0];
        assert_eq!(first.name(), b"nw-high");
        assert_eq!((first.eye, first.fov, first.settle_ms), ([-72.0, 26.0, 66.0], 73.7, 6000));
        assert_eq!((script.poses[1].eye, script.poses[1].near), ([1.5, -2.25, 3.0], 0.1));
        let path = script.path(&script.poses[1], None);
        assert!(path.starts_with(b"Z:\\tmp\\out dir\\s.2.png\0"));
        let path = script.path(&script.poses[0], Some(7));
        assert!(path.starts_with(b"Z:\\tmp\\out dir\\nw-high-007.png\0"));
    }

    #[test]
    fn a_burst_line_makes_the_pose_before_it_a_burst() {
        let script = Script::parse(b"folder x\npose a 0 0 0 0 0 1 60 0.1 100 0\nburst 30 3.5 -1 90 20\n").unwrap();
        let burst = Burst { frames: 30, walk: 3.5, strafe: -1.0, turn: 90.0, step_s: 0.02 };
        assert_eq!(script.poses[0].shot, Shot::Burst(burst));
        let refused = |text: &[u8]| Script::parse(text).unwrap_err().line;
        assert_eq!(refused(b"folder x\nburst 30 0 0 0 20\npose a 0 0 0 0 0 1 60 0.1 100 0\n"), Some(2), "no pose");
        let twice = b"folder x\npose a 0 0 0 0 0 1 60 0.1 100 0\nburst 3 0 0 0 20\nburst 3 0 0 0 20\n";
        assert_eq!(refused(twice), Some(4), "a burst twice");
        assert_eq!(refused(b"folder x\npose a 0 0 0 0 0 1 60 0.1 100 0\nburst 1000 0 0 0 20\n"), Some(3));
        assert_eq!(refused(b"folder x\npose a 0 0 0 0 0 1 60 0.1 100 0\nburst 3 0 0 0 0\n"), Some(3), "no time");
    }

    #[test]
    fn a_burst_walks_and_turns_one_step_a_frame() {
        let script = Script::parse(b"folder x\npose a 1 2 3 0 -1 1 60 0.1 100 0\nburst 30 3 1 90 500\n").unwrap();
        let pose = script.poses[0];
        assert_eq!(pose.at(0).eye, pose.eye);
        let one = pose.at(1);
        // half a second: 1.5 m ahead (+z), 0.5 m right (+x), turned 45 degrees right
        assert!((one.eye[0] - 1.5).abs() < 1e-5 && one.eye[1] == 2.0 && (one.eye[2] - 4.5).abs() < 1e-5);
        assert!((one.forward[0] - one.forward[2]).abs() < 1e-5 && one.forward[0] > 0.0 && one.forward[1] == -1.0);
        let level = |f: [f32; 3]| f[0] * f[0] + f[2] * f[2];
        assert!((level(one.forward) - level(pose.forward)).abs() < 1e-5, "the pitch kept");
    }

    #[test]
    fn a_burst_saves_consecutive_frames_then_goes_on() {
        let script = Script::parse(b"folder x\npose a 0 0 0 0 0 1 60 0.1 100 0\nburst 2 0 0 0 20\npose b 0 0 0 0 0 1 60 0.1 100 0\n").unwrap();
        let mut run = Capture::Settling { pose: 0, since: 0 };
        run = run.step(&script, Event::Tick { now: 0 }).0;
        assert_eq!(run, Capture::Bursting { pose: 0, step: 0, saved: 0 });
        assert_eq!(run.asked(), Some((0, Some(0))));
        run = run.step(&script, Event::Placed).0;
        run = run.step(&script, Event::Placed).0;
        assert_eq!(run.pose(), Some((0, 2)));
        run = run.step(&script, Event::Saved { now: 5 }).0;
        assert_eq!(run, Capture::Bursting { pose: 0, step: 2, saved: 1 });
        run = run.step(&script, Event::Saved { now: 6 }).0;
        assert_eq!(run, Capture::Settling { pose: 1, since: 6 });
        assert_eq!(run.step(&script, Event::Placed).0, run, "a still pose does not move");
    }

    #[test]
    fn a_bad_line_refuses_the_script() {
        let refused = |text: &[u8]| Script::parse(text).unwrap_err();
        let pose = b"folder x\npose a 0 0 0 1 0 0 60 0.1 100 0\n";
        assert!(Script::parse(pose).is_ok());
        assert_eq!(refused(b"folder x\npose a 0 0 0 0 1 0 60 0.1 100 0\n").line, Some(2), "straight up");
        assert_eq!(refused(b"folder x\npose a 0 0 0 1 0 0 180 0.1 100 0\n").line, Some(2), "the fov");
        assert_eq!(refused(b"folder x\npose a 0 0 0 1 0 0 60 1 1 0\n").line, Some(2), "far not past near");
        assert_eq!(refused(b"folder x\npose ../a 0 0 0 1 0 0 60 0.1 100 0\n").line, Some(2), "a name");
        assert_eq!(refused(b"folder x\npose a 0 0 0 1 0 0 60 0.1 100 0 7\n").line, Some(2), "a word more");
        assert_eq!(refused(b"folder x\npose a 0 0 0 1e3 0 0 60 0.1 100 0\n").line, Some(2), "no exponent");
        assert_eq!(refused(b"folder x\npose a 0 0 0 1 0 0 60 0.1 100 0\npose a 1 0 0 1 0 0 60 0.1 100 0\n").line, Some(3));
        assert_eq!(refused(b"folder x\nzoom 2\n").line, Some(2));
        assert_eq!(refused(b"pose a 0 0 0 1 0 0 60 0.1 100 0\n").why, "no folder");
        assert_eq!(refused(b"folder x\nwait 1\n").why, "no pose");
    }

    #[test]
    fn a_run_waits_settles_saves_each_pose_and_ends() {
        let script = Script::parse(TEXT).unwrap();
        let tick = |now| Event::Tick { now };
        let mut run = Capture::Waiting { since: 1000 };
        assert_eq!(run.pose(), Some((0, 0)), "the first pose streams in while it waits");
        assert_eq!(run.step(&script, tick(15999)), (run, None));
        run = run.step(&script, tick(16000)).0;
        assert_eq!(run, Capture::Settling { pose: 0, since: 16000 });
        assert_eq!(run.step(&script, Event::Saved { now: 1 }), (run, None), "nothing asked yet");
        run = run.step(&script, tick(22000)).0;
        assert_eq!(run, Capture::Asked { pose: 0 });
        assert_eq!(run.step(&script, tick(30000)), (run, None), "asked until the frame saves it");
        run = run.step(&script, Event::Saved { now: 22100 }).0;
        assert_eq!(run, Capture::Settling { pose: 1, since: 22100 });
        run = run.step(&script, tick(22100)).0;
        assert_eq!(run, Capture::Asked { pose: 1 }, "no settle time");
        run = run.step(&script, Event::Saved { now: 22200 }).0;
        assert_eq!(run, Capture::Over { code: 0 });
        assert_eq!(run.step(&script, tick(22250)), (run, Some(0)), "the game's thread ends it");
        assert_eq!(Capture::Asked { pose: 1 }.step(&script, Event::NotSaved).0, Capture::Over { code: 1 });
        assert_eq!(Capture::Off.step(&script, tick(5)), (Capture::Off, None));
    }

    #[test]
    fn the_view_looks_along_the_pose_with_its_fov() {
        let script = Script::parse(b"folder x\npose a 1 2 3 0 0 2 90 0.5 100.5 0\n").unwrap();
        let (view, projection) = script.poses[0].matrices(2.0);
        assert_eq!(&view[..12], &[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        assert_eq!(&view[12..], &[1.0, 2.0, 3.0, 1.0]);
        assert!((projection[5] - 1.0).abs() < 1e-6 && (projection[0] - 0.5).abs() < 1e-6);
        assert!((projection[10] - 1.005).abs() < 1e-6 && (projection[14] + 0.5025).abs() < 1e-6);
    }
}
