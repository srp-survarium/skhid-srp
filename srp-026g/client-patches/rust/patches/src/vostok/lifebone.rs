//! A Lifebone in the game's memory, for patch 503 (artefact_kinds): the parts of its player's body ask it how they
//! regenerate for as long as the player has it, and its active heals them.

use core::iter::successors;

use game_core::artefact::lifebone::healed;
use game_core::body::Regeneration;
use engine_math::GameTime;

use super::artefact_base::{ActiveTime, Artefact};
use super::context::{Context, Reg};
use super::hook::Thread;
use super::world::read;
use super::{artefact_skills, protectors};
use crate::artefact_skills::Phase;
use crate::raw::{self, site};

/// The parts of the body that its active heals.
const HEALS: [&core::ffi::CStr; 7] = [c"pain", c"body", c"head", c"left_hand", c"right_hand", c"left_leg", c"right_leg"];

struct Lifebone<'t> {
    it: Artefact<'t>,
    own: raw::SkillLifebone,
}

impl<'t> Lifebone<'t> {
    /// # Safety
    /// `raw` is a live Lifebone, on the thread that ticks its world.
    unsafe fn of(raw: Option<raw::Artefact>, thread: &'t Thread) -> Self {
        let raw = raw.expect("lifebone: which");
        // SAFETY: the caller's.
        unsafe { Lifebone { it: Artefact::of(raw, thread), own: raw.lifebone() } }
    }

    fn time(&self) -> ActiveTime {
        // SAFETY: `of`'s contract.
        unsafe { ActiveTime::at(self.own.active_left()) }
    }

    fn player(&self) -> raw::Player {
        self.it.player().expect("lifebone: whose")
    }

    /// Each part of the body whose regeneration it changes, with what the part asks.
    fn regenerates(&self) -> impl Iterator<Item = (raw::RegenerationList, raw::RegenerationNode)> {
        let player = self.player();
        // SAFETY: `of`'s contract: it has a node for each part its config names.
        let (first, end, nodes) = unsafe { (self.own.regeneration(), self.own.regeneration_end(), self.own.nodes()) };
        first.zip(end).zip(nodes).into_iter().flat_map(move |((first, end), nodes)| {
            let count = end.index_from(first).expect("lifebone: its parts");
            // SAFETY: as above; a name is a terminated text.
            (0..count).map(move |at| unsafe { (protectors::part(player, first.at(at).name()).regeneration(), nodes.at(at)) })
        })
    }

    fn enable_passive(&self) {
        for (list, node) in self.regenerates() {
            // SAFETY: `of`'s contract; no part asks it before its player has it.
            unsafe { join(list, node) };
        }
    }

    /// The affects it is for end, and each part it heals is whole.
    fn heal(&self, time: GameTime) {
        // SAFETY: `of`'s contract; a name is a terminated text, and healing keeps the player and their parts.
        unsafe {
            if let (Some(first), Some(end)) = (self.own.affects(), self.own.affects_end()) {
                for affect in (0..end.index_from(first).expect("lifebone: its affects")).map(|at| first.at(at)) {
                    let part = protectors::part(self.player(), affect.name());
                    raw::engine_remove_affect(Some(part), time.0, read(affect.affect()));
                }
            }
            let body = self.player().damage_model().expect("lifebone: a player's body");
            for part in HEALS.into_iter().filter_map(|name| raw::engine_find_pool(Some(body.pools()), &name.as_ptr().cast())) {
                if let Some(lacks) = healed(read(part.health()), read(part.maximum())) {
                    let power = artefact_skills::power(self.it.thread, self.it.raw, Phase::Active);
                    raw::engine_increase_health(Some(part), time.0, lacks * power);
                }
            }
        }
    }
}

/// A part asks one that no part asks.
///
/// # Safety
/// Both are live, on the thread that changes the player.
pub(super) unsafe fn join(list: raw::RegenerationList, node: raw::RegenerationNode) {
    // SAFETY: the caller's; a list's links lead to live nodes: who frees one takes it out first.
    unsafe {
        node.set_next(None);
        match list.head() {
            Some(_) => list.tail().expect("lifebone: a list's last").set_next(Some(node)),
            None => list.set_head(Some(node)),
        }
        list.set_tail(Some(node));
    }
}

/// It asks it no more, if it did.
///
/// # Safety
/// As `join`.
pub(super) unsafe fn leave(list: raw::RegenerationList, node: raw::RegenerationNode) {
    // SAFETY: as `join`.
    unsafe {
        let mut before = None;
        for one in successors(list.head(), |one| one.next()) {
            if one != node {
                before = Some(one);
                continue;
            }
            let after = one.next();
            match before {
                Some(before) => before.set_next(after),
                None => list.set_head(after),
            }
            if after.is_none() {
                list.set_tail(before);
            }
            return;
        }
    }
}

pub fn tick(ctx: &mut Context<'_>) {
    use site::lifebone_tick as at;
    // SAFETY: at tick_impl's start ECX is a Lifebone and the rest on the stack.
    unsafe {
        let passed = read(at::arguments(ctx).expect("lifebone: tick's arguments").elapsed());
        Lifebone::of(at::lifebone(ctx), ctx.thread()).time().pass(passed);
    }
}

pub fn enable_passive(ctx: &mut Context<'_>) {
    // SAFETY: at enable_passive_effects' start ECX is a Lifebone in a player's inventory.
    unsafe { Lifebone::of(site::lifebone_enable_passive::lifebone(ctx), ctx.thread()) }.enable_passive();
}

pub fn disable_passive(ctx: &mut Context<'_>) {
    // SAFETY: at disable_passive_effects' start ECX is a Lifebone in a player's inventory.
    for (list, node) in unsafe { Lifebone::of(site::lifebone_disable_passive::lifebone(ctx), ctx.thread()) }.regenerates() {
        // SAFETY: as above.
        unsafe { leave(list, node) };
    }
}

pub fn enable_active(ctx: &mut Context<'_>) {
    use site::lifebone_enable_active as at;
    // SAFETY: at enable_active_effects' start ECX is a Lifebone in a player's inventory and the time on the stack.
    unsafe {
        let lifebone = Lifebone::of(at::lifebone(ctx), ctx.thread());
        lifebone.heal(GameTime(read(at::arguments(ctx).expect("lifebone: enable_active's arguments").time())));
        lifebone.time().begin(lifebone.it, read(lifebone.own.active_time()));
    }
}

pub fn disable_active(ctx: &mut Context<'_>) {
    // SAFETY: at disable_active_effects' start ECX is a Lifebone.
    unsafe { Lifebone::of(site::lifebone_disable_active::lifebone(ctx), ctx.thread()) }.time().set(0);
}

pub fn is_over(ctx: &mut Context<'_>) {
    // SAFETY: at active_effect_ended's start ECX is a Lifebone.
    let left = unsafe { Lifebone::of(site::lifebone_is_over::lifebone(ctx), ctx.thread()) }.time().left();
    ctx.set_reg(Reg::Eax, u32::from(left == 0));
}

pub fn save(ctx: &mut Context<'_>) {
    use site::lifebone_save as at;
    // SAFETY: at serialize's start ECX is a Lifebone and the rest on the stack.
    unsafe {
        let lifebone = Lifebone::of(at::lifebone(ctx), ctx.thread());
        let writer = lifebone.it.save(at::arguments(ctx).expect("lifebone: serialize's arguments"));
        if lifebone.it.works() {
            lifebone.time().save(writer);
        }
    }
}

pub fn load(ctx: &mut Context<'_>) {
    use site::lifebone_load as at;
    // SAFETY: at deserialize's start ECX is a Lifebone and the rest on the stack. The lists of the parts of the body were
    // made empty before.
    unsafe {
        let lifebone = Lifebone::of(at::lifebone(ctx), ctx.thread());
        let world = lifebone.it.load(at::arguments(ctx).expect("lifebone: deserialize's arguments"));
        if lifebone.it.works() {
            lifebone.time().set(world.word());
        }
        if lifebone.it.gives() {
            lifebone.enable_passive();
        }
    }
}

pub fn shown(ctx: &mut Context<'_>) {
    use site::lifebone_shown as at;
    // SAFETY: at fill_ui_info's start ECX is a Lifebone and the cell on the stack.
    unsafe {
        let lifebone = Lifebone::of(at::lifebone(ctx), ctx.thread());
        let cell = at::arguments(ctx).and_then(|told| told.cell()).expect("lifebone: fill_ui_info's argument");
        lifebone.it.show(cell);
        lifebone.time().show(cell);
    }
}

/// A part that asks it regenerates. A Sponge's parts ask here too.
pub fn regenerate(ctx: &mut Context<'_>) {
    use site::lifebone_regenerate as at;
    // SAFETY: at regeneration_modifier's start ECX is an artefact that its player has, and the part's numbers and the record
    // of its config on the stack.
    unsafe {
        let asked = at::asked(ctx).expect("lifebone: which");
        let told = at::arguments(ctx).expect("lifebone: regeneration_modifier's arguments");
        let part = told.tick().expect("lifebone: a part's regeneration");
        let record = told.record().expect("lifebone: what it makes of it");
        if artefact_skills::uncounted(ctx.thread(), asked) {
            return;
        }
        let was = Regeneration { speed: read(part.rate()), delay: read(part.delay()), limit: read(part.limit()) };
        let power = artefact_skills::power(ctx.thread(), asked, Phase::Passive);
        let now = artefact_skills::regeneration_of(asked, record).at_power(was, power);
        part.rate().write(now.speed);
        part.delay().write(now.delay);
        part.limit().write(now.limit);
    }
}
