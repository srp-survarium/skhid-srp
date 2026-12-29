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
//! - **Kit recoil scaling (A307)**: each shot's kick is multiplied by
//!   `max(0, 1 + recoil_modifier)` (the kit's skills' `recoil` and worn
//!   items' `recoil_modifier`, e.g. `ren_gloves_1` -8 % since revision 38;
//!   [`Recoil::scaled`]).
//! - The weapon ticks before the tick's shot (0x2DAAD1 before 0x2DAADB).
//!   PROVEN. Taking the weapon in hand (0x2E2C21) and a reload (0x310E52)
//!   reset the kick (0x332140). PROVEN; when in the reload it happens is
//!   not traced (the bot resets as it starts one).
//!
//! What the module assumes:
//! - The bot predicts with each range's middle; the client draws from the
//!   weapon's own generator (seeded with the player's time as he takes the
//!   weapon, 0x2E2C1E), which the server does not rebuild.
//! - Each weapon's rule, the patch 274 keys too, is its config's in the
//!   server's game data ([`kicks`]); the aim and the crouch a shot is
//!   scaled by are the tick's keys ([`hold_of`]).
//! - An automatic weapon fires at the tick its trigger goes down and every
//!   shot interval after while it is held, each shot in the tick its time
//!   falls in; any other its shots of a press from the tick of the press on ([`Cadence`];
//!   PROVEN: a fire pass is floor(1000 x L / S) ms in f32, the factor read
//!   at 0x30B336 and truncated at 0x3B6C5F, and the shot is the fire clip's
//!   own event; `docs/notes/weapon_fire.md`).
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
//!   (21.48 a unit). PROVEN: index 1 is `recoil_horiz`, read at
//!   0.5 - 0.5 x (0x2E12B6, 0x2DEC90), in the weapon's `recoil_animations`
//!   (`recoil_vert`, `recoil_horiz`, `camerashake_v2` for every weapon);
//!   x = +1 turns the head 2.22 degrees right, x = -1 2.44 left (0x2DA4B0).
//!   Its middle is 0 for every bot weapon. `recoil_vert` takes the sway
//!   only (0x2E3900), no kick. The shake (`camerashake`) is not kept.

use recoil::{Aim, Draws, Fired, Gains, GameTime, Posture, Range, Shot, Weapon};
use survarium::v026g::match_msgs::TICK_MS;

use crate::v026g::drive::key;

/// The config's degrees of vertical kick in a unit of pitch: the console
/// variable `vertical_recoil_animation_half_range` (0xA707C8).
#[cfg(test)]
pub(super) const TOP_DEG_PER_UNIT: f32 = recoil::TOP_PER_UNIT;

/// One weapon's `recoil` block and rate of fire
/// (`gameplay/items/weapons/wpn_<name>.options`, parsed at 0x331840),
/// with its client patch 274 [`recoil::Weapon`] rule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Kick {
    /// The item's name (`items_dict`).
    pub(super) item: &'static str,
    /// `rounds_per_minute`: the shot interval is `60 / rpm` s.
    pub(super) rpm: u32,
    /// `min/max_top_recoil` in the config's degrees.
    pub(super) top_deg: (f32, f32),
    /// `recoil_power`.
    pub(super) power: f32,
    rule: Weapon,
}

impl Kick {
    /// The shot interval, seconds.
    pub(super) fn interval_s(&self) -> f32 {
        self.rule.kick.interval_s
    }

    /// The vertical kick of a shot drawn at `u` of its range (0.5: the
    /// middle), pitch units.
    #[cfg(test)]
    pub(super) fn top(&self, u: f32) -> f32 {
        self.rule.kick.top.at(u)
    }

    /// The side kick of a shot, `R - L`, drawn at `r` and `l` of their
    /// ranges.
    #[cfg(test)]
    pub(super) fn side(&self, r: f32, l: f32) -> f32 {
        self.rule.kick.right.at(r) - self.rule.kick.left.at(l)
    }

    /// The rule with a shot kicking `top` up and `side` across (pitch
    /// units) whatever its draws.
    #[cfg(test)]
    fn kicking(&self, top: f32, side: f32) -> Weapon {
        let only = |value| Range { min: value, max: value };
        let kick = recoil::Kick {
            left: only(0.0),
            right: only(side),
            top: only(top),
            shake: only(0.0),
            ..self.rule.kick
        };
        Weapon { kick, ..self.rule }
    }
}

fn weapon_rule(w: &survarium::v026g::weapons::WeaponParams) -> Weapon {
    let range = |(min, max)| Range { min, max };
    let (proportional, integral, derivative) = w.recoil_gains;
    let kick = recoil::Kick::loaded(recoil::Config {
        left: range(w.left_recoil),
        right: range(w.right_recoil),
        top: range(w.top_recoil),
        shake: range(w.shake_recoil),
        power: w.recoil_power,
        gains: Gains { proportional, integral, derivative },
        rounds_per_minute: w.rounds_per_minute as f32,
    });
    Weapon { kick, tuning: w.recoil_tuning }
}

/// Every weapon's kick, read from the game data (`survarium::v026g::weapons`,
/// the configs' `recoil` blocks and rates of fire): a weapon a patch adds or
/// rebalances kicks by its own numbers. PROVEN (the configs).
pub(super) fn kicks() -> &'static [Kick] {
    static ALL: std::sync::OnceLock<Vec<Kick>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| kicks_of(survarium::v026g::weapons::all()))
}

/// The kicks of the weapon table `weapons`: what [`kicks`] makes of the
/// process's own, and a test makes of a patched copy's.
pub(super) fn kicks_of(weapons: &[survarium::v026g::weapons::WeaponParams]) -> Vec<Kick> {
    weapons
        .iter()
        .map(|w| Kick {
            item: w.name,
            rpm: w.rounds_per_minute,
            top_deg: w.top_recoil,
            power: w.recoil_power,
            rule: weapon_rule(w),
        })
        .collect()
}

/// The weapon whose kick a weapon the data does not know takes: the
/// AK-74M. Reached by [`Recoil::default`] (a reflex with no arms yet,
/// `Reflex::default`, until `Reflex::in_hand` gives it its weapon's) and by
/// an item that is not in the table; a `Gun` of the same table always has
/// its own kick.
pub(super) const DEFAULT_KICK: &str = "ak_74m";

/// The kick of `item` among `all`: [`DEFAULT_KICK`]'s for one not there,
/// and the table's first when a patch has taken the AK-74M out too.
pub(super) fn kick_in<'a>(all: &'a [Kick], item: &str) -> &'a Kick {
    all.iter()
        .find(|k| k.item == item)
        .or_else(|| all.iter().find(|k| k.item == DEFAULT_KICK))
        .or_else(|| all.first())
        .expect("the game data has a weapon")
}

/// The kick of the weapon item `item`; the AK-74M's for one not known.
pub(super) fn kick_of(item: &str) -> &'static Kick {
    kick_in(kicks(), item)
}

/// The weapons taken in hand that have no kick of their own and took [`DEFAULT_KICK`]'s, each once
/// ([`Recoil::in_hand`]).
static NO_KICK: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());

/// `item` has no kick of its own: said in the log the first time, so a weapon the data lacks is never silent.
fn no_kick(item: &'static str) {
    let mut seen = NO_KICK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !seen.contains(&item) {
        seen.push(item);
        log::warn!("bots: the weapon {item} has no kick in the game data; it kicks as the {DEFAULT_KICK}");
    }
}

/// The weapons taken in hand so far that had no kick of their own.
#[cfg(test)]
pub(super) fn weapons_without_kick() -> Vec<&'static str> {
    NO_KICK.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

/// What the tick's input `keys` hold of a shot's scales: the aim and the
/// crouch (LIKELY: the weapon's m_aimed and the clip set's posture follow
/// the keys within the aim's and the crouch's own times).
pub(super) fn hold_of(keys: u32) -> (Aim, Posture) {
    (
        if keys & key::AIM != 0 { Aim::Aimed } else { Aim::Hip },
        if keys & key::CROUCH != 0 { Posture::Crouched } else { Posture::Standing },
    )
}

/// [A307] Adapter feeding the kit's `max(0, 1 + recoil_modifier)` scale into `recoil::shot`.
struct KitGame(f32);

impl recoil::Game for KitGame {
    fn pow(&self, base: f32, exponent: f32) -> f32 {
        base.powf(exponent)
    }

    fn modified(&self, kick: f32) -> f32 {
        kick * self.0
    }
}

/// One weapon's kick as the client keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Recoil {
    /// The weapon in hand the model is for: the kick's own item, or one the
    /// data has no kick for, which kicks as [`DEFAULT_KICK`] ([`Self::in_hand`]).
    held: &'static str,
    kick: &'static Kick,
    /// None since the weapon was taken in hand or reset.
    fired: Option<Fired>,
    /// The last weapon tick, ms.
    ticked: Option<u32>,
    /// [A307] What every shot's kick is multiplied by: the kit's `max(0, 1 + recoil_modifier)` ([`Self::scaled`]); 1 alone.
    scale: f32,
}

impl Default for Recoil {
    fn default() -> Self {
        Self::new(kick_of(DEFAULT_KICK))
    }
}

impl Recoil {
    /// The weapon of `kick` just taken in hand.
    pub(super) fn new(kick: &'static Kick) -> Self {
        Self::of(kick.item, kick)
    }

    /// The weapon item `item` just taken in hand: its own kick, or
    /// [`DEFAULT_KICK`]'s for one the data has none for ([`kick_of`]; logged
    /// once). The model stays `item`'s ([`Self::held`]), so the weapon in hand
    /// keeps it from tick to tick either way.
    pub(super) fn in_hand(item: &'static str) -> Self {
        let kick = kick_of(item);
        if kick.item != item {
            no_kick(item);
        }
        Self::of(item, kick)
    }

    fn of(held: &'static str, kick: &'static Kick) -> Self {
        Self {
            held,
            kick,
            fired: None,
            ticked: None,
            scale: 1.0,
        }
    }

    /// [A307] Every shot's kick from now times `scale` (the kit's `max(0, 1 + recoil_modifier)`, `Gun::recoil_scale`).
    pub(super) fn scaled(&mut self, scale: f32) {
        self.scale = scale;
    }

    /// The weapon in hand the model is for.
    pub(super) fn held(&self) -> &'static str {
        self.held
    }

    pub(super) fn kick(&self) -> &'static Kick {
        self.kick
    }

    /// The vertical kick: the view is the base pitch plus this (pitch
    /// units).
    pub(super) fn y(&self) -> f32 {
        self.fired.map_or(0.0, |fired| fired.at[1])
    }

    /// The view's pitch over the base pitch `base`.
    #[cfg(test)]
    pub(super) fn view(&self, base: f32) -> f32 {
        (base + self.y()).clamp(-1.0, 1.0)
    }

    /// A reload: all back to 0, as no shot fired (0x332140), keeping the kit's recoil scale.
    pub(super) fn reset(&mut self) {
        self.fired = None;
    }

    /// The weapon's ticks up to `now`, ms, one every [`TICK_MS`] from the
    /// last (the first call only sets the clock).
    pub(super) fn update(&mut self, now: u32) {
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
        let shot = Shot {
            at: GameTime(at_ms as u32),
            ticked: self.ticked.map(GameTime),
            draws: Draws::MIDDLE,
            aim,
            posture,
        };
        self.fired = Some(recoil::shot(self.fired, rule, &shot, &KitGame(self.scale)));
    }

    /// A shot at `at_ms` held as `hold` ([`hold_of`]), kicking `top` up and
    /// `side` across (pitch units, [`Kick::top`] and [`Kick::side`]).
    #[cfg(test)]
    pub(super) fn shot_with(&mut self, at_ms: f32, top: f32, side: f32, hold: (Aim, Posture)) {
        self.fire(at_ms, &self.kick.kicking(top, side), hold);
    }

    /// A shot at `at_ms` from the hip, standing, kicking `top` up and
    /// `side` across (pitch units, [`Kick::top`] and [`Kick::side`]).
    #[cfg(test)]
    pub(super) fn shot(&mut self, at_ms: f32, top: f32, side: f32) {
        self.shot_with(at_ms, top, side, (Aim::Hip, Posture::Standing));
    }

    /// A shot at `at_ms` with the middle of each range, as the bot
    /// predicts, held as `hold` ([`hold_of`]).
    pub(super) fn mean_shot(&mut self, at_ms: f32, hold: (Aim, Posture)) {
        let rule = self.kick.rule;
        self.fire(at_ms, &rule, hold);
    }

    /// A pitch turn `d`: the part of it the kick takes (the base pitch
    /// moves by `d` and this).
    pub(super) fn turn(&mut self, d: f32) -> f32 {
        self.fired.as_mut().map_or(0.0, |fired| fired.turned(d) - d)
    }
}

/// The shots a trigger gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Repeat {
    /// One after another while it is held.
    Held,
    /// So many a press, whatever the trigger does after it (`Gun::a_press`).
    Press(u32),
}

impl Repeat {
    pub(super) fn of(gun: &crate::v026g::bots::guns::Gun) -> Self {
        if gun.auto { Self::Held } else { Self::Press(gun.a_press) }
    }
}

/// When a trigger fires, tick by tick: an automatic weapon at the tick it
/// goes down and every shot interval after while it is held (never sooner
/// than an interval after the last shot); any other at the press, and the
/// rest of a press's shots an interval apart.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Cadence {
    next: Option<f32>,
    last: Option<f32>,
    down: bool,
    /// The shots of the last press still to come.
    left: u32,
}

impl Cadence {
    /// The tick `now` with the trigger `held`: each shot's time, ms, to
    /// `shot`.
    pub(super) fn tick(
        &mut self,
        now: u32,
        held: bool,
        repeat: Repeat,
        interval_ms: f32,
        mut shot: impl FnMut(f32),
    ) {
        let now_ms = now as f32;
        match repeat {
            Repeat::Held if held => {
                let earliest = self.last.map_or(now_ms, |last| last + interval_ms);
                let mut next = self.next.unwrap_or(now_ms.max(earliest));
                while next <= now_ms + 1e-3 {
                    shot(next);
                    self.last = Some(next);
                    next += interval_ms;
                }
                self.next = Some(next);
            }
            Repeat::Held => self.next = None,
            Repeat::Press(shots) => {
                if held && !self.down {
                    (self.left, self.next) = (shots, Some(now_ms));
                }
                while let Some(next) = self.next.filter(|&next| self.left > 0 && next <= now_ms + 1e-3) {
                    shot(next);
                    self.last = Some(next);
                    self.left -= 1;
                    self.next = Some(next + interval_ms);
                }
            }
        }
        self.down = held;
    }
}

/// [A241] An aimed shot's drift off the view, degrees toward the larger yaw (`atan2(-vx, vz)` of the bullet's velocity less the
/// shooter's view yaw; `kin::forward`), by the time since the aim began, ms: the mean over the live bots' aimed rifle and
/// submachine-gun bullets of each band, at the band's middle. Measured on the 114 PvB recordings of revision 97 (2026-12-13..15):
/// each bullet read from the recorded worlds' bullet section on its first path (none after a ricochet or a change of path), its
/// shooter named by the bullet, the shooter's view at the bullet's birth rebuilt from the recorded per-tick turns (to 0.01
/// degrees), the time since the aim began from the recorded AIM key. Bullets per band 89 (0-250 ms, -0.04: taken as 0) / 4,250 /
/// 5,735 / 5,673 / 10,941 / 9,271 / 37,149; every band's standard error 0.01 degrees or less. A flat angle: the same at 5-15 m
/// (+0.90) and 60-100 m (+0.88) after 1 s of aim, so not the muzzle's parallax. Rifles drift more than submachine guns after
/// 1 s (+0.92 / +0.73), a first shot less than a burst's (+0.64 / +0.85..1.00). Players' bullets drift the same way (+0.38 after
/// 1 s) and the players hold their view against it (-0.53 off the target's bearing), so their bullets land on him.
///
/// The table this replaces (2026-10-29, 0.16-0.41 degrees) was taken with the opposite sign: the counter turned the view
/// toward the drift, and live the bots' bullets passed +0.91 degrees off the target's bearing.
///
/// Read in the client (LIKELY the cause: the channel's value was not traced to degrees, so the table is the bullets'): while the aim key is down
/// (`[weapon+0x5E8]`, set by `instant_aim_start` 0x2E1B50, cleared by `instant_aim_end` 0x2E1BF0) the breath sway's horizontal term
/// `[weapon+0x2CC]` is added to the side kick in the recoil animation's horizontal channel (`get_recoil_expression` 0x2E1210,
/// `computed_horizontal_recoil_time` 0x2E3840: time `0.5 - clamp(x / 2 + sway)`). The term is `cos(2π phase)` times its amplitude
/// (`breath_vibration_calculator::tick` 0x31D6E0, `base_horizontal_amplitude`, `base_period`), its phase restarted at 0.25 on each
/// aim (`restart_on_aim` 0x31D970), so every aim begins the same swing. A player sees it: the camera turns with the head the bullet
/// leaves from (`instant_fire` 0x2E23A0), and his crosshair stays on the shot. The guns' `breath_vibration` (resources.db): the
/// rifles `base_period` 5 s, `base_horizontal_amplitude` 0.05; the submachine guns 10 s, 0.02; the RPK 20 s, 0.04. The recoil's
/// side kick has no side (`min/max_left_recoil` = `right` on every automatic but the A-91 and the VAL).
pub(super) const AIM_SWAY_DEG: [(u32, f32); 7] = [
    (125, 0.0),
    (375, 0.42),
    (625, 0.73),
    (875, 0.80),
    (1250, 0.85),
    (1750, 0.95),
    (2500, 0.85),
];

/// [A241] [`AIM_SWAY_DEG`] at `aim_ms` since the aim began, degrees toward the larger yaw: linear between its points, held at the
/// ends.
pub(super) fn aim_sway_deg(aim_ms: u32) -> f32 {
    let (first, last) = (AIM_SWAY_DEG[0], AIM_SWAY_DEG[AIM_SWAY_DEG.len() - 1]);
    if aim_ms <= first.0 {
        return first.1;
    }
    AIM_SWAY_DEG
        .windows(2)
        .find(|w| aim_ms <= w[1].0)
        .map_or(last.1, |w| {
            let f = (aim_ms - w[0].0) as f32 / (w[1].0 - w[0].0) as f32;
            w[0].1 + f * (w[1].1 - w[0].1)
        })
}

/// [A241] Whether `gun`'s aimed shots drift as [`AIM_SWAY_DEG`] measured: the automatics (rifles, submachine guns, machine guns),
/// whose bullets the table is; a shotgun's pellets drifted otherwise (A233: the SPAS-12 -0.65 in bursts), the scoped single shots
/// were not measured.
pub(super) fn sways(gun: &crate::v026g::bots::guns::Gun) -> bool {
    use crate::v026g::bots::guns::WeaponClass;
    matches!(gun.by_category, WeaponClass::Rifle | WeaponClass::Smg | WeaponClass::MachineGun)
}

/// [A241] Whether the client sways the bots' aimed automatic shots by [`AIM_SWAY_DEG`]: the bots' host says. The live server's
/// players' clients do (`game/driven.rs`); a bench only when it models it (`SRP_BENCH_AIM_SWAY=live`); every other test has none.
/// The bots' counter (`aim.combat.aim_sway_counter`) takes back only a sway that is there, so it is never measured without it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ClientSway {
    /// No sway: the counter holds.
    #[default]
    Absent,
    /// The live client's sway.
    Live,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::guns::guns;

    /// [A241] The aim sway is the live table at its points, linear between them and held at the ends; only the automatics sway.
    #[test]
    fn the_aim_sway_follows_the_live_table() {
        assert_eq!(aim_sway_deg(0), 0.0);
        assert_eq!(aim_sway_deg(625), 0.73);
        assert!((aim_sway_deg(750) - 0.765).abs() < 1e-4, "{}", aim_sway_deg(750));
        assert_eq!(aim_sway_deg(10_000), 0.85);
        assert!(AIM_SWAY_DEG.windows(2).all(|w| w[0].0 < w[1].0));
        for gun in guns() {
            let auto = matches!(gun.class(), "rifle" | "smg" | "mg");
            assert_eq!(sways(gun), auto, "{}", gun.item);
        }
    }

    #[test]
    fn every_bot_weapon_has_its_kick_at_its_rate_of_fire() {
        for gun in guns() {
            let kick = kick_of(gun.item);
            assert_eq!(kick.item, gun.item);
            assert_eq!(kick.rpm, gun.rpm, "{}", gun.item);
        }
        // the middle of the AKS-74U's 2.0 to 2.2
        assert!((kick_of("ak_74u").top(0.5) * TOP_DEG_PER_UNIT - 2.1).abs() < 1e-4);
        assert_eq!(kick_of("pkm").item, DEFAULT_KICK);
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
            cadence.tick(now, now <= 1_100, Repeat::Held, interval_ms, |t| recoil.mean_shot(t, hold_of(0)));
        }
        // 12 shots of 1.9 config degrees, each a little less than the last,
        // the last (at 1015 ms) in by 1150 ms
        let top = rise[1_150 / 50] * TOP_DEG_PER_UNIT;
        assert!((15.0..12.0 * 1.9).contains(&top), "{top}");
        assert!(rise[..=1_150 / 50].windows(2).all(|pair| pair[1] >= pair[0]), "{rise:?}");
        assert!(rise.last().unwrap().abs() * TOP_DEG_PER_UNIT < 0.5, "{rise:?}");
    }

    #[test]
    fn kit_recoil_scale_reduces_shot_climb() {
        let mut plain = Recoil::new(kick_of("ak_74u"));
        let mut gloved = Recoil::new(kick_of("ak_74u"));
        gloved.scaled(0.92);
        plain.update(0);
        gloved.update(0);
        plain.mean_shot(0.0, hold_of(0));
        gloved.mean_shot(0.0, hold_of(0));
        plain.update(100);
        gloved.update(100);
        assert!((gloved.y() - plain.y() * 0.92).abs() < 1e-5, "{} vs {}", gloved.y(), plain.y());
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
            cadence.tick(now, now <= 300, Repeat::Held, 100.0, |t| shots.push(t));
        }
        assert_eq!(shots, vec![0.0, 100.0, 200.0, 300.0]);
        // Let go and pressed again at once: not before an interval after
        // the last shot.
        let mut cadence = Cadence::default();
        shots.clear();
        for (now, held) in [(0, true), (50, false), (100, true), (150, true)] {
            cadence.tick(now, held, Repeat::Held, 150.0, |t| shots.push(t));
        }
        assert_eq!(shots, vec![0.0, 150.0]);
        // One round a press, held two ticks: one shot.
        let mut cadence = Cadence::default();
        shots.clear();
        for (now, held) in [(0, true), (50, true), (100, false), (150, true)] {
            cadence.tick(now, held, Repeat::Press(1), 200.0, |t| shots.push(t));
        }
        assert_eq!(shots, vec![0.0, 150.0]);
        // Three a press at 1100 a minute: the burst goes on with the trigger up, and a press is needed for the next.
        let mut cadence = Cadence::default();
        shots.clear();
        for now in (0..=600).step_by(50) {
            cadence.tick(now, [0, 400, 450].contains(&now), Repeat::Press(3), 55.0, |t| shots.push(t));
        }
        assert_eq!(shots, vec![0.0, 55.0, 110.0, 400.0, 455.0, 510.0]);
    }

    /// The clock's own rule: a hold leaves no shots of a press to come, so a gun of presses on the same clock has none before its own
    /// press. The bots never ask it of the clock: another gun in hand begins a new one (`Reflex::in_hand`).
    #[test]
    fn a_hold_leaves_no_shot_to_a_gun_of_presses() {
        let mut cadence = Cadence::default();
        let mut shots = Vec::new();
        // 750 a minute, held to 200 ms: the next would come at 240.
        for now in (0..=200).step_by(50) {
            cadence.tick(now, true, Repeat::Held, 80.0, |t| shots.push(t));
        }
        assert_eq!(shots, vec![0.0, 80.0, 160.0]);
        shots.clear();
        for now in (250..=1_000).step_by(50) {
            cadence.tick(now, now == 800, Repeat::Press(1), 200.0, |t| shots.push(t));
        }
        assert_eq!((shots, cadence.left), (vec![800.0], 0));
    }
}
