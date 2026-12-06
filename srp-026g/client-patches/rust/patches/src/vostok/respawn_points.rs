//! Patch 311's view of a match's respawn points in its project's server
//! objects, at pvp_match_core::unload's entry (0x2D57F0).
//!
//! When the match is ready (pvp_match_core's project step 0x2D5860), each
//! respawn rule of the match's project rules (+108h) adds every one of its
//! points to the project's server objects (+1Ch, 20h an entry: the rule's
//! project step 0x317040, simple_game_project::add_server_object 0x22B610).
//! The points live inline in the rule (three groups from +188h, counts from
//! +194h, 38h a point) and die with it. Nothing of the game takes them out
//! of the project again.

use super::context::Context;
use super::world::read;
use crate::raw;

/// The most respawn groups a match's project rules hold: a rule has three,
/// and the project rules' vector has an inline room of four.
const MAX_GROUPS: usize = 12;

/// One group of a respawn rule's points: `count` points of
/// `respawn_point_core::SIZE` bytes from `first`, as addresses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group {
    first: u32,
    count: u32,
}

impl Group {
    const POINT: u32 = raw::RespawnPointCore::SIZE as u32;

    /// Whether `object` is one of the group's points.
    pub fn holds(self, object: u32) -> bool {
        let offset = object.wrapping_sub(self.first);
        offset.is_multiple_of(Self::POINT) && offset / Self::POINT < self.count
    }
}

/// `match_core.unload`: takes the match's respawn points out of its
/// project's server objects, the others kept in their order (nothing for a
/// match with no project). Nothing else of the project changes: the match's
/// unload takes the rest out of the world after this.
pub fn withdraw(ctx: &Context<'_>) {
    // SAFETY: pvp_match_core::unload's entry: [esp+4] the live match; its
    // project (a reference the match holds), its project rules' vector and
    // each rule (the match's, destroyed after its unload) are alive. Each
    // respawn group's points are inline in its rule. The project's server
    // objects' vector is read and compacted in place on this thread, the
    // one that steps the world and alone reads that vector (on_inserted);
    // the entries' objects are compared by address, never read through.
    unsafe {
        let Some(pvp) = raw::site::match_core_unload::frame(ctx).and_then(|frame| frame.pvp_match()) else { return };
        let Some(project) = pvp.project() else { return };
        let mut groups = [Group { first: 0, count: 0 }; MAX_GROUPS];
        let mut held = 0;
        if let (Some(first), Some(end)) = (pvp.project_rules(), pvp.project_rules_end()) {
            for i in 0..end.index_from(first).unwrap_or(0) {
                let Some(rule) = first.at(i).rule() else { continue };
                let vtable = read(rule.vtable());
                if vtable != raw::image::PLAYER_RESPAWN_RULE_CORE_VTABLE
                    && vtable != raw::image::CLIENT_PLAYER_RESPAWN_RULE_VTABLE
                {
                    continue;
                }
                let respawn = rule.respawn_rule();
                let teams = [
                    (respawn.team_0_points(), respawn.team_0_count()),
                    (respawn.team_1_points(), respawn.team_1_count()),
                    (respawn.team_2_points(), respawn.team_2_count()),
                ];
                for (points, count) in teams {
                    let (Some(points), Some(slot)) = (points, groups.get_mut(held)) else { continue };
                    *slot = Group { first: points.address(), count: read(count) };
                    held += 1;
                }
            }
        }
        let groups = &groups[..held];
        let (Some(first), Some(end)) = (project.server_objects(), project.server_objects_end()) else {
            return;
        };
        let count = end.index_from(first).unwrap_or(0);
        let mut kept = 0;
        for i in 0..count {
            let entry = first.at(i);
            let object = read(entry.object());
            if groups.iter().any(|group| group.holds(object)) {
                continue;
            }
            if kept != i {
                let words = raw::ServerObjectSlot::SIZE / 4;
                core::ptr::copy(entry.config(), first.at(kept).config(), words);
            }
            kept += 1;
        }
        project.set_server_objects_end(Some(first.at(kept)));
    }
}

#[cfg(test)]
mod tests {
    use super::Group;

    #[test]
    fn a_group_holds_its_points_only() {
        let group = Group { first: 0x1000, count: 3 };
        assert!([0x1000, 0x1038, 0x1070].into_iter().all(|object| group.holds(object)));
        assert!(![0x0FC8, 0x10A8, 0x1004, 0x1037, 0].into_iter().any(|object| group.holds(object)));
        assert!(!Group { first: 0x1000, count: 0 }.holds(0x1000));
        assert!(Group { first: 0xFFFF_FFC8, count: 1 }.holds(0xFFFF_FFC8));
    }
}
