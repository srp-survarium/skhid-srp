//! A free-for-all's sides in the respawn rule (patch 142; docs/notes/ffa.md).
//! In a free-for-all srp gives each player a team of his own (4 + his
//! place); the game's two-team respawn code then needs two changes, each at a
//! site of sites_026g.tsv:
//!
//! - the respawn tick (`respawn.due_team`) puts each due player into his
//!   team's vector, and it has two: a player of his own side goes into the
//!   first (no player of team 0 is in such a match);
//! - the tick's selection (`respawn.select`) of that vector: [`RespawnSelect`],
//!   the team-2 group of points and the game's own clear test, one point at a
//!   time.
//!
//! The maps a free-for-all is played on have no resupply zones (content
//! edit no-ammo-crates-1): the zones' own code is the game's.
//!
//! Teams 0 and 1 keep the game's selection; patch 414 (spawn_clearance)
//! reads two of its steps: a point's test before the game's clear test
//! (`respawn.point_test`, [`PointTest`]) and the take of a shuffled
//! candidate (`respawn.point_take`, [`PointTake`]).
//!
//! Every field is fields_026g.tsv's, every function engine_026g.tsv's.

use super::context::{Context, Reg};
use super::hook::Thread;
use super::world::{floats, read, Places};
use crate::raw;

/// A player's side, from his profile's team: one of a match's two teams, or
/// a side of his own (any other value: srp's free-for-all teams).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Team(TwoTeams),
    Own(u32),
}

/// One of the two teams the game's team code knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TwoTeams {
    Zero,
    One,
}

impl Side {
    pub fn of(team: u32) -> Side {
        match team {
            0 => Side::Team(TwoTeams::Zero),
            1 => Side::Team(TwoTeams::One),
            own => Side::Own(own),
        }
    }

    /// The team value the game keeps.
    fn team(self) -> u32 {
        match self {
            Side::Team(TwoTeams::Zero) => 0,
            Side::Team(TwoTeams::One) => 1,
            Side::Own(team) => team,
        }
    }
}

/// The side of a live player.
///
/// # Safety
/// `player` is alive on the hook's thread.
unsafe fn side_of(player: raw::Player) -> Option<Side> {
    // SAFETY: the caller's: a live player and its match profile.
    unsafe { Some(Side::of(read(player.profile()?.team()))) }
}

/// The match's respawn rule, by its vtable; none in a match without one.
///
/// # Safety
/// `core` is the live world core of a hook.
unsafe fn respawn_rule(core: raw::CoreWorld) -> Option<raw::MatchRule> {
    // SAFETY: the core's rule vector and its rules live with the core.
    unsafe {
        let begin = core.rules_begin()?;
        let count = core.rules_end()?.index_from(begin)?;
        (0..count).filter_map(|n| begin.at(n).rule()).find(|rule| {
            let table = read(rule.vtable());
            table == raw::image::RESPAWN_RULE_VTABLE || table == raw::image::RESPAWN_CLIENT_RULE_VTABLE
        })
    }
}

/// The place's next spawn time (the respawn rule's, u32::MAX for none), none in a match without
/// a respawn rule.
///
/// # Safety
/// `core` is the live world core of a hook.
pub(super) unsafe fn respawn_time(core: raw::CoreWorld, place: u8) -> Option<u32> {
    // SAFETY: the caller's core; the respawn rule's array of a u32 a place (20).
    unsafe {
        let rule = respawn_rule(core)?;
        (place < 20).then(|| read(rule.respawn_times().add(usize::from(place))))
    }
}

/// Where a player of `side` can spawn: his team's group of points, or the team-2 group for a side
/// of his own ([`RespawnSelect`]); none in a match without a respawn rule.
///
/// # Safety
/// `core` is the live world core of a hook, alive while the points are read.
pub(super) unsafe fn points_of(core: raw::CoreWorld, side: Side) -> impl Iterator<Item = [f32; 3]> {
    // SAFETY: the caller's core; the respawn rule's three groups, each an inline array of its count.
    let group = unsafe {
        respawn_rule(core).and_then(|rule| {
            let (first, count) = match side {
                Side::Team(TwoTeams::Zero) => (rule.team_0_points(), rule.respawn0()),
                Side::Team(TwoTeams::One) => (rule.team_1_points(), rule.respawn1()),
                Side::Own(_) => (rule.team_2_points(), rule.respawn2()),
            };
            Some((first?, read(count) as usize))
        })
    };
    group.into_iter().flat_map(|(first, count)| {
        // SAFETY: a point of the group, alive with the rule.
        (0..count).map(move |i| unsafe { floats::<3>(first.at(i).position()) })
    })
}

/// At `respawn.due_team`: the due player's side (EAX, his team).
pub fn due_side(ctx: &Context<'_>) -> Side {
    // SAFETY: the context is this site's: EAX the team just read.
    Side::of(unsafe { raw::site::respawn_due_team::team(ctx) })
}

/// At `respawn.due_team`: the player goes into the first of the tick's two
/// vectors (EAX 0, which the replayed `lea` multiplies into its offset).
pub fn into_first_vector(ctx: &mut Context<'_>) {
    ctx.set_reg(Reg::Eax, 0);
}

/// A player of the due vector: his place and side (the crate `ffa-spawn`'s,
/// which chooses his point).
pub type Due = ffa_spawn::Due<Side>;

/// A point of the team-2 group (the crate `ffa-spawn`'s).
pub use ffa_spawn::Point;

/// An index of the team-2 group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointIndex(usize);

impl PointIndex {
    pub fn get(self) -> usize {
        self.0
    }
}

/// select_respawn_points at `respawn.select`: one team vector's due players,
/// the living ones, the rule's team-2 group, the vector of chosen points.
pub struct RespawnSelect<'t> {
    rule: raw::PlayerRespawnRuleBase,
    frame: raw::RespawnSelectFrame,
    _thread: &'t Thread,
}

impl<'t> RespawnSelect<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<RespawnSelect<'t>> {
        use raw::site::respawn_select as site;
        // SAFETY: the context is this site's: ECX the rule, EBP the frame of
        // its select_respawn_points, alive while it runs on the game's thread.
        let (rule, frame) = unsafe { (site::rule(ctx)?, site::frame(ctx)?) };
        Some(RespawnSelect { rule, frame, _thread: ctx.thread() })
    }

    /// The tick's time, ms.
    pub fn time(&self) -> u32 {
        // SAFETY: the frame's argument, alive for the hook.
        unsafe { read(self.frame.time()) }
    }

    /// The due players, in the vector's order (the tick spawns the first as
    /// many as points are chosen, in that order).
    pub fn due(&self) -> impl Iterator<Item = Due> + '_ {
        // SAFETY: the frame's due vector, its begin..end players alive for
        // the hook (the tick holds a reference on each).
        let (first, count) = unsafe {
            match self.frame.due() {
                Some(due) => match (due.begin(), due.end()) {
                    (Some(first), Some(end)) => (Some(first), end.index_from(first).unwrap_or(0)),
                    _ => (None, 0),
                },
                None => (None, 0),
            }
        };
        first.into_iter().flat_map(move |first| {
            (0..count).filter_map(move |i| {
                // SAFETY: i is under the vector's count; the player is alive.
                unsafe {
                    let player = first.at(i).player()?;
                    Some(Due { place: read(player.place()), side: side_of(player)? })
                }
            })
        })
    }

    /// Where each living player stands, in the vector's order: the
    /// translation of his simulated transform (+43Ch), which the game's own
    /// clear test measures from (0x2F483A: the transform his collision
    /// object gives, 0x1F17C0, its +30h).
    pub fn living(&self) -> impl Iterator<Item = [f32; 3]> + '_ {
        standing(self.frame, self._thread)
    }

    /// The places in the match now: the bits of the world core the tick
    /// asks each place's player of (core_active_player 0x2D0AB0), the
    /// world's, so every game counts alike. None without a core.
    pub fn places_in_match(&self) -> Option<Places> {
        // SAFETY: the rule's world core, alive for the hook; a plain value of it.
        unsafe { Some(Places(read(self.rule.core()?.active_places()))) }
    }

    /// The team-2 group's size.
    pub fn point_count(&self) -> usize {
        // SAFETY: the rule's count, alive for the hook.
        let count = unsafe { read(self.rule.team_2_count()) } as usize;
        // SAFETY: as above, its array.
        if unsafe { self.rule.team_2_points() }.is_some() { count } else { 0 }
    }

    fn native(&self, index: PointIndex) -> Option<raw::RespawnPointCore> {
        (index.0 < self.point_count()).then_some(())?;
        // SAFETY: the rule's inline array of point_count points; the index is under it.
        unsafe { Some(self.rule.team_2_points()?.at(index.0)) }
    }

    /// The `index`th point of the team-2 group (None past the group).
    pub fn point(&self, index: usize) -> Option<(PointIndex, Point)> {
        let at = PointIndex(index);
        let point = self.native(at)?;
        // SAFETY: a point of the rule's group, alive for the hook.
        let (position, enemy_radius) = unsafe { (floats::<3>(point.position()), read(point.enemy_radius())) };
        Some((at, Point { position, enemy_radius }))
    }

    /// The game's own test (0x2F4800): no living player of `side` nearer than
    /// the point's ally radius and none of another side nearer than its enemy
    /// radius.
    pub fn is_clear(&self, index: PointIndex, side: Side) -> bool {
        let Some(point) = self.native(index) else { return false };
        // SAFETY: a point of the group and the frame's living players, alive
        // for the hook; the function only reads them.
        unsafe { raw::engine_respawn_point_clear(Some(point), side.team(), self.frame.living()) != 0 }
    }

    /// The next due player's point: pushed onto the chosen vector, which
    /// holds as many as the due vector (both the tick's, room for 20).
    pub fn choose(&mut self, index: PointIndex) {
        let Some(point) = self.native(index) else { return };
        let mut chosen = Some(point);
        // SAFETY: the frame's chosen vector, alive for the hook; push_back
        // copies the pointer from our local.
        unsafe { raw::engine_respawn_points_push(self.frame.chosen(), &mut chosen) }
    }
}

/// Where each player of a select's living vector stands, in the vector's
/// order: the translation of his simulated transform (+43Ch), which the
/// game's own clear test measures from (0x2F483A: the transform his
/// collision object gives, 0x1F17C0, its +30h). The vector is every place's
/// player in the world (+33Fh) but the ones due at this tick, the dead in
/// the world too (the tick 0x3168D9).
fn standing<'t>(frame: raw::RespawnSelectFrame, _thread: &'t Thread) -> impl Iterator<Item = [f32; 3]> + 't {
    // SAFETY: the frame's living vector, its begin..end players alive for
    // the hook (the tick holds a reference on each).
    let (first, count) = unsafe {
        match frame.living() {
            Some(living) => match (living.begin(), living.end()) {
                (Some(first), Some(end)) => (Some(first), end.index_from(first).unwrap_or(0)),
                _ => (None, 0),
            },
            None => (None, 0),
        }
    };
    first.into_iter().flat_map(move |first| {
        (0..count).filter_map(move |i| {
            // SAFETY: i is under the vector's count; the player is alive.
            unsafe { Some(floats::<3>(first.at(i).player()?.feet())) }
        })
    })
}

/// A point's position.
fn position_of(point: raw::RespawnPointCore, _thread: &Thread) -> [f32; 3] {
    // SAFETY: a point of the rule's groups, alive with the rule.
    unsafe { floats::<3>(point.position()) }
}

/// At `respawn.point_test` (select_respawn_points of team 0 or 1, a point
/// its zone checkers did not refuse, before the game's clear test 0x2F4800):
/// the point and where the tick's living players stand.
pub struct PointTest<'t> {
    point: raw::RespawnPointCore,
    frame: raw::RespawnSelectFrame,
    thread: &'t Thread,
}

impl<'t> PointTest<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<PointTest<'t>> {
        use raw::site::respawn_point_test as site;
        // SAFETY: the context is this site's: ESI the point of the group the
        // select walks, EBP the frame of its select_respawn_points, alive
        // while it runs on the game's thread.
        let (point, frame) = unsafe { (site::point(ctx)?, site::frame(ctx)?) };
        Some(PointTest { point, frame, thread: ctx.thread() })
    }

    pub fn position(&self) -> [f32; 3] {
        position_of(self.point, self.thread)
    }

    /// Where each body the game's clear test measures stands.
    pub fn bodies(&self) -> impl Iterator<Item = [f32; 3]> + 't {
        standing(self.frame, self.thread)
    }
}

/// At `respawn.point_take` (select_respawn_points of team 0 or 1, about to
/// push its next candidate onto the chosen vector): the candidate and the
/// points chosen before it at this select.
pub struct PointTake<'t> {
    point: raw::RespawnPointCore,
    frame: raw::RespawnSelectFrame,
    thread: &'t Thread,
}

impl<'t> PointTake<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<PointTake<'t>> {
        use raw::site::respawn_point_take as site;
        // SAFETY: the context is this site's: EAX the candidate (a point of
        // the group), EBP the frame of its select_respawn_points, alive while
        // it runs on the game's thread.
        let (point, frame) = unsafe { (site::point(ctx)?, site::frame(ctx)?) };
        Some(PointTake { point, frame, thread: ctx.thread() })
    }

    pub fn position(&self) -> [f32; 3] {
        position_of(self.point, self.thread)
    }

    /// The positions of the points already on the chosen vector.
    pub fn chosen(&self) -> impl Iterator<Item = [f32; 3]> + 't {
        let thread = self.thread;
        // SAFETY: the frame's chosen vector, its begin..end the points
        // push_back put there at this select, alive with the rule.
        let (first, count) = unsafe {
            match self.frame.chosen() {
                Some(chosen) => match (chosen.begin(), chosen.end()) {
                    (Some(first), Some(end)) => (Some(first), end.index_from(first).unwrap_or(0)),
                    _ => (None, 0),
                },
                None => (None, 0),
            }
        };
        first.into_iter().flat_map(move |first| {
            (0..count).filter_map(move |i| {
                // SAFETY: i is under the vector's count; the slot holds a point of the group.
                let point = unsafe { first.at(i).point()? };
                Some(position_of(point, thread))
            })
        })
    }
}

/// At `respawn.save` (player_respawn_rule_core::serialize's end, after the
/// rule's own bytes): `bytes` after them, with the game's byte writer.
pub fn save(ctx: &Context<'_>, bytes: &[u8]) {
    // SAFETY: the serialize's live writer (its argument, EBX).
    if let Some(writer) = unsafe { raw::site::respawn_save::writer(ctx) } {
        super::carry_runtime::write_bytes(writer, bytes);
    }
}

/// At `respawn.load` (player_respawn_rule_core::deserialize's end, after
/// the rule's own bytes): the next `N` bytes, the reader past them; None
/// (the reader as it was) when its stream has fewer.
pub fn load<const N: usize>(ctx: &Context<'_>) -> Option<[u8; N]> {
    // SAFETY: the deserialize's live reader (its argument, ESI).
    super::carry_runtime::read_bytes(unsafe { raw::site::respawn_load::reader(ctx) }?)
}

/// At `respawn.entered` (the rule's on_player_entered_match, a tick's
/// entry of the place, every game at the same tick): the place.
pub fn entered(ctx: &Context<'_>) -> Option<srp_validate::Place> {
    // SAFETY: the entry's stack, its first argument the place.
    srp_validate::Place::new(unsafe { read(raw::site::respawn_entered::frame(ctx)?.place()) })
}

/// At `respawn.event`: whose player the hit of this step killed; none for another event.
pub fn killed(ctx: &Context<'_>) -> Option<srp_validate::Place> {
    /// on_event's number of a kill.
    const KILL: u32 = 1;
    // SAFETY: the handler's stack, its first argument the event's number and its second that event's
    // data, which for a kill name the places.
    let victim = unsafe {
        let frame = raw::site::respawn_event::frame(ctx)?;
        (read(frame.kind()) == KILL).then_some(())?;
        read(frame.data()?.victim())
    };
    srp_validate::Place::new(victim)
}

/// A place's kits, and so the values of a kit choice.
const KITS: usize = 3;
/// A place's kit choices are fewer than this: its list's nodes come from a pool of 128.
const MOST_CHOICES: usize = 256;

/// At `respawn.entered`: the kit the place chose last becomes its next one, which the tick's spawn
/// takes (0x316DDA). The choice is the newest of its list at or before the entry that names a kit
/// it has; its own tick (apply_profile_input 0x321790) reads the same list by the same rule, but
/// only after the respawn rule, and not while the place is out of the match. With no such choice
/// the next kit stays. The kit taken, if any.
pub fn take_chosen_kit(ctx: &Context<'_>) -> Option<u8> {
    use raw::site::respawn_entered as site;
    let place = usize::from(entered(ctx)?.get());
    // SAFETY: the entry's live rule and its core; the core's places vector, bounded by its end; the
    // place's list, its nodes linked from the newest and live with the core; the place's kit
    // players. The one store is the place's next kit, on the simulation's thread.
    unsafe {
        let now = read(site::frame(ctx)?.time());
        let core = site::rule(ctx)?.core()?;
        let (first, end) = core.places().zip(core.places_end())?;
        if place >= end.index_from(first)? {
            return None;
        }
        let entry = first.at(place);
        let mut node = core.kit_choices()?.at(place).newest();
        for _ in 0..MOST_CHOICES {
            let choice = node?;
            let kit = read(choice.value());
            if read(choice.time()) <= now
                && usize::from(kit) < KITS
                && entry.kits().at(usize::from(kit)).player().is_some()
            {
                entry.next_kit().write(kit);
                return Some(kit);
            }
            node = choice.older();
        }
        None
    }
}

/// A non-negative, finite duration from the signed integer config format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ProtectionMillis(u32);

impl ProtectionMillis {
    fn parse(value: super::config::ConfigValue<'_>) -> Option<Self> {
        let value = value.integer().ok()?;
        (value <= i32::MAX as u32).then_some(Self(value))
    }
}

pub enum ProtectionLoad { Legacy, Overridden }

/// Apply a point's optional millisecond setting instead of its legacy seconds load.
/// Missing or malformed optional data leaves the native duration intact.
pub fn apply_protection_override(ctx: &Context<'_>) -> ProtectionLoad {
    use super::config::ConfigValue;
    use raw::site::respawn_protection_read as site;
    // SAFETY: at this site's load, EBX owns a live relocated config and EBP
    // owns the point being initialized. Neither escapes this synchronous hook.
    let Some((point, config)) = (unsafe { site::point(ctx).zip(site::config(ctx)) }) else { return ProtectionLoad::Legacy };
    // SAFETY: the loaded resource remains alive throughout this hook.
    let Ok(table) = (unsafe { ConfigValue::read(config) }).and_then(ConfigValue::table) else { return ProtectionLoad::Legacy };
    let Ok(Some(value)) = table.get(c"invulnerability_time_ms") else { return ProtectionLoad::Legacy };
    let Some(duration) = ProtectionMillis::parse(value) else { return ProtectionLoad::Legacy };
    // SAFETY: this hook is the point's initialization owner; it replaces the
    // duration during the load before the point can be used by a respawn rule.
    unsafe { point.protection_ms().write(duration.0) };
    ProtectionLoad::Overridden
}

#[cfg(test)]
mod protection_tests {
    use super::*;
    use super::super::config::ConfigValue;
    #[test]
    fn millisecond_precision_and_zero_are_preserved() {
        assert_eq!(ProtectionMillis::parse(ConfigValue::Integer(500)), Some(ProtectionMillis(500)));
        assert_eq!(ProtectionMillis::parse(ConfigValue::Integer(0)), Some(ProtectionMillis(0)));
        assert_eq!(ProtectionMillis::parse(ConfigValue::Integer(2000)), Some(ProtectionMillis(2000)));
    }
    #[test]
    fn negative_or_wrong_type_cannot_become_a_duration() {
        assert_eq!(ProtectionMillis::parse(ConfigValue::Integer(u32::MAX)), None);
        assert_eq!(ProtectionMillis::parse(ConfigValue::Number(0.5)), None);
        assert_eq!(ProtectionMillis::parse(ConfigValue::Unsupported), None);
    }
}
