//! Oxygen tanks in the game's memory, for patch 501 (oxygen_tank): one is an item of its user's back slot, on the match's
//! own thread. What the skills make of its use is in `technical`.

use game_core::oxygen::Air;
use game_core::protection;

use super::artefact_hunt::RuleReader;
use super::context::Context;
use super::ticks::{self, TickList};
use super::world::read;
use super::{protectors, technical};
use crate::raw::{self, site};

/// A tank, wherever it is.
#[derive(Clone, Copy)]
pub(super) struct Tank(raw::OxygenTank);

impl Tank {
    /// # Safety
    /// `raw` is a live tank, on the thread that ticks its world.
    pub(super) unsafe fn of(raw: raw::OxygenTank) -> Self {
        Tank(raw)
    }

    /// Whose it is: one that is on is in a player's inventory.
    fn holder(self) -> raw::Player {
        // SAFETY: `of`'s contract; an inventory lives as long as what it holds, and in its holder.
        unsafe { self.0.item().inventory().and_then(|inventory| inventory.holder()).expect("oxygen_tank: whose").player() }
    }

    fn is_on(self) -> bool {
        // SAFETY: `of`'s contract.
        unsafe { read(self.0.active()) != 0 }
    }

    fn air(self) -> Air {
        // SAFETY: `of`'s contract.
        unsafe { Air { left: read(self.0.amount()), capacity: read(self.0.capacity()) } }
    }

    fn protections(self) -> impl Iterator<Item = raw::MedicalProtection> {
        // SAFETY: `of`'s contract: it has as many as it says.
        unsafe { protectors::each(self.0.protection(), read(self.0.protection_count())) }
    }

    /// The world ticks it from now on, or no more.
    fn tick_while(self, on: bool) {
        // SAFETY: `of`'s contract; one is in the list of the ticks while it is on, and only then.
        unsafe {
            let world = self.0.item().world().expect("oxygen_tank: a world");
            match on {
                true => ticks::join(world, self.0.tick_node(), TickList::ItemsInUse),
                false => ticks::leave(world, self.0.tick_node()),
            }
        }
    }

    fn protect(self) {
        for protection in self.protections() {
            // SAFETY: `of`'s contract; it protects nothing before it is on.
            unsafe { protectors::join(protectors::part(self.holder(), protection.name()), protection.protector()) };
        }
    }

    fn turn_on(self) {
        // SAFETY: `of`'s contract.
        unsafe {
            technical::tank_turned_on(self.0);
            self.0.active().write(1);
        }
        self.tick_while(true);
        self.protect();
    }

    pub(super) fn turn_off(self) {
        // SAFETY: `of`'s contract.
        unsafe { self.0.active().write(0) };
        self.tick_while(false);
        for protection in self.protections() {
            // SAFETY: `of`'s contract.
            unsafe { protectors::leave(protectors::part(self.holder(), protection.name()), protection.protector()) };
        }
    }

    /// Its key goes down: on or off, while it has air.
    pub(super) fn press(self) {
        match (self.air().is_out(), self.is_on()) {
            (true, _) => {}
            (false, true) => self.turn_off(),
            (false, false) => self.turn_on(),
        }
    }

    fn tick(self, passed: u32) {
        let player = self.holder();
        // SAFETY: `of`'s contract.
        unsafe {
            if read(player.alive()) == 0 {
                return self.turn_off();
            }
            let mut air = self.air();
            let spent = air.spend(passed);
            self.0.amount().write(air.left);
            technical::tank_spent(self.0, player, spent, air.left);
            let condition = self.0.item().condition();
            condition.write(air.condition_after(spent, read(self.0.item().degrade_per_use()), read(condition)));
            if air.is_out() {
                self.turn_off();
            }
        }
    }

    fn fill(self) {
        // SAFETY: `of`'s contract.
        unsafe {
            technical::tank_reset(self.0);
            self.0.amount().write(self.air().capacity);
        }
    }
}

/// It comes into a world.
pub fn come(ctx: &mut Context<'_>) {
    use site::oxygen_tank_world as at;
    // SAFETY: at register_in_game_world's start ECX is a tank and the world on the stack.
    unsafe {
        let tank = at::tank(ctx).expect("oxygen_tank: which");
        let world = at::arguments(ctx).and_then(|told| told.world()).expect("oxygen_tank: which world");
        tank.item().set_world(Some(world));
        ticks::come(world, tank.tick_node());
    }
}

pub fn press(ctx: &mut Context<'_>) {
    use site::oxygen_tank_press as at;
    // SAFETY: at action's start ECX is a tank and the rest on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("oxygen_tank: action's arguments");
        if read(told.pressed()) != 0 {
            Tank::of(at::tank(ctx).expect("oxygen_tank: which")).press();
        }
    }
}

/// A tick of one that is on.
pub fn tick(ctx: &mut Context<'_>) {
    use site::oxygen_tank_tick as at;
    // SAFETY: at tick's start ECX is a tank and the rest on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("oxygen_tank: tick's arguments");
        Tank::of(at::tank(ctx).expect("oxygen_tank: which")).tick(read(told.elapsed()));
    }
}

/// Its player comes to life with what the kit has: a full tank, and its own bonuses among the kit's, whose lists were made
/// empty before.
pub fn spawn(ctx: &mut Context<'_>) {
    // SAFETY: at the method's start ECX is a tank.
    unsafe {
        let tank = site::oxygen_tank_spawn::tank(ctx).expect("oxygen_tank: which");
        Tank::of(tank).fill();
        technical::tank_modifiers_linked(ctx.thread(), tank);
    }
}

/// A crate fills it.
pub fn restock(ctx: &mut Context<'_>) {
    // SAFETY: at the method's start ECX is a tank.
    unsafe { Tank::of(site::oxygen_tank_restock::tank(ctx).expect("oxygen_tank: which")).fill() };
}

/// Whether a crate has something for it: it needs no stock.
pub fn needs(ctx: &mut Context<'_>) {
    use site::oxygen_tank_needs as at;
    // SAFETY: at the method's start ECX is a tank, and the places of the two answers on the stack.
    unsafe {
        let tank = Tank::of(at::tank(ctx).expect("oxygen_tank: which"));
        let answers = at::arguments(ctx).expect("oxygen_tank: resupply_state's arguments");
        answers.needs().write(u8::from(!tank.air().is_whole()));
        answers.has_stock().write(1);
    }
}

/// A hit on a part of the body that it protects.
pub fn protect(ctx: &mut Context<'_>) {
    use site::oxygen_tank_protect as at;
    // SAFETY: at reduce_damage's start ECX is a tank and the hit and its damage on the stack; the parts' names are texts.
    unsafe {
        let told = at::arguments(ctx).expect("oxygen_tank: reduce_damage's arguments");
        let hit = told.hit().expect("oxygen_tank: which hit");
        let tank = Tank::of(at::tank(ctx).expect("oxygen_tank: which"));
        if let Some(protection) = protectors::against(tank.protections(), hit) {
            let damage = told.damage();
            damage.write(protection::left(read(damage), read(protection.threshold()), || read(protection.coefficient())));
        }
    }
}

/// What its cell of the screen says: which item it is, its air's seconds, and that it is one.
pub fn shown(ctx: &mut Context<'_>) {
    use site::oxygen_tank_shown as at;
    // SAFETY: at get_item_props' start ECX is a tank and the cell on the stack.
    unsafe {
        let tank = at::tank(ctx).expect("oxygen_tank: which");
        let cell = at::arguments(ctx).and_then(|told| told.cell()).expect("oxygen_tank: get_item_props' argument");
        cell.dict_id().write(read(tank.item().entry().expect("oxygen_tank: its entry").dict_id()));
        cell.timer().write(Tank::of(tank).air().seconds() as u16);
        cell.count().write(1);
    }
}

/// Saves it, by the game's writers, which name each value for the dump of a world that is not the others'.
pub fn save(ctx: &mut Context<'_>) {
    use site::oxygen_tank_save as at;
    // SAFETY: at serialize's start ECX is a tank and the rest on the stack. A writer copies its value before it returns; the
    // names are terminated statics.
    unsafe {
        let tank = at::tank(ctx).expect("oxygen_tank: which");
        let told = at::arguments(ctx).expect("oxygen_tank: serialize's arguments");
        let writer = told.writer();
        raw::engine_item_serialize(Some(tank.item()), writer, read(told.context()));
        let (file, function) = (c"oxygen_tank.rs".as_ptr().cast(), c"oxygen_tank::save".as_ptr().cast());
        raw::engine_write_bool(tank.active().cast(), writer, file, 0, function, c"m_active".as_ptr().cast());
        raw::engine_write_u32(tank.amount().cast(), writer, file, 0, function, c"m_amount_ms".as_ptr().cast());
        technical::tank_save(tank, writer.expect("oxygen_tank: serialize's writer"));
    }
}

/// Loads it. The lists of the kit and of the parts of the body were made empty before; the world's ticks were not.
pub fn load(ctx: &mut Context<'_>) {
    use site::oxygen_tank_load as at;
    // SAFETY: at deserialize's start ECX is a tank and the rest on the stack. The item's own part comes first: it says whose
    // it is.
    unsafe {
        let tank = at::tank(ctx).expect("oxygen_tank: which");
        let told = at::arguments(ctx).expect("oxygen_tank: deserialize's arguments");
        raw::engine_item_deserialize(Some(tank.item()), told.reader(), read(told.context()), read(told.third()));
        let reader = RuleReader::from_raw(ctx.thread(), told.reader());
        let saved = reader.parse(|from| Some((from.u8()? != 0, from.u32()?)));
        let (on, left) = saved.expect("oxygen_tank: a world that ends in a tank");
        technical::tank_load(tank, told.reader().expect("oxygen_tank: deserialize's reader"));
        technical::tank_modifiers_linked(ctx.thread(), tank);
        let was_on = Tank::of(tank).is_on();
        tank.active().write(u8::from(on));
        tank.amount().write(left);
        let tank = Tank::of(tank);
        if on {
            tank.protect();
        }
        if on != was_on {
            tank.tick_while(on);
        }
    }
}
