//! What is missing. A part listed here has its place in the frame, takes
//! its messages and shows nothing. Players see the converted panels until
//! the list is empty: the HUD's last package deletes this file and switches
//! the movie's program in `ui/native.rs`.
#![forbid(unsafe_code)]
use super::frame::Slot;
use std::fmt::Debug;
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
    // And the row under the pointer, which is lit.
    RowMenu "HC8" in TabList;
    Speakers "HC8" in Speakers;
    Chat "HC9" in Chat;
    Kits "HC11" in Kits;
    // The modes' (`Hud::draw_mode`).
    // Under its row also the countdown and the respawn line.
    ModeRows "HM3" in Rows;
    // Freeze Tag's own, in the use prompt (`Prompt::mode`).
    ModeLine "HM4" in Prompt;
    Notices "HM4" in ModeNotice Announcement FreezeResult Black;
    ModeTabList "HM6" in TabList;
    // Of the parts a mode's hold keeps, the chat holds its lines.
    HeldParts "HM7" in Chat;
    // What the HUD asks of the game (`request.rs`): a screen cannot ask yet.
    Requests "HM4" in;
}

impl Unwritten {
    /// The part's message, dropped.
    pub fn take<M: Debug>(self, message: M) -> Reply<()> {
        #[cfg(test)]
        told::note(self, &message);
        drop(message);
        Ok(())
    }

    /// A question the part would answer. No answer is made up for it.
    pub fn ask<T>(self) -> Reply<T> {
        Err(Fault::Target)
    }
}

/// What the missing parts were told, for the tests of who is told what.
#[cfg(test)]
pub(super) mod told {
    use super::*;
    use std::cell::RefCell;

    thread_local! {
        static TOLD: RefCell<Vec<(Unwritten, String)>> = const { RefCell::new(Vec::new()) };
    }

    pub fn note(part: Unwritten, message: &dyn Debug) {
        TOLD.with_borrow_mut(|told| told.push((part, format!("{message:?}"))));
    }

    /// Everything since it was last asked.
    pub fn take() -> Vec<(Unwritten, String)> {
        TOLD.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Or both: the use prompt is drawn, and Freeze Tag's line in it is not.
    #[test]
    fn every_slot_has_its_part_or_is_missing_here() {
        let written = [
            Slot::Effects,
            Slot::DeathView,
            Slot::Shades,
            Slot::Crosshair,
            Slot::Status,
            Slot::MatchBar,
            Slot::Countdown,
            Slot::Map,
            Slot::Player,
            Slot::HitMarks,
            Slot::Feed,
            Slot::Prompt,
            Slot::Warning,
            Slot::Readout,
            Slot::QuickSlots,
            Slot::Tasks,
            Slot::TaskTexts,
        ];
        for slot in Slot::ALL {
            let missing = Unwritten::ALL
                .iter()
                .any(|part| part.slots().contains(&slot));
            assert!(written.contains(&slot) || missing, "{slot:?}");
        }
    }
}
