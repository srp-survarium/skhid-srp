//! What moves: what may stand before glass in a look and not in the frame that uses its answer.
//!
//! A look (`look`) finds glass hidden by the picture it has, and its answer is used some frames
//! later. What stands still hides the same glass then, from the steps it answers for; a person, a
//! door or a crate need not. Every change of a model of the scene comes through the render thread
//! as an event: the game moves it, its bones are posed, it is taken out. So:
//!
//! - what has moved of late hides nothing in the look: it is told each one's place
//!   ([`Moving::covers`]), and glass behind one can show;
//! - what stood still in the look and moves or goes after it leaves its place: glass there can show
//!   from that very frame on, until the next answer ([`Moving::left_since`]).
//!
//! Both only ever add to where glass can show.

#![forbid(unsafe_code)]

/// A model of the scene, by its address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelId(pub u32);

/// A world box: min x, y, z, max x, y, z.
pub type Box6 = [f32; 6];

/// How many frames a model that was changed counts as moving: a pose every other frame is one motion.
const RESTS: u32 = 4;
/// The most models that move at once: past them every answer is dropped ([`Left::Unknown`]).
const MODELS: usize = 64;

#[derive(Clone, Copy, Debug)]
struct Mover {
    model: ModelId,
    /// The first frame of this motion, and the last.
    since: u32,
    last: u32,
    bounds: Box6,
    /// All it was in since, until it has moved longer than an answer is used.
    left: Box6,
}

/// The models that move, and the places left by those that began to.
pub struct Moving {
    frame: u32,
    movers: [Option<Mover>; MODELS],
    /// The last frame with more than fit.
    lost: Option<u32>,
}

/// The places left since a look, as far as they are known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Left<T> {
    Places(T),
    Unknown,
}

fn joined(a: &Box6, b: &Box6) -> Box6 {
    core::array::from_fn(|k| if k < 3 { a[k].min(b[k]) } else { a[k].max(b[k]) })
}

impl Moving {
    pub const NONE: Moving = Moving { frame: 0, movers: [None; MODELS], lost: None };

    /// The frame being drawn, by a count of its own.
    pub fn frame(&self) -> u32 {
        self.frame
    }

    /// The frame's changes have all come and it is drawn: the next is another's.
    /// `lasts`: the most frames an answer is used after its look.
    pub fn next_frame(&mut self, lasts: u32) {
        self.frame = self.frame.wrapping_add(1);
        let age = |of: u32| self.frame.wrapping_sub(of);
        // One that rests is kept while an answer from before its motion can be in use.
        for place in &mut self.movers {
            if place.is_some_and(|mover| age(mover.last) > lasts + RESTS) {
                *place = None;
            }
        }
        if self.lost.is_some_and(|lost| age(lost) > lasts) {
            self.lost = None;
        }
    }

    /// A model that the frames before drew at `was` is at `now`, or in the scene no more.
    pub fn changed(&mut self, model: ModelId, was: &Box6, now: Option<&Box6>) {
        let frame = self.frame;
        let known = self.movers.iter_mut().flatten().find(|mover| mover.model == model);
        if let Some(mover) = known {
            if frame.wrapping_sub(mover.last) > RESTS {
                mover.since = frame;
                mover.left = *was;
            }
            mover.left = joined(&mover.left, was);
            mover.bounds = *now.unwrap_or(was);
            mover.last = frame;
            return;
        }
        let new = Mover { model, since: frame, last: frame, bounds: *now.unwrap_or(was), left: *was };
        match self.movers.iter_mut().find(|place| place.is_none()) {
            Some(place) => *place = Some(new),
            None => self.lost = Some(frame),
        }
    }

    /// A model that [`changed`](Self::changed) this frame is there.
    pub fn placed(&mut self, model: ModelId, now: &Box6) {
        let frame = self.frame;
        if let Some(mover) = self.movers.iter_mut().flatten().find(|mover| mover.model == model && mover.last == frame) {
            mover.bounds = *now;
        }
    }

    /// Where the things are that hide nothing in a look of this frame.
    pub fn covers(&self) -> impl Iterator<Item = &Box6> {
        self.movers.iter().flatten().filter(|mover| self.frame.wrapping_sub(mover.last) <= RESTS).map(|mover| &mover.bounds)
    }

    /// The places left since the look of frame `asked` by what stood still in it.
    pub fn left_since(&self, asked: u32) -> Left<impl Iterator<Item = &Box6> + Clone> {
        let after = move |of: u32| (of.wrapping_sub(asked) as i32) > 0;
        if self.lost.is_some_and(after) {
            return Left::Unknown;
        }
        Left::Places(self.movers.iter().flatten().filter(move |mover| after(mover.since)).map(|mover| &mover.left))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LASTS: u32 = 16;

    fn at(x: f32) -> Box6 {
        [x, 0.0, 0.0, x + 1.0, 2.0, 1.0]
    }

    fn left(moving: &Moving, asked: u32) -> Vec<Box6> {
        match moving.left_since(asked) {
            Left::Places(places) => places.copied().collect(),
            Left::Unknown => panic!("few models"),
        }
    }

    #[test]
    fn what_begins_to_move_leaves_its_place_and_then_hides_nothing() {
        let mut moving = Moving::NONE;
        let door = ModelId(1);
        moving.next_frame(LASTS);
        let before = moving.frame();
        assert_eq!((moving.covers().count(), left(&moving, before).len()), (0, 0));
        moving.next_frame(LASTS);
        moving.changed(door, &at(0.0), Some(&at(0.5)));
        // From this frame on, for a look of the one before; not for one of this frame, which has it as moving.
        assert_eq!(left(&moving, before), [at(0.0)]);
        assert_eq!(left(&moving, moving.frame()).len(), 0);
        assert_eq!(moving.covers().copied().collect::<Vec<_>>(), [at(0.5)]);
        let look = moving.frame();
        moving.next_frame(LASTS);
        moving.changed(door, &at(0.5), Some(&at(1.0)));
        // The older look needs both places, the newer none.
        assert_eq!(left(&moving, before), [[0.0, 0.0, 0.0, 1.5, 2.0, 1.0]]);
        assert_eq!(left(&moving, look).len(), 0);
    }

    #[test]
    fn what_rested_begins_again() {
        let mut moving = Moving::NONE;
        moving.changed(ModelId(1), &at(0.0), Some(&at(1.0)));
        for _ in 0..RESTS + 2 {
            moving.next_frame(LASTS);
        }
        assert_eq!(moving.covers().count(), 0);
        let look = moving.frame();
        moving.next_frame(LASTS);
        moving.changed(ModelId(1), &at(1.0), None);
        assert_eq!(left(&moving, look), [at(1.0)]);
        // Forgotten once no answer from before it is in use.
        for _ in 0..LASTS + RESTS + 2 {
            moving.next_frame(LASTS);
        }
        assert!(moving.movers.iter().all(Option::is_none));
    }

    #[test]
    fn more_than_fit_is_not_known() {
        let mut moving = Moving::NONE;
        let look = moving.frame();
        moving.next_frame(LASTS);
        (0..=MODELS as u32).for_each(|k| moving.changed(ModelId(k), &at(k as f32), None));
        assert!(matches!(moving.left_since(look), Left::Unknown));
        assert!(matches!(moving.left_since(moving.frame()), Left::Places(_)));
    }
}
