// SPDX-License-Identifier: GPL-3.0-or-later
//! What files call one another. A name is checked once, so its path always exists as a [`Path`].

use crate::config::Text;
use crate::fault::{Fault, Parsed};
use crate::{Path, PathError};

macro_rules! names {
    ($($(#[$doc:meta])* $name:ident: $before:literal, $after:literal;)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name<'bytes>(Text<'bytes>);

        impl<'bytes> $name<'bytes> {
            pub fn new(name: impl Into<Text<'bytes>>) -> Result<Self, PathError> {
                let name = name.into();
                Path::new(format!(concat!($before, "{}", $after), name))?;
                Ok(Self(name))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }

            pub fn path(&self) -> Path {
                Path::new(format!(concat!($before, "{}", $after), self.0))
                    .expect("the name was checked when it was made")
            }

            /// The same name, borrowed from nothing.
            pub fn into_owned(self) -> $name<'static> {
                $name(self.0.into_owned().into())
            }
        }
    )*};
}

names! {
    MaterialName: "material_instances/", ".material";
    TextureName: "textures/", ".dds";
    /// A skeleton, without the `resources/` that the models' files write before it.
    SkeletonName: "", ".skeleton";
    /// A model of the still kind.
    StillName: "models/", ".model/settings";
    /// A model whose vertices hang from bones.
    SkinnedName: "models/", ".skinned_model/settings";
}

/// Which of a model's sets of materials is meant: `material_settings`, or `material_settings_<n>` with `n > 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Variant(pub(crate) u8);

impl Variant {
    pub const PLAIN: Self = Self(0);

    pub fn number(self) -> u8 {
        self.0
    }
}

/// A model as a project asks for it: `name[n]` is `name` with its set of materials `n` (0x1232A6..0x1232DC).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Asked<Name> {
    pub model: Name,
    pub variant: Variant,
}

impl<'bytes> Asked<StillName<'bytes>> {
    pub(crate) fn still(name: Text<'bytes>) -> Parsed<Self> {
        let Some((head, rest)) = name.split_once('[') else {
            return Ok(Self {
                model: StillName::new(name).map_err(Fault::Name)?,
                variant: Variant::PLAIN,
            });
        };
        let variant = rest
            .strip_suffix(']')
            .and_then(|number| number.parse().ok())
            .ok_or_else(|| PathError(name.to_string()))
            .map_err(Fault::Name)?;
        Ok(Self {
            model: StillName::new(head.to_owned()).map_err(Fault::Name)?,
            variant: Variant(variant),
        })
    }
}
