//! A weapon's kick ("recoil") as the client moves it: the server keeps it
//! for each bot's own weapon, to know where the bot's view is while it
//! fires and to turn so that the view, kick and all, stays on its aim.
//!
//! The rule is the `recoil` crate's, the one the client runs (exe patch
//! 274, `docs/notes/recoil.md`): a shot's kick arrives whole over the shot
//! interval, and the way back (the config's PID gains) starts once the
//! weapon could have fired again and a delay more, so a held trigger
//! climbs shot by shot.
//!
//! Read in the 0.26g client (`survarium.exe` build 2777; tags as in the
//! notes), and unchanged by the patch:
//! - **The kick moves the view**, and the bullet with it: the view's pitch
//!   is `clamp(m_look_pitch + recoil.y, -1, 1)` (0x2E0F60); the camera and
//!   the bullet take one matrix (0x1F3480 to 0x2422B0; `instant_fire`
//!   0x2E23A0). There is no lift of the shot over a still view. PROVEN.
//! - **A downward turn is taken off the kick first** (0x2E0FB0): with a
//!   shot fired since the weapon was taken in hand, a pitch turn `d < 0`
//!   and `y > 0`, `c = min(-d, y)`: `y -= c` and the base pitch
//!   (`m_look_pitch`, what a world saves and the inputs add to) moves by
//!   `d + c`. So a turn moves the view by exactly `d`; it only splits the
//!   view between the base pitch and the kick. PROVEN, and seen in three
//!   recorded matches (the base pitch above the turns' sum while firing,
//!   never by more than the downward turns).
//! - The weapon ticks before the tick's shot (0x2DAAD1 before 0x2DAADB).
//!   PROVEN. Taking the weapon in hand (0x2E2C21) and a reload (0x310E52)
//!   reset the kick (0x332140). PROVEN; when in the reload it happens is
//!   not traced (the bot resets as it starts one).
//!
//! What the module assumes:
//! - The bot predicts with each range's middle; the client draws from the
//!   weapon's own generator (seeded with the player's time as he takes the
//!   weapon, 0x2E2C1E), which the server does not rebuild.
//! - The bots' kit changes no kick (its recoil modifier is 0). Each
//!   weapon's rule, the new keys too, is its config's in the server's game
//!   data ([`kick_of`]); the aim and the crouch a shot is scaled by are the
//!   tick's keys ([`hold_of`]).
//! - An automatic weapon fires at the tick its trigger goes down and every
//!   shot interval after while it is held, each shot in the tick its time
//!   falls in; a one-round weapon at the tick of the press ([`Cadence`];
//!   LIKELY: the fire state reads `rounds_per_minute` at 0x30B336, the shot
//!   is the fire clip's own event).
//! - The pitch's unit: the bots take it for a radian. The client's is 60°
//!   up and 67.5° down. The first-person view is bone `Item`
//!   (`computed_head_transform` 0x2DA4B0; `update_camera` hands it to
//!   `update_inverted_view` as is), whose parent is `Root`; the look pitch
//!   (kick included, `weapon_core::look_pitch` 0x2E0F60) scrubs the look
//!   clips at `(pitch + 1) / 2` (`look_time_factor_calculator` 0x2FBF90),
//!   and the camera's own, `on_site_camera_look`, turns `Item` +67.5° at
//!   its start, 0 at its middle and −60.0° at its end, linear on each side
//!   (decoded from 0.26g's clip). PROVEN; the input agrees (a pitch unit
//!   is π/3 rad of mouse turn, `on_mouse_move` 0x240200). A unit of kick is
//!   so 60° of view up, and a config "degree" of top kick 60/63.735 =
//!   0.941° (63.735 is the clip's half range, (67.5 + 60) / 2). Left as it
//!   is for the bots.
//! - The side kick `x` is kept but turns nothing: it scrubs `recoil_horiz`
//!   at `0.5 − 0.5 x` (`computed_backward_recoil_time` 0x2E3840, lexeme 1
//!   of `get_recoil_expression`; the breath sway adds to it), which turns
//!   `Item` −2.22° at its start (x = +1) and +2.44° at its end (x = −1):
//!   about 2.3° of view a unit, 0.108° a config "degree" of side kick
//!   (21.48 a unit). LIKELY: the lexeme's index taken as the place in the
//!   weapon's `recoil_animations` (`recoil_vert`, `recoil_horiz`,
//!   `camerashake_v2` for every weapon); which way on screen is not
//!   traced. Its middle is 0 for every bot weapon. `recoil_vert` takes the
//!   sway only (0x2E3900), no kick. The shake (`camerashake`) is not kept.

use std::sync::OnceLock;

use recoil::{Aim, Draws, Fired, GameTime, Gains, Posture, Range, Shot, Tuning, Weapon};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::loadouts::bot_gear::{weapon_recoil, weapon_recoil_over};
use survarium::v026g::match_msgs::TICK_MS;
use survarium::v026g::weapon::CATEGORIES;
use weapon_lab::{Stat, Table, WeaponId};

use crate::v026g::drive::key;

/// The config's degrees of vertical kick in a unit of pitch: the console
/// variable `vertical_recoil_animation_half_range` (0xA707C8).
pub const TOP_DEG_PER_UNIT: f32 = recoil::TOP_PER_UNIT;

/// One weapon's recoil rule, the client's: its config's `recoil` block and
/// rate of fire in the server's game data (`weapon_recoil`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kick {
    /// The item's name (`items_dict`).
    pub item: &'static str,
    rule: Weapon,
}

impl Kick {
    /// The shot interval, seconds.
    pub fn interval_s(&self) -> f32 {
        self.rule.kick.interval_s
    }

    /// The vertical kick of a shot drawn at `u` of its range (0.5: the
    /// middle), pitch units.
    pub fn top(&self, u: f32) -> f32 {
        self.rule.kick.top.at(u)
    }

    /// The side kick of a shot, `R - L`, drawn at `r` and `l` of their
    /// ranges.
    pub fn side(&self, r: f32, l: f32) -> f32 {
        self.rule.kick.right.at(r) - self.rule.kick.left.at(l)
    }

    /// The rule with a shot kicking `top` up and `side` across (pitch
    /// units) whatever its draws.
    fn kicking(&self, top: f32, side: f32) -> Weapon {
        let only = |value| Range { min: value, max: value };
        let kick = recoil::Kick { left: only(0.0), right: only(side), top: only(top), shake: only(0.0), ..self.rule.kick };
        Weapon { kick, ..self.rule }
    }
}

/// A weapon whose config has no recoil: it kicks nothing.
const STILL: Weapon = {
    let none = Range { min: 0.0, max: 0.0 };
    Weapon {
        kick: recoil::Kick {
            left: none,
            right: none,
            top: none,
            shake: none,
            power: 1.0,
            gains: Gains { proportional: 0.0, integral: 0.0, derivative: 0.0 },
            interval_s: 0.1,
        },
        tuning: Tuning::STOCK,
    }
};

/// The kick of the weapon item `item`, from the game data.
pub fn kick_of(item: &'static str) -> Kick {
    static KICKS: OnceLock<Vec<Kick>> = OnceLock::new();
    let kicks = KICKS.get_or_init(|| {
        let weapons = Dictionary::shared().items.iter().filter(|item| CATEGORIES.contains(&item.category));
        weapons.filter_map(|item| Some(Kick { item: &item.name, rule: weapon_recoil(item.dict_id)? })).collect()
    });
    kicks.iter().find(|kick| kick.item == item).copied().unwrap_or(Kick { item, rule: STILL })
}

impl Kick {
    /// The kick of the weapon item `item` in a weapon lab match under
    /// `table` (`docs/notes/weapon-lab.md`, "Bots"): the game data's rule
    /// with each value the table names in place of its config's, loaded as
    /// [`kick_of`] loads it. A bot's gun has no modifications, so a value the
    /// table names is the gun's.
    pub fn in_lab(item: &'static str, table: &Table) -> Kick {
        let rule = Dictionary::shared().item_named(item).and_then(|entry| {
            let weapon = WeaponId::new(entry.dict_id)?;
            let named = |section: &str, key: &str| {
                let stat = Stat::ALL.iter().find(|stat| stat.key() == (section, key))?;
                table.get(weapon, *stat)
            };
            weapon_recoil_over(entry.dict_id, named)
        });
        Kick { item, rule: rule.unwrap_or(STILL) }
    }
}

/// The rule a bot's weapon kicks by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KickRule {
    /// The game data's ([`kick_of`]): in every match but a weapon lab's.
    GameData,
    /// A weapon lab table's over the game data's ([`Kick::in_lab`]).
    Lab(Kick),
}

/// What the tick's input `keys` hold of a shot's scales: the aim and the
/// crouch (LIKELY: the weapon's m_aimed and the clip set's posture follow
/// the keys within the aim's and the crouch's own times).
pub fn hold_of(keys: u32) -> (Aim, Posture) {
    (
        if keys & key::AIM != 0 { Aim::Aimed } else { Aim::Hip },
        if keys & key::CROUCH != 0 { Posture::Crouched } else { Posture::Standing },
    )
}

/// The bots' game: no kit to change a kick.
struct Bots;

impl recoil::Game for Bots {
    fn pow(&self, base: f32, exponent: f32) -> f32 {
        base.powf(exponent)
    }

    fn modified(&self, kick: f32) -> f32 {
        kick
    }
}

/// One weapon's kick as the client keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recoil {
    kick: Kick,
    /// None since the weapon was taken in hand or reset.
    fired: Option<Fired>,
    /// The last weapon tick, ms.
    ticked: Option<u32>,
}

impl Default for Recoil {
    fn default() -> Self {
        Self::new(kick_of("ak_74m"))
    }
}

impl Recoil {
    /// The weapon of `kick` just taken in hand.
    pub fn new(kick: Kick) -> Self {
        Self { kick, fired: None, ticked: None }
    }

    pub fn kick(&self) -> &Kick {
        &self.kick
    }

    /// A weapon lab switch: the same weapon's new `kick` from this tick on;
    /// the kick under way goes on by it.
    pub fn retune(&mut self, kick: Kick) {
        self.kick = kick;
    }

    /// The vertical kick: the view is the base pitch plus this (pitch
    /// units).
    pub fn y(&self) -> f32 {
        self.fired.map_or(0.0, |fired| fired.at[1])
    }

    /// The side kick.
    pub fn x(&self) -> f32 {
        self.fired.map_or(0.0, |fired| fired.at[0])
    }

    /// The view's pitch over the base pitch `base`.
    pub fn view(&self, base: f32) -> f32 {
        (base + self.y()).clamp(-1.0, 1.0)
    }

    /// A reload: all back to 0, as no shot fired (0x332140).
    pub fn reset(&mut self) {
        self.fired = None;
    }

    /// The weapon's ticks up to `now`, ms, one every [`TICK_MS`] from the
    /// last (the first call only sets the clock).
    pub fn update(&mut self, now: u32) {
        let Some(mut t) = self.ticked else {
            self.ticked = Some(now);
            return;
        };
        let rule = self.kick.rule;
        while t < now {
            let next = (t + TICK_MS).min(now);
            if let Some(fired) = &mut self.fired {
                fired.tick(&rule, GameTime(t), GameTime(next));
            }
            t = next;
        }
        self.ticked = Some(t);
    }

    fn fire(&mut self, at_ms: f32, rule: &Weapon, (aim, posture): (Aim, Posture)) {
        let shot = Shot { at: GameTime(at_ms as u32), ticked: self.ticked.map(GameTime), draws: Draws::MIDDLE, aim, posture };
        self.fired = Some(recoil::shot(self.fired, rule, &shot, &Bots));
    }

    /// A shot at `at_ms` from the hip, standing, kicking `top` up and
    /// `side` across (pitch units, [`Kick::top`] and [`Kick::side`]).
    pub fn shot(&mut self, at_ms: f32, top: f32, side: f32) {
        self.fire(at_ms, &self.kick.kicking(top, side), (Aim::Hip, Posture::Standing));
    }

    /// A shot at `at_ms` with the middle of each range, as the bot
    /// predicts, held as `hold` ([`hold_of`]).
    pub fn mean_shot(&mut self, at_ms: f32, hold: (Aim, Posture)) {
        let rule = self.kick.rule;
        self.fire(at_ms, &rule, hold);
    }

    /// A pitch turn `d`: the part of it the kick takes (the base pitch
    /// moves by `d` and this).
    pub fn turn(&mut self, d: f32) -> f32 {
        self.fired.as_mut().map_or(0.0, |fired| fired.turned(d) - d)
    }
}

/// When a trigger fires, tick by tick: an automatic weapon at the tick it
/// goes down and every shot interval after while it is held (never sooner
/// than an interval after the last shot); any other once a press, at the
/// press.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cadence {
    next: Option<f32>,
    last: Option<f32>,
    down: bool,
}

impl Cadence {
    /// The tick `now` with the trigger `held`: each shot's time, ms, to
    /// `shot`.
    pub fn tick(
        &mut self,
        now: u32,
        held: bool,
        auto: bool,
        interval_ms: f32,
        mut shot: impl FnMut(f32),
    ) {
        let now_ms = now as f32;
        if auto && held {
            let earliest = self.last.map_or(now_ms, |last| last + interval_ms);
            let mut next = self.next.unwrap_or(now_ms.max(earliest));
            while next <= now_ms + 1e-3 {
                shot(next);
                self.last = Some(next);
                next += interval_ms;
            }
            self.next = Some(next);
        } else {
            self.next = None;
            if held && !self.down {
                shot(now_ms);
                self.last = Some(now_ms);
            }
        }
        self.down = held;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::guns::GUNS;

    #[test]
    fn every_bot_weapon_has_its_kick_at_its_rate_of_fire() {
        for gun in &GUNS {
            let kick = kick_of(gun.item);
            assert_ne!(kick.rule, STILL, "{}", gun.item);
            assert_eq!((60.0 / kick.interval_s()).round() as u32, gun.rpm, "{}", gun.item);
        }
        // the middle of the AKS-74U's 2.0 to 2.2
        assert!((kick_of("ak_74u").top(0.5) * TOP_DEG_PER_UNIT - 2.1).abs() < 1e-4);
        assert_eq!(kick_of("no such weapon").rule, STILL);
    }

    /// The weapon lab: each of the twenty recoil values and the fire rate a
    /// table names is the rule's, in the units the loader takes the
    /// config's to; the rest is the game data's.
    #[test]
    fn a_lab_kick_is_the_game_datas_with_the_tables_values() {
        use crate::v026g::bots::lab_tests::table;
        use recoil::{KickTime, SIDE_PER_UNIT, TOP_PER_UNIT};
        use weapon_lab::Stat;
        let data = kick_of("ak_74u").rule;
        assert_eq!(Kick::in_lab("ak_74u", &Table::EMPTY), kick_of("ak_74u"));
        // The kick and the rate alone: the tuning stays the game data's, a
        // kick's time the shot interval of the new rate.
        let named = |stat, value| Kick::in_lab("ak_74u", &table(&[("ak_74u", stat, value)])).rule;
        assert_eq!(named(Stat::Rpm, 900.0), Weapon { kick: recoil::Kick { interval_s: 60.0 / 900.0, ..data.kick }, ..data });
        assert_eq!(data.tuning.kick_time, KickTime::Interval);
        // The camera shake's time is no part of the rule.
        assert_eq!(named(Stat::ShakeTime, 3.0), data);
        let lab = Kick::in_lab(
            "ak_74u",
            &table(&[
                ("ak_74u", Stat::Rpm, 900.0),
                ("ak_74u", Stat::LeftMin, 1.0),
                ("ak_74u", Stat::LeftMax, 2.0),
                ("ak_74u", Stat::RightMin, 3.0),
                ("ak_74u", Stat::RightMax, 4.0),
                ("ak_74u", Stat::TopMin, 5.0),
                ("ak_74u", Stat::TopMax, 6.0),
                ("ak_74u", Stat::ShakeMin, 0.25),
                ("ak_74u", Stat::ShakeMax, 0.5),
                ("ak_74u", Stat::Recoil, 1.5),
                ("ak_74u", Stat::PidP, 7.0),
                ("ak_74u", Stat::PidI, 8.0),
                ("ak_74u", Stat::PidD, 9.0),
                ("ak_74u", Stat::RecoilDelay, 0.12),
                ("ak_74u", Stat::KickTime, 0.2),
                ("ak_74u", Stat::RecoilLimit, 30.0),
                ("ak_74u", Stat::FirstShot, 1.5),
                ("ak_74u", Stat::FirstShotAfter, 0.4),
                ("ak_74u", Stat::AimedRecoil, 0.5),
                ("ak_74u", Stat::CrouchRecoil, 0.75),
                ("uzi", Stat::TopMin, 9.0),
            ]),
        );
        let over = |min: f32, max: f32, unit: f32| Range { min: min / unit, max: max / unit };
        let kick = recoil::Kick {
            left: over(1.0, 2.0, SIDE_PER_UNIT),
            right: over(3.0, 4.0, SIDE_PER_UNIT),
            top: over(5.0, 6.0, TOP_PER_UNIT),
            shake: over(0.25, 0.5, 1.0),
            power: 1.5,
            gains: Gains { proportional: 7.0, integral: 8.0, derivative: 9.0 },
            interval_s: 60.0 / 900.0,
        };
        let tuning = Tuning {
            delay_ms: 120,
            top_limit: 30.0 / TOP_PER_UNIT,
            first_shot_after_ms: 400,
            first_shot_scale: 1.5,
            aimed_scale: 0.5,
            crouch_scale: 0.75,
            kick_time: KickTime::Ms(200),
        };
        assert_eq!(lab, Kick { item: "ak_74u", rule: Weapon { kick, tuning } });
    }

    #[test]
    fn a_held_trigger_climbs_and_the_kick_comes_back_after_it() {
        let mut recoil = Recoil::new(kick_of("ak_74m"));
        let mut cadence = Cadence::default();
        let interval_ms = recoil.kick().interval_s() * 1000.0;
        let mut rise = Vec::new();
        for now in (0..=3_000).step_by(50) {
            recoil.update(now);
            rise.push(recoil.y());
            cadence.tick(now, now <= 1_100, true, interval_ms, |t| recoil.mean_shot(t, hold_of(0)));
        }
        // 12 shots of 1.9 config degrees, each a little less than the last,
        // the last (at 1015 ms) in by 1150 ms
        let top = rise[1_150 / 50] * TOP_DEG_PER_UNIT;
        assert!((15.0..12.0 * 1.9).contains(&top), "{top}");
        assert!(rise[..=1_150 / 50].windows(2).all(|pair| pair[1] >= pair[0]), "{rise:?}");
        assert!(rise.last().unwrap().abs() * TOP_DEG_PER_UNIT < 0.5, "{rise:?}");
    }

    #[test]
    fn a_downward_turn_is_taken_off_the_kick_and_moves_the_view_by_itself() {
        let mut recoil = Recoil::new(kick_of("ak_74u"));
        recoil.update(0);
        // No shot since the weapon was taken in hand: nothing is taken.
        assert_eq!(recoil.turn(-0.02), 0.0);
        // A kick of 0.05, arrived.
        recoil.shot(0.0, 0.05, 0.0);
        recoil.update(100);
        assert!((recoil.y() - 0.05).abs() < 1e-6, "{}", recoil.y());
        let mut base = 0.1;
        let view = recoil.view(base);
        // Down 0.02: all of it off the kick, the base stays.
        let taken = recoil.turn(-0.02);
        base += -0.02 + taken;
        assert!((taken - 0.02).abs() < 1e-7 && (base - 0.1f32).abs() < 1e-7);
        assert!((recoil.view(base) - (view - 0.02)).abs() < 1e-6);
        // Down 0.1: the kick's 0.03 left, the base the rest.
        let taken = recoil.turn(-0.1);
        base += -0.1 + taken;
        assert!((taken - 0.03).abs() < 1e-6 && recoil.y() == 0.0);
        assert!((recoil.view(base) - (view - 0.12)).abs() < 1e-6);
        // Up, or with no kick above 0: the base takes all.
        assert_eq!(recoil.turn(0.05), 0.0);
        assert_eq!(recoil.turn(-0.05), 0.0);
        // A reload: no kick and no shot.
        recoil.shot(100.0, 0.04, 0.0);
        recoil.reset();
        assert_eq!((recoil.y(), recoil.turn(-0.01)), (0.0, 0.0));
    }

    #[test]
    fn the_cadence_fires_an_automatic_weapon_at_its_rate_and_another_at_each_press() {
        let mut cadence = Cadence::default();
        let mut shots = Vec::new();
        // 600 a minute held for 0..=300 ms: 0, 100, 200, 300.
        for now in (0..=400).step_by(50) {
            cadence.tick(now, now <= 300, true, 100.0, |t| shots.push(t));
        }
        assert_eq!(shots, vec![0.0, 100.0, 200.0, 300.0]);
        // Let go and pressed again at once: not before an interval after
        // the last shot.
        let mut cadence = Cadence::default();
        shots.clear();
        for (now, held) in [(0, true), (50, false), (100, true), (150, true)] {
            cadence.tick(now, held, true, 150.0, |t| shots.push(t));
        }
        assert_eq!(shots, vec![0.0, 150.0]);
        // One round a press, held two ticks: one shot.
        let mut cadence = Cadence::default();
        shots.clear();
        for (now, held) in [(0, true), (50, true), (100, false), (150, true)] {
            cadence.tick(now, held, false, 200.0, |t| shots.push(t));
        }
        assert_eq!(shots, vec![0.0, 150.0]);
    }
}
