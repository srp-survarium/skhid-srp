//! How far out each torso model needs a slung rifle. The table is measured from the game's models and written by
//! `scripts/slung-depth/measure.py`; it is never typed.

use weapon_modules::DictId;

/// A line a torso model: its path under `models/`, a tab, the mm that the gun goes out from the clips' place (below
/// 0: in toward his back). Whole numbers: the client's arena cannot link what reading a fraction needs.
const TABLE: &str = include_str!("torso.tsv");
/// Of a model that the table does not have, nor any size of it: the middle of the table's range, so that it is wrong
/// by no more than that either way.
const UNKNOWN_M: f32 = 0.029;
/// A torso that needs no more than this, either way, is left as the clip has it.
const LEAST_M: f32 = 0.005;
/// A torso piece that needs so much is bulky: a man in it plays the twin of a clip that has one.
const BULKY_M: f32 = 0.029;

/// What a torso model needs, m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Depth {
    Measured(f32),
    /// Not in the table: the most that any size of it needs, or [`UNKNOWN_M`]. Worth a line in the log.
    Guessed(f32),
}

impl Depth {
    pub fn metres(self) -> f32 {
        let (Depth::Measured(metres) | Depth::Guessed(metres)) = self;
        if metres > -LEAST_M && metres < LEAST_M { 0.0 } else { metres }
    }

    /// Of a measured model alone: a guess is no reason to give a man another clip.
    pub fn is_bulky(self) -> bool {
        matches!(self, Depth::Measured(metres) if metres >= BULKY_M)
    }
}

fn rows() -> impl Iterator<Item = (&'static str, f32)> {
    TABLE.lines().filter(|line| !line.starts_with('#')).filter_map(|line| {
        let (model, mm) = line.split_once('\t')?;
        Some((model, f32::from(mm.trim().parse::<i16>().ok()?) / 1000.0))
    })
}

/// A model's path without its size: `x_torso_s2_prem` and `x_torso_s1` are both `x_torso`.
fn family(model: &str) -> &str {
    model.find("_torso").map_or(model, |at| &model[..at + "_torso".len()])
}

pub fn depth_of(model: &str) -> Depth {
    if let Some((_, metres)) = rows().find(|&(row, _)| row == model) {
        return Depth::Measured(metres);
    }
    let sizes = rows().filter(|&(row, _)| family(row) == family(model)).map(|(_, metres)| metres);
    Depth::Guessed(sizes.reduce(f32::max).unwrap_or(UNKNOWN_M))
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

    #[test]
    fn every_line_of_the_table_is_a_torso_model_with_its_depth() {
        let lines = TABLE.lines().filter(|line| !line.starts_with('#')).count();
        assert_eq!(rows().count(), lines);
        assert!(rows().all(|(model, metres)| model.contains("_torso") && (-0.06..0.2).contains(&metres)));
    }

    #[test]
    fn a_model_of_the_table_has_its_own_depth_and_another_a_safe_one() {
        let (model, metres) = rows().find(|&(_, metres)| metres > LEAST_M).unwrap();
        assert_eq!(depth_of(model), Depth::Measured(metres));
        let another_size = [family(model), "_s9"].concat();
        assert!(matches!(depth_of(&another_size), Depth::Guessed(guess) if guess >= metres));
        assert_eq!(depth_of("character/human/nobody/nobody_torso_s1"), Depth::Guessed(UNKNOWN_M));
        assert_eq!(Depth::Measured(0.004).metres(), 0.0);
        assert!(Depth::Measured(BULKY_M).is_bulky() && !Depth::Measured(0.02).is_bulky());
        assert!(!Depth::Guessed(0.05).is_bulky());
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
