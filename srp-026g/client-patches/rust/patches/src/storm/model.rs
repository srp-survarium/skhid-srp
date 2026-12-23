//! The Storm's course over a match's last minutes, and what each moment of
//! it does to the frame's picture and sound (docs/notes/storm.md). Plain
//! arithmetic on values: no engine, no clock of its own.

use core::num::NonZeroU32;

use ::ragdoll::math::{clamp, sin_cos};

use crate::vostok::MatchClock;
use crate::vostok::memory::fmix32;

/// The sky starts to turn with this much of the match left, ms.
pub const GATHERS_MS: u32 = 120 * 1000;
/// The storm's front is over the map from here, ms before the end.
const FRONT_MS: u32 = 30_000;
/// The blast at the match's end, ms.
pub const BLAST_MS: u32 = 5_000;

/// Where the storm is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Course {
    /// No storm: before the match, or its end still far.
    Calm,
    /// The sky turns crimson, thunder far away.
    Gathering { left_ms: u32 },
    /// Over the map: lightning near, the clouds dark red.
    Front { left_ms: u32 },
    /// The time ran out `for_ms` ago.
    Blast { for_ms: u32 },
    /// The storm has passed over: the crimson stays behind the results.
    Aftermath,
}

impl Course {
    /// With `left_ms` of the match still to play.
    pub fn before_the_end(left_ms: NonZeroU32) -> Course {
        match left_ms.get() {
            left_ms @ ..=FRONT_MS => Course::Front { left_ms },
            left_ms @ ..=GATHERS_MS => Course::Gathering { left_ms },
            _ => Course::Calm,
        }
    }

    /// The course a frame later: `clock` the match's now, `frame_ms` since
    /// the frame before. The blast plays only for one who was in the match as
    /// the time ran out; a join or a resync after that finds the aftermath.
    pub fn next(self, clock: MatchClock, frame_ms: u32) -> Course {
        match (clock, self) {
            (MatchClock::Pregame, _) => Course::Calm,
            (MatchClock::Playing { remaining_ms }, _) => Course::before_the_end(remaining_ms),
            (MatchClock::Finished, Course::Gathering { .. } | Course::Front { .. }) => Course::Blast { for_ms: 0 },
            (MatchClock::Finished, Course::Blast { for_ms }) => match for_ms.saturating_add(frame_ms) {
                for_ms @ ..BLAST_MS => Course::Blast { for_ms },
                _ => Course::Aftermath,
            },
            (MatchClock::Finished, Course::Calm | Course::Aftermath) => Course::Aftermath,
        }
    }

    /// The storm's own clock, ms from its first sign: what the strikes are
    /// timed by. None when there is nothing to hear.
    fn heard_at(self) -> Option<u32> {
        match self {
            Course::Calm | Course::Aftermath => None,
            Course::Gathering { left_ms } | Course::Front { left_ms } => Some(GATHERS_MS - left_ms),
            Course::Blast { for_ms } => Some(GATHERS_MS + for_ms),
        }
    }

    /// The frame's picture; `seed` the match's, the same in every game of it.
    pub fn picture(self, seed: u32) -> Option<Picture> {
        let flash = self.heard_at().map_or(0.0, |at| flash_at(seed, at));
        match self {
            Course::Calm => None,
            Course::Gathering { left_ms } => {
                let through = (GATHERS_MS - left_ms) as f32 / (GATHERS_MS - FRONT_MS) as f32;
                Some(Picture { crimson: GATHERED * smooth(through), dark: 0.0, flash, blur: None })
            }
            Course::Front { left_ms } => {
                let through = smooth((FRONT_MS - left_ms) as f32 / FRONT_MS as f32);
                Some(Picture { crimson: GATHERED + (1.0 - GATHERED) * through, dark: through, flash, blur: None })
            }
            Course::Blast { for_ms } => {
                let t = for_ms as f32 / BLAST_MS as f32;
                Some(Picture { crimson: 1.0, dark: 1.0, flash: flash.max(1.0 - clamp(t * 4.0, 0.0, 1.0)), blur: Some(Blur::at(t)) })
            }
            Course::Aftermath => Some(Picture { crimson: 1.0, dark: 1.0, flash: 0.0, blur: None }),
        }
    }
}

/// How crimson the sky is when the front comes.
const GATHERED: f32 = 0.6;

fn smooth(t: f32) -> f32 {
    let t = clamp(t, 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What a moment of the storm does to the picture, each 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    /// The turn of the sky, the fog and the light to crimson.
    pub crimson: f32,
    /// How dark the clouds are.
    pub dark: f32,
    /// A lightning's light on the clouds.
    pub flash: f32,
    pub blur: Option<Blur>,
}

/// The colour the storm turns to, at luminance 1: hue alone, so what it
/// tints is as bright as before.
const CRIMSON: [f32; 3] = [3.934, 0.216, 0.128];
const LUMINANCE: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// `color` turned to crimson by `amount`, its luminance kept.
pub fn turned(color: [f32; 3], amount: f32) -> [f32; 3] {
    let luminance: f32 = color.iter().zip(LUMINANCE).map(|(c, w)| c * w).sum();
    core::array::from_fn(|k| color[k] + (CRIMSON[k] * luminance - color[k]) * amount)
}

/// The blur of the developers' own storm danger (effect_storm.options,
/// `dangers.post_process`): its five key frames, played through and let go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blur {
    pub bloom_ratio: f32,
    pub channel_amount: f32,
    pub channel_power: f32,
    pub radial_amount: f32,
    pub radial_intensity: f32,
    pub radial_power: f32,
}

/// Its key frames at 0.5, 0.75 and 1 (all 0 up to 0.5).
const BLUR_KEYS: [Blur; 3] = [
    Blur::NONE,
    Blur { bloom_ratio: 0.3, channel_amount: 2.0, channel_power: 1.0, ..Blur::NONE },
    Blur { bloom_ratio: 0.3, channel_amount: 2.0, channel_power: 0.7, radial_amount: 2.5, radial_intensity: 6.0, radial_power: 0.9 },
];
/// The blast's part its danger takes to its height; the rest lets it go.
const BLUR_PEAK: f32 = 0.3;

impl Blur {
    const NONE: Blur = Blur { bloom_ratio: 0.0, channel_amount: 0.0, channel_power: 0.0, radial_amount: 0.0,
                              radial_intensity: 0.0, radial_power: 0.0 };

    fn between(a: Blur, b: Blur, t: f32) -> Blur {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Blur {
            bloom_ratio: mix(a.bloom_ratio, b.bloom_ratio),
            channel_amount: mix(a.channel_amount, b.channel_amount),
            channel_power: mix(a.channel_power, b.channel_power),
            radial_amount: mix(a.radial_amount, b.radial_amount),
            radial_intensity: mix(a.radial_intensity, b.radial_intensity),
            radial_power: mix(a.radial_power, b.radial_power),
        }
    }

    /// `t` of the blast through, 0 to 1.
    fn at(t: f32) -> Blur {
        let [start, middle, height] = BLUR_KEYS;
        if t >= BLUR_PEAK {
            return Blur::between(height, Blur::NONE, smooth((t - BLUR_PEAK) / (1.0 - BLUR_PEAK)));
        }
        let key = t / BLUR_PEAK * 2.0;
        if key < 1.0 { Blur::between(start, middle, key) } else { Blur::between(middle, height, key - 1.0) }
    }
}

/// A lightning: where and when, the same in every game of the match.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    /// Its flash, on the storm's clock.
    seen_ms: u32,
    away_m: f32,
    heading: f32,
    pub take: Take,
}

/// One of the thunder's sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Take(u8);

pub const TAKES: usize = 6;

impl Take {
    pub fn index(self) -> usize { usize::from(self.0) }
}

/// One strike in each of these stretches of the storm's clock.
const STRETCH_MS: u32 = 5_000;
/// The last one's flash: the blast's own.
const LAST_STRETCH: u32 = GATHERS_MS / STRETCH_MS;
const SOUND_M_PER_S: f32 = 340.0;
/// thunder.spl is silent past 500 m; a strike farther than `HEARD_M` is
/// played this far away, late by its true distance.
const HEARD_M: f32 = 280.0;

impl Strike {
    fn of(seed: u32, stretch: u32) -> Strike {
        let dice = fmix32(seed.wrapping_add(fmix32(stretch + 1)));
        let part = |shift: u32| (dice >> shift & 0xFF) as f32 / 255.0;
        let take = Take((dice >> 24) as u8 % TAKES as u8);
        let heading = part(16) * core::f32::consts::TAU;
        if stretch >= LAST_STRETCH {
            return Strike { seen_ms: GATHERS_MS, away_m: 60.0, heading, take };
        }
        // From 1.5 km as the storm gathers to 150 m under its front.
        let near = stretch as f32 / LAST_STRETCH as f32;
        let away_m = 1_500.0 - 1_350.0 * near + 150.0 * part(8);
        let seen_ms = stretch * STRETCH_MS + (part(0) * (STRETCH_MS - FLASH_MS) as f32) as u32;
        Strike { seen_ms, away_m, heading, take }
    }

    fn heard_ms(self) -> u32 { self.seen_ms + (self.away_m / SOUND_M_PER_S * 1000.0) as u32 }

    /// Where its sound comes from, from the listener.
    pub fn from(self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let (sin, cos) = sin_cos(self.heading);
        let away = self.away_m.min(HEARD_M);
        [x + sin * away, y + away * 0.3, z + cos * away]
    }

    /// Its light, 0 to 1, `ms` after the flash: two strokes.
    fn light(self, ms: u32) -> f32 {
        let stroke = |from: u32| ms.checked_sub(from).map_or(0.0, |ms| 1.0 - clamp(ms as f32 / STROKE_MS as f32, 0.0, 1.0));
        stroke(0).max(0.7 * stroke(SECOND_STROKE_MS)) * clamp(400.0 / self.away_m, 0.25, 1.0)
    }
}

const STROKE_MS: u32 = 180;
const SECOND_STROKE_MS: u32 = 240;
const FLASH_MS: u32 = STROKE_MS + SECOND_STROKE_MS;

/// The light of the lightning at `at` of the storm's clock.
fn flash_at(seed: u32, at: u32) -> f32 {
    let strike = Strike::of(seed, at / STRETCH_MS);
    at.checked_sub(strike.seen_ms).map_or(0.0, |ms| strike.light(ms))
}

/// The thunder that reaches the listener from `before` to `now`; none over
/// a jump of the clock (a join, a resync, a preview set anew).
pub fn thunder(seed: u32, before: Course, now: Course) -> impl Iterator<Item = Strike> {
    const JUMP_MS: u32 = 1_000;
    let span = match (before.heard_at(), now.heard_at()) {
        (Some(before), Some(now)) if now.wrapping_sub(before) <= JUMP_MS => before..now,
        _ => 0..0,
    };
    (0..=LAST_STRETCH).map(move |stretch| Strike::of(seed, stretch)).filter(move |strike| span.contains(&strike.heard_ms()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(left: u32) -> MatchClock {
        MatchClock::Playing { remaining_ms: NonZeroU32::new(left).unwrap() }
    }

    #[test]
    fn a_match_goes_through_every_phase() {
        let mut course = Course::Calm;
        let mut seen = vec![course];
        let clocks = (1..=2_600).rev().map(|tick| playing(tick * 50)).chain(core::iter::repeat_n(MatchClock::Finished, 200));
        for clock in clocks {
            course = course.next(clock, 50);
            if core::mem::discriminant(&course) != core::mem::discriminant(seen.last().unwrap()) { seen.push(course); }
        }
        assert_eq!(seen, [Course::Calm, Course::Gathering { left_ms: GATHERS_MS }, Course::Front { left_ms: FRONT_MS },
                          Course::Blast { for_ms: 0 }, Course::Aftermath]);
    }

    #[test]
    fn a_join_or_a_resync_lands_in_the_clocks_phase() {
        for from in [Course::Calm, Course::Gathering { left_ms: 90_000 }, Course::Aftermath] {
            assert_eq!(from.next(playing(12_000), 16), Course::Front { left_ms: 12_000 });
            assert_eq!(from.next(MatchClock::Pregame, 16), Course::Calm);
        }
        assert_eq!(Course::Calm.next(MatchClock::Finished, 16), Course::Aftermath);
    }

    /// Without its lightning the picture never jumps: the largest step a
    /// 50 ms tick makes is under half a percent.
    #[test]
    fn the_sky_turns_smoothly() {
        let mut last = 0.0;
        for tick in (1..=GATHERS_MS / 50).rev() {
            let now = Course::before_the_end(NonZeroU32::new(tick * 50).unwrap()).picture(7).unwrap();
            assert!((0.0..0.005).contains(&(now.crimson - last)), "{tick}: {last} {}", now.crimson);
            assert!(now.blur.is_none());
            last = now.crimson;
        }
        assert!(last > 0.99);
    }

    #[test]
    fn a_turned_colour_keeps_its_luminance() {
        let of = |c: [f32; 3]| c.iter().zip(LUMINANCE).map(|(c, w)| c * w).sum::<f32>();
        for color in [[1.0, 0.9, 0.7], [0.2, 0.4, 0.9], [3.0, 3.0, 3.0]] {
            for amount in [0.0, 0.5, 1.0] {
                assert!((of(turned(color, amount)) / of(color) - 1.0).abs() < 2e-3);
            }
        }
    }

    #[test]
    fn each_strike_is_heard_once_after_it_is_seen_and_a_jump_plays_none() {
        for seed in [0, 1, 0xDEAD_BEEF] {
            let mut heard = vec![];
            let mut before = Course::Gathering { left_ms: GATHERS_MS };
            for at in (17..GATHERS_MS + BLAST_MS).step_by(17) {
                let now = match GATHERS_MS.checked_sub(at).and_then(NonZeroU32::new) {
                    Some(left) => Course::before_the_end(left),
                    None => Course::Blast { for_ms: at - GATHERS_MS },
                };
                heard.extend(thunder(seed, before, now));
                before = now;
            }
            assert_eq!(heard.len() as u32, LAST_STRETCH + 1);
            assert!(heard.iter().all(|strike| strike.heard_ms() > strike.seen_ms));
            assert_eq!(thunder(seed, Course::Gathering { left_ms: 100_000 }, Course::Front { left_ms: 20_000 }).count(), 0);
            assert_eq!(thunder(seed, Course::Front { left_ms: 20_000 }, Course::Gathering { left_ms: 100_000 }).count(), 0);
        }
    }

    /// Its last key frame is the developers' and it is gone at the blast's end.
    #[test]
    fn the_blasts_blur_is_the_developers() {
        assert_eq!(Blur::at(0.0), Blur::NONE);
        assert_eq!(Blur::at(BLUR_PEAK), BLUR_KEYS[2]);
        assert_eq!(Blur::at(1.0), Blur::NONE);
    }
}
