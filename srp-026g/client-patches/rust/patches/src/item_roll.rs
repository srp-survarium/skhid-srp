//! The movie already knows the modifier ID, including locally predicted replacements.
#![forbid(unsafe_code)]
use crate::vostok::{item_roll, Context, Flow, NoExit, Reg};

fn resolve(ctx: &mut Context<'_>, set_game: impl FnOnce(&mut Context<'_>) -> bool) -> Flow<NoExit> {
    let argument = ctx.reg(Reg::Edx);
    if argument < (1 << 31) || !set_game(ctx) {
        return Flow::Continue;
    }
    ctx.set_reg(Reg::Edi, argument - (1 << 31));
    Flow::Skip
}

pub fn on_pay(ctx: &mut Context<'_>) -> Flow<NoExit> {
    resolve(ctx, item_roll::pay)
}

pub fn on_choose(ctx: &mut Context<'_>) -> Flow<NoExit> {
    resolve(ctx, item_roll::choose)
}

pub fn on_describe(ctx: &mut Context<'_>) -> Flow<NoExit> {
    item_roll::describe(ctx);
    Flow::Continue
}
