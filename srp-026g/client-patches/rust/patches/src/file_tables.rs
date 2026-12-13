//! Patch 379: the archives' file tables are in the multithreaded arena, not
//! the resources (unmanaged) one (README "The archives' file tables are in
//! the multithreaded arena", `vostok::file_tables`).
//!
//! 74 archives' tables were 37 MiB of the unmanaged arena's 256 (its use
//! reached 238.5 MiB), more with every content revision. They take pages
//! of the multithreaded arena that were reserved and unused: no address
//! space is spent, none is gained.
#![forbid(unsafe_code)]

use crate::vostok::file_tables;
use crate::vostok::{Context, Flow, NoExit};

pub fn on_table_asked(ctx: &mut Context<'_>) -> Flow<NoExit> {
    file_tables::ask(ctx);
    Flow::Continue
}

pub fn on_table_freed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    file_tables::free(ctx);
    Flow::Continue
}
