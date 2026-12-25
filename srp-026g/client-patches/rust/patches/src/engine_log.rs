//! Patch 600: the game's log in Rust, vostok::logging and what core made of it (`docs/PLAN-RUST-ENGINE.md`, stage 7): which
//! lines are written, how a line looks, the file, and the console's way back into it. The rules are engine-host's, the game's
//! memory and the file vostok/engine_log.rs's.
//!
//! It is written from every thread; the rules, the look and the start are the main thread's.

#![forbid(unsafe_code)]

use crate::vostok::{Context, engine_log};
use crate::{quiet_log, run_logs};

/// The start: the rules, then the file, named by the run (patch 147).
pub fn on_start(ctx: &mut Context<'_>) {
    let thread = ctx.thread();
    engine_log::start(thread, |name| run_logs::name_engine_log(thread, name));
}

pub fn on_rule_given(ctx: &mut Context<'_>) {
    engine_log::rule_given(ctx);
}

pub fn on_verbosity_named(ctx: &mut Context<'_>) {
    engine_log::verbosity_named(ctx);
}

pub fn on_passes(ctx: &mut Context<'_>) {
    engine_log::passes(ctx);
}

pub fn on_format_set(ctx: &mut Context<'_>) {
    engine_log::format_set(ctx);
}

/// A message, unless it is one that tells nobody anything (patch 174).
pub fn on_message(ctx: &mut Context<'_>) {
    if !quiet_log::keeps_quiet(ctx) {
        engine_log::message(ctx);
    }
}

pub fn on_message_as(ctx: &mut Context<'_>) {
    engine_log::message_as(ctx);
}

pub fn on_sink(ctx: &mut Context<'_>) {
    engine_log::sink(ctx);
}

pub fn on_flush(ctx: &mut Context<'_>) {
    engine_log::flush(ctx);
}

pub fn on_go_to_line(ctx: &mut Context<'_>) {
    engine_log::go_to_line(ctx);
}

pub fn on_next_line(ctx: &mut Context<'_>) {
    engine_log::next_line(ctx);
}

pub fn on_close(ctx: &mut Context<'_>) {
    engine_log::close(ctx);
}

pub fn on_rule_command(ctx: &mut Context<'_>) {
    engine_log::rule_command(ctx);
}

pub fn on_rules_saved(ctx: &mut Context<'_>) {
    engine_log::rules_saved(ctx);
}
