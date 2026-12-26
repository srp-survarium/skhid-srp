//! A recorded line of text that the game's data may have or not, and the one order in which a game may ask for it.
//!
//! The game's sound cook does not live through a missing file: asked for a single sound that the data has not, it
//! reads the bytes of the file that did not come (0.26g, survarium.exe 0x622A4). Most lines have no recording. So a
//! recording's file is looked for first as plain bytes, a query that fails with no harm, and only a recording that
//! is there may be asked for as a sound: [`Unsought`] has no name to ask for one by, only [`Present`] has.

use core::ffi::CStr;

/// The folder of the game's data that a single sound's name is under.
const SINGLE: &str = "resources/sounds/single/";
/// The file that is looked for, after the sound's name: the sound's loudness, which the cook asks for beside the
/// ogg. The two are made together, and this one is the smaller.
const LOUDNESS: &str = ".high.rms";

const NAME_ROOM: usize = 64;
const FILE_ROOM: usize = NAME_ROOM + SINGLE.len() + LOUDNESS.len();

/// Text of fewer than `N` bytes with a zero after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Zeroed<const N: usize>([u8; N]);

impl<const N: usize> Zeroed<N> {
    /// The parts one after another; none when they do not fit or one has a zero.
    fn joined(parts: &[&str]) -> Option<Zeroed<N>> {
        let mut bytes = [0; N];
        let mut len: usize = 0;
        for part in parts {
            if part.contains('\0') {
                return None;
            }
            let end = len.checked_add(part.len())?;
            bytes.get_mut(len..end)?.copy_from_slice(part.as_bytes());
            len = end;
        }
        (len < N).then_some(Zeroed(bytes))
    }

    fn as_c_str(&self) -> &CStr {
        CStr::from_bytes_until_nul(&self.0).unwrap_or_default()
    }
}

/// A recording that nobody has looked for yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsought {
    name: Zeroed<NAME_ROOM>,
    file: Zeroed<FILE_ROOM>,
}

/// A recording that the game's data has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Present(Zeroed<NAME_ROOM>);

impl Unsought {
    /// The recording whose sound's name is these parts one after another; none for a name that is too long.
    pub fn of(parts: &[&str]) -> Option<Unsought> {
        let name = Zeroed::joined(parts)?;
        let file = Zeroed::joined(&[SINGLE, name.as_c_str().to_str().ok()?, LOUDNESS])?;
        Some(Unsought { name, file })
    }

    /// The file to look for, as plain bytes.
    pub fn file(&self) -> &CStr {
        self.file.as_c_str()
    }

    /// The recording, if the look found its file.
    pub fn found(self, there: bool) -> Option<Present> {
        there.then_some(Present(self.name))
    }
}

impl Present {
    /// The name to ask for it as a sound.
    pub fn name(&self) -> &CStr {
        self.0.as_c_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line() -> Unsought {
        Unsought::of(&["vo/srp_test/", "hawk", "/uk/", "here_0a1b2c3d"]).expect("it fits")
    }

    #[test]
    fn a_recording_that_is_not_there_is_never_asked_for_as_a_sound() {
        assert_eq!(line().found(false), None);
    }

    #[test]
    fn one_that_is_there_is_looked_for_by_its_file_and_asked_for_by_its_name() {
        assert_eq!(line().file().to_bytes(), b"resources/sounds/single/vo/srp_test/hawk/uk/here_0a1b2c3d.high.rms");
        let present = line().found(true).expect("it is there");
        assert_eq!(present.name().to_bytes(), b"vo/srp_test/hawk/uk/here_0a1b2c3d");
    }

    #[test]
    fn a_name_takes_up_to_63_bytes_and_no_zero() {
        let long = core::str::from_utf8(&[b'a'; NAME_ROOM]).expect("letters");
        let fits = Unsought::of(&[&long[1..]]).expect("63 bytes");
        assert_eq!(fits.file().to_bytes().len(), 63 + SINGLE.len() + LOUDNESS.len());
        assert_eq!(Unsought::of(&[long]), None);
        assert_eq!(Unsought::of(&["a\0b"]), None);
    }
}
