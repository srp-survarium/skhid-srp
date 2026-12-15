//! Patch 59: the Coil (artefact type 13, items_dict 760; docs/notes/coil.md), an artefact no
//! Survarium build implemented (0.26g ships its model alone), built as the Rattle was: the artefact
//! cook makes Rattle's object with the Coil's vtable, the Rattle's slots (its active's time from
//! the config, taken off at each tick, ended at 0, saved in state 4, its seconds on the hud;
//! rattle_026g.c). What its press does is patch 109's (`artefact_skills`): the artefacts of every
//! other living player within its reach then give nothing and fire nothing, to its active's end.
#![forbid(unsafe_code)]

use crate::vostok::{CoilOnConstructExit, CoilOnSizeExit, Context, Flow, NoExit, coil};

pub fn on_construct(ctx: &mut Context<'_>) -> Flow<CoilOnConstructExit> {
    if coil::construct(ctx) { Flow::Exit(CoilOnConstructExit::Done) } else { Flow::Continue }
}

pub fn on_size(ctx: &mut Context<'_>) -> Flow<CoilOnSizeExit> {
    if coil::size(ctx) { Flow::Exit(CoilOnSizeExit::Done) } else { Flow::Continue }
}

pub fn on_loaded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    coil::loaded(ctx);
    Flow::Continue
}
