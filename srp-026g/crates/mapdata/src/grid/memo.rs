//! [incremental grids] The job memo: each heavy `parallel` site of the grid build keeps its jobs' results on disk, keyed by
//! everything a job reads, so a rebuild runs only the jobs whose inputs changed and takes the rest from the memo. Its output is
//! then the full build's: a job given the same inputs gives the same answer (`controlled::parallel`).
//!
//! A job's key ([`Memo::run`]): the site's id and source digest ([`Site`]), the memo's global inputs (the world, the body: what
//! every site reads whole), the site's context ([`MemoCtx`]: each field hashed whole), and the item's own part, which the site
//! gives: the item in stable form ([`StableIds`]: a floor named by its cell and height, never by its index, which the build's
//! erosion and packing renumber). [read-set keys] What the job reads of the grid and the world is not in the key: each stored
//! result holds its job's read set ([`ReadSet`]: the floors of the cells it read, the world in the box its queries covered), and a
//! stored result is taken only where this grid and world still give it.
//!
//! Three guards against a key that misses an input:
//! - the job is a function pointer, `fn(&C, &T) -> R`, taking only its context and its item: it captures nothing the key does
//!   not see. A context is made by [`memo_ctx!`], which hashes every field it declares;
//! - [`Mode::Verify`] runs again a share of the hits and stops the build at the first result that differs ([`Memo::run`]);
//! - a stored result naming a floor the grid does not have is a miss and an error ([`MemoCodec::decode`]);
//! - [read-set keys] a job can read a floor only by an index its recorder notes ([`super::readset`]): a whole-table read inside a
//!   job is refused.
//!
//! Storage: under the memo's folder, one segment file per site and build that had misses, `<site>.<stamp>.seg`: the header
//! (magic `SRPMEMO` and a zero byte, version, the site's id, the result's tag), records (a 1 byte, key u128, length u32,
//! bytes: the job's read set, the tie rule's counts of its plays, then its result; a key may have several), the end (a 0 byte, magic `END` and a zero byte, the count, the digest of the records). Written to a name of its own and renamed in; a segment whose end does not check is
//! left out whole, never half read. Nothing here deletes a file.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use super::{NodeId, WalkGrid};
use crate::digest::Digest128;

const MAGIC: &[u8; 8] = b"SRPMEMO\0";
const END: &[u8; 4] = b"END\0";
/// The segment format's version: a reader leaves out a segment of another. [read-set keys] 2: a record's bytes are its job's
/// read set ([`ReadSet`]) and then its result, and a key may have several records. 3: the tie rule's counts of the job's plays
/// ([`put_tally`]) between the two.
pub const VERSION: u32 = 3;

/// [read-set keys] The most stored results a key keeps, newest first ([`Memo::load`]): one a read set (a mode, a weather, an
/// edit of the map that changed what the job read).
pub const CANDIDATES: usize = 16;

/// How a build uses the memo (`SRP_GRID_MEMO`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// No memo: the build as it was (the reference).
    Off,
    /// Hits are taken, misses run and stored.
    Use,
    /// As [`Mode::Use`], and of the hits `per_million` in a million (chosen by their keys) run again and compared: a difference
    /// stops the build. A million is a full build that also checks every stored result.
    Verify { per_million: u32 },
    /// Every job runs and is stored (a new memo's first build).
    WriteOnly,
}

impl Mode {
    /// `off`, `use`, `verify=<share 0..1>`, `write-only`.
    pub fn parse(text: &str) -> Result<Self, String> {
        match text.trim() {
            "" | "off" => Ok(Mode::Off),
            "use" => Ok(Mode::Use),
            "write-only" => Ok(Mode::WriteOnly),
            other => {
                let share = other
                    .strip_prefix("verify=")
                    .and_then(|p| p.parse::<f64>().ok())
                    .filter(|p| (0.0..=1.0).contains(p))
                    .ok_or_else(|| format!("SRP_GRID_MEMO={other}: not off, use, verify=<0..1> or write-only"))?;
                Ok(Mode::Verify { per_million: (share * 1e6).round() as u32 })
            }
        }
    }
}

/// A floor named by what it is, not by its index: its cell and its height's bits. A column's floors have distinct heights
/// (its spans are merged), which [`StableIds::of`] checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StableId {
    pub cell: u32,
    pub height: u32,
}

/// The floors of a grid as it is at a site: index to [`StableId`] and back.
pub struct StableIds {
    ids: Vec<StableId>,
    nodes: HashMap<StableId, NodeId>,
}

impl StableIds {
    /// The grid's floors' ids; none when two floors of a cell share a height (then no floor has a stable name, and the memo is
    /// off for the site).
    pub fn of(grid: &WalkGrid) -> Option<Self> {
        let ids: Vec<StableId> =
            (0..grid.height.len()).map(|a| StableId { cell: grid.cell_of[a], height: grid.height[a].to_bits() }).collect();
        let mut nodes = HashMap::with_capacity(ids.len());
        for (a, &id) in ids.iter().enumerate() {
            if nodes.insert(id, a as NodeId).is_some() {
                return None;
            }
        }
        Some(Self { ids, nodes })
    }

    pub fn id(&self, node: NodeId) -> StableId {
        self.ids[node as usize]
    }

    pub fn node(&self, id: StableId) -> Option<NodeId> {
        self.nodes.get(&id).copied()
    }
}

/// What a context field gives its key: everything it holds that a job may read.
pub trait MemoInput {
    fn feed(&self, digest: &mut Digest128);
}

macro_rules! plain_input {
    ($($t:ty => |$v:ident, $d:ident| $body:expr;)*) => {
        $(impl MemoInput for $t {
            fn feed(&self, $d: &mut Digest128) {
                let $v = *self;
                $body
            }
        })*
    };
}

plain_input! {
    u8 => |v, d| d.u32(u32::from(v));
    u32 => |v, d| d.u32(v);
    u64 => |v, d| d.u64(v);
    u128 => |v, d| d.u128(v);
    usize => |v, d| d.u64(v as u64);
    bool => |v, d| d.u32(u32::from(v));
    f32 => |v, d| d.u32(v.to_bits());
    i32 => |v, d| d.u32(v as u32);
    i64 => |v, d| d.u64(v as u64);
}

impl<T: MemoInput> MemoInput for [T] {
    fn feed(&self, digest: &mut Digest128) {
        digest.u64(self.len() as u64);
        self.iter().for_each(|v| v.feed(digest));
    }
}

impl<T: MemoInput> MemoInput for Vec<T> {
    fn feed(&self, digest: &mut Digest128) {
        self.as_slice().feed(digest);
    }
}

impl<T: MemoInput> MemoInput for Option<T> {
    fn feed(&self, digest: &mut Digest128) {
        match self {
            None => digest.u32(0),
            Some(v) => {
                digest.u32(1);
                v.feed(digest);
            }
        }
    }
}

impl<T: MemoInput + ?Sized> MemoInput for &T {
    fn feed(&self, digest: &mut Digest128) {
        (**self).feed(digest);
    }
}

impl<A: MemoInput, B: MemoInput> MemoInput for (A, B) {
    fn feed(&self, digest: &mut Digest128) {
        self.0.feed(digest);
        self.1.feed(digest);
    }
}

/// [incremental grids PR 5] The flights' walk caps ([`crate::controller::jump::Kits`]): both, whole.
impl MemoInput for crate::controller::jump::Kits {
    fn feed(&self, digest: &mut Digest128) {
        digest.u32(self.body.to_bits());
        digest.u32(self.fastest.to_bits());
    }
}

impl MemoInput for StableId {
    fn feed(&self, digest: &mut Digest128) {
        digest.u32(self.cell);
        digest.u32(self.height);
    }
}

/// [incremental grids] Every field of the body, by name: written as a pattern with no `..`, so a field added to [`Body`] does
/// not compile until it is in the memo's keys (the grid key, [`crate::grid_key_with_links`], covers the switches and the values
/// it was made for; a memo key covers them all, the game data's [`Body::fastest_walk_cap`] too).
impl MemoInput for super::Body {
    fn feed(&self, digest: &mut Digest128) {
        let super::Body {
            step,
            stand_height,
            crouch_height,
            radius,
            min_ground_normal_y,
            max_drop,
            max_jump,
            drop_flight_mps,
            erosion,
            walk_off_lips,
            landing_carry,
            keep_last_resorts,
            crouch_only_floors,
            capsule_steps,
            drop_room,
            slip_landings,
            run_ups_after_erosion,
            steep_walk_base,
            pocket_exits_walled,
            press_window,
            exits_in_reach,
            gap_no_vaults,
            ramp_faces,
            client_controller,
            drop_room_walk_faces,
            narrow_doors,
            drop_check,
            walk_ceiling_stalls,
            rim_jumps,
            fastest_walk_cap,
            wall_held_tops,
            drop_lands,
            gap_flights,
            rest_floors,
            held_floors,
            walk_face_stands,
            wall_give_back,
            exe_collision,
            walk_start_clear,
            crack_bridges,
            start_witness,
            give_back_in_cell,
            fall_stops_on_solids,
            walk_every_link,
            jump_air_steps,
            share0_drop,
            rim_walk_on,
            walk_gait,
            press_rest_centre,
            exits_flown,
            jump_window_cut,
            jump_window_taught,
            window_leads_flown,
            drop_landings_flown,
            landing_walk_on,
        } = *self;
        digest.str(b"step");
        step.feed(digest);
        digest.str(b"stand_height");
        stand_height.feed(digest);
        digest.str(b"crouch_height");
        crouch_height.feed(digest);
        digest.str(b"radius");
        radius.feed(digest);
        digest.str(b"min_ground_normal_y");
        min_ground_normal_y.feed(digest);
        digest.str(b"max_drop");
        max_drop.feed(digest);
        digest.str(b"max_jump");
        max_jump.feed(digest);
        digest.str(b"drop_flight_mps");
        drop_flight_mps.feed(digest);
        digest.str(b"erosion");
        digest.str(format!("{erosion:?}").as_bytes());
        digest.str(b"walk_off_lips");
        walk_off_lips.feed(digest);
        digest.str(b"landing_carry");
        landing_carry.feed(digest);
        digest.str(b"keep_last_resorts");
        keep_last_resorts.feed(digest);
        digest.str(b"crouch_only_floors");
        crouch_only_floors.feed(digest);
        digest.str(b"capsule_steps");
        capsule_steps.feed(digest);
        digest.str(b"drop_room");
        drop_room.feed(digest);
        digest.str(b"slip_landings");
        slip_landings.feed(digest);
        digest.str(b"run_ups_after_erosion");
        run_ups_after_erosion.feed(digest);
        digest.str(b"steep_walk_base");
        steep_walk_base.feed(digest);
        digest.str(b"pocket_exits_walled");
        pocket_exits_walled.feed(digest);
        digest.str(b"press_window");
        press_window.feed(digest);
        digest.str(b"exits_in_reach");
        exits_in_reach.feed(digest);
        digest.str(b"gap_no_vaults");
        gap_no_vaults.feed(digest);
        digest.str(b"ramp_faces");
        ramp_faces.feed(digest);
        digest.str(b"client_controller");
        client_controller.feed(digest);
        digest.str(b"drop_room_walk_faces");
        drop_room_walk_faces.feed(digest);
        digest.str(b"narrow_doors");
        narrow_doors.feed(digest);
        digest.str(b"drop_check");
        drop_check.feed(digest);
        digest.str(b"walk_ceiling_stalls");
        walk_ceiling_stalls.feed(digest);
        digest.str(b"rim_jumps");
        rim_jumps.feed(digest);
        digest.str(b"fastest_walk_cap");
        fastest_walk_cap.feed(digest);
        digest.str(b"wall_held_tops");
        wall_held_tops.feed(digest);
        digest.str(b"drop_lands");
        drop_lands.feed(digest);
        digest.str(b"gap_flights");
        gap_flights.feed(digest);
        digest.str(b"rest_floors");
        rest_floors.feed(digest);
        digest.str(b"held_floors");
        held_floors.feed(digest);
        digest.str(b"walk_face_stands");
        walk_face_stands.feed(digest);
        digest.str(b"wall_give_back");
        wall_give_back.feed(digest);
        digest.str(b"exe_collision");
        exe_collision.feed(digest);
        digest.str(b"walk_start_clear");
        walk_start_clear.feed(digest);
        digest.str(b"crack_bridges");
        crack_bridges.feed(digest);
        digest.str(b"start_witness");
        start_witness.feed(digest);
        digest.str(b"give_back_in_cell");
        give_back_in_cell.feed(digest);
        digest.str(b"fall_stops_on_solids");
        fall_stops_on_solids.feed(digest);
        digest.str(b"walk_every_link");
        walk_every_link.feed(digest);
        digest.str(b"jump_air_steps");
        jump_air_steps.feed(digest);
        digest.str(b"share0_drop");
        share0_drop.feed(digest);
        digest.str(b"rim_walk_on");
        rim_walk_on.feed(digest);
        digest.str(b"walk_gait");
        walk_gait.feed(digest);
        digest.str(b"press_rest_centre");
        press_rest_centre.feed(digest);
        digest.str(b"exits_flown");
        exits_flown.feed(digest);
        digest.str(b"jump_window_cut");
        jump_window_cut.feed(digest);
        digest.str(b"jump_window_taught");
        jump_window_taught.feed(digest);
        digest.str(b"window_leads_flown");
        window_leads_flown.feed(digest);
        digest.str(b"drop_landings_flown");
        drop_landings_flown.feed(digest);
        digest.str(b"landing_walk_on");
        landing_walk_on.feed(digest);
    }
}

impl super::Body {
    /// [incremental grids] The field `name` of the body into a memo key, as the whole-body feed puts it ([`MemoInput`]): its name,
    /// then its value. The fields a site's key holds are its own (`mapdata-srchash`'s `site_body`: the fields its jobs name).
    /// Panics on a name the body has no field of.
    pub(crate) fn feed_field(&self, name: &str, digest: &mut Digest128) {
        let super::Body {
            step,
            stand_height,
            crouch_height,
            radius,
            min_ground_normal_y,
            max_drop,
            max_jump,
            drop_flight_mps,
            erosion,
            walk_off_lips,
            landing_carry,
            keep_last_resorts,
            crouch_only_floors,
            capsule_steps,
            drop_room,
            slip_landings,
            run_ups_after_erosion,
            steep_walk_base,
            pocket_exits_walled,
            press_window,
            exits_in_reach,
            gap_no_vaults,
            ramp_faces,
            client_controller,
            drop_room_walk_faces,
            narrow_doors,
            drop_check,
            walk_ceiling_stalls,
            rim_jumps,
            fastest_walk_cap,
            wall_held_tops,
            drop_lands,
            gap_flights,
            rest_floors,
            held_floors,
            walk_face_stands,
            wall_give_back,
            exe_collision,
            walk_start_clear,
            crack_bridges,
            start_witness,
            give_back_in_cell,
            fall_stops_on_solids,
            walk_every_link,
            jump_air_steps,
            share0_drop,
            rim_walk_on,
            walk_gait,
            press_rest_centre,
            exits_flown,
            jump_window_cut,
            jump_window_taught,
            window_leads_flown,
            drop_landings_flown,
            landing_walk_on,
        } = *self;
        digest.str(name.as_bytes());
        match name {
            "step" => step.feed(digest),
            "stand_height" => stand_height.feed(digest),
            "crouch_height" => crouch_height.feed(digest),
            "radius" => radius.feed(digest),
            "min_ground_normal_y" => min_ground_normal_y.feed(digest),
            "max_drop" => max_drop.feed(digest),
            "max_jump" => max_jump.feed(digest),
            "drop_flight_mps" => drop_flight_mps.feed(digest),
            "erosion" => digest.str(format!("{erosion:?}").as_bytes()),
            "walk_off_lips" => walk_off_lips.feed(digest),
            "landing_carry" => landing_carry.feed(digest),
            "keep_last_resorts" => keep_last_resorts.feed(digest),
            "crouch_only_floors" => crouch_only_floors.feed(digest),
            "capsule_steps" => capsule_steps.feed(digest),
            "drop_room" => drop_room.feed(digest),
            "slip_landings" => slip_landings.feed(digest),
            "run_ups_after_erosion" => run_ups_after_erosion.feed(digest),
            "steep_walk_base" => steep_walk_base.feed(digest),
            "pocket_exits_walled" => pocket_exits_walled.feed(digest),
            "press_window" => press_window.feed(digest),
            "exits_in_reach" => exits_in_reach.feed(digest),
            "gap_no_vaults" => gap_no_vaults.feed(digest),
            "ramp_faces" => ramp_faces.feed(digest),
            "client_controller" => client_controller.feed(digest),
            "drop_room_walk_faces" => drop_room_walk_faces.feed(digest),
            "narrow_doors" => narrow_doors.feed(digest),
            "drop_check" => drop_check.feed(digest),
            "walk_ceiling_stalls" => walk_ceiling_stalls.feed(digest),
            "rim_jumps" => rim_jumps.feed(digest),
            "fastest_walk_cap" => fastest_walk_cap.feed(digest),
            "wall_held_tops" => wall_held_tops.feed(digest),
            "drop_lands" => drop_lands.feed(digest),
            "gap_flights" => gap_flights.feed(digest),
            "rest_floors" => rest_floors.feed(digest),
            "held_floors" => held_floors.feed(digest),
            "walk_face_stands" => walk_face_stands.feed(digest),
            "wall_give_back" => wall_give_back.feed(digest),
            "exe_collision" => exe_collision.feed(digest),
            "walk_start_clear" => walk_start_clear.feed(digest),
            "crack_bridges" => crack_bridges.feed(digest),
            "start_witness" => start_witness.feed(digest),
            "give_back_in_cell" => give_back_in_cell.feed(digest),
            "fall_stops_on_solids" => fall_stops_on_solids.feed(digest),
            "walk_every_link" => walk_every_link.feed(digest),
            "jump_air_steps" => jump_air_steps.feed(digest),
            "share0_drop" => share0_drop.feed(digest),
            "rim_walk_on" => rim_walk_on.feed(digest),
            "walk_gait" => walk_gait.feed(digest),
            "press_rest_centre" => press_rest_centre.feed(digest),
            "exits_flown" => exits_flown.feed(digest),
            "jump_window_cut" => jump_window_cut.feed(digest),
            "jump_window_taught" => jump_window_taught.feed(digest),
            "window_leads_flown" => window_leads_flown.feed(digest),
            "drop_landings_flown" => drop_landings_flown.feed(digest),
            "landing_walk_on" => landing_walk_on.feed(digest),
            other => panic!("the body has no field `{other}` (mapdata-srchash's site_body)"),
        }
    }
}

/// A site's context: what its jobs read besides their item, each field hashed whole into every key of the site. Made by
/// [`memo_ctx!`] (which lists every field in the digest), so a field added later is in the key with no line to forget.
pub trait MemoCtx: Sync {
    fn feed(&self, digest: &mut Digest128);
    /// [read-set keys] The world its jobs query (a `through` field that is one, [`Through`]): the world in a job's read set. Its
    /// name is its own: `mapdata-srchash` resolves a method by its name alone, and every site's digest reaches this call.
    fn memo_world(&self) -> Option<&crate::controller::Collision>;
}

/// [read-set keys] A [`memo_ctx!`] `through` field's type: whether it is the world the site's jobs query ([`MemoCtx::world`]).
/// Every `through` type says (a new one does not compile until it does), so a world cannot be left out of the read sets.
pub trait Through {
    fn through_world(&self) -> Option<&crate::controller::Collision>;
}

impl Through for &crate::controller::Collision {
    fn through_world(&self) -> Option<&crate::controller::Collision> {
        Some(*self)
    }
}

impl Through for &WalkGrid {
    fn through_world(&self) -> Option<&crate::controller::Collision> {
        None
    }
}

impl Through for super::controlled::WalkStart {
    fn through_world(&self) -> Option<&crate::controller::Collision> {
        None
    }
}

impl Through for &crate::controller::tick::Settings {
    fn through_world(&self) -> Option<&crate::controller::Collision> {
        None
    }
}

/// A context struct and its [`MemoCtx`]: `memo_ctx! { pub struct RimCtx<'a> { kits: &'a Kits, leads: u32 } }`. Every field's
/// type implements [`MemoInput`] (it does not compile otherwise). The grid state a job reads is not a field: it is in the job's
/// read set ([`ReadSet`]).
///
/// [incremental grids PR 5] A second block, `through { grid: &'a WalkGrid, world: &'a Collision }`, declares the fields a job
/// reads only through what the key already holds, never hashed whole: the grid and the world (in the job's read set), the
/// body and the tick's settings (the memo's global inputs, [`Memo::new`]). Each such field is named in the struct's
/// declaration, so a reader sees what the key leaves to the read set and the global part.
#[macro_export]
macro_rules! memo_ctx {
    ($(#[$meta:meta])* $vis:vis struct $name:ident $(<$lt:lifetime>)? { $($fvis:vis $field:ident : $ty:ty),* $(,)? }) => {
        $crate::memo_ctx! { $(#[$meta])* $vis struct $name $(<$lt>)? { $($fvis $field: $ty),* } through {} }
    };
    ($(#[$meta:meta])* $vis:vis struct $name:ident $(<$lt:lifetime>)? { $($fvis:vis $field:ident : $ty:ty),* $(,)? }
        through { $($tvis:vis $through:ident : $tty:ty),* $(,)? }) => {
        $(#[$meta])*
        $vis struct $name $(<$lt>)? { $($fvis $field: $ty,)* $($tvis $through: $tty,)* }
        impl $(<$lt>)? $crate::grid::memo::MemoCtx for $name $(<$lt>)? {
            fn feed(&self, digest: &mut $crate::digest::Digest128) {
                $(
                    digest.str(stringify!($field).as_bytes());
                    $crate::grid::memo::MemoInput::feed(&self.$field, digest);
                )*
                // The fields read through the window and the global inputs: their names only.
                $(digest.str(stringify!($through).as_bytes());)*
            }
            fn memo_world(&self) -> Option<&$crate::controller::Collision> {
                let found: Option<&$crate::controller::Collision> = None;
                $(let found = found.or_else(|| $crate::grid::memo::Through::through_world(&self.$through));)*
                found
            }
        }
    };
}

/// A job's result as the memo stores it. A floor in it is stored as its [`StableId`] ([`Codec::node`]) and read back as the
/// grid's index of that floor at the site; one the grid does not have makes the read fail (`None`): a miss, counted as an error.
pub trait MemoCodec: Sized {
    /// The result type's tag in a segment's header: a segment of another type is left out.
    const TAG: u32;
    fn encode(&self, out: &mut Codec<'_>);
    fn decode(input: &mut Codec<'_>) -> Option<Self>;
}

/// The bytes of one result being written or read, with the site's floors for the indices in it.
pub struct Codec<'a> {
    ids: &'a StableIds,
    bytes: Vec<u8>,
    at: usize,
}

impl<'a> Codec<'a> {
    pub(in crate::grid) fn writer(ids: &'a StableIds) -> Self {
        Self { ids, bytes: Vec::new(), at: 0 }
    }

    pub(in crate::grid) fn reader(ids: &'a StableIds, bytes: &[u8]) -> Self {
        Self { ids, bytes: bytes.to_vec(), at: 0 }
    }

    pub fn put_u8(&mut self, v: u8) {
        self.bytes.push(v);
    }

    pub fn put_u32(&mut self, v: u32) {
        self.bytes.extend(v.to_le_bytes());
    }

    pub fn put_f32(&mut self, v: f32) {
        self.put_u32(v.to_bits());
    }

    /// A floor, as its stable id.
    pub fn put_node(&mut self, node: NodeId) {
        let id = self.ids.id(node);
        self.put_u32(id.cell);
        self.put_u32(id.height);
    }

    pub fn u8(&mut self) -> Option<u8> {
        let v = *self.bytes.get(self.at)?;
        self.at += 1;
        Some(v)
    }

    pub fn u32(&mut self) -> Option<u32> {
        let bytes = self.bytes.get(self.at..self.at + 4)?;
        self.at += 4;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    }

    pub fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }

    /// A floor stored by [`Self::put_node`], as this grid's index; none when the grid has no such floor.
    pub fn node(&mut self) -> Option<NodeId> {
        let cell = self.u32()?;
        let height = self.u32()?;
        self.ids.node(StableId { cell, height })
    }

    /// [incremental grids PR 5] The bytes written (a site's tests).
    #[cfg(test)]
    pub(in crate::grid) fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    pub(in crate::grid) fn done(&self) -> bool {
        self.at == self.bytes.len()
    }
}

impl MemoCodec for bool {
    const TAG: u32 = 1;
    fn encode(&self, out: &mut Codec<'_>) {
        out.put_u8(u8::from(*self));
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        match input.u8()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
}

impl<T: MemoCodec> MemoCodec for Option<T> {
    const TAG: u32 = 0x100 ^ T::TAG.rotate_left(8);
    fn encode(&self, out: &mut Codec<'_>) {
        match self {
            None => out.put_u8(0),
            Some(v) => {
                out.put_u8(1);
                v.encode(out);
            }
        }
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        match input.u8()? {
            0 => Some(None),
            1 => Some(Some(T::decode(input)?)),
            _ => None,
        }
    }
}

impl<T: MemoCodec> MemoCodec for Vec<T> {
    const TAG: u32 = 0x200 ^ T::TAG.rotate_left(8);
    fn encode(&self, out: &mut Codec<'_>) {
        out.put_u32(self.len() as u32);
        self.iter().for_each(|v| v.encode(out));
    }
    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        let n = input.u32()? as usize;
        (0..n).map(|_| T::decode(input)).collect()
    }
}

/// [incremental grids] A memo job's window: its box of cells grown by [`WORLD_MARGIN_M`] (x0, z0, x1, z1 of the map frame) in its
/// world. [read-set keys] Not in its key (the read set is): the box is the item's place ([`Placed`]). The default: the memo off.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Window {
    pub bound: Option<crate::controller::query_bound::WorldBox>,
}

/// [incremental grids] How far past its box of cells a job's window holds the world, m: the body's capsule (0.38 m) about its
/// feet, which the windows' reach bounds, the sweeps' pads and the casts' margins, with room.
pub const WORLD_MARGIN_M: f32 = 1.0;

/// [incremental grids] A memo job's item: the box its queries of the world stay in ([`Window::bound`]), checked as it runs
/// ([`Memo::run`]).
pub trait Placed {
    fn bound(&self) -> Option<crate::controller::query_bound::WorldBox>;
}

/// [incremental grids] Where a box of cells is in the map: the grid's frame ([`Self::window`]).
pub struct Windows {
    nx: usize,
    /// The grid's corner and cell, m.
    x0: f32,
    z0: f32,
    cell: f32,
}

impl Windows {
    /// The frame of `grid`.
    pub fn of_floors(grid: &WalkGrid) -> Self {
        Self { nx: grid.nx, x0: grid.x0, z0: grid.z0, cell: grid.cell }
    }

    /// [incremental grids] The window of the cells `i0..=i1`, `k0..=k1`: that box with [`WORLD_MARGIN_M`] about, in `world`.
    pub fn window(&self, world: &crate::controller::Collision, i0: i64, k0: i64, i1: i64, k1: i64) -> Window {
        let m = WORLD_MARGIN_M;
        let bound = [
            self.x0 + i0 as f32 * self.cell - m,
            self.z0 + k0 as f32 * self.cell - m,
            self.x0 + (i1 + 1) as f32 * self.cell + m,
            self.z0 + (k1 + 1) as f32 * self.cell + m,
        ];
        Window { bound: Some(crate::controller::query_bound::WorldBox { world: world.id(), area: bound }) }
    }

    /// [incremental grids] [`Self::window`] of the box of `radius` cells around a cell index.
    pub fn around_in(&self, world: &crate::controller::Collision, cell: usize, radius: i64) -> Window {
        let (i, k) = ((cell % self.nx.max(1)) as i64, (cell / self.nx.max(1)) as i64);
        self.window(world, i - radius, k - radius, i + radius, k + radius)
    }

    /// [incremental grids] [`Self::window`] of the smallest box holding the boxes of `radius` cells around each of `cells`.
    pub fn around_all(&self, world: &crate::controller::Collision, cells: impl IntoIterator<Item = usize>, radius: i64) -> Window {
        let w = self.nx.max(1);
        let (mut i0, mut k0, mut i1, mut k1) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
        for cell in cells {
            let (i, k) = ((cell % w) as i64, (cell / w) as i64);
            (i0, k0, i1, k1) = (i0.min(i - radius), k0.min(k - radius), i1.max(i + radius), k1.max(k + radius));
        }
        if i0 > i1 {
            return Window::default();
        }
        self.window(world, i0, k0, i1, k1)
    }
}

/// [memo windows in parallel] `window` of each of `items`, in order, on the machine's threads ([`super::controlled::parallel`]);
/// with no windows (the memo off) the default window of each. A window is its box only ([`Windows::window`]), so which thread
/// makes it changes nothing: the same windows as one loop made, in the same order. The sites' callers built them in a plain loop before, the memo build's largest serial part (level_08/day_4
/// with nothing changed: 368 s of 645 s outside `Memo::run`, which itself took 7 s).
#[track_caller]
pub fn windows_each<T: Sync>(windows: Option<&Windows>, items: &[T], window: impl Fn(&Windows, &T) -> Window + Sync) -> Vec<Window> {
    match windows {
        None => vec![Window::default(); items.len()],
        Some(w) => super::controlled::parallel(items, |item| window(w, item)),
    }
}

/// [read-set keys] A cell's floors as a read set holds them: their count, and each one's height, the lowest point of its `walk`
/// faces and its ceiling, as bits (0: no floor). Read whole: never inside a job ([`super::readset::Recorded::raw`]).
fn cell_state(grid: &WalkGrid, cell: usize) -> u128 {
    let (start, height, walk_low, ceiling) = (grid.start.raw(), grid.height.raw(), grid.walk_low.raw(), grid.ceiling.raw());
    let floors = start[cell] as usize..start[cell + 1] as usize;
    if floors.is_empty() {
        return 0;
    }
    let mut d = Digest128::default();
    d.u64(floors.len() as u64);
    for f in floors {
        d.u32(height[f].to_bits());
        d.u32(walk_low.get(f).copied().unwrap_or(height[f]).to_bits());
        d.u32(ceiling[f].to_bits());
    }
    d.finish()
}

/// [read-set keys] The floors of the cells `runs` names (first cell, count), each cell's [`cell_state`] with the runs: none where
/// a run is out of the grid.
fn floors_digest(runs: &[(u32, u32)], states: &[u128]) -> Option<u128> {
    let mut d = Digest128::default();
    d.u64(runs.len() as u64);
    for &(first, n) in runs {
        d.u32(first);
        d.u32(n);
        for cell in first as usize..first as usize + n as usize {
            d.u128(*states.get(cell)?);
        }
    }
    Some(d.finish())
}

/// [read-set keys] What a memo job read: the cells whose floors it read (and their floors' digest), and the box its queries of
/// the world covered (and the world there, in no order). A stored result is taken where this grid and world give the same
/// ([`Self::holds`]): a job given the same inputs gives the same answer.
///
/// - The floors: every read of a floor table by index is noted ([`super::readset`]), and a whole-table read inside a job is
///   refused, so the cells are all it read.
/// - The world: every query of it checks its box (`query_bound::check`; a kept answer replays its box), and the digest holds
///   every face and part a query in the box can meet ([`crate::controller::Collision::window_digest_set`]). In no order: the
///   queries offer faces and parts in their content's order, so a world reordered elsewhere gives the same answers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReadSet {
    /// The cells read, sorted, as runs: (first cell, count).
    runs: Vec<(u32, u32)>,
    /// [`floors_digest`] of them.
    floors: u128,
    /// The box the job's queries of the world covered, x0, z0, x1, z1 of the map frame; none: it queried none.
    area: Option<[f32; 4]>,
    /// The world in that box ([`crate::controller::Collision::window_digest_set`]); 0 without a box.
    world: u128,
}

impl ReadSet {
    /// The read set of a job that read `reads` of `grid` (whose cells' states are `states`) and covered `area` of `world`.
    fn of(
        grid: &WalkGrid,
        states: &[u128],
        world: Option<&crate::controller::Collision>,
        reads: &super::readset::Reads,
        area: Option<[f32; 4]>,
    ) -> Self {
        let cell_of = grid.cell_of.raw();
        // A node read names its cell (a read past a table's end is refused inside a job: `Recorded::get`). A `start[i]` read names
        // cells `i - 1` and `i`: it ends the one's floors and begins the other's.
        let ncells = states.len() as u32;
        let mut cells: Vec<u32> = reads.nodes.iter().map(|&n| cell_of[n as usize]).collect();
        for &i in &reads.cells {
            if i > 0 && i - 1 < ncells {
                cells.push(i - 1);
            }
            if i < ncells {
                cells.push(i);
            }
        }
        cells.sort_unstable();
        cells.dedup();
        let mut runs: Vec<(u32, u32)> = Vec::new();
        for c in cells {
            match runs.last_mut() {
                Some((first, n)) if *first + *n == c => *n += 1,
                _ => runs.push((c, 1)),
            }
        }
        let floors = floors_digest(&runs, states).expect("the cells read are the grid's");
        let world = match (area, world) {
            (Some(b), Some(w)) => crate::controller::Collision::window_digest_set(w, b),
            _ => 0,
        };
        Self { runs, floors, area, world }
    }

    /// Whether this grid (its cells' states) and `world` give the same read set: the same floors in its cells, the same world in
    /// its box.
    fn holds(&self, states: &[u128], world: Option<&crate::controller::Collision>) -> bool {
        floors_digest(&self.runs, states) == Some(self.floors)
            && match (self.area, world) {
                (None, _) => true,
                (Some(b), Some(w)) => crate::controller::Collision::window_digest_set(w, b) == self.world,
                (Some(_), None) => false,
            }
    }

    fn encode(&self, out: &mut Codec<'_>) {
        out.put_u32(self.runs.len() as u32);
        for &(first, n) in &self.runs {
            out.put_u32(first);
            out.put_u32(n);
        }
        put_u128(out, self.floors);
        match self.area {
            None => out.put_u8(0),
            Some(b) => {
                out.put_u8(1);
                b.iter().for_each(|&v| out.put_f32(v));
            }
        }
        put_u128(out, self.world);
    }

    fn decode(input: &mut Codec<'_>) -> Option<Self> {
        let n = input.u32()? as usize;
        let runs = (0..n).map(|_| Some((input.u32()?, input.u32()?))).collect::<Option<Vec<_>>>()?;
        let floors = get_u128(input)?;
        let area = match input.u8()? {
            0 => None,
            1 => Some([input.f32()?, input.f32()?, input.f32()?, input.f32()?]),
            _ => return None,
        };
        let world = get_u128(input)?;
        Some(Self { runs, floors, area, world })
    }
}

/// [tie-safe] The tie rule's counts of a job's plays (`controller::ties::grown_since`), stored beside its result: a build that
/// takes the result adds them to its own, as the job's run would have. The sites with a count only: how many, then each
/// site's number and its three counts.
fn put_tally(out: &mut Codec<'_>, tally: &crate::controller::ties::Counts) {
    let tally_rows: Vec<(usize, &[u64; 3])> = tally.iter().enumerate().filter(|(_, c)| **c != [0; 3]).collect();
    out.put_u8(tally_rows.len() as u8);
    for (site_at, c) in tally_rows {
        out.put_u8(site_at as u8);
        c.iter().for_each(|&v| put_count(out, v));
    }
}

fn get_tally(input: &mut Codec<'_>) -> Option<crate::controller::ties::Counts> {
    let mut tally: crate::controller::ties::Counts = Default::default();
    for _ in 0..input.u8()? {
        let tally_row = tally.get_mut(input.u8()? as usize)?;
        *tally_row = [get_count(input)?, get_count(input)?, get_count(input)?];
    }
    Some(tally)
}

/// A count in 7-bit groups, the low ones first, the last with its top bit clear.
fn put_count(out: &mut Codec<'_>, mut v: u64) {
    while v >= 0x80 {
        out.put_u8(v as u8 | 0x80);
        v >>= 7;
    }
    out.put_u8(v as u8);
}

fn get_count(input: &mut Codec<'_>) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let b = input.u8()?;
        v |= u64::from(b & 0x7f) << shift;
        if b < 0x80 {
            return Some(v);
        }
    }
    None
}

fn put_u128(out: &mut Codec<'_>, v: u128) {
    for k in 0..4 {
        out.put_u32((v >> (32 * k)) as u32);
    }
}

fn get_u128(input: &mut Codec<'_>) -> Option<u128> {
    let mut v = 0u128;
    for k in 0..4 {
        v |= u128::from(input.u32()?) << (32 * k);
    }
    Some(v)
}

/// A site: its id (fixed, one a call: `"rim.line"`) and the digest of its job's source (`mapdata::source`).
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub id: &'static str,
    pub source: u128,
}

/// Why the memo is off at a site that runs with a memo on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Off {
    /// The grid has no stable floor names ([`StableIds::of`]).
    NoStableIds,
    /// [incremental grids] A table the build fills only when it packs the grid holds something
    /// ([`WalkGrid::memo_packed_filled`]): a site run on a built grid. Such a table is made from the whole map's geometry, which
    /// no key holds (a job's read set holds only the geometry its queries met), so no stored result can be trusted there.
    PackedFilled(&'static str),
}

/// One site's counts in a build, for the log.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SiteStats {
    pub site: &'static str,
    pub items: usize,
    pub hits: usize,
    pub misses: usize,
    /// Hits run again and found equal ([`Mode::Verify`]).
    pub verified: usize,
    /// Stored results that named a floor the grid does not have, or did not read back: run as misses.
    pub errors: usize,
    /// Results written (a new segment), and its bytes.
    pub written: usize,
    pub bytes: u64,
    /// Entries the site's segments held, and the segments left out (bad end, another version or type).
    pub loaded: usize,
    pub segments_refused: usize,
    /// Off for this site, and why: its jobs ran, nothing was read or written.
    pub off: Option<Off>,
    /// [incremental grids] Its keys hold the whole body, not only the fields its jobs name ([`crate::source::site_body`]).
    pub whole_body: bool,
}

/// A build's memo: its mode, its folder, the inputs every site reads whole, and each site's counts.
pub struct Memo {
    mode: Mode,
    dir: PathBuf,
    global: u128,
    pub stats: Vec<SiteStats>,
}

impl Memo {
    /// The memo of the map whose segments are in `dir` (made when missing), `global` the digest of what every job reads whole
    /// (the world, the body, the tick's settings).
    pub fn new(mode: Mode, dir: PathBuf, global: u128) -> Self {
        Self { mode, dir, global, stats: Vec::new() }
    }

    /// No memo: every site runs `parallel` itself ([`Mode::Off`]), a build as it was.
    pub fn off() -> Self {
        Self::new(Mode::Off, PathBuf::new(), 0)
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// `job` over `items` on the machine's threads ([`super::controlled::parallel`]), each result taken from the memo where its key
    /// is there and its read set still holds ([`ReadSet`]). `key` gives an item's own part of its key (the item in stable form).
    /// With [`Mode::Off`], a grid with no stable floor names, or a grid whose packed tables hold something ([`Off`]), `parallel`
    /// itself.
    #[track_caller]
    #[allow(clippy::too_many_arguments)]
    pub fn run<C, T, R>(
        &mut self,
        site: Site,
        grid: &WalkGrid,
        ctx: &C,
        items: &[T],
        key: fn(&C, &StableIds, &T) -> u128,
        job: fn(&C, &T) -> R,
    ) -> Vec<R>
    where
        C: MemoCtx,
        T: Sync,
        R: MemoCodec + Send + Sync + Default + Clone,
        T: Placed,
    {
        let stats = SiteStats { site: site.id, items: items.len(), ..SiteStats::default() };
        // [builder profile] The site's name on its `parallel` calls' rows (`SRP_GRID_PROFILE`).
        let profiled = super::profile::on();
        if profiled {
            super::profile::set_memo_site(site.id);
        }
        let out = self.run_site(site, grid, ctx, items, key, job, stats);
        if profiled {
            super::profile::set_memo_site("");
        }
        out
    }

    /// [`Self::run`], the site's name set.
    #[track_caller]
    #[allow(clippy::too_many_arguments)]
    fn run_site<C, T, R>(
        &mut self,
        site: Site,
        grid: &WalkGrid,
        ctx: &C,
        items: &[T],
        key: fn(&C, &StableIds, &T) -> u128,
        job: fn(&C, &T) -> R,
        mut stats: SiteStats,
    ) -> Vec<R>
    where
        C: MemoCtx,
        T: Sync,
        R: MemoCodec + Send + Sync + Default + Clone,
        T: Placed,
    {
        let ids = match (self.mode, grid.memo_packed_filled(), StableIds::of(grid)) {
            (Mode::Off, _, _) => None,
            (_, Some(filled_table), _) => {
                stats.off = Some(Off::PackedFilled(filled_table));
                None
            }
            (_, None, None) => {
                stats.off = Some(Off::NoStableIds);
                None
            }
            (_, None, Some(ids)) => Some(ids),
        };
        let Some(ids) = ids else {
            stats.misses = items.len();
            self.stats.push(stats);
            // [srchash oracle] The site's jobs, for the coverage check of its digest (`crate::coverage`).
            return crate::coverage::window(site.id, || super::controlled::parallel(items, |item| job(ctx, item)));
        };
        // The site's part of every key.
        let mut head = Digest128::default();
        head.str(site.id.as_bytes());
        head.u128(site.source);
        head.u128(self.global);
        // [incremental grids] The body's fields the site's jobs name ([`crate::source::site_body`]), or the whole body where they
        // read a grid table no window holds (the packed tables are empty here: a filled one turned the memo off above); the fastest
        // kit's walk cap as the grid body's (a site that flies it has it in its context).
        let body = super::Body { fastest_walk_cap: crate::controller::jump::WALK_CAP_MS, ..grid.body };
        head.str(b"body");
        match crate::source::site_body(site.id) {
            Some(names) => names.iter().for_each(|name| body.feed_field(name, &mut head)),
            None => {
                stats.whole_body = true;
                body.feed(&mut head);
            }
        }
        ctx.feed(&mut head);
        // [read-set keys] The grid's frame: a read set names its cells by index.
        head.str(b"frame");
        for v in [grid.x0, grid.z0, grid.cell] {
            head.u32(v.to_bits());
        }
        head.u64(grid.nx as u64);
        head.u64(grid.nz as u64);
        let head = head.finish();
        // [read-set keys] Each item's key: the site's part and the item's own (its key function's). What the job reads of the
        // grid and the world is not in it: each stored result holds its job's read set ([`ReadSet`]), and a stored result is taken
        // only where this grid and world still give that read set.
        let keys: Vec<u128> = super::controlled::parallel(items, |item| {
            let mut d = Digest128::default();
            d.u128(head);
            d.u128(key(ctx, &ids, item));
            d.finish()
        });
        let world = MemoCtx::memo_world(ctx);
        let stored = if self.mode == Mode::WriteOnly { HashMap::new() } else { self.load(site.id, R::TAG, &mut stats) };
        // Each cell's floors digested once ([`cell_state`]): the read sets' floors are checked and made against them.
        let states: Vec<u128> = super::controlled::parallel(&(0..grid.nx * grid.nz).collect::<Vec<_>>(), |&cell| cell_state(grid, cell));
        // Each item: the newest stored result whose read set this grid and world still give, or none (a miss); and whether that
        // result failed to read back (an error: it names a floor this grid does not have). [tie-safe] With the tie rule's counts of
        // the job that made it.
        type Taken<R> = (Option<(R, crate::controller::ties::Counts)>, bool);
        let found: Vec<Taken<R>> = super::controlled::parallel(&(0..items.len()).collect::<Vec<_>>(), |&at| {
            for bytes in stored.get(&keys[at]).into_iter().flatten() {
                let mut input = Codec::reader(&ids, bytes);
                let Some(read_set) = ReadSet::decode(&mut input) else { continue };
                if ReadSet::holds(&read_set, &states, world) {
                    let tally = get_tally(&mut input);
                    let result = tally.and_then(|t| Some((R::decode(&mut input)?, t))).filter(|_| input.done());
                    let failed = result.is_none();
                    return (result, failed);
                }
            }
            (None, false)
        });
        drop(stored);
        let verify = |key: u128| match self.mode {
            Mode::Verify { per_million } => (key % 1_000_000) < u128::from(per_million),
            _ => false,
        };
        let todo: Vec<usize> = (0..items.len()).filter(|&at| found[at].0.is_none() || verify(keys[at])).collect();
        // [read-set keys] Each job run with what it reads recorded: the floors by index (`readset::Recording`) and the world by
        // the box its queries covered (`query_bound::recorded`; a kept answer it takes replays its own box there).
        // [tie-safe] And with the tie rule's counts of its plays: what the thread's counts grow by while it runs.
        let ran: Vec<(R, ReadSet, crate::controller::ties::Counts)> = super::controlled::parallel(&todo, |&at| {
            let tally_before = crate::controller::ties::standing();
            let recording = super::readset::Recording::begin();
            let (run, area) = match world {
                Some(w) => crate::controller::query_bound::recorded(crate::controller::Collision::id(w), || job(ctx, &items[at])),
                None => (job(ctx, &items[at]), None),
            };
            let noted = super::readset::Recording::end(recording);
            (run, ReadSet::of(grid, &states, world, &noted, area), crate::controller::ties::grown_since(tally_before))
        });
        // [builder profile] The `parallel` call that ran the jobs, for `memo.tsv`.
        let ran_call = super::profile::last_call();
        let mut out: Vec<R> = Vec::with_capacity(items.len());
        let mut fresh: Vec<(u128, Vec<u8>)> = Vec::new();
        let mut ran = todo.iter().copied().zip(ran).peekable();
        // [tie-safe] The counts of the jobs taken and not run, for this thread's (the build's: its workers' reach it as they end).
        let mut taken_tally: crate::controller::ties::Counts = Default::default();
        for (at, (hit, failed)) in found.into_iter().enumerate() {
            let run = ran.next_if(|(r, _)| *r == at).map(|(_, run)| run);
            let encode = |r: &R| {
                let mut w = Codec::writer(&ids);
                r.encode(&mut w);
                w.bytes
            };
            match (hit, run) {
                (Some((hit, hit_tally)), Some((run, _, run_tally))) => {
                    let (a, b) = (encode(&hit), encode(&run));
                    assert!(
                        hit_tally == run_tally,
                        "memo: VERIFY FAILED at site {}: item {at}, key {:032x}: the stored tie counts are not the job's",
                        site.id,
                        keys[at]
                    );
                    assert!(
                        a == b,
                        "memo: VERIFY FAILED at site {}: item {at}, key {:032x}: the stored result is not the job's (stored {} bytes, \
                         ran {} bytes)",
                        site.id,
                        keys[at],
                        a.len(),
                        b.len()
                    );
                    stats.hits += 1;
                    stats.verified += 1;
                    out.push(run);
                }
                (Some((hit, hit_tally)), None) => {
                    stats.hits += 1;
                    for (t, c) in taken_tally.iter_mut().zip(hit_tally) {
                        t.iter_mut().zip(c).for_each(|(t, c)| *t += c);
                    }
                    out.push(hit);
                }
                (None, Some((run, read_set, run_tally))) => {
                    stats.misses += 1;
                    stats.errors += usize::from(failed);
                    let mut w = Codec::writer(&ids);
                    ReadSet::encode(&read_set, &mut w);
                    put_tally(&mut w, &run_tally);
                    run.encode(&mut w);
                    fresh.push((keys[at], w.bytes));
                    out.push(run);
                }
                (None, None) => unreachable!("a miss is run"),
            }
        }
        crate::controller::ties::add_counts(taken_tally);
        if super::profile::on() {
            Self::profile_rows(site, ctx, &ids, items, key, &out, &todo, ran_call);
        }
        if !fresh.is_empty() {
            match self.write(site.id, R::TAG, &fresh) {
                Ok(bytes) => {
                    stats.written = fresh.len();
                    stats.bytes = bytes;
                }
                Err(why) => {
                    eprintln!(
                        "memo: ERROR site {} in {}: a segment not written ({why}); this build ran its misses",
                        site.id,
                        self.dir.display()
                    );
                }
            }
        }
        if stats.errors > 0 {
            eprintln!(
                "memo: ERROR site {} in {}: {} stored results named a floor this grid does not have or did not read back (a key \
                 that misses an input?)",
                site.id,
                self.dir.display(),
                stats.errors
            );
        }
        self.stats.push(stats);
        out
    }

    /// [builder profile] Each item's `memo.tsv` row: the `parallel` call that ran it (none: a hit) and its index there, its key
    /// without the memo's global part (the site, its source, the context, the item), and its result's digest and size.
    #[allow(clippy::too_many_arguments)]
    fn profile_rows<C: MemoCtx, T: Sync, R: MemoCodec + Sync>(
        site: Site,
        ctx: &C,
        ids: &StableIds,
        items: &[T],
        key: fn(&C, &StableIds, &T) -> u128,
        out: &[R],
        todo: &[usize],
        ran_call: u64,
    ) {
        let mut head = Digest128::default();
        head.str(site.id.as_bytes());
        head.u128(site.source);
        ctx.feed(&mut head);
        let head = head.finish();
        let mut ran = vec![u64::MAX; items.len()];
        for (k, &at) in todo.iter().enumerate() {
            ran[at] = k as u64;
        }
        for (at, (item, r)) in items.iter().zip(out).enumerate() {
            let mut d = Digest128::default();
            d.u128(head);
            d.u128(key(ctx, ids, item));
            let mut w = Codec::writer(ids);
            r.encode(&mut w);
            let mut o = Digest128::default();
            o.bytes(&w.bytes);
            let (call, job) = if ran[at] == u64::MAX { (u64::MAX, u64::MAX) } else { (ran_call, ran[at]) };
            super::profile::row(
                "memo",
                format!("{}\t{}\t{}\t{:032x}\t{:032x}\t{}", call as i64, site.id, job as i64, d.finish(), o.finish(), w.bytes.len()),
            );
        }
        super::profile::flush();
    }

    /// The entries of the site's segments in the folder (a segment that does not check is left out whole).
    /// [read-set keys] The site's stored records by key, each key's newest first, at most [`CANDIDATES`] a key.
    fn load(&self, site: &str, tag: u32, stats: &mut SiteStats) -> HashMap<u128, Vec<Vec<u8>>> {
        let mut entries: HashMap<u128, Vec<Vec<u8>>> = HashMap::new();
        let Ok(dir) = std::fs::read_dir(&self.dir) else { return entries };
        let mut names: Vec<String> = dir
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| segment_of(n, site))
            .collect();
        names.sort();
        // [read-set keys] Segments of another format version: counted, one line for them all below.
        let mut other_version = 0usize;
        for name in names {
            match read_segment(&self.dir.join(&name), site, tag) {
                Err(why) if why.starts_with("version ") => {
                    stats.segments_refused += 1;
                    other_version += 1;
                }
                Ok(records) => {
                    stats.loaded += records.len();
                    for (key, bytes) in records {
                        entries.entry(key).or_default().push(bytes);
                    }
                }
                Err(why) => {
                    stats.segments_refused += 1;
                    eprintln!("memo: segment {name} left out ({why})");
                }
            }
        }
        if other_version > 0 {
            eprintln!("memo: site {site}: {other_version} segment(s) of another format version left out");
        }
        for records in entries.values_mut() {
            records.reverse();
            records.truncate(CANDIDATES);
        }
        entries
    }

    /// Writes a new segment of `records`; its bytes.
    fn write(&self, site: &str, tag: u32, records: &[(u128, Vec<u8>)]) -> Result<u64, String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let name = format!("{site}.{nanos:x}-{}.seg", std::process::id());
        let path = self.dir.join(&name);
        let part = self.dir.join(format!(".part-{name}"));
        let bytes = segment_bytes(site, tag, records);
        std::fs::File::create(&part)
            .and_then(|mut f| f.write_all(&bytes).and_then(|()| f.sync_all()))
            .and_then(|()| std::fs::rename(&part, &path))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(bytes.len() as u64)
    }

    /// The counts as a table for the log, one line a site.
    pub fn table(&self) -> String {
        let mut out = String::new();
        for s in &self.stats {
            let _ = writeln!(
                out,
                "memo {:?} site {:<24} items {:>9} hits {:>9} misses {:>9} verified {:>7} errors {} written {} ({} bytes) loaded {} \
                 segments refused {}{}{}",
                self.mode,
                s.site,
                s.items,
                s.hits,
                s.misses,
                s.verified,
                s.errors,
                s.written,
                s.bytes,
                s.loaded,
                s.segments_refused,
                match s.off {
                    None => String::new(),
                    Some(Off::NoStableIds) => " OFF (no stable floor names)".to_owned(),
                    Some(Off::PackedFilled(filled_table)) => format!(" OFF (packed table {filled_table} filled: the map's geometry, in no key)"),
                },
                if s.whole_body { " WHOLE BODY" } else { "" }
            );
        }
        out
    }
}

/// Whether `name` is a segment of `site` ([`Memo::write`]'s `<site>.<stamp>.seg`): its stamp holds no dot, so another site whose
/// name begins with this one's and a dot (`gap.clip.fast` of `gap.clip`) is not opened as this one's. The calls are plain
/// `str` methods whose names no item of mapdata has (`mapdata-srchash` resolves a call by its name alone).
fn segment_of(name: &str, site: &str) -> bool {
    let stamp = name.strip_prefix(site).and_then(|after| after.strip_prefix('.')).and_then(|after| after.strip_suffix(".seg"));
    matches!(stamp, Some(stamp) if stamp.chars().all(|c| c != '.'))
}

fn segment_bytes(site: &str, tag: u32, records: &[(u128, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(MAGIC);
    out.extend(VERSION.to_le_bytes());
    out.extend((site.len() as u32).to_le_bytes());
    out.extend(site.as_bytes());
    out.extend(tag.to_le_bytes());
    let mut digest = Digest128::default();
    for (key, bytes) in records {
        out.push(1);
        out.extend(key.to_le_bytes());
        out.extend((bytes.len() as u32).to_le_bytes());
        out.extend(bytes);
        digest.u128(*key);
        digest.str(bytes);
    }
    out.push(0);
    out.extend(END);
    out.extend((records.len() as u64).to_le_bytes());
    out.extend(digest.finish().to_le_bytes());
    out
}

fn read_segment(path: &Path, site: &str, tag: u32) -> Result<Vec<(u128, Vec<u8>)>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path).and_then(|mut f| f.read_to_end(&mut bytes)).map_err(|e| e.to_string())?;
    let mut at = 0usize;
    let mut take = |n: usize| -> Result<&[u8], String> {
        let piece = bytes.get(at..at + n).ok_or("the segment ends early")?;
        at += n;
        Ok(piece)
    };
    let u32_of = |b: &[u8]| u32::from_le_bytes(b.try_into().expect("4 bytes"));
    if take(8)? != MAGIC {
        return Err("not a memo segment".into());
    }
    let version = u32_of(take(4)?);
    if version != VERSION {
        return Err(format!("version {version}, not {VERSION}"));
    }
    let len = u32_of(take(4)?) as usize;
    if take(len)? != site.as_bytes() {
        return Err("another site's".into());
    }
    let found = u32_of(take(4)?);
    if found != tag {
        return Err(format!("result type {found:x}, not {tag:x}"));
    }
    let mut records = Vec::new();
    let mut digest = Digest128::default();
    loop {
        match take(1)? {
            [1] => {}
            [0] => break,
            _ => return Err("no record or end mark where one is".into()),
        }
        let key = u128::from_le_bytes(take(16)?.try_into().expect("16 bytes"));
        let n = u32_of(take(4)?) as usize;
        let value = take(n)?.to_vec();
        digest.u128(key);
        digest.str(&value);
        records.push((key, value));
    }
    if take(4)? != END {
        return Err("no end mark".into());
    }
    let count = u64::from_le_bytes(take(8)?.try_into().expect("8 bytes"));
    let stored = u128::from_le_bytes(take(16)?.try_into().expect("16 bytes"));
    if count != records.len() as u64 || stored != digest.finish() {
        return Err("its end does not check".into());
    }
    if at != bytes.len() {
        return Err("bytes after its end".into());
    }
    Ok(records)
}

#[cfg(test)]
mod tests;
