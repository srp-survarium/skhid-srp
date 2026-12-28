//! Carry an owned artefact above the right hand; Use takes a teammate's offer.
//! Native input, snapshots and inventory remain the simulation authority.
#![forbid(unsafe_code)]

use artefact_carry::{ArtefactId, Place, Refused};
use artefact_carry::carry::{self, Carry, CarryKey, Event, KeyPress, Token};
use ragdoll::math::Vec3;
use crate::vostok::{Action, ArtefactCarryOnInputExit, KeyboardAction, Context, Flow, InputHandler, Lock, GameCell, NoExit, ActionMask, Thread};

/// The Drop key's bit (action 36h, the input builder 0x242118).
const DROP: u32 = 1 << 22;
use crate::vostok::carry_runtime::{self as native, ArtefactClass, ArtefactDraw, HiddenWeapons, Key};
use crate::vostok::inventory::ContainerSpace;
use crate::vostok::draw::{self, DrawnBones};
use crate::vostok::world::Player;
use crate::vostok::breadcrumbs::{self, Reading};

mod pose;

#[derive(Clone, Copy)]
struct Attachment { item: u32, token: Token, at: [f32; 16] }
/// What a player's hands held when its life ended: a carrier's gun is
/// lowered and out of the scene, so its hands held the artefact, not the gun.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hands { Gun, Artefact }
#[derive(Clone, Copy)]
struct Owner { key: Key, carry: Carry, attachment: Option<Attachment>, death: Option<Hands> }
impl Owner {
    const fn new(key: Key) -> Self { Self { key, carry: Carry::NEW, attachment: None, death: None } }
}
struct Owners([Option<Owner>; 60]);
impl Owners {
    fn get(&self, key: Key) -> Option<&Owner> { self.0[key.index].as_ref().filter(|o| o.key == key) }
    fn get_mut(&mut self, key: Key) -> &mut Owner {
        if self.get(key).is_none() { self.0[key.index] = Some(Owner::new(key)); }
        self.0[key.index].as_mut().unwrap()
    }
}
static OWNERS: Lock<Owners> = Lock::new(Owners([None; 60]));
/// By weapon, not by owner: a respawn or a new kit replaces the owner, and
/// the models it took out must still go back before anything draws them.
static HIDDEN: Lock<HiddenWeapons> = Lock::new(HiddenWeapons::NEW);
static CHORD: GameCell<carry::Chord> = GameCell::new(carry::Chord::Idle);
static CARRY_KEY: GameCell<CarryKey> = GameCell::new(CarryKey::Up);
/// The offer the hud movie (by its id) was told last: None for none told to it.
static HINT: GameCell<Option<(usize, Option<Offer>)>> = GameCell::new(None);

/// What the prompt offers, in on_hud's order.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Offer {
    Grenade(crate::technical_return_to_sender::Prompt),
    Teammate,
    Gun(crate::weapon_pickup::Prompt),
    /// The shooting range's weapon desk (`range_desk::aims`).
    Desk,
}

fn machine(player: &Player<'_>, ctx: &Context<'_>) -> Carry {
    player.carry_key().and_then(|key| OWNERS.with(ctx.thread(), |o| o.get(key).map(|o| o.carry))).unwrap_or_default()
}

fn event(player: &Player<'_>, ctx: &Context<'_>, event: Event) {
    let Some(key) = player.carry_key() else { return };
    OWNERS.with(ctx.thread(), |owners| {
        let owner = owners.get_mut(key);
        let before = owner.carry;
        owner.carry.step(event);
        if owner.carry.artefact() != before.artefact() { owner.attachment = None; }
    });
}

/// Called on every set_input, including inputs for which native early-out
/// skips its copy. Command and Use edge detection therefore sees releases.
pub fn on_input(ctx: &mut Context<'_>) -> Flow<ArtefactCarryOnInputExit> {
    let Some(player) = native::player(ctx, native::PlayerSite::Input) else { return Flow::Continue };
    let Some((now, actions)) = native::incoming(ctx) else { return Flow::Continue };
    let before = machine(&player, ctx);
    if before.tank_pressed(actions) && player.alive() && let Some(inventory) = player.inventory() {
        inventory.press_tank(now.0);
    }

    // Artifact Hunt (patch 171) first: its take or delivery has the use key's press.
    let hunt = crate::artefact_hunt::input(&player, now.0, before.use_pressed(actions),
                                           before.pressed(actions, DROP));
    // Catch the Artifact (patch 270) then: its take has the use key's press too.
    let catch = crate::catch_battery::input(&player, now.0, before.use_pressed(actions),
                                            before.pressed(actions, DROP));
    let allowed = player.carry_allowed();
    if !allowed {
        event(&player, ctx, Event::Gone);
    }
    // H's press with the artefact up: the death's drop, by the living.
    if allowed && let Some(token) = before.drop_pressed(actions) && player.drop_carried(token.artefact) {
        event(&player, ctx, Event::Taken { now, token });
    }
    let artefact = machine(&player, ctx).slot(actions).filter(|_| allowed)
        .and_then(|slot| player.inventory()?.quick_artefact(slot));
    event(&player, ctx, Event::Input { now, actions, artefact });
    if hunt == crate::artefact_hunt::Input::Used || catch == crate::catch_battery::Input::Used {
        consume_use(&player, ctx);
        return Flow::Continue;
    }
    // Use is ours only when a take happens; otherwise the game has it
    // (a battery, a trap, a native pickup).
    if before.use_pressed(actions) {
        let taken = match target(&player, ctx) {
            // Resolve once more at commit: native world owns the current kit,
            // and the exact generation must still be offered.
            Some((donor, token)) => machine(&donor, ctx).offer() == Some(token) && reachable(&player, &donor)
                && match (donor.inventory(), player.inventory()) {
                    (Some(mut from), Some(mut to)) => from.transfer_artefact(&mut to, token.artefact),
                    _ => Err(Refused::OwnershipChanged),
                }.inspect(|()| event(&donor, ctx, Event::Taken { now, token })).is_ok(),
            None => ground_target(&player).zip(player.inventory())
                .is_some_and(|(item, mut inventory)| item.take(&mut inventory).is_ok()),
        };
        if taken { consume_use(&player, ctx); }
    }
    Flow::Continue
}

fn consume_use(player: &Player<'_>, ctx: &Context<'_>) {
    if let Some(key) = player.carry_key() {
        OWNERS.with(ctx.thread(), |owners| owners.get_mut(key).carry.consume_use());
    }
}

/// The client player's death (the only one a client's players have: 0x1F28E0
/// inlines the base's): patch 85 cooks the gun it held, then the carry's.
pub fn on_client_death(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(player) = native::player(ctx, native::PlayerSite::Death) {
        crate::weapon_pickup::died(&player, ctx.thread());
    }
    on_death(ctx)
}
pub fn on_death(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(player) = native::player(ctx, native::PlayerSite::Death) {
        let carry = machine(&player, ctx);
        // The first of the two death hooks decides, before Gone stows the hand.
        if let Some(key) = player.carry_key() {
            let hands = if carry.presentation(player.carry_time()).hide_weapon { Hands::Artefact } else { Hands::Gun };
            OWNERS.with(ctx.thread(), |owners| { owners.get_mut(key).death.get_or_insert(hands); });
        }
        if let Some(artefact) = carry.artefact() { player.drop_carried(artefact); }
        event(&player, ctx, Event::Gone);
    }
    Flow::Continue
}

fn death_hands(player: &Player<'_>, thread: &Thread) -> Option<Hands> {
    let key = player.carry_key()?;
    OWNERS.with(thread, |owners| owners.get(key)?.death)
}

/// Whether a dead player's gun was in its hands when it died: the ragdoll
/// drops a gun only then (a carrier's hands held the artefact).
pub fn gun_in_hands_at_death(player: &Player<'_>, thread: &Thread) -> bool {
    death_hands(player, thread) != Some(Hands::Artefact)
}
pub fn on_ground_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::carry_ground::save(ctx); Flow::Continue
}
pub fn on_ground_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::carry_ground::load(ctx); Flow::Continue
}

/// After set_input's copy: patch 85 plays a pickup command from the raw
/// actions first, then the carry filters them (it writes the whole mask),
/// then patch 85 holds the fire of a pickup waiting for its switch.
pub fn on_filter(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(player) = native::player(ctx, native::PlayerSite::Filter) {
        crate::weapon_pickup::on_filter(&player, ctx.thread());
        // Patch 196: a corpse shot told, for the death its victim is dead of now.
        crate::corpse_shot_dark::on_filter(&player, ctx.thread());
        if player.carry_key().is_some() {
            player.carry_filter(machine(&player, ctx).filtered());
        }
        crate::weapon_pickup::hold_fire(&player, ctx.thread());
    }
    Flow::Continue
}

pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(player) = native::player(ctx, native::PlayerSite::Tick) {
        if player.carry_allowed() {
            let carry = machine(&player, ctx);
            if carry.pending().is_some_and(|a| !player.carry_owned(a)) { event(&player, ctx, Event::PendingLost); }
            let owned = carry.artefact().is_none_or(|a| player.carry_owned(a));
            event(&player, ctx, Event::Tick { now: player.carry_time(), owned });
        } else { event(&player, ctx, Event::Gone); }
    }
    Flow::Continue
}

/// Initialization cleared native input. Even an identical (object, kit,
/// spawn time) starts here again when the spawn is replayed.
pub fn on_spawn(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(key) = native::player(ctx, native::PlayerSite::Spawn).and_then(|player| player.carry_key()) {
        OWNERS.with(ctx.thread(), |owners| owners.0[key.index] = None);
    }
    Flow::Continue
}

pub fn on_construct(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let object = native::constructed(ctx);
    OWNERS.with(ctx.thread(), |owners| {
        for slot in &mut owners.0 { if slot.is_some_and(|o| o.key.object == object) { *slot = None; } }
    });
    Flow::Continue
}

pub fn on_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(player) = native::player(ctx, native::PlayerSite::Save) { native::write_snapshot(ctx, machine(&player, ctx)); }
    Flow::Continue
}
pub fn on_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let offset = native::load_offset(ctx);
    if let (Some(player), Some(offset)) = (native::player(ctx, native::PlayerSite::Load), offset) {
        breadcrumbs::reading(ctx.thread(), Reading::PlayerRead { place: player.place(), offset });
    }
    let saved = native::read_snapshot(ctx).unwrap_or_default();
    if let Some(player) = native::player(ctx, native::PlayerSite::Load)
        && let Some(key) = player.carry_key() {
            OWNERS.with(ctx.thread(), |owners| {
                let owner = owners.get_mut(key);
                if owner.carry.artefact() != saved.artefact() { owner.attachment = None; }
                owner.carry = saved;
                // A rollback that takes the death back: the next death records afresh.
                if player.alive() { owner.death = None; }
            });
        }
    Flow::Continue
}

/// H's own events, down and up, as the key handler gets them: the input
/// builder's action query sees the down and not always the up, which left
/// the key held.
pub fn on_key(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let press = native::key_event(ctx, Action::ARTEFACT).map(|event| match event {
        KeyboardAction::Down | KeyboardAction::Hold => KeyPress::Pressed,
        KeyboardAction::Up => KeyPress::Released,
    });
    if press.is_some() {
        let key = CARRY_KEY.get(ctx.thread()).step(press);
        CARRY_KEY.set(ctx.thread(), key);
    }
    Flow::Continue
}

pub fn on_input_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(mut handler) = InputHandler::at_builder_end(ctx) {
        let actions = handler.actions().bits();
        let mut chord = CHORD.get(ctx.thread());
        let mut key = CARRY_KEY.get(ctx.thread());
        let encoded = chord.step(actions, &mut key);
        CHORD.set(ctx.thread(), chord);
        CARRY_KEY.set(ctx.thread(), key);
        handler.set_actions(ActionMask::from_bits(encoded));
        // Patch 180: Use's press on an offered live enemy grenade is its throw-back (patch 85 then
        // sees Use consumed).
        crate::technical_return_to_sender::on_input_end(&mut handler, ctx.thread());
        // Patch 85: Use's press on a dropped gun is sent as its pickup.
        crate::weapon_pickup::on_input_end(&mut handler, ctx.thread());
        // The range desk: Use's press at the desk opens its menus (the gun's pickup first).
        crate::range_desk::on_input_end(&mut handler, ctx.thread());
        // Patch 196: a shot into a corpse told in an input free of keys and commands.
        crate::corpse_shot_dark::on_input_end(&mut handler, ctx.thread());
    }
    Flow::Continue
}

pub fn on_hud(ctx: &Context<'_>) {
    // Patch 78's: shown only when Use would take (otherwise the native hint stays).
    // Artifact Hunt's artefact first (the owner: "picking up arti should take
    // a priority over weapon"): while Use would take it or put it in, nothing
    // here is aimed or shown, so no gun pickup goes into the input (Use stays
    // Use, which the hunt takes at carry.input in every game) and the hunt's
    // prompt is the one shown. Then patch 180's live enemy grenade (it is about
    // to explode), then patch 78's own targets, then patch 85's gun.
    let local = native::local_player(ctx);
    if local.as_ref().is_some_and(|player| crate::artefact_hunt::offers(player) || crate::catch_battery::offers(player)) {
        crate::weapon_pickup::aim(ctx, None);
        crate::range_desk::aimed(ctx.thread(), None);
        HINT.set(ctx.thread(), None);
        return;
    }
    let grenade = crate::technical_return_to_sender::aim(ctx, local.as_ref());
    let carry = grenade.is_none() && local.as_ref().is_some_and(|p| target(p, ctx).is_some() || ground_target(p).is_some());
    let gun = crate::weapon_pickup::aim(ctx, local.as_ref().filter(|_| !carry && grenade.is_none()));
    // Then the range desk (`shooting-range-desk.md`, 2.10).
    let desk = (gun.is_none() && !carry && grenade.is_none()).then(|| crate::range_desk::aims(ctx.thread(), local.as_ref())).flatten();
    crate::range_desk::aimed(ctx.thread(), desk);
    let desk = desk.is_some();
    let offer = match grenade {
        Some(grenade) => Some(Offer::Grenade(grenade)),
        None if carry => Some(Offer::Teammate),
        None => gun.map(Offer::Gun).or(desk.then_some(Offer::Desk)),
    };
    let Some(ui) = crate::vostok::GameWorldUi::at_update_icons(ctx) else { return };
    if let Some(movie) = ui.hud_movie() {
        crate::range_desk::notify(ctx.thread(), &movie);
        // Told when it changes: the movie keeps it, and shows or hides it
        // itself as the chat and the kits come and go. A movie never told
        // shows none.
        let previous = HINT.get(ctx.thread());
        if previous == Some((movie.id(), offer)) || (offer.is_none() && previous.is_none_or(|(id, _)| id != movie.id())) {
            return;
        }
        let mut text = [0u8; 0x200];
        let shown = match offer {
            Some(Offer::Grenade(crate::technical_return_to_sender::Prompt(name))) => {
                let name = if name.get().is_empty() { c"" } else { ui.translate(name.get(), &mut text) };
                movie.invoke_strings(c"root.show_artefact_offer", &[c"st_weapon_pick_up", name])
            }
            Some(Offer::Teammate) => movie.invoke_text(c"root.show_artefact_offer", c"st_artefact_take_teammate"),
            Some(Offer::Gun(crate::weapon_pickup::Prompt::Take(name))) => {
                let name = if name.get().is_empty() { c"" } else { ui.translate(name.get(), &mut text) };
                movie.invoke_strings(c"root.show_artefact_offer", &[c"st_weapon_pick_up", name])
            }
            // Why it cannot be taken (none is silent).
            Some(Offer::Gun(crate::weapon_pickup::Prompt::Cannot(key))) => movie.invoke_text(c"root.show_artefact_offer", key),
            Some(Offer::Desk) => movie.invoke_text(c"root.show_artefact_offer", c"st_srp_desk_change"),
            None => movie.invoke_text(c"root.show_artefact_offer", c""),
        };
        if shown { HINT.set(ctx.thread(), Some((movie.id(), offer))); }
    }
}

/// Another offer told to the movie (Artifact Hunt's), or the movie's own
/// emptied at a match's start: on_hud tells its own again.
pub fn forget_offer(thread: &Thread) {
    HINT.set(thread, None);
}

/// initialize_match's start: its `root.reset` empties the movie's offer.
pub fn on_initialize_match(ctx: &mut Context<'_>) -> Flow<NoExit> {
    forget_offer(ctx.thread());
    Flow::Continue
}

fn v([x, y, z]: [f32; 3]) -> Vec3 { Vec3::new(x, y, z) }
fn reachable(recipient: &Player<'_>, donor: &Player<'_>) -> bool {
    if recipient.id() == donor.id() || !recipient.alive() || !recipient.inserted() || !donor.alive() || !donor.inserted()
        || recipient.carry_team().is_none() || recipient.carry_team() != donor.carry_team() { return false; }
    let (eye, direction) = recipient.carry_eye();
    let (donor_eye, _) = donor.carry_eye();
    let destination = v(donor_eye) - Vec3::Y * 0.25;
    let delta = destination - v(eye);
    let distance = delta.length();
    if !(0.15..=2.2).contains(&distance) || v(direction).dot(delta) < 0.9 * distance { return false; }
    let Some(physics) = recipient.physics_world() else { return false };
    let ray = delta * (1.0 / distance);
    // The native level collision filter, also used by the foot IK. Dynamic
    // player hit bodies must not make their own offered hand an obstruction.
    physics.ray_test(eye, [ray.x, ray.y, ray.z], distance, 0x24, 2).is_none()
}

/// The offer Use would take: none without a free container.
fn target<'a>(recipient: &'a Player<'_>, ctx: &Context<'_>) -> Option<(Player<'a>, Token)> {
    if recipient.container_space() != ContainerSpace::Available { return None; }
    let mut best = None;
    let (eye, _) = recipient.carry_eye();
    let mut nearest = 2.2;
    for n in 0..20 {
        let Some(donor) = recipient.carry_peer(Place::parse(n).unwrap()) else { continue };
        let Some(token) = machine(&donor, ctx).offer() else { continue };
        if !reachable(recipient, &donor) { continue; }
        let (point, _) = donor.carry_eye();
        let distance = (v(point) - Vec3::Y * 0.25 - v(eye)).length();
        if distance < nearest { nearest = distance; best = Some((donor, token)); }
    }
    best
}

/// The dropped artefact Use would pick up: none without a free container.
fn ground_target<'t>(recipient: &Player<'t>) -> Option<crate::vostok::carry_ground::GroundItem<'t>> {
    if !recipient.alive() || !recipient.inserted() || recipient.container_space() != ContainerSpace::Available { return None; }
    let physics = recipient.physics_world()?;
    let (eye, forward) = recipient.carry_eye();
    let mut nearest = 2.2;
    let mut target = None;
    for id in 0..255 {
        let Some(item) = recipient.ground_item(ArtefactId::parse(id).unwrap()) else { continue };
        let Some(position) = item.position(recipient.carry_time()) else { continue };
        let point = v(position) + Vec3::Y * 0.10;
        let delta = point - v(eye);
        let distance = delta.length();
        if distance < 0.15 || distance >= nearest || v(forward).dot(delta) < distance * 0.9 { continue; }
        let ray = delta * (1. / distance);
        if physics.ray_test(eye, [ray.x, ray.y, ray.z], distance, 0x24, 2).is_some() { continue; }
        nearest = distance; target = Some(item);
    }
    target
}

pub fn on_damage_bones(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(bones) = DrawnBones::at_damage(ctx) {
        let player = bones.player();
        if player.alive() {
            pose::apply(&bones, machine(&player, ctx).presentation(player.carry_time()));
        }
    }
    Flow::Continue
}

pub fn on_bones(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(bones) = DrawnBones::at(ctx) else { return Flow::Continue };
    let player = bones.player();
    let Some(key) = player.carry_key() else { return Flow::Continue };
    if !player.alive() { return Flow::Continue; }
    let carry = machine(&player, ctx);
    let presentation = carry.presentation(player.carry_time());
    if let Some(matrix) = pose::apply(&bones, presentation) {
        let attachment = presentation.artefact.and_then(|a| {
            let draw = player.inventory()?.presentation(a)?;
            let item = draw.id();
            let token = carry.presentation_token()?;
            draw.update(ctx, native::DrawCommand::Present(matrix));
            Some(Attachment { item, token, at: matrix })
        });
        OWNERS.with(ctx.thread(), |owners| owners.get_mut(key).attachment = attachment);
    }
    Flow::Continue
}

/// The artefact on_bones drew in a player's hand this frame, in the world.
pub(crate) struct InHand { token: Token, at: [f32; 16] }

pub(crate) fn in_hand(ctx: &Context<'_>, player: &Player<'_>) -> Option<InHand> {
    let key = player.carry_key().filter(|_| player.alive())?;
    OWNERS.with(ctx.thread(), |owners| {
        let owner = owners.get(key)?;
        let now = owner.carry.presentation(player.carry_time());
        let held = owner.attachment.filter(|a| now.arms > 0.0 && now.artefact == Some(a.token.artefact))?;
        Some(InHand { token: held.token, at: held.at })
    })
}

impl InHand {
    /// Drawn again, `by` further in the world: for a demo that draws its holder elsewhere (demo_zone/late.rs).
    pub(crate) fn draw_moved(&self, ctx: &Context<'_>, player: &Player<'_>, by: &weapon_modules::Affine) {
        let Some(inventory) = player.inventory() else { return };
        let Some(draw) = inventory.presentation(self.token.artefact) else { return };
        let at = weapon_modules::Affine::from_matrix(&self.at).then(by);
        draw.update(ctx, native::DrawCommand::Present(at.matrix()));
    }
}

pub fn on_weapon(ctx: &mut Context<'_>) -> Flow<crate::vostok::ArtefactCarryOnWeaponExit> {
    let Some(player) = native::player(ctx, native::PlayerSite::Weapon) else { return Flow::Continue };
    // A dead body's weapon is drawn natively (its optics update their
    // models): its models go back here before it, unless it died carrying,
    // when they stay out and the native draw is skipped, as while alive.
    let hide = if player.alive() {
        machine(&player, ctx).presentation(player.carry_time()).hide_weapon
    } else {
        // Patch 85: a taken drop's gun, and a borrowed gun, are hidden too.
        death_hands(&player, ctx.thread()) == Some(Hands::Artefact)
            || crate::weapon_pickup::ragdoll_gun(ctx, &player) == crate::weapon_pickup::RagdollGun::Hidden
    };
    let hidden = HIDDEN.with(ctx.thread(), |weapons| native::weapon_visibility(ctx, hide, weapons));
    if hidden { Flow::Exit(crate::vostok::ArtefactCarryOnWeaponExit::Skeleton) } else { Flow::Continue }
}

/// Hand the temporarily removed models back before native on_hide removes
/// them. Its renderer asserts if asked to remove a model absent from scene.
pub fn on_weapon_hide(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(weapon) = native::WeaponHiding::at(ctx) {
        HIDDEN.with(ctx.thread(), |weapons| weapon.restore(weapons));
    }
    Flow::Continue
}

pub fn on_cull(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(player) = draw::culled_player(ctx)
        && player.alive() && machine(&player, ctx).active() { return draw::draw_anyway(ctx); }
    Flow::Continue
}

fn artefact_draw(ctx: &Context<'_>, class: ArtefactClass) -> bool {
    let Some(draw) = ArtefactDraw::at(ctx, class) else { return false };
    if draw.ground(ctx) { return true; }
    // Keep and Native alike leave an artefact we do not present to the native.
    if !draw.ours() { return false; }
    let held = OWNERS.with(ctx.thread(), |owners| owners.0.iter().flatten().find_map(|owner| {
        let a = owner.attachment?;
        (a.item == draw.id() && owner.carry.artefact() == Some(a.token.artefact)).then_some(())
    }));
    draw.update(ctx, if held.is_some() { native::DrawCommand::Keep } else { native::DrawCommand::Native })
}

macro_rules! callback {
    ($fn:ident, $class:ident, $exit:ident) => {
        pub fn $fn(ctx: &mut Context<'_>) -> Flow<crate::vostok::$exit> {
            if artefact_draw(ctx, ArtefactClass::$class) { Flow::Exit(crate::vostok::$exit::Done) } else { Flow::Continue }
        }
    };
}
callback!(on_spring, Spring, ArtefactCarryOnSpringExit);
callback!(on_lifebone, Lifebone, ArtefactCarryOnLifeboneExit);
callback!(on_onyx, Onyx, ArtefactCarryOnOnyxExit);
callback!(on_rattle, Rattle, ArtefactCarryOnRattleExit);

pub fn on_flower_query(ctx: &mut Context<'_>) -> Flow<crate::vostok::ArtefactCarryOnFlowerQueryExit> {
    if crate::vostok::carry_flower::query(ctx) { Flow::Exit(crate::vostok::ArtefactCarryOnFlowerQueryExit::Done) } else { Flow::Continue }
}
pub fn on_flower_ready(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::carry_flower::ready(ctx);
    Flow::Continue
}
pub fn on_flower_destroy(ctx: &mut Context<'_>) -> Flow<NoExit> {
    crate::vostok::carry_flower::destroy(ctx);
    Flow::Continue
}
