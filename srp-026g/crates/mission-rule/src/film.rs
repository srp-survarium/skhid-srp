//! What a shot says beyond where its camera is and what it looks at: how it starts and stops, what its lens does
//! when, what is sharp, the lamp that is the shot's own and how loud the scene's sounds are. Every part has a value
//! that says nothing ([`Film::default`]), and a shot that says nothing else is filmed well.
//!
//! All of it is for the picture and the ear of a game: nothing here is in the world.

use crate::command::PointRow;
use crate::shots::Beside;

/// A time of a shot, in tenths of a second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tenths(pub u8);

impl Tenths {
    const STEP_MS: u32 = 100;

    /// The nearest to `seconds`; none below 0 or beyond what a byte can say (25.5 s).
    pub fn of(seconds: f32) -> Option<Tenths> {
        let tenths = seconds * 10.0 + 0.5;
        (0.0..256.0).contains(&tenths).then_some(Tenths(tenths as u8))
    }

    pub fn ms(self) -> u32 {
        u32::from(self.0) * Self::STEP_MS
    }
}

/// Where a camera's way is soft: it starts from rest, it comes to rest, both or neither. A move that goes on
/// through a cut is soft at one end alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ease {
    #[default]
    Both,
    In,
    Out,
    Running,
}

/// Whether the camera breathes as one that a man holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Breath {
    /// Near a man alone.
    #[default]
    Near,
    Still,
    Held,
}

/// How soft what is not in focus is: how wide the lens is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Soft {
    #[default]
    Usual,
    /// Everything sharp.
    Sharp,
    Less,
    More,
}

/// What is in focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Focus {
    /// The eyes of the man whom the shot looks at, else the point that it looks at.
    #[default]
    Look,
    /// The eyes of the man whom the camera is with ([`Men::followed`](crate::Men)).
    Followed,
    /// The eyes of the man whom the shot looks at, or is to focus on beside its look ([`Men::looked_at`](crate::Men)).
    LookedAt,
    /// A point of the match.
    Point(PointRow),
}

/// Where the lamp of a shot stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LampAt {
    /// At a point of the match.
    Point(PointRow),
    /// By the man whom the camera is with, turned with him.
    Followed(Beside),
    /// By the man whom the shot looks at.
    LookedAt(Beside),
}

/// A small lamp that belongs to a shot, without shadows: it stands for a source that the picture names (a fire, a
/// lamp, the moon), so that a face is not lost in black.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lamp {
    pub at: LampAt,
    /// The colour, red, green and blue as a screen says them.
    pub colour: [u8; 3],
    /// Its strength, in twentieths: 20 is a plain lamp.
    pub strength: u8,
    /// Beyond this it lights nothing, in tenths of a metre.
    pub radius: u8,
    /// When it comes on; 0: it is on as the shot begins.
    pub on: Tenths,
    /// When it goes out; 0: it stays on.
    pub off: Tenths,
    /// How long it takes to come on and to go out.
    pub fade: Tenths,
    /// Where it has come to by the shot's end, if it moves.
    pub to: Option<PointRow>,
}

impl Lamp {
    pub const PLAIN: u8 = 20;
    /// The row that says that a lamp stands still: none of a table of points.
    const STAYS: u16 = u16::MAX;

    pub fn strength(self) -> f32 {
        f32::from(self.strength) / f32::from(Self::PLAIN)
    }

    pub fn radius_m(self) -> f32 {
        f32::from(self.radius) * 0.1
    }
}

/// How loud a scene's sounds are while a shot is shown, each in hundredths of what the player has set: 100 leaves
/// it as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mix {
    pub music: u8,
    /// Everything of the game: wind, fire, steps, guns, and what people say.
    pub world: u8,
}

impl Mix {
    pub const AS_IT_IS: Mix = Mix { music: 100, world: 100 };
    pub const MOST: u8 = 100;
}

impl Default for Mix {
    fn default() -> Self {
        Mix::AS_IT_IS
    }
}

/// The part of a row of the table of shots that makes it a film's shot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Film {
    pub ease: Ease,
    pub breath: Breath,
    pub soft: Soft,
    /// The focus at the shot's beginning, and what it passes to, if it does.
    pub focus: Focus,
    pub then: Option<Focus>,
    /// When the focus begins to pass, and how long it takes.
    pub then_at: Tenths,
    pub then_over: Tenths,
    /// When the lens begins to change and how long it takes; 0 and 0 for the whole shot.
    pub zoom_at: Tenths,
    pub zoom_for: Tenths,
    pub lamp: Option<Lamp>,
    pub mix: Mix,
}

/// The kinds of a focus and of a lamp's place, as their bytes say them.
const LOOK: u8 = 0;
const FOLLOWED: u8 = 1;
const LOOKED_AT: u8 = 2;
const POINT: u8 = 3;
/// Said where there is no second focus, or no lamp.
const NONE: u8 = 7;

impl Film {
    /// The bytes of a film's part: the ways of it (1: ease 2 bits, breath 2, softness 2), the two focuses (1: 3 bits
    /// each, the second 7 for none) with the rows of their points (2 each), the four times (1 each), the mix (2),
    /// the lamp's kind (1) and its place (3), colour (3), strength and radius, when it comes on, goes out and how
    /// long that takes (3), the row of the point that it moves to (2).
    pub(crate) const BYTES: usize = 1 + 1 + 4 + 4 + 2 + 1 + 3 + 5 + 3 + 2;

    pub(crate) fn encode(&self) -> [u8; Film::BYTES] {
        let ease = match self.ease {
            Ease::Both => 0,
            Ease::In => 1,
            Ease::Out => 2,
            Ease::Running => 3,
        };
        let breath = match self.breath {
            Breath::Near => 0,
            Breath::Still => 1,
            Breath::Held => 2,
        };
        let soft = match self.soft {
            Soft::Usual => 0,
            Soft::Sharp => 1,
            Soft::Less => 2,
            Soft::More => 3,
        };
        let focus = |focus: Option<Focus>| match focus {
            None => (NONE, 0),
            Some(Focus::Look) => (LOOK, 0),
            Some(Focus::Followed) => (FOLLOWED, 0),
            Some(Focus::LookedAt) => (LOOKED_AT, 0),
            Some(Focus::Point(point)) => (POINT, point.get()),
        };
        let [(first, first_row), (then, then_row)] = [focus(Some(self.focus)), focus(self.then)];
        let (kind, place) = match self.lamp.map(|lamp| lamp.at) {
            None => (NONE, [0; 3]),
            Some(LampAt::Point(point)) => {
                let [low, high] = point.get().to_le_bytes();
                (POINT, [low, high, 0])
            }
            Some(LampAt::Followed(beside)) => (FOLLOWED, beside.bytes()),
            Some(LampAt::LookedAt(beside)) => (LOOKED_AT, beside.bytes()),
        };
        let [red, green, blue, strength, radius] = self.lamp.map_or([0; 5], |lamp| {
            let [red, green, blue] = lamp.colour;
            [red, green, blue, lamp.strength, lamp.radius]
        });
        let [on, off, fade] = self.lamp.map_or([0; 3], |lamp| [lamp.on.0, lamp.off.0, lamp.fade.0]);
        let stays = |lamp: Lamp| lamp.to.map_or(Lamp::STAYS, PointRow::get);
        let [to_low, to_high] = self.lamp.map_or(0, stays).to_le_bytes();
        let [a, b] = first_row.to_le_bytes();
        let [c, d] = then_row.to_le_bytes();
        let Mix { music, world } = self.mix;
        [
            ease | breath << 2 | soft << 4,
            first | then << 3,
            a,
            b,
            c,
            d,
            self.then_at.0,
            self.then_over.0,
            self.zoom_at.0,
            self.zoom_for.0,
            music,
            world,
            kind,
            place[0],
            place[1],
            place[2],
            red,
            green,
            blue,
            strength,
            radius,
            on,
            off,
            fade,
            to_low,
            to_high,
        ]
    }

    /// None: no film's part has these bytes.
    pub(crate) fn decode(bytes: &[u8; Film::BYTES]) -> Option<Film> {
        let &[ways, focuses, a, b, c, d, then_at, then_over, zoom_at, zoom_for, music, world, kind, p, q, r, red, green, blue, strength, radius, on, off, fade, to_low, to_high] =
            bytes;
        let ease = [Ease::Both, Ease::In, Ease::Out, Ease::Running][usize::from(ways & 3)];
        let breath = *[Breath::Near, Breath::Still, Breath::Held].get(usize::from(ways >> 2 & 3))?;
        let soft = [Soft::Usual, Soft::Sharp, Soft::Less, Soft::More][usize::from(ways >> 4 & 3)];
        let focus = |kind: u8, row: [u8; 2]| match kind {
            NONE => Some(None),
            LOOK => Some(Some(Focus::Look)),
            FOLLOWED => Some(Some(Focus::Followed)),
            LOOKED_AT => Some(Some(Focus::LookedAt)),
            POINT => PointRow::new(u16::from_le_bytes(row)).map(|row| Some(Focus::Point(row))),
            _ => None,
        };
        let at = match kind {
            NONE => None,
            POINT => Some(LampAt::Point(PointRow::new(u16::from_le_bytes([p, q]))?)),
            FOLLOWED => Some(LampAt::Followed(Beside::of_bytes([p, q, r]))),
            LOOKED_AT => Some(LampAt::LookedAt(Beside::of_bytes([p, q, r]))),
            _ => return None,
        };
        let film = Film {
            ease,
            breath,
            soft,
            focus: focus(focuses & 7, [a, b])??,
            then: focus(focuses >> 3, [c, d])?,
            then_at: Tenths(then_at),
            then_over: Tenths(then_over),
            zoom_at: Tenths(zoom_at),
            zoom_for: Tenths(zoom_for),
            lamp: at.map(|at| Lamp {
                at,
                colour: [red, green, blue],
                strength,
                radius,
                on: Tenths(on),
                off: Tenths(off),
                fade: Tenths(fade),
                to: PointRow::new(u16::from_le_bytes([to_low, to_high])),
            }),
            mix: Mix { music, world },
        };
        let loudest = music.max(world);
        (loudest <= Mix::MOST && film.encode() == *bytes).then_some(film)
    }

    /// Whether it asks the man whom the camera is with, or the one whom the shot looks at.
    pub(crate) fn asks_the_followed(&self) -> bool {
        let lamp = matches!(self.lamp, Some(Lamp { at: LampAt::Followed(_), .. }));
        lamp || self.focuses().any(|focus| focus == Focus::Followed)
    }

    pub(crate) fn asks_the_looked_at(&self) -> bool {
        let lamp = matches!(self.lamp, Some(Lamp { at: LampAt::LookedAt(_), .. }));
        lamp || self.focuses().any(|focus| focus == Focus::LookedAt)
    }

    /// The points that it names.
    pub(crate) fn points(&self) -> impl Iterator<Item = PointRow> {
        let lamp = match self.lamp {
            Some(Lamp { at: LampAt::Point(point), .. }) => Some(point),
            _ => None,
        };
        let focused = self.focuses().filter_map(|focus| match focus {
            Focus::Point(point) => Some(point),
            _ => None,
        });
        lamp.into_iter().chain(self.lamp.and_then(|lamp| lamp.to)).chain(focused)
    }

    fn focuses(&self) -> impl Iterator<Item = Focus> {
        core::iter::once(self.focus).chain(self.then)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shots::Height;

    #[test]
    fn its_bytes_say_it_again() {
        let point = PointRow::new(7).unwrap();
        let beside = Beside::of(1.0, -0.5, Height::of(2.0).unwrap()).unwrap();
        let lamp = Lamp {
            at: LampAt::LookedAt(beside),
            colour: [255, 140, 60],
            strength: 30,
            radius: 35,
            on: Tenths(5),
            off: Tenths(30),
            fade: Tenths(3),
            to: Some(point),
        };
        let film = Film {
            ease: Ease::Out,
            breath: Breath::Held,
            soft: Soft::More,
            focus: Focus::Point(point),
            then: Some(Focus::Followed),
            then_at: Tenths::of(2.5).unwrap(),
            then_over: Tenths(6),
            zoom_at: Tenths(10),
            zoom_for: Tenths(20),
            lamp: Some(lamp),
            mix: Mix { music: 40, world: 70 },
        };
        for film in [Film::default(), film] {
            assert_eq!(Film::decode(&film.encode()), Some(film));
        }
        assert!(film.asks_the_followed() && film.asks_the_looked_at());
        assert_eq!(film.points().collect::<std::vec::Vec<_>>(), [point, point]);
    }

    #[test]
    fn bytes_that_say_nothing_right_are_refused() {
        let good = Film::default().encode();
        for (at, byte) in [(0, 0b1100), (1, 5), (1, NONE), (11, 101), (12, 6), (20, 1)] {
            let mut bad = good;
            bad[at] = byte;
            assert_eq!(Film::decode(&bad), None, "byte {at} = {byte}");
        }
    }
}
