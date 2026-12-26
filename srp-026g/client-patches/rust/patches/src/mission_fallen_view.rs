//! Patch 640: what a player of a mission sees from the moment of falling until up again or reborn
//! (docs/notes/client_patch.md). While he lies, gets up or is dead, the camera is over his body and his head is drawn
//! with it; where it is, is the crate's (`fallen_view::Watch`). The mouse turns it (of one who lies freely, of one who
//! is dead by a drag, as on any death screen, for the cursor picks the kits there); what it turns goes into no input of
//! the match, and no other key is touched. The kits of a death screen are shown only when a
//! rebirth by the clock is what comes next. All of it is for the picture alone. In any other match this patch does
//! nothing.
#![forbid(unsafe_code)]

use ::fallen_view::{Body, Fallen, Level, Mouse, View, Watch};
use mission_rule::{PLACES, Place, Stance, State, Tables};
use ragdoll::math::Vec3;

use crate::mission_rule::with_rule;
use crate::mission_scene::takes_camera;
use crate::ragdoll::{LEVEL_GROUP, LEVEL_MASK};
use crate::this_match::ThisMatch;
use crate::vostok::camera;
use crate::vostok::clock::RealTime;
use crate::vostok::match_input::{player_list_shown, text_input_open};
use crate::vostok::raw_mouse::MatchView;
use crate::vostok::world::{GameWorld, PhysicsWorld, Player, PlayerId, Playback};
use crate::vostok::{Context, Flow, Lock, MissionFallenViewOnProfilesExit, NoExit, Thread};

/// The local player of a mission as the last tick has him.
#[derive(Clone, Copy)]
struct Own {
    player: PlayerId,
    /// While he lies, gets up or is dead.
    down: Option<Down>,
}

#[derive(Clone, Copy)]
struct Down {
    /// Where his head is; none of one who is dead, whose game camera is at it.
    head: Option<Vec3>,
    feet: Vec3,
    /// Where the nearest mate who stands is.
    mate: Option<Vec3>,
    /// Whether the mouse's turn is the camera's now.
    steered: bool,
}

#[derive(Clone, Copy)]
struct Seen {
    own: Option<Own>,
    watch: ThisMatch<(RealTime, Watch)>,
    /// Whether his head is drawn, while the camera is ours.
    head: Option<bool>,
}

static SEEN: Lock<Seen> = Lock::new(Seen { own: None, watch: ThisMatch::NONE, head: None });

fn vector([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

fn player<'t>(world: &GameWorld<'t>, place: Place) -> Option<Player<'t>> {
    world.player(srp_validate::Place::new(place.get())?)
}

/// Dead after a life, as against one who has had none yet.
fn dead(player: &Player<'_>) -> bool {
    !player.alive() && player.spawned() != 0
}

fn local_place(world: &GameWorld<'_>) -> Option<Place> {
    world.network_client()?.local_place().and_then(Place::new)
}

/// The nearest mate to `from` who stands: a player, not a body of the mission.
fn nearest_mate(world: &GameWorld<'_>, rule: &State, tables: &Tables, own: Place, from: Vec3) -> Option<Vec3> {
    (0..PLACES)
        .filter_map(Place::new)
        .filter(|&place| place != own && !tables.bodies().contains(place) && !rule.lies(place))
        .filter_map(|place| player(world, place).filter(|mate| mate.inserted() && mate.alive()))
        .map(|mate| vector(mate.feet()))
        .min_by(|one, other| (*one - from).length_squared().total_cmp(&(*other - from).length_squared()))
}

/// Whether the mouse may turn the camera: not while the main menu, the chat or the Tab list is open, and, of one who
/// lies, not while the hud has its cursor for anything else. A death screen has the cursor all along: there only a drag
/// turns.
fn steered(thread: &Thread, dead: bool) -> bool {
    let shown = MatchView::now(thread, false);
    !shown.menu && !text_input_open(thread) && !player_list_shown(thread) && (dead || !shown.hud)
}

/// The local player of the mission that runs, while the picture is his.
fn own(thread: &Thread, world: &GameWorld<'_>) -> Option<Own> {
    if world.playback() != Playback::Match || takes_camera(thread) {
        return None;
    }
    let place = local_place(world)?;
    let his = player(world, place)?;
    with_rule(thread, |rule, tables| {
        let dead = dead(&his);
        let held = rule.lies(place) || matches!(rule.stance(place), Stance::Rising { .. });
        let down = (dead || (held && his.alive())).then(|| {
            let feet = vector(his.feet());
            let head = (!dead).then(|| vector(his.view().eye));
            let mate = nearest_mate(world, rule, tables, place, head.unwrap_or(feet));
            Down { head, feet, mate, steered: steered(thread, dead) }
        });
        Own { player: his.id(), down }
    })
}

/// Every frame after the simulation's move: whether the local player is down, and where.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let own = own(thread, &world);
    SEEN.with(thread, |seen| {
        seen.own = own;
        if own.is_none() {
            *seen = Seen { own: None, watch: ThisMatch::NONE, head: None };
        }
    });
    Flow::Continue
}

/// The level as the camera feels it: what a body of the ragdolls lies on (patch 76).
struct Walls<'t>(Option<PhysicsWorld<'t>>);

impl Level for Walls<'_> {
    fn first_hit(&mut self, from: Vec3, to: Vec3) -> Option<f32> {
        let world = self.0.as_ref()?;
        let way = to - from;
        let length = way.length();
        let direction = way.direction()?;
        let hit = world.ray_test(
            [from.x, from.y, from.z],
            [direction.x, direction.y, direction.z],
            length,
            LEVEL_GROUP,
            LEVEL_MASK,
        )?;
        Some(((vector(hit.point) - from).dot(direction) / length).clamp(0.0, 1.0))
    }
}

/// The view just written for the camera's player: ours in its place while he is down, and on the way out and back.
pub fn on_viewed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(own) = SEEN.with(thread, |seen| seen.own) else { return Flow::Continue };
    let Some((viewer, game)) = camera::viewer(ctx).zip(camera::written_view(ctx)) else { return Flow::Continue };
    if viewer.id() != own.player {
        return Flow::Continue;
    }
    let mut walls = Walls(viewer.physics_world());
    let game = View::from_matrix(&game);
    // taken every frame he is down, so that what turned under a menu is not made up for after it
    let turned = own.down.and_then(|down| camera::take_turn(ctx).filter(|_| down.steered));
    let mouse = turned.map_or(Mouse::default(), |(right, up)| Mouse { right, up });
    let fallen = own.down.map(|down| Fallen {
        body: Body { head: down.head.unwrap_or(game.eye), feet: down.feet },
        mate: down.mate,
        mouse,
    });
    let now = RealTime::now(thread);
    let shown = SEEN.with(thread, |seen| {
        let (began, mut watch) = seen.watch.of(thread).unwrap_or((now, Watch::NEW));
        let shown = watch.step(now.since(began), game, fallen, &mut walls);
        seen.watch = ThisMatch::now(thread, (began, watch));
        seen.head = shown.map(|shown| shown.head);
        shown
    });
    if let Some(shown) = shown {
        camera::write_view(ctx, shown.view.matrix());
    }
    Flow::Continue
}

/// The game has a player's head drawn or not: his own by the camera's distance, while the camera is ours.
pub fn on_head(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let shown = SEEN.with(thread, |seen| seen.own.zip(seen.head));
    let Some((own, shown)) = shown else { return Flow::Continue };
    if camera::head_owner(ctx).is_some_and(|player| player.id() == own.player) {
        camera::set_head_shown(ctx, shown);
    }
    Flow::Continue
}

/// Whether the kits that are about to be shown would be of no use: the local player of a mission is dead, and no
/// rebirth by the clock comes next.
fn no_rebirth(thread: &Thread, world: &GameWorld<'_>) -> Option<bool> {
    let place = local_place(world)?;
    if !dead(&player(world, place)?) {
        return Some(false);
    }
    with_rule(thread, |rule, tables| {
        !rule.rebirth_next(tables, place, |mate| {
            player(world, mate).is_some_and(|mate| mate.inserted() && mate.alive())
        })
    })
}

/// The hud is about to show the kits, or to hide them.
pub fn on_profiles(ctx: &mut Context<'_>) -> Flow<MissionFallenViewOnProfilesExit> {
    let ctx = &*ctx;
    let skip = camera::shows_kits(ctx)
        && GameWorld::at_profiles_shown(ctx).and_then(|world| no_rebirth(ctx.thread(), &world)) == Some(true);
    if skip { Flow::Exit(MissionFallenViewOnProfilesExit::Skip) } else { Flow::Continue }
}
