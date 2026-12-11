//! Map knowledge for server-driven player bots (0.26g): spawns and
//! objectives, a walk grid with paths, and line of sight, from the map
//! projects in the game's `resources.db`. The notes are
//! `docs/notes/player_bots_mapdata.md` (how to dump, the file format, the
//! API, timings) and `docs/notes/player_bots.md` §5.
//!
//! - [`MapData`]: one project's objectives and placed collision. Loaded
//!   from `resources.db` ([`MapData::load`], the dump step) or from the
//!   file `mapdata-dump` writes ([`MapData::read`], the match server). The
//!   game's data is never part of this repository.
//! - [`WalkGrid`]: where the walking body stands and how it moves, from
//!   the walker mesh; [`WalkGrid::distances_to`] floods a target once for
//!   every bot heading there, [`WalkGrid::path`] is A* for one path.
//! - [`RayTree`]: line of sight on the bullet mesh ([`RayTree::visible`]).
//! - [`World`]: the three together for one match. Its grid and tree are
//!   `Arc`s: projects built from the same geometry share them
//!   ([`grid_key`], [`sight_key`]).
//!
//! Everything is in the map frame: left-handed, Y up, positions at the
//! feet. Values from the physics engine (the uploaded worlds' `m_last_pos`)
//! are in another frame, z negated, at the capsule's centre: see
//! [`math`] and [`PhysicsPoint`].
//!
//! ```no_run
//! use mapdata::{Body, MapData, Vec3, World};
//!
//! let map = MapData::read("maps/level_01_day_4.mapdata".as_ref()).unwrap();
//! let world = World::build(map, mapdata::CELL, Body::default());
//! let spawn = world.map.spawns[0].position;
//! let enemy = world.map.spawns.iter().find(|s| s.team == 1).unwrap().position;
//! let (from, to) = (world.grid.locate(spawn, 1.0).unwrap(), world.grid.locate(enemy, 1.0).unwrap());
//! let to_enemy = world.grid.distances_to(&[to]);
//! let (next, _how) = to_enemy.next_step(&world.grid, from).unwrap();
//! let eye = Vec3::new(0.0, 1.6, 0.0);
//! let sees = world.sight.visible(spawn + eye, enemy + eye);
//! # let _ = (next, sees);
//! ```

pub mod built;
pub mod bullet;
mod config;
pub mod controller;
pub(crate) mod coverage;
pub mod digest;
/// [incremental grids] The source digests of this build (`build.rs`, `mapdata-srchash`): [`source::SRC_GRID`] names a built grid's
/// source, [`source::SRC_SIGHT`] a sight tree's, [`source::SRC_ALL`] the crate's. Taken from the tokens the builds reach, at
/// compile time: a comment, a doc or a test edit changes none, and a binary names its files by the source it was built from.
pub mod source {
    include!(concat!(env!("OUT_DIR"), "/source_digests.rs"));

    /// A digest's 16-digit name (its high half), for a file name.
    pub fn short(digest: u128) -> String {
        format!("{:016x}", (digest >> 64) as u64)
    }

    /// [incremental grids PR 5] The digest of the memo site `id`'s source ([`SITES`]). A site no digest names is a builder
    /// error: the site would be keyed by no source.
    pub fn site(id: &str) -> u128 {
        SITES
            .iter()
            .find(|(site, _)| *site == id)
            .map(|&(_, digest)| digest)
            .unwrap_or_else(|| panic!("the memo site `{id}` has no source digest (mapdata-srchash MEMO_SITES)"))
    }

    /// [incremental grids] The body fields the memo site `id`'s key holds ([`SITE_BODY`]); None: the whole body, so for a site no
    /// digest names (a test's own: a builder's site has its source digest or the build stops, [`site`]).
    pub fn site_body(id: &str) -> Option<&'static [&'static str]> {
        SITE_BODY.iter().find(|(site, _)| *site == id).and_then(|&(_, fields)| fields)
    }
}
pub mod format;
pub mod grid;
pub mod library;
pub mod math;
/// [body physics S5a] The one model of the 0.26g client's body (was the `client-body` crate).
pub mod motion;
pub mod objective;
pub mod pierce;
pub mod project;
pub mod regions;
pub mod resources;
pub mod sight;
pub mod stands;

pub use grid::{
    Body, BuildStats, DistanceMap, Erosion, ExitJump, ExitReach, LinkKind, NodeId, OffLink, OffMeshLinks, Path, PocketEntry, PressLead, Share,
    PocketExit, PocketId, Reach, Search, FallBody, FallClosed, FallRoom, FallStart, SecondLanding, JumpEnd, JumpEnds, SprintReach, take_falls_closed, SlicedSearch, WalkGrid,
};
pub use library::{Face, Library, Materials, Surface, WalkerBehaviour};
pub use pierce::{Armor, Crossing, DamageShare, FaceArmor, Load, Pierce};

/// Gives back the arrays this thread keeps between its searches (8 bytes a
/// floor of the largest grid searched, twice while a search is left under
/// way), for a thread whose searches are over for now; the next search
/// makes them again. With glibc, freed memory is also handed back to the
/// system (`malloc_trim`): it otherwise keeps blocks of a few MB for reuse.
pub fn free_search_memory() {
    grid::free_scratches();
    grid::controlled::free_pull_walks();
    regions::free_marks();
    controller::free_query_buffers();
    trim_freed_memory();
}

/// Hands memory the process has freed back to the system, with glibc
/// (`malloc_trim`): it otherwise keeps freed blocks of a few MB for reuse,
/// and the big ones a dropped world leaves. Nothing elsewhere.
pub fn trim_freed_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> std::ffi::c_int;
        }
        // SAFETY: glibc's own call, safe at any time from any thread.
        unsafe {
            malloc_trim(0);
        }
    }
}

/// The bytes of the arrays this thread keeps between its searches
/// ([`free_search_memory`]).
pub fn search_memory_bytes() -> usize {
    grid::scratch_bytes() + grid::controlled::pull_walks_bytes() + regions::marks_bytes() + controller::query_buffers_bytes()
}
pub use math::{PhysicsPoint, Rotation, Transform, Vec3};
pub use project::{
    BulletMesh, Anomaly, AnomalyArtefacts, AnomalyEnergy, AnomalyState, ArtefactContainer, ArtefactCore,
    BatterySpawner, CollisionFilter, Container, Damage, MapData, Placement, Protection, Shape, ShapeKind,
    Spawn, Triangle, Zone, ZoneGroup, ZoneKind,
};
pub use resources::{Error, Resources};
pub use sight::{ArmorCensus, Followed, RayHit, RayTree};
pub use stands::{UsePose, UseStand, UseStands};

/// A play area margin around the `levelmap` box, metres.
pub const AREA_MARGIN: f32 = 5.0;

/// The walk grid's cell size to use, metres. 0.5 m cells shut 1 m doors
/// (level_02 and level_04 fall apart); 0.25 m cells keep them.
pub const CELL: f32 = 0.25;

/// The version of what [`WalkGrid::build`] gives, in [`grid_key`]: raised
/// with any change to the build that changes a grid (the pinned digest
/// test in `grid.rs` fails until then), so a stored or shared grid of the
/// old build is never taken for the new. 18: [tie-safe] a tie may take away, never promote: a link's press is not chosen over
/// the content order's own where the settling made another come out priced higher (`grid::rim`, `pinned`), and a floor
/// the orders differ on is taken only where a body falls off it in one of them, not where it is only kept still where it was
/// put (`grid::held_floors`); a sprint link's walking press is pinned as its own press is, and a link the settling took away
/// opens no sweep the content order's own play never flew (`RimPress::own`). 17: [tie-safe] a play of the builder whose queries meet a tie that turns on the
/// order of its contacts is played again in the content order turned round, and where the two answers differ the one that
/// claims less is taken (`controller::ties`: no link, a floor not held, a drop refused): some floors and links of every map
/// change. 16: [content order] the walker faces of a box are offered in the order of their content, not the faces' tree's
/// (`controller::Collision::faces_in`): the nearest-face questions and the rays keep the first face at an equal measure.
pub const GRID_ALGO: u32 = 18;
/// The same for the gap links' pass ([`grid::gap`]), in [`grid_key_with_links`]
/// only when a build makes them ([`OffMeshLinks::Gaps`]): a grid without
/// them keys, builds and writes as before they were made. 5: [A385] the off-link record carries the share and a sprint link's
/// walking press (16 bytes).
pub const GAP_LINKS_ALGO: u32 = 5;
/// The same for the walk-off lips ([`Body::walk_off_lips`]: a walk-off gap drop's take-off is a lip, so its floors and
/// those near it carry the near-lip flag the file stores), in [`grid_key_with_links`] only for a body that asks for it.
pub const WALK_OFF_LIPS_ALGO: u32 = 1;
/// The same for the Jump links kept only where the top they land on goes on as far as the jump carries the body
/// ([`Body::landing_carry`], `WalkGrid::drop_overshot_landings`), in [`grid_key_with_links`] only for a body that asks for it.
pub const LANDING_CARRY_ALGO: u32 = 3;
/// The same for the walks up a ledge's edge the capsule rides ([`Body::capsule_steps`]), in [`grid_key_with_links`] only for a
/// body that asks for it.
pub const CAPSULE_STEPS_ALGO: u32 = 1;
/// The same for the walk-offs kept only where the capsule has room to walk off the edge ([`Body::drop_room`],
/// `WalkGrid::cut_blocked_walk_offs`), in [`grid_key_with_links`] only for a body that asks for it.
pub const DROP_ROOM_ALGO: u32 = 3;
/// The same for the floors reached by a slip off a walk-off's take-off ([`Body::slip_landings`], `WalkGrid::slip_landings`), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own: a key with only this flag is not one with only
/// another flag whose value is 1. 2: a slip comes down only on a floor open above the take-off (A247).
pub const SLIP_LANDINGS_ALGO: u32 = 0x5119_0002;
/// The same for the sprint jumps' run-ups asked after the erosion ([`Body::run_ups_after_erosion`], `WalkGrid::drop_short_run_ups`),
/// in [`grid_key_with_links`] only for a body that asks for it.
pub const RUN_UPS_AFTER_EROSION_ALGO: u32 = 1;
/// The same for the walks up off steep ground measured from where the climb began ([`Body::steep_walk_base`],
/// `WalkGrid::cut_steep_climbs`), in [`grid_key_with_links`] only for a body that asks for it.
pub const STEEP_WALK_BASE_ALGO: u32 = 1;
/// The same for the pockets shut by the exits a body can take ([`Body::pocket_exits_walled`], `WalkGrid::mark_no_exit`), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const POCKET_EXITS_WALLED_ALGO: u32 = 0x5270_0001;
/// The same for the walking jumps onto short tops kept by their press window ([`Body::press_window`], A347a), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const PRESS_WINDOW_ALGO: u32 = 0x5347_0a02;
/// The same for the pockets' exits capped at the sprint jump's lowest top and kept only where a body can take them
/// ([`Body::exits_in_reach`], A347), in [`grid_key_with_links`] only for a body that asks for it. A value of its own (2: the
/// walled exits).
pub const EXITS_IN_REACH_ALGO: u32 = 0x5347_0002;
/// The same for the gap links down a flight made only over a face that held the body ([`Body::gap_no_vaults`], A293), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const GAP_NO_VAULTS_ALGO: u32 = 0x5293_0001;
/// The same for the ramp slopes kept by floor ([`Body::ramp_faces`], A304), in [`grid_key_with_links`] only for a body that asks
/// for it. A value of its own.
pub const RAMP_FACES_ALGO: u32 = 0x5304_0101;
/// The same for the links the client's walk tick decides ([`Body::client_controller`], A313), in [`grid_key_with_links`] only for
/// a body that asks for it. A value of its own. 0003: the side slide keeps its step down's first normal when the slope-acceleration
/// retry misses (`step_down_sweep_test_impl` 0x7EA80, `slide_in_impassable_case_impl` 0x7D660). 0004: the down sweep's callback
/// tests a hit against the floor limit it was made with (0x84479, +90h), not one lowered to the hit's fraction. 0005: the step's
/// millimetre rounding (0x7B7F0) in the exe's frame, so a z at an exact half rounds as the game's. 0006: the move test's top
/// sphere and low cylinder each cast to their own end (0x85F50: the end moved as the start), not by the main cylinder's way. 0007:
/// and their callbacks take the main start (0x860BD, 0x8632F), which the fraction-0 test and the wall ray read. 0008: [row 6]
/// the walks are checked on the game's shapes where the build has them (`grid::controlled` `controlled_links`), the world every
/// other pass walks and flies the body on, not the walker triangles (a primitive's drawn stand-in). 0009: [row 6] a walk's share
/// counts the way along only while the feet are on the way's level (`grid::controlled` `walk_on_at`): a body sliding down beside
/// a riser no longer keeps it from the cut. 000a: [walk lane] the walk check records the side line a Walk link is made from when
/// its centre line is not (`grid::controlled::WalkLane`, the grid's new last table): a grid file of 0009 has no such table and
/// is not read for this key.
/// 000b: rev 76+ walk speed (`WALK_MPS = 3.71`).
pub const CLIENT_CONTROLLER_ALGO: u32 = 0x5313_000b;
/// The same for the walk-off walls with the steep `walk` faces ([`Body::drop_room_walk_faces`], A304), in [`grid_key_with_links`]
/// only for a body that asks for it. A value of its own.
pub const DROP_ROOM_WALK_FACES_ALGO: u32 = 0x5304_0201;
/// The same for the narrow doors' floors given back after the erosion rounds ([`Body::narrow_doors`], A313), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const NARROW_DOORS_ALGO: u32 = 0x5313_0101;
/// The same for the Drop links the client's walk tick does not take a body down ([`Body::drop_check`], A313), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const DROP_CHECK_ALGO: u32 = 0x5313_0201;
/// The same for the Drop links' walk without [`Body::drop_lands`] stepped at the client's 50 ms (C2 row 44; it was 1/30 s): in the
/// key only for a body with the check and without `drop_lands`, so a grid built with `drop_lands` keeps its key. 0203: the tick's
/// side slide as [`CLIENT_CONTROLLER_ALGO`] 0003 has it. 0204: and its down sweep's floor limit as 0004 has it. 0205: and its
/// rounding as 0005 has it. 0206: and its move test's ends as 0006 has them. 0207: and its top check's start as 0007 has it.
pub const DROP_CHECK_TICK_ALGO: u32 = 0x5313_0207;
/// The same for the walk check's refusals under a low ceiling as failures ([`Body::walk_ceiling_stalls`]), and [S7] its
/// crouched retry of a standing walk that stops short, in [`grid_key_with_links`] only for a body that asks for it. A value of
/// its own.
pub const WALK_CEILING_STALLS_ALGO: u32 = 0x5364_0c03;
/// The same for the rim jumps flown on the exact tick ([`Body::rim_jumps`], A364 C2 rows 11/12), in [`grid_key_with_links`] only
/// for a body that asks for it. A value of its own.
/// 0b07: the plain Jump links rising over `MARGINAL_JUMP_M` are flown too, and replaced where a press lands on their top (C2 rows
/// 11/12, the School crate's +0.99 m). 0b08: [S4] the Jump links the landing carry rule takes away are flown too. 0b09: [R83] the
/// aims (±6, 0) and the gap links' aimed sweep. 0b0A: a plain Jump link no press lands on the top of is cut (keeping a floor's
/// only way in or back), not kept. 0b0b: [R83] the turns of 0.1 rad ((±3, ±2), (0, ±2)). 0b0c: [S2] every plain Jump link
/// rising over a step is flown, replaced only where a body with no sprint takes the flown link too (else both kept, S6's reach
/// chooses), and a sprint climb carries its walking press. 0b0d: [item 10] the held sprint (`Takeoff::SprintHeld`: the forward
/// key held 3 ground steps after the landing), flown where neither the line's nor the aimed presses make a rim jump and a
/// let-go sprint came to rest under its top. 0b0e: [item 10b] the held sprint also flown where an aimed press made the jump at
/// share 0 (the same bound), its link kept at a higher share. 0b0f: [F1] a neighbour of a press counts only when it rests on the
/// link's own landing top (`grid::rim` `OWN_TOP_FLAT_M`), not on any top; a press resting on another floor of that top scores
/// for the link too. 0b10: [F1b] each flown share keeps which neighbours land (`grid::gap::Mask`), in a masks table at the
/// grid file's end, for the motor's take-off window (`TakeoffWindow`). 0b12: [knife edge] of a link's presses the one with
/// width across the way first (`grid::gap::Mask::priced`: a knife edge, whose sides and turns all miss, counts as the press
/// alone), then the most landing neighbours. 0b13: [row 5] a rim link whose take-off floor only a crouched body fits is moved
/// to the standing floor behind it on its line and flown again from there (`grid::rim` `reanchor_crouched`), kept where it was
/// where no press from there lands. 0b14: [row 31] a floor overhead with room under it (`grid::gap_flown` `overhead`) ends no
/// search for an edge up (0b11 was its value before the merge with 0b12 and 0b13). 0b15: [retarget] each rim link keeps the grid
/// way its press was flown along (`grid::gap::GridWay`, the off-link record's kind byte), and a re-anchored link only a press
/// onto its own landing.
/// 0b16: rev 76+ speeds (`WALK_CAP_MS = 3.71`, `SPRINT_MS = 5.2562`).
pub const RIM_JUMPS_ALGO: u32 = 0x5364_0b16;
/// The same for the jumps onto a narrow top a wall beyond holds the body on ([`Body::wall_held_tops`], the routes corpus), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const WALL_HELD_TOPS_ALGO: u32 = 0x5401_0001;
/// The same for the Drop links kept only where the client's body stands on their landing, re-aimed where it lands elsewhere
/// ([`Body::drop_lands`], feed 67), in [`grid_key_with_links`] only for a body that asks for it. A value of its own. 0002: the
/// lips by where the body stops on a landing (A377). 0003: walked on the game's shapes world, and a link no walk line
/// arrives on re-aimed by the client's other ways down (a walk line's own landing, the crouched walk-off, a jump off the edge)
/// before any cut (A389). 0004: [A1b] the walk-off at release (`gap::Takeoff::Release`), the walk key let go on the step before
/// the body leaves the top, re-aims a link before the walk line's landing elsewhere and the crouched walk-off. 0005: [S6] each
/// held floor's drop stores the speed its walk-off lands at (`WalkGrid::drop_landings`), for the search's fall gate. 0006:
/// [S6] and a second landing of the same walk that hurts too (`held_floors::Landings`), whose pain the gate adds. 0007: one
/// re-aim link a (take-off, landing) pair (`WalkGrid::reaim_drops`): a release over a walk-off, of two releases the higher share
/// (the later one was kept before; a release then a walk-off made two links, a grid its read refused; and the old lookup's
/// binary search over the unsorted table could also find another take-off's link onto the landing and skip a re-aim, in a grid
/// that read back). 0008: a release onto a pair whose link the pass found already there keeps the higher share too (one rule
/// for every pair: a release never replaces a better-landing release link). 0009: [item 2] a held floor's drop counts its walk's
/// landings on ground too steep to stand on too (`controller::tick::LandingGround`; `docs/notes/fall_damage.md` "steep slopes",
/// PROVEN: `step_down` 0x7E527..0x7E6D1 and 0x7E408..0x7E4F2 keep the tick's starting speed for the landing's callback).
/// 000a: [F2] every way down is judged by where its flight RESTS on the link's own top (`grid::drop_check::walk_off_rest`: the
/// forward key let go on the landing step), not by a step of a walk carried on past the landing. 000b: [knife edge] of two
/// releases the one with width across the way first (`RIM_JUMPS_ALGO` 0b12). 000c: [retarget] a drop re-aimed at where it was
/// released to or taught down along its own way keeps that way (`grid::gap::GridWay`): its walk is on that line, not on the
/// line to its new landing; a link walked at its new landing (`grid::drop_check` Reaim) has its own line. 000d: [taught presses]
/// a drop only the crouched walk-off takes down carries it (`grid::gap::Takeoff::WalkOffCrouched`), one only a jump off the edge
/// takes down carries that jump's press and share, each an off-mesh GapDrop (both were a standing walk-off, or the plain Drop
/// link where they came down on its own top). 000e: [jump down] a jump off the edge is flown on after the clip's `end_jump`
/// for as long as a walk-off's landing may take (`grid::drop_check` `LAND_STEPS`): one off an edge about 3 m high was still in
/// the air at the flight's last step, and no landing was found.
/// 000f: [D2] a walk that overshoots a ledge and comes to rest deeper than the harmless fall (`Body::max_drop`) under the
/// take-off leaves the ways down within it their turn first (the release, a walk line's landing, the crouched walk-off, a jump),
/// and is re-aimed to that deep landing only where none of them goes.
/// 0010: [deep walk-offs] where one of them goes, the deep landing is kept beside it, never cut: an off-mesh GapDrop walk-off
/// at its true depth (`grid::drop_check` `keep_deep_landings`), priced by the fall's damage. Players take those falls.
/// 0011: [blocked walk-offs] a walk line whose body cannot move says nothing of the drop only while some gait could pass: where
/// no line moves, a wall or a ceiling no gait passes stands on every line (`grid::drop_check::walk_line_blocked`: the crouched
/// body over the step, swept half way to the landing) and no jump off the edge lands, the Drop link is cut and a walk-off GapDrop
/// removed; a walk-off no client way tried lands from is removed where such a wall or ceiling stands on every line (it was kept)
/// (level 7's S011 and S083: no client way down, PROVEN by the exe).
/// 0012: rev 76+ speeds (`WALK_MPS = 3.71`, `CROUCH_MPS = 2.65`), `on_ground_stance` in `walk_off_rest`/`released_rest`,
/// full-sweep `walk_line_blocked` (capped at 1.5 m), and `Verdict::Blocked` when all 3 standing lines are `DropWalk::Held`.
pub const DROP_LANDS_ALGO: u32 = 0x5067_0012;
/// The same for the gap links flown by the client's jump ([`Body::gap_flights`], A389), in [`grid_key_with_links`] only for a
/// body that asks for it. A value of its own. 0007: [S3] the floors on the thin tops the gaps over one cross carry their top's
/// centre line where a body is held on it (`grid::line_tops`), in the grid file. 0008: [F1] no clip pass press is kept unflown:
/// each group of them no flown link covers is flown over every client press onto its own landing top and kept with the press
/// that lands, or not kept (`grid::gap_flown` `prove_clip_presses`); and the own-top share of `RIM_JUMPS_ALGO` 0b0f. 0009: [F1b]
/// the shares' neighbourhood masks (`RIM_JUMPS_ALGO` 0b10). 000b: [knife edge] a press with width across the way before a
/// knife edge (`RIM_JUMPS_ALGO` 0b12). 000c: [row 31] a floor overhead with room under it (`overhead`) is no wall and no thin
/// top to the gap searches (000a was its value before the merge with 000b). 000d: [retarget] each flown gap link keeps the grid
/// way its press was flown along (`grid::gap::GridWay`). 000e: [backward landing] a flight lands only on a floor ahead of the
/// take-off along the way its press is flown (`grid::gap_flown` `gap_lands_on`).
/// 000f: rev 76+ speeds (`WALK_CAP_MS = 3.71`, `SPRINT_MS = 5.2562`).
pub const GAP_FLIGHTS_ALGO: u32 = 0x5389_000f;
/// The same for the taken floors given back where the client's body rests and no floor names the place ([`Body::rest_floors`],
/// A389), in [`grid_key_with_links`] only for a body that asks for it. A value of its own. 0102: the own-point stand test
/// (`rest_floors::settle_near`: a standing body on the floor's own point, no push out of the walls, and 0.05-0.10 m around it
/// where it jams there; a body jammed in faces is no rest). 0103: the test body's downward speed given once, at the put (as the
/// game's, `can_skip_player_step` 0x7C7E0), not before every tick.
pub const REST_FLOORS_ALGO: u32 = 0x5389_0103;
/// The same for the floors kept only where the client's capsule is held and the drops from the last held floors
/// ([`Body::held_floors`], A389), in [`grid_key_with_links`] only for a body that asks for it. A value of its own. 0202: a floor a
/// body come down 0.15 m off its centre rests on is held (the ring, R2 F3).
/// 0203: the held test's fall is measured from the floor's own height until a step finds ground; no ring under a low roof.
pub const HELD_FLOORS_ALGO: u32 = 0x5389_0203;
/// The same for a body named by a `walk` face's floor anywhere down the face in the cell ([`Body::walk_face_stands`], A389), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own. 0302: [walk-face chain] a floor names a body
/// down only the climbing `walk` pieces chained to its top (`grid` `walk_chain_low`), none steeper than the client walks up
/// (`WALK_FACE_CLIMB_NORMAL_Y`); before, the lowest `walk` piece anywhere in its merged span (a pillar's top named a body on a box
/// top 20.6 m under it, Vector Laboratory day_2 (8.01, 11.59, -17.04)).
pub const WALK_FACE_STANDS_ALGO: u32 = 0x5389_0302;
/// The same for the floors given back beside walls the body clears ([`Body::wall_give_back`], A318), in [`grid_key_with_links`]
/// only for a body that asks for it. A value of its own. 0103: the stand test runs the client's steps (A364 C2 row 45). 0104: the
/// test body comes down onto the floor from up to 0.6 m over it and must rest there (A389 follow-up (a)). 0105: on the game's
/// shapes where the build has them (the world the rest and held floors use). 0106: a rest up to `NAME_HEIGHT_M` (0.2 m) over the
/// floor stands (it was 0.1 m both ways). 0107: used by unmerged pushes of the stand test pushed out of the walls; not this rule.
/// 0108: the own-point stand test (`rest_floors::settle_near`: a standing body put on the floor's own point, no push out of the
/// walls, and 0.05-0.10 m around it where it jams there; a body jammed in faces is no rest), the exe's class on 52 of 53 floors.
/// 0109: the test body's downward speed given once, at the put (as the game's, `can_skip_player_step` 0x7C7E0).
/// 0110: [give-back ids] the per-link tables made before the give-back (the walk check's marked and crouched walks, the risers'
/// presses, the held floors' drops, the lips, the drops' landing speeds) follow the floors' new ids. 0111: [given-back walks]
/// with the walk check over every link ([`Body::walk_every_link`]), the give-back's Walk links are walked too, and a failing
/// one with a walking way round is taken away (`grid::controlled` `walk_given_back`).
pub const WALL_GIVE_BACK_ALGO: u32 = 0x5318_0111;
/// The same for the walk-tick passes with the exe's collision rules ([`Body::exe_collision`], A325), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const EXE_COLLISION_ALGO: u32 = 0x5325_0101;
/// The same for the client-controller pass's start clear of every face ([`Body::walk_start_clear`], A329), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const WALK_START_ALGO: u32 = 0x5329_0101;
/// The same for the bridges across cracks the grid crossed by a drop ([`Body::crack_bridges`], A329), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const CRACK_BRIDGE_ALGO: u32 = 0x5329_0201;
/// The same for the Bullet caster's start-overlap witness on the face ([`Body::start_witness`], A329), in
/// [`grid_key_with_links`] only for a body that asks for it with [`Body::exe_collision`]. A value of its own.
pub const START_WITNESS_ALGO: u32 = 0x5329_0301;
/// The same for the rounds-taken floors given back where a body stands clear inside the cell ([`Body::give_back_in_cell`],
/// A331), in [`grid_key_with_links`] only for a body that asks for it with [`Body::wall_give_back`]. A value of its own.
pub const GIVE_BACK_IN_CELL_ALGO: u32 = 0x5331_0101;
/// The same for the falls that stop at any ground top under the body ([`Body::fall_stops_on_solids`], owner-14 row 2), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const FALL_STOPS_ON_SOLIDS_ALGO: u32 = 0x5402_0a01;
/// The same for the walk check over every link a body may meet trouble on ([`Body::walk_every_link`], owner-14 row 12), in
/// [`grid_key_with_links`] only for a body that asks for it with [`Body::client_controller`]. A value of its own. [S7] 05: a
/// crouched body is walked at the crouched desired speed (`grid::controlled::stance_mps`).
pub const WALK_EVERY_LINK_ALGO: u32 = 0x5402_0c05;
/// The same for the gap links' flights ending at the game's last air step ([`Body::jump_air_steps`], A364 P6), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const JUMP_AIR_STEPS_ALGO: u32 = 0x5364_0603;
/// [body physics S5d] The same for the share-0 sprint links no variant lands ([`Body::share0_drop`]), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const SHARE0_DROP_ALGO: u32 = 0x55d0_0101;
/// [body physics S5d] The same for the rim jumps searched from floors back down a slope ([`Body::rim_walk_on`], rule A), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const RIM_WALK_ON_ALGO: u32 = 0x55d0_0201;
/// [bot traps, ledge line-up] The same for the low risers no walk gets up judged by the risers' flight ([`Body::walk_gait`]), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const WALK_GAIT_ALGO: u32 = 0x5b7a_0101;
/// [nav-pocket (a)] The same for the pocket exits counted only where a usable client press lands them ([`Body::exits_flown`]),
/// in [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const EXITS_FLOWN_ALGO: u32 = 0x5c0a_0101;
/// [nav-pocket (b)] The same for the narrow jump links taught a usable press or cut ([`Body::jump_window_cut`]), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const JUMP_WINDOW_CUT_ALGO: u32 = 0x5c0b_0101;
/// [window leads] The same for the flown jump presses' windows kept to the leads that land ([`Body::window_leads_flown`]), in
/// [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const WINDOW_LEADS_FLOWN_ALGO: u32 = 0x5c0c_0101;
/// [drop landings] The same for the pressed down-gap links landed where their press comes down ([`Body::drop_landings_flown`]),
/// in [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const DROP_LANDINGS_FLOWN_ALGO: u32 = 0x5c0d_0101;
/// [landing walk-on] The same for the links' presses flown again with the walk-on where no let-go flight lands
/// ([`Body::landing_walk_on`]), in [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const LANDING_WALK_ON_ALGO: u32 = 0x5c0e_0101;
/// [nav-pocket (b)] The same for the narrow jump links re-pressed onto their own top with the cut off
/// ([`Body::jump_window_taught`]), in [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const JUMP_WINDOW_TAUGHT_ALGO: u32 = 0x5c0f_0101;
/// [press rest] The same for the presses chosen resting on the take-off's floor and in the middle of their run
/// ([`Body::press_rest_centre`]), in [`grid_key_with_links`] only for a body that asks for it. A value of its own.
pub const PRESS_REST_CENTRE_ALGO: u32 = 0x5c10_0101;
/// The same for the exact erosion pass ([`Erosion::Exact`], `grid::exact`), in [`grid_key_with_links`] only for a body
/// that asks for it: the grids of the cells' erosion key, build and write as before. 2: floors keep a quarter cell of
/// slack (the nearer-than-the-radius-less-a-quarter rule; 1 was the full radius). 3: the capsule's round top (a wall above the
/// cylinder is met at a smaller reach) and the floors only a crouched capsule fits by the walls kept, crouch-only.
pub const EXACT_EROSION_ALGO: u32 = 5;
/// The same for the honest drops pass (`Body::drop_flight_mps` over 0: a Drop is kept only if the body that walks off comes
/// down within the harmless fall, `WalkGrid::drop_deep_flights`), in [`grid_key_with_links`] only for a body that asks for it.
/// Raised with any change to which Drops that pass keeps; the pinned digest of `tests/pinned_passes.rs` fails until then.
pub const HONEST_DROPS_ALGO: u32 = 1;
/// The same for what only the clients' body builds (`Body::client_slope`: the sprint-jump links above the standing jump and
/// their run-ups, no jump landing on steep ground), in [`grid_key_with_links`] only for such a body. The body's numbers are in
/// the key already; the code that reads them is not, so a change to it needs this raised.
pub const CLIENT_BODY_ALGO: u32 = 1;
/// The same for [`RayTree::build`], in [`sight_key`]. 2: split by the surface area heuristic, boxes grown by a
/// millimetre, the split axis kept in a branch (the tree of 1 was median splits and tight boxes). 3: the tree keeps
/// each triangle's bullet armor ([`FaceArmor`]), in the key and in the file.
pub const SIGHT_ALGO: u32 = 3;
/// [`World::map_grid_key`]'s own part (the spawns, and the map file when the rim jumps fly on the game's shapes). 2: and
/// [incremental grids] the grid builder's source ([`source::SRC_GRID`]). 3: [map keys] not the source any more: the key holds
/// what the build reads and the `*_ALGO` numbers only, so an edit that changes no grid renames no file; a builder change
/// without its `*_ALGO` bump is caught by the `bot-map-keys` check (`crates/mapdata/built-keys.tsv`), not by a new name.
pub const MAP_GRID_KEY_ALGO: u32 = 3;
/// [L36] The game's shapes' sweeps keep, at an equal fraction inside one mesh, the later triangle of the mesh tree's order
/// (`controller::Contact::replaces`): in [`MapData::map_grid_key`] for every body whose passes take the shapes
/// ([`MapData::takes_shapes`]). A value of its own. 0002: and between a compound's children the first its child tree offers
/// (from a version 8 map data file). 0003: the ray looks offer a compound's children in its child tree's order too. 0004: and only
/// the children whose box in the tree the ray crosses (the exe's `btRayAabb2`). 0005: and a sweep, only the children whose box
/// in the tree meets the cast's volume in the compound's frame (`objectQuerySingle`'s compound branch, `collideTV`). 0006: that
/// volume from the end's origin as the caller gives it, not rebuilt as the start plus the way. 0007: [content order] a sweep's
/// parts are offered in the order of their content, not the world's tree's: across objects, and between children with no
/// place in their compound, the first part offered keeps a tie, and by content that part is a matter of the parts the sweep
/// meets alone; and a compound's child is offered only where its own world box meets the swept box. With the faces' order
/// ([`GRID_ALGO`] 16), 2,078 of 1,438,927 job results of level_05's build change.
pub const SHAPES_TIE_ORDER_ALGO: u32 = 0x5388_0007;

/// One map ready for bots: its data, walk grid and sight tree.
pub struct World {
    pub map: MapData,
    pub grid: std::sync::Arc<WalkGrid>,
    pub sight: std::sync::Arc<RayTree>,
}

/// [A346] What a grid gets once its links are built or read back, before a world uses it: tables derived from the walker
/// triangles, in neither the built file nor the grid key. The one step that the server's map store (`bots::maps`) and every
/// world built here (the bench's matches, the tests) finish their grids with, so a setting the store applies cannot be missing
/// from the others (twice it was: the client walker, A318, and the pull hold, A333).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridExtras {
    /// The table of wall clearances ([`WalkGrid::wall_clearance`]; 0.5-1.7 s a map).
    pub wall_clearance: bool,
    /// The table of open sides ([`WalkGrid::open_toward`]) for a capsule held this far past a floor's centre at a ledge.
    pub open_sides: Option<f32>,
    /// [A333] The pull's hold for the routes' straight legs ([`WalkGrid::with_pull_hold`]; it needs the wall clearances).
    pub pull_hold: Option<f32>,
    /// [A334] The routes' pulled legs walked by the client's walker ([`WalkGrid::with_pull_walk`]; the walker is always kept).
    pub pull_walk: bool,
    /// [A388] The client's walker is the game's shapes met by the exe's own cast ([`controller::Collision::build_exe`], a format 6
    /// map; exactness row 4: the port's step equals the exe's on 265 of 276 rim steps there, against 83 of 276 on the walker
    /// triangles with the Bullet caster), not the walker triangles. A map without the shapes keeps the triangles.
    pub walker_shapes: bool,
}

impl GridExtras {
    /// `grid` with these tables, and the client's walker always ([`WalkGrid::with_client_walker`]: the reckoning's client step,
    /// A318), all from the map's `walker` triangles; the walker from `map`'s game shapes instead with [`Self::walker_shapes`].
    pub fn apply(self, grid: WalkGrid, walker: &[Triangle], map: &MapData) -> WalkGrid {
        let grid = if self.wall_clearance { grid.with_wall_clearance(walker) } else { grid };
        let grid = match self.pull_hold {
            Some(hold) => grid.with_pull_hold(hold),
            None => grid,
        };
        let grid = match self.open_sides {
            Some(support_m) => grid.with_open_sides(walker, support_m),
            None => grid,
        };
        let shapes = self.walker_shapes.then(|| controller::Collision::build_exe(map)).flatten();
        let grid = match shapes {
            Some(shapes) => grid.with_client_world(shapes),
            None => grid.with_client_walker(walker),
        };
        if self.pull_walk { grid.with_pull_walk() } else { grid }
    }

    /// Which of these tables `grid` holds (wall clearances, open sides, the walker's bytes, the pull's hold): equal for two
    /// grids finished alike.
    pub fn held_by(grid: &WalkGrid) -> (bool, bool, usize, Option<f32>, bool) {
        (grid.has_wall_clearance(), grid.has_open_sides(), grid.client_walker_bytes(), grid.pull_hold(), grid.pull_walk())
    }
}

impl World {
    /// Builds the grid (cells of `cell` metres over the play area, normally
    /// [`CELL`], keeping the floors a body gets to from the map's
    /// [`MapData::grid_seeds`], its pockets those of the spawns) and the
    /// sight tree: 0.3-0.8 s for a 0.26g map at 0.25 m (timings in the
    /// notes).
    pub fn build(map: MapData, cell: f32, body: Body) -> Self {
        Self::build_with_links(map, cell, body, OffMeshLinks::None)
    }

    /// [`Self::build`] with the off-mesh links `links` in its grid.
    pub fn build_with_links(map: MapData, cell: f32, body: Body, links: OffMeshLinks) -> Self {
        Self::build_with(map, cell, body, links, false, None)
    }

    /// [`Self::build_with_links`], with the grid's table of wall clearances ([`WalkGrid::wall_clearance`]) when `wall_clearance`
    /// is set (0.5-1.7 s a map), and its table of open sides ([`WalkGrid::open_toward`]) for a capsule held `support_m` past a
    /// floor's centre at a ledge when `open_sides` is `Some(support_m)`.
    pub fn build_with(map: MapData, cell: f32, body: Body, links: OffMeshLinks, wall_clearance: bool, open_sides: Option<f32>) -> Self {
        Self::build_with_extras(map, cell, body, links, GridExtras { wall_clearance, open_sides, pull_hold: None, pull_walk: false, walker_shapes: false })
    }

    /// [`Self::build_with_links`], the grid finished by `extras` ([`GridExtras::apply`]) as the server's map store finishes its
    /// own (`bots::maps`): the same step, so a table the store adds cannot be missing from a world built here.
    pub fn build_with_extras(map: MapData, cell: f32, body: Body, links: OffMeshLinks, extras: GridExtras) -> Self {
        let walker = map.walker_triangles();
        let grid = extras.apply(Self::map_grid(&map, &walker, cell, body, links), &walker, &map);
        let sight = map.bullet_mesh().build_tree();
        Self::assemble(map, grid.into(), sight.into())
    }

    /// [A364 C2 rows 11/12] The walk grid of `map` as a match has it (`walker`: its walker triangles): kept from the map's
    /// [`MapData::grid_seeds`], its pockets those of the spawns, the rim jumps ([`Body::rim_jumps`]) flown on the game's shapes
    /// ([`controller::Collision::build_exe`], a format 6 map; on the walker triangles for a map without them). The server's map
    /// store (`bots::maps`) and [`Self::build_with_extras`] (the bench's and the tests' worlds) build their grids here, so the
    /// bench's grid is the server's: the bench built its rim jumps on the walker triangles while the store flew them on the
    /// shapes.
    pub fn map_grid(map: &MapData, walker: &[Triangle], cell: f32, body: Body, links: OffMeshLinks) -> WalkGrid {
        Self::map_grid_with_stats(map, walker, cell, body, links).0
    }

    /// [`Self::map_grid`] with the build's counts ([`BuildStats`]), for a log.
    pub fn map_grid_with_stats(map: &MapData, walker: &[Triangle], cell: f32, body: Body, links: OffMeshLinks) -> (WalkGrid, BuildStats) {
        Self::map_grid_memo(map, walker, cell, body, links, &mut grid::memo::Memo::off())
    }

    /// [incremental grids PR 5] [`Self::map_grid_with_stats`] with the job memo `memo` ([`WalkGrid::build_kept_memo`]). Its
    /// global inputs ([`grid::memo::Memo::new`]) are [`Self::memo_global`]'s of the same map, body and links.
    pub fn map_grid_memo(
        map: &MapData,
        walker: &[Triangle],
        cell: f32,
        body: Body,
        links: OffMeshLinks,
        memo: &mut grid::memo::Memo,
    ) -> (WalkGrid, BuildStats) {
        // [srchash oracle] The grid's code, for the coverage check of its digest (`coverage`).
        coverage::grid(|| Self::map_grid_memo_inner(map, walker, cell, body, links, memo))
    }

    fn map_grid_memo_inner(
        map: &MapData,
        walker: &[Triangle],
        cell: f32,
        body: Body,
        links: OffMeshLinks,
        memo: &mut grid::memo::Memo,
    ) -> (WalkGrid, BuildStats) {
        // [A389] Every pass that walks or flies the client's body takes the shapes: the rim jumps, the gap flights, the Drop links'
        // walk, the rest and held floors, [row 6] the walk check.
        let started = std::time::Instant::now();
        let shapes = Self::takes_shapes(body).then(|| controller::Collision::build_exe(map)).flatten();
        let shapes_s = started.elapsed().as_secs_f64();
        let spawns: Vec<Vec3> = map.spawns.iter().map(|s| s.position).collect();
        let area = map.play_area(AREA_MARGIN);
        let (grid, mut stats) =
            WalkGrid::build_kept_memo(walker, shapes.as_ref(), area, cell, body, &map.grid_seeds(), &spawns, links, memo);
        // [incremental grids] The shapes' build is the grid's first pass in its timing.
        stats.timing.passes.insert(0, grid::timing::PassTime { pass: "shapes (build_exe)", wall_s: shapes_s });
        stats.timing.total_s += shapes_s;
        (grid, stats)
    }

    /// The key of [`Self::map_grid`]'s grid: what it is built from, so a grid read back under this key (a pre-built file, or
    /// one shared between projects) is the one the build would make. The walker triangles, area, cell, body, seeds and links
    /// ([`grid_key_with_links`]); the spawns, whose pockets the grid keeps; and when the rim jumps fly on the game's shapes
    /// (`body.rim_jumps` and a map with them), [grid-key-inputs] the digest of what the grid reads of the map file
    /// ([`MapData::grid_inputs_digest`]): the shapes are built from its objects, placements and library meshes
    /// ([`controller::Collision::build_exe`]), which the walker triangles do not hold. Not the file's whole bytes: a re-dump
    /// of zones, anomalies, artefact cores or armor alone keeps the key. [map keys] No digest of the builder's source either
    /// ([`MAP_GRID_KEY_ALGO`] 3): a builder change moves the key through its `*_ALGO` number.
    pub fn map_grid_key(map: &MapData, walker: &[Triangle], cell: f32, body: Body, links: OffMeshLinks) -> u64 {
        let mut digest = digest::Digest::new();
        digest.u64(grid_key_with_links(walker, map.play_area(AREA_MARGIN), cell, body, &map.grid_seeds(), links));
        digest.u32(MAP_GRID_KEY_ALGO);
        digest.len(map.spawns.len());
        for spawn in &map.spawns {
            for v in [spawn.position.x, spawn.position.y, spawn.position.z] {
                digest.f32(v);
            }
        }
        // The grid of a body whose passes read the game's shapes depends on the map file's shapes, not only its walker: the file's
        // digest is in the key for every such pass ([`Self::takes_shapes`]; it was for the rim jumps only).
        if Self::takes_shapes(body) && map.bullet.is_some() {
            digest.u64(map.grid_inputs_digest());
            digest.u32(SHAPES_TIE_ORDER_ALGO);
        }
        digest.finish()
    }

    /// [map keys] 026g-rev86's [`Self::map_grid_key`] (and every release before it at [`MAP_GRID_KEY_ALGO`] 2): with
    /// `src_grid`, the builder's source digest of the build that made the file (its `mapdata::source::SRC_GRID`), and for a
    /// body on the game's shapes `map_file`, the digest of the whole map file's bytes. `main` between #3260 and #3295 also
    /// said `MAP_GRID_KEY_ALGO` 2 but hashed [`MapData::grid_inputs_digest`] in place of `map_file`: not this formula, and
    /// never released. Only for the relabel (`srp-build-maps --relabel`), which takes `src_grid` only when it is this
    /// binary's: an old name that equals this key for this build's inputs is then a file built by this code from the same
    /// inputs and rules (every `*_ALGO`, the body, the map).
    #[allow(clippy::too_many_arguments)]
    pub fn map_grid_key_algo2(
        map: &MapData,
        walker: &[Triangle],
        map_file: u64,
        cell: f32,
        body: Body,
        links: OffMeshLinks,
        src_grid: u128,
    ) -> u64 {
        let mut digest = digest::Digest::new();
        digest.u64(grid_key_with_links(walker, map.play_area(AREA_MARGIN), cell, body, &map.grid_seeds(), links));
        digest.u32(2);
        digest.u64((src_grid >> 64) as u64);
        digest.u64(src_grid as u64);
        digest.len(map.spawns.len());
        for spawn in &map.spawns {
            for v in [spawn.position.x, spawn.position.y, spawn.position.z] {
                digest.f32(v);
            }
        }
        if Self::takes_shapes(body) && map.bullet.is_some() {
            digest.u64(map_file);
            digest.u32(SHAPES_TIE_ORDER_ALGO);
        }
        digest.finish()
    }

    /// [incremental grids PR 5] The job memo's global inputs of [`Self::map_grid_memo`]'s build: what every site's jobs read
    /// whole. The world (the walker triangles, the play area, the cell, the seeds, the spawns, the links' kind; for a build on
    /// the game's shapes, `map_file`, the digest of the map file's bytes, with [`SHAPES_TIE_ORDER_ALGO`] and the source of
    /// [`controller::Collision::build_exe`] that makes them), and of the body what every job reads (the tick's settings, the
    /// caster, the walks' start: [`Body::controller`]); each site's key holds the body fields its jobs name ([`source::site_body`]).
    /// Not the algorithm numbers or the builder's source: each site's key carries its own job's source ([`source::site`]), so a
    /// rule change misses only the sites that reach it.
    pub fn memo_global(map: &MapData, walker: &[Triangle], map_file: u64, cell: f32, body: Body, links: OffMeshLinks) -> u128 {
        use grid::memo::MemoInput;
        // [incremental grids] Not the walker triangles nor the map file whole: each job's window holds the world's faces and
        // parts in its box ([`controller::Collision::window_digest`]), the floors there too, so a change elsewhere in the map
        // leaves its results alone.
        let _ = (walker, map_file);
        let mut d = digest::Digest128::default();
        d.str(b"area");
        map.play_area(AREA_MARGIN).iter().for_each(|v| v.feed(&mut d));
        d.str(b"cell");
        cell.feed(&mut d);
        d.str(b"seeds");
        let seeds = map.grid_seeds();
        d.u64(seeds.len() as u64);
        for v in &seeds {
            [v.x, v.y, v.z].iter().for_each(|c| c.feed(&mut d));
        }
        d.str(b"spawns");
        d.u64(map.spawns.len() as u64);
        for spawn in &map.spawns {
            [spawn.position.x, spawn.position.y, spawn.position.z].iter().for_each(|c| c.feed(&mut d));
        }
        d.str(b"links");
        d.u32(match links {
            OffMeshLinks::None => 0,
            OffMeshLinks::Gaps => 1,
        });
        if Self::takes_shapes(body) && map.bullet.is_some() {
            d.str(b"shapes");
            d.u32(SHAPES_TIE_ORDER_ALGO);
            d.u128(source::site("world"));
        }
        // [incremental grids] Not the body: each site's key holds the body fields its jobs name (`grid::memo::Memo::run`), so a
        // switch no job of a site names leaves its results alone. What every job reads that the body makes: the tick's settings and
        // the caster ([`Body::controller`]), the walks' start ([`Body::walk_start`]), and which world the passes fly on.
        let (caster, settings) = body.controller();
        d.str(b"controller");
        d.str(format!("{caster:?} {settings:?} {:?}", body.walk_start()).as_bytes());
        d.str(b"world");
        d.u32(u32::from(Self::takes_shapes(body) && map.bullet.is_some()));
        d.finish()
    }

    /// Whether `body`'s grid build steps the client's body on the game's shapes ([`Self::map_grid`]): the rim jumps, [A389] the gap
    /// flights, the rest and held floors, the Drop links' walk, the wall give-back's stand test.
    pub fn takes_shapes(body: Body) -> bool {
        body.rim_jumps
            || body.gap_flights
            || body.rest_floors
            || body.held_floors
            || body.wall_give_back
            || (body.drop_check && body.drop_lands)
            || body.client_controller
    }

    /// A world of a grid and a tree built before, from this map's geometry
    /// (or the same geometry: [`grid_key`], [`sight_key`]).
    pub fn assemble(
        map: MapData,
        grid: std::sync::Arc<WalkGrid>,
        sight: std::sync::Arc<RayTree>,
    ) -> Self {
        Self { map, grid, sight }
    }
}

/// What a walk grid is built from, as one number: the triangles as placed
/// (corners by their bits, walker behaviour), the area, the cell, the body,
/// the seeds ([`WalkGrid::build_kept`]) and [`GRID_ALGO`]. Equal keys build
/// equal grids (the build is deterministic:
/// `every_world_builds_the_same_twice`).
pub fn grid_key(
    triangles: &[Triangle],
    area: [f32; 4],
    cell: f32,
    body: Body,
    seeds: &[Vec3],
) -> u64 {
    grid_key_with_links(triangles, area, cell, body, seeds, OffMeshLinks::None)
}

/// [`grid_key`] of a grid built with the off-mesh links `links`
/// ([`WalkGrid::build_kept_with_links`]); with none, the same number.
pub fn grid_key_with_links(
    triangles: &[Triangle],
    area: [f32; 4],
    cell: f32,
    body: Body,
    seeds: &[Vec3],
    links: OffMeshLinks,
) -> u64 {
    let mut digest = digest::Digest::new();
    digest.u32(GRID_ALGO);
    match links {
        OffMeshLinks::None => {}
        OffMeshLinks::Gaps => digest.u32(GAP_LINKS_ALGO),
    }
    triangles_into(&mut digest, triangles, true);
    for value in area.into_iter().chain([cell]) {
        digest.f32(value);
    }
    for value in body.values() {
        digest.f32(value);
    }
    if body.drop_flight_mps > 0.0 {
        digest.f32(body.drop_flight_mps);
        digest.u32(HONEST_DROPS_ALGO);
    }
    // The cells' erosion is the default: its keys are the ones there were.
    if body.erosion == Erosion::Exact {
        digest.u32(EXACT_EROSION_ALGO);
        // The floors only a crouched capsule fits are taken away: another grid (a key part only then).
        if !body.crouch_only_floors {
            digest.u32(EXACT_EROSION_ALGO + 100);
        }
    }
    // The lips at the walk-offs are a switch: the keys of grids without them are the ones there were.
    if body.walk_off_lips {
        digest.u32(WALK_OFF_LIPS_ALGO);
    }
    // The capsule's edge steps are a switch too.
    if body.capsule_steps {
        digest.u32(CAPSULE_STEPS_ALGO);
    }
    // The room to walk off is a switch too.
    if body.drop_room {
        digest.u32(DROP_ROOM_ALGO);
    }
    // The floors a slip reaches are a switch too.
    if body.slip_landings {
        digest.u32(SLIP_LANDINGS_ALGO);
    }
    // So is the run-ups' place in the build.
    if body.run_ups_after_erosion {
        digest.u32(RUN_UPS_AFTER_EROSION_ALGO);
    }
    // The walks up off steep ground from where the climb began too.
    if body.steep_walk_base {
        digest.u32(STEEP_WALK_BASE_ALGO);
    }
    // And the pockets shut by the exits a body can take.
    if body.pocket_exits_walled {
        digest.u32(POCKET_EXITS_WALLED_ALGO);
    }
    // And the walking jumps onto short tops kept by their press window.
    if body.press_window {
        digest.u32(PRESS_WINDOW_ALGO);
    }
    // And the exits capped at the sprint jump's lowest top.
    if body.exits_in_reach {
        digest.u32(EXITS_IN_REACH_ALGO);
    }
    // And the gap links down over a face that held the body.
    if body.gap_no_vaults {
        digest.u32(GAP_NO_VAULTS_ALGO);
    }
    // And the ramp slopes.
    if body.ramp_faces {
        digest.u32(RAMP_FACES_ALGO);
    }
    // And the links of the client's walk tick.
    if body.client_controller {
        digest.u32(CLIENT_CONTROLLER_ALGO);
    }
    // And the walk-off walls with the `walk` faces.
    if body.drop_room_walk_faces {
        digest.u32(DROP_ROOM_WALK_FACES_ALGO);
    }
    // And the narrow doors' floors.
    if body.narrow_doors {
        digest.u32(NARROW_DOORS_ALGO);
    }
    // And the walk tick's check of the Drop links.
    if body.drop_check {
        digest.u32(DROP_CHECK_ALGO);
        if body.drop_lands {
            digest.u32(DROP_LANDS_ALGO);
        } else {
            digest.u32(DROP_CHECK_TICK_ALGO);
        }
    }
    // And the walk check's ceiling refusals.
    if body.walk_ceiling_stalls {
        digest.u32(WALK_CEILING_STALLS_ALGO);
    }
    // And the rim jumps.
    if body.rim_jumps {
        digest.u32(RIM_JUMPS_ALGO);
        digest.f32(body.fastest_walk_cap);
    } else if body.fastest_walk_cap != crate::controller::jump::WALK_CAP_MS {
        // [incremental grids] The game data's fastest bot also flies the gap flights' and the Drop links' kits
        // (`grid::gap_flown`, `grid::drop_check`): a body with another cap is another grid even without the rim jumps (the
        // server's bodies carry the game data's cap only with them; a key of the constant cap is the one there was).
        digest.u32(0x6176_0001);
        digest.f32(body.fastest_walk_cap);
    }
    // And the gap links flown by the client's jump.
    if body.gap_flights {
        digest.u32(GAP_FLIGHTS_ALGO);
    }
    // And the floors given back where the body rests.
    if body.rest_floors {
        digest.u32(REST_FLOORS_ALGO);
    }
    // And the floors only where the capsule is held.
    if body.held_floors {
        digest.u32(HELD_FLOORS_ALGO);
    }
    // And a body on a `walk` face's floor anywhere down the face.
    if body.walk_face_stands {
        digest.u32(WALK_FACE_STANDS_ALGO);
    }
    // And the jumps onto a top a wall holds the body on.
    if body.wall_held_tops {
        digest.u32(WALL_HELD_TOPS_ALGO);
    }
    // And the floors given back beside walls.
    if body.wall_give_back {
        digest.u32(WALL_GIVE_BACK_ALGO);
        // And where in the cell a body may stand.
        if body.give_back_in_cell {
            digest.u32(GIVE_BACK_IN_CELL_ALGO);
        }
    }
    // And the walk tick's collision rules.
    if body.exe_collision {
        digest.u32(EXE_COLLISION_ALGO);
        // And where its caster puts a contact met overlapping.
        if body.start_witness {
            digest.u32(START_WITNESS_ALGO);
        }
    }
    // And where the client-controller pass starts a body.
    if body.walk_start_clear {
        digest.u32(WALK_START_ALGO);
    }
    // And the bridges across cracks.
    if body.crack_bridges {
        digest.u32(CRACK_BRIDGE_ALGO);
    }
    // And the falls that stop at ground tops.
    if body.fall_stops_on_solids {
        digest.u32(FALL_STOPS_ON_SOLIDS_ALGO);
    }
    // And the walk check over every link.
    if body.client_controller && body.walk_every_link {
        digest.u32(WALK_EVERY_LINK_ALGO);
    }
    // And the jumps' flights ending at the game's last air step.
    if body.jump_air_steps {
        digest.u32(JUMP_AIR_STEPS_ALGO);
    }
    // And the share-0 sprint links no variant lands.
    if body.share0_drop {
        digest.u32(SHARE0_DROP_ALGO);
    }
    // And the rim jumps from floors back down a slope.
    if body.rim_walk_on {
        digest.u32(RIM_WALK_ON_ALGO);
    }
    // And the low risers no walk gets up.
    if body.walk_gait {
        digest.u32(WALK_GAIT_ALGO);
    }
    // And the pocket exits a client press lands.
    if body.exits_flown {
        digest.u32(EXITS_FLOWN_ALGO);
    }
    // And the narrow jump links.
    if body.jump_window_cut {
        digest.u32(JUMP_WINDOW_CUT_ALGO);
    }
    // And the windows kept to the leads that land.
    if body.window_leads_flown {
        digest.u32(WINDOW_LEADS_FLOWN_ALGO);
    }
    // And the down-gap links landed where their press comes down.
    if body.drop_landings_flown {
        digest.u32(DROP_LANDINGS_FLOWN_ALGO);
    }
    // And the presses chosen resting on the take-off's floor, in the middle of their run.
    if body.press_rest_centre {
        digest.u32(PRESS_REST_CENTRE_ALGO);
    }
    // And the narrow jump links taught with the cut off.
    if body.jump_window_taught {
        digest.u32(JUMP_WINDOW_TAUGHT_ALGO);
    }
    // And the walk-on pass of the links' presses.
    if body.landing_walk_on {
        digest.u32(LANDING_WALK_ON_ALGO);
    }
    // The carried landings are a switch too.
    if body.landing_carry {
        digest.u32(LANDING_CARRY_ALGO);
        // Without the last-resort links is another grid (a key part only then: the keys of the others are the ones there were).
        if !body.keep_last_resorts {
            digest.u32(LANDING_CARRY_ALGO + 100);
        }
    }
    // The default body's keys are the ones there were.
    if body.client_slope() {
        digest.u32(CLIENT_BODY_ALGO);
    }
    digest.len(seeds.len());
    for seed in seeds {
        digest.f32(seed.x);
        digest.f32(seed.y);
        digest.f32(seed.z);
    }
    digest.finish()
}

/// What a sight tree is built from ([`grid_key`] for the tree): the
/// triangles' corners, their armor and [`SIGHT_ALGO`]. `armor` is one per triangle ([`BulletMesh`] keeps them
/// together).
pub fn sight_key(triangles: &[Triangle], armor: &[FaceArmor]) -> u64 {
    debug_assert_eq!(triangles.len(), armor.len());
    let mut digest = digest::Digest::new();
    digest.u32(SIGHT_ALGO);
    triangles_into(&mut digest, triangles, false);
    for armor in armor {
        digest.f32(armor.to_wire());
    }
    digest.finish()
}

fn triangles_into(digest: &mut digest::Digest, triangles: &[Triangle], walker: bool) {
    digest.len(triangles.len());
    for triangle in triangles {
        for v in triangle.v {
            digest.f32(v.x);
            digest.f32(v.y);
            digest.f32(v.z);
        }
        if walker {
            digest.u32(triangle.walker as u32);
        }
    }
}
