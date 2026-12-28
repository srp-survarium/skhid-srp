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
        let raw = self.raw;
        // SAFETY: `of`'s contract.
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
    unsafe {
        let kept = Kept::of(at::stamina(ctx), ctx.thread());
        kept.become_state(&Stamina::fresh(&kept.settings, GameTime(at::time(ctx))));
        for node in [kept.raw.spending(), kept.raw.movement()] {
            kept.kit.link(node);
            kept.kit.set(node, 0.0);
        }
    }
}

/// A tick of a player who lives.
pub fn tick(ctx: &mut Context<'_>) {
    use site::stamina_tick as at;
    // SAFETY: at tick's start EAX is a player's stamina and the rest is on the stack; whoever hears of a tired player was
    // put there by the game.
    unsafe {
        let kept = Kept::of(at::stamina(ctx), ctx.thread());
        let told = at::arguments(ctx).expect("stamina: tick's arguments");
        let price = (read(told.sprints()) != 0).then(|| {
            let price = sprint_price(&kept.settings, &kept.kit);
            technical::sprint_cost(kept.raw, medical::sprint(ctx.thread(), kept.raw, price))
        });
        let now = GameTime(read(told.time()));
        let changed = kept.change(|bar, settings, kit| bar.tick(settings, kit, now, price));
        let event = kept.raw.tired_event();
        if changed == Told::Tired && read(told.quiet()) == 0 && read(event.target()) != 0 {
            raw::engine_call_event(Some(event));
        }
        ctx.set_reg(Reg::Eax, u32::from(changed != Told::Nothing));
    }
}

/// A hit takes some.
pub fn spend(ctx: &mut Context<'_>) {
    use site::stamina_spend as at;
    // SAFETY: at spend's start EAX is a player's stamina and the amount on the stack.
    unsafe {
        let amount = read(at::arguments(ctx).expect("stamina: spend's argument").amount());
        Kept::of(at::stamina(ctx), ctx.thread()).change(|bar, settings, _| bar.spend(settings, amount));
    }
}

/// Holding a breath too long takes some.
pub fn take(ctx: &mut Context<'_>) {
    use site::stamina_take as at;
    // SAFETY: at decrease's start ECX is a player's stamina and the amount on the stack.
    unsafe {
        let amount = read(at::arguments(ctx).expect("stamina: decrease's argument").amount());
        Kept::of(at::stamina(ctx), ctx.thread()).change(|bar, settings, _| bar.take(settings, amount));
    }
}

/// A jump is paid for.
pub fn jump(ctx: &mut Context<'_>) {
    // SAFETY: at spend_jump's start EDI is a player's stamina.
    unsafe { Kept::of(site::stamina_jump::stamina(ctx), ctx.thread()) }.change(|bar, settings, kit| bar.jump(settings, kit));
}

/// Whether there is enough for a jump.
pub fn can_jump(ctx: &mut Context<'_>) {
    // SAFETY: at can_afford_jump's start EDI is a player's stamina; the answer goes back in EAX.
    let kept = unsafe { Kept::of(site::stamina_can_jump::stamina(ctx), ctx.thread()) };
    let answer = kept.state().can_jump(&kept.settings, &kept.kit);
    ctx.set_reg(Reg::Eax, u32::from(answer));
}

/// What the weight a player carries costs them now.
pub fn burden(ctx: &mut Context<'_>) {
    use site::stamina_burden as at;
    // SAFETY: at update_weight_modifiers' start EAX is a player's stamina, its nodes in their kit's lists, and the weight on
    // the stack.
    unsafe {
        let kept = Kept::of(at::stamina(ctx), ctx.thread());
        let weight = read(at::arguments(ctx).expect("stamina: the weight").weight());
        let cost = cost(&kept.settings, &kept.kit, weight);
        kept.kit.set(kept.raw.spending(), cost.spending_speed);
        kept.kit.set(kept.raw.movement(), cost.movement_speed);
    }
}

/// Whether they carry too much to sprint.
pub fn overburdened(ctx: &mut Context<'_>) {
    use site::stamina_overburdened as at;
    // SAFETY: at is_overburdened's start EDI is a player's stamina and the weight on the stack; the answer goes back in EAX.
    let answer = unsafe {
        let kept = Kept::of(at::stamina(ctx), ctx.thread());
        too_heavy(&kept.settings, &kept.kit, read(at::arguments(ctx).expect("stamina: the weight").weight()))
    };
    ctx.set_reg(Reg::Eax, u32::from(answer));
}

/// Saves it, by the game's writers, which name each value for the dump of a world that is not the others'.
pub fn save(ctx: &mut Context<'_>) {
    use site::stamina_save as at;
    // SAFETY: at serialize's start EDI is a player's stamina and ESI the writer. A writer copies its value, a local, before
    // it returns; the names are terminated statics.
    unsafe {
        let (kept, writer) = (Kept::of(at::stamina(ctx), ctx.thread()), at::writer(ctx));
        let state = kept.state();
        let (file, function) = (c"stamina.rs".as_ptr().cast(), c"stamina::save".as_ptr().cast());
        let number = |name: &core::ffi::CStr, value: f32| {
            raw::engine_write_f32((&raw const value).cast(), writer, file, 0, function, name.as_ptr().cast());
        };
        let time = |name: &core::ffi::CStr, value: GameTime| {
            raw::engine_write_u32((&raw const value.0).cast(), writer, file, 0, function, name.as_ptr().cast());
        };
        number(c"m_value", state.value);
        time(c"m_current_time_in_ms", state.ticked);
        time(c"m_last_spending_time_in_ms", state.spent);
        time(c"m_last_boost_time_in_ms", state.boosted);
        time(c"m_previous_boost_time_in_ms", state.boosted_before);
        raw::engine_write_bool((&raw const state.tired).cast(), writer, file, 0, function, c"m_is_low_stamina".as_ptr().cast());
        number(c"m_spending_speed_modifier.modifier_value()", read(kept.raw.spending().value()));
        number(c"m_movement_speed_modifier.modifier_value()", read(kept.raw.movement().value()));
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
    unsafe {
        let kept = Kept::of(at::stamina(ctx), ctx.thread());
        let saved = RuleReader::from_raw(ctx.thread(), at::reader(ctx)).parse(Saved::read);
        let saved = saved.expect("stamina: a world that ends in a stamina");
        kept.become_state(&saved.state);
        for (node, value) in [(kept.raw.spending(), saved.spending), (kept.raw.movement(), saved.movement)] {
            kept.kit.link(node);
            kept.kit.set(node, value);
        }
    }
}
