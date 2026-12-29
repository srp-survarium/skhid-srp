//! What is missing. A part listed here has its place in the frame, takes
//! its messages and shows nothing. Players see the converted panels until
//! the list is empty: the HUD's last package deletes this file and switches
//! the movie's program in `ui/native.rs`.
#![forbid(unsafe_code)]
use super::frame::Slot;
use ui_model::{Fault, Reply};

macro_rules! unwritten {
    ($($part:ident $package:literal in $($slot:ident)*;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub(super) enum Unwritten { $($part,)* }

        impl Unwritten {
            pub const ALL: &'static [Self] = &[$(Self::$part,)*];

            /// The package of the notes (hud-core.md, hud-modes.md) that
            /// writes it.
            pub fn package(self) -> &'static str {
                match self { $(Self::$part => $package,)* }
            }

            /// The slots it draws in.
            pub fn slots(self) -> &'static [Slot] {
                match self { $(Self::$part => &[$(Slot::$slot,)*],)* }
            }
        }
    };
}

unwritten! {
    Player "HC3" in Player HitMarks;
    Ammunition "HC3" in Player;
    Crosshair "HC4" in Crosshair;
    Effects "HC4" in Effects DeathView;
    QuickSlots "HC5" in QuickSlots;
    Maps "HC6" in Map TabList;
    TabList "HC7" in TabList;
    RowMenu "HC8" in TabList;
    Speakers "HC8" in Speakers;
    Chat "HC9" in Chat;
    Feed "HC10" in Feed;
    Prompt "HC10" in Prompt;
    Warning "HC10" in Warning;
    Readout "HC10" in Readout;
    Kits "HC11" in Kits;
    Tasks "HC12" in Tasks TaskTexts;
    // The modes' own calls are refused until their messages join the
    // router (`message.rs`).
    MatchBar "HM2" in MatchBar Countdown;
    ModeRows "HM3" in Rows;
    Notices "HM4" in ModeNotice Announcement FreezeResult Black;
}

impl Unwritten {
    /// The part's message, dropped.
    pub fn take<M>(self, _message: M) -> Reply<()> {
        Ok(())
    }

    /// A question the part would answer. No answer is made up for it.
    pub fn ask<T>(self) -> Reply<T> {
        Err(Fault::Target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_slot_has_its_part_or_is_missing_here() {
        let written = [Slot::Shades, Slot::Status];
        for slot in Slot::ALL {
            let missing = Unwritten::ALL
                .iter()
                .any(|part| part.slots().contains(&slot));
            assert_ne!(written.contains(&slot), missing, "{slot:?}");
        }
    }
}
