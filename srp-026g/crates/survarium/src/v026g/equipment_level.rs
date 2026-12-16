//! Public equipment levels. Keep the original grades as data keys for prices,
//! item tuning, saved matches and the game's existing room protocol.
#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, serde::Serialize, serde::Deserialize)]
pub enum EquipmentLevel {
    One,
    Two,
    Three,
}

impl EquipmentLevel {
    pub const ALL: [Self; 3] = [Self::One, Self::Two, Self::Three];

    /// Starter gear (grade zero) plays in the first level.
    pub const fn from_grade(grade: u8) -> Self {
        match grade {
            0..=6 => Self::One,
            7..=10 => Self::Two,
            _ => Self::Three,
        }
    }

    pub fn from_match(grade: u16) -> Self {
        Self::from_grade(grade.min(u16::from(u8::MAX)) as u8)
    }

    pub const fn number(self) -> u8 {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
        }
    }

    /// The inclusive room cap also represents this level in legacy grade fields.
    pub const fn cap(self) -> u8 {
        match self {
            Self::One => 6,
            Self::Two => 10,
            Self::Three => 15,
        }
    }

    pub const fn grades(self) -> (u8, u8) {
        let start = match self {
            Self::One => 0,
            Self::Two => Self::One.cap() + 1,
            Self::Three => Self::Two.cap() + 1,
        };
        (start, self.cap())
    }

    pub const fn next(self) -> Self {
        match self {
            Self::One => Self::Two,
            Self::Two | Self::Three => Self::Three,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EquipmentLevel as Level;

    #[test]
    fn all_grades_and_room_caps_map_to_three_levels() {
        for (index, grades) in [0..=6, 7..=10, 11..=15].into_iter().enumerate() {
            let level = Level::ALL[index];
            assert_eq!(level.number(), index as u8 + 1);
            assert_eq!(level.cap(), *grades.end());
            for grade in grades {
                assert_eq!(Level::from_grade(grade), level);
            }
        }
        assert_eq!(Level::Three.next(), Level::Three);
    }
}
