//! A particle emitter's cards as the renderer draws them (patch 632): the emitter's settings, its live
//! particles, the camera they face, and the room its vertex and index buffer's locks gave.
//!
//! Render thread only: the particle world's tick, the stages that draw an emitter and these hooks all run
//! there, one after the other, so a list of particles stays as it is while it is walked, and its mutex (list
//! +8h, which the game's sort takes for each particle it links) is not needed.

use core::simd::f32x4;

use alloc::vec::Vec;

use super::context::Context;
use super::hook::{Handle, Thread};
use super::sync::Lock;
use super::world::{floats, read};
use crate::raw::{self, site};

/// The emitter a card belongs to (a render_particle_emitter_instance).
#[derive(Clone, Copy)]
pub struct CardEmitter<'t> {
    native: raw::RenderParticleEmitterInstance,
    thread: &'t Thread,
}

impl<'t> Handle<'t> for CardEmitter<'t> {
    type Raw = raw::RenderParticleEmitterInstance;

    unsafe fn from_raw(thread: &'t Thread, native: Option<Self::Raw>) -> Option<Self> {
        Some(CardEmitter { native: native?, thread })
    }
}

/// Where the camera is, as a call is given it.
pub struct CardEye(*const f32);

impl CardEye {
    /// # Safety
    /// `at` is the argument the game hands a hooked call: a float3, alive while it runs.
    pub(super) unsafe fn from_raw(_: &Thread, at: *const f32) -> CardEye {
        CardEye(at)
    }

    pub(super) fn raw(&self) -> *const f32 {
        self.0
    }

    pub fn place(&self) -> [f32; 3] {
        // SAFETY: from_raw's.
        unsafe { floats(self.0.cast_mut()) }
    }
}

/// What the cards of an emitter face (its ScreenAlignment), with the axis they are locked to where that has a say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alignment {
    /// The camera, as wide as high.
    Square,
    /// The camera.
    Rectangle,
    /// The way they move.
    ToPath(LockedAxis),
    ToAxis(LockedAxis),
    /// What an action of the emitter says.
    External,
}

/// An emitter's LockAxisFlags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockedAxis {
    /// x, y, z and their negatives.
    Fixed(usize),
    /// Free to turn about x, y or z.
    Turning(usize),
    None,
}

impl LockedAxis {
    fn of(value: u32) -> LockedAxis {
        match value as usize {
            axis @ 0..6 => LockedAxis::Fixed(axis),
            axis @ 6..9 => LockedAxis::Turning(axis - 6),
            _ => LockedAxis::None,
        }
    }
}

/// How an emitter's texture is cut into images.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubImages {
    /// Images a row; none is one image.
    pub columns: Option<core::num::NonZeroU32>,
    pub rows: u32,
    /// How many of them a card's life goes through, where that says the share of the next one.
    pub by_life: Option<u32>,
}

impl<'t> CardEmitter<'t> {
    pub(super) fn raw(&self) -> raw::RenderParticleEmitterInstance {
        self.native
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    pub fn alignment(&self) -> Alignment {
        // SAFETY: from_raw's: the emitter is alive while the hook runs; two of its fields.
        let (alignment, axis) = unsafe { (read(self.native.alignment()), read(self.native.locked_axis())) };
        match alignment {
            0 => Alignment::Square,
            1 => Alignment::Rectangle,
            2 => Alignment::ToPath(LockedAxis::of(axis)),
            3 => Alignment::ToAxis(LockedAxis::of(axis)),
            4 => Alignment::External,
            _ => panic!("cards: an alignment that is none"),
        }
    }

    /// The three axes of where it is.
    pub fn axes(&self) -> [[f32; 3]; 3] {
        // SAFETY: as alignment: its matrix, 16 floats.
        let [x0, x1, x2, _, y0, y1, y2, _, z0, z1, z2, ..] = unsafe { floats::<16>(self.native.transform()) };
        [[x0, x1, x2], [y0, y1, y2], [z0, z1, z2]]
    }

    /// What each card's colour is multiplied by.
    pub fn tint(&self) -> f32x4 {
        // SAFETY: as alignment: the four floats its creator gave it, which live as long as it does.
        unsafe { self.native.tint().cast::<f32x4>().read_unaligned() }
    }

    fn sub_images(&self) -> SubImages {
        // SAFETY: as alignment: the settings an emitter with images always has (0x1675EC reads them unasked).
        unsafe {
            let images = self.native.sub_images().expect("cards: an emitter's images");
            SubImages {
                columns: core::num::NonZeroU32::new(read(images.columns())),
                rows: read(images.rows()),
                by_life: (read(images.blend()) == 3).then(|| read(images.images())),
            }
        }
    }

    /// The count of its cards that are not clear, if it was made since its last tick.
    pub fn shown(&self) -> Option<u32> {
        // SAFETY: as alignment.
        let shown = unsafe { read(self.native.shown()) };
        (shown != u32::MAX).then_some(shown)
    }

    pub fn keep_shown(&self, shown: u32) {
        // SAFETY: as alignment; this thread alone writes the count.
        unsafe { self.native.shown().write(shown) }
    }

    fn list(&self) -> raw::LiveList {
        // SAFETY: as alignment: an emitter's list is made with it.
        unsafe { self.native.list() }.expect("cards: an emitter's particles")
    }

    /// Its live particles, in the order they are drawn.
    pub fn cards(&self) -> Cards<'t> {
        // SAFETY: as alignment.
        Cards { next: unsafe { self.list().first() }.map(|native| Card { native, _thread: self.thread }) }
    }

    /// Lets `order` put its particles in an order, each with its squared distance from `eye` times `sign`, and links them
    /// in it when it answers that they are to stay so.
    pub fn arrange(&self, eye: [f32; 3], sign: f32, order: impl FnOnce(&mut [Placed]) -> Arranged) -> Arranged {
        static PLACED: Lock<Vec<Placed>> = Lock::new(Vec::new());
        PLACED.with(self.thread, |placed| {
            placed.clear();
            placed.extend(self.cards().map(|card| {
                let [x, y, z, _] = card.place().to_array();
                let (x, y, z) = (eye[0] - x, eye[1] - y, eye[2] - z);
                Placed { key: ((z * z + y * y) + x * x) * sign, card: card.native }
            }));
            let arranged = order(placed);
            if let (Arranged::Changed, [first, .., last]) = (arranged, &placed[..]) {
                let list = self.list();
                // SAFETY: the list's own particles, each once (nobody can copy a Placed), on the thread that owns the list.
                unsafe {
                    for pair in placed.windows(2) {
                        pair[0].card.set_next(Some(pair[1].card));
                    }
                    last.card.set_next(None);
                    list.set_first(Some(first.card));
                    list.set_last(Some(last.card));
                }
            }
            arranged
        })
    }

    /// The right, up and normal of one of its cards, as the game's own function makes them (0x1649F0).
    pub fn native_basis(&self, card: Card<'_>, view: &View) -> [f32x4; 3] {
        let mut basis = [[0.0f32; 4]; 4];
        let ([up_x, up_y, up_z], [right_x, right_y, right_z]) = (view.up, view.right);
        // SAFETY: a live emitter and a live card of it, a float3 and room for a matrix; it keeps none of them.
        unsafe {
            raw::engine_card_basis(view.eye.as_ptr(), Some(self.native), basis.as_mut_ptr().cast(), Some(card.native),
                                   up_x, up_y, up_z, right_x, right_y, right_z);
        }
        let [right, up, normal, _] = basis.map(f32x4::from_array);
        [right, up, normal]
    }
}

/// A particle in the order of an emitter's. No copies: an order of them has each once.
pub struct Placed {
    pub key: f32,
    card: raw::BaseParticle,
}

// SAFETY: only `arrange` reads the particle, on the thread it just collected it on; the Vec between calls is empty of
// any that is read.
unsafe impl Send for Placed {}

/// What an order came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arranged {
    /// They stood so already.
    Kept,
    /// They are to be linked so.
    Changed,
    /// Not for us to say: they stay as they were.
    Undecided,
}

/// A live particle that is drawn as a card.
#[derive(Clone, Copy)]
pub struct Card<'t> {
    native: raw::BaseParticle,
    _thread: &'t Thread,
}

/// The live particles of an emitter.
pub struct Cards<'t> {
    next: Option<Card<'t>>,
}

impl<'t> Iterator for Cards<'t> {
    type Item = Card<'t>;

    #[inline(always)]
    fn next(&mut self) -> Option<Card<'t>> {
        let card = self.next?;
        // SAFETY: a live particle of the list, which no one changes during the walk.
        self.next = unsafe { card.native.next() }.map(|native| Card { native, _thread: card._thread });
        Some(card)
    }
}

impl Card<'_> {
    /// Four floats of it from a field on.
    #[inline(always)]
    fn four(&self, field: impl FnOnce(raw::BaseParticle) -> *mut f32) -> f32x4 {
        // SAFETY: a live particle, and every field asked for below has four floats of the particle after it.
        unsafe { field(self.native).cast::<f32x4>().read_unaligned() }
    }

    #[inline(always)]
    pub fn color(&self) -> f32x4 {
        // SAFETY: a field of a live particle.
        self.four(|card| unsafe { card.color() })
    }

    /// Where it is; the fourth is none of it.
    #[inline(always)]
    pub fn place(&self) -> f32x4 {
        // SAFETY: as color.
        self.four(|card| unsafe { card.shown_position() })
    }

    /// Where it was a tick before; the fourth is none of it.
    #[inline(always)]
    pub fn before(&self) -> f32x4 {
        // SAFETY: as color.
        self.four(|card| unsafe { card.shown_before() })
    }

    /// Its width and height; the others are none of them.
    #[inline(always)]
    pub fn size(&self) -> f32x4 {
        // SAFETY: as color.
        self.four(|card| unsafe { card.size_now() })
    }

    /// Radians.
    #[inline(always)]
    pub fn turn(&self) -> f32 {
        // SAFETY: as color.
        unsafe { read(self.native.rotation()) }
    }

    /// The distances it is clear under, itself from, itself to and clear over.
    #[inline(always)]
    pub fn fades(&self) -> [f32; 4] {
        // SAFETY: as color: the four lie together.
        unsafe { floats(self.native.near_clear()) }
    }

    /// The image of its texture and the one it goes to.
    #[inline(always)]
    pub fn images(&self) -> [f32; 2] {
        // SAFETY: as color: the two lie together.
        unsafe { floats(self.native.image()) }
    }

    /// Its age, its life's length and the length of a round of it.
    pub fn life(&self) -> [f32; 3] {
        // SAFETY: as color.
        unsafe { [read(self.native.lifetime()), read(self.native.duration()), read(self.native.lifetime_cycle())] }
    }
}

/// The camera the cards are drawn for, and what moves them all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub eye: [f32; 3],
    pub up: [f32; 3],
    pub right: [f32; 3],
    pub offset: [f32; 3],
}

impl View {
    /// # Safety
    /// The arguments of the call that draws the cards, in its live frame.
    unsafe fn of(arguments: raw::CardArguments) -> View {
        // SAFETY: this function's contract: four float3, two of them where the caller has them.
        unsafe {
            View {
                eye: floats(arguments.eye()),
                up: floats(arguments.up()),
                right: floats(arguments.right()),
                offset: floats(arguments.offset()),
            }
        }
    }
}

/// Where the vertices and the indices of the cards that were counted go. It is the graphics card's memory: written front
/// to back, never read.
pub struct Room<'t> {
    pub vertices: &'t mut [f32],
    pub indices: &'t mut [u16],
}

/// Four vertices and two triangles.
pub const CORNERS: usize = 4;
pub const INDICES: usize = 6;

impl Room<'_> {
    /// # Safety
    /// What the two locks of `index_count` indices and their cards' vertices of `floats` floats gave, not unlocked yet.
    unsafe fn of(vertices: Option<raw::CardVertices>, floats: usize, indices: *mut u8, index_count: u32) -> Self {
        let cards = index_count as usize / INDICES;
        let vertices = vertices.expect("cards: a vertex buffer's lock");
        assert!(!indices.is_null(), "cards: an index buffer's lock");
        // SAFETY: this function's contract; both are aligned for what they hold, as every offset the locks give is.
        unsafe {
            Room {
                vertices: core::slice::from_raw_parts_mut(vertices.floats(), cards * CORNERS * floats),
                indices: core::slice::from_raw_parts_mut(indices.cast(), cards * INDICES),
            }
        }
    }
}

/// `particles.build_sprites`: an emitter without images, `floats_each` a vertex.
pub fn sprites<'c>(ctx: &'c Context<'_>, floats_each: usize) -> (CardEmitter<'c>, View, Room<'c>) {
    use site::particles_build_sprites as at;
    // SAFETY: after render_sprites' two locks: the live emitter it draws, its own frame with its arguments, and what the
    // locks gave, which it unlocks after the hook.
    unsafe {
        let emitter = CardEmitter::from_raw(ctx.thread(), at::emitter(ctx)).expect("cards: whose");
        let frame = at::frame(ctx).expect("cards: a frame");
        let room = Room::of(at::vertices(ctx), floats_each, frame.indices(), read(frame.index_count()));
        (emitter, View::of(frame.arguments()), room)
    }
}

/// `particles.build_sub_images`: an emitter whose texture is cut into images.
pub fn sub_images<'c>(ctx: &'c Context<'_>, floats_each: usize) -> (CardEmitter<'c>, View, Room<'c>, SubImages) {
    use site::particles_build_sub_images as at;
    // SAFETY: as sprites, in render_subuv_sprites.
    unsafe {
        let emitter = CardEmitter::from_raw(ctx.thread(), at::emitter(ctx)).expect("cards: whose");
        let frame = at::frame(ctx).expect("cards: a frame");
        let room = Room::of(at::vertices(ctx), floats_each, frame.indices(), read(frame.index_count()));
        (emitter, View::of(frame.arguments()), room, emitter.sub_images())
    }
}
