//! The maps' walk grids.

use super::{Deserialize, Positive, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GridTuning {
    /// Whether the maps' walk grids have the gap links (a walking jump
    /// across a gap, up or down: `mapdata::grid::gap`), which bots then
    /// route over and jump. A grid is the map's, built once for every
    /// match on it: the server's grids take the server's tuning
    /// (`SRP_BOT_TUNING`, read once at its start: `Maps::configured`), the
    /// bench's this run's tuning (`SRP_BENCH_TUNING`).
    pub gap_links: bool,
    /// Whether the maps' walk grids take the floors nearer to a wall than the body's radius, measured exactly,
    /// after the cell rounds ([`mapdata::Erosion::Exact`]): a floor beside a post's corner, in an opening the
    /// body does not fit (A84 item 13). Off: the cells' erosion as it was. On by default. A grid is the map's
    /// (see `gap_links`).
    pub exact_erosion: bool,
    /// Whether a Drop link of the maps' walk grids is kept only where the body that walks off the edge (3.5 m/s,
    /// carried on through the air) comes down on a floor within the harmless fall (`mapdata::Body::drop_flight_mps`):
    /// a chain of harmless steps below an edge is one fall of 7.5 m (the team 1 spawn deck on Chemical Plant, A95).
    /// Off: the cell model. On by default. A grid is the map's (see `gap_links`).
    pub honest_drops: bool,
    /// With `landing_carry`: whether a Jump link no press keeps the body on the top of is kept where it is the only way to a floor
    /// or back from it (`mapdata::Body::keep_last_resorts`). Off (the default): they are taken away, but those that are the only way back out of a
    /// floor a body can walk to (a pit); the floors only they led to are out of reach: the live players stood on those floors in 0-7 lives of 1,000-3,000 a map and never within 2 m of the 4
    /// objectives that only they reached (A170); on the bench 3 of 81 probe presses of them got up. A grid is the map's (see `gap_links`).
    pub keep_last_resorts: bool,
    /// The standing jump's cap on the clients' body, metres: a Jump link above it is a sprint jump (a run-up with sprint
    /// held, apex 1.28 m, `mapdata::grid::SPRINT_JUMP_LOW_M`), kept without a run-up as the marginal jump the base made.
    /// The clip's root tops at 0.998 (`mapdata::grid::STANDING_JUMP_M`, PROVEN); whether the body reaches a ledge above it
    /// is not (J0 climbed flat tops of 1.00-1.02 m, the 8f rows mounted +1.08), so the client test G-V4 may move the
    /// number. 1.05 is the exe's, the base's. A grid is the map's.
    pub jump_cap_m: Positive,
    /// Whether the maps' walk grids walk up a ledge's edge the capsule rides (`mapdata::Body::capsule_steps`): a rise up to the
    /// step plus the part of the radius over which the capsule's round bottom meets an edge within the slope (0.96 m with the
    /// clients' numbers) is a Walk link up, not a jump. Vostok Radar Station's 0.86-0.90 m edge at (8.41, -16.51) is walked up
    /// by the live players with no jump; 59 % of the offered maps' standing-jump links rise that much in one edge (A198). Off
    /// (the default) until a client test shows the walk. A grid is the map's (see `gap_links`).
    pub capsule_steps: bool,
    /// [A331] With `wall_give_back`: whether a floor the rounds took also comes back where the exact pass takes it at its
    /// cell's centre but the client's push out of walls (the standing cylinder and its margin: 0.42 m off a wall, Unicorn) sets
    /// a body clear inside the cell and the walk tick stands it there (`mapdata::Body::give_back_in_cell`). fx-zones' grid edge
    /// cuts (the reckoning held at a cell edge the client walks across): 184 of the 201 rounds-taken floors under them. OFF:
    /// nav-quick2-v5 on ac2d1b16 improves both totals (client-test 2.76 -> 2.73, live 5.80 -> 5.75) but three maps go over
    /// +0.05 (client-test level_05 +0.06, live level_06 +0.07: a given-back walk up 0.55 m in one cell, live level_07 +0.07).
    /// A grid is the map's.
    pub give_back_in_cell: bool,
    /// [nav-pocket (a)] Whether the maps' walk grids count a pocket's exit toward its way out only where a client press flown from
    /// its take-off (every press the rim jumps fly, on the game's shapes) comes to rest on a floor out of the pocket with 0.2 m
    /// of landing leads through it (`mapdata::Body::exits_flown`, `mapdata::grid::narrow`). A pocket with none is shut, and no
    /// route is planned into it. Mamayev Kurgan day 2's pocket (93.0, 32.3, 144.2): its one exit, a 0.59 m standing jump, is
    /// VERIFIED impossible in the exe's tick (rig_real_v3 on the game's capture: rock over the take-off stops the jump after
    /// 9 cm), and four bots of the owner's 2026-11-28 test were routed down its 2.1 m drop and stood 70-112 s before the
    /// self-kill. Client-proven: ON, and the all-off arm keeps it (`KEPT_RIGHT`). A grid is the map's (see `gap_links`).
    pub exits_flown: bool,
    /// [nav-pocket (b)] Whether the maps' walk grids fly again each jump link whose stored press lands with a lead window
    /// under 0.2 m (the motor presses only inside a run of three landing steps, `press_plan::MIN_RUN`), give it the best press
    /// that has one, and cut it where none has (`mapdata::Body::jump_window_cut`); on the owner's 2026-11-28 grids the
    /// forecast's tries on such links landed 2 of 57 times, on the others 100 of 308. OFF until the builder's flyer finds the
    /// exe's window where the exe lands such a link (level_06 day 2 (89.90, 42.70, 66.88) and (120.15, 30.53, 95.38): the exe lands
    /// standing presses from 0.1 to 0.3 m, the flyer only at 0.2 m) and no cut link is one humans cross (65 of 13,645 on the
    /// owner's 2026-11-28 grids). Vector Laboratory's 1.57 m ledge:
    /// 1 press of 41 lands in the exe's tick, 5 cm either way none; the bots spent 28 tries on its six links and pressed none.
    /// A grid is the map's (see `gap_links`).
    pub jump_window_cut: bool,
    /// [nav-pocket (b)] Whether a narrow jump link (`jump_window_cut`'s) is given the best press with a 0.2 m window onto its
    /// own top where one is found, though the cut is off: every other narrow link is left as it is
    /// (`mapdata::Body::jump_window_taught`). Its presses are let go at the landing, as the motor plays them (with
    /// `landing_walk_on` OFF). Vector Laboratory's 1.57 m ledge (-57.74, 17.80, -4.04) stays as it is: its let-go presses land
    /// on knife edges only, and the exe lands it only with the slow press of 2 steps 0.9 m out and the forward key held on.
    /// A grid is the map's (see `gap_links`).
    pub jump_window_taught: bool,
    /// [window leads] Whether the maps' walk grids keep each flown jump link's lead window to the leads that land: the leads
    /// between its press and each landing lead neighbour flown every 2 cm, a neighbour cleared at the first that does not land
    /// (`mapdata::Body::window_leads_flown`). Off: the window reaches a landing neighbour whatever lands between; owner-14's exe
    /// runs of 2026-11-29 (PR #2864's bench) found stored windows with leads the exe misses: level_03's twins (slow=4 stored
    /// 0.00..0.20 misses at 0.18; slow=1 stored 0.30..0.60 misses at 0.60), Vector Laboratory's 2.05 m link (slow=3 stored
    /// -0.10..0.30 misses at 0.00 and 0.30). Client-proven: ON, and the all-off arm keeps it (`KEPT_RIGHT`). A grid is the map's
    /// (see `gap_links`).
    pub window_leads_flown: bool,
    /// [drop landings] Whether the maps' walk grids fly each pressed down-gap link's own press and land the link where it comes
    /// down: taught a press with a usable window onto its own landing, else moved onto the floor its press rests on (within the
    /// harmless drop, pressed on the line to it), else cut (`mapdata::Body::drop_landings_flown`). Off: a link onto a landing its
    /// press flies past; owner-14's exe runs of 2026-11-29 (PR #2864's bench): 7 of 7 down-gap links checked came down
    /// 1.2-4.5 m past the landing and 0.4-5 m off its height, and they held 58 of B's 148 failed route jumps. Client-proven:
    /// ON, and the all-off arm keeps it (`KEPT_RIGHT`). A grid is the map's (see `gap_links`).
    pub drop_landings_flown: bool,
    /// [landing walk-on] Whether the maps' walk grids fly a link's presses again with the walk-on where no let-go flight of any
    /// press lands (the pocket exits, the drop landings, the narrow jumps): the move keys toward a way on from the landing that
    /// runs on as floor for 1 m (forward, a diagonal, or left or right), held from the touchdown for the stay steps with no turn,
    /// the motor's second pass (#2880) (`mapdata::Body::landing_walk_on`). Off: such a link is judged by its let-go flights
    /// alone. OFF: the motor does not walk on after a landing (#2880's walk-on failed its bench, its presses not up 42 %), so a
    /// link taught a press only the walk-on lands would be pressed let go and missed. A grid is the map's (see `gap_links`).
    pub landing_walk_on: bool,
    /// [press rest] Whether the maps' walk grids choose a link's press resting on the take-off's own floor (a slow press whose
    /// walk-up starts on another floor is passed over while another lands) and, among the presses with a 0.2 m window, the one in
    /// the middle of the widest run of landing leads of its gait (`mapdata::Body::press_rest_centre`). Off: the most landing
    /// neighbours first; level_03 day 2's 2.13 m climb (8.41, 1.68, -21.26) then stores slow 4 steps 0.2 m out, the end of its
    /// run, resting 0.29 m under the take-off, where the bots' rests ended (the exe lands it at 0.0-0.1 m, rig_real_v3). A grid
    /// is the map's (see `gap_links`).
    pub press_rest_centre: bool,
}

/// [A333] How near a wall the client's body stands, metres: its standing cylinder's radius 0.38 (the stand capsule's 0.76 m
/// diameter, `startup.cfg`, the controller's +0x60) plus the move test's margin 0.04 (`move_step_margin`, `startup.cfg`); the
/// port's `controller::tick` test `a_wall_stops_the_body_at_the_cylinder_and_margin` stops a body there as the exe does
/// (Unicorn, A313).
pub const PULL_HOLD_M: f32 = 0.42;

impl Default for GridTuning {
    fn default() -> Self {
        Self {
            gap_links: true,
            exact_erosion: true,
            honest_drops: true,
            keep_last_resorts: false,
            jump_cap_m: Positive::of(mapdata::grid::STANDING_JUMP_M),
            capsule_steps: false,
            give_back_in_cell: false,
            exits_flown: true,
            jump_window_cut: false,
            jump_window_taught: true,
            window_leads_flown: true,
            drop_landings_flown: true,
            landing_walk_on: false,
            press_rest_centre: true,
        }
    }
}

/// How fast a body walks off a ledge, m/s: the walk (3.71, rev 76 `kin`); the bots' motor walks planned drops (`Feel::drop_walk`).
pub const WALK_OFF_MPS: f32 = mapdata::controller::jump::WALK_CAP_MS;

/// The fastest bot movement level the grids fly, a constant: the rim jumps' fastest-kit flight (one neighbour of a press's
/// neighbourhood, `mapdata::grid::gap::Mask`) flies [`mapdata::controller::jump::WALK_CAP_MS`] times this. It was the game
/// data's fastest kit ([`survarium::v026g::bot_skills::fastest_bot_movement_level`]), taken up to a 1 % step since revision 84's
/// content patch moved that kit from 1.1047 to 1.1060 (+0.12 %) and so every grid and tactics key; 1.11 is that step with
/// revision 84's data, so the keys and the files are the ones the step gave. No content patch moves a key now: the game data's
/// fastest kit is checked against [`FASTEST_LEVEL_BAND`] at release instead ([`fastest_level_warning`]).
/// The flight is a sample of the press at another speed, not a bound: built at 1.1047 and at 1.11, a grid's fastest flight
/// lands on some links at the lower level only and on others at the higher only, in near equal numbers (study
/// `grid-key-inputs` §3.5), so a level a little off the real fastest kit's changes which links fail, hardly how many.
pub const GRID_FASTEST_LEVEL: f32 = 1.11;

/// The game data's fastest bot movement levels [`GRID_FASTEST_LEVEL`] stands for: outside, the release says so in a WARNING
/// ([`fastest_level_warning`]). The levels the study built a grid at (1.00, 1.05, 1.1047, 1.11, 1.20): from 1.00 (the flight
/// is the press's own) the share of landing presses the flight fails rises in a slow curve, 12.7 % at 1.05, 16.8 % at 1.11,
/// 22.2 % at 1.20.
pub const FASTEST_LEVEL_BAND: (f32, f32) = (1.00, 1.20);

/// The release's line on the game data's fastest bot movement `level` against the grids' constant ([`GRID_FASTEST_LEVEL`]):
/// Err (a WARNING) when it is outside [`FASTEST_LEVEL_BAND`]. Never in a key: the built files do not depend on it.
pub fn fastest_level_warning(level: f32) -> Result<String, String> {
    let (low, high) = FASTEST_LEVEL_BAND;
    let line = format!(
        "fastest bot movement level {level:.4} (the game data's; the grids fly a fixed {GRID_FASTEST_LEVEL:.2}, band {low:.2}-{high:.2}, in no key)"
    );
    if (low..=high).contains(&level) {
        Ok(line)
    } else {
        Err(format!(
            "WARNING: {line}: OUTSIDE the band: the grids' fastest-kit flight no longer stands for the fastest bot's speed; \
             a new GRID_FASTEST_LEVEL (bots/tuning/grid.rs) renames every grid and tactics file (a full rebuild)"
        ))
    }
}

impl GridTuning {
    /// The body the maps' grids are built for.
    pub fn body(&self) -> mapdata::Body {
        // The clients' numbers, proven ON: #613/#701, A128: the clients' numbers (PROVEN).
        let body = mapdata::Body::client();
        mapdata::Body {
            erosion: if self.exact_erosion { mapdata::Erosion::Exact } else { mapdata::Erosion::Cells },
            drop_flight_mps: if self.honest_drops { WALK_OFF_MPS } else { 0.0 },
            max_jump: self.jump_cap_m.get(),
            walk_off_lips: true, // proven ON: #710, A137: 96 and 144-pair benches
            landing_carry: true, // proven ON: #795, A166: 192 pairs ON vs OFF, PASS
            keep_last_resorts: self.keep_last_resorts,
            crouch_only_floors: true, // proven ON: #816, A170: 192-pair merge bench
            capsule_steps: self.capsule_steps,
            drop_room: true, // proven ON: #1005, A206: 192 pairs, stuck -46 %
            slip_landings: true, // proven ON: #1136, A238: 576 pairs, PASS
            run_ups_after_erosion: true, // proven ON: #1039, A249: 192-pair bench
            steep_walk_base: true, // proven ON: #1042, A248 (A237 PROVEN)
            pocket_exits_walled: true, // proven ON: #1136, A270: 576 pairs, PASS
            press_window: true, // proven ON: #1484, A347a: client numbers PROVEN
            exits_in_reach: true, // proven ON: #1483, A347: census, nav-quick2-v6 PASS
            gap_no_vaults: true, // proven ON: #1219, A293: 192 pairs
            ramp_faces: true, // proven ON: #1294, A304: drift -6.2 %
            client_controller: true, // proven ON: #1356, A313: 324 pairs vs OFF, no guard FAIL
            drop_room_walk_faces: true, // proven ON: #1304, A304: drift lab level 7 -9.2 %
            narrow_doors: true, // proven ON: #1374, A313 NAV FIRST
            drop_check: true, // proven ON: #1378, A313 NAV FIRST
            walk_ceiling_stalls: true, // proven ON: #1770, A364: the exe's verdict
            rim_jumps: true, // proven ON: #1791, C2: flyer matches the rig to 2 mm
            // [A385] The rim jumps' neighbourhood flies a fixed fastest bot's walk cap ([`GRID_FASTEST_LEVEL`]): no content
            // change moves a grid or tactics key.
            fastest_walk_cap: mapdata::controller::jump::WALK_CAP_MS * GRID_FASTEST_LEVEL,
            wall_held_tops: true, // proven ON: #1755: routes corpus, human visits
            drop_lands: true, // proven ON: #1882, A389: the client's walk tick
            gap_flights: true, // proven ON: #1882, A389: the client's jump tick
            rest_floors: true, // proven ON: #1882, A389: the client's walk tick
            held_floors: true, // proven ON: #1882, A389: the client's walk tick
            walk_face_stands: true, // proven ON: #1882, A389: exe walker byte
            wall_give_back: true, // proven ON: #1410, A318: the client's walk tick
            exe_collision: true, // proven ON: #1403, A325: nav gate PASS, Unicorn
            walk_start_clear: true, // proven ON: #1426, A329: exe 0x763D0
            crack_bridges: true, // proven ON: #1426, A329 nav-quick2
            start_witness: true, // proven ON: #1426, A329: Unicorn
            give_back_in_cell: self.give_back_in_cell,
            fall_stops_on_solids: true, // proven ON: #1647: exe check, 4-cell bench
            walk_every_link: true, // proven ON: #1667: VERIFY-3, Unicorn
            jump_air_steps: true, // proven ON: #1660, A364: exe traces 20/20
            share0_drop: true, // proven ON: #2647: 96-match A/B, exe check
            rim_walk_on: true, // proven ON: #2647: 96-match A/B, stuck -17 %
            walk_gait: true, // proven ON: #2647: 96-match A/B, exe 57/57
            exits_flown: self.exits_flown,
            jump_window_cut: self.jump_window_cut,
            jump_window_taught: self.jump_window_taught,
            window_leads_flown: self.window_leads_flown,
            drop_landings_flown: self.drop_landings_flown,
            landing_walk_on: self.landing_walk_on,
            press_rest_centre: self.press_rest_centre,
            ..body
        }
    }

    /// The cap is a standing jump's: not above the exe's top, not below a step. A cap above the exe's 1.05 m (the client
    /// test G-V4 may find the body reaches 1.08) needs this bound moved, and the band `WalkGrid::drop_short_run_ups` keeps
    /// without a run-up (it ends at the exe's top), with a test: it is a code change, not a number.
    pub(super) fn check(&self) -> Result<(), String> {
        let cap = self.jump_cap_m.get();
        let (low, high) = (mapdata::Body::client().step, mapdata::Body::default().max_jump);
        if !(low..=high).contains(&cap) {
            return Err("grid.jump_cap_m".to_owned());
        }
        Ok(())
    }

    /// The off-mesh links of the maps' grids.
    pub fn off_mesh_links(&self) -> mapdata::OffMeshLinks {
        if self.gap_links {
            mapdata::OffMeshLinks::Gaps
        } else {
            mapdata::OffMeshLinks::None
        }
    }
}
