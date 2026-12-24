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
//! wait 15000                       # ms from the script's start to pose 1
//! console r_motion_blur_quality 0  # a console line, run as pose 1 begins
//! pose <name> <x> <y> <z> <fx> <fy> <fz> <fov> <near> <far> <settle ms>
//! burst <frames> <walk m/s> <strafe m/s> <turn deg/s> <frame ms>
//! png stored                       # pictures not compressed
//! interface                        # each picture also as shown, interface and all
//! settle time                      # rests are their times (default: events)
//! next <idle ms> Z:\path\to\next.txt
//! ```
//!
//! A pose is the eye's place, the direction it looks (any length, not
//! straight up or down), the vertical field of view in degrees and the
//! depth range; the aspect is the game's own. The camera is at pose 1 from
//! the script's start, so its surroundings stream in during the wait;
//! each pose rests until the view is settled, then the next frame's scene,
//! before the interface is drawn over it (F12's, patch 152), is saved as
//! `<folder>\<name>.png`. With an `interface` line the same frame is saved
//! once more as it is about to be shown, the interface's movies on it, as
//! `<folder>\<name>-shown.png` (a burst's `<name>-000-shown.png`), and the run
//! goes on once both are saved. Settled is an event, not a time: the frames drawn
//! from the pose are enough for texture streaming to have asked for the view
//! ([`MIN_FRAMES`]) and it has had nothing in flight or loaded for
//! [`QUIET_LAUNCHES`] launches of its worker; then the eye adaptation is reset
//! (it takes the frame's own luminance, where it would converge) and
//! [`STEADY_FRAMES`] are drawn for the temporal filters. The wait and the
//! settle time are only upper bounds (and the log says which ended a rest);
//! `settle time` makes them the rests, as before. A camera cut redraws the
//! sun's cached shadows whole (patch 222).
//!
//! A `burst` line makes the pose before it a burst: from its rest's end on,
//! every frame the game draws is saved, `frames` of them, as
//! `<name>-000.png` and on, no rest between them, while the camera
//! moves one step a frame: `frame ms` of a walk along the pose's level
//! forward, a strafe to its right (negative: back, left) and a turn about
//! the vertical (positive: to the right), the pitch kept. A step is a frame,
//! not a time, so the path is the same however long a picture takes to save;
//! each frame's own camera, as the frame was drawn with it, is in the log
//! (the first frame or two can still be the pose's, drawn before the first
//! step was).
//!
//! A `console` line is run as the console runs a typed one (a render
//! option's change applied as the menu's is) when the pose after it begins,
//! before its wait or settle time. `png stored` writes the pictures with
//! nothing compressed (the same pixels in twice the bytes, in a fraction of
//! the drawing thread's time; capture.py compresses them afterwards).
//!
//! After the last picture the game exits with 0; with a `next` line it
//! stays in the map instead, the camera at the last pose, and looks for the
//! file `next` names every [`LOOK_MS`]: a script there is read, the file
//! deleted, and the run goes on with it as with the first (its folder, its
//! wait from its start, its poses), so a game started once takes any number
//! of scripts. No script in `idle ms` ends the game with 0; one it cannot
//! read is skipped, the reason in the log. A first script it cannot read,
//! or a picture not saved, ends the game with 2 or 1, the reason in
//! `srp_patches.log`.
//!
//! The camera is the one base_game_scene::apply_camera draws the scene from
//! (`camera.apply`): its director's transform and projection, written there
//! every frame. Nothing a match computes: the picture only. The projection's
//! temporal anti-aliasing jitter is not ours: renderer::render adds it later
//! (push_jittering 0x1BE4A0), so a run with it on draws it as a game does.

#![forbid(unsafe_code)]

use core::f32::math::sqrt;
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU8, Ordering};

use ragdoll::math::sin_cos;

use crate::screenshot;
use crate::vostok::back_buffer::Output;
use crate::vostok::camera::{self, Director, Drawn};
use crate::vostok::clock;
use crate::vostok::console;
use crate::vostok::files::{self, File, Path};
use crate::vostok::lobby_menu;
use crate::vostok::log::{self, Piece};
use crate::vostok::streaming::{self, Turn};
use crate::vostok::renderer;
use crate::vostok::system;
use crate::vostok::trig;
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};

/// What capture.py looks for in an exe to know it reads `console`, `png`
/// and `next` lines (an exe without them refuses such a script).
pub const FORMAT: &str = "capture script 2: console, png, next, interface";
/// The most poses a script has.
pub const MOST: usize = 64;
/// The longest pose name, and the longest folder or next script's path.
const NAME: usize = 48;
const FOLDER: usize = 200;
/// The longest script.
const SCRIPT: usize = 16 * 1024;
/// The most frames a burst saves (three digits in a name).
const FRAMES: u32 = 999;
/// A picture's path: the folder, `\`, the name, `-000.png` and a NUL, with
/// `-shown` before `.png` for the frame as shown.
const PATH: usize = FOLDER + 1 + NAME + 9 + SHOWN.len();
/// What a shown picture's name ends with.
const SHOWN: &[u8] = b"-shown";
/// The longest console line (the console's own), and a script's lines in
/// all, each with its NUL.
const LINE: usize = 240;
const CONSOLE: usize = 2048;
/// How often a game that waits for its next script looks for it (ms).
pub const LOOK_MS: u32 = 100;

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
    /// Its console lines (the script's, from the end of the pose before's):
    /// where they start and end in [`Script::console`].
    console: (u16, u16),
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
        console: (0, 0),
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

/// How the pictures are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Png {
    /// Compressed (patch 152's encoder), as F12's.
    Deflate,
    /// Nothing compressed: the same pixels, far less of the drawing thread's
    /// time.
    Stored,
}

/// Which pictures a pose's frame is saved as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pictures {
    /// The scene, before the interface is drawn over it.
    Scene,
    /// The scene, and the same frame as it is shown.
    SceneAndShown,
}

/// Where the next script is looked for, and how long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Next {
    path: [u8; FOLDER + 1],
    idle_ms: u32,
}

impl Next {
    fn path(&self) -> Option<Path<'_>> {
        Path::new(&self.path)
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
    /// The console lines, each with its NUL, in the script's order.
    console: [u8; CONSOLE],
    console_len: usize,
    png: Png,
    pictures: Pictures,
    settle: Settle,
    next: Option<Next>,
}

/// Why a script is refused: what is wrong, and the line (from 1) it is
/// on, or none for the script as a whole (no folder, no pose).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused {
    pub line: Option<u32>,
    pub why: &'static str,
}

impl Script {
    const EMPTY: Script = Script {
        folder: [0; FOLDER],
        folder_len: 0,
        wait_ms: 0,
        poses: [Pose::NONE; MOST],
        count: 0,
        console: [0; CONSOLE],
        console_len: 0,
        png: Png::Deflate,
        pictures: Pictures::Scene,
        settle: Settle::Events,
        next: None,
    };

    fn poses(&self) -> &[Pose] {
        &self.poses[..self.count]
    }

    /// The scene's picture: `<folder>\<name>.png`, or a burst's frame's
    /// `<folder>\<name>-<nnn>.png`, and a NUL.
    fn path(&self, pose: &Pose, frame: Option<u32>) -> [u8; PATH] {
        self.named(pose, frame, b"")
    }

    /// The shown frame's picture: the scene's name and `-shown`.
    fn shown_path(&self, pose: &Pose, frame: Option<u32>) -> [u8; PATH] {
        self.named(pose, frame, SHOWN)
    }

    fn named(&self, pose: &Pose, frame: Option<u32>, end: &[u8]) -> [u8; PATH] {
        let mut path = [0; PATH];
        let digits = frame.map(|n| [b'-', b'0' + (n / 100 % 10) as u8, b'0' + (n / 10 % 10) as u8, b'0' + (n % 10) as u8]);
        let number: &[u8] = match &digits {
            Some(digits) => digits,
            None => &[],
        };
        let parts: [&[u8]; 6] = [&self.folder[..self.folder_len], b"\\", pose.name(), number, end, b".png"];
        for (slot, &byte) in path.iter_mut().zip(parts.into_iter().flatten()) {
            *slot = byte;
        }
        path
    }

    /// Parse, don't validate: every line is a folder, a wait, a console
    /// line, a pose, a burst, the pictures' encoding, the next script, a
    /// comment or empty, else the whole script is refused.
    pub fn parse(text: &[u8]) -> Result<Script, Refused> {
        let mut script = Script::EMPTY;
        // where the console lines of the pose to come start
        let mut lines_from = 0;
        for (index, line) in text.split(|&c| c == b'\n').enumerate() {
            let at = |why| Refused { line: Some(index as u32 + 1), why };
            let line = line.split(|&c| c == b'#').next().unwrap_or(&[]).trim_ascii();
            let mut words = line.split(|c| c.is_ascii_whitespace()).filter(|w| !w.is_empty());
            let printable = |text: &[u8], most| !text.is_empty() && text.len() <= most && text.iter().all(|c| (b' '..=b'~').contains(c));
            match words.next() {
                None => {}
                Some(b"folder") => {
                    let folder = line[b"folder".len()..].trim_ascii();
                    if !printable(folder, FOLDER) {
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
                Some(b"console") => {
                    let text = line[b"console".len()..].trim_ascii();
                    let end = script.console_len + text.len() + 1;
                    if !printable(text, LINE) || end > CONSOLE {
                        return Err(at("console <a line of 1 to 240 printable ASCII bytes, 2 KiB in all>"));
                    }
                    script.console[script.console_len..end - 1].copy_from_slice(text);
                    script.console_len = end;
                }
                Some(b"interface") => {
                    if words.next().is_some() {
                        return Err(at("interface, with nothing after it"));
                    }
                    script.pictures = Pictures::SceneAndShown;
                }
                Some(b"png") => {
                    script.png = match (words.next(), words.next()) {
                        (Some(b"stored"), None) => Png::Stored,
                        (Some(b"deflate"), None) => Png::Deflate,
                        _ => return Err(at("png stored|deflate")),
                    };
                }
                Some(b"settle") => {
                    script.settle = match (words.next(), words.next()) {
                        (Some(b"events"), None) => Settle::Events,
                        (Some(b"time"), None) => Settle::Time,
                        _ => return Err(at("settle events|time")),
                    };
                }
                Some(b"next") => {
                    let at = at("next <idle ms> <a path of 1 to 200 printable ASCII bytes>");
                    let idle_ms = words.next().and_then(whole).ok_or(at)?;
                    let rest = line[b"next".len()..].trim_ascii();
                    let path = rest[rest.iter().position(u8::is_ascii_whitespace).ok_or(at)?..].trim_ascii();
                    if !printable(path, FOLDER) {
                        return Err(at);
                    }
                    let mut next = Next { path: [0; FOLDER + 1], idle_ms };
                    next.path[..path.len()].copy_from_slice(path);
                    script.next = Some(next);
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
                    let mut pose = pose(&mut words).ok_or(at(
                        "pose <name> <x> <y> <z> <fx> <fy> <fz> <fov 1..170> <near> <far> <settle ms>",
                    ))?;
                    if script.poses().iter().any(|p| p.name() == pose.name()) {
                        return Err(at("a pose name twice"));
                    }
                    // CONSOLE is under u16's range
                    pose.console = (lines_from as u16, script.console_len as u16);
                    lines_from = script.console_len;
                    script.poses[script.count] = pose;
                    script.count += 1;
                }
                Some(_) => return Err(at("a line is folder, wait, console, pose, burst, png, interface, settle or next")),
            }
        }
        if script.folder_len == 0 {
            return Err(Refused { line: None, why: "no folder" });
        }
        if script.count == 0 {
            return Err(Refused { line: None, why: "no pose" });
        }
        if lines_from != script.console_len {
            return Err(Refused { line: None, why: "a console line after the last pose" });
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

/// How a pose's rest (and the first pose's wait) ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settle {
    /// When the picture is settled ([`Seen::settled`]), its time only an
    /// upper bound; then the eye adaptation is reset and [`STEADY_FRAMES`]
    /// drawn before the picture.
    Events,
    /// After its time, as before events (`settle time`).
    Time,
}

/// Texture streaming's launches in a row with nothing in flight or loaded
/// that mean it has nothing more to load for the view: a batch's requests
/// get their slots at the launch after it and are in flight at the next
/// (scene::process_streaming 0x154020).
pub const QUIET_LAUNCHES: u32 = 4;
/// Frames drawn from the camera's new place before streaming's quiet counts
/// (its first batch is launched at the first, loading at the third).
pub const MIN_FRAMES: u32 = 6;
/// Frames drawn after the eye adaptation's reset, for the temporal filters
/// (anti-aliasing's history, the ambient occlusion's) to take the view.
pub const STEADY_FRAMES: u32 = 30;
/// The longest the steady frames are waited for (a game drawing no frame).
const STEADY_MS: u32 = 3000;

/// What the drawing thread has seen, as the game's thread reads it at a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    /// Frames drawn since the run began.
    pub frames: u32,
    /// Texture streaming's latest launches in a row with nothing in flight or
    /// loaded.
    pub quiet: u32,
}

impl Seen {
    /// Whether the view since frame `from` is settled: drawn long enough for
    /// streaming to have asked for it, and streaming quiet since.
    fn settled(self, from: u32) -> bool {
        self.frames.wrapping_sub(from) >= MIN_FRAMES && self.quiet >= QUIET_LAUNCHES
    }
}

/// Why a rest ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    /// Settled ([`Settle::Events`]).
    Quiet,
    /// Its time, an upper bound, came first ([`Settle::Events`]).
    Bound,
    /// Its time ([`Settle::Time`]).
    Timer,
}

fn rest(settle: Settle, seen: Seen, from: u32, elapsed: u32, most: u32) -> Option<Rest> {
    match settle {
        Settle::Time => (elapsed >= most).then_some(Rest::Timer),
        Settle::Events if seen.settled(from) => Some(Rest::Quiet),
        Settle::Events => (elapsed >= most).then_some(Rest::Bound),
    }
}

/// Where a run is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capture {
    /// The environment not looked at yet (the world's first tick does).
    Unread,
    /// No `SKHID_CAPTURE`: the game's own camera, nothing else, ever.
    Off,
    /// `pose` begins at the next tick: its console lines run, then the
    /// first pose's wait or a later one's settle time starts. The camera is
    /// at it already.
    Entering { pose: usize },
    /// The script is in since `since` (ms) and frame `from`; the camera at
    /// pose 0 while it streams in.
    Waiting { since: u32, from: u32 },
    /// At `pose` since `since` and frame `from`, resting.
    Settling { pose: usize, since: u32, from: u32 },
    /// At `pose`, settled at `since` and frame `from`, the eye adaptation
    /// reset: [`STEADY_FRAMES`] drawn before the picture.
    Steadying { pose: usize, since: u32, from: u32 },
    /// The next frame's scene is the picture of `pose`.
    Asked { pose: usize },
    /// A burst: the camera at `step` of `pose`'s path, `saved` of its frames
    /// saved.
    Bursting { pose: usize, step: u32, saved: u32 },
    /// The scene of a picture of `pose` is saved; the same frame as shown is
    /// saved at its present (`interface`). `step` and `saved` as a burst's, 0
    /// for a still pose.
    Showing { pose: usize, step: u32, saved: u32 },
    /// The script done since `since`, the camera at its last pose: the next
    /// script is looked for every [`LOOK_MS`], last at `looked`.
    Listening { since: u32, looked: u32 },
    /// The run is over: the game's thread ends the process with `code` at its
    /// next tick.
    Over { code: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The world's tick at `now` ms, with what the drawing thread has seen.
    Tick { now: u32, seen: Seen },
    /// The camera was put at the burst's step.
    Placed,
    /// The asked picture was saved, at `now` ms.
    Saved { now: u32 },
    /// It was not.
    NotSaved,
}

/// What the game's thread does after a tick's step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Nothing,
    /// Runs `pose`'s console lines.
    Console(usize),
    /// The first pose's wait ended, `ms` and `frames` after it began: logged.
    Waited { rest: Rest, ms: u32, frames: u32 },
    /// `pose` rested `ms` and `frames`: logged, and the eye adaptation reset.
    Rested { pose: usize, rest: Rest, ms: u32, frames: u32 },
    /// Looks for the next script.
    Look,
    /// No next script came in its idle time: the run is over.
    Idle,
    /// Ends the process with `code`.
    Exit(u32),
}

impl Capture {
    /// The run after `event`, and what the game's thread does now.
    pub fn step(self, script: &Script, event: Event) -> (Capture, Action) {
        let poses = script.poses();
        let only = |capture| (capture, Action::Nothing);
        let shot = |pose: usize| match poses[pose].shot {
            Shot::Still => Capture::Asked { pose },
            Shot::Burst(_) => Capture::Bursting { pose, step: 0, saved: 0 },
        };
        match (self, event) {
            (Capture::Entering { pose }, Event::Tick { now, seen }) => {
                let next = match pose {
                    0 => Capture::Waiting { since: now, from: seen.frames },
                    _ => Capture::Settling { pose, since: now, from: seen.frames },
                };
                (next, Action::Console(pose))
            }
            (Capture::Waiting { since, from }, Event::Tick { now, seen }) => {
                let (ms, frames) = (now.wrapping_sub(since), seen.frames.wrapping_sub(from));
                let settling = Capture::Settling { pose: 0, since: now, from: seen.frames };
                match rest(script.settle, seen, from, ms, script.wait_ms) {
                    None => only(self),
                    // no wait asked (a game already up): nothing to say
                    Some(_) if script.wait_ms == 0 => only(settling),
                    Some(rest) => (settling, Action::Waited { rest, ms, frames }),
                }
            }
            (Capture::Settling { pose, since, from }, Event::Tick { now, seen }) => {
                let (ms, frames) = (now.wrapping_sub(since), seen.frames.wrapping_sub(from));
                match rest(script.settle, seen, from, ms, poses[pose].settle_ms) {
                    None => only(self),
                    Some(Rest::Timer) => only(shot(pose)),
                    Some(rest) => (
                        Capture::Steadying { pose, since: now, from: seen.frames },
                        Action::Rested { pose, rest, ms, frames },
                    ),
                }
            }
            (Capture::Steadying { pose, since, from }, Event::Tick { now, seen })
                if seen.frames.wrapping_sub(from) >= STEADY_FRAMES || now.wrapping_sub(since) >= STEADY_MS =>
            {
                only(shot(pose))
            }
            (Capture::Bursting { pose, step, saved }, Event::Placed) => {
                only(Capture::Bursting { pose, step: step + 1, saved })
            }
            (Capture::Showing { pose, step, saved }, Event::Placed) => {
                only(Capture::Showing { pose, step: step + 1, saved })
            }
            (Capture::Asked { pose }, Event::Saved { .. }) if script.pictures == Pictures::SceneAndShown => {
                only(Capture::Showing { pose, step: 0, saved: 0 })
            }
            (Capture::Bursting { pose, step, saved }, Event::Saved { .. })
                if script.pictures == Pictures::SceneAndShown =>
            {
                only(Capture::Showing { pose, step, saved })
            }
            (Capture::Asked { pose }, Event::Saved { now }) => only(taken(script, pose, 0, 0, now)),
            (Capture::Bursting { pose, step, saved } | Capture::Showing { pose, step, saved }, Event::Saved { now }) => {
                only(taken(script, pose, step, saved, now))
            }
            (Capture::Asked { .. } | Capture::Bursting { .. } | Capture::Showing { .. }, Event::NotSaved) => {
                only(Capture::Over { code: 1 })
            }
            (Capture::Listening { since, .. }, Event::Tick { now, .. })
                if script.next.is_some_and(|next| now.wrapping_sub(since) >= next.idle_ms) =>
            {
                (Capture::Over { code: 0 }, Action::Idle)
            }
            (Capture::Listening { since, looked }, Event::Tick { now, .. }) if now.wrapping_sub(looked) >= LOOK_MS => {
                (Capture::Listening { since, looked: now }, Action::Look)
            }
            (Capture::Over { code }, Event::Tick { .. }) => (self, Action::Exit(code)),
            _ => only(self),
        }
    }

    /// The pose the camera is at, and the step of its burst.
    fn pose(self, script: &Script) -> Option<(usize, u32)> {
        match self {
            Capture::Waiting { .. } => Some((0, 0)),
            Capture::Entering { pose }
            | Capture::Settling { pose, .. }
            | Capture::Steadying { pose, .. }
            | Capture::Asked { pose } => Some((pose, 0)),
            Capture::Bursting { pose, step, .. } | Capture::Showing { pose, step, .. } => Some((pose, step)),
            Capture::Listening { .. } => Some((script.count.checked_sub(1)?, 0)),
            Capture::Unread | Capture::Off | Capture::Over { .. } => None,
        }
    }

    /// The picture whose shown frame is still to be saved: its pose, and its
    /// number in a burst.
    fn showing(self, script: &Script) -> Option<(usize, Option<u32>)> {
        let Capture::Showing { pose, saved, .. } = self else { return None };
        let burst = matches!(script.poses[pose].shot, Shot::Burst(_));
        Some((pose, burst.then_some(saved)))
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

/// Where the run goes once the `saved`-th frame of `pose` is saved (a still
/// pose's only one), at `now`.
fn taken(script: &Script, pose: usize, step: u32, saved: u32, now: u32) -> Capture {
    match script.poses()[pose].shot {
        Shot::Burst(burst) if saved + 1 < burst.frames => Capture::Bursting { pose, step, saved: saved + 1 },
        _ if pose + 1 < script.count => Capture::Entering { pose: pose + 1 },
        _ => match script.next {
            Some(_) => Capture::Listening { since: now, looked: now },
            None => Capture::Over { code: 0 },
        },
    }
}

struct Run {
    capture: Capture,
    script: Script,
    /// The scripts read so far, for the log.
    scripts: u32,
}

/// The game's thread ticks and places the camera, the drawing thread saves.
static RUN: Lock<Run> = Lock::new(Run { capture: Capture::Unread, script: Script::EMPTY, scripts: 0 });

/// Whether there is a run, for the hooks' first look: [`UNREAD`] until the
/// world's first tick, then [`OFF`] for good, or [`ON`] once [`RUN`] holds
/// it (written by the game's thread alone). Off, no hook takes the lock.
static STARTED: AtomicU8 = AtomicU8::new(UNREAD);
const UNREAD: u8 = 0;
const OFF: u8 = 1;
const ON: u8 = 2;

/// Frames the drawing thread drew since the run began (`render.flash_ui`), and texture
/// streaming's latest launches in a row with nothing in flight or loaded (`streaming.update`):
/// written by the drawing thread alone, read by the game's at its ticks.
static FRAMES_DRAWN: AtomicU32 = AtomicU32::new(0);
static STREAMING_QUIET: AtomicU32 = AtomicU32::new(0);
/// Texture streaming's updates and launches since the run began, for the log.
static STREAMING_UPDATES: AtomicU32 = AtomicU32::new(0);
static STREAMING_LAUNCHES: AtomicU32 = AtomicU32::new(0);

/// A script's text from the file at `path`: none when there is no file, or
/// it cannot be read, or it is 16 KiB or more.
fn read_script<'t>(path: Path, text: &'t mut [u8; SCRIPT]) -> Option<&'t [u8]> {
    let read = File::open(path).and_then(|mut file| file.read(text))?;
    text.get(..read as usize).filter(|_| (read as usize) < SCRIPT)
}

fn log_refused(head: &str, refused: Refused) {
    match refused.line {
        Some(line) => log::line(&[
            Piece::Text(head),
            Piece::Text(", line "),
            Piece::Dec(line),
            Piece::Text(": "),
            Piece::Text(refused.why),
        ]),
        None => log::line(&[Piece::Text(head), Piece::Text(": "), Piece::Text(refused.why)]),
    }
}

fn log_read(script: &Script, number: u32) {
    log::line(&[
        Piece::Text("capture: script "),
        Piece::Dec(number),
        Piece::Text(", "),
        Piece::Dec(script.count as u32),
        Piece::Text(" poses ("),
        Piece::Text(FORMAT),
        Piece::Text(")"),
    ]);
}

/// The world's first tick: the run, from the environment and its script.
fn start(thread: &Thread) -> (Capture, Script) {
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
    let Some(text) = Path::new(&room[..=len]).and_then(|path| read_script(path, &mut text)) else {
        log::line(&[Piece::Text("capture: SKHID_CAPTURE names no script the game can read (16 KiB at most)")]);
        return (Capture::Over { code: 2 }, Script::EMPTY);
    };
    match Script::parse(text) {
        Ok(script) => {
            log_read(&script, 1);
            (Capture::Entering { pose: 0 }, script)
        }
        Err(refused) => {
            log_refused("capture: the script is refused", refused);
            (Capture::Over { code: 2 }, Script::EMPTY)
        }
    }
}

/// `pose`'s console lines, run on the game's thread (copied out first: a
/// command may wait for the drawing thread, which takes [`RUN`]).
fn run_console(thread: &Thread, pose: usize) {
    let mut lines = [0u8; CONSOLE];
    let len = RUN.with(thread, |run| {
        let (start, end) = run.script.poses[pose].console;
        let (start, end) = (usize::from(start), usize::from(end));
        lines[..end - start].copy_from_slice(&run.script.console[start..end]);
        end - start
    });
    for line in lines[..len].split_inclusive(|&c| c == 0).filter_map(|line| CStr::from_bytes_with_nul(line).ok()) {
        log::line(&[Piece::Text("capture: console "), Piece::Text(line.to_str().unwrap_or("?"))]);
        console::execute(thread, line);
    }
}

/// The next script, when its file is there: read, the file deleted, and the
/// run goes on with it. One the game cannot read is skipped (its file
/// deleted, the reason logged); a file the game cannot delete ends the run
/// (it would be read again and again).
fn look(thread: &Thread) {
    let Some(next) = RUN.with(thread, |run| run.script.next) else { return };
    let Some(path) = next.path() else { return };
    let mut text = [0u8; SCRIPT];
    let Some(text) = read_script(path, &mut text) else { return };
    let parsed = Script::parse(text);
    if !files::delete(path) {
        log::line(&[Piece::Text("capture: the next script's file could not be deleted")]);
        RUN.with(thread, |run| run.capture = Capture::Over { code: 2 });
        return;
    }
    match parsed {
        Ok(script) => RUN.with(thread, |run| {
            run.scripts += 1;
            log_read(&script, run.scripts);
            run.script = script;
            run.capture = Capture::Entering { pose: 0 };
        }),
        Err(refused) => log_refused("capture: a next script is refused", refused),
    }
}

/// A rest's line: the pose (none for the first pose's wait), how it ended,
/// how long and how many frames it took.
fn log_rest(thread: &Thread, pose: Option<usize>, rest: Rest, ms: u32, frames: u32) {
    let mut name = [0u8; NAME];
    let len = match pose {
        Some(pose) => RUN.with(thread, |run| {
            let own = run.script.poses[pose].name();
            name[..own.len()].copy_from_slice(own);
            own.len()
        }),
        None => 0,
    };
    let what = match pose {
        Some(_) => core::str::from_utf8(&name[..len]).unwrap_or("?"),
        None => "the first streaming",
    };
    let how = match rest {
        Rest::Quiet => " settled (texture streaming quiet) in ",
        Rest::Bound => " not settled (texture streaming busy) at its bound, ",
        Rest::Timer => " rested its time, ",
    };
    log::line(&[
        Piece::Text("capture: "),
        Piece::Text(what),
        Piece::Text(how),
        Piece::Dec(ms),
        Piece::Text(" ms, "),
        Piece::Dec(frames),
        Piece::Text(" frames"),
        Piece::Text(" (streaming: "),
        Piece::Dec(STREAMING_LAUNCHES.load(Ordering::Relaxed)),
        Piece::Text(" launches of "),
        Piece::Dec(STREAMING_UPDATES.load(Ordering::Relaxed)),
        Piece::Text(" updates, "),
        Piece::Dec(STREAMING_QUIET.load(Ordering::Relaxed)),
        Piece::Text(" in a row)"),
    ]);
}

/// `streaming.update` (the drawing thread, each frame with streamable
/// textures that patch 137 does not hold, so a held frame is no launch here):
/// whether streaming has anything in flight or loaded.
pub fn on_streaming(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if STARTED.load(Ordering::Acquire) != ON {
        return Flow::Continue;
    }
    STREAMING_UPDATES.fetch_add(1, Ordering::Relaxed);
    let quiet = match streaming::turn(ctx) {
        Turn::Launch => {
            STREAMING_LAUNCHES.fetch_add(1, Ordering::Relaxed);
            STREAMING_QUIET.load(Ordering::Relaxed).saturating_add(1)
        }
        Turn::Finish => 0,
    };
    STREAMING_QUIET.store(quiet, Ordering::Release);
    Flow::Continue
}

/// `game_world.after_move`: every tick of a world.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let now = clock::milliseconds(thread);
    match STARTED.load(Ordering::Acquire) {
        OFF => return Flow::Continue,
        UNREAD => {
            let (capture, script) = start(thread);
            let on = capture != Capture::Off;
            if on {
                RUN.with(thread, |run| (run.capture, run.script, run.scripts) = (capture, script, 1));
            }
            STARTED.store(if on { ON } else { OFF }, Ordering::Release);
            if !on {
                return Flow::Continue;
            }
        }
        _ => {}
    }
    let seen = Seen { frames: FRAMES_DRAWN.load(Ordering::Acquire), quiet: STREAMING_QUIET.load(Ordering::Acquire) };
    let action = RUN.with(thread, |run| {
        let (next, action) = run.capture.step(&run.script, Event::Tick { now, seen });
        run.capture = next;
        action
    });
    match action {
        Action::Nothing => {}
        Action::Console(pose) => run_console(thread, pose),
        Action::Waited { rest, ms, frames } => log_rest(thread, None, rest, ms, frames),
        Action::Rested { pose, rest, ms, frames } => {
            lobby_menu::reset_eye_adaptation(thread);
            log_rest(thread, Some(pose), rest, ms, frames);
        }
        Action::Look => look(thread),
        Action::Idle => log::line(&[Piece::Text("capture: no next script in its idle time")]),
        Action::Exit(code) => {
            log::line(&[Piece::Text("capture: over, exit code "), Piece::Dec(code)]);
            system::exit(thread, code);
        }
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
        let (pose, step) = run.capture.pose(&run.script)?;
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
    FRAMES_DRAWN.fetch_add(1, Ordering::AcqRel);
    let thread = ctx.thread();
    let drawn = DRAWN.with(thread, |slot| slot.take());
    let asked = RUN.with(thread, |run| {
        let (pose, frame) = run.capture.asked()?;
        let pose = run.script.poses[pose];
        Some((pose, frame, run.script.path(&pose, frame), run.script.png))
    });
    let Some((pose, frame, path, png)) = asked else { return Flow::Continue };
    let started = clock::milliseconds(thread);
    let event = match save(ctx, &path, png) {
        Ok((width, height, read)) => {
            let name = core::str::from_utf8(pose.name()).unwrap_or("?");
            let now = clock::milliseconds(thread);
            match frame {
                None => log::line(&[
                    Piece::Text("capture: "),
                    Piece::Text(name),
                    Piece::Text(".png, "),
                    Piece::Dec(width),
                    Piece::Text(" x "),
                    Piece::Dec(height),
                    Piece::Text(", saved in "),
                    Piece::Dec(now.wrapping_sub(started)),
                    Piece::Text(" ms (read in "),
                    Piece::Dec(read.wrapping_sub(started)),
                    Piece::Text(" ms)"),
                ]),
                Some(frame) => log_frame(name, frame, drawn, thread),
            }
            Event::Saved { now }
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
    step_saved(thread, event);
    Flow::Continue
}

/// `render_output.present`: the frame as it is about to be shown, saved
/// when its scene was and the script asks for both.
pub fn on_present(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    if STARTED.load(Ordering::Acquire) != ON {
        return Flow::Continue;
    }
    let thread = ctx.thread();
    let showing = RUN.with(thread, |run| {
        let (pose, frame) = run.capture.showing(&run.script)?;
        Some((run.script.shown_path(&run.script.poses[pose], frame), run.script.png))
    });
    let Some((path, png)) = showing else { return Flow::Continue };
    let saved = Output::before_present(ctx)
        .ok_or("the frame has no render output")
        .and_then(|output| write(ctx, &output, &path, png));
    let event = match saved {
        Ok(_) => Event::Saved { now: clock::milliseconds(thread) },
        Err(why) => {
            log::line(&[Piece::Text("capture: the shown frame not saved: "), Piece::Text(why)]);
            Event::NotSaved
        }
    };
    step_saved(thread, event);
    Flow::Continue
}

/// The run after a picture's saving, `event`; a script done is logged.
fn step_saved(thread: &Thread, event: Event) {
    let done = RUN.with(thread, |run| {
        run.capture = run.capture.step(&run.script, event).0;
        matches!(run.capture, Capture::Listening { .. }).then_some(run.scripts)
    });
    if let Some(number) = done {
        log::line(&[Piece::Text("capture: script "), Piece::Dec(number), Piece::Text(" done, waiting for the next")]);
    }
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

/// The frame's scene saved at `path`: its size, and when the back buffer was read (ms).
fn save(ctx: &Context<'_>, path: &[u8], png: Png) -> Result<(u32, u32, u32), &'static str> {
    let output = Output::before_interface(ctx).ok_or("the frame has no render output")?;
    write(ctx, &output, path, png)
}

/// `output`'s back buffer saved at `path`, as [`save`].
fn write(ctx: &Context<'_>, output: &Output<'_>, path: &[u8], png: Png) -> Result<(u32, u32, u32), &'static str> {
    let picture = output.read().map_err(|_| "the back buffer was not read")?;
    let read = clock::milliseconds(ctx.thread());
    let path = Path::new(path).ok_or("no path")?;
    let mut file = File::create_always(path).ok_or("the file could not be made")?;
    let write = match png {
        Png::Deflate => screenshot::write_png,
        Png::Stored => screenshot::write_png_stored,
    };
    write(ctx.thread(), &picture, &mut file).map_err(screenshot::Refusal::text)?;
    Ok((picture.width(), picture.height(), read))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tick(now: u32, frames: u32, quiet: u32) -> Event {
        Event::Tick { now, seen: Seen { frames, quiet } }
    }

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
        let script = Script::parse(b"folder x\nsettle time\npose a 0 0 0 0 0 1 60 0.1 100 0\nburst 2 0 0 0 20\npose b 0 0 0 0 0 1 60 0.1 100 0\n").unwrap();
        let mut run = Capture::Settling { pose: 0, since: 0, from: 0 };
        run = run.step(&script, tick(0, 0, 0)).0;
        assert_eq!(run, Capture::Bursting { pose: 0, step: 0, saved: 0 });
        assert_eq!(run.asked(), Some((0, Some(0))));
        run = run.step(&script, Event::Placed).0;
        run = run.step(&script, Event::Placed).0;
        assert_eq!(run.pose(&script), Some((0, 2)));
        run = run.step(&script, Event::Saved { now: 5 }).0;
        assert_eq!(run, Capture::Bursting { pose: 0, step: 2, saved: 1 });
        run = run.step(&script, Event::Saved { now: 6 }).0;
        assert_eq!(run, Capture::Entering { pose: 1 });
        assert_eq!(run.step(&script, tick(7, 3, 0)), (Capture::Settling { pose: 1, since: 7, from: 3 }, Action::Console(1)));
        assert_eq!(run.step(&script, Event::Placed).0, run, "a still pose does not move");
    }

    #[test]
    fn an_interface_script_goes_on_only_once_the_shown_frame_is_saved_too() {
        let script = Script::parse(b"folder x\nsettle time\ninterface\npose a 0 0 0 0 0 1 60 0.1 100 0\nburst 2 0 0 0 20\npose b 0 0 0 0 0 1 60 0.1 100 0\n").unwrap();
        assert!(script.shown_path(&script.poses[0], Some(1)).starts_with(b"x\\a-001-shown.png\0"));
        assert!(script.shown_path(&script.poses[1], None).starts_with(b"x\\b-shown.png\0"));
        let saved = |run: Capture| run.step(&script, Event::Saved { now: 5 }).0;
        let scene = saved(Capture::Bursting { pose: 0, step: 0, saved: 0 });
        assert_eq!((scene.asked(), scene.showing(&script)), (None, Some((0, Some(0)))), "no new scene yet");
        // the camera goes on along its path while the shown frame waits
        let moved = scene.step(&script, Event::Placed).0;
        assert_eq!(saved(moved), Capture::Bursting { pose: 0, step: 1, saved: 1 });
        assert_eq!(saved(saved(Capture::Bursting { pose: 0, step: 1, saved: 1 })), Capture::Entering { pose: 1 });
        let last = saved(Capture::Asked { pose: 1 });
        assert_eq!(last.showing(&script), Some((1, None)), "the run is not over yet");
        assert_eq!(saved(last), Capture::Over { code: 0 });
        assert_eq!(last.step(&script, Event::NotSaved).0, Capture::Over { code: 1 });
        assert_eq!(Script::parse(b"folder x\ninterface yes\n").unwrap_err().line, Some(2));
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
        assert_eq!(refused(b"folder x\npng fast\npose a 0 0 0 1 0 0 60 0.1 100 0\n").line, Some(2), "png");
        assert_eq!(refused(b"folder x\nnext 100\npose a 0 0 0 1 0 0 60 0.1 100 0\n").line, Some(2), "next: no path");
        assert_eq!(refused(b"folder x\nnext soon x\n").line, Some(2), "next: no idle time");
        assert_eq!(refused(b"folder x\nconsole\n").line, Some(2), "an empty console line");
        assert_eq!(refused(b"folder x\npose a 0 0 0 1 0 0 60 0.1 100 0\nconsole r_x 1\n").why, "a console line after the last pose");
        let long = [b"folder x\n".as_slice(), &[b"console ", &[b'a'; 200][..], b"\n"].concat().repeat(11), pose].concat();
        assert_eq!(refused(&long).line, Some(12), "2 KiB of console lines at most");
    }

    #[test]
    fn console_lines_belong_to_the_pose_after_them() {
        let script = Script::parse(
            b"folder x\nconsole r_a 1\nconsole r_b 2\npose a 0 0 0 1 0 0 60 0.1 100 0\npose b 0 0 0 1 0 0 60 0.1 100 0\n\
              console r_a 0\npose c 0 0 0 1 0 0 60 0.1 100 0\npng stored\nnext 60000 Z:\\tmp\\next.txt\n",
        )
        .unwrap();
        let lines = |pose: usize| {
            let (start, end) = script.poses[pose].console;
            script.console[usize::from(start)..usize::from(end)].to_vec()
        };
        assert_eq!(lines(0), b"r_a 1\0r_b 2\0");
        assert_eq!(lines(1), b"");
        assert_eq!(lines(2), b"r_a 0\0");
        assert_eq!(script.png, Png::Stored);
        let next = script.next.unwrap();
        assert_eq!(next.idle_ms, 60000);
        assert!(next.path.starts_with(b"Z:\\tmp\\next.txt\0"));
        assert_eq!(Script::parse(TEXT).unwrap().png, Png::Deflate, "compressed unless asked");
    }

    #[test]
    fn a_run_waits_settles_saves_each_pose_and_ends() {
        // `settle time`: the rests are their times, as before events
        let script = Script::parse(&[b"settle time\n".as_slice(), TEXT].concat()).unwrap();
        let tick = |now| tick(now, 0, 0);
        let only = |run| (run, Action::Nothing);
        let mut run = Capture::Entering { pose: 0 };
        assert_eq!(run.pose(&script), Some((0, 0)), "the first pose streams in from the start");
        assert_eq!(run.step(&script, tick(1000)), (Capture::Waiting { since: 1000, from: 0 }, Action::Console(0)));
        run = Capture::Waiting { since: 1000, from: 0 };
        assert_eq!(run.pose(&script), Some((0, 0)), "and while it waits");
        assert_eq!(run.step(&script, tick(15999)), only(run));
        let (next, action) = run.step(&script, tick(16000));
        assert_eq!(next, Capture::Settling { pose: 0, since: 16000, from: 0 });
        assert_eq!(action, Action::Waited { rest: Rest::Timer, ms: 15000, frames: 0 });
        run = next;
        assert_eq!(run.step(&script, Event::Saved { now: 1 }), only(run), "nothing asked yet");
        run = run.step(&script, tick(22000)).0;
        assert_eq!(run, Capture::Asked { pose: 0 });
        assert_eq!(run.step(&script, tick(30000)), only(run), "asked until the frame saves it");
        run = run.step(&script, Event::Saved { now: 22100 }).0;
        assert_eq!(run, Capture::Entering { pose: 1 });
        run = run.step(&script, tick(22100)).0;
        assert_eq!(run, Capture::Settling { pose: 1, since: 22100, from: 0 });
        run = run.step(&script, tick(22116)).0;
        assert_eq!(run, Capture::Asked { pose: 1 }, "no settle time");
        run = run.step(&script, Event::Saved { now: 22200 }).0;
        assert_eq!(run, Capture::Over { code: 0 }, "no next script: the end");
        assert_eq!(run.step(&script, tick(22250)), (run, Action::Exit(0)), "the game's thread ends it");
        assert_eq!(Capture::Asked { pose: 1 }.step(&script, Event::NotSaved).0, Capture::Over { code: 1 });
        assert_eq!(Capture::Off.step(&script, tick(5)), only(Capture::Off));
    }

    #[test]
    fn a_rest_ends_when_streaming_is_quiet_its_time_a_bound() {
        let script = Script::parse(TEXT).unwrap();
        assert_eq!(script.settle, Settle::Events, "events unless asked");
        let only = |run| (run, Action::Nothing);
        // the wait: frames drawn from its start, then streaming quiet
        let run = Capture::Waiting { since: 1000, from: 100 };
        assert_eq!(run.step(&script, tick(1200, 105, 9)), only(run), "too few frames for streaming to have asked");
        assert_eq!(run.step(&script, tick(1200, 120, QUIET_LAUNCHES - 1)), only(run), "loads still in flight lately");
        let (next, action) = run.step(&script, tick(1300, 120, QUIET_LAUNCHES));
        assert_eq!(next, Capture::Settling { pose: 0, since: 1300, from: 120 });
        assert_eq!(action, Action::Waited { rest: Rest::Quiet, ms: 300, frames: 20 });
        // the first pose: settled, the adaptation reset, steady frames, the picture
        let (run, action) = next.step(&script, tick(1500, 130, 7));
        assert_eq!(run, Capture::Steadying { pose: 0, since: 1500, from: 130 });
        assert_eq!(action, Action::Rested { pose: 0, rest: Rest::Quiet, ms: 200, frames: 10 });
        assert_eq!(run.step(&script, tick(1600, 130 + STEADY_FRAMES - 1, 9)), only(run));
        assert_eq!(run.step(&script, tick(1700, 130 + STEADY_FRAMES, 0)), only(Capture::Asked { pose: 0 }));
        assert_eq!(run.step(&script, tick(1500 + STEADY_MS, 131, 0)), only(Capture::Asked { pose: 0 }), "no frames drawn");
        // streaming busy: its settle time (6000) is the bound
        let busy = Capture::Settling { pose: 0, since: 2000, from: 0 };
        assert_eq!(busy.step(&script, tick(7999, 400, 0)), only(busy));
        assert_eq!(busy.step(&script, tick(8000, 400, 0)).1, Action::Rested { pose: 0, rest: Rest::Bound, ms: 6000, frames: 400 });
        // a wait over its time: the bound too
        assert_eq!(Capture::Waiting { since: 0, from: 0 }.step(&script, tick(15000, 3, 0)).1,
                   Action::Waited { rest: Rest::Bound, ms: 15000, frames: 3 });
    }

    #[test]
    fn a_script_without_a_wait_settles_at_once_and_says_nothing_of_it() {
        let script = Script::parse(b"folder x\npose a 0 0 0 1 0 0 60 0.1 100 4000\n").unwrap();
        let run = Capture::Waiting { since: 10, from: 3 };
        assert_eq!(run.step(&script, tick(10, 3, 0)), (Capture::Settling { pose: 0, since: 10, from: 3 }, Action::Nothing));
    }

    #[test]
    fn with_a_next_script_the_game_stays_and_looks_for_it() {
        let script = Script::parse(b"folder x\npose a 0 0 0 1 0 0 60 0.1 100 0\npose b 1 0 0 1 0 0 60 0.1 100 0\nnext 1000 y\n").unwrap();
        let tick = |now| tick(now, 0, 0);
        let mut run = Capture::Asked { pose: 1 }.step(&script, Event::Saved { now: 500 }).0;
        assert_eq!(run, Capture::Listening { since: 500, looked: 500 });
        assert_eq!(run.pose(&script), Some((1, 0)), "the camera stays at the last pose");
        assert_eq!(run.step(&script, tick(599)), (run, Action::Nothing));
        run = run.step(&script, tick(600)).0;
        assert_eq!(run, Capture::Listening { since: 500, looked: 600 });
        assert_eq!(run.step(&script, tick(650)).1, Action::Nothing, "a look every LOOK_MS");
        assert_eq!(run.step(&script, tick(700)), (Capture::Listening { since: 500, looked: 700 }, Action::Look));
        assert_eq!(run.step(&script, tick(1500)), (Capture::Over { code: 0 }, Action::Idle), "its idle time over");
        assert_eq!(run.step(&script, Event::Saved { now: 2 }).0, run, "nothing asked");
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
