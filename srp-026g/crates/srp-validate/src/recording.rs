//! A recorded sound that the game's data may have or not, and the one order in which a game may ask for it.
//!
//! The game's sound cook does not live through a missing file: asked for a single sound that the data has not, it
//! reads the bytes of the file that did not come (0.26g, survarium.exe 0x622A4). So a sound's files are looked for
//! first as plain bytes, a query that fails with no harm, and only a sound whose files are there is asked for as a
//! sound: [`Unsought`] has only the files to look for, and [`Slot::answered`] alone gives the name to ask by.

use core::ffi::CStr;

/// The folder of the game's data that a single sound's name is under.
const SINGLE: &str = "resources/sounds/single/";
/// The files the sound cook asks for, after the sound's name: its Ogg and its loudness.
const FILES: [&str; 2] = [".high.ogg", ".high.rms"];

const NAME_ROOM: usize = 64;
const FILE_ROOM: usize = NAME_ROOM + SINGLE.len() + ".high.ogg".len();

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

/// A sound's name under the game's single sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Name(Zeroed<NAME_ROOM>);

impl Name {
    pub fn as_c_str(&self) -> &CStr {
        self.0.as_c_str()
    }
}

/// A sound that nobody has looked for yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsought(Name);

/// The paths of a sound's files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Files([Zeroed<FILE_ROOM>; 2]);

impl Files {
    pub fn paths(&self) -> [&CStr; 2] {
        [self.0[0].as_c_str(), self.0[1].as_c_str()]
    }
}

impl Unsought {
    /// The sound whose name is these parts one after another; none for a name that is too long.
    pub fn of(parts: &[&str]) -> Option<Unsought> {
        Some(Unsought(Name(Zeroed::joined(parts)?)))
    }

    /// The files to look for, as plain bytes.
    pub fn files(&self) -> Option<Files> {
        let name = self.0.as_c_str().to_str().ok()?;
        let file = |end| Zeroed::joined(&[SINGLE, name, end]);
        let [ogg, rms] = FILES;
        Some(Files([file(ogg)?, file(rms)?]))
    }
}

/// Where one sound stands in a game.
#[derive(Debug, Default, PartialEq, Eq)]
pub enum Slot<S> {
    #[default]
    Unasked,
    /// Its files are looked for.
    Sought(Unsought),
    /// They are there, and it is asked for as a sound.
    Asked(Name),
    Ready(S),
    /// Not in the game's data: nothing is heard of it.
    Missing,
}

/// What a game does once a query of a sound has come back.
#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    Nothing,
    /// Ask for it as a sound, by this name.
    Ask(Name),
    /// The data lacks it: this one.
    Missing(Name),
}

impl<S> Slot<S> {
    /// A query of this sound came back: the look, of which `files_came` tells whether every file is there, or the
    /// ask, of which `sound` gives what came. Only the one that the slot waits for is asked.
    pub fn answered(&mut self, files_came: impl FnOnce() -> bool, sound: impl FnOnce() -> Option<S>) -> Next {
        let (now, next) = match *self {
            Slot::Sought(Unsought(name)) if files_came() => (Slot::Asked(name), Next::Ask(name)),
            Slot::Sought(Unsought(name)) => (Slot::Missing, Next::Missing(name)),
            Slot::Asked(name) => match sound() {
                Some(sound) => (Slot::Ready(sound), Next::Nothing),
                None => (Slot::Missing, Next::Missing(name)),
            },
            Slot::Unasked | Slot::Ready(_) | Slot::Missing => return Next::Nothing,
        };
        *self = now;
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line() -> Unsought {
        Unsought::of(&["vo/srp_test/", "hawk", "/uk/", "here_0a1b2c3d"]).expect("it fits")
    }

    fn name(text: &str) -> Name {
        Name(Zeroed::joined(&[text]).expect("it fits"))
    }

    #[test]
    fn a_sound_whose_files_are_not_there_is_never_asked_for() {
        let mut slot: Slot<u8> = Slot::Sought(line());
        let next = slot.answered(|| false, || panic!("no sound was asked for"));
        assert_eq!((next, &slot), (Next::Missing(name("vo/srp_test/hawk/uk/here_0a1b2c3d")), &Slot::Missing));
        assert_eq!(slot.answered(|| true, || Some(1)), Next::Nothing);
    }

    #[test]
    fn one_whose_files_are_there_is_asked_for_by_its_name_and_then_ready() {
        let mut slot = Slot::Sought(line());
        let asked = name("vo/srp_test/hawk/uk/here_0a1b2c3d");
        assert_eq!(slot.answered(|| true, || panic!("the look brings no sound")), Next::Ask(asked));
        assert_eq!(slot, Slot::Asked(asked));
        assert_eq!(slot.answered(|| panic!("the ask brings no files"), || Some(7)), Next::Nothing);
        assert_eq!(slot, Slot::Ready(7));
    }

    #[test]
    fn a_sound_that_does_not_come_though_its_files_did_is_missing() {
        let mut slot: Slot<u8> = Slot::Asked(name("a"));
        assert_eq!(slot.answered(|| false, || None), Next::Missing(name("a")));
        assert_eq!(slot, Slot::Missing);
    }

    #[test]
    fn both_files_that_the_cook_reads_are_looked_for() {
        let files = line().files().expect("they fit");
        let [ogg, rms] = files.paths().map(CStr::to_bytes);
        assert_eq!(ogg, b"resources/sounds/single/vo/srp_test/hawk/uk/here_0a1b2c3d.high.ogg");
        assert_eq!(rms, b"resources/sounds/single/vo/srp_test/hawk/uk/here_0a1b2c3d.high.rms");
    }

    #[test]
    fn a_name_takes_up_to_63_bytes_and_no_zero() {
        let long = core::str::from_utf8(&[b'a'; NAME_ROOM]).expect("letters");
        let fits = Unsought::of(&[&long[1..]]).expect("63 bytes").files().expect("their files fit");
        assert_eq!(fits.paths()[0].to_bytes().len(), 63 + SINGLE.len() + ".high.ogg".len());
        assert_eq!(Unsought::of(&[long]), None);
        assert_eq!(Unsought::of(&["a\0b"]), None);
    }
}
