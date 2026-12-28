//! The glowing fog of `srp_demo fog` (#5079, docs/notes/anomaly-demos.md "The fog"): how it flows. Heavy and thin, so
//! it is not a volume: a height of fog over each place of the floor, on two storeys, that runs downhill as shallow
//! water does, slowed by the floor. Pure arithmetic on the processor in steps of one length, so it goes the same at
//! any frame rate, and on any machine that is given the same bodies.
//!
//! The floor is the map's own collision, laid out in cells beforehand (scripts/demo-fog/make_floor.py).

#![forbid(unsafe_code)]

use core::f32::math::sqrt;

const FLOOR: &[u8] = include_bytes!("fog_floor.bin");

/// The cells the floor is laid out in, seen from above.
pub const COLUMNS: usize = word(1) as usize;
pub const ROWS: usize = word(2) as usize;
pub const CELLS: usize = COLUMNS * ROWS;
/// A cell's side, and the box's corner and lowest height in the world, metres.
pub const CELL: f32 = number(5);
pub const CORNER: [f32; 3] = [number(7), number(11), number(9)];
/// The heights a texture's whole range spans, metres: of floors over the corner's, and of fog over its floor.
pub const FLOORS: f32 = 8.0;
pub const DEPTHS: f32 = 2.0;
/// The speed a texture's whole range spans, m/s.
pub const SPEEDS: f32 = 4.0;

const PLACES: usize = word(3) as usize;
const SOURCES: usize = word(4) as usize;
const HEADER: usize = 13;
const NONE: u16 = 0xFFFF;

const fn word(at: usize) -> u16 {
    u16::from_le_bytes([FLOOR[2 * at], FLOOR[2 * at + 1]])
}

const fn number(at: usize) -> f32 {
    f32::from_bits(word(at) as u32 | (word(at + 1) as u32) << 16)
}

/// How a way between two neighbouring places goes.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Level,
    /// Over an edge, from a floor more than [`FALL`] higher or to one.
    Down,
    Up,
}

/// A way between two neighbouring places.
#[derive(Clone, Copy)]
struct Way {
    from: u16,
    to: u16,
    kind: Kind,
}

impl Way {
    const fn of(from: usize, to: usize) -> Way {
        let drop = height(from) - height(to);
        let kind = if drop > FALL {
            Kind::Down
        } else if drop < -FALL {
            Kind::Up
        } else {
            Kind::Level
        };
        Way { from: from as u16, to: to as u16, kind }
    }

    /// The higher and the lower place of a way over an edge.
    fn fall(&self) -> Option<(usize, usize)> {
        let (from, to) = (usize::from(self.from), usize::from(self.to));
        match self.kind {
            Kind::Level => None,
            Kind::Down => Some((from, to)),
            Kind::Up => Some((to, from)),
        }
    }
}

/// The ways of one direction there are, of the two words in each place's record.
const fn count(word_of_place: usize) -> usize {
    let (mut place, mut ways) = (0, 0);
    while place < PLACES {
        ways += (word(HEADER + 4 * place + word_of_place) != NONE) as usize;
        place += 1;
    }
    ways
}

const fn ways<const N: usize>(word_of_place: usize) -> [Way; N] {
    let mut out = [Way { from: 0, to: 0, kind: Kind::Level }; N];
    let (mut place, mut n) = (0, 0);
    while place < PLACES {
        let to = word(HEADER + 4 * place + word_of_place);
        if to != NONE {
            assert!((to as usize) < PLACES && to as usize > place, "a way leads to a later place");
            out[n] = Way::of(place, to as usize);
            n += 1;
        }
        place += 1;
    }
    out
}

const ACROSS: usize = count(2);
const ALONG: usize = count(3);
/// To the next column, and to the next row. The places are in the cells' order, so each way leads to a later one.
static RIGHT: [Way; ACROSS] = ways(2);
static NEXT: [Way; ALONG] = ways(3);

/// A place's floor over the corner, metres.
const fn height(place: usize) -> f32 {
    word(HEADER + 4 * place + 1) as f32 / 1000.0
}

static HEIGHT: [f32; PLACES] = {
    let mut out = [0.0; PLACES];
    let mut place = 0;
    while place < PLACES {
        out[place] = height(place);
        place += 1;
    }
    assert!(word(0) == 0x4F46 && FLOOR.len() == 2 * (HEADER + 4 * PLACES + SOURCES), "a floor of make_floor.py's");
    out
};

/// Each place's cell and storey (0 under the hall, 1 the hall).
const fn cell(place: usize) -> (usize, usize) {
    let word = word(HEADER + 4 * place);
    ((word & 0x7FFF) as usize, (word >> 15) as usize)
}

const fn middle(place: usize) -> [f32; 2] {
    let (cell, _) = cell(place);
    [CORNER[0] + (cell % COLUMNS) as f32 * CELL + CELL / 2.0, CORNER[2] + (cell / COLUMNS) as f32 * CELL + CELL / 2.0]
}

/// A step's length, seconds, and the most of them one frame makes up for: a frame longer than that slows the fog.
pub const STEP: f32 = 1.0 / 60.0;
const MOST_STEPS: usize = 6;

/// How strongly the fog is drawn down, m/s2 (a fog little heavier than air), and the part of its speed that stays
/// after a step on the floor.
const PULL: f32 = 4.0;
const KEPT_SPEED: f32 = 0.985;
const FASTEST: f32 = 3.0;
/// What the source gives, m3/s, and the part of the fog that is gone after a step.
const SUPPLY: f32 = 4.5;
const FADING: f32 = 0.04 * STEP;
/// Over this height the fog goes faster: it stays under a person's waist, metres.
const DEEP: f32 = 0.75;
const FADING_DEEP: f32 = 1.6 * STEP;
/// The sides of the box: the fog thins over the last metres before them.
const HALL_ENDS: [f32; 2] = [8.0, 11.5];
const CELLAR_ENDS: [f32; 2] = [-9.0, -5.5];
const FADING_END: f32 = 1.5 * STEP;
/// A fall is over a floor so much lower, metres.
const FALL: f32 = 0.5;
/// A body pushes the fog aside in this radius, metres, as if the floor were so much higher there, and the push goes
/// slowly once it has left.
const BODY: f32 = 0.62;
const PUSH: f32 = 0.55;
const KEPT_PUSH: f32 = 1.0 - 0.42 * STEP;
/// The part of a place's light the next one has, along a row or a column; gone over twice it reaches about 1.3 m.
const LIGHT_KEPT: f32 = 0.8;

/// The feet of the bodies in the fog: a match's 20 players, and who looks.
pub const BODIES: usize = 21;
pub type Bodies = [Option<[f32; 3]>; BODIES];

pub struct Fog {
    /// The fog over each place, metres.
    depth: [f32; PLACES],
    /// What goes through each way, m2/s: a depth times a speed.
    right: [f32; ACROSS],
    next: [f32; ALONG],
    /// How much a body has pushed the fog aside, 0 to 1.
    pushed: [f32; PLACES],
    /// The light of the fog around, in metres of fog.
    light: [f32; PLACES],
    /// What falls onto each place from a higher floor, m2/s, and from which height.
    falling: [f32; PLACES],
    /// The part of the fog that stays after a step at each place.
    kept: [f32; PLACES],
    scratch: [[f32; PLACES]; 2],
    /// Time not yet stepped, and since the source began.
    owed: f32,
    age: f32,
}

/// What a frame's textures hold, a texel a cell: whole numbers of a range.
pub struct Texels {
    /// The two storeys' depth, then their light.
    pub state: [[u16; 4]; CELLS],
    /// The two storeys' speed along x and z.
    pub speed: [[i8; 4]; CELLS],
    /// How far each storey's fog is pushed aside, then what falls into the lower one.
    pub marks: [[u8; 4]; CELLS],
}

impl Texels {
    pub const EMPTY: Texels = Texels { state: [[0; 4]; CELLS], speed: [[0; 4]; CELLS], marks: [[0; 4]; CELLS] };
}

/// The texture that does not change: the two storeys' floors (0 where there is none), the height the fog falls from
/// onto the lower one (0 where none does), and nothing.
pub fn floor_texels(out: &mut [[u16; 4]; CELLS]) {
    let texel = |place: usize| (HEIGHT[place] / FLOORS * 65535.0) as u16;
    *out = [[0; 4]; CELLS];
    for place in 0..PLACES {
        let (cell, storey) = cell(place);
        out[cell][storey] = texel(place).max(1);
    }
    for way in RIGHT.iter().chain(&NEXT) {
        if let Some((high, low)) = way.fall() {
            let (cell, _) = cell(low);
            out[cell][2] = out[cell][2].max(texel(high));
        }
    }
}

/// The noise's texture, `side` texels square, which repeats: value noise of four roughnesses, each an octave finer.
pub fn noise_texels(out: &mut [[u8; 4]], side: usize) {
    let corner = |x: usize, y: usize, of: usize| {
        let mut h = (x as u32 + 1) * 48_271 + (y as u32 + 1) * 30_269 + (of as u32 + 1) * 16_807;
        for _ in 0..4 {
            h = (h ^ h >> 13).wrapping_mul(40_503).wrapping_add(9_973);
        }
        (h >> 8 & 0xFFFF) as f32 / 65535.0
    };
    let value = |x: usize, y: usize, waves: usize, of: usize| {
        let period = side / waves;
        let ((i, j), (u, v)) = ((x / period, y / period), (x % period, y % period));
        let [u, v] = [u, v].map(|t| smooth(0.0, period as f32, t as f32));
        let at = |i: usize, j: usize| corner(i % waves, j % waves, of);
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        mix(mix(at(i, j), at(i + 1, j), u), mix(at(i, j + 1), at(i + 1, j + 1), u), v)
    };
    for (n, texel) in out.iter_mut().take(side * side).enumerate() {
        let (x, y) = (n % side, n / side);
        *texel = core::array::from_fn(|channel| {
            let sum: f32 = (0..4).map(|octave| value(x, y, 4 << octave, 4 * channel + octave) / (2 << octave) as f32).sum();
            (sum / 0.9375 * 255.0) as u8
        });
    }
}

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A wave between -1 and 1 of a period of 1.
fn wave(at: f32) -> f32 {
    let t = at - at as i32 as f32;
    let half = if t < 0.5 { 4.0 * t - 1.0 } else { 3.0 - 4.0 * t };
    half * (1.5 - 0.5 * half * half)
}

fn source(n: usize) -> usize {
    word(HEADER + 4 * PLACES + n) as usize
}

impl Fog {
    pub const NONE: Fog = Fog {
        depth: [0.0; PLACES],
        right: [0.0; ACROSS],
        next: [0.0; ALONG],
        pushed: [0.0; PLACES],
        light: [0.0; PLACES],
        falling: [0.0; PLACES],
        kept: [0.0; PLACES],
        scratch: [[0.0; PLACES]; 2],
        owed: 0.0,
        age: 0.0,
    };

    /// None left, and the source begins again.
    pub fn begin(&mut self) {
        for part in [&mut self.depth, &mut self.pushed, &mut self.light, &mut self.falling] {
            part.fill(0.0);
        }
        self.right.fill(0.0);
        self.next.fill(0.0);
        (self.owed, self.age) = (0.0, 0.0);
        let [x, z] = middle(source(SOURCES / 2));
        for (place, kept) in self.kept.iter_mut().enumerate() {
            let [px, pz] = middle(place);
            let end = match cell(place).1 {
                0 => smooth(CELLAR_ENDS[0], CELLAR_ENDS[1], pz),
                _ => smooth(HALL_ENDS[0], HALL_ENDS[1], sqrt((px - x) * (px - x) + (pz - z) * (pz - z))),
            };
            *kept = 1.0 - FADING - FADING_END * end;
        }
    }

    /// `seconds` go by with these bodies in it.
    pub fn pass(&mut self, seconds: f32, bodies: &Bodies) {
        self.owed = (self.owed + seconds.max(0.0)).min(MOST_STEPS as f32 * STEP);
        while self.owed >= STEP {
            self.owed -= STEP;
            self.step(bodies);
        }
    }

    fn step(&mut self, bodies: &Bodies) {
        self.age += STEP;
        self.push(bodies);
        let Fog { depth, right, next, pushed, falling, scratch: [scratch, _], .. } = self;
        // What each way carries, and then no more than there is where it comes from.
        scratch.fill(0.0);
        for (ways, flows) in [(&RIGHT[..], &mut right[..]), (&NEXT[..], &mut next[..])] {
            for (way, flow) in ways.iter().zip(flows.iter_mut()) {
                let (a, b) = (usize::from(way.from), usize::from(way.to));
                let (top_a, top_b) = (HEIGHT[a] + depth[a], HEIGHT[b] + depth[b]);
                let slope = (top_b + PUSH * pushed[b]) - (top_a + PUSH * pushed[a]);
                let (from, top) = if slope < 0.0 { (a, top_a) } else { (b, top_b) };
                // The part of the fog that is over the higher of the two floors.
                let over = (top - HEIGHT[a].max(HEIGHT[b])).min(depth[from]).max(0.0);
                let wanted = (*flow - PULL * STEP / CELL * over * slope) * KEPT_SPEED;
                *flow = wanted.max(-over * FASTEST).min(over * FASTEST);
                scratch[if *flow > 0.0 { a } else { b }] += flow.abs() * (STEP / CELL);
            }
        }
        for (part, &depth) in scratch.iter_mut().zip(depth.iter()) {
            *part = if *part > depth { depth / *part } else { 1.0 };
        }
        for (ways, flows) in [(&RIGHT[..], &mut right[..]), (&NEXT[..], &mut next[..])] {
            for (way, flow) in ways.iter().zip(flows.iter_mut()) {
                let (a, b) = (usize::from(way.from), usize::from(way.to));
                *flow *= scratch[if *flow > 0.0 { a } else { b }];
                depth[a] -= *flow * (STEP / CELL);
                depth[b] += *flow * (STEP / CELL);
            }
        }
        // What falls, smoothed over about a third of a second.
        scratch.fill(0.0);
        for (ways, flows) in [(&RIGHT[..], &right[..]), (&NEXT[..], &next[..])] {
            for (way, flow) in ways.iter().zip(flows) {
                if let Some((_, low)) = way.fall() {
                    scratch[low] += flow.abs();
                }
            }
        }
        for (falling, now) in falling.iter_mut().zip(scratch.iter()) {
            *falling += (now - *falling) * (3.0 * STEP);
        }
        self.supply();
        self.fade();
        self.shine();
    }

    /// The source breathes: never quite the same twice.
    fn supply(&mut self) {
        let breath = 1.0 + 0.35 * wave(self.age / 7.3) + 0.25 * wave(self.age / 3.1 + 0.4);
        let begun = smooth(0.0, 1.5, self.age);
        let each = SUPPLY * begun * breath * STEP / (CELL * CELL * SOURCES as f32);
        for n in 0..SOURCES {
            self.depth[source(n)] += each;
        }
    }

    fn fade(&mut self) {
        for (depth, kept) in self.depth.iter_mut().zip(&self.kept) {
            *depth = (*depth * kept - (*depth - DEEP).max(0.0) * FADING_DEEP).max(0.0);
        }
    }

    fn push(&mut self, bodies: &Bodies) {
        self.pushed.iter_mut().for_each(|pushed| *pushed *= KEPT_PUSH);
        let inside = |at: f32, corner: f32, size: f32| at > corner - BODY && at < corner + size + BODY;
        let near = |&&[x, y, z]: &&[f32; 3]| {
            inside(x, CORNER[0], COLUMNS as f32 * CELL) && inside(y, CORNER[1], FLOORS) && inside(z, CORNER[2], ROWS as f32 * CELL)
        };
        for &[x, y, z] in bodies.iter().flatten().filter(near) {
            for (place, pushed) in self.pushed.iter_mut().enumerate() {
                let [px, pz] = middle(place);
                let (dx, dz) = (px - x, pz - z);
                let away = dx * dx + dz * dz;
                if away < BODY * BODY && (CORNER[1] + HEIGHT[place] - y).abs() < 0.8 {
                    *pushed = pushed.max(1.0 - smooth(0.35 * BODY, BODY, sqrt(away)));
                }
            }
        }
    }

    /// The light goes from place to place, as the fog does, so a wall stops it: along the rows both ways, then what
    /// that gives along the columns both ways, and all of it again.
    fn shine(&mut self) {
        const EVEN: f32 = (1.0 - LIGHT_KEPT) / (1.0 + LIGHT_KEPT);
        let Fog { depth, light, scratch: [own, behind], pushed, .. } = self;
        for (light, (depth, pushed)) in light.iter_mut().zip(depth.iter().zip(pushed.iter())) {
            *light = depth.min(1.0) * (1.0 - 0.7 * pushed);
        }
        for ways in [&RIGHT[..], &NEXT[..], &RIGHT[..], &NEXT[..]] {
            own.copy_from_slice(light);
            behind.copy_from_slice(light);
            let level = |way: &&Way| way.kind == Kind::Level;
            for way in ways.iter().filter(level) {
                light[usize::from(way.to)] += LIGHT_KEPT * light[usize::from(way.from)];
            }
            for way in ways.iter().rev().filter(level) {
                behind[usize::from(way.from)] += LIGHT_KEPT * behind[usize::from(way.to)];
            }
            for (light, (own, behind)) in light.iter_mut().zip(own.iter().zip(behind.iter())) {
                *light = (*light + behind - own) * EVEN;
            }
        }
    }

    /// The whole of `out`: nothing where there is no floor.
    pub fn texels(&self, out: &mut Texels) {
        let whole = |value: f32, range: f32, most: f32| (value / range * most).max(0.0).min(most);
        let speed = |flow: f32, depth: f32| (flow / depth.max(0.05) / SPEEDS * 127.0).clamp(-127.0, 127.0) as i8;
        out.state.fill([0; 4]);
        out.speed.fill([0; 4]);
        out.marks.fill([0; 4]);
        for (axis, ways, flows) in [(0, &RIGHT[..], &self.right[..]), (1, &NEXT[..], &self.next[..])] {
            for (way, &flow) in ways.iter().zip(flows) {
                let (cell, storey) = cell(usize::from(way.from));
                out.speed[cell][2 * storey + axis] = speed(flow, self.depth[usize::from(way.from)]);
            }
        }
        for place in 0..PLACES {
            let (cell, storey) = cell(place);
            out.state[cell][storey] = whole(self.depth[place], DEPTHS, 65535.0) as u16;
            out.state[cell][2 + storey] = whole(self.light[place], DEPTHS, 65535.0) as u16;
            out.marks[cell][storey] = whole(self.pushed[place], 1.0, 255.0) as u8;
            if storey == 0 {
                out.marks[cell][2] = whole(self.falling[place], 1.0, 255.0) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::boxed::Box;

    fn fog() -> Box<Fog> {
        let mut fog = Box::new(Fog::NONE);
        fog.begin();
        fog
    }

    fn after(seconds: f32, frame: f32, bodies: &Bodies) -> Box<Fog> {
        let mut fog = fog();
        for _ in 0..(seconds / frame) as usize {
            fog.pass(frame, bodies);
        }
        fog
    }

    fn place_at(x: f32, z: f32, wanted: usize) -> usize {
        (0..PLACES).find(|&place| {
            let [px, pz] = middle(place);
            cell(place).1 == wanted && (px - x).abs() < 0.51 * CELL && (pz - z).abs() < 0.51 * CELL
        }).expect("a place of the floor")
    }

    const NOBODY: Bodies = [None; BODIES];

    #[test]
    fn it_reaches_the_tunnel_and_stays_under_a_waist() {
        let tunnel = place_at(58.1, -20.1, 0);
        assert!(after(1.0, 1.0 / 60.0, &NOBODY).depth[tunnel] == 0.0);
        let late = after(60.0, 1.0 / 60.0, &NOBODY);
        assert!(late.depth[tunnel] > 0.4, "{}", late.depth[tunnel]);
        let deepest = late.depth.iter().copied().fold(0.0, f32::max);
        assert!(deepest < 1.1, "{deepest}");
        // Calm: half a minute later as much of it, within a tenth.
        let sum = |fog: &Fog| fog.depth.iter().sum::<f32>();
        let later = after(90.0, 1.0 / 60.0, &NOBODY);
        assert!((sum(&later) / sum(&late) - 1.0).abs() < 0.1, "{} {}", sum(&late), sum(&later));
    }

    #[test]
    fn the_frame_rate_changes_nothing() {
        // The same steps, but for the one a rounding leaves for the next frame.
        let [slow, quick] = [1.0 / 24.0, 1.0 / 144.0].map(|frame| after(20.0, frame, &NOBODY));
        let sum = |fog: &Fog| fog.depth.iter().sum::<f32>();
        assert!((sum(&slow) / sum(&quick) - 1.0).abs() < 0.01, "{} {}", sum(&slow), sum(&quick));
        assert!(slow.depth.iter().all(|depth| depth.is_finite() && *depth >= 0.0));
    }

    #[test]
    fn before_any_fog_there_is_none_on_the_card() {
        let mut texels = Box::new(Texels { state: [[9; 4]; CELLS], speed: [[9; 4]; CELLS], marks: [[9; 4]; CELLS] });
        fog().texels(&mut texels);
        assert!(texels.state.iter().all(|t| *t == [0; 4]) && texels.speed.iter().all(|t| *t == [0; 4]));
        assert!(texels.marks.iter().all(|t| *t == [0; 4]));
    }

    #[test]
    fn a_body_leaves_a_hole_that_closes() {
        let place = place_at(58.1, -20.1, 0);
        let mut there = NOBODY;
        there[3] = Some([58.1, 15.03, -20.1]);
        let mut fog = after(40.0, 1.0 / 60.0, &NOBODY);
        let before = fog.depth[place];
        (0..60).for_each(|_| fog.pass(1.0 / 60.0, &there));
        assert!(fog.depth[place] < 0.4 * before, "{} of {before}", fog.depth[place]);
        (0..600).for_each(|_| fog.pass(1.0 / 60.0, &NOBODY));
        assert!(fog.depth[place] > 0.85 * before, "{} of {before}", fog.depth[place]);
    }
}
