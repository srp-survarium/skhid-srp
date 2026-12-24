//! The shooting range's weapon desk (`docs/notes/shooting-range-desk.md`), the world's side: a range
//! match (srp's options tag 13) keeps the desk's state in its world after the respawn rule
//! (`range_desk::State`, srp-validate reads the same bytes), the match server's commits are played
//! at each place's tick (the one step every game and the server's mirror take), a build listed is
//! cooked and its gun's clips registered in the list's order, and slot 7 is made the place's chosen
//! build through patch 85's switch (`weapon_pickup::desk_arm`, `desk_spawn`), as Arms Race's ladder
//! gun is. Every other match: nothing.
#![forbid(unsafe_code)]

mod assembly;
mod placement;
mod showcase;

pub use showcase::{notify, on_after_move, on_camera, on_frame, position, preview, take, turn, zoom};

use range_desk::{Build, DeskBuild, Played, State};
use world_frame::Frame;

use crate::vostok::gun_cook::DeskCook;
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::parse::Reader;
use crate::vostok::{Context, Flow, GameCell, NoExit, OptionsRead, Thread, WorldLoad, respawn};

/// srp's block after the options: its magic, then `{u8 tag, u8 len, bytes}`.
const SRPX: [u8; 4] = *b"SRPX";
/// A shooting range's match: one byte, 1 (the server's `SRPX_RANGE`).
const TAG_RANGE: u8 = 13;

/// The desk of the match whose options were last read.
#[derive(Clone, Copy)]
enum Desk {
    /// Any other match, or no options read yet.
    Off,
    /// A range match: the desk's state as this game's world has it now, and how many of its listed
    /// builds this game registered the clips of (the registry only grows; a rollback lists the same
    /// builds again, the server's values being final).
    Range { state: State, registered: u8 },
}

static DESK: GameCell<Desk> = GameCell::new(Desk::Off);

/// What srp's block after the options says: an entry of another tag is stepped over, a cut one
/// ends the block.
fn of_match(mut rest: Reader<'_>) -> Desk {
    if rest.array::<4>() != Some(SRPX) {
        return Desk::Off;
    }
    let mut desk = Desk::Off;
    while let (Some(tag), Some(len)) = (rest.u8(), rest.u8()) {
        let Some(entry) = rest.take(usize::from(len)) else { break };
        if (tag, entry) == (TAG_RANGE, &[1][..]) {
            desk = Desk::Range { state: State::EMPTY, registered: 0 };
        }
    }
    desk
}

fn options_read(ctx: &Context<'_>, read: Option<OptionsRead<'_>>) -> Flow<NoExit> {
    showcase::clear(ctx.thread());
    DESK.set(ctx.thread(), read.map_or(Desk::Off, |read| of_match(read.rest())));
    Flow::Continue
}

/// process_static_match_info after its deserialize (0x27B92D).
pub fn on_static_info(ctx: &mut Context<'_>) -> Flow<NoExit> {
    options_read(ctx, OptionsRead::at_static_info(ctx))
}

/// A replay's chunk 1 after its deserialize (0x1F0971).
pub fn on_replay_options(ctx: &mut Context<'_>) -> Flow<NoExit> {
    options_read(ctx, OptionsRead::at_replay(ctx))
}

/// Whether the match is a shooting range's.
pub fn running(thread: &Thread) -> bool {
    matches!(DESK.get(thread), Desk::Range { .. })
}

/// A drop taken into slot 7 supersedes the last desk order at the pickup command. Waiting
/// for the holster here would also erase a newer order received during that switch.
pub fn picked_primary(thread: &Thread, place: range_desk::Place) {
    let Desk::Range { mut state, registered } = DESK.get(thread) else { return };
    state.picked_primary(place);
    DESK.set(thread, Desk::Range { state, registered });
}

/// The world check's view of the match (patch 87).
pub fn context(thread: &Thread) -> srp_validate::world::Kind<'static> {
    match DESK.get(thread) {
        Desk::Off => srp_validate::world::Kind::Plain,
        Desk::Range { .. } => srp_validate::world::Kind::Range,
    }
}

/// What the listed build `index` is cooked with: its gun, its modules packed as patch 418 packs a
/// sandbox build's, its parts by the gun's set, its round. None: no such build, or its modules or
/// parts are none the records can hold (the server's fit rule passed them: logged).
pub fn cook_of(thread: &Thread, index: DeskBuild) -> Option<DeskCook> {
    let Desk::Range { state, .. } = DESK.get(thread) else { return None };
    let build = state.build(index)?;
    let cook = dressed(&build);
    if cook.is_none() {
        log::refusal(thread, &[Text("range desk: build "), Dec(u32::from(index.get())),
                               Text(" cannot be dressed (its modules or parts)")]);
    }
    cook
}

/// A build's gun record: its modules in their slots (the second sight on its side) and its parts.
fn dressed(build: &Build) -> Option<DeskCook> {
    use weapon_kit::{Logical, Side, Slot};
    /// The record id of a module in a slot (the slot's byte added): none an item has.
    const MODULE_ITEM: u32 = u32::MAX - 0x2EF;
    let mut logical = Logical::new();
    for (slot, module) in [(Slot::Scope, build.scope), (Slot::Muzzle, build.muzzle), (Slot::Grip, build.grip)] {
        if let Some(module) = module {
            logical.put(slot, MODULE_ITEM + u32::from(slot.byte()), u32::from(module.get()));
        }
    }
    if let Some((sight, side)) = build.second_sight {
        let side = match side {
            range_desk::Side::Left => Side::Left,
            range_desk::Side::Right => Side::Right,
        };
        logical.put_second_sight(MODULE_ITEM + u32::from(Slot::SecondSight.byte()), u32::from(sight.get()), side);
    }
    let gun = build.gun.get();
    let parts = crate::vostok::part_sets::with(|sets| crate::range_bench::parts_of(sets, gun, build.parts.0))?;
    Some(DeskCook { gun, records: logical.pack(), parts, round: build.round.get() })
}

/// The respawn rule's bytes saved: the desk's state after them, in a range match (srp-validate's
/// `Range`, which the server and patch 87 read there).
pub fn on_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Desk::Range { state, .. } = DESK.get(ctx.thread()) {
        respawn::save(ctx, &state.encode());
    }
    Flow::Continue
}

/// The respawn rule's bytes loaded (a late join, a resync, a rollback): the desk's state after them
/// is the world's. Patch 87 and the server refuse a range world without one before its load, so a
/// load without it is a fault of ours: the game stops.
pub fn on_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Desk::Range { registered, .. } = DESK.get(thread) else { return Flow::Continue };
    let state = respawn::load::<{ State::BYTES }>(ctx).and_then(|bytes| State::decode(&bytes));
    let Some(state) = state else { panic!("range desk: a range world loaded without its desk state") };
    DESK.set(thread, Desk::Range { state, registered });
    Flow::Continue
}

/// Every game's place tick (`technical.place_tick`, a rollback's replay too): the desk's value of
/// this tick played; a build listed is cooked from the place's player and its clips registered.
pub fn on_place_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Desk::Range { mut state, registered } = DESK.get(thread) else { return Flow::Continue };
    let Some(tick) = crate::vostok::technical_dead_man::desk_tick(ctx) else { return Flow::Continue };
    let Some(place) = range_desk::Place::new(tick.place) else { return Flow::Continue };
    let played = state.step(place, tick.value);
    DESK.set(thread, Desk::Range { state, registered });
    let at = [Text("range desk: place "), Dec(u32::from(tick.place)), Text(" at "), Dec(tick.now), Text(" ms: ")];
    match played {
        Played::Started { dropped: false } | Played::Received => {}
        Played::Started { dropped: true } => log::line_of(&[&at, &[Text("a build began before the one coming ended (dropped)")]]),
        Played::Chosen(index, build) => {
            showcase::answered(thread, tick.player.as_ref(), tick.place, Some((index, build)));
            log::line_of(&[&at, &[Text("chose build "), Dec(u32::from(index.get()))]]);
        }
        Played::Refused => {
            showcase::answered(thread, tick.player.as_ref(), tick.place, None);
            log::line_of(&[&at, &[Text("the server refused its build (its log says why)")]]);
        }
        Played::Fault(fault) => log::line_of(&[&at, &[Text("a value the server never sends: "), Text(match fault {
            range_desk::Fault::DataWithoutNew => "bits with no build coming",
            range_desk::Fault::Undecodable => "bits that are no build",
            range_desk::Fault::AlreadyListed(_) => "a new build listed already",
            range_desk::Fault::Full => "a build past the 32",
            range_desk::Fault::NoSuchBuild(_) => "a build not listed chosen",
        })]]),
        Played::Listed(index, build) => {
            showcase::answered(thread, tick.player.as_ref(), tick.place, Some((index, build)));
            let Some(player) = tick.player else {
                log::line_of(&[&at, &[Text("build listed, NOT cooked: the place has no player")]]);
                return Flow::Continue;
            };
            listed(thread, &player, index, false, &at);
        }
    }
    Flow::Continue
}

/// Build `index`, listed (or named by a world before its load): its copy cooked from `player` and,
/// if it is the next one this game registers, its gun's clips registered.
fn listed(thread: &Thread, player: &crate::vostok::world::Player<'_>, index: DeskBuild, before_load: bool,
          at: &[log::Piece<'_>]) {
    let Desk::Range { state, registered } = DESK.get(thread) else { return };
    let register = index.get() == registered;
    match crate::weapon_pickup::desk_listed(player, thread, index, register, before_load) {
        Ok(ids) => {
            if register {
                DESK.set(thread, Desk::Range { state, registered: registered + 1 });
            }
            log::line_of(&[at, &[Text("build "), Dec(u32::from(index.get())), Text(" listed and cooked"),
                              Text(if ids.is_some() { ", its clips registered: " } else { "" }), Dec(ids.unwrap_or(0))]]);
        }
        // That game then differs (the clips' ids, the copy): a resync's world brings it.
        Err(why) => log::line_of(&[at, &[Text("build "), Dec(u32::from(index.get())), Text(" NOT made ready: "),
                                                 Text(why)]]),
    }
}

/// A listed build whose clips its listing could not register (its cook not made within the wait):
/// registered once a copy of it is made, the next in the list's order first. The registry's order
/// is then the other games' unless a late joiner's kits were registered in between (accepted).
fn catch_up(thread: &Thread, player: &crate::vostok::world::Player<'_>) {
    let Desk::Range { state, registered } = DESK.get(thread) else { return };
    let Some(index) = DeskBuild::new(registered).filter(|index| index.get() < state.count()) else { return };
    match crate::weapon_pickup::desk_register_made(player, thread, index) {
        None => {}
        Some(Ok(ids)) => {
            DESK.set(thread, Desk::Range { state, registered: registered + 1 });
            log::line(&[Text("range desk: build "), Dec(u32::from(index.get())), Text(" registered late: "), Dec(ids),
                        Text(" clips")]);
        }
        Some(Err(why)) => log::refusal(thread, &[Text("range desk: build "), Dec(u32::from(index.get())),
                                                 Text(" NOT registered: "), Text(why)]),
    }
}

/// base_player::tick's entry (`freeze.player_tick`): a living player of a range match has slot 7
/// made its chosen build.
pub fn on_player_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Desk::Range { state, .. } = DESK.get(thread) else { return Flow::Continue };
    let Some(player) = crate::vostok::arms_race::ticked(ctx) else { return Flow::Continue };
    catch_up(thread, &player);
    if !player.alive() {
        return Flow::Continue;
    }
    if let Some((index, _)) = range_desk::Place::new(player.place()).and_then(|place| state.chosen(place)) {
        crate::weapon_pickup::desk_arm(&player, thread, index);
    }
    Flow::Continue
}

/// base_player::initialize at a spawn (`arms_race.spawn_gun`): a place with a chosen build respawns
/// holding it.
pub fn on_spawn_gun(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Desk::Range { state, .. } = DESK.get(thread) else { return Flow::Continue };
    let Some(player) = crate::vostok::arms_race::spawning(ctx) else { return Flow::Continue };
    if let Some((index, _)) = range_desk::Place::new(player.place()).and_then(|place| state.chosen(place)) {
        crate::weapon_pickup::desk_spawn(&player, thread, index);
    }
    Flow::Continue
}

/// A world about to be loaded (0xE8, patch 87's sites, before `weapon_pickup::before_world_load`):
/// its desk state is this game's from now on, and every listed build this game has not registered
/// is cooked and registered in the list's order, so the world's clip ids are this game's and the
/// picks' readers find their copies made. False: the world must wait (a cook not made in time).
pub fn before_world_load(load: &WorldLoad<'_>, frame: &Frame<'_>, rules: &srp_validate::world::Rules<'_>) -> bool {
    let thread = load.thread();
    let Desk::Range { registered, .. } = DESK.get(thread) else { return true };
    let srp_validate::world::ModeRule::Range(range) = rules.mode_rule() else { return true };
    let state = *range.desk();
    DESK.set(thread, Desk::Range { state, registered });
    let client = load.network_client();
    // Any of the world's players: the copies are cooked from a profile copy of his (every profile
    // takes a build alike).
    let Some(donor) = frame.states().find_map(|(slot, _)| client.player(u32::from(slot.index()))) else { return true };
    for (index, _) in state.builds().filter(|(index, _)| index.get() >= registered) {
        listed(thread, &donor, index, true, &[Text("range desk: a world to load: ")]);
        let Desk::Range { registered: now, .. } = DESK.get(thread) else { return true };
        if now <= index.get() {
            return false;
        }
    }
    true
}

// ---- the desk in the map, its prompt and Use (shooting-range-desk.md, 2.10) --------------------

/// The desk as the range's project gives it (its root key `srp_range_desk`, the edit list
/// `range-desk-1.json`): the box a player aims at, as a pose of the gun prompt's kind.
#[derive(Clone, Copy)]
struct Place {
    project: crate::vostok::project::ProjectId,
    pose: crate::vostok::pickup::GunPose,
    display: Option<[Build; 2]>,
}

/// The two prop weapons in the project's `srp_range_desk.display`. A project without
/// decorations still offers the desk, including older range projects.
fn display_of(root: &crate::vostok::config::ConfigTable<'_>) -> Option<[Build; 2]> {
    let desk = root.required(c"srp_range_desk").ok()?.table().ok()?;
    let list = desk.required(c"display").ok()?.entries().ok()?;
    if list.len() != 2 {
        return None;
    }
    let mut builds = list.iter().map(|value| {
        let row = value.ok()?.table().ok()?;
        let item = |name| range_desk::Item::new(u16::try_from(row.required(name).ok()?.integer().ok()?).ok()?);
        Some(Build { gun: item(c"gun")?, round: item(c"round")?, scope: None, muzzle: None, grip: None,
                     second_sight: None, parts: range_desk::Parts(0) })
    });
    Some([builds.next()??, builds.next()??])
}

static PLACE: GameCell<Option<Place>> = GameCell::new(None);

/// `srp_range_desk { position = [x, y, z]; half_sizes = [x, y, z]; rotation_y = a }`: the box's
/// centre, its half sizes along its own axes and its turn about the up axis (the engine's: +z turns
/// to (-sin a, 0, cos a)). None for a project without the key; Err for one that has it unreadable.
fn place_of(table: &crate::vostok::config::ConfigTable<'_>) -> Result<Option<crate::vostok::pickup::GunPose>, &'static str> {
    let Ok(Some(desk)) = table.get(c"srp_range_desk") else { return Ok(None) };
    let desk = desk.table().map_err(|_| "srp_range_desk is no table")?;
    let vector = |name| desk.required(name).and_then(|value| value.vector()).map_err(|_| "a vector of srp_range_desk is missing");
    let (centre, half) = (vector(c"position")?, vector(c"half_sizes")?);
    let turn = desk.required(c"rotation_y").and_then(|value| value.number()).map_err(|_| "srp_range_desk has no rotation_y")?;
    if half.iter().any(|h| !(*h > 0.0 && *h < 4.0)) {
        return Err("srp_range_desk's half sizes are not between 0 and 4 m");
    }
    let (Some(sin), Some(cos)) = (crate::vostok::trig::sin(turn), crate::vostok::trig::cos(turn)) else {
        return Err("srp_range_desk's rotation_y is not a turn the game's sine takes");
    };
    let transform = [cos, 0.0, sin, 0.0, 0.0, 1.0, 0.0, 0.0, -sin, 0.0, cos, 0.0, centre[0], centre[1], centre[2], 1.0];
    let model = crate::vostok::pickup::GunBox { lo: [-half[0], -half[1], -half[2]], hi: half };
    crate::vostok::pickup::GunPose::at(transform, model).map(Some).ok_or("srp_range_desk is not finite")
}

/// A project inserted (`project.insert`): the range's desk, when its project has one.
pub fn on_project_insert(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Ok(project) = crate::vostok::project::ProjectView::at_insert(ctx) else { return Flow::Continue };
    let Ok(root) = project.root().and_then(|root| Ok(root.table()?)) else { return Flow::Continue };
    match place_of(&root) {
        Ok(None) => {}
        Ok(Some(pose)) => {
            showcase::clear(thread);
            PLACE.set(thread, Some(Place { project: project.id(), pose, display: display_of(&root) }));
        }
        Err(why) => log::refusal(thread, &[Text("range desk: the map's desk is not read: "), Text(why)]),
    }
    Flow::Continue
}

/// A project removed (`project.removed`): its desk goes with it.
pub fn on_project_removed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let (Some(place), Some(removed)) = (PLACE.get(thread), crate::vostok::project::ProjectId::removed(ctx))
        && place.project == removed {
        showcase::clear(thread);
        PLACE.set(thread, None);
    }
    Flow::Continue
}

/// The place of the local player when he, alive in a range match, aims at the desk (artefact_carry's
/// prompt, after the gun's): "Change weapon (E)".
pub fn aims(thread: &Thread, viewer: Option<&crate::vostok::world::Player<'_>>) -> Option<u8> {
    let (Some(viewer), Some(place)) = (viewer, PLACE.get(thread)) else { return None };
    (running(thread) && showcase::offered(thread) && viewer.alive() && crate::weapon_pickup::aims_at(viewer, &place.pose)).then(|| viewer.place())
}

/// Use's press at the desk: down while the desk is the prompt's opens the menus; the press stays
/// the desk's (Use cleared) until Use is let go, so nothing else takes it. The menus' close makes
/// it the desk's too, so that Use held as they close (the key that closed them) opens nothing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Press {
    Up,
    Desk,
    Other,
}

static PRESS: GameCell<Press> = GameCell::new(Press::Up);
/// The local player's place while the prompt is the desk's.
static AIMED: GameCell<Option<u8>> = GameCell::new(None);

/// The hud's update (artefact_carry's `on_hud`): what the prompt shows, for the input's end.
pub fn aimed(thread: &Thread, at_desk: Option<u8>) {
    AIMED.set(thread, at_desk);
}

/// The desk's menus closed (`range_desk_menu`): Use is the desk's until it is let go.
pub fn menu_closed(thread: &Thread) {
    showcase::closed(thread);
    PRESS.set(thread, Press::Desk);
}

/// The build `place` has chosen, if any: what the desk's menus open on.
fn in_hand(thread: &Thread, place: u8) -> Option<Build> {
    let Desk::Range { state, .. } = DESK.get(thread) else { return None };
    range_desk::Place::new(place).and_then(|place| state.chosen(place)).map(|(_, build)| build)
}

/// The input builder's end (artefact_carry's `on_input_end`, after the gun's pickup).
pub fn on_input_end(handler: &mut crate::vostok::InputHandler<'_>, thread: &Thread) {
    let actions = handler.actions().bits();
    let down = actions & weapon_pickup::USE != 0;
    let next = match (PRESS.get(thread), down, AIMED.get(thread)) {
        (_, false, _) => Press::Up,
        (Press::Up, true, Some(place)) => {
            crate::range_desk_menu::asked(thread, place, in_hand(thread, place));
            Press::Desk
        }
        (Press::Up, true, None) => Press::Other,
        (held, true, _) => held,
    };
    PRESS.set(thread, next);
    if next == Press::Desk {
        handler.set_actions(crate::vostok::ActionMask::from_bits(actions & !weapon_pickup::USE));
    }
}

// ---- the request: the sandbox's Go at the desk (shooting-range-desk.md, 2.4 and 2.9) ----------

/// `srp_desk_pick(gun, scope, muzzle, grip, second sight, side, parts mask, round)`'s eight whole
/// numbers as a build (0 none for a module; the side 0 left, 1 right; the parts mask patch 418's):
/// the structural rule of `range_desk::Build`. What fits is the server's check.
pub fn requested(arguments: [Option<u32>; 8]) -> Option<Build> {
    let [gun, scope, muzzle, grip, second, side, parts, round] = arguments;
    let dict = |n: Option<u32>| u16::try_from(n?).ok();
    let mut bytes = [0u8; Build::BYTES];
    for (at, n) in [gun, scope, muzzle, grip, second].into_iter().enumerate() {
        bytes[2 * at..2 * at + 2].copy_from_slice(&dict(n)?.to_le_bytes());
    }
    bytes[10] = u8::try_from(side?).ok()?;
    bytes[11..15].copy_from_slice(&parts?.to_le_bytes());
    bytes[15..17].copy_from_slice(&dict(round)?.to_le_bytes());
    Build::decode(&bytes)
}

/// The match's end (`game_world.deactivate`): the registry is emptied with the game world, so is
/// what this game registered of the desk.
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Desk::Range { .. } = DESK.get(ctx.thread()) {
        showcase::clear(ctx.thread());
        AIMED.set(ctx.thread(), None);
        PRESS.set(ctx.thread(), Press::Up);
        DESK.set(ctx.thread(), Desk::Range { state: State::EMPTY, registered: 0 });
    }
    Flow::Continue
}
