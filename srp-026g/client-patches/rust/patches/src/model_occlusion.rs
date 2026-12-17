//! Patch 392: the hi-Z occlusion leaves a world surface out only on an answer of its own, from a
//! test of a view it was in, and only while the camera's step from that view's camera is one the
//! answer holds for (renderer-026g.md 5.7; the owner, live revision 97, on level_05's tunnel: walls
//! and trees missing for a frame or two as he turns round a corner; live revision 100, School of
//! 0.21d: the things lying in a corridor missing for frames as he steps out past its corner).
//!
//! Each surface of the camera's list keeps the hi-Z's last answer (+61h), and the frame's filter
//! leaves out those answered occluded. A pass is a frame whose results came in, every frame or
//! every few when the GPU is behind. At a pass each surface stores the answer at the index it
//! took in the last pass, then takes its place in this frame's list as its index; the query sent
//! then tests the depth of the frame before. Stock, render_model_bounds tests it with the camera
//! of the last pass (the matrices it kept at its last call): another view than the depth's when
//! the passes are frames apart. Here that camera is made the frame's every frame
//! (`keep_depth_camera`), so a pass tests the depth with the camera it was drawn with. A surface
//! that comes into view:
//! - keeps the answer it had when last in view, from another place perhaps, until the next pass;
//! - reads at that pass the answer at its old index: another surface's;
//! - is tested in that pass against the view before, where it was not (off that screen), and
//!   reads that at the next.
//!
//! Each step can leave it out for a frame. Here the places of the last pass are kept, each with
//! what its query tests. A surface keeps its place only while it stays in the list (checked
//! every frame); one in the list without a place came into view and is drawn. At a pass a
//! surface whose place is not its own one, tested in view, reads no answer and is stored
//! visible, as a surface never queried.
//!
//! An answer of its own is about the camera its depth was drawn with, and is used from the pass
//! that reads it to the next: three or four frames after that camera in play, when passes come
//! every second frame. A turn changes nothing of what hides what; a step does: stepping out past a
//! corner uncovers what was behind it. The hi-Z test (hiz_fill_culling_results_buffer.ps) says of
//! a hidden bound how far the camera may step with it still hidden, for each quadrant of the view
//! its occluders may come from (`Tolerance`). Each frame (and at a pass, for what it stores) the
//! camera's step from the answer's camera, in that camera's view, says from which side the
//! occluders over the surface come and how far they go (`holds`): the surface is left out only
//! while its answer holds for that. An answer is also about the bound its query tested: each place
//! keeps what that bound was made of (`BoundKey`), and a surface whose bound has changed since (a
//! body that moved or turned) is drawn, the frame it changes. First-person surfaces keep patch
//! 213's rule, lights and probes patch 190's.
//!
//! The camera's step rule is the Graphics tab's "Occlusion culling": Accurate (the default) keeps
//! it; Fast drops it, a hidden answer of its own holding whatever the step (`holds_at`).

#![forbid(unsafe_code)]

use crate::hud_options::Occlusion;
use crate::vostok::clock;
use crate::vostok::log::{line, Piece, Piece::*};
use crate::vostok::memory_profile::environment;
use crate::vostok::occlusion::{
    self, BoundKey, CameraList, CameraSurfaces, Level, ModelsPass, QueryAnswer, QueryIndex, QueryResults, Side, Store,
    SurfaceId, Tolerance, View,
};
use crate::vostok::{Context, Flow, Lock, ModelOcclusionOnModelsPassExit, NoExit, Thread};

/// The camera's list holds 4096 surfaces (scene_view's constructor, 0x15DF7B..0x15DF92: 4000h
/// bytes of pointers), so a pass gives at most 4096 places.
const PLACES: usize = 4096;
const WORDS: usize = PLACES / 64;

/// The camera's list as the rule reads it: a surface's id, index and bound, and the two things the
/// rule may do to it.
trait Listing {
    fn len(&self) -> usize;
    fn id(&self, at: usize) -> SurfaceId;
    fn query_index(&self, at: usize) -> Option<QueryIndex>;
    /// Its bound sphere, world: centre, radius.
    fn sphere(&self, at: usize) -> [f32; 4];
    /// What its hi-Z bound is made of now (none: unknown).
    fn bound(&self, at: usize) -> Option<BoundKey>;
    /// The next pass reads no answer for it (stored visible).
    fn forget_answer(&self, at: usize);
    /// Drawn this frame.
    fn show(&self, at: usize);
}

impl Listing for CameraSurfaces<'_> {
    fn len(&self) -> usize {
        self.count()
    }

    fn id(&self, at: usize) -> SurfaceId {
        self.at(at).id()
    }

    fn query_index(&self, at: usize) -> Option<QueryIndex> {
        self.at(at).query_index()
    }

    fn sphere(&self, at: usize) -> [f32; 4] {
        self.at(at).sphere()
    }

    fn bound(&self, at: usize) -> Option<BoundKey> {
        self.at(at).bound()
    }

    fn forget_answer(&self, at: usize) {
        self.at(at).forget_answer();
    }

    fn show(&self, at: usize) {
        self.at(at).show();
    }
}

/// The last query's results as the pass about to read them holds them.
trait Results {
    fn get(&self, index: QueryIndex) -> Option<QueryAnswer>;
    /// What the pass stores for the bound at `index`.
    fn set(&self, index: QueryIndex, store: Store);
    /// The bounds from `first` on, the other kinds', answered as the shipped test would.
    fn others_as_shipped(&self, first: QueryIndex);
}

impl Results for QueryResults<'_> {
    fn get(&self, index: QueryIndex) -> Option<QueryAnswer> {
        QueryResults::get(self, index)
    }

    fn set(&self, index: QueryIndex, store: Store) {
        QueryResults::set(self, index, store);
    }

    fn others_as_shipped(&self, first: QueryIndex) {
        QueryResults::others_as_shipped(self, first);
    }
}

/// A set of places, or of the list's positions.
#[derive(Clone, Copy)]
struct Places([u64; WORDS]);

impl Places {
    const NONE: Places = Places([0; WORDS]);

    fn has(&self, place: usize) -> bool {
        self.0[place / 64] & 1 << (place % 64) != 0
    }

    fn add(&mut self, place: usize) {
        self.0[place / 64] |= 1 << (place % 64);
    }
}

/// What a place's query tests: the depth of the frame before the pass, with that frame's camera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tested {
    /// A view its surface was in: it held a place at that pass, so it has been in the list since
    /// the pass before.
    InView,
    /// A view its surface was not in, or not for certain: it came into view at that pass.
    OutOfView,
}

/// A place of the last pass whose surface has stayed in view since.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    surface: SurfaceId,
    tested: Tested,
    /// The bound its query tests (what it was made of at that pass).
    bound: Option<BoundKey>,
    /// The answer of its own the pass read, hidden, about the same bound: what steps it holds for.
    hidden: Option<Tolerance>,
}

/// The cameras the answers are about.
#[derive(Clone, Copy)]
struct Cameras {
    /// The frame before's: the depth the next pass's query tests, drawn with it.
    previous: Option<View>,
    /// The query in flight's.
    sent: Option<View>,
    /// The answers in use's: the query the last pass read.
    answered: Option<View>,
}

impl Cameras {
    const NONE: Cameras = Cameras { previous: None, sent: None, answered: None };

    /// A pass: it reads the query in flight and sends one of the frame before's depth.
    fn pass(&mut self) {
        self.answered = self.sent;
        self.sent = self.previous;
    }
}

/// The camera's step from the answers' camera to this frame's, in the answers' camera's view
/// (`extra` metres added to the right: a diagnostic's), with that view; none while either is
/// unknown.
fn step(cameras: &Cameras, view: Option<View>, extra: f32) -> Option<(View, [f32; 3])> {
    let answered = cameras.answered?;
    let [x, y, z] = view?.eye();
    let [ex, ey, ez] = answered.eye();
    let [dx, dy, dz] = answered.direction([x - ex, y - ey, z - ez]);
    Some((answered, [dx + extra, dy, dz]))
}

/// Which sides of an axis the occluders over a bound come from in a step: none (the step moves
/// nothing across it on this axis), one, or both (it moves them both ways over the bound).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sides {
    Free,
    One(Side),
    Both,
}

/// On one axis (view x or y), with `lateral` the step's minus that axis and `ahead` its z: an
/// occluder at depth zo moves across a bound's point at screen tan s by (lateral + s ahead)
/// (1/(zo - ahead) - 1/(zs - ahead)), the bracket positive, so toward the positive side when that
/// is positive, coming from the negative side. `centre` and `depth` are the bound's on that axis
/// and ahead, `radius` its: its points' tans lie between the two planes through the eye that touch
/// it.
fn sides(lateral: f32, ahead: f32, centre: f32, depth: f32, radius: f32) -> Sides {
    if lateral == 0.0 && ahead == 0.0 {
        return Sides::Free;
    }
    let below = depth * depth - radius * radius;
    let root = centre * centre + below;
    if below <= 0.0 || root <= 0.0 {
        return Sides::Both;
    }
    let spread = radius * core::f32::math::sqrt(root);
    let ends = [(centre * depth - spread) / below, (centre * depth + spread) / below].map(|s| lateral + s * ahead);
    let from = |moved: f32| {
        if moved > 0.0 {
            Some(Side::Negative)
        } else if moved < 0.0 {
            Some(Side::Positive)
        } else {
            None
        }
    };
    match (from(ends[0]), from(ends[1])) {
        (None, None) => Sides::Free,
        (Some(side), None) | (None, Some(side)) => Sides::One(side),
        (Some(a), Some(b)) if a == b => Sides::One(a),
        _ => Sides::Both,
    }
}

/// The quadrant sides an axis allows: each choice a set of sides every one of which must hold.
fn choices(sides: Sides) -> &'static [&'static [Side]] {
    match sides {
        Sides::Free => &[&[Side::Negative], &[Side::Positive]],
        Sides::One(Side::Negative) => &[&[Side::Negative]],
        Sides::One(Side::Positive) => &[&[Side::Positive]],
        Sides::Both => &[&[Side::Negative, Side::Positive]],
    }
}

/// Whether a hidden answer still holds after the camera's `step` (the answer's camera's view
/// space) for a bound at `centre` (that view's space) of `radius`: the quadrant its occluders come
/// from, or the worst of those they may (the best where a side is free), holds that far a step on
/// each axis that moves (the shader grows both axes of a quadrant by its level).
fn holds(tolerance: Tolerance, step: [f32; 3], centre: [f32; 3], radius: f32) -> bool {
    let [dx, dy, dz] = step;
    if dx == 0.0 && dy == 0.0 && dz == 0.0 {
        return true;
    }
    let x = sides(-dx, dz, centre[0], centre[2], radius);
    let y = sides(-dy, dz, centre[1], centre[2], radius);
    let length = |lateral: f32| core::f32::math::sqrt(lateral * lateral + dz * dz);
    let travel = [(x, dx), (y, dy)].iter().filter(|(sides, _)| *sides != Sides::Free).fold(0.0f32, |m, &(_, d)| m.max(length(d)));
    let mut best: Option<Level> = None;
    for xs in choices(x) {
        for ys in choices(y) {
            let worst = xs.iter().flat_map(|&a| ys.iter().map(move |&b| tolerance.level(a, b))).min().flatten();
            best = best.max(worst);
        }
    }
    best.is_some_and(|level| travel <= level.metres())
}

/// Whether the surface at `at`, hidden with `tolerance` for the bound `tested`, stays hidden at
/// this frame's step: its bound is still the one tested (a thing that moved, turned or changed
/// since is not what the answer is about) and the answer holds for the camera's step.
fn still_hidden(list: &impl Listing, at: usize, tested: Option<BoundKey>, tolerance: Tolerance, step: Option<(View, [f32; 3])>,
    occlusion: Occlusion) -> bool {
    tested.is_some() && list.bound(at) == tested && holds_at(list, at, tolerance, step, occlusion)
}

/// Whether a hidden answer about the surface at `at`'s bound holds for this frame's step: always
/// for no step (no need to read where the bound is). With the Graphics tab's Accurate occlusion
/// culling; with Fast, whatever the step.
fn holds_at(list: &impl Listing, at: usize, tolerance: Tolerance, step: Option<(View, [f32; 3])>, occlusion: Occlusion) -> bool {
    match occlusion {
        Occlusion::Accurate => step.is_some_and(|(view, step)| {
            step == [0.0; 3] || {
                let [x, y, z, radius] = list.sphere(at);
                holds(tolerance, step, view.point([x, y, z]), radius)
            }
        }),
        Occlusion::Fast => true,
    }
}

/// The last pass's places.
struct Kept {
    /// Each place, none once its surface left the list.
    places: [Option<Place>; PLACES],
    /// How many places the last pass gave.
    len: usize,
    cameras: Cameras,
}

impl Kept {
    const NONE: Kept = Kept { places: [None; PLACES], len: 0, cameras: Cameras::NONE };

    /// The place the surface at `at` holds: the index it took in the last pass, while it has
    /// stayed in view since.
    fn place_of(&self, list: &impl Listing, at: usize) -> Option<(usize, Place)> {
        let QueryIndex(index) = list.query_index(at)?;
        let index = index as usize;
        let place = self.places[..self.len].get(index).copied().flatten()?;
        (place.surface == list.id(at)).then_some((index, place))
    }

    /// Every frame, once the list is made (and a pass's answers stored): a place whose surface
    /// is not in the list goes; a surface is drawn unless it has a place whose hidden answer
    /// holds for the camera's step from the answer's. `view` is the frame's, which the next
    /// pass's query tests.
    fn frame(&mut self, list: &impl Listing, view: Option<View>, extra: f32, occlusion: Occlusion) {
        let step = step(&self.cameras, view, extra);
        let mut seen = Places::NONE;
        for at in 0..list.len() {
            let place = self.place_of(list, at);
            if let Some((index, _)) = place {
                seen.add(index);
            }
            let hidden = place.and_then(|(_, place)| Some((place.bound, place.hidden?)));
            if !hidden.is_some_and(|(tested, tolerance)| still_hidden(list, at, tested, tolerance, step, occlusion)) {
                list.show(at);
            }
        }
        for index in 0..self.len {
            if !seen.has(index) {
                self.places[index] = None;
            }
        }
        self.cameras.previous = view;
    }

    /// A pass, before it reads its answers: a surface reads its own only from its place, tested
    /// in view, and is stored occluded only while its hidden answer holds for the camera's step.
    /// Then the places of this pass: each surface's index is its position in the list, and its
    /// query tests the frame before's view, which a surface with a place was in.
    fn pass(&mut self, list: &impl Listing, results: &impl Results, view: Option<View>, extra: f32, occlusion: Occlusion) -> Tally {
        assert!(list.len() <= PLACES, "the camera's list holds at most 4096 surfaces");
        // The last query's models were its first `len` bounds (one a place); the rest are the
        // other kinds', whose readers keep the shipped test's answer.
        results.others_as_shipped(QueryIndex(self.len as u32));
        self.cameras.pass();
        let step = step(&self.cameras, view, extra);
        let mut tally = Tally::NONE;
        let mut had_place = Places::NONE;
        // Each surface's bound now, read once: what its answer is compared with, and what the
        // query sent now tests.
        let mut bounds = [None::<BoundKey>; PLACES];
        let mut hidden = [None::<Tolerance>; PLACES];
        for (at, (hidden, bound)) in hidden.iter_mut().zip(bounds.iter_mut()).enumerate().take(list.len()) {
            let place = self.place_of(list, at);
            *bound = list.bound(at);
            let own = place.filter(|(_, place)| place.tested == Tested::InView).map(|(index, place)| (QueryIndex(index as u32), place.bound));
            match own.and_then(|(index, tested)| Some((index, tested, results.get(index)?))) {
                Some((index, tested, QueryAnswer::Hidden(tolerance))) => {
                    // Kept for the frames to the next pass only about the bound the query tested,
                    // which is this one's then.
                    *hidden = (tested.is_some() && tested == *bound).then_some(tolerance);
                    let holds = hidden.is_some() && holds_at(list, at, tolerance, step, occlusion);
                    tally.hidden += 1;
                    tally.held += u32::from(holds);
                    results.set(index, if holds { Store::Occluded } else { Store::Visible });
                }
                Some((index, _, QueryAnswer::Visible)) => {
                    tally.visible += 1;
                    results.set(index, Store::Visible);
                }
                None => list.forget_answer(at),
            }
            if place.is_some() {
                had_place.add(at);
            }
        }
        self.len = list.len();
        for (at, (hidden, bound)) in hidden.into_iter().zip(bounds).enumerate().take(self.len) {
            let tested = if had_place.has(at) { Tested::InView } else { Tested::OutOfView };
            self.places[at] = Some(Place { surface: list.id(at), tested, bound, hidden });
        }
        tally
    }
}

static KEPT: Lock<Kept> = Lock::new(Kept::NONE);

/// A pass's own answers: visible, hidden, and hidden still at the pass's step.
#[derive(Clone, Copy)]
struct Tally {
    visible: u32,
    hidden: u32,
    held: u32,
}

impl Tally {
    const NONE: Tally = Tally { visible: 0, hidden: 0, held: 0 };
}

/// The diagnostics' switches, read once from `SKHID_HIZ` (comma-separated; renderer-026g.md 5.7):
/// `log` a line a frame in the run's log (the list, what it leaves out, the step, the frame's
/// time; a pass's answers); `pass2` a pass only every second frame whose results came in, as a
/// game whose GPU is behind (a capture's frames are each a pass); `off` the hi-Z occlusion off
/// (the control); `travelNNN` NNN mm added to every step, to the right: a strafe's cost at a still
/// camera.
#[derive(Clone, Copy)]
enum Diagnostics {
    Unread,
    Read(Switches),
}

#[derive(Clone, Copy)]
struct Switches {
    log: bool,
    every_second_pass: bool,
    off: bool,
    extra_mm: u32,
}

/// The diagnostics' running state.
struct Diag {
    switches: Diagnostics,
    frame: u32,
    results: u32,
    passed: Option<Tally>,
    last_counter: u64,
}

static DIAG: Lock<Diag> =
    Lock::new(Diag { switches: Diagnostics::Unread, frame: 0, results: 0, passed: None, last_counter: 0 });

const VARIABLE: &[u8] = b"SKHID_HIZ\0";

fn parse(value: Option<&[u8]>) -> Switches {
    let mut switches = Switches { log: false, every_second_pass: false, off: false, extra_mm: 0 };
    for word in value.unwrap_or_default().split(|&byte| byte == b',') {
        match word {
            b"log" => switches.log = true,
            b"pass2" => switches.every_second_pass = true,
            b"off" => switches.off = true,
            _ => {
                if let Some(mm) = word.strip_prefix(b"travel").and_then(number) {
                    switches.extra_mm = mm;
                }
            }
        }
    }
    switches
}

fn number(digits: &[u8]) -> Option<u32> {
    (!digits.is_empty() && digits.len() <= 6 && digits.iter().all(u8::is_ascii_digit))
        .then(|| digits.iter().fold(0, |n, &d| n * 10 + u32::from(d - b'0')))
}

fn switches(thread: &Thread, diag: &mut Diag) -> Switches {
    match diag.switches {
        Diagnostics::Read(switches) => switches,
        Diagnostics::Unread => {
            let mut room = [0u8; 64];
            let switches = parse(environment(thread, VARIABLE, &mut room));
            if switches.log || switches.every_second_pass || switches.off || switches.extra_mm > 0 {
                line(&[Text("hi-Z diagnostics (SKHID_HIZ): log "), Dec(switches.log.into()), Text(" pass2 "),
                    Dec(switches.every_second_pass.into()), Text(" off "), Dec(switches.off.into()), Text(" travel mm "),
                    Dec(switches.extra_mm)]);
            }
            diag.switches = Diagnostics::Read(switches);
            switches
        }
    }
}

/// `hiz.models_pass`: occlusion_culling about to read this frame's answers.
pub fn on_models_pass(ctx: &mut Context<'_>) -> Flow<ModelOcclusionOnModelsPassExit> {
    let thread = ctx.thread();
    let (switches, results) = DIAG.with(thread, |diag| {
        diag.results += 1;
        (switches(thread, diag), diag.results)
    });
    if switches.every_second_pass && results % 2 == 1 {
        return Flow::Exit(ModelOcclusionOnModelsPassExit::Skip);
    }
    if let Some(pass) = ModelsPass::at(ctx) {
        let extra = switches.extra_mm as f32 / 1000.0;
        let occlusion = Occlusion::saved(thread);
        let tally = KEPT.with(thread, |kept| kept.pass(&pass.surfaces, &pass.results, pass.view, extra, occlusion));
        DIAG.with(thread, |diag| diag.passed = Some(tally));
    }
    Flow::Continue
}

/// `hiz.camera_list`: every frame, the list made, before the seen loop and the filter; and the
/// hi-Z test's camera made this frame's, the one the next pass's depth is drawn with.
pub fn on_camera_list(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let switches = DIAG.with(thread, |diag| switches(thread, diag));
    if switches.off {
        occlusion::turn_off(ctx);
    }
    if let Some(frame) = CameraList::at(ctx) {
        let extra = switches.extra_mm as f32 / 1000.0;
        let occlusion = Occlusion::saved(thread);
        let step = KEPT.with(thread, |kept| {
            let step = step(&kept.cameras, frame.view, extra);
            kept.frame(&frame.surfaces, frame.view, extra, occlusion);
            step
        });
        if switches.log {
            log_frame(thread, &frame.surfaces, step.map(|(_, step)| step));
        }
    }
    occlusion::keep_depth_camera(ctx);
    Flow::Continue
}

fn log_frame(thread: &Thread, list: &CameraSurfaces<'_>, step: Option<[f32; 3]>) {
    let left_out = (0..list.count()).filter(|&at| list.at(at).left_out()).count() as u32;
    let now = clock::counter(thread);
    let frequency = clock::frequency(thread).max(1);
    DIAG.with(thread, |diag| {
        diag.frame += 1;
        let us = if diag.last_counter == 0 { 0 } else { (u128::from(now - diag.last_counter) * 1000 * 1000 / u128::from(frequency)) as u32 };
        diag.last_counter = now;
        let travel_mm = step.map_or(u32::MAX, |[x, y, z]| (core::f32::math::sqrt(x * x + y * y + z * z) * 1000.0) as u32);
        let (pass, tally) = match diag.passed.take() {
            Some(tally) => (" pass visible ", tally),
            None => ("", Tally::NONE),
        };
        let pieces: [Piece<'_>; 16] = [Text("hiz: frame "), Dec(diag.frame), Text(" us "), Dec(us), Text(" list "),
            Dec(list.count() as u32), Text(" out "), Dec(left_out), Text(" travel_mm "), Dec(travel_mm), Text(pass),
            Dec(tally.visible), Text(" hidden "), Dec(tally.hidden), Text(" held "), Dec(tally.held)];
        line(if pass.is_empty() { &pieces[..10] } else { &pieces });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    /// A camera list and its surfaces' fields: index (+40h, None as -1), stored answer (+61h) and
    /// bound (10 m ahead); the last query's results by index.
    struct Fake {
        list: Vec<u32>,
        index: RefCell<HashMap<u32, Option<u32>>>,
        occluded: RefCell<HashMap<u32, bool>>,
        results: RefCell<HashMap<u32, QueryAnswer>>,
        stored: RefCell<HashMap<u32, Store>>,
        /// Each surface's bound now (1 unless moved).
        bounds: HashMap<u32, u64>,
    }

    impl Fake {
        fn new() -> Fake {
            Fake {
                list: Vec::new(),
                index: RefCell::default(),
                occluded: RefCell::default(),
                results: RefCell::default(),
                stored: RefCell::default(),
                bounds: HashMap::new(),
            }
        }

        /// The surface's bound is another now (it moved, turned or changed its box).
        fn move_bound(&mut self, id: u32, key: u64) {
            self.bounds.insert(id, key);
        }

        /// The frame's list (surfaces by id).
        fn view(&mut self, ids: &[u32]) {
            self.list = ids.to_vec();
        }

        /// The GPU's answers to the query the native pass sends: by each surface's place.
        fn answer(&self, answers: &dyn Fn(u32) -> QueryAnswer) {
            let mut results = self.results.borrow_mut();
            results.clear();
            for (place, &id) in self.list.iter().enumerate() {
                results.insert(place as u32, answers(id));
            }
        }

        /// The native pass after the hook: each surface stores the result at its index (none:
        /// visible; a store of ours, else only a byte 0, hidden everywhere far, occluded), then
        /// takes its place as its index.
        fn native_pass(&self) {
            for (place, &id) in self.list.iter().enumerate() {
                let index = self.index.borrow().get(&id).copied().flatten();
                let occluded = index.is_some_and(|index| match self.stored.borrow().get(&index) {
                    Some(store) => *store == Store::Occluded,
                    None => self.results.borrow().get(&index) == Some(&QueryAnswer::Hidden(robust())),
                });
                self.occluded.borrow_mut().insert(id, occluded);
                self.index.borrow_mut().insert(id, Some(place as u32));
            }
            self.stored.borrow_mut().clear();
        }

        fn drawn(&self, id: u32) -> bool {
            !self.occluded.borrow().get(&id).copied().unwrap_or(false)
        }
    }

    impl Listing for Fake {
        fn len(&self) -> usize {
            self.list.len()
        }
        fn id(&self, at: usize) -> SurfaceId {
            SurfaceId::test(self.list[at])
        }
        fn query_index(&self, at: usize) -> Option<QueryIndex> {
            self.index.borrow().get(&self.list[at]).copied().flatten().map(QueryIndex)
        }
        fn sphere(&self, _: usize) -> [f32; 4] {
            [0.0, 0.0, 10.0, 0.5]
        }
        fn bound(&self, at: usize) -> Option<BoundKey> {
            Some(BoundKey::test(self.bounds.get(&self.list[at]).copied().unwrap_or(1)))
        }
        fn forget_answer(&self, at: usize) {
            self.index.borrow_mut().insert(self.list[at], None);
        }
        fn show(&self, at: usize) {
            self.occluded.borrow_mut().insert(self.list[at], false);
        }
    }

    impl Results for Fake {
        fn get(&self, QueryIndex(index): QueryIndex) -> Option<QueryAnswer> {
            self.results.borrow().get(&index).copied()
        }
        fn set(&self, QueryIndex(index): QueryIndex, store: Store) {
            self.stored.borrow_mut().insert(index, store);
        }
        fn others_as_shipped(&self, _: QueryIndex) {}
    }

    const AXES: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    /// A camera at x (the world's axes its view's).
    fn at_x(x: f32) -> View {
        View::test([x, 0.0, 0.0], AXES)
    }

    fn robust() -> Tolerance {
        Tolerance::test([Some(Level::Far); 4])
    }

    /// Hidden for a step of up to 75 mm with the occluders coming from +x (either y), else for none.
    fn from_right_near() -> Tolerance {
        Tolerance::test([None, Some(Level::Near), None, Some(Level::Near)])
    }

    /// One frame with results with the camera at `view`: the hook, the native pass, the GPU's
    /// answers to the query sent, the frame hook.
    fn frame_with_pass(kept: &mut Kept, fake: &Fake, view: View, answers: &dyn Fn(u32) -> QueryAnswer) {
        frame_with_pass_as(kept, fake, view, answers, Occlusion::Accurate);
    }

    fn frame_with_pass_as(kept: &mut Kept, fake: &Fake, view: View, answers: &dyn Fn(u32) -> QueryAnswer, occlusion: Occlusion) {
        kept.pass(fake, fake, Some(view), 0.0, occlusion);
        fake.native_pass();
        fake.answer(answers);
        kept.frame(fake, Some(view), 0.0, occlusion);
    }

    fn hidden(tolerance: Tolerance) -> impl Fn(u32) -> QueryAnswer {
        move |_| QueryAnswer::Hidden(tolerance)
    }

    fn visible(_: u32) -> QueryAnswer {
        QueryAnswer::Visible
    }

    #[test]
    fn a_surface_in_view_takes_its_answer_from_the_third_pass() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        fake.view(&[0x10, 0x20]);
        frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(robust()));
        assert!(fake.drawn(0x10) && fake.drawn(0x20));
        // Its first query tested the view before, where it was not.
        frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(robust()));
        assert!(fake.drawn(0x10) && fake.drawn(0x20));
        frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(robust()));
        assert!(!fake.drawn(0x10) && !fake.drawn(0x20));
    }

    #[test]
    fn a_strafe_holds_only_where_its_occluders_come_from_and_as_far() {
        // A bound straight ahead: a step to the right (+x) moves the occluders left across it, so
        // they come from its right; a step to the left brings them from its left.
        let centre = [0.0, 0.0, 10.0];
        assert!(holds(from_right_near(), [0.05, 0.0, 0.0], centre, 0.5));
        assert!(!holds(from_right_near(), [0.1, 0.0, 0.0], centre, 0.5));
        assert!(!holds(from_right_near(), [-0.05, 0.0, 0.0], centre, 0.5));
        // A level step moves nothing across it in y: either quadrant on that side holds.
        assert!(holds(Tolerance::test([None, None, None, Some(Level::Near)]), [0.05, 0.0, 0.0], centre, 0.5));
        // No step: hidden from that very camera, whatever it holds for.
        assert!(holds(Tolerance::test([None, None, None, Some(Level::Near)]), [0.0; 3], centre, 0.5));
    }

    #[test]
    fn a_bound_hidden_for_the_camera_alone_is_left_out_standing_still_only() {
        let alone = Tolerance::test([None; 4]);
        assert!(holds(alone, [0.0; 3], [0.0, 0.0, 10.0], 0.5));
        assert!(!holds(alone, [0.001, 0.0, 0.0], [0.0, 0.0, 10.0], 0.5));
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        fake.view(&[0x10]);
        for _ in 0..3 {
            frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(alone));
        }
        assert!(!fake.drawn(0x10));
    }

    #[test]
    fn a_step_ahead_brings_the_occluders_from_the_middle_of_the_screen() {
        // A bound right of the middle: walking ahead its occluders move outward, right across it,
        // so they come from its left (toward the middle).
        let from_left = Tolerance::test([Some(Level::Mid), None, Some(Level::Mid), None]);
        assert!(holds(from_left, [0.0, 0.0, 0.12], [5.0, 0.0, 10.0], 0.5));
        assert!(!holds(from_right_near(), [0.0, 0.0, 0.12], [5.0, 0.0, 10.0], 0.5));
        // A bound across the middle: from both sides, the worse of the two.
        assert!(!holds(from_left, [0.0, 0.0, 0.12], [0.0, 0.0, 10.0], 0.5));
        assert!(holds(Tolerance::test([Some(Level::Mid); 4]), [0.0, 0.0, 0.12], [0.0, 0.0, 10.0], 0.5));
    }

    #[test]
    fn a_hidden_answer_is_left_out_only_while_its_step_holds() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        fake.view(&[0x10]);
        for _ in 0..3 {
            frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(from_right_near()));
        }
        assert!(!fake.drawn(0x10));
        // 50 mm to the right of the answer's camera: the occluders come from the right, within 75.
        kept.frame(&fake, Some(at_x(0.05)), 0.0, Occlusion::Accurate);
        assert!(!fake.drawn(0x10));
        // 100 mm: past it, drawn, and still at the next pass, whose answer is of a camera as far.
        kept.frame(&fake, Some(at_x(0.1)), 0.0, Occlusion::Accurate);
        assert!(fake.drawn(0x10));
        kept.pass(&fake, &fake, Some(at_x(0.12)), 0.0, Occlusion::Accurate);
        fake.native_pass();
        assert!(fake.drawn(0x10));
    }

    #[test]
    fn fast_holds_a_hidden_answer_whatever_the_step_but_not_one_about_a_thing_that_moved() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        fake.view(&[0x10, 0x20]);
        for _ in 0..3 {
            frame_with_pass_as(&mut kept, &fake, at_x(0.0), &hidden(from_right_near()), Occlusion::Fast);
        }
        assert!(!fake.drawn(0x10) && !fake.drawn(0x20));
        // 250 mm to the right, past what the answer holds for: left out still, and at the next pass.
        kept.frame(&fake, Some(at_x(0.25)), 0.0, Occlusion::Fast);
        kept.pass(&fake, &fake, Some(at_x(0.3)), 0.0, Occlusion::Fast);
        fake.native_pass();
        assert!(!fake.drawn(0x10) && !fake.drawn(0x20));
        // A thing that moved is drawn the frame it moves.
        fake.move_bound(0x20, 2);
        kept.frame(&fake, Some(at_x(0.3)), 0.0, Occlusion::Fast);
        assert!(fake.drawn(0x20) && !fake.drawn(0x10));
        // Accurate picked: the step past what it holds for draws it the next frame.
        kept.frame(&fake, Some(at_x(0.3)), 0.0, Occlusion::Accurate);
        assert!(fake.drawn(0x10));
    }

    #[test]
    fn a_thing_that_moved_since_its_test_is_drawn_the_frame_it_moves() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        fake.view(&[0x10, 0x20]);
        for _ in 0..3 {
            frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(robust()));
        }
        assert!(!fake.drawn(0x10) && !fake.drawn(0x20));
        // A frame without results, the camera still: the one that moved is drawn, the still one not.
        fake.move_bound(0x10, 2);
        kept.frame(&fake, Some(at_x(0.0)), 0.0, Occlusion::Accurate);
        assert!(fake.drawn(0x10) && !fake.drawn(0x20));
        // The next pass reads an answer about the old bound: drawn still; the still one left out.
        frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(robust()));
        assert!(fake.drawn(0x10) && !fake.drawn(0x20));
        // Standing still again: its next answers are about the bound it has, left out as before.
        frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(robust()));
        assert!(!fake.drawn(0x10));
    }

    #[test]
    fn a_thing_that_keeps_moving_behind_a_wall_is_always_drawn() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        fake.view(&[0x10]);
        for frame in 0..8u64 {
            fake.move_bound(0x10, frame + 2);
            if frame % 2 == 0 {
                frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(robust()));
            } else {
                kept.frame(&fake, Some(at_x(0.0)), 0.0, Occlusion::Accurate);
            }
            assert!(fake.drawn(0x10));
        }
    }

    #[test]
    fn an_answer_of_an_unknown_camera_is_drawn() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        fake.view(&[0x10]);
        for _ in 0..3 {
            kept.pass(&fake, &fake, None, 0.0, Occlusion::Accurate);
            fake.native_pass();
            fake.answer(&hidden(robust()));
            kept.frame(&fake, None, 0.0, Occlusion::Accurate);
        }
        assert!(fake.drawn(0x10));
    }

    #[test]
    fn a_surface_back_in_view_is_drawn_on_its_old_answer_and_index() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        fake.view(&[0x10, 0x20]);
        for _ in 0..3 {
            frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(robust()));
        }
        assert!(!fake.drawn(0x10));
        // 0x10 out of view: 0x30 takes its index 0 in the next pass.
        fake.view(&[0x30, 0x20]);
        frame_with_pass(&mut kept, &fake, at_x(0.0), &visible);
        // Back: a frame without results keeps its old occluded answer, a pass its old index.
        fake.view(&[0x20, 0x30, 0x10]);
        kept.frame(&fake, Some(at_x(0.0)), 0.0, Occlusion::Accurate);
        assert!(fake.drawn(0x10));
        frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(robust()));
        assert!(fake.drawn(0x10));
        frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(robust()));
        assert!(fake.drawn(0x10));
        frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(robust()));
        assert!(!fake.drawn(0x10));
    }

    #[test]
    fn a_surface_out_of_view_between_passes_loses_its_place() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        fake.view(&[0x10, 0x20]);
        for _ in 0..3 {
            frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(robust()));
        }
        // Frames without results: 0x10 leaves and comes back.
        fake.view(&[0x20]);
        kept.frame(&fake, Some(at_x(0.0)), 0.0, Occlusion::Accurate);
        fake.view(&[0x10, 0x20]);
        kept.frame(&fake, Some(at_x(0.0)), 0.0, Occlusion::Accurate);
        assert!(fake.drawn(0x10));
        assert!(!fake.drawn(0x20));
        frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(robust()));
        assert!(fake.drawn(0x10) && !fake.drawn(0x20));
    }

    #[test]
    fn a_visible_answer_is_drawn() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        fake.view(&[0x10]);
        for _ in 0..3 {
            frame_with_pass(&mut kept, &fake, at_x(0.0), &visible);
        }
        assert!(fake.drawn(0x10));
    }

    #[test]
    fn a_full_list_has_a_place_for_each() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        let ids: Vec<u32> = (1..=PLACES as u32).map(|i| i * 16).collect();
        fake.view(&ids);
        for _ in 0..3 {
            frame_with_pass(&mut kept, &fake, at_x(0.0), &hidden(robust()));
        }
        assert!(!fake.drawn(ids[0]) && !fake.drawn(ids[PLACES - 1]));
    }

    #[test]
    #[should_panic(expected = "the camera's list holds at most 4096 surfaces")]
    fn a_longer_list_is_refused() {
        let mut kept = Kept::NONE;
        let mut fake = Fake::new();
        let ids: Vec<u32> = (1..=PLACES as u32 + 1).map(|i| i * 16).collect();
        fake.view(&ids);
        kept.pass(&fake, &fake, Some(at_x(0.0)), 0.0, Occlusion::Accurate);
    }

    #[test]
    fn the_switches_are_read_from_one_variable() {
        let switches = parse(Some(b"log,pass2,travel250"));
        assert!(switches.log && switches.every_second_pass && !switches.off);
        assert_eq!(switches.extra_mm, 250);
        let none = parse(None);
        assert!(!none.log && !none.every_second_pass && !none.off && none.extra_mm == 0);
    }
}
