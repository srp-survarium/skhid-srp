//! What is missing. A part listed here takes its messages and shows
//! nothing. Players see the converted panels until the list is empty:
//! the HUD's last package deletes this file and switches the movie's
//! program in `ui/native.rs`.
#![forbid(unsafe_code)]
use ui_model::{Fault, Reply};

macro_rules! unwritten {
    ($($part:ident $package:literal;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub(super) enum Unwritten { $($part,)* }

        impl Unwritten {
            pub const ALL: &'static [Self] = &[$(Self::$part,)*];

            /// The package of the notes that writes it.
            pub fn package(self) -> &'static str {
                match self { $(Self::$part => $package,)* }
            }
        }
    };
}

unwritten! {
    Player "HC3";
    Ammunition "HC3";
    Crosshair "HC4";
    Effects "HC4";
    QuickSlots "HC5";
    Maps "HC6";
    TabList "HC7";
    RowMenu "HC8";
    Speakers "HC8";
    Chat "HC9";
    Feed "HC10";
    Prompt "HC10";
    Warning "HC10";
    Readout "HC10";
    Kits "HC11";
    Tasks "HC12";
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
