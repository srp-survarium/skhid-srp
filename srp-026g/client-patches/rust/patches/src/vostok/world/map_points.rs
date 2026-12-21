//! Fixed locations of the camera player's match, on the thread that steps
//! the world. Read the rules that own them, including in replays. In
//! particular a project's list of inserted objects can outlive a rule.

use super::{Player, Shape, Thread, WorldPoint, floats, for_each_geometry_shape, loaded_project, read};
use crate::raw;
use crate::vostok::config::{ConfigTable, ConfigValue};
use ::ragdoll::math::Pose;
use research_rule::Params;

/// The respawn rule's three separate arrays. The third is used in free-for-all.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SpawnGroup {
    Zero,
    One,
    Shared,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Station {
    InPlay,
    Inactive,
}

#[derive(Clone, Copy)]
pub enum BatteryPoint {
    /// A battery may be placed here in this match.
    Drop,
    /// An attached spawner of a station outside this match's draw.
    InactiveDrop,
    /// Timed mode also identifies the station itself.
    Station(Station),
}

pub struct Spawn<'t> {
    pub group: SpawnGroup,
    pub at: WorldPoint,
    pub yaw: f32,
    pub allies: Clearance<'t>,
    pub enemies: Clearance<'t>,
}

/// Each check can use a distance, authored collision geometries, or both.
pub struct Clearance<'t> {
    pub radius: Option<f32>,
    sensor: Option<raw::CollisionSensor>,
    thread: &'t Thread,
}

impl<'t> Clearance<'t> {
    fn new(radius: f32, sensor: Option<raw::CollisionSensor>, thread: &'t Thread) -> Self {
        Self { radius: (radius.is_finite() && radius > 0.0).then_some(radius), sensor, thread }
    }

    pub fn for_each_shape(&self, visit: impl FnMut(Pose, Shape<'t>)) {
        let Some(sensor) = self.sensor else { return };
        // SAFETY: the live point owns its checker. Its geometry slots are
        // resolved at project insertion (0x2F4760), before update_camera.
        unsafe {
            let count = read(sensor.geometry_count()) as usize;
            for_each_geometry_shape(sensor.geometries(), count, self.thread, visit);
        }
    }
}

impl<'t> Player<'t> {
    /// Only the base fields common to all rules are inspected here.
    fn map_rule(&self, matches: impl Fn(u32, u32) -> bool) -> Option<raw::MatchRule> {
        // SAFETY: the camera's player, its world core and that core's rule
        // vector are alive and stable for this synchronous camera update.
        unsafe {
            let core = self.this.world_core()?;
            let first = core.rules_begin()?;
            let count = core.rules_end()?.index_from(first)?;
            if count > 64 { return None; }
            (0..count).find_map(|i| {
                let rule = first.at(i).rule()?;
                matches(read(rule.vtable()), read(rule.rule_type())).then_some(rule)
            })
        }
    }

    pub fn for_each_spawn(&self, mut visit: impl FnMut(Spawn<'t>)) {
        use raw::image::{RESPAWN_CLIENT_RULE_VTABLE, RESPAWN_RULE_VTABLE};
        let Some(rule) = self.map_rule(|vt, _| matches!(vt, RESPAWN_RULE_VTABLE | RESPAWN_CLIENT_RULE_VTABLE))
        else { return };
        // SAFETY: the concrete respawn rule's three counted arrays, made
        // inline by the cook (0x2C6A12) and kept for the life of the rule.
        let groups = unsafe {
            [(SpawnGroup::Zero, rule.team_0_points(), read(rule.respawn0())),
             (SpawnGroup::One, rule.team_1_points(), read(rule.respawn1())),
             (SpawnGroup::Shared, rule.team_2_points(), read(rule.respawn2()))]
        };
        for (group, first, count) in groups {
            let Some(first) = first else { continue };
            for i in 0..count as usize {
                // SAFETY: a point in the corresponding array. The checker
                // objects it owns are borrowed for this hook only.
                let spawn = unsafe {
                    let point = first.at(i);
                    let Some(at) = WorldPoint::parse(floats(point.position())) else { continue };
                    let yaw = read(point.yaw());
                    if !yaw.is_finite() { continue; }
                    Spawn {
                        group, at, yaw,
                        allies: Clearance::new(read(point.ally_radius()), point.ally_zones(), self.thread),
                        enemies: Clearance::new(read(point.enemy_radius()), point.enemy_zones(), self.thread),
                    }
                };
                visit(spawn);
            }
        }
    }

    pub fn for_each_research_zone(&self, mut visit: impl FnMut(WorldPoint, &[research_rule::Shape])) {
        // Type 5 belongs to research_arena::Rule, whose vtable relocates.
        let Some(rule) = self.map_rule(|_, kind| kind == 5) else { return };
        // SAFETY: research_cook_create_rule zero-initializes the whole
        // repr(C) Params, then reads it once, including all ShapeKind tags.
        // Rule asserts both offsets. Only borrow the immutable configuration
        // on this camera update, never the rule's changing state.
        let params = unsafe {
            if read(rule.research_config()) != 1 { return; }
            &*rule.research_params().cast::<Params>()
        };
        let Some(zones) = params.zones.get(..params.zone_count as usize) else { return };
        for zone in zones {
            if let (Some(at), Some(shapes)) =
                (WorldPoint::parse(zone.position), zone.shapes.get(..zone.shape_count as usize))
            {
                visit(at, shapes);
            }
        }
    }

    /// Candidate item transforms, including those outside the subset chosen
    /// for the batteries. A timed match loads only stations in play into
    /// the rule, so also visit its station list in the project.
    pub fn for_each_battery_point(&self, mut visit: impl FnMut(WorldPoint, BatteryPoint)) {
        use raw::image::{GATHER_CLIENT_RULE_VTABLE, GATHER_RULE_VTABLE, VI_SPAWN_CLIENT_RULE_VTABLE,
                         VI_SPAWN_RULE_VTABLE};
        let Some(rule) = self.map_rule(|vt, _| matches!(vt, GATHER_RULE_VTABLE | GATHER_CLIENT_RULE_VTABLE
                                                         | VI_SPAWN_RULE_VTABLE | VI_SPAWN_CLIENT_RULE_VTABLE))
        else { return };
        // SAFETY: both concrete classes own the candidate vector (+148h).
        let (first, end, class) = unsafe { (rule.spawners_begin(), rule.spawners_end(), read(rule.vtable())) };
        if matches!(class, VI_SPAWN_RULE_VTABLE | VI_SPAWN_CLIENT_RULE_VTABLE)
            && let Some(server) = self.server_objects()
        {
            // SAFETY: only the timed rule has the five station bytes (0x315090).
            let flags = unsafe { read(rule.stations_in_play().cast::<[u8; 5]>()) };
            timed_stations(flags, server, &mut visit);
        }
        let (Some(first), Some(end)) = (first, end) else { return };
        let Some(count) = end.index_from(first) else { return };
        for i in 0..count {
            // SAFETY: a slot of that vector. A non-null spawner keeps the
            // item's complete transform (0x2F2371) until the rule is freed.
            let at = unsafe { first.at(i).spawner().and_then(|p| WorldPoint::parse(floats(p.item_position()))) };
            if let Some(at) = at { visit(at, BatteryPoint::Drop); }
        }
    }

    fn server_objects(&self) -> Option<ConfigTable<'_>> {
        // SAFETY: the loaded project owns its immutable configuration for
        // the duration of this camera update.
        let config = unsafe { ConfigValue::read(loaded_project()?.config()?.root()?).ok()? };
        config.table().ok()?.required(c"server_objects").ok()?.table().ok()
    }
}

/// 0x314D50 builds the active spawners from these same links. The other
/// stations have no native item transforms, only their authored positions.
fn timed_stations(flags: [u8; 5], server: ConfigTable<'_>, visit: &mut impl FnMut(WorldPoint, BatteryPoint)) {
    let Ok(stations) = server.required(c"victory_item_spawn_points").and_then(ConfigValue::entries) else { return };
    let spawners = server.required(c"victory_item_spawners").and_then(ConfigValue::entries);
    for (flag, entry) in flags.into_iter().zip(stations.iter()) {
        let Ok(station) = entry.and_then(ConfigValue::table) else { continue };
        let state = match flag {
            0 => Station::Inactive,
            1 => Station::InPlay,
            _ => continue,
        };
        if let Some(at) = position(&station) {
            visit(at, BatteryPoint::Station(state));
        }
        if state == Station::InPlay { continue; }
        let Ok(spawners) = &spawners else { continue };
        let Ok(links) = station.required(c"attached_objects").and_then(ConfigValue::table)
            .and_then(|attached| attached.required(c"spawners")).and_then(ConfigValue::entries) else { continue };
        for link in links.iter() {
            let Ok(name) = link.and_then(ConfigValue::table).and_then(|t| t.required(c"name"))
                .and_then(ConfigValue::text) else { continue };
            let Some(spawner) = spawners.iter().find_map(|value| {
                let spawner = value.ok()?.table().ok()?;
                (spawner.required(c"full_name").ok()?.text().ok()? == name).then_some(spawner)
            }) else { continue };
            let item = spawner.get(c"spawned_item").ok().flatten().and_then(|v| v.table().ok());
            if let Some(at) = item.as_ref().and_then(position).or_else(|| position(&spawner)) {
                visit(at, BatteryPoint::InactiveDrop);
            }
        }
    }
}

fn position(table: &ConfigTable<'_>) -> Option<WorldPoint> {
    WorldPoint::parse(table.required(c"position").ok()?.vector().ok()?)
}
