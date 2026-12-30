//! A Spring in the game's memory, for patch 503 (artefact_kinds): its passive and its active are nodes in the lists of its
//! player's kit, some of the game's own config and some of ours. Its enable_passive (0x3118C0), disable_passive (0x311960)
//! and disable_active (0x311970) only call the functions that `link`, `unlink` and `unlink_active` replace.

use super::artefact_base::{ActiveTime, Artefact};
use super::artefact_skills;
use super::context::{Context, Reg};
use super::hook::Thread;
use super::world::read;
use crate::raw::{self, site};

struct Spring<'t> {
    it: Artefact<'t>,
    own: raw::SkillSpring,
}

impl<'t> Spring<'t> {
    /// # Safety
    /// `raw` is a live Spring, on the thread that ticks its world.
    unsafe fn of(raw: Option<raw::Artefact>, thread: &'t Thread) -> Self {
        let raw = raw.expect("spring: which");
        // SAFETY: the caller's.
        unsafe { Spring { it: Artefact::of(raw, thread), own: raw.spring() } }
    }

    fn time(&self) -> ActiveTime {
        // SAFETY: `of`'s contract.
        unsafe { ActiveTime::at(self.own.active_left()) }
    }

    fn passive(&self) -> [raw::ModifierNode; 3] {
        // SAFETY: `of`'s contract: its nodes are in it.
        unsafe {
            let (game, ours) = (self.own.first_node(), self.own.added_node());
            [ours.at(2), game.at(0), game.at(1)]
        }
    }

    fn active(&self) -> [raw::ModifierNode; 6] {
        // SAFETY: `of`'s contract: its nodes are in it.
        unsafe {
            let (game, ours) = (self.own.first_node(), self.own.added_node());
            [ours.at(0), ours.at(1), ours.at(3), game.at(2), game.at(3), game.at(4)]
        }
    }

    fn enable_passive(&self) {
        artefact_skills::spring_reload(self.own, self.it.player().expect("spring: whose"));
        let kit = self.it.kit();
        for node in self.passive() {
            kit.link(node);
        }
    }

    fn link_active(&self) {
        let kit = self.it.kit();
        for node in self.active() {
            kit.link(node);
        }
    }
}

pub fn tick(ctx: &mut Context<'_>) {
    use site::spring_tick as at;
    // SAFETY: at tick_impl's start ECX is a Spring and the rest on the stack.
    unsafe {
        let passed = read(at::arguments(ctx).expect("spring: tick's arguments").elapsed());
        Spring::of(at::spring(ctx), ctx.thread()).time().pass(passed);
    }
}

pub fn link(ctx: &mut Context<'_>) {
    // SAFETY: at add_passive_modifiers' start EAX is a Spring in a player's inventory.
    unsafe { Spring::of(site::spring_link::spring(ctx), ctx.thread()) }.enable_passive();
}

pub fn unlink(ctx: &mut Context<'_>) {
    use site::spring_unlink as at;
    // SAFETY: at remove_passive_modifiers' start a Spring is on the stack; its passive is linked.
    let spring = unsafe { Spring::of(at::arguments(ctx).and_then(|told| told.spring()), ctx.thread()) };
    let kit = spring.it.kit();
    for node in spring.passive() {
        kit.unlink(node);
    }
}

pub fn enable_active(ctx: &mut Context<'_>) {
    // SAFETY: at enable_active_effects' start ECX is a Spring in a player's inventory.
    let spring = unsafe { Spring::of(site::spring_enable_active::spring(ctx), ctx.thread()) };
    // SAFETY: `of`'s contract.
    spring.time().begin(spring.it, unsafe { read(spring.own.active_time()) });
    spring.link_active();
}

pub fn unlink_active(ctx: &mut Context<'_>) {
    use site::spring_unlink_active as at;
    // SAFETY: at remove_active_modifiers' start a Spring is on the stack; its active is linked.
    let spring = unsafe { Spring::of(at::arguments(ctx).and_then(|told| told.spring()), ctx.thread()) };
    let kit = spring.it.kit();
    for node in spring.active() {
        kit.unlink(node);
    }
}

pub fn is_over(ctx: &mut Context<'_>) {
    // SAFETY: at active_effect_ended's start ECX is a Spring.
    let left = unsafe { Spring::of(site::spring_is_over::spring(ctx), ctx.thread()) }.time().left();
    ctx.set_reg(Reg::Eax, u32::from(left == 0));
}

pub fn save(ctx: &mut Context<'_>) {
    use site::spring_save as at;
    // SAFETY: at serialize's start ECX is a Spring and the rest on the stack.
    unsafe {
        let spring = Spring::of(at::spring(ctx), ctx.thread());
        let writer = spring.it.save(at::arguments(ctx).expect("spring: serialize's arguments"));
        if spring.it.works() {
            spring.time().save(writer);
        }
    }
}

pub fn load(ctx: &mut Context<'_>) {
    use site::spring_load as at;
    // SAFETY: at deserialize's start ECX is a Spring and the rest on the stack. The kit's lists were made empty before.
    unsafe {
        let spring = Spring::of(at::spring(ctx), ctx.thread());
        let world = spring.it.load(at::arguments(ctx).expect("spring: deserialize's arguments"));
        if spring.it.works() {
            spring.time().set(world.word());
        }
        if spring.it.gives() {
            spring.enable_passive();
            if spring.it.works() {
                spring.link_active();
            }
        }
    }
}

pub fn shown(ctx: &mut Context<'_>) {
    use site::spring_shown as at;
    // SAFETY: at fill_ui_info's start ECX is a Spring and the cell on the stack.
    unsafe {
        let spring = Spring::of(at::spring(ctx), ctx.thread());
        let cell = at::arguments(ctx).and_then(|told| told.cell()).expect("spring: fill_ui_info's argument");
        spring.it.show(cell);
        spring.time().show(cell);
    }
}
