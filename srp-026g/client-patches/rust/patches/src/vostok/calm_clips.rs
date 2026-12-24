//! A stand-in for the calm clips' loading with the mission's rule, for a first try in the game. Not to
//! be merged: the list is found at the gun in a kit that names it, and the rule's word at the clock.

use super::calm_walk::{Doing, List, Plays, Ticked};
use super::cell::GameCell;
use super::context::Context;
use super::hook::Thread;
use super::log::{Piece::{Dec, Text}, line};
use super::world::read;
use crate::raw;

/// The gun whose config names the calm list in the try, and the slots of a kit's guns.
const GUN: u16 = 3;
const GUN_SLOTS: [usize; 2] = [7, 10];

static LIST: GameCell<Option<raw::LocomotionClips>> = GameCell::new(None);
static TIME: GameCell<u32> = GameCell::new(0);

pub fn list(thread: &Thread) -> Option<List<'_>> {
    // SAFETY: a set of a gun of this match's kits, seen in this world's tick.
    LIST.get(thread).map(|clips| unsafe { List::new(thread, clips) })
}

/// The time of the player ticked last, ms.
pub fn time(thread: &Thread) -> u32 {
    TIME.get(thread)
}

/// At `battery.carrier_tick`: the list, if this player's kit has the gun; its place then.
pub fn look(ctx: &Context<'_>) -> Option<u8> {
    let thread = ctx.thread();
    // SAFETY: the ticked player, his inventory with 23 slots and the guns in two of them.
    unsafe {
        let player = raw::site::battery_carrier_tick::player(ctx)?;
        TIME.set(thread, read(player.time()));
        let slots = player.inventory()?.slots();
        let guns = GUN_SLOTS.into_iter().filter_map(|slot| slots.at(slot).item()).map(|item| item.active_object());
        let gun = guns.into_iter().find(|gun| {
            [raw::image::WEAPON_VTABLE, raw::image::WEAPON_CORE_VTABLE].contains(&read(gun.vtable()))
                && gun.entry().is_some_and(|entry| read(entry.dict_id()) == GUN)
        })?;
        LIST.set(thread, gun.weapon().user_animations()?.clips());
        Some(read(player.place()))
    }
}

/// Where he is and what he plays, a line a tick: mm from (-1000, -1000) m, ms left.
pub fn say(ctx: &Context<'_>) {
    let Some(calm) = list(ctx.thread()) else { return };
    let Some(ticked) = Ticked::at(ctx, calm) else { return };
    // SAFETY: the ticked player's transform, 16 floats.
    let place = unsafe {
        let Some(player) = raw::site::battery_carrier_tick::player(ctx) else { return };
        [12, 13, 14].map(|at| ((read(player.transform().add(at)) + 1000.0) * 1000.0) as u32)
    };
    let (name, step, left) = match ticked.plays() {
        Plays::Calm(playing) => (match playing.clip {
            super::calm_walk::Clip::Stand => "stand",
            super::calm_walk::Clip::Walk => "walk",
            super::calm_walk::Clip::Start => "start",
            super::calm_walk::Clip::Stop => "stop",
        }, playing.step as u32, playing.left),
        Plays::Plain => ("plain", 9, 0.0),
        Plays::Gait => ("gait", 9, 0.0),
        Plays::Other => ("other", 9, 0.0),
    };
    line(&[Text("calm try "), Dec(time(ctx.thread())), Text(" "), Dec(u32::from(ticked.place().get())),
        Text(if ticked.doing() == Doing::Stands { " stands " } else { " walks " }), Text(name), Text(" "), Dec(step), Text(" "),
        Dec((left * 1000.0) as u32), Text(" "), Dec(place[0]), Text(" "), Dec(place[1]), Text(" "), Dec(place[2])]);
}
