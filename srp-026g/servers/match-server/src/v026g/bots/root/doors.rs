//! What the match tells its bots of the doors, and what they ask of it.

use std::sync::Arc;

use mapdata::{Vec3, World};
use mission_rule::DoorRow;

use super::super::Bots;
use super::super::doors::{BotDoor, DoorWork};
use super::super::view::Place;

impl Bots {
    /// How the map's doors are now. No call, or an empty list: the map has none.
    pub(crate) fn doors_stand(&mut self, doors: &[BotDoor]) {
        let Some(tactics) = &mut self.tactics else {
            return;
        };
        if tactics.doors.is_empty() && !doors.is_empty() {
            // Their lines are cast against this match's leaves beside the map's mesh, which other matches share.
            let world = &tactics.world;
            let sight = Arc::new(world.sight.with_moving(tactics.doors.walls()));
            tactics.world = Arc::new(World { map: world.map.clone(), grid: world.grid.clone(), sight });
        }
        tactics.doors.stand(&tactics.world.grid, doors);
    }

    /// The bot at `place` walks to `to` and turns to `yaw`, for its hands to take a door there.
    pub(crate) fn steps_to_door(&mut self, place: Place, to: Vec3, yaw: f32) {
        let pressed = match self.bots[place].as_ref().and_then(|bot| bot.walking.door_work) {
            Some(DoorWork::Steps { to: before, pressed, .. }) if before == to => pressed,
            _ => None,
        };
        self.has_door_work(place, Some(DoorWork::Steps { to, yaw, pressed }));
    }

    /// The bot at `place`, turned to `yaw`, has its hands at a door until `until` of the match's clock.
    pub(crate) fn works_at_door(&mut self, place: Place, yaw: f32, until: u32) {
        self.has_door_work(place, Some(DoorWork::Works { yaw, until }));
    }

    /// The bot at `place` is busy with a door no more.
    pub(crate) fn lets_door_go(&mut self, place: Place) {
        self.has_door_work(place, None);
    }

    fn has_door_work(&mut self, place: Place, work: Option<DoorWork>) {
        if let Some(bot) = &mut self.bots[place] {
            bot.walking.door_work = work;
        }
    }

    /// The doors that bots stand at and ask to have opened, since the last call: who asks, and which.
    pub(crate) fn take_door_asks(&mut self) -> Vec<(Place, DoorRow)> {
        let bots = self.bots.iter_mut().flatten();
        bots.filter_map(|bot| bot.walking.door_ask.take().map(|row| (bot.place, row))).collect()
    }
}
