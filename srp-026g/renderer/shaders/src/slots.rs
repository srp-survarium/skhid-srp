// SPDX-License-Identifier: GPL-3.0-or-later
//! The places for textures in a material's group. The kinds of materials have different ones.

/// A texture of one texel. As `rgba16float` it holds each of the three exactly; 8 bits have no 0.5.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Neutral {
    Black,
    Half,
    White,
}

impl Neutral {
    pub const ALL: [Self; 3] = [Self::Black, Self::Half, Self::White];

    pub fn texel(self) -> [f32; 4] {
        [match self {
            Self::Black => 0.0,
            Self::Half => 0.5,
            Self::White => 1.0,
        }; 4]
    }
}

/// Declares the slots of one kind of material, each with its name in WGSL and its [`Neutral`], and one thing for each
/// slot.
macro_rules! slots {
    (
        $(#[$meta:meta])*
        enum $slot:ident {
            $($(#[$slot_meta:meta])* $variant:ident = $name:literal, $neutral:ident;)*
        }
        $(#[$by_meta:meta])*
        struct $by:ident;
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $slot { $($(#[$slot_meta])* $variant),* }

        impl $slot {
            pub const ALL: [Self; [$($name),*].len()] = [$(Self::$variant),*];

            /// In WGSL.
            pub fn name(self) -> &'static str {
                match self { $(Self::$variant => $name),* }
            }

            /// What lies in it where a material has no such texture. Together with the numbers of such a material's row
            /// the program computes what the game's program without the texture does.
            pub fn neutral(self) -> $crate::slots::Neutral {
                match self { $(Self::$variant => $crate::slots::Neutral::$neutral),* }
            }
        }

        $(#[$by_meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $by<T>([T; $slot::ALL.len()]);

        impl<T> $by<T> {
            pub fn new(of: impl FnMut($slot) -> T) -> Self {
                Self($slot::ALL.map(of))
            }

            /// In the order of the slots, which is that of their bindings.
            pub fn iter(&self) -> impl ExactSizeIterator<Item = ($slot, &T)> {
                $slot::ALL.into_iter().zip(&self.0)
            }
        }

        impl<T> std::ops::Index<$slot> for $by<T> {
            type Output = T;

            fn index(&self, slot: $slot) -> &T {
                &self.0[slot as usize]
            }
        }

        impl<T> std::ops::IndexMut<$slot> for $by<T> {
            fn index_mut(&mut self, slot: $slot) -> &mut T {
                &mut self.0[slot as usize]
            }
        }
    };
}

pub(crate) use slots;
