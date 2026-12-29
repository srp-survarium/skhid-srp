//! Patch 574: the cooks of classes 200h and 202h are not registered. No code of the game asks for either class, and no
//! config names one (docs/notes/animation-resources.md, "Never asked for").

#![forbid(unsafe_code)]

use crate::vostok::Context;

/// In place of single_animation_cook's registration.
pub fn on_single(_ctx: &mut Context<'_>) {}

/// In place of animation_collection_cook's.
pub fn on_collection(_ctx: &mut Context<'_>) {}
