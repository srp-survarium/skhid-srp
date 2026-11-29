//! Patch 229: a Flash texture's staging copy is let go once Unmap has copied
//! it into the texture (`vostok::scaleform_staging`); the next Map makes it
//! again. What is drawn is the same; the copies no longer hold the process's
//! memory for the textures' lifetime.
#![forbid(unsafe_code)]

use crate::vostok::scaleform_staging;
use crate::vostok::{Context, Flow, NoExit};

pub fn on_texture_unmapped(ctx: &mut Context<'_>) -> Flow<NoExit> {
    scaleform_staging::release_staging(ctx);
    Flow::Continue
}
