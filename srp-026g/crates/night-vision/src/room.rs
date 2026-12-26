//! Whether the player's place is shut in. A room has no dark sky and no dark distance, so the tube takes less there
//! ([`Room::share`] goes to the picture's shader). It is judged from the place itself, by rays round the eye into the
//! level, never from the picture: what one looks at, or what crosses the view, changes nothing. The share moves to what
//! the rays say at an even pace.

/// The place is looked at again after so long.
pub const LOOK_MS: u32 = 100;
/// So long the picture takes from the open to wholly shut in, and back.
pub const EASE_MS: u32 = 700;
/// An eye that is further from where it was at the last frame has not walked there: its place is taken as it is.
const JUMP_M: f32 = 5.0;
/// Nor is a place eased from that was last seen so long ago.
const STALE_MS: u32 = 1000;

/// A ray from the eye into the level: a unit direction and how far it looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub direction: [f32; 3],
    pub length_m: f32,
}

const UP_M: f32 = 25.0;
const ROUND_M: f32 = 30.0;
// cosines and sines of the rise and of 45 degrees
const RISE_55: (f32, f32) = (0.573_576, 0.819_152);
const RISE_8: (f32, f32) = (0.990_268, 0.139_173);
const DIAGONAL: f32 = core::f32::consts::FRAC_1_SQRT_2;
const ROUND: [(f32, f32); 8] = [
    (1.0, 0.0),
    (DIAGONAL, DIAGONAL),
    (0.0, 1.0),
    (-DIAGONAL, DIAGONAL),
    (-1.0, 0.0),
    (-DIAGONAL, -DIAGONAL),
    (0.0, -1.0),
    (DIAGONAL, -DIAGONAL),
];

const fn fan(rise: (f32, f32), around: (f32, f32), length_m: f32) -> Ray {
    Ray {
        direction: [rise.0 * around.0, rise.1, rise.0 * around.1],
        length_m,
    }
}

/// The rays for a roof: straight up, and eight steeply up all round.
pub const ROOF: [Ray; 9] = {
    let mut rays = [Ray {
        direction: [0.0, 1.0, 0.0],
        length_m: UP_M,
    }; 9];
    let mut at = 0;
    while at < ROUND.len() {
        rays[at + 1] = fan(RISE_55, ROUND[at], UP_M);
        at += 1;
    }
    rays
};

/// The rays for walls: eight a little up all round, over the ground's small rises.
pub const WALLS: [Ray; 8] = {
    let mut rays = [Ray {
        direction: [1.0, 0.0, 0.0],
        length_m: ROUND_M,
    }; 8];
    let mut at = 0;
    while at < ROUND.len() {
        rays[at] = fan(RISE_8, ROUND[at], ROUND_M);
        at += 1;
    }
    rays
};

/// How far a place is shut in, 0 to 1, by how many of the [`ROOF`] and [`WALLS`] rays meet the level. It takes both:
/// a bank or a wall beside one in the open is no room, nor is a roof on posts.
pub fn shut_in(met: impl Fn(&Ray) -> bool) -> f32 {
    let share =
        |rays: &[Ray]| rays.iter().filter(|ray| met(ray)).count() as f32 / rays.len() as f32;
    smoothstep(0.45, 0.85, share(&ROOF)) * smoothstep(0.35, 0.75, share(&WALLS))
}

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The place round the eye, as it was last seen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    share: f32,
    wanted: f32,
    eye: [f32; 3],
    at: u32,
    looked: u32,
}

/// How far the player's place is shut in, over time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Room(Option<Seen>);

impl Room {
    /// The frame at `now` is seen from `eye`; `look` judges the place ([`shut_in`]) and is asked every [`LOOK_MS`].
    #[must_use]
    pub fn step(self, eye: [f32; 3], now: u32, look: impl FnOnce() -> f32) -> Room {
        let near = |was: [f32; 3]| {
            was.iter()
                .zip(eye)
                .map(|(a, b)| (a - b) * (a - b))
                .sum::<f32>()
                <= JUMP_M * JUMP_M
        };
        let Some(seen) = self
            .0
            .filter(|seen| now.wrapping_sub(seen.at) <= STALE_MS && near(seen.eye))
        else {
            let share = look();
            return Room(Some(Seen {
                share,
                wanted: share,
                eye,
                at: now,
                looked: now,
            }));
        };
        let (wanted, looked) = if now.wrapping_sub(seen.looked) >= LOOK_MS {
            (look(), now)
        } else {
            (seen.wanted, seen.looked)
        };
        let step = now.wrapping_sub(seen.at) as f32 / EASE_MS as f32;
        let share = seen.share + (wanted - seen.share).clamp(-step, step);
        Room(Some(Seen {
            share,
            wanted,
            eye,
            at: now,
            looked,
        }))
    }

    /// 0 in the open, 1 in a room.
    pub fn share(self) -> f32 {
        self.0.map_or(0.0, |seen| seen.share)
    }
}

/// The shader's one number for the grain's seed, a frame with sights' marks and the room's share
/// (`night_vision.ps` takes it apart). Without the marks it is under 1, as ever. The seed is one of 61 and the share
/// sits between a quarter and three quarters of the seed's step: a number with no share in it reads as the open.
pub fn seed_marks_room(frame: u32, marks: bool, room: f32) -> f32 {
    let step = (frame % 61) as f32 + 0.25 + 0.5 * room.clamp(0.0, 1.0);
    step / 61.0 + if marks { 1.0 } else { 0.0 }
}

#[cfg(test)]
mod tests;
