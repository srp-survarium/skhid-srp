//! The players held and safe, and what they see meanwhile: their own picture, black, or a shot of a short
//! scene. The match server is the scene's clock: it says each shot as it begins, and lets the players go.
//!
//! Nobody is hurt while the players are held, and no key of theirs does anything; that is for the games to
//! give. What the camera of a shot does is a row of the match's table ([`Shot`](crate::Shot)).

use core::num::NonZeroU8;

use match_place::{PLACES, Place};

use crate::shots::{SHOTS, ShotRow};
use crate::squad::Stance;
use crate::state::{Fault, State};
use crate::tables::Tables;

/// How long a picture takes to go black, and to come back. The camera changes its place in the black for the next
/// shot once that is whole, so a black that hides anything lasts longer than this.
pub const FADE_MS: u32 = 700;

/// What the held players see.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct View {
    /// The picture is black, or on its way there.
    pub black: bool,
    /// None: each player's own picture. In the black: the shot that comes after it, at whose beginning the camera
    /// already waits.
    pub shot: Option<Showing>,
    /// A shot of the scene through each player's own eyes: his own picture, and the scene's still. Never with a
    /// shot of the table. In the black: that shot comes after it.
    pub eyes: bool,
}

/// A shot, as it is shown this time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Showing {
    pub shot: ShotRow,
    pub lasts: Lasts,
    pub men: Men,
}

/// The time over which a shot's camera makes its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lasts(NonZeroU8);

impl Lasts {
    const STEP_MS: u32 = 100;

    /// The nearest to `ms` that a command can say; none for less than half a step or more than there is.
    pub fn of_ms(ms: u32) -> Option<Lasts> {
        let steps = u8::try_from((ms + Self::STEP_MS / 2) / Self::STEP_MS).ok()?;
        NonZeroU8::new(steps).map(Lasts)
    }

    pub fn ms(self) -> u32 {
        u32::from(self.0.get()) * Self::STEP_MS
    }
}

/// Whom a shot is about, each where its row asks for a man: who is where is the match's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Men {
    pub followed: Option<Place>,
    pub looked_at: Option<Place>,
}

const SHOT_BITS: u32 = 7;
// a row and 1 stand in those bits
const _: () = assert!(SHOTS < 1 << SHOT_BITS);
const LASTS_BITS: u32 = 8;
const PLACE_BITS: u32 = 5;
/// Where a view's parts stand in its bits.
const SHOT_AT: u32 = 1;
const LASTS_AT: u32 = SHOT_AT + SHOT_BITS;
const FOLLOWED_AT: u32 = LASTS_AT + LASTS_BITS;
const LOOKED_AT_AT: u32 = FOLLOWED_AT + PLACE_BITS;

impl View {
    pub const OWN: View = View { black: false, shot: None, eyes: false };
    pub const BLACK: View = View { black: true, shot: None, eyes: false };
    pub const EYES: View = View { black: false, shot: None, eyes: true };

    /// The bits of a view: a command's and the world's.
    pub(crate) const BITS: u32 = LOOKED_AT_AT + PLACE_BITS;

    /// The black in the lowest bit; above it the shot's row and 1, how long, and each man's place and 1, 0 for none.
    /// A shot through the eyes has no row and no time, and 1 where the time stands.
    pub(crate) fn bits(self) -> u32 {
        let man = |place: Option<Place>| place.map_or(0, |place| u32::from(place.get()) + 1);
        let shot = self.shot.map_or(0, |Showing { shot, lasts, men }| {
            (u32::from(shot.get()) + 1) << SHOT_AT
                | u32::from(lasts.0.get()) << LASTS_AT
                | man(men.followed) << FOLLOWED_AT
                | man(men.looked_at) << LOOKED_AT_AT
        });
        u32::from(self.black) | shot | u32::from(self.eyes) << LASTS_AT
    }

    /// The view that has these [`bits`](Self::bits); none if no view has them.
    pub(crate) fn of(bits: u32) -> Option<View> {
        let part = |at: u32, size: u32| (bits >> at & ((1 << size) - 1)) as u8;
        let man = |at| match part(at, PLACE_BITS) {
            0 => Some(None),
            number => Place::new(number - 1).map(Some),
        };
        let shot = match part(SHOT_AT, SHOT_BITS) {
            0 => None,
            number => Some(Showing {
                shot: ShotRow::new(number - 1)?,
                lasts: Lasts(NonZeroU8::new(part(LASTS_AT, LASTS_BITS))?),
                men: Men { followed: man(FOLLOWED_AT)?, looked_at: man(LOOKED_AT_AT)? },
            }),
        };
        let eyes = shot.is_none() && part(LASTS_AT, LASTS_BITS) == 1;
        let view = View { black: bits & 1 == 1, shot, eyes };
        (view.bits() == bits).then_some(view)
    }

    /// Whether a scene's picture is shown: not each player's own, black or not.
    pub fn in_a_scene(self) -> bool {
        self != View::OWN
    }

    /// Whether the match has its shot, and it names a man where that one has a man and nowhere else.
    pub fn fits(self, tables: &Tables) -> bool {
        !(self.eyes && self.shot.is_some()) && self.shot.is_none_or(|Showing { shot, men, .. }| {
            tables.shot(shot).is_some_and(|row| {
                men.followed.is_some() == row.follows_a_man() && men.looked_at.is_some() == row.looks_at_a_man()
            })
        })
    }
}

/// Since when the players are held, and what they see since when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Held {
    pub(crate) begun: u32,
    pub(crate) view: View,
    pub(crate) since: u32,
}

impl State {
    /// The players are held from `now` on, or since before, and see `view`. What they already see goes on.
    pub(crate) fn hold(&mut self, tables: &Tables, now: u32, view: View) -> Result<(), Fault> {
        if !view.fits(tables) {
            return Err(Fault::NoShot);
        }
        self.held = Some(match self.held {
            Some(held) if held.view == view => held,
            Some(held) => Held { view, since: now, ..held },
            None => Held { begun: now, view, since: now },
        });
        Ok(())
    }

    /// The players are free. The time of those who lie stood still while they were held.
    pub(crate) fn go_on(&mut self, now: u32) {
        let Some(Held { begun, .. }) = self.held.take() else {
            return;
        };
        for stance in &mut self.squad.stances {
            if let Stance::Down { since, .. } = stance {
                *since += now.saturating_sub(begun.max(*since));
            }
        }
    }

    /// Whether the one at `place` is a player who is held.
    pub fn holds_still(&self, tables: &Tables, place: Place, now: u32) -> bool {
        (self.held.is_some() || self.blacked_out(place, now).is_some()) && !tables.bodies().contains(place)
    }

    /// What the held players see, and since when; none while they are free.
    pub fn view(&self) -> Option<(View, u32)> {
        self.held.map(|Held { view, since, .. }| (view, since))
    }

    /// Whether nobody of the mission is hurt now: its fight is over, or the players are held.
    pub fn harmless(&self) -> bool {
        self.fight_over() || self.held.is_some()
    }

    /// Whether the one at `place` is not hurt now: nobody is, or he is one of the bodies kept from harm.
    pub fn spares(&self, place: Place) -> bool {
        self.harmless() || self.guarded.contains(place)
    }
}

const _: () = assert!(PLACES < 1 << PLACE_BITS);

#[cfg(test)]
mod tests;
