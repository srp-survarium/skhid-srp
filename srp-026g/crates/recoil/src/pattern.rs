//! The lab's 0.69d pattern controller. One shot vector per step, in the
//! game's normalized view coordinates. The host and the game read the same
//! bank generated from the donor configuration by srp-lab-template.
#![forbid(unsafe_code)]

pub use super::Aim;
use super::{Fired, Game, GameTime};

pub const MAGIC: &[u8; 4] = b"P069";
pub const ZOOMS: usize = 8;
pub const HEADER: usize = (6 + 2 * ZOOMS) * 4;
pub const STEP: usize = 20;

/// The number of shots still to recover. Stored as the discrete integral
/// of shot events in the third controller lane, unused by this rule.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Burst(u8);

impl Burst {
    pub fn parse(value: f32) -> Option<Self> {
        (value == f32::from(value as u8)).then_some(Self(value as u8))
    }

    pub const fn count(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scales {
    pub vertical: f32,
    pub horizontal: f32,
    pub randomness: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pattern {
    header: &'static [u8; HEADER],
    controls: [f32; 6],
    steps: &'static [[u8; STEP]],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    hip: Pattern,
    aimed: Pattern,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    pub profile: Profile,
    pub scales: Scales,
}

fn number(bytes: &[u8]) -> f32 {
    let Some((word, _)) = bytes.split_first_chunk::<4>() else {
        return 0.0;
    };
    f32::from_le_bytes(*word)
}

impl Pattern {
    fn parse(bytes: &'static [u8], count: u8) -> Option<(Self, &'static [u8])> {
        if count == 0 {
            return None;
        }
        let (header, bytes) = bytes.split_first_chunk::<HEADER>()?;
        let (steps, tail) = bytes.split_at_checked(usize::from(count) * STEP)?;
        let (steps, _) = steps.as_chunks::<STEP>();
        let controls = core::array::from_fn(|i| number(&header[i * 4..]));
        Some((
            Self {
                header,
                steps,
                controls,
            },
            tail,
        ))
    }

    fn valid(self) -> bool {
        let finite = |bytes: &[u8]| bytes.chunks_exact(4).all(|b| number(b).is_finite());
        finite(self.header)
            && self.steps.iter().all(|s| finite(s))
            && self.field(3) > 0.0
            && self.field(4) >= 0.0
            && self.field(5) > 0.0
    }

    fn field(self, n: usize) -> f32 {
        self.controls
            .get(n)
            .copied()
            .unwrap_or_else(|| self.header.get(n * 4..).map_or(0.0, number))
    }

    fn step(self, index: usize) -> Option<Step> {
        let bytes = self.steps.get(index)?;
        Some(Step {
            strength: number(bytes),
            degrees: number(&bytes[4..]),
            spread: number(&bytes[8..]),
            vector: [number(&bytes[12..]), number(&bytes[16..])],
        })
    }

    fn cooldown_ms(self) -> u32 {
        super::ms_of(self.field(3))
    }

    // 0.69d recovered_index (0x200401f20), with the exponential easing
    // called at 0x2004020c8. Only complete recovered steps disappear.
    fn remaining(self, previous: Fired, time: GameTime, game: &impl Game) -> u8 {
        let Some(count) = Burst::parse(previous.integral[2]).map(Burst::count) else {
            return 0;
        };
        let pause = time.since(previous.shot.after(self.cooldown_ms()));
        if pause <= 0 {
            return count;
        }
        let duration = f32::from(count) * self.field(4);
        let seconds = pause as f32 / 1000.0;
        if seconds >= duration {
            return 0;
        }
        let t = 3.0 * (seconds / duration);
        let recovered = 1.0 - game.pow(core::f32::consts::E, -(t * t));
        count.saturating_sub((recovered * duration / self.field(4)) as u8)
    }
}

fn record(bytes: &'static [u8]) -> Option<(u16, Profile, &'static [u8])> {
    let (&[lo, hi, hip, aimed], bytes) = bytes.split_first_chunk()?;
    let (hip, bytes) = Pattern::parse(bytes, hip)?;
    let (aimed, bytes) = Pattern::parse(bytes, aimed)?;
    Some((u16::from_le_bytes([lo, hi]), Profile { hip, aimed }, bytes))
}

/// Validate the complete file once when loading external game data.
pub fn validate(bytes: &'static [u8]) -> Option<usize> {
    let mut bytes = bytes.strip_prefix(MAGIC)?;
    let mut previous = 0;
    let mut count = 0;
    while !bytes.is_empty() {
        let (id, profile, rest) = record(bytes)?;
        if id <= previous || !profile.hip.valid() || !profile.aimed.valid() {
            return None;
        }
        previous = id;
        count += 1;
        bytes = rest;
    }
    (count != 0).then_some(count)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Step {
    pub strength: f32,
    pub degrees: f32,
    pub spread: f32,
    vector: [f32; 2],
}

impl Step {
    /// Preserve the source vector until a user changes its length or angle.
    pub fn edit(&mut self, strength: f32, degrees: f32, sin_cos: impl FnOnce(f32) -> (f32, f32)) {
        if self.strength != strength || self.degrees != degrees {
            let (s, c) = sin_cos(degrees.to_radians());
            self.strength = strength;
            self.degrees = degrees;
            self.vector = [c * (strength / 100.0), s * (strength / 100.0)];
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Selection {
    pub aim: Aim,
    pub index: u8,
    pub zoom: u8,
    pub step: Step,
    pub zoom_recoil: f32,
    pub zoom_spread: f32,
}

impl Profile {
    pub fn steps(self, aim: Aim) -> u8 {
        self.select(aim).steps.len() as u8
    }

    pub fn step(self, aim: Aim, index: u8) -> Option<Step> {
        self.select(aim).step(usize::from(index.checked_sub(1)?))
    }

    pub fn zoom(self, aim: Aim, slot: u8) -> Option<[f32; 2]> {
        let n = usize::from(slot.checked_sub(1)?);
        if n >= ZOOMS {
            return None;
        }
        let p = self.select(aim);
        Some([p.field(6 + n), p.field(6 + ZOOMS + n)])
    }

    pub fn controls(&mut self, aim: Aim) -> &mut [f32; 6] {
        match aim {
            Aim::Aimed => &mut self.aimed.controls,
            Aim::Hip => &mut self.hip.controls,
        }
    }

    pub fn find(bank: &'static [u8], id: u16) -> Option<Self> {
        let mut bytes = bank.strip_prefix(MAGIC)?;
        while !bytes.is_empty() {
            let (current, profile, rest) = record(bytes)?;
            if current == id {
                return Some(profile);
            }
            if current > id {
                break;
            }
            bytes = rest;
        }
        None
    }

    fn select(self, aim: Aim) -> Pattern {
        match aim {
            Aim::Aimed => self.aimed,
            Aim::Hip => self.hip,
        }
    }
}

/// A uniform point in a unit disk. The server predicts the pattern centre.
#[derive(Clone, Copy)]
pub struct Jitter {
    pub x: f32,
    pub y: f32,
}

impl Jitter {
    pub const CENTRE: Self = Self { x: 0.0, y: 0.0 };
}

#[derive(Clone, Copy)]
pub struct Shot {
    pub at: GameTime,
    pub aim: Aim,
    pub zoom: f32,
    pub jitter: Jitter,
}

impl Rule {
    /// 60 / min(rpm, 1200). The game advances on a millisecond clock.
    fn duration(interval: f32) -> f32 {
        interval.max(0.05)
    }

    pub fn shot(self, before: Option<Fired>, interval: f32, shot: Shot, game: &impl Game) -> Fired {
        self.shot_with(before, interval, shot, game, |_| {}).0
    }

    /// The selected row also supplies the dispersion applied after this shot.
    pub fn shot_with(
        self,
        before: Option<Fired>,
        interval: f32,
        shot: Shot,
        game: &impl Game,
        edit: impl FnOnce(&mut Selection),
    ) -> (Fired, f32) {
        let profile = self.profile.select(shot.aim);
        let count = before.map_or(0, |f| profile.remaining(f, shot.at, game));
        let at = before.map_or([0.0; 3], |f| f.at);
        // next_kick 0x2004024d0 holds the last step past the end of the list.
        let index = count.saturating_add(1).min(self.profile.steps(shot.aim));
        let zoom = ((shot.zoom + 0.5) as u8).clamp(1, ZOOMS as u8);
        let mut selected = Selection {
            aim: shot.aim,
            index,
            zoom,
            step: self
                .profile
                .step(shot.aim, index)
                .expect("a validated sequence has steps"),
            zoom_recoil: profile.field(5 + usize::from(zoom)),
            zoom_spread: profile.field(5 + ZOOMS + usize::from(zoom)),
        };
        edit(&mut selected);
        let [x, y] = selected.step.vector;
        let length = selected.step.strength / 100.0;
        let spread = selected.step.spread * (1.0 + selected.zoom_spread);
        let size = game
            .modified(length * (1.0 + selected.zoom_recoil))
            .max(0.0);
        let scale = if length > 0.0 { size / length } else { 0.0 };
        let radius = length / profile.field(5) * self.scales.randomness;
        let delta = [
            (x * scale + shot.jitter.x * radius) * 0.5 * self.scales.horizontal,
            (y * scale + shot.jitter.y * radius) * self.scales.vertical,
            0.0,
        ];
        let duration = Self::duration(interval);
        let speed =
            core::array::from_fn(|i| ((at[i] + delta[i]).clamp(-1.0, 1.0) - at[i]) / duration);
        (
            Fired {
                shot: shot.at,
                streak: super::Streak::FIRST,
                at,
                speed,
                error: [0.0; 3],
                integral: [0.0, 0.0, f32::from(count.saturating_add(1))],
            },
            spread,
        )
    }

    /// The cooldown starts at the shot. At its end the return controller
    /// takes over, even when the shot interval is longer than the cooldown.
    pub fn tick(self, fired: &mut Fired, interval: f32, aim: Aim, from: GameTime, now: GameTime) {
        let profile = self.profile.select(aim);
        let dt = now.since(from).max(0);
        let back = fired.shot.after(profile.cooldown_ms());
        let kick_end = fired
            .shot
            .after(((Self::duration(interval) * 1000.0 + 0.5) as u32).min(profile.cooldown_ms()));
        let kick = kick_end.since(from).clamp(0, dt) as f32 / 1000.0;
        let rest = now.since(back).clamp(0, dt) as f32 / 1000.0;
        for i in 0..2 {
            let mut value = fired.at[i] + fired.speed[i] * kick;
            if rest > 0.0 {
                fired.integral[i] += value * rest;
                let derivative = (value - fired.error[i]) / rest;
                fired.error[i] = value;
                fired.speed[i] = -(profile.field(0) * value
                    + profile.field(1) * fired.integral[i]
                    + profile.field(2) * derivative);
                value += fired.speed[i] * rest;
            }
            fired.at[i] = value.clamp(-1.0, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Draws;

    struct Plain;

    impl Game for Plain {
        fn pow(&self, base: f32, exponent: f32) -> f32 {
            base.powf(exponent)
        }
        fn modified(&self, amount: f32) -> f32 {
            amount
        }
    }

    fn bank() -> &'static [u8] {
        let mut bytes = MAGIC.to_vec();
        bytes.extend([7, 0, 2, 2]);
        for amount in [0.02_f32, 0.01] {
            for n in [
                10.0,
                0.0,
                0.0,
                0.125,
                0.25,
                4.0,
                0.0,
                0.0,
                0.25,
                0.5,
                0.5,
                0.5,
                0.5,
                0.5,
                0.0,
                0.0,
                0.0,
                0.25,
                0.0,
                0.0,
                0.0,
                0.0,
                amount * 100.0,
                90.0,
                2.0,
                0.0,
                amount,
                amount * 100.0,
                180.0,
                1.0,
                -amount,
                0.0,
            ] {
                bytes.extend(n.to_le_bytes());
            }
        }
        bytes.leak()
    }

    fn rule() -> Rule {
        Rule {
            profile: Profile::find(bank(), 7).unwrap(),
            scales: Scales {
                vertical: 1.0,
                horizontal: 1.0,
                randomness: 1.0,
            },
        }
    }

    fn aimed(ms: u32) -> Shot {
        Shot {
            at: GameTime(ms),
            aim: Aim::Aimed,
            zoom: 1.0,
            jitter: Jitter::CENTRE,
        }
    }

    #[test]
    fn rejects_bad_profiles_and_non_counts() {
        let bytes = bank();
        assert_eq!(validate(bytes), Some(1));
        assert!(Profile::find(bytes, 8).is_none());
        for len in 0..bytes.len() {
            assert_eq!(validate(&bytes[..len]), None);
        }
        let mut duplicate = bytes.to_vec();
        duplicate.extend(&bytes[4..]);
        assert_eq!(validate(duplicate.leak()), None);
        for bad in [f32::NAN, f32::INFINITY, -1.0, 0.5, 256.0] {
            assert_eq!(Burst::parse(bad), None);
        }
        assert_eq!(Burst::parse(255.0).unwrap().count(), 255);
    }

    #[test]
    fn advance_transfer_hold_and_recover() {
        let r = rule();
        let mut first = r.shot(None, 0.1, aimed(0), &Plain);
        r.tick(&mut first, 0.1, Aim::Aimed, GameTime(0), GameTime(125));
        assert!((first.at[1] - 0.01).abs() < 1e-7);
        let hip = Shot {
            aim: Aim::Hip,
            ..aimed(125)
        };
        let second = r.shot(Some(first), 0.1, hip, &Plain);
        assert_eq!(second.at, first.at);
        assert!((second.speed[0] + 0.1).abs() < 1e-7);
        let third = r.shot(Some(second), 0.1, aimed(225), &Plain);
        assert!((third.speed[0] + 0.05).abs() < 1e-7);
        assert_eq!(third.integral[2], 3.0);
        let mut restored = third;
        r.tick(&mut restored, 0.1, Aim::Aimed, GameTime(225), GameTime(370));
        assert!(restored.at[1] < first.at[1]);
        assert_eq!(restored.integral[2], 3.0);
        let next = r.shot(Some(restored), 0.1, aimed(600), &Plain);
        assert_eq!(next.integral[2], 3.0);
        let restart = r.shot(Some(restored), 0.1, aimed(1100), &Plain);
        assert_eq!(restart.integral[2], 1.0);
        assert_eq!(restart.speed[0], 0.0);
    }

    #[test]
    fn scales_zoom_draws_and_clock_wrap() {
        let mut seed = 12;
        let mut other = seed;
        let old = Draws::next(&mut seed);
        assert_eq!(Draws::pair(&mut other), [old.right, old.left]);
        assert_ne!(other, seed);
        assert_eq!(Draws::pair(&mut other), [old.top, old.shake]);
        assert_eq!(other, seed);
        let mut r = rule();
        let shot = Shot {
            zoom: 4.0,
            jitter: Jitter { x: 1.0, y: 0.0 },
            ..aimed(u32::MAX - 15)
        };
        let mut fired = r.shot(None, 0.025, shot, &Plain);
        r.tick(&mut fired, 0.025, shot.aim, shot.at, GameTime(34));
        assert!((fired.at[0] - 0.00125).abs() < 1e-7);
        assert!((fired.at[1] - 0.015).abs() < 1e-7);
        r.scales.randomness = 0.0;
        r.scales.vertical = 2.0;
        let fired = r.shot(None, 0.025, shot, &Plain);
        assert_eq!(fired.speed[0], 0.0);
        assert!((fired.speed[1] - 0.6).abs() < 1e-6);
    }
}
