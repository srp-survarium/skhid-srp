//! Patch 632: a particle emitter's cards, built four at a time (#5145).
//!
//! The game makes each card by itself, in every frame and stage that draws it: `fsin` and `fcos` of its turn, the
//! direction to the camera and two axes across it, each through an out-of-line normalize with an x87 root, a matrix
//! that is first made the identity, a third axis, then four corners that go to the vertex buffer by way of the stack:
//! 1,700 to 2,400 instructions a card. What only the emitter and the camera say (the camera's axes, a locked axis in the
//! world, the tint) is worked out again for each. Here that is done once an emitter ([`Facing`]) and the cards go through
//! SSE lanes, four of them a step ([`Four`]), straight into the buffer: 360 to 590.
//!
//! A card's four vertices are its place and the emitter's offset, plus and minus half its width along its right and half
//! its height along its up; each also has the colour, the corner's texture place, the size, the turn, where the card was a
//! tick before, its centre and its three axes. Only the place and the texture place differ from corner to corner.
//!
//! The order of an emitter's lit cards: the game sorts them by introsort at every draw, and links the list anew with a
//! mutex taken for each. They hardly ever change places from one frame to the next, so here the order they stand in is
//! put right by insertion, and the list is left alone when it was right. Where that does not settle it (two cards as far
//! as each other, whose places the game's sort leaves to chance; an order far from right) the game's own sort runs.
//!
//! `check_particle_cards_026g.py` builds the cards of made-up emitters with both.

#![forbid(unsafe_code)]

use core::simd::cmp::{SimdPartialEq, SimdPartialOrd};
use core::simd::num::SimdFloat;
use core::simd::{Mask, Select, f32x4, simd_swizzle, u16x8};

use crate::vostok::cpu::{roots, whole};
use crate::vostok::particle_cards::{
    self, Alignment, Arranged, CORNERS, Card, CardEmitter, CardEye, Cards, INDICES, LockedAxis, Placed, Room, SubImages, View,
};
use crate::vostok::{Context, OrigSortCardsForParticleCardsOnSort, trig};

/// Up to this alpha a card is clear and is not drawn (0x91A8F0).
const CLEAR: f32 = 0.001;
/// Up to this cosine between the camera's up and the way to a card, the game takes the camera's right instead (0x9CBA48).
const LEVEL: f32 = 1e-5;

// ---- how many, and in which order --------------------------------------------------------------------------------------

/// `particles.count_cards`: how many cards of an emitter are not clear, counted once after each of its ticks.
pub fn on_count(emitter: &mut CardEmitter<'_>, eye: &CardEye) -> u32 {
    if let Some(shown) = emitter.shown() {
        return shown;
    }
    let shown = Shown::of(emitter, eye.place()).count() as u32;
    emitter.keep_shown(shown);
    shown
}

/// The cards that are not clear, each with its colour.
struct Shown<'t> {
    cards: Cards<'t>,
    tint: f32x4,
    eye: [f32; 3],
}

impl<'t> Shown<'t> {
    fn of(emitter: &CardEmitter<'t>, eye: [f32; 3]) -> Self {
        Shown { cards: emitter.cards(), tint: emitter.tint(), eye }
    }
}

impl<'t> Iterator for Shown<'t> {
    type Item = (Card<'t>, f32x4);

    #[inline(always)]
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let card = self.cards.next()?;
            let mut color = card.color() * self.tint;
            let [near_clear, .., far_clear] = card.fades();
            if far_clear > near_clear {
                color[3] *= faded(&card, self.eye);
            }
            if color[3] > CLEAR {
                return Some((card, color));
            }
        }
    }
}

/// What a card has of itself at its distance from the eye.
#[inline(never)]
fn faded(card: &Card<'_>, eye: [f32; 3]) -> f32 {
    let [near_clear, near_full, far_full, far_clear] = card.fades();
    let [x, y, z, _] = card.place().to_array();
    let (x, y, z) = (x - eye[0], y - eye[1], z - eye[2]);
    let distance = core::f32::math::sqrt((x * x + z * z) + y * y);
    if near_full > distance {
        if near_clear > distance { 0.0 } else { (distance - near_clear) / (near_full - near_clear) }
    } else if distance > far_full {
        if distance > far_clear { 0.0 } else { 1.0 - (distance - far_full) / (far_clear - far_full) }
    } else {
        1.0
    }
}

/// `particles.sort_cards`: the farthest first for cards that are blended, the nearest first for solid ones.
pub fn on_sort(orig: &OrigSortCardsForParticleCardsOnSort, emitter: &mut CardEmitter<'_>, eye: &CardEye, farthest_first: u32) {
    let sign = if farthest_first as u8 != 0 { -1.0 } else { 1.0 };
    if emitter.arrange(eye.place(), sign, arrange) == Arranged::Undecided {
        orig.call(emitter, eye, farthest_first);
    }
}

/// Steps back an order may take for each of its cards before it is far from right.
const STEPS: usize = 16;

/// The one order in which each card is before the next, or none.
fn arrange(cards: &mut [Placed]) -> Arranged {
    let mut steps = 0;
    for card in 1..cards.len() {
        let mut at = card;
        while at > 0 && cards[at].key < cards[at - 1].key {
            cards.swap(at, at - 1);
            at -= 1;
        }
        steps += card - at;
        if steps > STEPS * cards.len() {
            return Arranged::Undecided;
        }
    }
    if !cards.windows(2).all(|pair| pair[0].key < pair[1].key) {
        return Arranged::Undecided;
    }
    if steps == 0 { Arranged::Kept } else { Arranged::Changed }
}

// ---- the vertices ------------------------------------------------------------------------------------------------------

/// A vertex's floats: place 3, colour 4, texture place 2, size 2, turn 1, place before 3, centre 3, right 3, up 3, normal 3.
const PLAIN: usize = 27;
/// With images, 6 more: the corner 2, the share of the next image 1, its texture place 2, a nought.
const WITH_IMAGES: usize = 33;

/// `particles.build_sprites`.
pub fn on_sprites(ctx: &mut Context<'_>) {
    let (emitter, view, room) = particle_cards::sprites(ctx, PLAIN);
    build(&emitter, &view, room, None);
}

/// `particles.build_sub_images`.
pub fn on_sub_images(ctx: &mut Context<'_>) {
    let (emitter, view, room, images) = particle_cards::sub_images(ctx, WITH_IMAGES);
    build(&emitter, &view, room, Some(images));
}

#[inline(never)]
fn build(emitter: &CardEmitter<'_>, view: &View, room: Room<'_>, images: Option<SubImages>) {
    let facing = Facing::of(emitter, view);
    let square = emitter.alignment() == Alignment::Square;
    let mut cards = Shown::of(emitter, view.eye);
    let floats = CORNERS * if images.is_some() { WITH_IMAGES } else { PLAIN };
    let mut vertices = room.vertices.chunks_exact_mut(floats);
    let counted = vertices.len();
    while let Some(first) = cards.next() {
        let four = Four::of(first, &mut cards);
        let made = four.made(emitter, view, &facing, square);
        let images = images.map(|images| four.images(images));
        // as many as were counted: there is no room for one more
        for (lane, vertices) in vertices.by_ref().take(four.count).enumerate() {
            match &images {
                None => made.write::<PLAIN>(lane, four.colors[lane], &PLACES, vertices, |_, _| {}),
                Some(images) => made.write::<WITH_IMAGES>(
                    lane, four.colors[lane], &images.own[lane], vertices, |corner, vertex| images.write(lane, corner, vertex),
                ),
            }
        }
    }
    index(room.indices, counted - vertices.len());
}

/// Two triangles for each card that was made, and none for a card that was counted and is clear now.
fn index(indices: &mut [u16], made: usize) {
    let (made, clear) = indices.split_at_mut(made * INDICES);
    let mut card = u16x8::from_array([0, 3, 2, 0, 2, 1, 0, 0]);
    for indices in made.as_chunks_mut::<INDICES>().0 {
        indices.copy_from_slice(&card.as_array()[..INDICES]);
        card += u16x8::splat(CORNERS as u16);
    }
    clear.fill(0);
}

/// Three coordinates of four cards.
#[derive(Clone, Copy)]
struct Vectors([f32x4; 3]);

const fn all([x, y, z]: [f32; 3]) -> Vectors {
    Vectors([f32x4::splat(x), f32x4::splat(y), f32x4::splat(z)])
}

impl Vectors {
    #[inline(always)]
    fn with(self, other: Vectors, of: impl Fn(f32x4, f32x4) -> f32x4) -> Vectors {
        let (Vectors([ax, ay, az]), Vectors([bx, by, bz])) = (self, other);
        Vectors([of(ax, bx), of(ay, by), of(az, bz)])
    }

    #[inline(always)]
    fn plus(self, other: Vectors) -> Vectors {
        self.with(other, |a, b| a + b)
    }

    #[inline(always)]
    fn minus(self, other: Vectors) -> Vectors {
        self.with(other, |a, b| a - b)
    }

    #[inline(always)]
    fn times(self, by: f32x4) -> Vectors {
        let Vectors([x, y, z]) = self;
        Vectors([x * by, y * by, z * by])
    }

    #[inline(always)]
    fn opposite(self) -> Vectors {
        let Vectors([x, y, z]) = self;
        Vectors([-x, -y, -z])
    }

    #[inline(always)]
    fn dot(self, other: Vectors) -> f32x4 {
        let Vectors([x, y, z]) = self.with(other, |a, b| a * b);
        x + y + z
    }

    #[inline(always)]
    fn cross(self, other: Vectors) -> Vectors {
        let (Vectors([ax, ay, az]), Vectors([bx, by, bz])) = (self, other);
        Vectors([ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx])
    }

    /// Of length 1, or `otherwise` where it has none.
    #[inline(always)]
    fn normal_or(self, otherwise: [f32; 3]) -> Vectors {
        let length = roots(self.dot(self));
        let none = length.simd_eq(f32x4::splat(0.0));
        choose(none, all(otherwise), self.times(f32x4::splat(1.0) / length))
    }
}

#[inline(always)]
fn choose(which: Mask<i32, 4>, one: Vectors, other: Vectors) -> Vectors {
    one.with(other, |a, b| which.select(a, b))
}

/// The first of each, the second of each, and so on.
#[inline(always)]
fn turned_over([a, b, c, d]: [f32x4; 4]) -> [f32x4; 4] {
    let (ab, ab_after) = (simd_swizzle!(a, b, [0, 4, 1, 5]), simd_swizzle!(a, b, [2, 6, 3, 7]));
    let (cd, cd_after) = (simd_swizzle!(c, d, [0, 4, 1, 5]), simd_swizzle!(c, d, [2, 6, 3, 7]));
    [
        simd_swizzle!(ab, cd, [0, 1, 4, 5]),
        simd_swizzle!(ab, cd, [2, 3, 6, 7]),
        simd_swizzle!(ab_after, cd_after, [0, 1, 4, 5]),
        simd_swizzle!(ab_after, cd_after, [2, 3, 6, 7]),
    ]
}

/// What the emitter and the camera say of the way its cards face.
enum Facing {
    /// The camera.
    Camera { up: [f32; 3], right: [f32; 3] },
    /// Along something.
    Along(Way, Right),
    /// The game's own function says: what an action of the emitter wants, and a path locked to an axis. Content has 12 such
    /// emitters of 2070.
    Native,
}

/// What a card's up is along.
#[derive(Clone, Copy)]
enum Way {
    /// The way it moves.
    Path,
    /// An axis, and then the card's own turn turns it.
    Axis([f32; 3]),
}

/// Where the right of a card along something is.
#[derive(Clone, Copy)]
enum Right {
    /// Across that and the way to the eye.
    AcrossEye,
    /// Across that and an axis.
    Across([f32; 3]),
    /// The same for all.
    Fixed([f32; 3]),
}

/// The up and the right of a card locked to an axis (0xA2640C0).
const LOCKED: [[[f32; 3]; 2]; 6] = [
    [[0.0, 1.0, 0.0], [0.0, 0.0, -1.0]],
    [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0]],
    [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]],
    [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    [[0.0, 0.0, -1.0], [1.0, 0.0, 0.0]],
    [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
];

const X: [f32; 3] = [1.0, 0.0, 0.0];
const Y: [f32; 3] = [0.0, 1.0, 0.0];
const Z: [f32; 3] = [0.0, 0.0, 1.0];

impl Facing {
    fn of(emitter: &CardEmitter<'_>, view: &View) -> Facing {
        let axes = emitter.axes();
        let turned = |[x, y, z]: [f32; 3]| [0, 1, 2].map(|i| (axes[1][i] * y + axes[2][i] * z) + axes[0][i] * x);
        match emitter.alignment() {
            Alignment::Square | Alignment::Rectangle => Facing::Camera { up: view.up, right: view.right },
            Alignment::ToPath(LockedAxis::None) => Facing::Along(Way::Path, Right::AcrossEye),
            Alignment::ToPath(LockedAxis::Turning(axis)) => Facing::Along(Way::Path, Right::Across(axes[axis])),
            Alignment::ToAxis(LockedAxis::Turning(axis)) => Facing::Along(Way::Axis(axes[axis]), Right::AcrossEye),
            Alignment::ToAxis(LockedAxis::Fixed(axis)) => {
                let [up, right] = LOCKED[axis].map(turned);
                Facing::Along(Way::Axis(up), Right::Fixed(right))
            }
            Alignment::ToPath(LockedAxis::Fixed(_)) | Alignment::ToAxis(LockedAxis::None) | Alignment::External => Facing::Native,
        }
    }
}

/// Up to four cards side by side. Where there are fewer, the first one stands in the other lanes.
struct Four<'t> {
    cards: [Card<'t>; 4],
    colors: [f32x4; 4],
    count: usize,
}

impl<'t> Four<'t> {
    #[inline(always)]
    fn of((card, color): (Card<'t>, f32x4), shown: &mut Shown<'t>) -> Self {
        let mut four = Four { cards: [card; 4], colors: [color; 4], count: 1 };
        while four.count < 4
            && let Some((card, color)) = shown.next()
        {
            (four.cards[four.count], four.colors[four.count]) = (card, color);
            four.count += 1;
        }
        four
    }

    #[inline(always)]
    fn each(&self, of: impl Fn(&Card<'t>) -> f32x4) -> [f32x4; 4] {
        let [a, b, c, d] = &self.cards;
        turned_over([of(a), of(b), of(c), of(d)])
    }

    #[inline(never)]
    fn made(&self, emitter: &CardEmitter<'_>, view: &View, facing: &Facing, square: bool) -> Made {
        let [x, y, z, _] = self.each(Card::place);
        let place = Vectors([x, y, z]);
        let [x, y, z, _] = self.each(Card::before);
        let before = Vectors([x, y, z]);
        let [width, height, ..] = self.each(Card::size);
        let height = if square { width } else { height };
        let turn = f32x4::from_array([0, 1, 2, 3].map(|lane| self.cards[lane].turn()));

        let to_eye = |otherwise| all(view.eye).minus(place).normal_or(otherwise);
        let (right, up, normal, turns) = match *facing {
            Facing::Camera { up, right } => {
                let normal = to_eye(Z);
                let (away, up) = (normal.opposite(), all(up));
                let steep = away.dot(up).abs().simd_gt(f32x4::splat(LEVEL));
                let first = choose(steep, away.cross(up), all(right).cross(away)).normal_or(X);
                let second = away.cross(first);
                (choose(steep, first, second.opposite()), choose(steep, second, first), normal, true)
            }
            Facing::Along(way, right) => {
                let (up, turns) = match way {
                    Way::Path => (place.minus(before).normal_or(Y), false),
                    Way::Axis(axis) => (all(axis), true),
                };
                let right = match right {
                    Right::AcrossEye => to_eye(Y).cross(up).normal_or(X),
                    Right::Across(axis) => all(axis).cross(up).normal_or(X),
                    Right::Fixed(right) => all(right),
                };
                (right, up, up.cross(right).normal_or(Z), turns)
            }
            Facing::Native => {
                let bases = self.cards.map(|card| emitter.native_basis(card, view));
                let [right, up, normal] = [0, 1, 2].map(|axis| {
                    let [x, y, z, _] = turned_over([0, 1, 2, 3].map(|lane: usize| bases[lane][axis]));
                    Vectors([x, y, z])
                });
                (right, up, normal, false)
            }
        };
        let (right, up) = if turns {
            let (sine, cosine) = trig::sine_cosine_four(turn);
            let (sine, cosine): (f32x4, f32x4) = (sine.cast(), cosine.cast());
            (right.times(cosine).minus(up.times(sine)), right.times(sine).plus(up.times(cosine)))
        } else {
            (right, up)
        };

        let offset = all(view.offset);
        let (centre, before) = (place.plus(offset), before.plus(offset));
        let half = f32x4::splat(0.5);
        let (aside, above) = (right.times(width * half), up.times(height * half));
        let (left, right_of) = (centre.minus(aside), centre.plus(aside));
        let corner = |at: Vectors| {
            let Vectors([x, y, z]) = at;
            turned_over([x, y, z, z])
        };
        let (Vectors([cx, cy, cz]), Vectors([bx, by, bz])) = (centre, before);
        let (Vectors([rx, ry, rz]), Vectors([ux, uy, uz]), Vectors([nx, ny, nz])) = (right, up, normal);
        Made {
            corners: [corner(left.plus(above)), corner(left.minus(above)), corner(right_of.minus(above)), corner(right_of.plus(above))],
            size_turn_before: turned_over([width, height, turn, bx]),
            before_centre: turned_over([by, bz, cx, cy]),
            centre_right: turned_over([cz, rx, ry, rz]),
            up_normal: turned_over([ux, uy, uz, nx]),
            normal: turned_over([ny, nz, ny, nz]),
        }
    }

    /// Where in the texture the corners of each are, in its own image and in the next one.
    #[inline(never)]
    fn images(&self, images: SubImages) -> Images {
        let zero = f32x4::splat(0.0);
        let [image, next, ..] = self.each(|card| {
            let [image, next] = card.images();
            f32x4::from_array([image, next, 0.0, 0.0])
        });
        let share = match images.by_life {
            None => image - whole(image),
            Some(count) => f32x4::from_array(self.cards.map(|card| {
                let [age, length, round] = card.life();
                let part = |x: f32| x - engine_math::floor(x) as f32;
                let life = if length > 0.001 {
                    age / length
                } else if round > 0.001 {
                    part(age / round)
                } else {
                    age
                };
                part(life * count as f32)
            })),
        };
        let one = f32x4::splat(1.0);
        let (columns, wide, high) = match images.columns {
            None => (one, one, one),
            Some(columns) => {
                let columns = f32x4::splat(columns.get() as f32);
                (columns, one / columns, one / f32x4::splat(images.rows as f32))
            }
        };
        let edges = |image: f32x4| {
            let (column, row) = if images.columns.is_none() {
                (zero, zero)
            } else {
                let row = whole(whole(image) / columns);
                (whole(image) - row * columns, row)
            };
            turned_over([column * wide, (column + one) * wide, row * high, (row + one) * high]).map(places)
        };
        Images { own: edges(image), next: edges(next), share }
    }
}

/// Four cards as their vertices have them, each row one card's floats that lie together.
struct Made {
    /// The fourth is none of it: the colour goes over it.
    corners: [[f32x4; 4]; CORNERS],
    size_turn_before: [f32x4; 4],
    before_centre: [f32x4; 4],
    centre_right: [f32x4; 4],
    up_normal: [f32x4; 4],
    /// Two of them.
    normal: [f32x4; 4],
}

/// Where in the texture a card's corners are: the top left, then down and around.
type Places = [[f32; 2]; CORNERS];

/// With one image, the whole texture.
const PLACES: Places = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];

/// Those of an image from its left, right, top and bottom.
#[inline(always)]
fn places(edges: f32x4) -> Places {
    let [a, b, c, d] = simd_swizzle!(edges, [0, 2, 0, 3]).to_array();
    let [e, f, g, h] = simd_swizzle!(edges, [1, 3, 1, 2]).to_array();
    [[a, b], [c, d], [e, f], [g, h]]
}

/// The texture places of four cards of an emitter with images, in the image each shows and in the next one, and how much
/// that one shows.
struct Images {
    own: [Places; 4],
    next: [Places; 4],
    share: f32x4,
}

impl Made {
    /// One card's vertices, front to back, each with what `rest` writes after it.
    #[inline(always)]
    fn write<const FLOATS: usize>(
        &self, lane: usize, color: f32x4, places: &Places, vertices: &mut [f32], rest: impl Fn(usize, &mut [f32; FLOATS]),
    ) {
        for (corner, vertex) in vertices.as_chunks_mut::<FLOATS>().0.iter_mut().take(CORNERS).enumerate() {
            self.corners[corner][lane].copy_to_slice(&mut vertex[0..]);
            color.copy_to_slice(&mut vertex[3..]);
            vertex[7..9].copy_from_slice(&places[corner]);
            self.size_turn_before[lane].copy_to_slice(&mut vertex[9..]);
            self.before_centre[lane].copy_to_slice(&mut vertex[13..]);
            self.centre_right[lane].copy_to_slice(&mut vertex[17..]);
            self.up_normal[lane].copy_to_slice(&mut vertex[21..]);
            vertex[25..PLAIN].copy_from_slice(&self.normal[lane].as_array()[..2]);
            rest(corner, vertex);
        }
    }
}

impl Images {
    /// The rest of a vertex.
    #[inline(always)]
    fn write(&self, lane: usize, corner: usize, vertex: &mut [f32; WITH_IMAGES]) {
        vertex[PLAIN..29].copy_from_slice(&PLACES[corner]);
        vertex[29] = self.share[lane];
        vertex[30..32].copy_from_slice(&self.next[lane][corner]);
        vertex[32] = 0.0;
    }
}
