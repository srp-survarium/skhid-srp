//! How far out each torso model and each back pack needs a slung rifle. The tables are measured from the game's
//! models and written by `scripts/slung-depth/measure.py`; they are never typed.

use weapon_modules::DictId;

/// A line a torso model: its path under `models/`, then the mm that the gun goes out from the clips' place (below 0: in
/// toward his back) for a straight back and for a bent one, tabs between. Whole numbers: the client's arena cannot
/// link what reading a fraction needs.
const TORSOS: &str = include_str!("torso.tsv");
/// The same of the models of the back slot. A pack that the gun does not reach has -60: the torso decides.
const BACKS: &str = include_str!("back.tsv");
/// Of a torso that the table does not have, nor any size of it: the middle of the table's range, so that it is wrong
/// by no more than that either way.
const UNKNOWN: Need = Need { upright: 0.029, bent: 0.029 };
/// Of a pack that the table does not have: the middle pack's.
const UNKNOWN_BACK_M: f32 = 0.17;
const UNKNOWN_BACK: Need = Need { upright: UNKNOWN_BACK_M, bent: UNKNOWN_BACK_M };
/// A torso that needs no more than this, either way, is left as the clip has it.
const LEAST_M: f32 = 0.005;
/// A torso piece that needs so much is bulky: a man in it plays the twin of a clip that has one.
const BULKY_M: f32 = 0.029;

/// How far out a slung rifle goes, m, for a back that is straight and one that is bent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Need {
    pub upright: f32,
    pub bent: f32,
}

impl Need {
    /// Over one another, as a pack on a torso: whichever stands out further.
    pub fn deeper(self, other: Need) -> Need {
        Need { upright: self.upright.max(other.upright), bent: self.bent.max(other.bent) }
    }

    /// At a back that is so `bend` bent, 0 to 1.
    pub fn metres(self, bend: f32) -> f32 {
        let metres = self.upright + (self.bent - self.upright) * bend;
        if metres > -LEAST_M && metres < LEAST_M { 0.0 } else { metres }
    }
}

/// What a model needs, as far as it is known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Depth {
    Measured(Need),
    /// Not in the table: the most that any size of it needs, or a middle one. Worth a line in the log.
    Guessed(Need),
}

impl Depth {
    pub fn need(self) -> Need {
        let (Depth::Measured(need) | Depth::Guessed(need)) = self;
        need
    }

    /// Of a measured model alone: a guess is no reason to give a man another clip.
    pub fn is_bulky(self) -> bool {
        matches!(self, Depth::Measured(need) if need.upright >= BULKY_M)
    }
}

fn rows(table: &'static str) -> impl Iterator<Item = (&'static str, Need)> {
    table.lines().filter(|line| !line.starts_with('#')).filter_map(|line| {
        let mut words = line.split('\t');
        let model = words.next()?;
        let mut metres = || Some(f32::from(words.next()?.trim().parse::<i16>().ok()?) / 1000.0);
        Some((model, Need { upright: metres()?, bent: metres()? }))
    })
}

/// A model's path without its size: `x_torso_s2_prem` and `x_torso_s1` are both `x_torso`.
fn family(model: &str) -> &str {
    model.find("_torso").map_or(model, |at| &model[..at + "_torso".len()])
}

/// What a torso model needs.
pub fn depth_of(model: &str) -> Depth {
    if let Some((_, need)) = rows(TORSOS).find(|&(row, _)| row == model) {
        return Depth::Measured(need);
    }
    let sizes = rows(TORSOS).filter(|&(row, _)| family(row) == family(model)).map(|(_, need)| need);
    Depth::Guessed(sizes.reduce(Need::deeper).unwrap_or(UNKNOWN))
}

/// What a model of the back slot needs.
pub fn back_depth_of(model: &str) -> Depth {
    rows(BACKS).find(|&(row, _)| row == model).map_or(Depth::Guessed(UNKNOWN_BACK), |(_, need)| Depth::Measured(need))
}

/// The dictionary id of the slot whose number ends a skin's name, which the game makes of `<id>_` a slot.
pub fn id_at_end(skin_name: &[u8]) -> Option<DictId> {
    let name = skin_name.strip_suffix(b"_")?;
    let digits = &name[name.iter().rposition(|byte| !byte.is_ascii_digit()).map_or(0, |at| at + 1)..];
    DictId::new(core::str::from_utf8(digits).ok()?.parse().ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: Need = Need { upright: 0.05, bent: 0.01 };

    #[test]
    fn every_line_of_a_table_is_a_model_with_its_two_depths() {
        for table in [TORSOS, BACKS] {
            assert_eq!(rows(table).count(), table.lines().filter(|line| !line.starts_with('#')).count());
            assert!(rows(table).all(|(_, need)| (-0.06..=0.4).contains(&need.upright) && (-0.06..=0.4).contains(&need.bent)));
        }
        assert!(rows(TORSOS).all(|(model, _)| model.contains("_torso")));
        assert!(rows(BACKS).count() > 0);
    }

    #[test]
    fn a_model_of_a_table_has_its_own_depth_and_another_a_safe_one() {
        let (model, need) = rows(TORSOS).find(|&(_, need)| need.upright > LEAST_M).unwrap();
        assert_eq!(depth_of(model), Depth::Measured(need));
        let another_size = [family(model), "_s9"].concat();
        assert!(matches!(depth_of(&another_size), Depth::Guessed(guess) if guess.upright >= need.upright));
        assert_eq!(depth_of("character/human/nobody/nobody_torso_s1"), Depth::Guessed(UNKNOWN));
        let (pack, need) = rows(BACKS).next().unwrap();
        assert_eq!(back_depth_of(pack), Depth::Measured(need));
        assert_eq!(back_depth_of("character/human/nobody/nobody_back"), Depth::Guessed(UNKNOWN_BACK));
    }

    #[test]
    fn a_need_goes_from_the_straight_backs_to_the_bent_ones_and_a_pack_over_a_torso_takes_the_deeper() {
        assert!((UP.metres(0.0) - 0.05).abs() < 1e-6 && (UP.metres(1.0) - 0.01).abs() < 1e-6);
        assert!((UP.metres(0.5) - 0.03).abs() < 1e-6);
        assert_eq!(Need { upright: 0.004, bent: -0.004 }.metres(0.0), 0.0);
        let pack = Need { upright: 0.02, bent: 0.08 };
        assert_eq!(UP.deeper(pack), Need { upright: 0.05, bent: 0.08 });
        assert!(Depth::Measured(Need { upright: BULKY_M, bent: 0.0 }).is_bulky() && !Depth::Measured(Need { upright: 0.02, bent: 0.05 }).is_bulky());
        assert!(!Depth::Guessed(UP).is_bulky());
    }

    #[test]
    fn the_last_number_of_a_skins_name_is_the_slot_just_made() {
        assert_eq!(id_at_end(b"12_M0A1B2C3D_0_1357_"), DictId::new(1357));
        assert_eq!(id_at_end(b"805_"), DictId::new(805));
        assert_eq!(id_at_end(b"12_M0A1B2C3D_"), None);
        assert_eq!(id_at_end(b"0_"), None);
        assert_eq!(id_at_end(b""), None);
    }
}
