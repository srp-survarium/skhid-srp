use super::{Context, Reg};
use crate::raw;

fn set_game(ctx: &mut Context<'_>, menu: Option<raw::LobbyMenu>) -> bool {
    // SAFETY: both sites hold the live lobby menu whose game the next instruction loads.
    let Some(game) = menu.and_then(|m| unsafe { m.game() }) else { return false };
    ctx.set_reg(Reg::Ecx, game.address());
    true
}

pub fn pay(ctx: &mut Context<'_>) -> bool {
    // SAFETY: ESI is the menu receiving the pay callback.
    let menu = unsafe { raw::site::item_roll_pay::menu(ctx) };
    set_game(ctx, menu)
}
pub fn choose(ctx: &mut Context<'_>) -> bool {
    // SAFETY: ESI is the menu receiving the choice callback.
    let menu = unsafe { raw::site::item_roll_choose::menu(ctx) };
    set_game(ctx, menu)
}

pub fn describe(ctx: &Context<'_>) {
    // SAFETY: CreateObject just initialized the output value in EBP. EBX still points
    // to the source {id, state}, before the original instructions overwrite BL.
    let Some(object) = (unsafe { raw::site::item_roll_describe::object(ctx) }) else { return };
    let Some(modifier) = (unsafe { raw::site::item_roll_describe::modifier(ctx) }) else { return };
    // SAFETY: the live source record in EBX starts with its aligned u32 ID.
    let id = unsafe { *modifier.id() };
    // SAFETY: object is the live movie value on the thread building this modifier.
    unsafe { super::ui::set_uint_member(object, c"id", id) };
}
