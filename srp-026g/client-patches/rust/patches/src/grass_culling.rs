//! Patch 307: grass_world's patches tree is walked only as far as its
//! caller keeps patches (vostok::grass_tree has the walk and why it gives
//! the game's patches in the game's order). Rendering only.
//!
//! process_culling asks the tree for the camera's frustum, out to its far
//! plane, and then drops every patch whose box center is past 100 m (the
//! detail setting's distance); the shadow pass asks it for each sun
//! cascade's frustum, sorts what is also in the camera's frustum by the
//! distance to the viewer, and grass_patch::render draws only a patch whose
//! box center is within its draw distance (25 m). Both walks visit the
//! nodes and test the objects out to the frusta's ends, and the callers
//! then touch each far patch (16 KiB apart) only to drop it.
//!
//! Here the site right before each query arms the walk with the caller's
//! point and distance; the tree's query (our copy of its vtable) then
//! leaves out a node or object whose box is farther than that distance and
//! [`MARGIN`]. What the callers keep is the same, in the same order:
//! - process_culling filters before it sorts, so its list is the same list;
//! - the shadow pass sorts what it got (std::sort, not stable) and then
//!   leaves the far ones to grass_patch::render, which draws nothing for
//!   them. A sort of fewer patches orders them as the full sort does when no
//!   two have the same key: when any two the walk gave do, the query is the
//!   game's own.
//!
//! The check (SKHID_GRASS_CHECK=1): every armed query is answered by the
//! game, the walk's answer compared with it, a log line each 2000 queries.

#![forbid(unsafe_code)]

use crate::vostok::flamethrower::{self, CharredSnapshot};
use crate::vostok::grass_tree::{self, Box6, CullingQuery, End, Prune, ShadowQuery};
use crate::vostok::log::{Piece::*, line};
use crate::vostok::memory_profile::environment;
use crate::vostok::models_tree::{OctTree, TreeCuboid, TreeResults};
use crate::vostok::{Context, Flow, GameCell, NoExit, OrigTreeCuboidObjects, Thread, grass_culling_tree_vtable_handle};

/// How much farther than its caller's distance the walk still goes. A
/// patch's collision box is around its origin, the patch's own box center
/// moved by -0.25 to -0.15 m on each axis (init_collision 0x1CC150..
/// 0x1CC229), and an object's box is inside its node's (loose_oct_tree::insert
/// 0x39A50): 2 m is well past both and their roundings.
const MARGIN: f32 = 2.0;

/// The patches the shadow pass's keys are compared among at most; with more
/// the query is the game's (walked a second time). Normal's 25 m and High's
/// 37.5 m give far fewer (the replay's shadow queries about 120 kept at
/// Normal); 4 KiB of the render thread's stack.
const KEYED: usize = 1024;

/// What the next query of the tree is for.
#[derive(Clone, Copy)]
enum Armed {
    Idle,
    /// process_culling's: its patches kept within `kept_squared` of its eye.
    Culling { query: CullingQuery, kept_squared: f32 },
    /// The shadow pass's.
    Shadow(ShadowQuery),
}

static ARMED: GameCell<Armed> = GameCell::new(Armed::Idle);

/// The check, read at the first query.
#[derive(Clone, Copy)]
enum Check {
    Unread,
    Off,
    On(Tally),
}

static CHECK: GameCell<Check> = GameCell::new(Check::Unread);

/// The check's sums since its last line.
#[derive(Clone, Copy, Default)]
struct Tally {
    queries: u32,
    shadow: u32,
    game: u32,
    walk: u32,
    kept: u32,
    differ: u32,
    ties: u32,
    /// The farthest an object's box center was from its patch's, mm.
    jitter: u32,
}

const TALLIED: u32 = 2000;

/// The point a walk measures from and how far it goes.
struct Reach {
    point: [f32; 3],
    squared: f64,
}

impl Reach {
    /// None for a distance the walk cannot stop at (process_culling's +inf
    /// at Maximum).
    fn new(point: [f32; 3], distance: f32) -> Option<Reach> {
        let reach = f64::from(distance) + f64::from(MARGIN);
        (distance.is_finite() && distance >= 0.0 && point.iter().all(|k| k.is_finite()))
            .then_some(Reach { point, squared: reach * reach })
    }
}

impl Reach {
    /// True when all of `bounds` is within the reach: a walk inside it
    /// leaves nothing out (Maximum's shadow distance, 10^6 m).
    fn covers(&self, bounds: &Box6) -> bool {
        let squared: f64 = (0..3)
            .map(|k| {
                let p = f64::from(self.point[k]);
                let far = (p - f64::from(bounds[k])).abs().max((f64::from(bounds[k + 3]) - p).abs());
                far * far
            })
            .sum();
        squared <= self.squared
    }
}

impl Prune for Reach {
    fn beyond(&self, tested: &Box6) -> bool {
        let squared: f64 = (0..3)
            .map(|k| {
                let p = f64::from(self.point[k]);
                let gap = (f64::from(tested[k]) - p).max(p - f64::from(tested[k + 3])).max(0.0);
                gap * gap
            })
            .sum();
        squared > self.squared
    }
}

/// Composes optional distance pruning with leaf-only `CharredGround` grass burn-away (Patch 421).
struct CharredReach {
    reach: Option<Reach>,
    charred: CharredSnapshot,
}

impl Prune for CharredReach {
    fn beyond(&self, tested: &Box6) -> bool {
        self.reach.as_ref().is_some_and(|r| r.beyond(tested))
    }

    fn charred(&self, tested: &Box6) -> bool {
        self.charred.contains_box(tested)
    }
}

/// The square root of a squared distance (no_std has none), from above:
/// Newton's steps from a start past it come down to it and not below; the
/// walk's margin is far past what is left. NaN or below 0: NaN.
fn root(squared: f32) -> f32 {
    if squared.is_nan() || squared < 0.0 || squared.is_infinite() {
        return if squared.is_infinite() { squared } else { f32::NAN };
    }
    let squared = f64::from(squared);
    let mut x = squared.max(1.0);
    for _ in 0..64 {
        let next = 0.5 * (x + squared / x);
        if next >= x {
            break;
        }
        x = next;
    }
    x as f32
}

/// The caller's own test of a patch (process_culling 0x160558..0x1605CA,
/// grass_patch::render 0x1CCBB1..0x1CCC2C): the squared distance from its
/// point to the box center, (dz^2 + dy^2) + dx^2, not over the limit.
fn kept(point: [f32; 3], aabb: &Box6, limit_squared: f32) -> bool {
    let d = |k: usize| point[k] - (aabb[k] + aabb[k + 3]) * 0.5;
    let squared = (d(2) * d(2) + d(1) * d(1)) + d(0) * d(0);
    // the game's `ja`: a NaN is kept
    squared.partial_cmp(&limit_squared) != Some(core::cmp::Ordering::Greater)
}

/// The shadow pass's sort key (0x1608A5): the squared distance from the
/// viewer to the patch's origin, (dz^2 + dy^2) + dx^2.
fn shadow_key(viewer: [f32; 3], origin: [f32; 3]) -> f32 {
    let d = |k: usize| origin[k] - viewer[k];
    (d(2) * d(2) + d(1) * d(1)) + d(0) * d(0)
}

/// What a query does, from what armed it and the tree's root box: the
/// game's walk when nothing armed it for this frustum, or when the reach
/// cannot leave anything out (it covers the whole tree, as Maximum's does),
/// where our walk would cost the same and the shadow pass's key check more.
enum Plan {
    Game,
    Culling { reach: Reach, eye: [f32; 3], kept_squared: f32 },
    Shadow { reach: Reach, query: ShadowQuery },
}

fn plan(armed: Armed, cuboid: u32, tree: Option<Box6>) -> Plan {
    let prunes = |reach: &Reach| tree.is_some_and(|bounds| !reach.covers(&bounds));
    match armed {
        Armed::Culling { query, kept_squared } if query.cuboid == cuboid => {
            match Reach::new(query.eye, root(kept_squared)).filter(prunes) {
                Some(reach) => Plan::Culling { reach, eye: query.eye, kept_squared },
                None => Plan::Game,
            }
        }
        Armed::Shadow(query) if query.cuboid == cuboid => {
            match Reach::new(query.viewer, query.draw_distance).filter(prunes) {
                Some(reach) => Plan::Shadow { reach, query },
                None => Plan::Game,
            }
        }
        _ => Plan::Game,
    }
}

/// `grass_world.tree_made` (the grass cook's resource thread): the new
/// tree gets our methods.
pub fn on_tree_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if !grass_tree::adopt(ctx, grass_culling_tree_vtable_handle()) {
        line(&[Text("grass_culling: a grass tree whose methods are not loose_oct_tree's: left as it is")]);
    }
    Flow::Continue
}

/// `grass_culling.query`: process_culling's next query.
pub fn on_culling_query(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let armed = match CullingQuery::at(ctx) {
        Some(query) => Armed::Culling { query, kept_squared: grass_tree::culling_kept_squared(ctx.thread()) },
        None => Armed::Idle,
    };
    ARMED.set(ctx.thread(), armed);
    Flow::Continue
}

/// `grass_shadow.query`: the shadow pass's next query.
pub fn on_shadow_query(ctx: &mut Context<'_>) -> Flow<NoExit> {
    ARMED.set(ctx.thread(), ShadowQuery::at(ctx).map_or(Armed::Idle, Armed::Shadow));
    Flow::Continue
}

/// True when two of the patches pushed since `from` have the same shadow
/// key (or one has none, or there are more than [`KEYED`]).
fn keys_tie(results: &TreeResults<'_>, from: End, viewer: [f32; 3]) -> bool {
    let count = grass_tree::count_since(results, from);
    if count > KEYED {
        return true;
    }
    let mut keys = [0.0f32; KEYED];
    for (index, key) in keys.iter_mut().enumerate().take(count) {
        match grass_tree::given(results, from, index).and_then(|given| given.patch) {
            Some((_, origin)) => *key = shadow_key(viewer, origin),
            None => return true,
        }
    }
    let keys = &mut keys[..count];
    if keys.iter().any(|key| key.is_nan()) {
        return true;
    }
    keys.sort_unstable_by(|a, b| a.total_cmp(b));
    keys.windows(2).any(|pair| pair[0] == pair[1])
}

/// `grass_tree.cuboid_objects`: process_culling's and the shadow pass's
/// frusta (and anything unarmed: the game's walk).
pub fn on_cuboid_objects(orig: &OrigTreeCuboidObjects, tree: &mut OctTree<'_>, mask: u32, cuboid: &TreeCuboid<'_>,
                         results: &mut TreeResults<'_>) -> bool {
    let thread = tree.thread();
    let armed = ARMED.get(thread);
    ARMED.set(thread, Armed::Idle);
    let plan = plan(armed, grass_tree::cuboid_address(cuboid), grass_tree::root_box(tree));
    if let Check::On(tally) = check(thread) {
        return checked(orig, tree, mask, cuboid, results, plan, tally);
    }
    let before = grass_tree::end(results);
    if !flamethrower::has_charred() {
        return match plan {
            Plan::Game => orig.call(tree, mask, cuboid, results),
            Plan::Culling { reach, .. } => grass_tree::walk(tree, mask, cuboid, results, &reach),
            Plan::Shadow { reach, query } => {
                let kept = grass_tree::walk(tree, mask, cuboid, results, &reach);
                if kept && keys_tie(results, before, query.viewer) {
                    grass_tree::truncate(results, before);
                    orig.call(tree, mask, cuboid, results)
                } else {
                    kept
                }
            }
        };
    }
    let charred = flamethrower::charred_snapshot(thread);
    match plan {
        Plan::Game if charred.is_empty() => orig.call(tree, mask, cuboid, results),
        Plan::Game => {
            let filter = CharredReach { reach: None, charred };
            grass_tree::walk(tree, mask, cuboid, results, &filter)
        }
        Plan::Culling { reach, .. } => {
            let filter = CharredReach { reach: Some(reach), charred };
            grass_tree::walk(tree, mask, cuboid, results, &filter)
        }
        Plan::Shadow { reach, query } => {
            let filter = CharredReach { reach: Some(reach), charred };
            let found = grass_tree::walk(tree, mask, cuboid, results, &filter);
            if !keys_tie(results, before, query.viewer) {
                return found;
            }
            if charred.is_empty() {
                grass_tree::truncate(results, before);
                orig.call(tree, mask, cuboid, results)
            } else {
                found
            }
        }
    }
}

fn check(thread: &Thread) -> Check {
    if let Check::Unread = CHECK.get(thread) {
        let mut value = [0; 4];
        let on = environment(thread, b"SKHID_GRASS_CHECK\0", &mut value) == Some(b"1");
        CHECK.set(thread, if on { Check::On(Tally::default()) } else { Check::Off });
        if on {
            line(&[Text("grass_culling: the check is on")]);
        }
    }
    CHECK.get(thread)
}

/// The patches the walk gave that its caller keeps, at most this many.
const COMPARED: usize = 1024;

/// The check's query: the walk's answer read and taken back, then the
/// game's, and the two compared by what the caller keeps of them.
fn checked(orig: &OrigTreeCuboidObjects, tree: &mut OctTree<'_>, mask: u32, cuboid: &TreeCuboid<'_>,
           results: &mut TreeResults<'_>, plan: Plan, tally: Tally) -> bool {
    let thread = tree.thread();
    let (reach, point, limit_squared, shadow) = match plan {
        Plan::Game => return orig.call(tree, mask, cuboid, results),
        Plan::Culling { reach, eye, kept_squared } => (reach, eye, kept_squared, None),
        Plan::Shadow { reach, query } => (reach, query.viewer, query.draw_distance * query.draw_distance, Some(query)),
    };
    let before = grass_tree::end(results);
    grass_tree::walk(tree, mask, cuboid, results, &reach);
    let walked = grass_tree::count_since(results, before);
    let tie = shadow.is_some_and(|query| keys_tie(results, before, query.viewer));
    let mut walk_kept = [0u32; COMPARED];
    let mut kept_count = 0;
    let mut differ = 0;
    for index in 0..walked {
        let Some(given) = grass_tree::given(results, before, index) else { break };
        if given.patch.is_some_and(|(aabb, _)| kept(point, &aabb, limit_squared)) {
            match walk_kept.get_mut(kept_count) {
                Some(slot) => *slot = given.object,
                None => differ += 1,
            }
            kept_count += 1;
        }
    }
    grass_tree::truncate(results, before);
    let found = orig.call(tree, mask, cuboid, results);
    let game = grass_tree::count_since(results, before);
    let (mut matched, mut jitter) = (0usize, 0.0f32);
    for index in 0..game {
        let Some(given) = grass_tree::given(results, before, index) else { break };
        let Some((aabb, _)) = given.patch else { continue };
        for k in 0..3 {
            let object = (given.object_box[k] + given.object_box[k + 3]) * 0.5;
            jitter = jitter.max((object - (aabb[k] + aabb[k + 3]) * 0.5).abs());
        }
        if kept(point, &aabb, limit_squared) {
            if walk_kept.get(matched).copied() != Some(given.object) || matched >= kept_count {
                differ += 1;
            }
            matched += 1;
        }
    }
    if matched != kept_count {
        differ += 1;
    }
    let tally = Tally {
        queries: tally.queries + 1,
        shadow: tally.shadow + u32::from(shadow.is_some()),
        game: tally.game + game as u32,
        walk: tally.walk + walked as u32,
        kept: tally.kept + matched as u32,
        differ: tally.differ + differ,
        ties: tally.ties + u32::from(tie),
        jitter: tally.jitter.max((jitter * 1000.0) as u32),
    };
    let tally = if tally.queries == TALLIED || differ != 0 {
        line(&[Text("grass_culling: check: "), Dec(tally.queries), Text(" queries ("), Dec(tally.shadow),
               Text(" shadow), the game gave "), Dec(tally.game), Text(", the walk "), Dec(tally.walk),
               Text(", kept "), Dec(tally.kept), Text(", differing "), Dec(tally.differ), Text(", ties "),
               Dec(tally.ties), Text(", farthest object center from its patch's (mm) "), Dec(tally.jitter)]);
        Tally::default()
    } else {
        tally
    };
    CHECK.set(thread, Check::On(tally));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_past_the_reach_is_beyond() {
        let reach = Reach::new([0.0, 0.0, 0.0], 10.0).unwrap();
        assert!(reach.beyond(&[12.5, -1.0, -1.0, 20.0, 1.0, 1.0]));
        assert!(!reach.beyond(&[11.5, -1.0, -1.0, 20.0, 1.0, 1.0]));
        assert!(!reach.beyond(&[-5.0, -5.0, -5.0, 5.0, 5.0, 5.0]));
    }

    #[test]
    fn the_root_is_from_above() {
        for squared in [0.0f32, 0.25, 1.0, 625.0, 10000.0, 22500.0, 1.0e7] {
            let r = root(squared);
            assert!(f64::from(r) * f64::from(r) >= f64::from(squared) * (1.0 - 1e-6));
            assert!(f64::from(r) <= f64::from(squared).max(1.0));
        }
        assert_eq!(root(10000.0), 100.0);
    }

    #[test]
    fn maximum_detail_walks_everything() {
        assert!(Reach::new([0.0; 3], f32::INFINITY).is_none());
    }

    #[test]
    fn kept_is_the_callers_test() {
        let aabb = [92.0, 0.0, -8.0, 108.0, 2.0, 8.0];
        assert!(kept([0.0, 1.0, 0.0], &aabb, 10000.0));
        assert!(!kept([-0.5, 1.0, 0.0], &aabb, 10000.0));
    }

    const TREE: Option<Box6> = Some([-2048.0, -2048.0, -2048.0, 2048.0, 2048.0, 2048.0]);

    #[test]
    fn an_unarmed_or_other_query_is_the_games() {
        assert!(matches!(plan(Armed::Idle, 5, TREE), Plan::Game));
        let query = CullingQuery { cuboid: 4, eye: [0.0; 3] };
        assert!(matches!(plan(Armed::Culling { query, kept_squared: 100.0 }, 5, TREE), Plan::Game));
        assert!(matches!(plan(Armed::Culling { query, kept_squared: 100.0 }, 4, TREE), Plan::Culling { .. }));
        assert!(matches!(plan(Armed::Culling { query, kept_squared: f32::INFINITY }, 4, TREE), Plan::Game));
        assert!(matches!(plan(Armed::Culling { query, kept_squared: 100.0 }, 4, None), Plan::Game));
    }

    #[test]
    fn a_reach_over_the_whole_tree_is_the_games_walk() {
        let shadow = |draw_distance| Armed::Shadow(ShadowQuery { cuboid: 4, viewer: [10.0, 2.0, -30.0], draw_distance });
        assert!(matches!(plan(shadow(25.0), 4, TREE), Plan::Shadow { .. }));
        assert!(matches!(plan(shadow(37.5), 4, TREE), Plan::Shadow { .. }));
        // Maximum's shadow distance, finite but past any map
        assert!(matches!(plan(shadow(1_000_000.0), 4, TREE), Plan::Game));
        // a small tree within High's reach
        assert!(matches!(plan(shadow(37.5), 4, Some([0.0, 0.0, -40.0, 16.0, 8.0, -24.0])), Plan::Game));
        let reach = Reach::new([0.0; 3], 10.0).unwrap();
        assert!(reach.covers(&[-6.0, -6.0, -6.0, 6.0, 6.0, 6.0]));
        assert!(!reach.covers(&[-7.0, -7.0, -7.0, 7.0, 7.0, 7.0]));
    }
}
