//! A gun's spread in the game's memory, for patch 481 (spread): each gun has its own, ticked and shot on the match's own
//! thread.

use engine_math::{GameTime, Vec3};
use game_core::scatter::{Draws, Eyes};
use game_core::spread::{Character, Eased, Gun, Held, Influence, Movement, Postures, Rules, Shooter, Spread, Stance};

use super::artefact_hunt::RuleReader;
use super::context::{Context, Reg};
use super::hook::Thread;
use super::modifiers::KitModifiers;
use super::parse::Reader;
use super::saving::Saving;
use super::world::{floats, read, write_floats};
use super::{second_sight, technical};
use crate::raw::{self, site};
use crate::second_sights;

/// A gun in its user's hands, and all its spread comes from.
struct InHand<'t> {
    raw: raw::DispersionCalculator,
    weapon: raw::Weapon,
    gun: Gun,
    character: Character,
    influence: Influence,
    kit: KitModifiers<'t>,
}

impl<'t> InHand<'t> {
    /// # Safety
    /// `raw` is of a live gun with a user, on the thread that ticks it.
    unsafe fn of(raw: Option<raw::DispersionCalculator>, thread: &'t Thread) -> Self {
        let raw = raw.expect("spread: whose");
        // SAFETY: the caller's; a gun's user gives it the numbers of the player's config, which outlive them.
        unsafe {
            let weapon = raw.weapon().expect("spread: a gun");
            InHand {
                raw,
                weapon,
                gun: gun(weapon),
                character: character(raw.character().expect("spread: the shooter's numbers")),
                influence: influence(raw.influence().expect("spread: the shooter's skill")),
                kit: KitModifiers::of_player(weapon.user().expect("spread: a shooter"), thread),
            }
        }
    }

    fn rules(&self) -> Rules<'_, KitModifiers<'t>> {
        Rules { gun: &self.gun, character: &self.character, influence: &self.influence, kit: &self.kit }
    }

    fn state(&self) -> Spread {
        // SAFETY: `of`'s contract.
        unsafe { state(self.raw) }
    }

    fn become_state(&self, state: &Spread) {
        // SAFETY: `of`'s contract.
        unsafe {
            write_eased(self.raw.body(), &state.character);
            write_eased(self.raw.shots(), &state.shots);
            self.raw.skill().write(state.influence);
        }
    }

    /// The gun's user, as the call says they are.
    fn shooter(&self, thread: &Thread, told: Told) -> Shooter {
        // SAFETY: `of`'s contract.
        let aims = unsafe { read(self.weapon.aimed()) } != 0 && !self.lowered(thread);
        Shooter {
            stance: [Stance::Standing, Stance::Crouching, Stance::Dead][told.stance as usize],
            movement: [Movement::Idle, Movement::CrouchWalk, Movement::Walk, Movement::Sprint, Movement::Jump]
                [told.movement as usize],
            aims,
            broken_arms: told.broken_arms,
            double_handed: told.double_handed != 0,
            low_stamina: told.low_stamina,
        }
    }

    /// Whether a switch of its sights has it off the eye.
    fn lowered(&self, thread: &Thread) -> bool {
        // SAFETY: `of`'s contract.
        unsafe { second_sight::holder(thread, self.weapon) }.is_some_and(|(holder, now)| second_sights::lowered(thread, &holder, now))
    }
}

/// What a call says of a gun's user.
struct Told {
    stance: u32,
    movement: u32,
    broken_arms: u8,
    double_handed: u8,
    low_stamina: f32,
}

/// # Safety
/// `raw` is a live gun's.
unsafe fn state(raw: raw::DispersionCalculator) -> Spread {
    // SAFETY: the caller's.
    unsafe { Spread { character: read_eased(raw.body()), shots: read_eased(raw.shots()), influence: read(raw.skill()) } }
}

/// # Safety
/// `weapon` is a live gun.
unsafe fn gun(weapon: raw::Weapon) -> Gun {
    // SAFETY: the caller's: eight floats its constructor wrote.
    let [
        base_dispersion,
        one_shoot_dispersion_amount,
        reload_dispersion_amount,
        speed_of_aiming,
        growth_speed,
        max_dispersion,
        from_the_hip_multiplier,
        aim_multiplier,
    ] = unsafe { floats(weapon.spread_parameters()) };
    Gun {
        base_dispersion,
        one_shoot_dispersion_amount,
        reload_dispersion_amount,
        speed_of_aiming,
        growth_speed,
        max_dispersion,
        from_the_hip_multiplier,
        aim_multiplier,
    }
}

/// The game has a prone stance in its configs which nobody takes.
fn postures(numbers: [f32; 12]) -> Postures {
    let [idle, idle_aim, walk, walk_aim, run, jump, crouch, crouch_aim, crouch_walk, crouch_walk_aim, _prone, _prone_aim] = numbers;
    let held = |hip, aimed| Held { hip, aimed };
    Postures {
        idle: held(idle, idle_aim),
        walk: held(walk, walk_aim),
        run,
        jump,
        crouch: held(crouch, crouch_aim),
        crouch_walk: held(crouch_walk, crouch_walk_aim),
    }
}

/// # Safety
/// `raw` is a live player's config's.
unsafe fn character(raw: raw::CharacterDispersionParams) -> Character {
    // SAFETY: the caller's: fifteen floats.
    let (numbers, [low_stamina, injury_penalty_for_double_handed, injury_penalty_for_one_handed]) =
        unsafe { (floats(raw.postures()), floats(raw.rest())) };
    Character { spread: postures(numbers), low_stamina, injury_penalty_for_double_handed, injury_penalty_for_one_handed }
}

/// # Safety
/// As [`character`].
unsafe fn influence(raw: raw::CharacterDispersionSkillInfluence) -> Influence {
    // SAFETY: the caller's: thirteen floats.
    unsafe { Influence { skill: postures(floats(raw.postures())), low_stamina: read(raw.low_stamina()) } }
}

/// # Safety
/// `raw` is a live gun's.
unsafe fn read_eased(raw: raw::TransitionHelper) -> Eased {
    // SAFETY: the caller's.
    unsafe {
        let [value, from, to, lasts] = floats(raw.values());
        Eased { value, from, to, lasts, began: GameTime(read(raw.began())) }
    }
}

/// # Safety
/// As [`read_eased`].
unsafe fn write_eased(raw: raw::TransitionHelper, eased: &Eased) {
    // SAFETY: the caller's.
    unsafe {
        write_floats(raw.values(), [eased.value, eased.from, eased.to, eased.lasts]);
        raw.began().write(eased.began.0);
    }
}

/// A gun comes into its user's hands, or its user into a life.
pub fn start(ctx: &mut Context<'_>) {
    use site::spread_start as at;
    // SAFETY: at initialize's start a gun's calculator, its user set, and what they do are on the stack and in registers.
    unsafe {
        let told = at::arguments(ctx).expect("spread: initialize's arguments");
        let gun = InHand::of(told.calculator(), ctx.thread());
        let shooter = gun.shooter(ctx.thread(), Told {
            stance: read(told.stance()),
            movement: read(told.movement()),
            broken_arms: at::broken_arms(ctx) as u8,
            double_handed: at::double_handed(ctx) as u8,
            low_stamina: read(told.low_stamina()),
        });
        gun.become_state(&Spread::start(&gun.rules(), &shooter, GameTime(read(told.time()))));
    }
}

/// A tick of its user, who lives.
pub fn tick(ctx: &mut Context<'_>) {
    use site::spread_tick as at;
    // SAFETY: at calculate_character_dispersion's start EDI is the calculator of a gun with a user, EAX how they move and
    // the rest is on the stack.
    unsafe {
        let gun = InHand::of(at::calculator(ctx), ctx.thread());
        let told = at::arguments(ctx).expect("spread: a tick's arguments");
        let shooter = gun.shooter(ctx.thread(), Told {
            stance: read(told.stance()),
            movement: at::movement(ctx),
            broken_arms: read(told.broken_arms()),
            double_handed: read(told.double_handed()),
            low_stamina: read(told.low_stamina()),
        });
        let mut spread = gun.state();
        spread.tick(&gun.rules(), &shooter, GameTime(read(told.time())));
        gun.become_state(&spread);
    }
}

/// A shot widens it.
pub fn fire(ctx: &mut Context<'_>) {
    use site::spread_fire as at;
    // SAFETY: at fire's start EDI is the calculator of a gun with a user and the time on the stack.
    unsafe {
        let gun = InHand::of(at::calculator(ctx), ctx.thread());
        let now = GameTime(read(at::arguments(ctx).expect("spread: fire's argument").time()));
        let mut spread = gun.state();
        spread.fire(&gun.rules(), now);
        gun.become_state(&spread);
    }
}

/// The gun's own spread with the ammunition it has.
///
/// # Safety
/// `weapon` is a live gun.
unsafe fn own(weapon: raw::Weapon) -> f32 {
    // SAFETY: the caller's; a gun keeps the ammunition it names.
    unsafe {
        let ammunition = weapon.retained_ammo().map_or(1.0, |item| read(item.ammo_data().spread()));
        gun(weapon).base_dispersion * ammunition
    }
}

/// What the crosshair asks: the gun's own part.
pub fn base(ctx: &mut Context<'_>) {
    // SAFETY: at get_base_dispersion's start ECX is a live gun's calculator; the answer goes back in XMM0.
    let own = unsafe { own(site::spread_base::calculator(ctx).and_then(|raw| raw.weapon()).expect("spread: a gun")) };
    ctx.set_xmm_f32(0, own);
}

/// Where a shot goes.
pub fn shot(ctx: &mut Context<'_>) {
    // SAFETY: at get_dispersed_bullet_direction's start a gun with a user, its user's eyes and room for the answer are on
    // the stack; the answer's address goes back in EAX.
    unsafe {
        let told = site::spread_shot::arguments(ctx).expect("spread: a shot's arguments");
        let weapon = told.weapon().expect("spread: a gun");
        let mut aim = read(weapon.aim_progress());
        if let Some((holder, now)) = second_sight::holder(ctx.thread(), weapon) {
            aim = second_sights::effective_aim(ctx.thread(), &holder, now, aim);
        }
        let steady = technical::steady(weapon.user().expect("spread: a shooter"));
        let spread = state(weapon.spread()).of_shot(own(weapon), aim == 1.0) * steady;
        let eyes = told.eyes().expect("spread: a shooter's eyes");
        let eyes = Eyes { right: Vec3::from_array(floats(eyes.right())), forward: Vec3::from_array(floats(eyes.forward())) };
        let (to, out) = (draw(weapon, |draws| draws.shot(&eyes, spread)), told.out().expect("spread: room for a shot"));
        write_floats(out.value(), to.to_array());
        ctx.set_reg(Reg::Eax, out.address());
    }
}

/// Where a pellet of it goes.
pub fn pellet(ctx: &mut Context<'_>) {
    use site::spread_pellet as at;
    // SAFETY: at get_dispersed_buckshot_direction's start EAX is a gun with ammunition; the shot's direction and room for
    // the pellet's are on the stack, and its address goes back in EAX.
    unsafe {
        let weapon = at::weapon(ctx).expect("spread: a gun");
        let told = at::arguments(ctx).expect("spread: a pellet's arguments");
        let shot = Vec3::from_array(floats(told.shot().expect("spread: a shot").value()));
        let apart = read(weapon.retained_ammo().expect("spread: ammunition").ammo_data().pellet_spread());
        let spread = (apart != 0.0).then(|| gun(weapon).base_dispersion * apart);
        let (to, out) = (draw(weapon, |draws| draws.pellet(shot, spread)), told.out().expect("spread: room for a pellet"));
        write_floats(out.value(), to.to_array());
        ctx.set_reg(Reg::Eax, out.address());
    }
}

/// Draws from a gun's own numbers.
///
/// # Safety
/// `weapon` is a live gun on the thread that shoots it.
unsafe fn draw<T>(weapon: raw::Weapon, by: impl FnOnce(&mut Draws) -> T) -> T {
    // SAFETY: the caller's.
    unsafe {
        let mut draws = Draws(read(weapon.random_state()));
        let drawn = by(&mut draws);
        weapon.random_state().write(draws.0);
        drawn
    }
}

/// A gun's zoom, or its spread, goes on its way.
pub fn eased_tick(ctx: &mut Context<'_>) {
    use site::eased_tick as at;
    // SAFETY: at transition_helper's tick's start ECX is a live gun's and EDX the time; the answer goes back in EAX.
    let there = unsafe {
        let raw = at::eased(ctx).expect("spread: what goes on");
        let mut eased = read_eased(raw);
        let there = eased.tick(GameTime(at::time(ctx)));
        write_eased(raw, &eased);
        there
    };
    ctx.set_reg(Reg::Eax, u32::from(there));
}

fn save_eased(to: &Saving<'_>, eased: &Eased) {
    to.f32(c"m_current_value", eased.value);
    to.f32(c"m_start_value", eased.from);
    to.f32(c"m_target_value", eased.to);
    to.f32(c"m_transition_time", eased.lasts);
    to.time(c"m_start_transition_time_in_ms", eased.began);
}

pub fn eased_save(ctx: &mut Context<'_>) {
    use site::eased_save as at;
    // SAFETY: at serialize's start EDI is a live gun's and ESI the writer of the world.
    unsafe {
        let to = Saving::of(at::writer(ctx), c"weapon", ctx.thread());
        save_eased(&to, &read_eased(at::eased(ctx).expect("spread: what is saved")));
    }
}

pub fn eased_load(ctx: &mut Context<'_>) {
    use site::eased_load as at;
    let parse = |from: &mut Reader<'_>| {
        Some(Eased { value: from.f32()?, from: from.f32()?, to: from.f32()?, lasts: from.f32()?, began: GameTime(from.u32()?) })
    };
    // SAFETY: at deserialize's start ECX is a live gun's and EAX the reader of its world.
    unsafe {
        let saved = RuleReader::from_raw(ctx.thread(), at::reader(ctx)).parse(parse);
        write_eased(at::eased(ctx).expect("spread: what is loaded"), &saved.expect("spread: a world that ends in a gun"));
    }
}

/// Saves it. The game loads it by its parts.
pub fn save(ctx: &mut Context<'_>) {
    use site::spread_save as at;
    // SAFETY: at serialize's start a live gun's calculator is on the stack, and EAX is the writer of the world.
    unsafe {
        let raw = at::arguments(ctx).and_then(|told| told.calculator()).expect("spread: whose");
        let (to, spread) = (Saving::of(at::writer(ctx), c"spread", ctx.thread()), state(raw));
        save_eased(&to, &spread.character);
        save_eased(&to, &spread.shots);
        to.f32(c"m_skill_influence", spread.influence);
    }
}
