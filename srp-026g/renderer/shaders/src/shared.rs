// SPDX-License-Identifier: GPL-3.0-or-later
//! One definition of what lies in a buffer. The Rust type is the source: [`shared!`](crate::shared!) writes the WGSL
//! `struct` from it and refuses to compile where the two would lie differently.

use std::fmt::Write;

/// A value with one layout on the processor and in WGSL's uniform and storage buffers. It is `size_of::<Self>()`
/// bytes long on both sides, a whole number of words, and none of them is padding without a name.
pub trait Shared: Copy {
    /// WGSL's name of the type.
    const WGSL: &'static str;
    /// In bytes, by WGSL's rules.
    const ALIGN: usize;

    /// Writes all words of it. `words` has exactly as many.
    fn put(&self, words: &mut [u32]);
}

/// A [`Shared`] type that has fields, made by [`shared!`](crate::shared!).
pub trait SharedStruct: Shared {
    const STRUCT: Struct;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Struct {
    pub name: &'static str,
    /// In bytes. A multiple of 16, as an element of an array in a uniform buffer must be.
    pub size: usize,
    /// Each begins where the one before ends.
    pub fields: &'static [Field],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: &'static str,
    pub wgsl: &'static str,
    pub offset: usize,
    pub size: usize,
    pub align: usize,
}

impl Struct {
    /// Fails to compile where WGSL would leave a hole or lay a field elsewhere.
    pub const fn checked(self) -> Self {
        let mut end = 0;
        let mut at = 0;
        while at < self.fields.len() {
            let field = &self.fields[at];
            assert!(field.offset == end, "Rust leaves a hole before a field");
            assert!(
                field.offset.is_multiple_of(field.align),
                "WGSL leaves a hole before a field: name the padding"
            );
            assert!(field.size.is_multiple_of(4), "a field of broken words");
            end += field.size;
            at += 1;
        }
        assert!(end == self.size, "Rust leaves a hole at the end");
        assert!(
            self.size.is_multiple_of(16),
            "WGSL leaves a hole at the end: name the padding"
        );
        self
    }

    /// Writes the WGSL `struct`.
    pub fn declare(&self, into: &mut String) {
        let Self { name, fields, .. } = self;
        _ = writeln!(into, "struct {name} {{");
        for Field { name, wgsl, .. } in *fields {
            _ = writeln!(into, "    {name}: {wgsl},");
        }
        _ = writeln!(into, "}}\n");
    }
}

/// The words of a value, for a buffer.
pub fn words<T: Shared>(value: &T) -> Vec<u32> {
    let mut words = vec![0; size_of::<T>() / 4];
    value.put(&mut words);
    words
}

/// Declares a struct that lies the same in Rust and in WGSL, and states its size in bytes.
///
/// ```
/// shaders::shared! { struct Whole: 32 { size: f32, unused: f32, more: [f32; 2], place: [f32; 3], rest: f32 } }
/// ```
///
/// ```compile_fail
/// // The same without the padding: WGSL would put `place` at byte 16.
/// shaders::shared! { struct Holed: 16 { size: f32, place: [f32; 3] } }
/// ```
#[macro_export]
macro_rules! shared {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident: $size:literal {
            $($(#[$field_meta:meta])* $field_vis:vis $field:ident: $type:ty),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq)]
        #[repr(C)]
        $vis struct $name { $($(#[$field_meta])* $field_vis $field: $type),* }

        const _: () = assert!(size_of::<$name>() == $size);

        impl $crate::shared::SharedStruct for $name {
            const STRUCT: $crate::shared::Struct = $crate::shared::Struct {
                name: stringify!($name),
                size: size_of::<$name>(),
                fields: &[$($crate::shared::Field {
                    name: stringify!($field),
                    wgsl: <$type as $crate::shared::Shared>::WGSL,
                    offset: std::mem::offset_of!($name, $field),
                    size: size_of::<$type>(),
                    align: <$type as $crate::shared::Shared>::ALIGN,
                }),*],
            }.checked();
        }

        const _: $crate::shared::Struct = <$name as $crate::shared::SharedStruct>::STRUCT;

        impl $crate::shared::Shared for $name {
            const WGSL: &'static str = stringify!($name);
            const ALIGN: usize = 16;

            fn put(&self, words: &mut [u32]) {
                $($crate::shared::Shared::put(&self.$field, {
                    let first = std::mem::offset_of!($name, $field) / 4;
                    &mut words[first..first + size_of::<$type>() / 4]
                });)*
            }
        }
    };
}

/// A closed set of numbers that a shader tells apart. WGSL gets `const <LIST>_<NAME>: u32` for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub list: &'static str,
    /// By their numbers, from 0.
    pub names: &'static [&'static str],
}

impl Choice {
    pub(crate) fn declare(&self, into: &mut String) {
        for (number, name) in self.names.iter().enumerate() {
            _ = writeln!(into, "const {}_{name}: u32 = {number}u;", self.list);
        }
    }
}

/// Declares an enum together with WGSL's constants for it.
#[macro_export]
macro_rules! choice {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident: $list:ident {
            $($(#[$variant_meta:meta])* $variant:ident = $wgsl:ident),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(u32)]
        $vis enum $name { $($(#[$variant_meta])* $variant),* }

        impl $name {
            pub const CHOICE: $crate::shared::Choice = $crate::shared::Choice {
                list: stringify!($list),
                names: &[$(stringify!($wgsl)),*],
            };
        }

        impl $crate::shared::Shared for $name {
            const WGSL: &'static str = "u32";
            const ALIGN: usize = 4;

            fn put(&self, words: &mut [u32]) {
                words[0] = *self as u32;
            }
        }
    };
}

macro_rules! numbers {
    ($($type:ty, $wgsl:literal, $align:literal, |$value:ident| $numbers:expr;)*) => {$(
        impl Shared for $type {
            const WGSL: &'static str = $wgsl;
            const ALIGN: usize = $align;

            fn put(&self, words: &mut [u32]) {
                let $value = self;
                words.copy_from_slice(&$numbers.map(f32::to_bits));
            }
        }
    )*};
}

numbers! {
    f32, "f32", 4, |x| [*x];
    [f32; 2], "vec2f", 8, |x| *x;
    [f32; 3], "vec3f", 16, |x| *x;
    [f32; 4], "vec4f", 16, |x| *x;
    Unused, "f32", 4, |x| [x.0];
}

/// A word that nothing reads and that is 0, where WGSL would else leave a hole. For a struct that others fill in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(transparent)]
pub struct Unused(f32);

pub const UNUSED: Unused = Unused(0.0);

/// From one space into another, both of three axes: coordinate `i` of the result is `rows[i] · (x, y, z, 1)`.
///
/// WGSL's matrices are columns. There it is written `vec4f(xyz, 1) * rows`: the same bytes and the same products.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(transparent)]
pub struct Rows3(pub [[f32; 4]; 3]);

/// From a space of three axes into clip space, as [`Rows3`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(transparent)]
pub struct Rows4(pub [[f32; 4]; 4]);

impl Shared for u32 {
    const WGSL: &'static str = "u32";
    const ALIGN: usize = 4;

    fn put(&self, words: &mut [u32]) {
        words[0] = *self;
    }
}

impl Shared for [u32; 3] {
    const WGSL: &'static str = "vec3u";
    const ALIGN: usize = 16;

    fn put(&self, words: &mut [u32]) {
        words.copy_from_slice(self);
    }
}

impl Shared for Rows3 {
    const WGSL: &'static str = "mat3x4f";
    const ALIGN: usize = 16;

    fn put(&self, words: &mut [u32]) {
        put_rows(&self.0, words);
    }
}

impl Shared for Rows4 {
    const WGSL: &'static str = "mat4x4f";
    const ALIGN: usize = 16;

    fn put(&self, words: &mut [u32]) {
        put_rows(&self.0, words);
    }
}

pub(crate) fn put_rows(rows: &[[f32; 4]], words: &mut [u32]) {
    for (word, number) in words.iter_mut().zip(rows.as_flattened()) {
        *word = number.to_bits();
    }
}
