//! The index against a direct scan of its objects.

use std::collections::BTreeMap;

use super::*;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

/// A box in a world `world` metres across; one in sixty is a box that is none.
fn random_box(rng: &mut Rng, world: f32) -> Corners {
    let centre = [0, 1, 2].map(|_| rng.range(-world, world));
    let half = [0, 1, 2].map(|_| rng.range(0.0, 6.0) * rng.unit());
    let mut corners = [centre[0] - half[0], centre[1] - half[1], centre[2] - half[2],
                       centre[0] + half[0], centre[1] + half[1], centre[2] + half[2]];
    match rng.below(60) {
        0 => corners[rng.below(6) as usize] = f32::NAN,
        1 => corners[rng.below(3) as usize] = f32::NEG_INFINITY,
        2 => corners[3 + rng.below(3) as usize] = f32::INFINITY,
        3 => corners.swap(0, 3),
        _ => {}
    }
    corners
}

/// Six planes around a place, from a slab that takes nearly everything to a
/// wedge that takes little; now and then one with a normal along no axis but one.
fn random_frustum(rng: &mut Rng, world: f32) -> Frustum {
    let centre = [0, 1, 2].map(|_| rng.range(-world, world));
    let reach = rng.range(1.0, 2.0 * world);
    Frustum::new(core::array::from_fn(|_| {
        let mut normal = [0, 1, 2].map(|_| rng.range(-1.0, 1.0));
        if rng.below(5) == 0 {
            let axis = rng.below(3) as usize;
            normal = core::array::from_fn(|k| if k == axis { normal[k] } else { 0.0 });
        }
        let d = -(normal[0] * centre[0] + normal[1] * centre[1] + normal[2] * centre[2]) + reach * rng.unit();
        Plane::facing(normal, d)
    }))
}

#[derive(Clone, Copy)]
struct Known {
    object: u32,
    corners: Corners,
    kinds: u32,
    moved: bool,
}

struct Model {
    index: Index<u32, HeapStore<u32>>,
    known: BTreeMap<Key, Known>,
    next: u32,
}

impl Model {
    fn new(policy: index::Policy) -> Model {
        Model { index: Index::new(HeapStore::new(GROUP_SLOTS)).with_policy(policy), known: BTreeMap::new(), next: 0 }
    }

    fn insert(&mut self, corners: Corners, kinds: u32, moved: bool) {
        let object = self.next;
        self.next += 1;
        let key = match self.index.insert(object, corners, kinds, moved) {
            Ok(key) => key,
            Err(Full) => {
                let room = self.index.room();
                self.index = self.index.grown(HeapStore::new(2 * room)).expect("twice the room holds them");
                self.index.insert(object, corners, kinds, moved).expect("there is room now")
            }
        };
        assert!(self.known.insert(key, Known { object, corners, kinds, moved }).is_none(), "a key in use was handed out");
    }

    fn some_key(&self, rng: &mut Rng) -> Option<Key> {
        let nth = rng.below(self.known.len().max(1) as u64) as usize;
        self.known.keys().nth(nth).copied()
    }

    fn order(&mut self) {
        let mut scratch = vec![Ordered::default(); self.index.len()];
        let room = self.index.room();
        self.index = self.index.ordered(&mut scratch, HeapStore::new(room)).expect("the same room holds them");
    }

    /// The query's objects in the index's order.
    fn found(&mut self, frustum: &Frustum, kinds: u32, selection: Selection) -> Vec<u32> {
        let mut found = Vec::new();
        let end = self.index.visit(frustum, kinds, selection, Cursor::START, |object| {
            found.push(object);
            true
        });
        assert_eq!(end, None);
        found
    }

    fn scanned(&self, frustum: &Frustum, kinds: u32, selection: Selection) -> Vec<u32> {
        self.known.values()
            .filter(|known| frustum.takes(&known.corners) && known.kinds & kinds != 0)
            .filter(|known| selection == Selection::All || known.moved)
            .map(|known| known.object)
            .collect()
    }

    fn check(&mut self, rng: &mut Rng, world: f32) {
        assert_eq!(self.index.len(), self.known.len());
        for (&key, known) in &self.known {
            let (object, corners, moved) = self.index.get(key).expect("a known key names its object");
            assert_eq!((object, moved), (known.object, known.moved));
            assert_eq!(corners.map(f32::to_bits), known.corners.map(f32::to_bits));
        }
        for _ in 0..6 {
            let frustum = random_frustum(rng, world);
            let kinds = if rng.below(4) == 0 { 1 << rng.below(3) } else { u32::MAX };
            for selection in [Selection::All, Selection::Moved] {
                let mut found = self.found(&frustum, kinds, selection);
                let mut scanned = self.scanned(&frustum, kinds, selection);
                found.sort_unstable();
                scanned.sort_unstable();
                assert_eq!(found, scanned, "{selection:?} of {} objects", self.known.len());
            }
        }
    }
}

const BOTH: index::Policy = index::Policy { apart: true, crossed_only: true, whole_groups: true };

fn churn(seed: u64, steps: u32, policy: index::Policy) {
    let mut rng = Rng(seed);
    let world = 60.0;
    let mut model = Model::new(policy);
    for step in 0..steps {
        match rng.below(100) {
            0..50 => {
                let kinds = if rng.below(8) == 0 { 0 } else { 1 << rng.below(3) };
                model.insert(random_box(&mut rng, world), kinds, rng.below(20) == 0);
            }
            50..80 => {
                if let Some(key) = model.some_key(&mut rng) {
                    let (corners, moved) = (random_box(&mut rng, world), rng.below(4) != 0);
                    let known = model.known.get_mut(&key).expect("a key of the model");
                    (known.corners, known.moved) = (corners, moved);
                    assert!(model.index.update(key, corners, known.kinds, moved));
                }
            }
            80..92 => {
                if let Some(key) = model.some_key(&mut rng) {
                    let known = model.known.remove(&key).expect("a key of the model");
                    assert_eq!(model.index.remove(key), Some(known.object));
                    assert_eq!(model.index.get(key), None);
                    assert!(!model.index.update(key, known.corners, known.kinds, true));
                }
            }
            92..97 => {
                let mut cleared = Vec::new();
                model.index.clear_moved(|object| cleared.push(object));
                let mut marked: Vec<u32> = model.known.values().filter(|known| known.moved).map(|known| known.object).collect();
                cleared.sort_unstable();
                marked.sort_unstable();
                assert_eq!(cleared, marked);
                for known in model.known.values_mut() {
                    known.moved = false;
                }
            }
            _ => model.order(),
        }
        if model.index.wants_order() {
            model.order();
        }
        if step % 16 == 0 {
            model.check(&mut rng, world);
        }
    }
    model.check(&mut rng, world);
}

#[test]
fn every_query_is_the_direct_scan() {
    for seed in 1..=24 {
        churn(0x9E37_79B9_7F4A_7C15 ^ seed, 3000, BOTH);
    }
}

#[test]
fn the_savings_change_no_answer() {
    for (seed, apart, crossed_only, whole_groups) in [(31, false, false, false), (32, false, true, false), (33, true, false, false),
                                                      (34, false, false, true), (35, true, true, false)] {
        churn(seed, 3000, index::Policy { apart, crossed_only, whole_groups });
    }
}

#[test]
fn a_stopped_query_goes_on_where_it_stopped() {
    let mut rng = Rng(7);
    let mut model = Model::new(BOTH);
    for _ in 0..700 {
        model.insert(random_box(&mut rng, 40.0), 1, false);
    }
    for key in model.known.keys().copied().step_by(3).collect::<Vec<_>>() {
        let known = model.known[&key];
        assert!(model.index.update(key, known.corners, known.kinds, true));
        model.known.get_mut(&key).expect("a key of the model").moved = true;
    }
    for batch in [1, 5, 64] {
        let frustum = random_frustum(&mut rng, 40.0);
        for selection in [Selection::All, Selection::Moved] {
            let (mut found, mut from) = (Vec::new(), Some(Cursor::START));
            while let Some(cursor) = from {
                let mut handed = 0;
                from = model.index.visit(&frustum, 1, selection, cursor, |object| {
                    found.push(object);
                    handed += 1;
                    handed < batch
                });
            }
            let mut scanned = model.scanned(&frustum, 1, selection);
            found.sort_unstable();
            scanned.sort_unstable();
            assert_eq!(found, scanned);
        }
    }
}

#[test]
fn an_object_removed_between_two_parts_of_a_query_is_not_handed_out() {
    let mut rng = Rng(11);
    let mut model = Model::new(BOTH);
    for _ in 0..500 {
        model.insert(random_box(&mut rng, 5.0), 1, false);
    }
    let everything = Frustum::new([Plane::facing([0.0, 0.0, 0.0], 1.0); PLANES]);
    let (mut gone, mut from) = (Vec::new(), Some(Cursor::START));
    while let Some(cursor) = from {
        let mut handed = Vec::new();
        from = model.index.visit(&everything, 1, Selection::All, cursor, |object| {
            handed.push(object);
            handed.len() < 16
        });
        assert!(handed.iter().all(|object| !gone.contains(object)), "an object removed was handed out");
        for _ in 0..8 {
            if let Some(key) = model.some_key(&mut rng) {
                gone.push(model.known.remove(&key).expect("a key of the model").object);
                model.index.remove(key);
            }
        }
    }
}

#[test]
fn objects_that_keep_moving_are_held_apart_and_come_back_when_they_rest() {
    let mut rng = Rng(5);
    let mut model = Model::new(BOTH);
    for _ in 0..400 {
        model.insert(random_box(&mut rng, 30.0), 1, false);
    }
    model.order();
    assert_eq!(model.index.held(), (400, 0));
    let keys: Vec<Key> = model.known.keys().copied().collect();
    let mut run = |model: &mut Model, movers: usize, frames: u32| {
        for _ in 0..frames {
            for &key in &keys[..movers] {
                assert!(model.index.update(key, random_box(&mut rng, 30.0), 1, true));
            }
            model.index.clear_moved(|_| {});
            if model.index.wants_order() {
                model.order();
            }
        }
    };
    // an update alone moves nothing
    run(&mut model, 60, 1);
    assert_eq!(model.index.held(), (400, 0));
    // a whole count later the sixty are apart
    run(&mut model, 60, 64);
    assert_eq!(model.index.held(), (340, 60));
    // forty of them come to rest: back after the count that saw them rest
    run(&mut model, 20, 130);
    assert_eq!(model.index.held(), (380, 20));
    // fewer resting than are worth an ordering stay where they are
    run(&mut model, 10, 200);
    assert_eq!(model.index.held(), (380, 20));
    // more movers than the moving part has room for (64 here): the rest stay among the still
    run(&mut model, 150, 130);
    assert_eq!(model.index.held(), (336, 64));
}

#[test]
fn a_far_corner_must_be_the_far_one() {
    assert!(Plane::with_far([1.0, -1.0, 0.0], 0.0, [Side::Max, Side::Min, Side::Min]).is_some());
    assert!(Plane::with_far([1.0, -1.0, 0.0], 0.0, [Side::Max, Side::Min, Side::Max]).is_some());
    assert!(Plane::with_far([1.0, -1.0, 0.0], 0.0, [Side::Min, Side::Min, Side::Min]).is_none());
    assert!(Plane::with_far([1.0, -1.0, 0.0], 0.0, [Side::Max, Side::Max, Side::Min]).is_none());
    assert!(Plane::with_far([f32::NAN, 0.0, -0.0], 0.0, [Side::Max, Side::Max, Side::Max]).is_some());
}

#[test]
fn every_object_contributes_to_its_groups_summary() {
    let held = |corners, kinds| Some(group::Held { object: 1u32, key: Key::from_word(1.try_into().expect("not 0")), corners, kinds });
    let everywhere = [f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::INFINITY, f32::INFINITY];
    for slot in 0..GROUP_SLOTS {
        let mut members = Members::<u32>::default();
        for other in 0..GROUP_SLOTS {
            members.put(other, held([1.0, 1.0, 1.0, 2.0, 2.0, 2.0], 3));
        }
        let axis = slot % 3;
        let mut corners = [1.0, 1.0, 1.0, 2.0, 2.0, 2.0];
        (corners[axis], corners[axis + 3]) = (-4.0, 9.0);
        members.put(slot, held(corners, 6));
        let summary = members.summary(GROUP_SLOTS);
        assert_eq!((summary.corners, summary.any, summary.all), (corners, 7, 2));
        // an object past the ones held is not counted in
        if slot > 0 {
            assert_eq!(members.summary(slot).corners, [1.0, 1.0, 1.0, 2.0, 2.0, 2.0]);
        }
        // a box that is none makes the group's all of space
        for (lo, hi) in [(1.0, -1.0), (0.0, f32::NAN), (f32::NEG_INFINITY, 0.0), (0.0, f32::INFINITY)] {
            (corners[axis], corners[axis + 3]) = (lo, hi);
            members.put(slot, held(corners, 6));
            assert_eq!(members.summary(GROUP_SLOTS).corners, everywhere);
        }
    }
}

#[test]
fn the_rooms_lie_on_cache_lines() {
    assert_eq!(core::mem::align_of::<Top>(), 64);
    assert_eq!(core::mem::size_of::<Top>(), 3 * 64);
    assert_eq!(core::mem::align_of::<Members<u32>>(), 64);
    // six rows of 32 floats, two lines each, before anything else
    assert_eq!(core::mem::size_of::<[[f32; GROUP_SLOTS]; 6]>(), 12 * 64);
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn through(normal: [f32; 3], point: [f32; 3]) -> Plane {
    Plane::facing(normal, -dot(normal, point))
}

/// A camera's frustum: its eye, the way it looks (level), half its angle across, how far it sees.
fn view(eye: [f32; 3], yaw: f32, half: f32, far: f32) -> Frustum {
    let forward = [yaw.cos(), 0.0, yaw.sin()];
    let right = [-yaw.sin(), 0.0, yaw.cos()];
    let up = [0.0, 1.0, 0.0];
    let lean = |side: [f32; 3], sign: f32, angle: f32| [0, 1, 2].map(|k| sign * angle.cos() * side[k] + angle.sin() * forward[k]);
    let ahead = |distance: f32| [0, 1, 2].map(|k| eye[k] + forward[k] * distance);
    Frustum::new([
        through(forward, ahead(0.1)),
        through(forward.map(|v| -v), ahead(far)),
        through(lean(right, 1.0, half), eye),
        through(lean(right, -1.0, half), eye),
        through(lean(up, 1.0, half * 0.6), eye),
        through(lean(up, -1.0, half * 0.6), eye),
    ])
}

/// A sun cascade's box: `half` metres each way about a place, turned a little off the axes.
fn cascade(centre: [f32; 3], half: f32) -> Frustum {
    let turn: f32 = 0.6;
    let axes = [[turn.cos(), 0.0, turn.sin()], [0.0, 1.0, 0.0], [-turn.sin(), 0.0, turn.cos()]];
    let plane = |axis: [f32; 3], sign: f32| {
        let normal = axis.map(|v| sign * v);
        Plane::facing(normal, half - dot(normal, centre))
    };
    Frustum::new([plane(axes[0], 1.0), plane(axes[0], -1.0), plane(axes[1], 1.0), plane(axes[1], -1.0), plane(axes[2], 1.0),
                  plane(axes[2], -1.0)])
}

/// A match's frames on a map of `still` models with `movers` things walking about it: the view, its
/// moved-only query, four sun cascades and the frame's reset. The nanoseconds a frame, and the objects found.
fn frames(policy: index::Policy, still: usize, movers: usize, frames: u32) -> (f64, u64) {
    let mut rng = Rng(0x5EED);
    let mut model = Model::new(policy);
    let place = |rng: &mut Rng| [rng.range(-150.0, 150.0), rng.range(0.0, 12.0), rng.range(-150.0, 150.0)];
    let boxed = |at: [f32; 3], half: [f32; 3]| [at[0] - half[0], at[1] - half[1], at[2] - half[2], at[0] + half[0], at[1] + half[1], at[2] + half[2]];
    for _ in 0..still {
        let half = [0, 1, 2].map(|_| rng.range(0.2, 4.0) * rng.unit() + 0.1);
        let at = place(&mut rng);
        model.insert(boxed(at, half), 1, false);
    }
    let walkers: Vec<(Key, [f32; 3])> = (0..movers).map(|_| {
        let at = place(&mut rng);
        model.insert(boxed(at, [0.4, 0.9, 0.4]), 1, false);
        (*model.known.keys().next_back().expect("the key just handed out"), at)
    }).collect();
    let mut walkers = walkers;
    model.order();
    let mut found = 0u64;
    let frame = |model: &mut Model, walkers: &mut Vec<(Key, [f32; 3])>, rng: &mut Rng, number: u32, found: &mut u64| {
        for (key, at) in walkers.iter_mut() {
            // a run across the map: 6 m/s at 100 frames a second, turning now and then
            let heading = (key.word().get() as f32) * 0.7 + (number / 400) as f32 * 1.3;
            *at = [(at[0] + 0.06 * heading.cos()).clamp(-150.0, 150.0), at[1], (at[2] + 0.06 * heading.sin()).clamp(-150.0, 150.0)];
            model.index.update(*key, boxed(*at, [0.4, 0.9, 0.4]), 1, true);
        }
        if model.index.wants_order() {
            model.order();
        }
        let turn = number as f32 * 0.004;
        let eye = [100.0 * turn.cos(), 1.7, 100.0 * turn.sin()];
        let camera = view(eye, turn * 2.3 + rng.unit() * 0.001, 0.75, 250.0);
        let mut count = |frustum: &Frustum, selection| {
            model.index.visit(frustum, 1, selection, Cursor::START, |_| {
                *found += 1;
                true
            });
        };
        count(&camera, Selection::All);
        count(&camera, Selection::Moved);
        for half in [10.0, 30.0, 75.0, 240.0] {
            count(&cascade(eye, half), Selection::All);
        }
        model.index.clear_moved(|_| {});
    };
    for number in 0..200 {
        frame(&mut model, &mut walkers, &mut rng, number, &mut found);
    }
    found = 0;
    let start = std::time::Instant::now();
    measured(|| {
        for number in 200..200 + frames {
            frame(&mut model, &mut walkers, &mut rng, number, &mut found);
        }
    });
    (start.elapsed().as_nanos() as f64 / f64::from(frames), found)
}

/// The part of a run an instruction counter is told to count
/// (`valgrind --tool=callgrind --toggle-collect='*measured*'`).
#[inline(never)]
fn measured(mut work: impl FnMut()) {
    work();
}

const POLICIES: [(&str, bool, bool, bool); 5] = [
    ("none", false, false, false),
    ("crossed planes only", false, true, false),
    ("whole groups", false, false, true),
    ("those two", false, true, true),
    ("and movers apart", true, true, true),
];

/// `cargo test -p spatial-index --release -- --ignored --nocapture timing`: what each saving saves.
/// With SPATIAL_RUN=<policy>,<still>,<movers>,<frames> it runs that one case once, for an instruction counter.
#[test]
#[ignore = "a measurement, for a quiet machine"]
fn timing() {
    if let Ok(run) = std::env::var("SPATIAL_RUN") {
        let numbers: Vec<usize> = run.split(',').map(|number| number.parse().expect("four numbers")).collect();
        let (_, apart, crossed_only, whole_groups) = POLICIES[numbers[0]];
        let (_, found) = frames(index::Policy { apart, crossed_only, whole_groups }, numbers[1], numbers[2], numbers[3] as u32);
        println!("found {found}");
        return;
    }
    for (still, movers) in [(4000, 48), (12000, 96), (1000, 24)] {
        println!("{still} still, {movers} moving: ns a frame (six queries, the updates, the reset), least of 7 runs");
        let mut same = None;
        for (name, apart, crossed_only, whole_groups) in POLICIES {
            let policy = index::Policy { apart, crossed_only, whole_groups };
            let runs: Vec<(f64, u64)> = (0..7).map(|_| frames(policy, still, movers, 3000)).collect();
            let least = runs.iter().map(|run| run.0).fold(f64::INFINITY, f64::min);
            println!("  {name:20} {least:9.0}   found {}", runs[0].1);
            assert_eq!(*same.get_or_insert(runs[0].1), runs[0].1, "every policy finds the same objects");
        }
    }
}
