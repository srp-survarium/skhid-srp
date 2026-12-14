//! The bots of a weapon lab match (`docs/notes/weapon-lab.md`, "Bots"): the
//! weapon rows of the game data with a lab table's values over them, and the
//! guns and kicks the bots make of those rows, as they make the game data's
//! ([`guns::Table`], [`recoil::kicks_of`]). One per distinct table, kept for
//! good (a `Gun` and a `Kick` are `&'static`): a lab server's, where a save is
//! a person's.

use std::sync::Mutex;

use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::loadouts::Loadout;
use survarium::v026g::skills::MODIFIERS;
use survarium::v026g::weapons::{Optic, WeaponParams};
use weapon_lab::{Stat, Table, WeaponId};

use super::guns;
use super::recoil::{self, Kick};

/// What the bots fire by under one table of weapon values.
#[derive(Clone, Copy, Debug)]
pub struct Weapons {
    pub guns: guns::Table,
    pub kicks: &'static [Kick],
}

impl Weapons {
    /// The game data's: what every match that is no lab match has, and a lab
    /// match under version 0.
    pub fn game_data() -> Self {
        Self { guns: guns::Table::process(), kicks: recoil::kicks() }
    }

    /// The game data's rows with `table` over them ([`tuned`]). The same
    /// table gives the same guns again.
    pub fn under(table: &Table) -> Self {
        if table.is_empty() {
            return Self::game_data();
        }
        static MADE: Mutex<Vec<(&'static Table, Weapons)>> = Mutex::new(Vec::new());
        let mut made = MADE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((_, weapons)) = made.iter().find(|(of, _)| **of == *table) {
            return *weapons;
        }
        let table: &'static Table = Box::leak(Box::new(*table));
        let weapons = Self::with_table(survarium::v026g::weapons::all().iter().map(|w| tuned(w, table)).collect(), table);
        made.push((table, weapons));
        weapons
    }

    /// Of the weapon rows `rows`.
    pub fn of(rows: Vec<WeaponParams>) -> Self {
        Self::with_table(rows, &Table::EMPTY)
    }

    fn with_table(rows: Vec<WeaponParams>, table: &'static Table) -> Self {
        let guns = guns::Table::of(rows);
        let mut kicks = recoil::kicks_of(guns.weapons);
        if !table.is_empty() {
            let bank = crate::v026g::weapon_lab::patterns();
            for (kick, w) in kicks.iter_mut().zip(guns.weapons) {
                if let Some(id) = WeaponId::new(w.dict_id) {
                    kick.pattern = table.pattern(id, bank).map(|rule| recoil::Pattern {
                        rule, table, id, zoom: w.optic.zoom().recip(),
                    });
                }
            }
        }
        Self { guns, kicks: Box::leak(kicks.into_boxed_slice()) }
    }

    /// A kit's arms with these weapons, as [`guns::Arms::of_kit`] makes the
    /// game data's: the gun's own modifications and the kit's factors over
    /// the table's base values.
    pub fn arms(&self, kit: &Loadout, modifiers: &[f32; MODIFIERS]) -> Option<&'static guns::Arms> {
        let on = survarium::v026g::loadouts::upgrades_on();
        let arms = guns::arms_in(self.guns, Dictionary::shared(), kit, modifiers, on)?;
        Some(Box::leak(Box::new(arms)))
    }
}

/// The weapon row `w` with each value `table` names for it. A value the bots
/// read nothing of (the stock's hit, the weight, the sway, the camera shake's
/// time, the spread a reload adds) changes nothing here: the games apply it.
pub fn tuned(w: &WeaponParams, table: &Table) -> WeaponParams {
    let mut tuned = *w;
    let Some(weapon) = WeaponId::new(w.dict_id) else {
        return tuned;
    };
    // Patch 274's keys of the weapon's config, the table's over them, parsed as the game data's are.
    let mut keys = survarium::v026g::weapons::recoil_keys_of(w.dict_id).unwrap_or_default();
    for entry in table.of(weapon) {
        match entry.stat() {
            Stat::TopGrowthLimit => keys.top_recoil_growth_limit = entry.value(),
            Stat::LeftGrowthLimit => keys.left_recoil_growth_limit = entry.value(),
            Stat::RightGrowthLimit => keys.right_recoil_growth_limit = entry.value(),
            stat => if let Some(value) = entry.value() { set(&mut tuned, &mut keys, stat, value); },
        }
    }
    // A disabled ramp has no stop. Passing a stop alone to Tuning::parse
    // would discard every other setting on this weapon.
    for (rate, stop) in [
        (keys.top_recoil_growth, &mut keys.top_recoil_growth_limit),
        (keys.left_recoil_growth, &mut keys.left_recoil_growth_limit),
        (keys.right_recoil_growth, &mut keys.right_recoil_growth_limit),
    ] {
        if rate.unwrap_or_default() == 0.0 { *stop = None; }
    }
    tuned.recoil_tuning = ::recoil::Tuning::parse(keys).unwrap_or(w.recoil_tuning);
    tuned
}

fn set(w: &mut WeaponParams, keys: &mut ::recoil::Keys, stat: Stat, value: f32) {
    match stat {
        // Selected separately on the kick in Weapons::with_table.
        Stat::RecoilVersion | Stat::V2Vertical | Stat::V2Horizontal | Stat::V2Randomness
        | Stat::V2Camera | Stat::V2Arms | Stat::V2Gun | Stat::V2HipP
        | Stat::V2HipI | Stat::V2HipD | Stat::V2HipCooldown | Stat::V2HipRecovery
        | Stat::V2HipAccuracy | Stat::V2HipStrength | Stat::V2HipAngle | Stat::V2HipSpread
        | Stat::V2HipZoomKick | Stat::V2HipZoomSpread | Stat::V2AimP | Stat::V2AimI
        | Stat::V2AimD | Stat::V2AimCooldown | Stat::V2AimRecovery | Stat::V2AimAccuracy
        | Stat::V2AimStrength | Stat::V2AimAngle | Stat::V2AimSpread | Stat::V2AimZoomKick
        | Stat::V2AimZoomSpread => {}
        Stat::Damage => w.bullet_damage = value,
        Stat::Pierce => w.bullet_pierce = value,
        Stat::Stopping => w.stopping_power = value,
        Stat::StaminaDamage => w.stamina_damage = value,
        Stat::NearM => w.max_damage_distance = value,
        Stat::FarM => w.min_damage_distance = value,
        Stat::FarDamage => w.min_damage_amount = value,
        Stat::Rpm => w.rounds_per_minute = (value.round() as u32).max(1),
        Stat::Magazine => w.magazine_capacity = (value.round() as u32).max(1),
        // The other clip of a two-clip reload plays at the first's pace
        // (`reload_share` is a ratio), so it follows.
        Stat::Reload => w.reload_time = value,
        Stat::ReloadStart => w.reload_start_time = value,
        Stat::ReloadEnd => w.reload_end_time = value,
        // A gun with no chamber state chambers nothing, whatever the table.
        Stat::Chamber => w.chamber_a_round_time = value,
        Stat::AimTime => w.aim_time = value,
        Stat::ShowTime => w.show_time = value,
        Stat::HideTime => w.hide_time = value,
        // A scope's zoom is the scope's own.
        Stat::Zoom => {
            if let Optic::Iron { .. } = w.optic {
                w.optic = Optic::Iron { zoom: 1.0 / value };
            }
        }
        Stat::Movement => w.movement_speed_modifier = value,
        Stat::Spread => w.dispersion.base = value,
        Stat::ShotSpread => w.dispersion.one_shot = value,
        Stat::MaxSpread => w.dispersion.max = value,
        Stat::SpreadGrowth => w.dispersion.growth_speed = value,
        Stat::AimSpeed => w.dispersion.speed_of_aiming = value,
        Stat::HipSpread => w.dispersion.from_the_hip = value,
        Stat::AimSpread => w.dispersion.aim = value,
        Stat::Recoil => w.recoil_power = value,
        Stat::TopMin => w.top_recoil.0 = value,
        Stat::TopMax => w.top_recoil.1 = value,
        Stat::LeftMin => w.left_recoil.0 = value,
        Stat::LeftMax => w.left_recoil.1 = value,
        Stat::RightMin => w.right_recoil.0 = value,
        Stat::RightMax => w.right_recoil.1 = value,
        Stat::PidP => w.recoil_gains.0 = value,
        Stat::PidI => w.recoil_gains.1 = value,
        Stat::PidD => w.recoil_gains.2 = value,
        Stat::ShakeMin => w.shake_recoil.0 = value,
        Stat::ShakeMax => w.shake_recoil.1 = value,
        // Patch 274's keys: a table names one only where it differs from the
        // weapon's own (a kick's time then a fixed time, as in the games).
        Stat::RecoilDelay => keys.compensation_delay = Some(value),
        Stat::KickTime => keys.kick_time = Some(value),
        Stat::RecoilLimit => keys.recoil_limit = Some(value),
        Stat::SideLimit => keys.side_recoil_limit = Some(value),
        Stat::ShakeLimit => keys.shake_recoil_limit = Some(value),
        Stat::TopGrowth => keys.top_recoil_growth = Some(value),
        Stat::LeftGrowth => keys.left_recoil_growth = Some(value),
        Stat::RightGrowth => keys.right_recoil_growth = Some(value),
        // Optional numbers handled in tuned, including explicit clears.
        Stat::TopGrowthLimit | Stat::LeftGrowthLimit | Stat::RightGrowthLimit => {},
        Stat::FirstShot => keys.first_shot_recoil_scale = Some(value),
        Stat::FirstShotAfter => keys.first_shot_reset_time = Some(value),
        Stat::AimedRecoil => keys.aimed_recoil_scale = Some(value),
        Stat::CrouchRecoil => keys.crouch_recoil_scale = Some(value),
        // Clients pose the shot clips of every player, including the server's bots.
        Stat::CameraUp | Stat::CameraSide | Stat::CameraProfile
        | Stat::GunBack | Stat::GunUp | Stat::GunSide => {},
        Stat::Armor | Stat::Back | Stat::Arms | Stat::Anomaly | Stat::SetMovement | Stat::SetDispersion
        | Stat::SetCarry | Stat::SetAim | Stat::SetSynergy | Stat::SetBreath | Stat::SetBlast | Stat::SetQuiet => {},
        Stat::Melee | Stat::Weight | Stat::ReloadSpread | Stat::ShakeTime | Stat::SwayH | Stat::SwayV | Stat::SwayPeriod => {}
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use survarium::v026g::maps::RuleMode;
    use weapon_lab::wire::{Place, SaveId};
    use weapon_lab::{Entry, Version};

    use super::*;
    use crate::v026g::bots::recoil::kick_in;
    use crate::v026g::bots::trace::Trace;
    use crate::v026g::bots::tuning::Tuning;
    use crate::v026g::bots::view::Clock;
    use crate::v026g::bots::{Bots, START_AFTER_MS};
    use crate::v026g::weapon_lab::{Event, Lab, Places};

    /// A table of (weapon item, value, number) entries.
    fn table(entries: &[(&str, Stat, f32)]) -> Table {
        let mut table = Table::EMPTY;
        for &(name, stat, value) in entries {
            let weapon = WeaponId::new(Dictionary::shared().item_named(name).unwrap().dict_id).unwrap();
            table.insert(Entry::new(weapon, stat, value).unwrap()).unwrap();
        }
        table
    }

    /// Under no table the bots' weapons are the game data's own; under a
    /// table, each gun it names has its values and every other gun is as the
    /// game data makes it; the same table gives the same guns again.
    #[test]
    fn a_tables_weapons_are_the_game_datas_with_its_values() {
        let data = Weapons::game_data();
        assert!(std::ptr::eq(Weapons::under(&Table::EMPTY).guns.guns, data.guns.guns));
        let table = table(&[
            ("uzi", Stat::Rpm, 900.0),
            ("uzi", Stat::Magazine, 50.0),
            ("uzi", Stat::Reload, 4.0),
            ("uzi", Stat::TopMax, 6.0),
            ("uzi", Stat::KickTime, 0.25),
        ]);
        let lab = Weapons::under(&table);
        assert!(std::ptr::eq(Weapons::under(&table).guns.guns, lab.guns.guns));
        let (uzi, was) = (guns::gun_in(lab.guns.guns, "uzi").unwrap(), guns::gun("uzi").unwrap());
        assert_eq!((uzi.rpm, uzi.magazine), (900, 50));
        assert_eq!(uzi.reload_ms(0, 50), 4_000);
        assert_eq!(guns::Gun { rpm: was.rpm, magazine: was.magazine, reload: was.reload, ..*uzi }, *was);
        let kick = kick_in(lab.kicks, "uzi");
        assert_eq!((kick.rpm, kick.top_deg.1), (900, 6.0));
        for gun in data.guns.guns.iter().filter(|gun| gun.item != "uzi") {
            assert_eq!(guns::gun_in(lab.guns.guns, gun.item), Some(gun));
            assert_eq!(kick_in(lab.kicks, gun.item), kick_in(data.kicks, gun.item));
        }
    }

    #[test]
    fn v1_growth_on_a_held_gun_uses_the_run_already_in_progress() {
        use ::recoil::{Aim, Posture};
        let base = [
            ("uzi", Stat::Rpm, 600.0), ("uzi", Stat::TopMin, 1.0), ("uzi", Stat::TopMax, 1.0),
            ("uzi", Stat::FirstShot, 1.0), ("uzi", Stat::FirstShotAfter, 0.3),
            ("uzi", Stat::RecoilLimit, 0.0), ("uzi", Stat::SideLimit, 0.0), ("uzi", Stat::ShakeLimit, 2.0),
        ];
        let before = Weapons::under(&table(&base));
        let mut edits = base.to_vec();
        edits.extend([("uzi", Stat::TopGrowth, 0.25), ("uzi", Stat::TopGrowthLimit, 1.5)]);
        let after = Weapons::under(&table(&edits));
        let mut held = recoil::Recoil::new(kick_in(before.kicks, "uzi"));
        held.update(0);
        for (i, total) in [1.0, 2.25, 3.75, 5.25].into_iter().enumerate() {
            if i == 1 { held.retune(after.kicks); }
            held.mean_shot(i as f32 * 100.0, (Aim::Hip, Posture::Standing));
            held.update((i as u32 + 1) * 100);
            assert!((held.y() * ::recoil::TOP_PER_UNIT - total).abs() < 1e-4);
        }
    }

    /// Run with the generated lab bank and the game data it was built for.
    #[test]
    fn held_pattern_resets_only_when_the_version_changes() {
        use ::recoil::{Aim, Posture};
        if std::env::var_os("SRP_LAB_RECOIL").is_none() {
            return;
        }
        let stock = Weapons::game_data();
        let lab = Weapons::under(&table(&[("ak_12", Stat::RecoilVersion, 2.0), ("ak_12", Stat::Rpm, 600.0)]));
        let kick = kick_in(lab.kicks, "ak_12");
        assert!(kick.pattern.is_some());
        let mut held = recoil::Recoil::new(kick);
        held.update(0);
        held.mean_shot(0.0, (Aim::Aimed, Posture::Standing));
        held.update(100);
        assert!((held.y() - 0.0125).abs() < 1e-6);
        let tuned = Weapons::under(&table(&[("ak_12", Stat::RecoilVersion, 2.0), ("ak_12", Stat::V2Vertical, 0.0)]));
        held.retune(tuned.kicks);
        assert!((held.y() - 0.0125).abs() < 1e-6);
        held.mean_shot(100.0, (Aim::Aimed, Posture::Standing));
        held.update(190);
        assert!((held.y() - 0.0125).abs() < 1e-6);
        assert!(held.x() < 0.0);
        held.retune(stock.kicks);
        assert_eq!((held.x(), held.y()), (0.0, 0.0));
        let id = WeaponId::new(Dictionary::shared().item_named("ak_12").unwrap().dict_id).unwrap();
        let mut edits = table(&[("ak_12", Stat::RecoilVersion, 2.0), ("ak_12", Stat::Rpm, 600.0)]);
        edits.insert(Entry::indexed(id, Stat::V2AimStrength, 1, 2.5).unwrap()).unwrap();
        held.retune(Weapons::under(&edits).kicks);
        held.mean_shot(190.0, (Aim::Aimed, Posture::Standing));
        held.update(290);
        assert!((held.y() - 0.025).abs() < 1e-6);
    }

    /// A lab whose version 1, `table`, is switched to at `at`.
    fn lab_of(table: Table, at: u32) -> Lab {
        let mut lab = Lab::default();
        let saver = Place::new(1).unwrap();
        lab.step(Event::Saved { place: saver, save: SaveId(1), table: Box::new(table) }, Places::default());
        lab.step(Event::Switched { place: saver, at }, Places::default());
        lab
    }

    /// A bot's weapons are the game data's up to the switch's tick and the table's from it: the gun in its hands (a
    /// magazine over the new size holds the new size), its kits' (its next life's) and the kicks it kicks by.
    #[test]
    fn a_lab_bot_fires_by_the_values_in_force_at_the_tick_it_plays() {
        let mut bots = Bots::new(
            0x1AB,
            RuleMode::Batteries,
            0,
            &[0, 1],
            &[true, false],
            &[Some("flanker"), None],
            Arc::new(Tuning::default()),
            Trace::none(0),
        );
        bots.entered(0, true, 100);
        let clock = |clock| Clock { clock, time_left_s: 600.0, total_s: 900.0, playing: false };
        let at = 100 + START_AFTER_MS + 1_000;
        let was = bots.bots[0].as_ref().unwrap().reflex.held_gun();
        let table = table(&[(was.item, Stat::Rpm, was.rpm as f32 + 300.0), (was.item, Stat::Magazine, 3.0)]);
        let lab = lab_of(table, at);
        bots.poll_lab(clock(at - 200), Some(&lab));
        let bot = bots.bots[0].as_mut().unwrap();
        assert_eq!(bot.lab, Version::GAME_DATA);
        assert!(std::ptr::eq(bot.reflex.held_gun(), was));
        assert_eq!(bot.reflex.hands().primary.rounds, was.magazine);
        bots.poll_lab(clock(at), Some(&lab));
        let bot = bots.bots[0].as_mut().unwrap();
        assert_eq!(bot.lab, Version::new(1));
        let held = bot.reflex.held_gun();
        assert_eq!((held.item, held.rpm, held.magazine), (was.item, was.rpm + 300, 3));
        assert_eq!(bot.reflex.hands().primary.rounds, 3);
        assert_eq!(bot.kits[0].0.primary.0.magazine, 3);
        let kicks = Weapons::under(&table).kicks;
        assert!(std::ptr::eq(bot.reflex.kicks().0, kicks));
        bot.new_life(0.5, None, mapdata::Vec3::ZERO);
        assert_eq!(bot.reflex.hands().primary.rounds, 3);
        assert!(std::ptr::eq(bot.reflex.kicks().0, kicks));
    }
}
