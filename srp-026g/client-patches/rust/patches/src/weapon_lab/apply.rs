//! A gun's values under a version: one pure function of the gun's values as built at version 0
//! (its baseline) and the changes of the version's table (each changed value's game data base and
//! its new base). Never from the values a version before left: a rollback applies an older version
//! the same way. The same inputs give the same bits in every game.
//!
//! The rule (docs/notes/weapon-lab.md, "A gun's own modifications stay"): a value the table does
//! not change keeps the gun's built bits. A changed one keeps the gun's proportion to its base:
//! built x new / base, in the exe's own unit (a value the exe keeps divided or inverted is scaled
//! the same way). With a base of 0 the gun's difference to it is kept instead (built + new). A
//! magazine is a whole number, rounded, 1..=255, a double barrel's 2 at most. Patch 274's recoil
//! tuning is kept in its rule's units (whole milliseconds, a part of the look range): the base and
//! the new value are taken into them as the rule takes a config's (`Tuning::parse`).

use recoil::{Keys, KickTime, Tuning};
use weapon_lab::Stat;

use crate::vostok::weapon_lab::{Built, DOUBLE_MAGAZINE, Idle, Reload as Clips};

/// What the lab writes of a gun: its own values and its recoil's tuning (patch 274's table).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Values {
    pub gun: Built,
    pub tuning: Tuning,
}

/// A changed value: its game data base and the table's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub base: f32,
    pub new: f32,
}

/// The exe keeps the horizontal recoil ranges / 21.48 and the vertical / 63.735
/// (weapon_recoil_parameters::load 0x331868, 0x33190B: 0xA707C4, 0xA707C8).
const HORIZONTAL: f32 = 21.48;
const VERTICAL: f32 = 63.735;

/// A value the exe keeps as the config's / `unit`.
fn linear(built: f32, unit: f32, change: Option<Change>) -> f32 {
    match change {
        None => built,
        Some(Change { base, new }) if base.to_bits() == new.to_bits() => built,
        Some(Change { base, new }) if base != 0.0 => built / base * new,
        Some(Change { new, .. }) => built + new / unit,
    }
}

/// A value the exe keeps as a constant over the config's (a pace, 1 / zoom). A base or a new
/// value that is not above 0 (a gun with no chambering, set to 0) leaves the gun's pace.
fn reciprocal(built: f32, change: Option<Change>) -> f32 {
    match change {
        Some(Change { base, new }) if base.to_bits() != new.to_bits() && base > 0.0 && new > 0.0 => built * base / new,
        _ => built,
    }
}

/// To the nearest whole number, halves up, 1..=255.
fn whole(value: f32) -> u8 {
    (value + 0.5).clamp(1.0, 255.0) as u8
}

fn magazine(built: u8, idle: Idle, change: Option<Change>) -> u8 {
    let rounds = match change {
        None => return built,
        Some(Change { base, new }) if base.to_bits() == new.to_bits() => return built,
        Some(Change { base, new }) if base >= 1.0 => whole(f32::from(built) / base * new),
        Some(Change { new, .. }) => whole(new),
    };
    match idle {
        Idle::Single => rounds,
        Idle::Double => rounds.min(DOUBLE_MAGAZINE),
    }
}

/// A change that changes something: its base and new value differ.
fn changing(change: Option<Change>) -> Option<Change> {
    change.filter(|Change { base, new }| base.to_bits() != new.to_bits())
}

/// The rule's tuning of a config saying `keys` alone; none for a value it refuses.
fn rule(keys: Keys) -> Option<Tuning> {
    Tuning::parse(keys).ok()
}

/// A time the rule keeps in whole ms: built x new / base in them, rounded; with a base of 0,
/// built + new.
fn ms(built: u32, change: Option<Change>, in_ms: impl Fn(f32) -> Option<u32>) -> u32 {
    let Some(Change { base, new }) = changing(change) else { return built };
    match (in_ms(base), in_ms(new)) {
        (Some(0), Some(new)) => built.saturating_add(new),
        (Some(base), Some(new)) => {
            let (built, base, new) = (u64::from(built), u64::from(base), u64::from(new));
            u32::try_from((built * new + base / 2) / base).unwrap_or(u32::MAX)
        }
        _ => built,
    }
}

/// A part or a scale of the rule: as `linear`, in the rule's unit.
fn part(built: f32, change: Option<Change>, in_rule: impl Fn(f32) -> Option<f32>) -> f32 {
    let Some(Change { base, new }) = changing(change) else { return built };
    match (in_rule(base), in_rule(new)) {
        (Some(base), Some(new)) => linear(built, 1.0, Some(Change { base, new })),
        _ => built,
    }
}

/// Patch 274's tuning of a gun built with `built` and a shot interval of `interval_s`. A kick time
/// the table changes is a fixed one, from the gun's own (its shot interval while it follows the
/// fire rate); one it does not change stays as built, following the fire rate in force when it did.
fn tuning(built: Tuning, interval_s: f32, change: impl Fn(Stat) -> Option<Change>) -> Tuning {
    let delay = |s| rule(Keys { compensation_delay: Some(s), ..Keys::default() }).map(|t| t.delay_ms);
    let after = |s| rule(Keys { first_shot_reset_time: Some(s), ..Keys::default() }).map(|t| t.first_shot_after_ms);
    let limit = |v| rule(Keys { recoil_limit: Some(v), ..Keys::default() }).map(|t| t.top_limit);
    let first = |v| rule(Keys { first_shot_recoil_scale: Some(v), ..Keys::default() }).map(|t| t.first_shot_scale);
    let aimed = |v| rule(Keys { aimed_recoil_scale: Some(v), ..Keys::default() }).map(|t| t.aimed_scale);
    let crouch = |v| rule(Keys { crouch_recoil_scale: Some(v), ..Keys::default() }).map(|t| t.crouch_scale);
    let kick = |s| match rule(Keys { kick_time: Some(s), ..Keys::default() })?.kick_time {
        KickTime::Ms(ms) => Some(ms),
        KickTime::Interval => None,
    };
    let kick_time = match (changing(change(Stat::KickTime)), built.kick_time) {
        (None, kick_time) => kick_time,
        (Some(c), KickTime::Ms(own)) => KickTime::Ms(ms(own, Some(c), kick)),
        (Some(c), KickTime::Interval) => {
            kick(interval_s).map_or(KickTime::Interval, |own| KickTime::Ms(ms(own, Some(c), kick)))
        }
    };
    Tuning {
        delay_ms: ms(built.delay_ms, change(Stat::RecoilDelay), delay),
        // the rule's limit is the whole look range at most (Tuning::parse)
        top_limit: part(built.top_limit, change(Stat::RecoilLimit), limit).min(1.0),
        first_shot_after_ms: ms(built.first_shot_after_ms, change(Stat::FirstShotAfter), after),
        first_shot_scale: part(built.first_shot_scale, change(Stat::FirstShot), first),
        aimed_scale: part(built.aimed_scale, change(Stat::AimedRecoil), aimed),
        crouch_scale: part(built.crouch_scale, change(Stat::CrouchRecoil), crouch),
        kick_time,
    }
}

/// The gun's values under a table whose changes for the gun's weapon `change` gives.
pub fn apply(built: &Values, change: impl Fn(Stat) -> Option<Change>) -> Values {
    Values { gun: own(&built.gun, &change), tuning: tuning(built.tuning, built.gun.shot_interval, &change) }
}

/// The gun's own values under the changes.
fn own(built: &Built, change: impl Fn(Stat) -> Option<Change>) -> Built {
    let one = |value: f32, stat| linear(value, 1.0, change(stat));
    let each = |values: &[f32], stats: &[Stat], units: &[f32], out: &mut [f32]| {
        for (((out, &value), &stat), &unit) in out.iter_mut().zip(values).zip(stats).zip(units) {
            *out = linear(value, unit, change(stat));
        }
    };
    let mut new = *built;
    use Stat::*;
    each(&built.damage, &[Damage, Pierce, Stopping, StaminaDamage, NearM, FarM, FarDamage], &[1.0; 7], &mut new.damage);
    new.melee = one(built.melee, Melee);
    each(&built.dispersion, &[Spread, ShotSpread, ReloadSpread, AimSpeed, SpreadGrowth, MaxSpread, HipSpread, AimSpread],
         &[1.0; 8], &mut new.dispersion);
    each(&built.recoil,
         &[LeftMin, LeftMax, RightMin, RightMax, TopMin, TopMax, ShakeMin, ShakeMax, ShakeTime, Recoil, PidP, PidI, PidD],
         &[HORIZONTAL, HORIZONTAL, HORIZONTAL, HORIZONTAL, VERTICAL, VERTICAL, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
         &mut new.recoil);
    new.shot_interval = reciprocal(built.shot_interval, change(Rpm));
    new.aim_time = one(built.aim_time, AimTime);
    new.fov_factor = reciprocal(built.fov_factor, change(Zoom));
    each(&built.sway, &[SwayH, SwayV, SwayPeriod], &[1.0; 3], &mut new.sway);
    new.weight = one(built.weight, Weight);
    new.movement = one(built.movement, Movement);
    let states = &mut new.states;
    new.magazine = magazine(built.magazine, states.idle, change(Magazine));
    // A pace kept as a clip's length over a time: the time's reciprocal; over the fire rate: linear
    // in it (its base is above 0, so no unit is needed).
    states.show = states.show.map(|scale| reciprocal(scale, change(ShowTime)));
    states.hide = states.hide.map(|scale| reciprocal(scale, change(HideTime)));
    states.chamber = states.chamber.map(|scale| reciprocal(scale, change(Chamber)));
    states.fire = states.fire.map(|scale| linear(scale, 1.0, change(Rpm).filter(|c| c.base != 0.0)));
    states.reload = match built.states.reload {
        Clips::None => Clips::None,
        Clips::Magazine(scale) => Clips::Magazine(reciprocal(scale, change(Reload))),
        // One round's pace is the tube's time split over its rounds (0x30EE40).
        Clips::Tube { start, round, finish } => Clips::Tube {
            start: reciprocal(start, change(ReloadStart)),
            round: match (built.magazine, new.magazine) {
                (old, now) if old == now || old == 0 => reciprocal(round, change(Reload)),
                (old, now) => reciprocal(round, change(Reload)) / f32::from(old) * f32::from(now),
            },
            finish: reciprocal(finish, change(ReloadEnd)),
        },
    };
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::weapon_lab::{Reload, States};

    fn gun() -> Built {
        Built {
            damage: [0.5, 0.25, 0.15, 15.0, 20.0, 50.0, 0.7],
            melee: 1.5,
            dispersion: [0.2, 2.0, 10.0, 20.0, 20.0, 10.0, 1.0, 0.5],
            recoil: [1.4 / HORIZONTAL, 1.8 / HORIZONTAL, 1.4 / HORIZONTAL, 1.8 / HORIZONTAL, 1.5 / VERTICAL, 1.5 / VERTICAL,
                     0.8, 1.0, 8.0, 1.0, 5.0, 10.0, 0.0],
            shot_interval: 60.0 / 900.0,
            aim_time: 0.3,
            fov_factor: 1.0 / 1.1,
            sway: [0.05, 0.025, 5.0],
            weight: 3.3,
            movement: 0.0,
            magazine: 30,
            states: States {
                show: Some(1.25),
                hide: Some(1.5),
                fire: Some(3.0),
                chamber: None,
                reload: Reload::Magazine(0.8),
                idle: Idle::Single,
            },
        }
    }

    /// A gun whose config says none of patch 274's keys.
    fn values() -> Values {
        Values { gun: gun(), tuning: Tuning::STOCK }
    }

    fn table(changes: &[(Stat, f32, f32)]) -> impl Fn(Stat) -> Option<Change> + '_ {
        move |stat| changes.iter().find(|c| c.0 == stat).map(|&(_, base, new)| Change { base, new })
    }

    #[test]
    fn no_change_is_the_built_gun_to_the_bit() {
        let tuned = Values { tuning: Tuning { delay_ms: 80, kick_time: KickTime::Ms(30), ..Tuning::STOCK }, ..values() };
        assert_eq!(apply(&tuned, |_| None), tuned);
        // A change to the base's own value changes nothing either (a value the file repeats).
        let same: Vec<_> = Stat::ALL.iter().map(|&s| (s, 0.3, 0.3)).collect();
        assert_eq!(apply(&tuned, table(&same)), tuned);
    }

    #[test]
    fn the_recoil_rules_values_change_in_its_units() {
        // A config without the keys: each base is the rule's own (Stat::unsaid).
        let unsaid = |stat: Stat| stat.unsaid(900.0).unwrap();
        let changes = [
            (Stat::RecoilDelay, unsaid(Stat::RecoilDelay), 0.12),
            (Stat::FirstShotAfter, unsaid(Stat::FirstShotAfter), 0.5),
            (Stat::RecoilLimit, unsaid(Stat::RecoilLimit), 31.8675),
            (Stat::FirstShot, unsaid(Stat::FirstShot), 2.0),
            (Stat::AimedRecoil, unsaid(Stat::AimedRecoil), 0.5),
            (Stat::CrouchRecoil, unsaid(Stat::CrouchRecoil), 0.8),
        ];
        let new = apply(&values(), table(&changes)).tuning;
        assert_eq!((new.delay_ms, new.first_shot_after_ms), (120, 500));
        assert!((new.top_limit - 0.5).abs() < 1e-6, "{}", new.top_limit);
        assert_eq!((new.first_shot_scale, new.aimed_scale, new.crouch_scale), (2.0, 0.5, 0.8));
        // the kick time left alone follows the fire rate in force
        assert_eq!(new.kick_time, KickTime::Interval);
        // a limit over the whole look range is the whole range: half of 100 is 50 of it
        let wide = Values { tuning: Tuning { top_limit: 1.0, ..Tuning::STOCK }, ..values() };
        let new = apply(&wide, table(&[(Stat::RecoilLimit, 100.0, 50.0)])).tuning;
        assert!((new.top_limit - 50.0 / recoil::TOP_PER_UNIT).abs() < 1e-6, "{}", new.top_limit);
    }

    #[test]
    fn a_kick_time_set_is_fixed_and_keeps_the_guns_proportion() {
        let interval = unsaid_kick(900.0);
        let fixed = |values: &Values, new| apply(values, table(&[(Stat::KickTime, interval, new)])).tuning.kick_time;
        // 60 / 900 s is 67 ms whole: 20 ms of it is 20 ms
        assert_eq!(fixed(&values(), 0.02), KickTime::Ms(20));
        assert_eq!(fixed(&values(), 0.0), KickTime::Ms(0));
        // a gun rolled to 1000 a minute (60 ms) keeps its proportion: 60 x 20 / 67
        let fast = Values { gun: Built { shot_interval: 0.06, ..gun() }, ..values() };
        assert_eq!(fixed(&fast, 0.02), KickTime::Ms(18));
        // a config's own kick time of 0: the gun's difference to it is kept
        let at_once = Values { tuning: Tuning { kick_time: KickTime::Ms(0), ..Tuning::STOCK }, ..values() };
        assert_eq!(apply(&at_once, table(&[(Stat::KickTime, 0.0, 0.05)])).tuning.kick_time, KickTime::Ms(50));
        // the fire rate changed alone: the kick time still follows it
        let faster = apply(&values(), table(&[(Stat::Rpm, 900.0, 600.0)]));
        assert_eq!(faster.tuning.kick_time, KickTime::Interval);
        assert!((faster.gun.shot_interval - 0.1).abs() < 1e-6);
    }

    fn unsaid_kick(rpm: f32) -> f32 {
        Stat::KickTime.unsaid(rpm).unwrap()
    }

    #[test]
    fn a_change_keeps_the_guns_proportion_in_the_exes_unit() {
        // A gun whose roll gave it 0.55 of a 0.5 base: 10 % more of the new base too.
        let mut rolled = gun();
        rolled.damage[0] = 0.55;
        let new = own(&rolled, table(&[(Stat::Damage, 0.5, 0.6)]));
        assert!((new.damage[0] - 0.66).abs() < 1e-6);
        assert_eq!(new.damage[1..], rolled.damage[1..]);
        // The exe's unit: a horizontal range kept / 21.48 stays so.
        let new = own(&gun(), table(&[(Stat::LeftMin, 1.4, 2.8)]));
        assert!((new.recoil[0] - 2.8 / HORIZONTAL).abs() < 1e-6);
        // A base of 0: the difference is kept (PID D, movement).
        let mut moved = gun();
        moved.movement = -0.05;
        let new = own(&moved, table(&[(Stat::Movement, 0.0, -0.1), (Stat::PidD, 0.0, 2.0)]));
        assert!((new.movement + 0.15).abs() < 1e-6);
        assert_eq!(new.recoil[12], 2.0);
    }

    #[test]
    fn the_fire_rate_and_the_times_change_their_paces() {
        let new = own(&gun(), table(&[(Stat::Rpm, 900.0, 450.0), (Stat::Reload, 2.6, 5.2), (Stat::ShowTime, 0.8, 0.4),
                                        (Stat::Zoom, 1.1, 2.2)]));
        assert!((new.shot_interval - 60.0 / 450.0).abs() < 1e-6);
        assert!((new.states.fire.unwrap() - 1.5).abs() < 1e-6);
        assert_eq!(new.states.reload, Reload::Magazine(0.4));
        assert!((new.states.show.unwrap() - 2.5).abs() < 1e-6);
        assert!((new.fov_factor - 1.0 / 2.2).abs() < 1e-6);
        // A gun with no chambering gets none; one set to 0 keeps its pace.
        assert_eq!(new.states.chamber, None);
        let mut bolt = gun();
        bolt.states.chamber = Some(2.0);
        assert_eq!(own(&bolt, table(&[(Stat::Chamber, 1.0, 0.0)])).states.chamber, Some(2.0));
    }

    #[test]
    fn a_magazine_is_whole_and_a_tube_splits_its_time_over_it() {
        let mut tube = gun();
        tube.magazine = 6;
        tube.states.reload = Reload::Tube { start: 1.0, round: 3.0, finish: 1.0 };
        let new = own(&tube, table(&[(Stat::Magazine, 6.0, 8.0)]));
        assert_eq!(new.magazine, 8);
        assert_eq!(new.states.reload, Reload::Tube { start: 1.0, round: 4.0, finish: 1.0 });
        let new = own(&tube, table(&[(Stat::Magazine, 6.0, 8.0), (Stat::Reload, 3.0, 6.0), (Stat::ReloadStart, 0.5, 1.0)]));
        assert_eq!(new.states.reload, Reload::Tube { start: 0.5, round: 2.0, finish: 1.0 });
        // A rolled magazine (an extended one, 40 of 30) keeps its proportion, rounded.
        let mut extended = gun();
        extended.magazine = 40;
        assert_eq!(own(&extended, table(&[(Stat::Magazine, 30.0, 20.0)])).magazine, 27);
        assert_eq!(own(&extended, table(&[(Stat::Magazine, 30.0, 255.0)])).magazine, 255);
        assert_eq!(own(&gun(), table(&[(Stat::Magazine, 30.0, 1.0)])).magazine, 1);
        // A double barrel's idle has clips for 0, 1 and 2 rounds only.
        let mut double = gun();
        double.magazine = 2;
        double.states.idle = Idle::Double;
        assert_eq!(own(&double, table(&[(Stat::Magazine, 2.0, 5.0)])).magazine, 2);
        assert_eq!(own(&double, table(&[(Stat::Magazine, 2.0, 1.0)])).magazine, 1);
    }

    #[test]
    fn every_version_is_applied_from_the_baseline() {
        // Version 2 after version 1 is version 2 from version 0; back to 0 is the gun to the bit.
        let v1 = [(Stat::Damage, 0.5, 0.9), (Stat::Rpm, 900.0, 600.0), (Stat::KickTime, unsaid_kick(900.0), 0.03)];
        let v2 = [(Stat::Damage, 0.5, 0.7)];
        let once = apply(&values(), table(&v1));
        let direct = apply(&values(), table(&v2));
        assert_ne!(once, direct);
        assert_eq!(apply(&values(), table(&v2)), direct);
        assert_eq!(direct.tuning, Tuning::STOCK);
        assert_eq!(apply(&values(), |_| None), values());
    }
}
