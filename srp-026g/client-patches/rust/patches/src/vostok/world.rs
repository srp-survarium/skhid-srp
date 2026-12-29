//! The match's world as the ragdoll reads it (patch 76): the game world, the
//! network client and its places, a place's player (its state, transform,
//! model's skeleton, inventory, hit model), the physics world's ray. Every
//! field is fields_026g.tsv's, every function engine_026g.tsv's; this is
//! only what their values mean.
//!
//! Each handle borrows the hook's [`Thread`] (a patch cannot keep one past
//! the hook); what a patch keeps between hooks is an id ([`PlayerId`],
//! [`SkeletonId`], [`BodyId`]): a game address as a value, never read
//! through.

use core::marker::PhantomData;
use core::sync::atomic::{AtomicU32, Ordering};

use super::context::Context;
use ::ragdoll::math::Pose;
use weapon_modules::DictId;

use super::geometry::{Aabb, WorldPoint};
use super::shape::Shape;
use super::step::GroundMaterial;
use super::hook::Thread;
use super::types::Place;
use super::options::MapId;
use super::ui::{Movie, movie_of};
use crate::raw;

pub mod map_points;

/// Reads a field's place (raw's accessor gives it).
///
/// # Safety
/// `at` is the field's place in a live object.
pub(in crate::vostok) unsafe fn read<T: Copy>(at: *mut T) -> T {
    unsafe { at.read_volatile() }
}

/// `N` f32 from a field on.
///
/// # Safety
/// As `read`, for the whole run.
pub(in crate::vostok) unsafe fn floats<const N: usize>(at: *mut f32) -> [f32; N] {
    unsafe { at.cast::<[f32; N]>().read_unaligned() }
}

/// Writes `N` f32 from a field on.
///
/// # Safety
/// As `floats`, and the run is the caller's to write now.
pub(in crate::vostok) unsafe fn write_floats<const N: usize>(at: *mut f32, value: [f32; N]) {
    unsafe { at.cast::<[f32; N]>().write_unaligned(value) }
}

/// The game world, at `game_world.after_move`.
pub struct GameWorld<'t> {
    pub(in crate::vostok) this: raw::GameWorld,
    thread: &'t Thread,
}

impl<'t> GameWorld<'t> {
    /// A player's game world, on the hook's thread.
    pub(in crate::vostok) fn of(this: raw::GameWorld, thread: &'t Thread) -> GameWorld<'t> {
        GameWorld { this, thread }
    }

    /// The world the site's code is ticking.
    pub fn at_after_move(ctx: &'t Context<'_>) -> Option<GameWorld<'t>> {
        // SAFETY: the context is this site's: the game world it ticks, alive
        // on the game's thread.
        let this = unsafe { raw::site::game_world_after_move::world(ctx) }?;
        Some(GameWorld { this, thread: ctx.thread() })
    }

    /// The world whose match is over (`game_world.finish`, before it unloads).
    pub fn at_finish(ctx: &'t Context<'_>) -> Option<GameWorld<'t>> {
        // SAFETY: the context is this site's: on_finish_match's game world, alive
        // until its end, on the game's thread.
        let this = unsafe { raw::site::game_world_finish::world(ctx) }?;
        Some(GameWorld { this, thread: ctx.thread() })
    }

    /// The world being left (`game_world.deactivate`, before it is).
    pub fn at_deactivate(ctx: &'t Context<'_>) -> Option<GameWorld<'t>> {
        // SAFETY: the context is this site's: on_deactivate's game world, alive
        // until its end, on the game's thread.
        let this = unsafe { raw::site::game_world_deactivate::world(ctx) }?;
        Some(GameWorld { this, thread: ctx.thread() })
    }

    /// The hud's world at `hud.profiles_shown` (show_profiles_selector).
    pub fn at_profiles_shown(ctx: &'t Context<'_>) -> Option<GameWorld<'t>> {
        // SAFETY: the context is this site's: the ui in EDI and its world (+18h), alive while the call runs.
        let this = unsafe { raw::site::hud_profiles_shown::ui(ctx)?.world() }?;
        Some(GameWorld { this, thread: ctx.thread() })
    }

    /// Its game's network client.
    pub fn network_client(&self) -> Option<NetworkClient<'t>> {
        // SAFETY: the world, its game and the game's client, alive for the hook.
        let this = unsafe { self.this.game()?.network_client() }?;
        Some(NetworkClient { this, thread: self.thread })
    }

    /// The physics world its players are in (the ragdolls' level, patch 76):
    /// the first place's player's; none without one.
    pub fn physics_world(&self) -> Option<PhysicsWorld<'t>> {
        let client = self.network_client()?;
        (0..client.places()).find_map(|place| client.player(place)?.physics_world())
    }

    /// The world of the player at `minimap.enemy_spotted` (update_minimap_players' spotted test).
    pub fn at_minimap_enemy(ctx: &'t Context<'_>) -> Option<GameWorld<'t>> {
        // SAFETY: the context is this site's: a place's player in the world and alive, which
        // keeps its game world (+F474h), on the game's thread.
        let this = unsafe { raw::site::minimap_enemy_spotted::player(ctx)?.game_world() }?;
        Some(GameWorld { this, thread: ctx.thread() })
    }

    /// The world of the player at `player_names.enemy_spotted` (render_name's spotted test).
    pub fn at_name_enemy(ctx: &'t Context<'_>) -> Option<GameWorld<'t>> {
        // SAFETY: as at_minimap_enemy: render_name's player, in the world.
        let this = unsafe { raw::site::player_names_enemy_spotted::player(ctx)?.game_world() }?;
        Some(GameWorld { this, thread: ctx.thread() })
    }

    /// The place in the match of the player at `player_names.enemy_spotted`.
    pub fn place_at_name_enemy(ctx: &Context<'_>) -> Option<Place> {
        // SAFETY: as at_minimap_enemy: render_name's player, live, whose place is read once.
        let place = unsafe { read(raw::site::player_names_enemy_spotted::player(ctx)?.place()) };
        Place::new(u32::from(place))
    }

    /// The hud's world at `player_icons.enemy_ids` (initialize_match).
    pub fn at_enemy_ids(ctx: &'t Context<'_>) -> Option<GameWorld<'t>> {
        // SAFETY: initialize_match's ui in ESI and its world (+18h), alive while it runs.
        let this = unsafe { raw::site::player_icons_enemy_ids::ui(ctx)?.world() }?;
        Some(GameWorld { this, thread: ctx.thread() })
    }

    /// What its game plays (a world with no client: a match).
    pub fn playback(&self) -> Playback {
        self.network_client().map_or(Playback::Match, |client| client.playback())
    }

    /// The replay player movie (replay_player.swf) of this world's hud, when
    /// its game plays a replay (its network client's class) and the hud has
    /// the movie. A live match has none.
    pub fn replay_player(&self) -> Option<Movie<'t>> {
        if self.playback() != Playback::Replay {
            return None;
        }
        // SAFETY: the world and the hud inside it, alive for the hook, on its
        // thread; the holder is the hud's own.
        unsafe { movie_of(self.this.ui().replay_movie()) }
    }

    /// The newest time of the world that no input can change any more: the
    /// core's newest time played less its event horizon (what
    /// process_world_events seals by, 0x1FB672..0x1FB678); none without a match.
    pub fn sealed_time(&self) -> Option<u32> {
        // SAFETY: the world, its match and the core inside it, alive for the hook; plain words.
        unsafe {
            let core = self.this.pvp_match()?.core();
            Some(read(core.maximum_time()).saturating_sub(read(core.event_horizon())))
        }
    }

    /// The newest simulation time the core has played (its maximum_time: a rollback plays again
    /// up to it, never back past it); none without a match.
    pub fn newest_time(&self) -> Option<super::types::GameTime> {
        // SAFETY: the world, its match and the core inside it, alive for the hook; a plain word.
        unsafe { Some(super::types::GameTime(read(self.this.pvp_match()?.core().maximum_time()))) }
    }

    /// `emitter` played once as a hud sound of this world: its voice, which stops when let go; none when no voice
    /// is free.
    pub fn play_hud_sound(&self, emitter: &super::sound::Emitter) -> Option<super::sound::Voice> {
        super::sound::play_once(self.this, self.thread, emitter)
    }

    /// Who plays at `place`, alive or dead; nobody at one that is out of the match.
    pub fn player(&self, place: srp_validate::Place) -> Option<Player<'t>> {
        // SAFETY: the world, its match and the core inside it, alive for the hook.
        let core = unsafe { self.this.pvp_match()?.core() };
        Some(Player { this: super::freeze::player_at(core, place)?, thread: self.thread })
    }

    /// The places in the match now (the core's, core_active_player 0x2D0AD4);
    /// none without a match.
    pub fn places_in_match(&self) -> Option<Places> {
        // SAFETY: the world, its match and the core inside it, alive for the hook.
        unsafe { Some(Places(read(self.this.pvp_match()?.core().active_places()))) }
    }
}

/// The roster places in the match, a bit each (a place that left has none
/// until it comes back).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Places(pub u32);

impl Places {
    /// As many as a match has (core_world's loops: `cmp bl,14h` 0x2D21CC).
    pub const COUNT: usize = 20;

    /// Each place of the match in turn: whether it is in.
    pub fn each(self) -> [bool; Places::COUNT] {
        core::array::from_fn(|place| self.0 >> place & 1 != 0)
    }

    /// How many places are in.
    pub fn count(self) -> usize {
        self.0.count_ones() as usize
    }
}

/// What the game plays, from its network client's class (its vtable), read at each ask: there is
/// no flag of ours to set. A live match's client (and a live spectator's) is the network_client;
/// a `.sur` replay's the replay_network_client, which no live match has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback {
    /// A match played or spectated live.
    Match,
    /// A `.sur` replay.
    Replay,
}

/// The network client: the match's places and the local player.
pub struct NetworkClient<'t> {
    pub(in crate::vostok) this: raw::NetworkClient,
    pub(in crate::vostok) thread: &'t Thread,
}

/// What a network client plays, by its class (vtable +0): every field past
/// it but the vtable's own calls is a live client's (a replay's client is
/// 0x5AB18 bytes; the live one's options holder is at +1F1C48h).
pub(in crate::vostok) fn playback_of(client: raw::NetworkClient) -> Playback {
    // SAFETY: a client alive for the hook; its vtable is its first word.
    match unsafe { read(client.vtable()) } {
        raw::image::REPLAY_CLIENT_VTABLE => Playback::Replay,
        _ => Playback::Match,
    }
}

impl<'t> NetworkClient<'t> {
    /// The client a site's typed register holds, on its hook's thread.
    pub(in crate::vostok) fn of(this: raw::NetworkClient, thread: &'t Thread) -> NetworkClient<'t> {
        NetworkClient { this, thread }
    }

    /// What it plays: its class (vtable +0), the one field both kinds of client share.
    pub fn playback(&self) -> Playback {
        playback_of(self.this)
    }

    /// The match's places' count (0 without match options).
    pub fn places(&self) -> u32 {
        // SAFETY: the client, alive for the hook; match_options is its own.
        unsafe { raw::engine_match_options(Some(self.this)).map_or(0, |options| u32::from(read(options.places()))) }
    }

    /// The match it plays ([`MatchId`]), when it has match options.
    pub fn match_id(&self) -> Option<MatchId> {
        // SAFETY: the client, alive for the hook; match_options is its own.
        unsafe { raw::engine_match_options(Some(self.this)).map(|options| MatchId(read(options.seed()))) }
    }

    /// The team word of each place of the match (0 or 1 a team; its
    /// options' record, the one a player's profile is), None past its count.
    pub(in crate::vostok) fn place_teams(&self) -> [Option<u32>; super::types::Place::COUNT] {
        let mut teams = [None; super::types::Place::COUNT];
        // SAFETY: the client, alive for the hook; match_options is its own
        // (a live or a replay client's, its vtable's), its places as long as
        // the client; a place below the count (at most the 20 of the array)
        // is one of them.
        unsafe {
            if let Some(options) = raw::engine_match_options(Some(self.this)) {
                let places = usize::from(read(options.places())).min(teams.len());
                for (place, team) in teams.iter_mut().enumerate().take(places) {
                    *team = Some(read(options.first_place().at(place).team()));
                }
            }
        }
        teams
    }

    /// Whether the places are of one team.
    pub fn are_mates(&self, one: super::types::Place, other: super::types::Place) -> bool {
        let teams = self.place_teams();
        teams[one.index()].is_some() && teams[one.index()] == teams[other.index()]
    }

    /// The client of a game, on a hook's thread.
    pub(in crate::vostok) fn of_game(game: raw::Game, thread: &'t Thread) -> Option<NetworkClient<'t>> {
        // SAFETY: the game's network client, alive as long as the game.
        let this = unsafe { game.network_client() }?;
        Some(NetworkClient { this, thread })
    }

    /// The name of a place's record (64 bytes with its zero; the match
    /// options' own), zeros past the match's places.
    pub(in crate::vostok) fn place_name(&self, place: super::types::Place) -> [u8; 64] {
        let mut name = [0; 64];
        // SAFETY: the client's options and their places live as long as the
        // client, on the hook's thread; a place below the count is one of
        // them, its name 64 bytes.
        unsafe {
            if let Some(options) = raw::engine_match_options(Some(self.this))
                && place.index() < usize::from(read(options.places()))
            {
                let at = options.first_place().at(place.index()).name();
                core::ptr::copy_nonoverlapping(at, name.as_mut_ptr(), name.len());
            }
        }
        name
    }

    /// The local player, if the match has one.
    pub fn local_player(&self) -> Option<Player<'t>> {
        // SAFETY: the client's local player, alive for the hook.
        let this = unsafe { self.this.local_player() }?;
        Some(Player { this, thread: self.thread })
    }

    /// The local player's place, if it has a player.
    pub fn local_place(&self) -> Option<u8> {
        // SAFETY: the client's local player, alive for the hook.
        unsafe { Some(read(self.this.local_player()?.place())) }
    }

    /// The place the static info marked the local player's (its profile's
    /// is_local, set at 0x27BE5F), if any: the options' own bytes, read
    /// without the local player's object.
    pub fn local_profile(&self) -> Option<u8> {
        // SAFETY: the client's options (its own virtual, a live and a replay
        // client alike) and their places live as long as the client, on the
        // hook's thread; a place below the count (at most the 20 of the
        // array) is one of them.
        unsafe {
            let options = raw::engine_match_options(Some(self.this))?;
            let places = read(options.places()).min(20);
            (0..places).find(|&p| read(options.first_place().at(usize::from(p)).is_local()) != 0)
        }
    }

    /// The place's current player. get_active_player adds a reference; it is
    /// given back at once (the place holds its own), as the game does when
    /// the last one goes (0x0E0210).
    pub fn player(&self, place: u32) -> Option<Player<'t>> {
        let mut out = None;
        // SAFETY: the client's own get_active_player (it writes the player, a
        // reference added, through `out`).
        unsafe { raw::engine_active_player(Some(self.this), &mut out, place) };
        let player = out?;
        // SAFETY: a player, its reference count a u32 the game changes with
        // locked instructions.
        unsafe {
            let count = player.references();
            if AtomicU32::from_ptr(count).fetch_sub(1, Ordering::AcqRel) == 1 {
                raw::engine_release_object(Some(player), count);
                return None;
            }
        }
        Some(Player { this: player, thread: self.thread })
    }
}

/// What a player holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Nothing,
    /// A battery ([`held_battery`]): no gun drops from a carrier's hands.
    Battery,
    /// A weapon or another item.
    Item,
}

/// The surface id of a model that no skin is combined of: the render surface's constructor gives it (0x159DAB,
/// `[surface+50h] = -1`), and only a combined skin numbers its surfaces after that (lobby_dress::set_views' ids).
const PLAIN_SURFACE: u32 = u32::MAX;

/// The vtables of a battery: the client cook's victory_item
/// (victory_item_cook::create_resource 0x231B50 constructs it, 0x2463E0) and
/// the core cook's victory_item_core (its create 0x2F9FA0 -> 0x2F9F40, the
/// core's constructor 0x3000A0).
const BATTERIES: [u32; 2] = [raw::image::VICTORY_ITEM_VTABLE, raw::image::VICTORY_ITEM_CORE_VTABLE];

/// The inventory slot of the torso piece (the profile's: helmet, mask, torso).
const TORSO_SLOT: usize = 2;
/// The inventory slot of the back piece.
const BACK_SLOT: usize = 3;

/// The battery `player` holds (+128h), none when it holds anything else or
/// nothing: the one test of "holds a battery".
///
/// # Safety
/// `player` is alive, on this thread.
pub(in crate::vostok) unsafe fn held_battery(player: raw::Player) -> Option<raw::VictoryItemCore> {
    unsafe { battery_item(player.held_item()?) }
}

/// The registry id of a match's first battery: the gather cook's are registered after the places' guns (six a place,
/// twenty places; set_game_world_core 0x313F50).
pub(in crate::vostok) const FIRST_BATTERY: usize = 120;

/// `item` as a battery, none when it is anything else.
///
/// # Safety
/// `item` is a live item, on this thread.
pub(in crate::vostok) unsafe fn battery_item(item: raw::Item) -> Option<raw::VictoryItemCore> {
    unsafe { BATTERIES.contains(&read(item.vtable())).then(|| item.battery()) }
}

/// A player as a value kept between hooks: its address, compared, never
/// read through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerId(u32);

impl PlayerId {
    /// Its address, for the log.
    pub fn address(self) -> u32 {
        self.0
    }
}

#[cfg(test)]
impl PlayerId {
    /// A made-up player's, for a patch's host tests.
    pub fn for_test(address: u32) -> PlayerId {
        PlayerId(address)
    }
}

/// An inventory item (or an active object, a weapon) as a value kept between
/// hooks: its address, compared, never read through. Made only from its
/// handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemId(u32);

impl ItemId {
    pub(in crate::vostok) fn of(item: raw::Item) -> ItemId {
        ItemId(item.address())
    }

    /// An object an engine field names by its address (an animation
    /// tree's): compared, never read through.
    pub(in crate::vostok) fn named(address: u32) -> ItemId {
        ItemId(address)
    }

    /// Its address, for the log.
    pub fn address(self) -> u32 {
        self.0
    }
}

/// Which match: its options' seed (+577B0h, the 0xE4's match id: the
/// server's own a match, logged by the client as `Match id`). A world
/// core's address (`WorldKey`) can be the next match's too; this cannot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchId(u32);

impl MatchId {
    /// Its value, for the log.
    pub fn get(self) -> u32 {
        self.0
    }
}

impl<'t> GameWorld<'t> {
    /// The match this world is of.
    pub fn match_id(&self) -> Option<MatchId> {
        self.network_client()?.match_id()
    }
}

impl Player<'_> {
    /// The match this player is of.
    pub fn match_id(&self) -> Option<MatchId> {
        // SAFETY: the live player's world, game and network client.
        let client = unsafe { self.this.game_world()?.game()?.network_client() }?;
        NetworkClient::of(client, self.thread).match_id()
    }
}

/// A match's world core as a value kept between hooks: which match a
/// record is of. Made only from its handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldKey(u32);

impl WorldKey {
    pub(in crate::vostok) fn of(core: raw::CoreWorld) -> WorldKey {
        WorldKey(core.address())
    }
}

/// A model's skeleton, kept between hooks (a cache's key).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkeletonId(u32);

/// A body in the physics world (a hit model's), kept between hooks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyId(pub(in crate::vostok) u32);

/// A player of the match.
#[derive(Clone, Copy)]
pub struct Player<'t> {
    pub(in crate::vostok) this: raw::Player,
    pub(in crate::vostok) thread: &'t Thread,
}

impl<'t> Player<'t> {
    pub fn eye_transform(&self) -> [f32; 16] {
        // SAFETY: the live player's complete computed eye matrix.
        unsafe { floats(self.this.eye()) }
    }

    pub fn inventory(&self) -> Option<super::inventory::Inventory<'t>> {
        super::inventory::Inventory::of_player(self.this, self.thread)
    }
    pub fn core_skeleton(&self) -> Option<Skeleton<'t>> {
        // SAFETY: the live core player retains its simulation skeleton.
        Some(Skeleton { this: unsafe { self.this.core_skeleton() }?, thread: PhantomData })
    }

    /// The player a site's typed register holds (raw's `site`), on its hook's thread.
    pub(in crate::vostok) fn of(ctx: &'t Context<'_>, this: Option<raw::Player>) -> Option<Player<'t>> {
        this.map(|this| Player { this, thread: ctx.thread() })
    }

    /// The hook's thread it borrows.
    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    pub fn id(&self) -> PlayerId {
        PlayerId(self.this.address())
    }

    /// Its current kit's srp modifier `kind` (patch 229: what the kit's items carry).
    pub fn srp_modifier(&self, kind: crate::srp_modifiers::SrpModifier) -> f32 {
        super::srp_modifiers::of(self.thread, self.this, kind)
    }

    /// The player's place in the match roster.
    pub fn place(&self) -> u8 {
        // SAFETY: the live base player's place byte.
        unsafe { read(self.this.place()) }
    }

    /// Where its feet are (the simulated transform's translation).
    pub fn feet(&self) -> [f32; 3] {
        // SAFETY: the live player's three floats.
        unsafe { floats(self.this.feet()) }
    }

    /// The player's scalar look pitch (`player+0x48C`, positive up at 60 deg/unit, negative down at 67.5 deg/unit).
    pub fn look_pitch(&self) -> f32 {
        // SAFETY: the live base player's look_pitch float.
        unsafe { read(self.this.look_pitch()) }
    }

    /// In the match's world (m_has_been_inserted).
    pub fn inserted(&self) -> bool {
        // SAFETY: the player is alive for the hook.
        unsafe { read(self.this.inserted()) != 0 }
    }

    /// Alive (m_is_alive): a rollback or a loaded world sets it again.
    pub fn alive(&self) -> bool {
        // SAFETY: as inserted.
        unsafe { read(self.this.alive()) != 0 }
    }

    /// The life's spawn time (m_inserted_time_in_ms): one death a life.
    pub fn spawned(&self) -> u32 {
        // SAFETY: as inserted.
        unsafe { read(self.this.spawned()) }
    }

    /// Its model was not seen the last frame (+0F4E2h, mt_draw's cull).
    pub fn not_seen(&self) -> bool {
        // SAFETY: as inserted; a byte of the player.
        unsafe { read(self.this.not_seen()) != 0 }
    }

    /// Its head, and what it wears there and on its back, is drawn: what set_head_visibility 0x1F37A0 last had of it.
    /// Not of the player out of whose eyes the picture is drawn.
    pub fn head_shown(&self) -> bool {
        // SAFETY: as inserted; a byte of the player.
        unsafe { read(self.this.head_shown()) != 0 }
    }

    /// It has an item to switch to (+12Ch not 0, as mt_draw's cull reads it).
    pub fn switching(&self) -> bool {
        // SAFETY: as inserted; only whether the pointer is 0 is read.
        unsafe { self.this.pending_item() }.is_some()
    }

    /// What it holds (+128h: mt_draw draws it at the "Weapon" bone).
    pub fn held(&self) -> Held {
        // SAFETY: as inserted; the held item is alive as long.
        unsafe {
            if held_battery(self.this).is_some() {
                Held::Battery
            } else if self.this.held_item().is_some() {
                Held::Item
            } else {
                Held::Nothing
            }
        }
    }

    /// The scene renderer and the model's render instance, what
    /// update_skeleton takes (mt_draw 0x2477E2..0x24780A).
    pub(in crate::vostok) fn renderer(&self) -> Option<(raw::SceneRenderer, raw::RenderModelInstance)> {
        // SAFETY: the player's model and game world, the world's game, its
        // renderer, the renderer's scene renderer: alive for the hook.
        unsafe {
            let model = self.this.model()?;
            let scene = self.this.game_world()?.game()?.renderer()?.scene_renderer()?;
            Some((scene, model.render_instance()))
        }
    }

    /// Its body is drawn in every view, or only in those that its own eyes' hidden parts are in: it keeps its
    /// shadow (player::set_head_visibility 0x1F37A0 gives 2 for hidden, 3 for drawn).
    pub fn draws_body(&self, drawn: bool) {
        // SAFETY: the player's model and game world, the world's game, its renderer, the renderer's scene
        // renderer: alive for the hook.
        unsafe {
            let Some(model) = self.this.model() else { return };
            let scene = self.this.game_world().and_then(|world| world.game()?.renderer()?.scene_renderer());
            let Some(renderer) = scene else { return };
            super::lobby_dress::set_views(renderer, model, if drawn { 3 } else { 2 });
        }
    }

    /// The case it has in both hands (the client's battery, the one thing of a mission that is carried so) is drawn
    /// in every view, or only in its shadow's, as [`Player::draws_body`] has the body. Its model keeps its views from
    /// hands to hands. False when it holds none.
    pub fn draws_case(&self, drawn: bool) -> bool {
        // SAFETY: the live player; its held object, a victory_item by its vtable, with its held model; the player's
        // game world, the world's game, its renderer, the renderer's scene renderer: alive for the hook. A command to
        // the render thread, which finds the model's surfaces of that id itself.
        unsafe {
            let Some(item) = self.this.held_item() else { return false };
            if read(item.vtable()) != raw::image::VICTORY_ITEM_VTABLE { return false; }
            let Some(model) = item.battery().held_model() else { return false };
            let scene = self.this.game_world().and_then(|world| world.game()?.renderer()?.scene_renderer());
            let Some(renderer) = scene else { return false };
            let reference = model.render_instance();
            let views = if drawn { 3 } else { 2 };
            raw::engine_set_model_visible(Some(renderer), Some(reference), PLAIN_SURFACE, views);
            true
        }
    }

    /// The simulated transform, a row-vector 4x4 (rows i, j, k, place).
    pub fn transform(&self) -> [f32; 16] {
        // SAFETY: the player is alive for the hook; 16 f32 from its field on.
        unsafe { floats(self.this.transform()) }
    }

    /// The camera's transform's address (what update_camera gives the view
    /// in the first person): compared with what the site was given.
    pub(in crate::vostok) fn eye_address(&self) -> u32 {
        // SAFETY: an address only.
        unsafe { self.this.eye() as usize as u32 }
    }

    /// Where the camera on it is; `None` while the camera is on another player.
    pub fn camera_eye(&self) -> Option<[f32; 3]> {
        // SAFETY: as inserted; its input handler's view, 16 f32.
        let view: [f32; 16] = unsafe { floats(self.this.camera_handler()?.view()) };
        Some([view[12], view[13], view[14]])
    }

    /// Where the eyes of this game's own player are, for a man who looks at him: the camera's
    /// place while it is on him, else a standing man's height above where he stands.
    pub fn watcher_eye(&self) -> Option<[f32; 3]> {
        // SAFETY: the player's world and game, its client's local player: alive for the hook.
        let this = unsafe { self.this.game_world()?.game()?.network_client()?.local_player() }?;
        let watcher = Player { this, thread: self.thread };
        watcher.camera_eye().or_else(|| {
            let at = watcher.transform();
            Some([at[12], at[13] + 1.6, at[14]])
        })
    }

    /// The physics world (the level's ray).
    pub fn physics_world(&self) -> Option<PhysicsWorld<'t>> {
        // SAFETY: as inserted.
        let this = unsafe { self.this.physics_world() }?;
        Some(PhysicsWorld { this, thread: self.thread })
    }

    /// Its model's skeleton.
    pub fn skeleton(&self) -> Option<Skeleton<'t>> {
        // SAFETY: the player's model, the model's skeleton: alive for the hook.
        let this = unsafe { self.this.model()?.skeleton() }?;
        Some(Skeleton { this, thread: PhantomData })
    }

    /// Its hit model's body in the physics world (what a bullet's ray names).
    pub fn hit_body(&self) -> Option<BodyId> {
        // SAFETY: the player's hit model, its body: alive for the hook.
        unsafe { self.this.hit_model()?.body() }.map(|body| BodyId(body.address()))
    }

    /// The dictionary id of the torso piece in its inventory, which is what it is drawn wearing; none without one.
    pub fn torso(&self) -> Option<DictId> {
        self.worn(TORSO_SLOT)
    }

    /// The same of the back piece, a pack as a rule.
    pub fn back_piece(&self) -> Option<DictId> {
        self.worn(BACK_SLOT)
    }

    /// Simulation clock (`survarium::player::time` at `+0x324`, ms) — deterministic for lockstep hitboxes.
    pub fn sim_time(&self) -> u32 {
        // SAFETY: alive player in the hook.
        unsafe { read(self.this.time()) }
    }

    /// True while the player's melee action bit is pressed (`survarium::player::actions` at `+0x330`).
    pub fn melee_down(&self) -> bool {
        use super::input::ActionMask;
        // SAFETY: alive player in the hook.
        let actions = ActionMask::from_bits(unsafe { read(self.this.actions()) });
        actions.intersection(ActionMask::MELEE) == ActionMask::MELEE
    }

    fn worn(&self, slot: usize) -> Option<DictId> {
        // SAFETY: the player's inventory and its slots' run, alive for the hook; the slot's item and its entry.
        unsafe {
            let inventory = self.this.inventory()?;
            let first = inventory.slots();
            if inventory.slots_end().index_from(first)? <= slot {
                return None;
            }
            DictId::new(read(first.at(slot).item()?.entry()?.dict_id()))
        }
    }

    /// What each inventory slot's item weighs, kg (a piece's weight times a
    /// stack's count, as inventory::update_weight sums it; None for an empty
    /// slot), the slots in the game's order (profile slots 0..6 helmet, mask,
    /// torso, back, legs, gloves, boots, then the weapons and the rest), to
    /// `f`; nothing without an inventory.
    pub fn slot_weights(&self, mut f: impl FnMut(usize, Option<f32>)) {
        // SAFETY: the player's inventory, alive for the hook; its slots' run.
        let Some((first, slots)) = (unsafe {
            self.this.inventory().map(|inventory| (inventory.slots(), inventory.slots_end()))
        }) else {
            return;
        };
        for slot in 0..slots.index_from(first).unwrap_or(0) {
            // SAFETY: a slot of the run (below its end).
            f(slot, unsafe { item_weight(first.at(slot)) });
        }
    }
}

impl Player<'_> {
    /// The dictionary's id of the item in an inventory slot (0 the helmet, 1 the mask); none for an empty one.
    pub fn item_in_slot(&self, slot: usize) -> Option<DictId> {
        // SAFETY: the player's inventory, alive for the hook; a slot below its run's end, its item and the item's
        // entry in the dictionary.
        unsafe {
            let inventory = self.this.inventory()?;
            let (first, end) = (inventory.slots(), inventory.slots_end());
            if slot >= end.index_from(first).unwrap_or(0) {
                return None;
            }
            DictId::new(read(first.at(slot).item()?.entry()?.dict_id()))
        }
    }
}

/// The weight of the item a slot holds.
///
/// # Safety
/// `slot` is a live inventory's slot.
unsafe fn item_weight(slot: raw::InventorySlot) -> Option<f32> {
    // SAFETY: the slot's item, its fields, its entry's.
    unsafe {
        let item = slot.item()?;
        let piece = read(item.weight());
        let stack = item.entry().is_some_and(|entry| read(entry.stack()) != 0);
        let count = if stack { f32::from(read(item.count())) } else { 1.0 };
        Some(piece * count)
    }
}

/// A model's skeleton: its bones, object_movement first, each its name and
/// its parent (add_bone 0x3ACDA0's records).
pub struct Skeleton<'t> {
    this: raw::Skeleton,
    thread: PhantomData<&'t Thread>,
}

impl<'t> Skeleton<'t> {
    /// The skeleton a site's frame names, on its hook's thread.
    pub(in crate::vostok) fn at(_ctx: &'t Context<'_>, this: raw::Skeleton) -> Skeleton<'t> {
        Skeleton { this, thread: PhantomData }
    }
}

impl Skeleton<'_> {
    /// The index of its first bone named `name` (object_movement's is 0).
    pub fn bone_index(&self, name: &str) -> Option<u32> {
        (0..self.bone_count()).find(|&index| self.bone_named(index, name))
    }

    pub fn bone_computed(&self, index: u32, layer: u8) -> bool {
        // SAFETY: bounded native skeleton record.
        self.bone(index).is_some_and(|bone| unsafe { read(bone.computed_layers()) & layer != 0 })
    }

    pub fn id(&self) -> SkeletonId {
        SkeletonId(self.this.address())
    }

    /// Its bones' count.
    pub fn bone_count(&self) -> u32 {
        // SAFETY: the skeleton is alive for the hook.
        unsafe { read(self.this.bone_count()) }
    }

    /// The `index`th bone's record (within the count).
    fn bone(&self, index: u32) -> Option<raw::SkeletonBone> {
        // SAFETY: a record of the run (below the count).
        (index < self.bone_count()).then(|| unsafe { self.this.bones().at(index as usize) })
    }

    /// Whether the `index`th bone is named `name` (false past the count or
    /// for a bone with no name).
    pub fn bone_named(&self, index: u32, name: &str) -> bool {
        let Some(bone) = self.bone(index) else { return false };
        // SAFETY: the record's name, a C string: compared up to its 0.
        unsafe {
            let text = bone.name();
            if text.is_null() {
                return false;
            }
            for (n, &b) in name.as_bytes().iter().enumerate() {
                if text.add(n).read_volatile() != b {
                    return false;
                }
            }
            text.add(name.len()).read_volatile() == 0
        }
    }

    /// Whether the `index`th bone has a name at all.
    pub fn bone_has_name(&self, index: u32) -> bool {
        let Some(bone) = self.bone(index) else { return false };
        // SAFETY: the record is the live skeleton's.
        unsafe { !bone.name().is_null() }
    }

    /// The `index`th bone's parent's index (the record it names; the first
    /// record is index 0).
    pub fn bone_parent(&self, index: u32) -> Option<u32> {
        let bone = self.bone(index)?;
        // SAFETY: the record's parent field, the skeleton's run.
        let (parent, first) = unsafe { (bone.parent()?, self.this.bones()) };
        parent.index_from(first).map(|i| i as u32)
    }
}

/// The physics world (the simulation's): read-only queries.
pub struct PhysicsWorld<'t> {
    this: raw::BulletPhysicsWorld,
    thread: &'t Thread,
}

impl<'t> super::Handle<'t> for PhysicsWorld<'t> {
    type Raw = raw::BulletPhysicsWorld;
    unsafe fn from_raw(thread: &'t Thread, native: Option<raw::BulletPhysicsWorld>) -> Option<Self> {
        native.map(|this| PhysicsWorld { this, thread })
    }
}

/// A ray's first hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    pub point: [f32; 3],
    /// Toward the ray's start.
    pub normal: [f32; 3],
}

impl<'t> PhysicsWorld<'t> {
    /// The world as a value (another match's world is another).
    pub fn id(&self) -> super::project::PhysicsId {
        super::project::PhysicsId::of(self.this)
    }

    pub(super) fn raw(&self) -> raw::BulletPhysicsWorld {
        self.this
    }

    /// bullet_physics_world::ray_test from `origin` along the unit
    /// `direction`, `length` long, with the filter `group`/`mask` (an object
    /// is tried when its mask has a bit of the group and its group a bit of
    /// the mask): the first hit. It changes nothing (Bullet's scratch only).
    pub fn ray_test(&self, origin: [f32; 3], direction: [f32; 3], length: f32, group: u32, mask: u32) -> Option<RayHit> {
        let _ = self.thread;
        let mut room = raw::RayResultStorage::zeroed();
        let result = room.handle();
        // SAFETY: the physics world, alive for the hook; the result is ours;
        // the origin and direction float3s are ours.
        unsafe {
            raw::engine_ray_test(Some(self.this), Some(result), origin.as_ptr(), direction.as_ptr(), length, group,
                                 mask, core::ptr::null(), 0);
            result.object()?;
            Some(RayHit { point: floats(result.point()), normal: floats(result.normal()) })
        }
    }

    /// A ray against the level's collision that bullets hit (`SHOT_GROUP`,
    /// `SHOT_MASK`): its first hit on a triangle whose game material is not
    /// one `passed` lets the ray through (a bush's leaves). After such a hit
    /// the ray goes on from `PAST_LEAF` behind it, through at most
    /// `MOST_LEAVES` of them (then nothing is met).
    pub fn shot_ray_test_past(&self, origin: [f32; 3], direction: [f32; 3], length: f32,
                              passed: impl Fn(GroundMaterial) -> bool)
                              -> Option<RayHit> {
        let _ = self.thread;
        let mut gone = 0.0;
        for _ in 0..MOST_LEAVES {
            let rest = length - gone;
            if rest <= 0.0 {
                break;
            }
            let from = [0, 1, 2].map(|i| origin[i] + direction[i] * gone);
            let mut room = raw::RayResultStorage::zeroed();
            let result = room.handle();
            // SAFETY: as ray_test; the object hit is alive in the world. Its
            // triangle's material is read as on_step reads its ground's
            // (0x248B6A) and a bullet its hit's (0x32D837), whose rays meet
            // every object this filter can: the projects' 8/16 and 10/20,
            // a trap's body 808h/10h, a battery 0A18h/418h. Another filter
            // could meet a ghost object, whose vtable has no such slot.
            unsafe {
                raw::engine_ray_test(Some(self.this), Some(result), from.as_ptr(), direction.as_ptr(), rest, SHOT_GROUP,
                                     SHOT_MASK, core::ptr::null(), 0);
                let object = result.object()?;
                let material =
                    raw::engine_triangle_material(Some(object), read(result.part()), u32::from(read(result.part_kind())));
                if !passed(GroundMaterial::of(material)) {
                    return Some(RayHit { point: floats(result.point()), normal: floats(result.normal()) });
                }
                gone += read(result.fraction()) * rest + PAST_LEAF;
            }
        }
        None
    }

    /// Each object of the world (m_collisionObjects, in its order) that is
    /// in its broadphase: its filter group, whether it is static, the box
    /// the broadphase holds for it (the game's frame), its pose and shape
    /// (Bullet's frame). Read only, on the
    /// thread that steps the world, outside its step (camera.viewed is in
    /// mt_draw, after the simulation's move): nothing adds or removes an
    /// object meanwhile.
    pub fn for_each_object(&self, mut visit: impl FnMut(CollisionObject<'t>)) {
        // SAFETY: the physics world and its Bullet world are alive for the
        // hook; m_collisionObjects holds object_count live objects, each
        // proxy (when not 0) theirs, its two float4s written by setAabb.
        unsafe {
            let Some(world) = self.this.collision_world() else { return };
            let Some(first) = world.objects() else { return };
            for i in 0..read(world.object_count()) as usize {
                let Some(object) = first.at(i).object() else { continue };
                let Some(proxy) = object.broadphase() else { continue };
                let ([x0, y0, z0], [x1, y1, z1]): ([f32; 3], [f32; 3]) =
                    (floats(proxy.aabb_min()), floats(proxy.aabb_max()));
                let low = WorldPoint::parse([x0, y0, -z1]);
                let high = WorldPoint::parse([x1, y1, -z0]);
                let Some(aabb) = low.zip(high).and_then(|(low, high)| Aabb::parse(low, high)) else { continue };
                let motion = if read(object.flags()) & STATIC_OBJECT != 0 { Motion::Static } else { Motion::Moving };
                visit(CollisionObject { group: read(proxy.group()), motion, aabb, object, thread: self.thread });
            }
        }
    }
}

/// The level's collision that bullets hit (cgroup 8 / cmask 16), which
/// follows the drawn surfaces (lobby_camera::process_collision 0x2844E4).
const SHOT_GROUP: u32 = 0x10;
const SHOT_MASK: u32 = 0x08;
/// The most leaves [`PhysicsWorld::shot_ray_test_past`] goes through, and
/// how far behind one its ray goes on (m): past the leaf itself, short of
/// a surface the leaf lies on.
const MOST_LEAVES: usize = 16;
const PAST_LEAF: f32 = 0.001;

/// m_collisionFlags' CF_STATIC_OBJECT.
const STATIC_OBJECT: u32 = 1;

/// Whether a collision object can move: Bullet's static flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Static,
    Moving,
}

/// An object of the physics world as its broadphase holds it.
#[derive(Clone, Copy)]
pub struct CollisionObject<'t> {
    /// Its filter group (the bits a filter's mask meets).
    pub group: u16,
    pub motion: Motion,
    /// Its box in the game's frame (Bullet's with z negated).
    pub aabb: Aabb,
    object: raw::BtCollisionObject,
    thread: &'t Thread,
}

impl<'t> CollisionObject<'t> {
    pub(super) fn raw(&self) -> raw::BtCollisionObject {
        self.object
    }

    /// Where its shape is: m_worldTransform, Bullet's frame.
    pub fn pose(&self) -> Pose {
        // SAFETY: the object, alive for the hook (for_each_object's).
        unsafe { super::shape::pose(self.object.transform()) }
    }

    pub fn shape(&self) -> Option<Shape<'t>> {
        // SAFETY: as pose; its shape lives as long.
        unsafe { Some(Shape::of(self.object.shape()?, self.thread)) }
    }
}

impl BodyId {
    /// The body as a value (a shot's key).
    pub fn key(self) -> u32 {
        self.0
    }
}

/// The map the game has loaded, while a match (live or replay) is in its
/// world: its project's name as the data names it (the maps_dict id's game
/// mode config's `map_name`, `level_01/day_2`) and that id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadedMap {
    name: [u8; LoadedMap::MOST],
    len: u8,
    /// The maps_dict id (match_options +577B8h, patch 154's), when the
    /// client has options.
    pub id: Option<MapId>,
}

impl LoadedMap {
    /// The longest name kept; a longer one is cut.
    const MOST: usize = 64;

    /// The name (ASCII as the data has it; "?" for any other byte).
    pub fn name(&self) -> &str {
        core::str::from_utf8(&self.name[..usize::from(self.len)]).unwrap_or("?")
    }

    /// A map of this name and id (tests, and what `loaded_map` builds).
    pub fn new(name: &[u8], id: Option<MapId>) -> LoadedMap {
        let mut out = LoadedMap { name: [0; LoadedMap::MOST], len: 0, id };
        for (slot, &byte) in out.name.iter_mut().zip(name) {
            *slot = if byte.is_ascii_graphic() { byte } else { b'?' };
            out.len += 1;
        }
        out
    }
}

/// The map of the match the engine world's game has in its world, none in
/// the lobby (the world's match 0), before the engine runs or without a name.
pub fn loaded_map(thread: &Thread) -> Option<LoadedMap> {
    // SAFETY: as named_map: the game's embedded world and its match pointer.
    unsafe { raw::image::engine_world().world()?.game()?.world().pvp_match()? };
    named_map(thread)
}

/// The map the game's name of one says: from game_world::load's start the one
/// it loads, later the one in its world; in the lobby still the last match's.
pub fn named_map(_: &Thread) -> Option<LoadedMap> {
    // SAFETY: the image's engine world slot, the engine world, its game, the
    // game's embedded world and its match are live while the game runs (each
    // pointer 0 when absent, as match_core in artefact_skills reads them);
    // the map's name is the game's buffer_string, its text zero-terminated in
    // its 200h bytes; the options are the client's own (match_options,
    // vtable +34h, a live and a replay client alike).
    unsafe {
        let game = raw::image::engine_world().world()?.game()?;
        let name = super::ui::c_string(game.map_name().begin().cast_const(), 0x200)?.to_bytes();
        if name.is_empty() {
            return None;
        }
        // No client, no id: the options' call is through the client's vtable.
        let id = game
            .network_client()
            .and_then(|client| raw::engine_match_options(Some(client)))
            .map(|options| super::options::map_id_of(options));
        Some(LoadedMap::new(name, id))
    }
}

/// Whether an anomaly's damage zone is on: its collision sensor in the
/// physics world (generic_anomaly_core::activate_damage_zone 0x31B9A0 puts
/// it in, deactivate_damage_zone 0x31B9F0 takes it out).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneState {
    Active,
    Off,
}

/// One of the loaded project's damage zones.
#[derive(Clone, Copy)]
pub struct DamageZone<'t> {
    this: raw::DamageZone,
    thread: &'t Thread,
}

impl<'t> DamageZone<'t> {
    pub fn state(&self) -> ZoneState {
        // SAFETY: the zone, alive with its project (the hook's).
        if unsafe { read(self.this.active()) } != 0 { ZoneState::Active } else { ZoneState::Off }
    }

    /// Each of its geometries' shapes where its ghost stands (in the world or
    /// not), Bullet's frame.
    pub fn for_each_shape(&self, visit: impl FnMut(Pose, Shape<'t>)) {
        // SAFETY: the zone's geometries, their ghosts and Bullet objects,
        // made with the project and kept until it is let go.
        unsafe {
            let count = read(self.this.geometry_count()) as usize;
            for_each_geometry_shape(self.this.geometries(), count, self.thread, visit);
        }
    }
}

/// Each of `count` collision geometries' shapes where its ghost stands (in
/// the world or not), Bullet's frame.
///
/// # Safety
/// `first` starts `count` geometry slots of a live object of the loaded
/// project, on the thread that steps the world.
unsafe fn for_each_geometry_shape<'t>(first: Option<raw::CollisionGeometrySlot>, count: usize, thread: &'t Thread,
                                      mut visit: impl FnMut(Pose, Shape<'t>)) {
    let Some(first) = first else { return };
    for i in 0..count {
        // SAFETY: the caller's: a slot of the run, its geometry's ghost and
        // Bullet object, made with the project and kept until it is let go.
        unsafe {
            let Some(object) = first.at(i).geometry().and_then(|g| g.ghost()).and_then(|g| g.object()) else {
                continue;
            };
            if let Some(shape) = object.shape() {
                visit(super::shape::pose(object.transform()), Shape::of(shape, thread));
            }
        }
    }
}

/// The project the engine world's game has loaded, none in the lobby (no
/// match in its world).
///
/// # Safety
/// On the thread that steps the world, outside its step.
unsafe fn loaded_project() -> Option<raw::SimpleGameProject> {
    // SAFETY: as loaded_map: the engine world's game and its world, and the
    // project it holds a reference to.
    unsafe {
        let world = raw::image::engine_world().world()?.game()?.world();
        world.pvp_match()?;
        world.project()
    }
}

/// Each damage zone of the project the engine world's game has loaded, none
/// in the lobby (no match in its world). Read on the thread that steps the
/// world, outside its step (as for_each_object).
pub fn for_each_damage_zone<'t>(thread: &'t Thread, mut visit: impl FnMut(DamageZone<'t>)) {
    // SAFETY: the loaded project and its zones' vector, each zone held.
    unsafe {
        let Some(project) = loaded_project() else { return };
        let (Some(first), Some(end)) = (project.damage_zones(), project.damage_zones_end()) else { return };
        let Some(count) = end.index_from(first) else { return };
        for i in 0..count {
            if let Some(this) = first.at(i).zone() {
                visit(DamageZone { this, thread });
            }
        }
    }
}

/// What one of an anomaly's artefact places holds, as a use sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceState {
    /// No artefact.
    Empty,
    /// An artefact still appearing: its state 1 (artefact_base::on_spawned
    /// 0x313522) while its spawn time runs out (tick 0x313238); no use
    /// takes it yet.
    Appearing,
    /// An artefact a use takes: its state 2 (artefact_container_core::
    /// can_use 0x31C6EC).
    Ready,
}

/// One of the loaded project's anomalies' artefact containers: a place an
/// artefact spawns at and is taken from (an artefact has no body of its
/// own: a use's ray meets the container's shapes).
#[derive(Clone, Copy)]
pub struct ArtefactPlace<'t> {
    this: raw::ArtefactContainerCore,
    thread: &'t Thread,
}

impl<'t> ArtefactPlace<'t> {
    pub fn state(&self) -> PlaceState {
        // SAFETY: the container, alive with its anomaly (the project's); the
        // artefact it holds, a reference of the container's (0x31C94A).
        match unsafe { self.this.artefact().map(|artefact| read(artefact.state())) } {
            Some(1) => PlaceState::Appearing,
            Some(2) => PlaceState::Ready,
            _ => PlaceState::Empty,
        }
    }

    /// The artefact waiting in it to be taken (its state 2): its kind and the place's transform as
    /// the artefacts' clients draw it there (its usable object's get_transform, vtable +44h: 0x2F8440, the first use
    /// geometry's: the stock birth's and the model's, update_client_state 0x25EC1B); none for an
    /// empty place, one still appearing and a kind no artefact vtable names.
    pub fn waiting(&self) -> Option<(artefact_carry::keeper::Kind, [f32; 16])> {
        // SAFETY: the container, alive with its anomaly (the project's); the artefact it holds, a
        // reference of the container's; get_transform writes the 16 f32 of our matrix and reads
        // the container's own geometry, on the thread that steps the world.
        unsafe {
            let artefact = self.this.artefact().filter(|artefact| read(artefact.state()) == 2)?;
            let kind = super::artefact::kind(artefact.item())?;
            let mut transform = [0.0f32; 16];
            raw::engine_usable_transform(Some(self.this.usable()), transform.as_mut_ptr());
            Some((kind, transform))
        }
    }

    /// Each of its use geometries' shapes where its ghost stands, Bullet's frame.
    pub fn for_each_shape(&self, visit: impl FnMut(Pose, Shape<'t>)) {
        // SAFETY: the container's geometries (usable_object::load's array),
        // their ghosts and Bullet objects, made with the project.
        unsafe {
            let count = read(self.this.geometry_count()) as usize;
            for_each_geometry_shape(self.this.geometries(), count, self.thread, visit);
        }
    }
}

/// Each artefact container the loaded project's anomalies have in the world
/// (an anomaly that spawns no artefacts keeps its containers out of it, and
/// no use reaches them), none in the lobby. Read on the thread that steps
/// the world, outside its step (as for_each_object).
pub fn for_each_artefact_place<'t>(thread: &'t Thread, mut visit: impl FnMut(ArtefactPlace<'t>)) {
    // SAFETY: the loaded project, its anomalies' vector (each anomaly held)
    // and each anomaly's containers' vector, made by its load.
    unsafe {
        let Some(project) = loaded_project() else { return };
        let (Some(first), Some(end)) = (project.anomalies(), project.anomalies_end()) else { return };
        for i in 0..end.index_from(first).unwrap_or(0) {
            let Some(anomaly) = first.at(i).anomaly() else { continue };
            let (Some(first), Some(end)) = (anomaly.containers_begin(), anomaly.containers_end()) else { continue };
            for k in 0..end.index_from(first).unwrap_or(0) {
                match first.at(k).container() {
                    Some(this) if read(this.inserted()) != 0 => visit(ArtefactPlace { this, thread }),
                    _ => {}
                }
            }
        }
    }
}

/// Whether the engine world's game shows a match's world: game_world's
/// active byte, which the game's thread writes (base_game_scene::on_activate
/// sets it, game_world::on_deactivate clears it at a match's end). One byte
/// of objects the process keeps for its whole run, so any thread may ask.
pub fn match_shown(_: &Thread) -> bool {
    // SAFETY: the image's engine world slot, the engine world and its game,
    // made once and kept while the game runs; the game world inside it.
    unsafe {
        raw::image::engine_world().world().and_then(|w| w.game()).is_some_and(|game| read(game.world().active()) != 0)
    }
}

impl GameWorld<'_> {
    pub fn trial_follow(&self, slot: usize) {
        let Some(client) = self.network_client() else { return };
        if client.playback() != Playback::Replay || slot >= Places::COUNT {
            return;
        }
        let Some(places) = self.places_in_match() else { return };
        if places.each()[slot] {
            // SAFETY: the live replay owns this world on its tick. Like its
            // select_player, pass an active place to the replay's +7Ch.
            unsafe { raw::engine_trial_follow(Some(client.this), Some(self.this), slot as u32) };
        }
    }
}
