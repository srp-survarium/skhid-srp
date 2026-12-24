//! What the keys ask of a player's hands: which gun to take, and which keys went down or up.

use crate::posture::Keys;

/// The two guns a player carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gun {
    First,
    Second,
}

impl Gun {
    pub const BOTH: [Gun; 2] = [Gun::First, Gun::Second];

    const fn other(self) -> Gun {
        match self {
            Gun::First => Gun::Second,
            Gun::Second => Gun::First,
        }
    }

    /// The gun the keys ask for: by its own key, or the other than the one in hand by the key of the next or the previous,
    /// which says more. Whoever has no gun in hand has no other.
    pub fn asked(keys: Keys, in_hand: Option<Gun>) -> Option<Gun> {
        match in_hand {
            Some(gun) if keys.hold(Keys::NEXT_GUN | Keys::PREVIOUS_GUN) => Some(gun.other()),
            _ if keys.hold(Keys::SECOND_GUN) => Some(Gun::Second),
            _ if keys.hold(Keys::FIRST_GUN) => Some(Gun::First),
            _ => None,
        }
    }
}

/// What a key did between two inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Down,
    Up,
}

impl Press {
    pub fn of(key: u32, before: Keys, now: Keys) -> Option<Press> {
        match (before.hold(key), now.hold(key)) {
            (false, true) => Some(Press::Down),
            (true, false) => Some(Press::Up),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gun_is_asked_for_by_its_key_or_as_the_other() {
        let asked = |keys, in_hand| Gun::asked(Keys(keys), in_hand);
        assert_eq!(asked(0, Some(Gun::First)), None);
        assert_eq!(asked(Keys::FIRST_GUN, None), Some(Gun::First));
        assert_eq!(asked(Keys::FIRST_GUN | Keys::SECOND_GUN, Some(Gun::Second)), Some(Gun::Second));
        assert_eq!(asked(Keys::NEXT_GUN, Some(Gun::First)), Some(Gun::Second));
        assert_eq!(asked(Keys::PREVIOUS_GUN | Keys::SECOND_GUN, Some(Gun::Second)), Some(Gun::First));
        assert_eq!(asked(Keys::NEXT_GUN, None), None);
    }

    #[test]
    fn a_key_goes_down_once() {
        let of = |before, now| Press::of(Keys::DROP, Keys(before), Keys(now));
        assert_eq!(of(0, Keys::DROP), Some(Press::Down));
        assert_eq!(of(Keys::DROP, Keys::DROP), None);
        assert_eq!(of(Keys::DROP, Keys::USE), Some(Press::Up));
    }
}
