//! A player's stamina in the game's memory, for patch 480 (stamina): it is a part of each player and bot, on the match's own
//! thread.

use engine_math::GameTime;
use game_core::modifiers::Modifier;
use game_core::stamina::{Settings, Stamina, Told, burden as cost, overburdened as too_heavy, sprint_price};

use super::artefact_hunt::RuleReader;
use super::context::{Context, Reg};
use super::hook::Thread;
use super::modifiers::KitModifiers;
use super::parse::Reader;
use super::saving::Saving;
use super::world::{floats, read};
use super::{medical, technical};
use crate::raw::{self, site};

/// A player's stamina, and what it hangs on.
struct Kept<'t> {
    raw: raw::PlayerStamina,
    settings: Settings,
    kit: KitModifiers<'t>,
}

impl<'t> Kept<'t> {
    /// # Safety
    /// `raw` is a live player's, on the thread that ticks it.
    unsafe fn of(raw: Option<raw::PlayerStamina>, thread: &'t Thread) -> Self {
        let raw = raw.expect("stamina: whose");
        // SAFETY: the caller's; the kit it names lives as long as its player.
        unsafe {
            let kit = KitModifiers::of(raw.modifiers().expect("stamina: a player's kit"), thread);
            Kept { raw, settings: settings(raw.settings()), kit }
        }
    }

    fn state(&self) -> Stamina {
        // SAFETY: `of`'s contract.
        unsafe { state(self.raw) }
    }

    fn become_state(&self, state: &Stamina) {
        let raw = self.raw;
        // SAFETY: `of`'s contract.
        unsafe {
            raw.current().write(state.value);
            raw.clock().write(state.ticked.0);
            raw.spent().write(state.spent.0);
            raw.boosted().write(state.boosted.0);
            raw.boosted_before().write(state.boosted_before.0);
            raw.tired().write(u8::from(state.tired));
        }
    }

    fn change<T>(&self, by: impl FnOnce(&mut Stamina, &Settings, &KitModifiers<'_>) -> T) -> T {
        let mut state = self.state();
        let told = by(&mut state, &self.settings, &self.kit);
        self.become_state(&state);
        told
    }
}

/// [`Stamina::lack`] of a player's.
///
/// # Safety
/// `raw` is a live player's.
pub(super) unsafe fn lack(raw: raw::PlayerStamina) -> f32 {
    // SAFETY: the caller's.
    unsafe { state(raw).lack(&settings(raw.settings())) }
}

/// # Safety
/// `raw` is a live player's.
unsafe fn state(raw: raw::PlayerStamina) -> Stamina {
    // SAFETY: the caller's.
    unsafe {
        Stamina {
            value: read(raw.current()),
            ticked: GameTime(read(raw.clock())),
            spent: GameTime(read(raw.spent())),
            boosted: GameTime(read(raw.boosted())),
            boosted_before: GameTime(read(raw.boosted_before())),
            tired: read(raw.tired()) != 0,
        }
    }
}

/// # Safety
/// `from` is a stamina's settings.
unsafe fn settings(from: raw::StaminaBaseParameters) -> Settings {
    // SAFETY: the caller's.
    let [
        max_value,
        sprint_spending_speed,
        regeneration_speed,
        amount_to_jump,
        start_low_stamina_value,
        stop_low_stamina_value,
        min_carried_weight,
        max_carried_weight,
        max_carried_weight_movement_speed_modifier,
        max_carried_weight_spending_speed_modifier,
    ] = unsafe { floats(from.numbers()) };
    Settings {
        max_value,
        sprint_spending_speed,
        regeneration_speed,
        amount_to_jump,
        start_low_stamina_value,
        stop_low_stamina_value,
        min_carried_weight,
        max_carried_weight,
        max_carried_weight_movement_speed_modifier,
        max_carried_weight_spending_speed_modifier,
    }
}

/// The game makes a player's, in their memory: nothing has happened to it, and nothing of it is in a kit's lists yet.
pub fn make(ctx: &mut Context<'_>) {
    use site::stamina_make as at;
    // SAFETY: at the constructor's start EAX is its memory, ECX the config's numbers, and the player's kit on the stack.
    unsafe {
        let raw = at::stamina(ctx).expect("stamina: its memory");
        let given = floats::<10>(at::settings(ctx).expect("stamina: its config").numbers());
        raw.settings().numbers().cast::<[f32; 10]>().write(given);
        raw.tired_event().target().write(0);
        raw.set_modifiers(at::arguments(ctx).and_then(|told| told.modifiers()));
        for (node, kind) in [(raw.spending(), Modifier::StaminaSpendingSpeed), (raw.movement(), Modifier::MovementSpeed)] {
            node.set_prev(None);
            node.set_next(None);
            node.index().write(kind as u32);
            node.value().write(0.0);
        }
        Kept::of(Some(raw), ctx.thread()).become_state(&Stamina::fresh(&settings(raw.settings()), GameTime::NEVER));
    }
}

/// A new life.
pub fn start(ctx: &mut Context<'_>) {
    use site::stamina_start as at;
    // SAFETY: at reset's start EAX is a player's stamina and ECX the time. The kit's lists were made empty before.
    unsafe { live_anew(at::stamina(ctx), ctx.thread(), GameTime(at::time(ctx))) }
}

/// A new life begins.
///
/// # Safety
/// `stamina` is a live player's, on the thread that ticks them, and the lists of their kit were made empty.
pub(super) unsafe fn live_anew(stamina: Option<raw::PlayerStamina>, thread: &Thread, now: GameTime) {
    // SAFETY: the caller's.
    unsafe {
        let kept = Kept::of(stamina, thread);
        kept.become_state(&Stamina::fresh(&kept.settings, now));
        for node in [kept.raw.spending(), kept.raw.movement()] {
            kept.kit.link(node);
            kept.kit.set(node, 0.0);
        }
    }
}

/// A tick of a player who lives.
pub fn tick(ctx: &mut Context<'_>) {
    use site::stamina_tick as at;
    // SAFETY: at tick's start EAX is a player's stamina and the rest is on the stack.
    let changed = unsafe {
        let told = at::arguments(ctx).expect("stamina: tick's arguments");
        let exertion = if read(told.sprints()) != 0 { Exertion::Sprints } else { Exertion::Rests };
        let stamina = at::stamina(ctx).expect("stamina: whose");
        go_on(stamina, ctx.thread(), GameTime(read(told.time())), exertion, read(told.quiet()) != 0)
    };
    ctx.set_reg(Reg::Eax, u32::from(changed));
}

/// What a player does while their stamina goes on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Exertion {
    Sprints,
    Rests,
}

/// It goes on to a time; whether that changes how its player goes. `again`: the match has been through that time before, and
/// nobody hears of it twice.
///
/// # Safety
/// `stamina` is a live player's, on the thread that ticks it.
pub(super) unsafe fn go_on(stamina: raw::PlayerStamina, thread: &Thread, now: GameTime, does: Exertion, again: bool) -> bool {
    // SAFETY: the caller's; whoever hears of a tired player was put there by the game.
    unsafe {
        let kept = Kept::of(Some(stamina), thread);
        let price = (does == Exertion::Sprints).then(|| {
            let price = sprint_price(&kept.settings, &kept.kit);
            technical::sprint_cost(kept.raw, medical::sprint(thread, kept.raw, price))
        });
        let changed = kept.change(|bar, settings, kit| bar.tick(settings, kit, now, price));
        let event = kept.raw.tired_event();
        if changed == Told::Tired && !again && read(event.target()) != 0 {
            raw::engine_call_event(Some(event));
        }
        changed != Told::Nothing
    }
}

/// A hit takes some.
///
/// # Safety
/// `stamina` is a live player's, on the thread of the hit.
pub(super) unsafe fn spend(stamina: raw::PlayerStamina, thread: &Thread, amount: f32) {
    // SAFETY: the caller's.
    unsafe { Kept::of(Some(stamina), thread) }.change(|bar, settings, _| bar.spend(settings, amount));
}

/// A player who held their breath to its end has none left.
///
/// # Safety
/// `stamina` is a live player's, on the thread that ticks it.
pub(super) unsafe fn empty(stamina: raw::PlayerStamina, thread: &Thread) {
    // SAFETY: the caller's.
    unsafe { Kept::of(Some(stamina), thread) }.change(|bar, settings, _| bar.spend(settings, bar.value));
}

/// A jump is paid for.
///
/// # Safety
/// `stamina` is a live player's, on the thread that ticks it.
pub(super) unsafe fn jump(stamina: raw::PlayerStamina, thread: &Thread) {
    // SAFETY: the caller's.
    unsafe { Kept::of(Some(stamina), thread) }.change(|bar, settings, kit| bar.jump(settings, kit));
}

/// Whether there is enough for a jump.
///
/// # Safety
/// As [`jump`].
pub(super) unsafe fn can_jump(stamina: raw::PlayerStamina, thread: &Thread) -> bool {
    // SAFETY: the caller's.
    let kept = unsafe { Kept::of(Some(stamina), thread) };
    kept.state().can_jump(&kept.settings, &kept.kit)
}

/// What the weight a player carries costs them now.
pub fn burden(ctx: &mut Context<'_>) {
    use site::stamina_burden as at;
    // SAFETY: at update_weight_modifiers' start EAX is a player's stamina and the weight is on the stack.
    unsafe {
        let weight = read(at::arguments(ctx).expect("stamina: the weight").weight());
        weigh_down(at::stamina(ctx).expect("stamina: whose"), ctx.thread(), weight);
    }
}

/// As [`burden`].
///
/// # Safety
/// `stamina` is a live player's, on the thread that ticks it.
pub(super) unsafe fn weigh_down(stamina: raw::PlayerStamina, thread: &Thread, weight: f32) {
    // SAFETY: the caller's: its nodes are in their kit's lists.
    unsafe {
        let kept = Kept::of(Some(stamina), thread);
        let cost = cost(&kept.settings, &kept.kit, weight);
        kept.kit.set(kept.raw.spending(), cost.spending_speed);
        kept.kit.set(kept.raw.movement(), cost.movement_speed);
    }
}

/// Whether who carries this weight carries too much to sprint.
///
/// # Safety
/// As [`jump`].
pub(super) unsafe fn is_overburdened(stamina: raw::PlayerStamina, weight: f32, thread: &Thread) -> bool {
    // SAFETY: the caller's.
    let kept = unsafe { Kept::of(Some(stamina), thread) };
    too_heavy(&kept.settings, &kept.kit, weight)
}

/// Saves it.
pub fn save(ctx: &mut Context<'_>) {
    use site::stamina_save as at;
    // SAFETY: at serialize's start EDI is a player's stamina and ESI the writer of the world.
    unsafe { write(at::stamina(ctx), ctx.thread(), at::writer(ctx)) }
}

/// What a world has of it.
///
/// # Safety
/// `stamina` is a live player's, on the thread that ticks them, and the writer the world's.
pub(super) unsafe fn write(stamina: Option<raw::PlayerStamina>, thread: &Thread, writer: Option<raw::BufferWriter>) {
    // SAFETY: the caller's.
    unsafe {
        let kept = Kept::of(stamina, thread);
        let (to, state) = (Saving::of(writer, c"stamina", thread), kept.state());
        to.f32(c"m_value", state.value);
        to.time(c"m_current_time_in_ms", state.ticked);
        to.time(c"m_last_spending_time_in_ms", state.spent);
        to.time(c"m_last_boost_time_in_ms", state.boosted);
        to.time(c"m_previous_boost_time_in_ms", state.boosted_before);
        to.bool(c"m_is_low_stamina", state.tired);
        to.f32(c"m_spending_speed_modifier.modifier_value()", read(kept.raw.spending().value()));
        to.f32(c"m_movement_speed_modifier.modifier_value()", read(kept.raw.movement().value()));
    }
}

/// What `save` wrote.
struct Saved {
    state: Stamina,
    spending: f32,
    movement: f32,
}

impl Saved {
    fn read(from: &mut Reader<'_>) -> Option<Saved> {
        let value = from.f32()?;
        let [ticked, spent, boosted, boosted_before] = [from.u32()?, from.u32()?, from.u32()?, from.u32()?].map(GameTime);
        let state = Stamina { value, ticked, spent, boosted, boosted_before, tired: from.u8()? != 0 };
        Some(Saved { state, spending: from.f32()?, movement: from.f32()? })
    }
}

/// Loads it. The kit's lists were made empty before.
pub fn load(ctx: &mut Context<'_>) {
    use site::stamina_load as at;
    // SAFETY: at deserialize's start ECX is a player's stamina and EAX the reader of its world.
    unsafe { take(at::stamina(ctx), ctx.thread(), at::reader(ctx)) }
}

/// It is as a world has it.
///
/// # Safety
/// As [`live_anew`], and the reader is the world's.
pub(super) unsafe fn take(stamina: Option<raw::PlayerStamina>, thread: &Thread, reader: Option<raw::BufferReader>) {
    // SAFETY: the caller's.
    unsafe {
        let saved = RuleReader::from_raw(thread, reader).parse(Saved::read);
        let saved = saved.expect("stamina: a world that ends in a stamina");
        put(stamina, thread, &saved.state, saved.spending, saved.movement);
    }
}

/// It is as a world has it, by the world's values themselves: its state, and what the carried weight made of the price of
/// a sprint and of the speed. For a world whose players' heads are rows of the match's state (`player_rows`).
///
/// # Safety
/// As [`live_anew`].
pub(super) unsafe fn put(stamina: Option<raw::PlayerStamina>, thread: &Thread, state: &Stamina, spending: f32, movement: f32) {
    // SAFETY: the caller's.
    unsafe {
        let kept = Kept::of(stamina, thread);
        kept.become_state(state);
        for (node, value) in [(kept.raw.spending(), spending), (kept.raw.movement(), movement)] {
            kept.kit.link(node);
            kept.kit.set(node, value);
        }
    }
}
