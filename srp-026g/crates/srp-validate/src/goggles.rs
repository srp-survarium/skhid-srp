//! What a player's game tells the match server as he brings a mission's night vision goggles down or pushes them up
//! (`docs/notes/night_vision.md`): client report kind 11, so that whoever watches him sees as he does.
//!
//! The match link keeps no order between two messages, and one that is resent may come twice, so each switch has a
//! number.

/// One switch of the goggles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switched {
    /// One more than the game's switch before.
    pub number: u16,
    pub down: bool,
}

impl Switched {
    pub(crate) const SIZE: usize = 3;

    /// Whether it says something newer than the switch of the number `newest` did; a connection's first always does.
    pub fn follows(self, newest: Option<u16>) -> bool {
        newest.is_none_or(|newest| (1..0x8000).contains(&self.number.wrapping_sub(newest)))
    }

    pub(crate) fn write(self, body: &mut [u8]) -> Option<usize> {
        let [low, high] = self.number.to_le_bytes();
        body.get_mut(..Self::SIZE)?.copy_from_slice(&[low, high, u8::from(self.down)]);
        Some(Self::SIZE)
    }

    pub(crate) fn parse(body: &[u8]) -> Option<Switched> {
        match *body {
            [low, high, down @ (0 | 1)] => Some(Switched { number: u16::from_le_bytes([low, high]), down: down == 1 }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_goes_and_comes_as_it_was() {
        for down in [false, true] {
            let switched = Switched { number: 0x1234, down };
            let mut body = [0; Switched::SIZE];
            assert_eq!(switched.write(&mut body), Some(Switched::SIZE));
            assert_eq!(Switched::parse(&body), Some(switched));
        }
        for bad in [&[0, 0, 2][..], &[0, 0], &[0, 0, 1, 0]] {
            assert_eq!(Switched::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_copy_and_an_older_switch_are_not_taken() {
        let at = |number| Switched { number, down: true };
        assert!(at(7).follows(None));
        assert!(at(8).follows(Some(7)));
        assert!(!at(7).follows(Some(7)));
        assert!(!at(6).follows(Some(7)));
        assert!(at(0).follows(Some(u16::MAX)), "the number wraps around");
    }
}
