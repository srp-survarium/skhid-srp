//! An Onyx in the game's memory, for patch 503 (artefact_kinds): it asks to be asked about each hit on the parts of its
//! player's body that it protects, for as long as the player has it, and takes more off one while its active works.

use game_core::artefact::{State, onyx::is_over as over};

use super::artefact_base::{ActiveTime, Artefact};
use super::context::{Context, Reg};
use super::hook::Thread;
use super::world::read;
use super::{artefact_skills, protectors};
use crate::artefact_skills::Phase;
use crate::raw::{self, site};

struct Onyx<'t> {
    it: Artefact<'t>,
    own: raw::SkillOnyx,
}

impl<'t> Onyx<'t> {
    /// # Safety
    /// `raw` is a live Onyx, on the thread that ticks its world.
    unsafe fn of(raw: Option<raw::Artefact>, thread: &'t Thread) -> Self {
        let raw = raw.expect("onyx: which");
        // SAFETY: the caller's.
        unsafe { Onyx { it: Artefact::of(raw, thread), own: raw.onyx() } }
    }

    fn time(&self) -> ActiveTime {
        // SAFETY: `of`'s contract.
        unsafe { ActiveTime::at(self.own.active_left()) }
    }

    /// Each part of the body that it protects, with what the part asks about a hit.
    fn protected(&self) -> impl Iterator<Item = (raw::MedicalPool, raw::DamageProtector)> {
        let player = self.it.player().expect("onyx: whose");
        // SAFETY: `of`'s contract: it has a protector for each part its config names.
        let (first, end, parts) = unsafe { (self.own.protectors(), self.own.protectors_end(), self.own.parts()) };
        first.zip(end).zip(parts).into_iter().flat_map(move |((first, end), parts)| {
            let count = end.index_from(first).expect("onyx: its protectors");
            // SAFETY: as above; a name is a terminated text.
            (0..count).map(move |at| unsafe { (protectors::part(player, parts.at(at).name()), first.at(at)) })
        })
    }

    fn enable_passive(&self) {
        for (part, protector) in self.protected() {
            // SAFETY: `of`'s contract; it protects nothing before its player has it.
            unsafe { protectors::join(part, protector) };
        }
    }

    /// Which of its two now changes a hit, if one does: of several that work only the first takes its share, and one too
    /// many of its kind gives no passive.
    fn phase(&self) -> Option<Phase> {
        match self.it.state() {
            State::Passive => (!artefact_skills::uncounted(self.it.thread, self.it.raw)).then_some(Phase::Passive),
            _ => self.it.works_first().then_some(Phase::Active),
        }
    }
}

pub fn tick(ctx: &mut Context<'_>) {
    use site::onyx_tick as at;
    // SAFETY: at tick_impl's start ECX is an Onyx and the rest on the stack.
    unsafe {
        let passed = read(at::arguments(ctx).expect("onyx: tick's arguments").elapsed());
        Onyx::of(at::onyx(ctx), ctx.thread()).time().pass(passed);
    }
}

pub fn enable_passive(ctx: &mut Context<'_>) {
    // SAFETY: at enable_passive_effects' start ECX is an Onyx in a player's inventory.
    unsafe { Onyx::of(site::onyx_enable_passive::onyx(ctx), ctx.thread()) }.enable_passive();
}

pub fn disable_passive(ctx: &mut Context<'_>) {
    // SAFETY: at disable_passive_effects' start ECX is an Onyx in a player's inventory.
    for (part, protector) in unsafe { Onyx::of(site::onyx_disable_passive::onyx(ctx), ctx.thread()) }.protected() {
        // SAFETY: as above.
        unsafe { protectors::leave(part, protector) };
    }
}

pub fn enable_active(ctx: &mut Context<'_>) {
    // SAFETY: at enable_active_effects' start ECX is an Onyx in a player's inventory.
    unsafe {
        let onyx = Onyx::of(site::onyx_enable_active::onyx(ctx), ctx.thread());
        onyx.time().begin(onyx.it, read(onyx.own.active_time()));
        onyx.own.absorb().write(read(onyx.own.absorb_total()));
    }
}

pub fn disable_active(ctx: &mut Context<'_>) {
    // SAFETY: at disable_active_effects' start ECX is an Onyx.
    unsafe {
        let onyx = Onyx::of(site::onyx_disable_active::onyx(ctx), ctx.thread());
        onyx.time().set(0);
        onyx.own.absorb().write(0.0);
    }
}

pub fn is_over(ctx: &mut Context<'_>) {
    // SAFETY: at active_effect_ended's start ECX is an Onyx.
    let over = unsafe {
        let onyx = Onyx::of(site::onyx_is_over::onyx(ctx), ctx.thread());
        over(onyx.time().left(), read(onyx.own.absorb()))
    };
    ctx.set_reg(Reg::Eax, u32::from(over));
}

pub fn save(ctx: &mut Context<'_>) {
    use site::onyx_save as at;
    // SAFETY: at serialize's start ECX is an Onyx and the rest on the stack. The writer copies its value before it returns;
    // the names are terminated statics.
    unsafe {
        let onyx = Onyx::of(at::onyx(ctx), ctx.thread());
        let writer = onyx.it.save(at::arguments(ctx).expect("onyx: serialize's arguments"));
        if onyx.it.works() {
            onyx.time().save(writer);
            let (file, function) = (c"onyx.rs".as_ptr().cast(), c"onyx::save".as_ptr().cast());
            let name = c"m_damage_to_absorb".as_ptr().cast();
            raw::engine_write_f32(onyx.own.absorb().cast(), Some(writer), file, 0, function, name);
        }
    }
}

pub fn load(ctx: &mut Context<'_>) {
    use site::onyx_load as at;
    // SAFETY: at deserialize's start ECX is an Onyx and the rest on the stack. The lists of the parts of the body were made
    // empty before.
    unsafe {
        let onyx = Onyx::of(at::onyx(ctx), ctx.thread());
        let world = onyx.it.load(at::arguments(ctx).expect("onyx: deserialize's arguments"));
        if onyx.it.works() {
            onyx.time().set(world.word());
            onyx.own.absorb().write(f32::from_bits(world.word()));
        }
        if onyx.it.gives() {
            onyx.enable_passive();
        }
    }
}

pub fn shown(ctx: &mut Context<'_>) {
    use site::onyx_shown as at;
    // SAFETY: at fill_ui_info's start ECX is an Onyx and the cell on the stack.
    unsafe {
        let onyx = Onyx::of(at::onyx(ctx), ctx.thread());
        let cell = at::arguments(ctx).and_then(|told| told.cell()).expect("onyx: fill_ui_info's argument");
        onyx.it.show(cell);
        onyx.time().show(cell);
    }
}

/// A hit on a part of the body that it protects.
pub fn protect(ctx: &mut Context<'_>) {
    use site::onyx_protect as at;
    // SAFETY: at protect's start ECX is an Onyx that its player has, and the hit and its numbers on the stack.
    unsafe {
        let onyx = Onyx::of(at::onyx(ctx), ctx.thread());
        let told = at::arguments(ctx).expect("onyx: protect's arguments");
        let hit = told.hit().expect("onyx: which hit");
        if read(hit.kind()) != read(onyx.own.hit_kind()) {
            return;
        }
        let Some(phase) = onyx.phase() else { return };
        let damage = told.damage().expect("onyx: the hit's damage").value();
        let piercing = told.piercing().expect("onyx: the hit's piercing").value();
        let power = artefact_skills::power(ctx.thread(), onyx.it.raw, phase);
        let (less, pierces) = artefact_skills::onyx_values(onyx.own, phase).at_power(power, read(damage), read(piercing));
        damage.write(less);
        piercing.write(pierces);
    }
}
