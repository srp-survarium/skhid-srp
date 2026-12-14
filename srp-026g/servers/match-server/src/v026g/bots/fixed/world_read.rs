use super::super::{Bots, Fix, Note, Place, gates_line};
use super::WorldFix;

impl Bots {
    /// The start of [`Bots::fixed`]: the world's word given to the tracker, its gates' and jump's notes before it, and what
    /// the stages go by.
    pub(in super::super) fn fix_read(&mut self, place: Place, fix: Fix, health: Option<f32>) -> WorldFix {
        let mut notes = Vec::new();
        let (time, feet, keys) = (fix.time, fix.feet, fix.keys);
        let world = self.tactics.as_ref().map(|t| t.world.clone());
        // A285: the world before this one, if alive, and the reckoning's feet at this one's tick, for the fall line.
        let (before, reckoned) = self.tracker.body(place).map_or((None, None), |body| {
            let before = body.fix().filter(|last| last.alive && last.inserted == fix.inserted).and_then(|last| last.feet.map(|f| (last.time, f)));
            (before, body.reckoned_at(time))
        });
        let speed = fix.speed;
        // [Gap 5] The world's sprint and aim gates, when they change (decision-neutral): the keys beside them.
        if let Some(gates) = fix.gates
            && self.tracker.body(place).and_then(|body| body.fix()).map(|last| last.gates) != Some(Some(gates))
        {
            notes.push(Note::decision(place, time, gates_line(keys, gates)));
        }
        // [Gap 10] The world's jump, when it changes (decision-neutral): the JUMP key beside it.
        if let Some(jump) = fix.jump
            && self.tracker.body(place).and_then(|body| body.fix()).map(|last| last.jump) != Some(Some(jump))
        {
            let held = if keys & crate::v026g::drive::key::JUMP != 0 { "held" } else { "up" };
            notes.push(Note::decision(place, time, format!("world jump: keys JUMP {held}, selector {jump:?}")));
        }
        let new_life = self
            .tracker
            .fixed(place, fix, health, &self.tunings.match_wide().kin, world.as_deref());
        // A294: what the tracker knows of this world for the drift line (its gap, the way the keys meant and the span's ticks
        // (A302), the nearest body).
        let drift_view = feet.map(|feet| {
            let body = self.tracker.body(place);
            (
                body.and_then(|b| b.gap_of(time)),
                body.and_then(|b| b.last_meant()),
                body.and_then(|b| b.last_interval()),
                self.tracker.neighbour_of(place, feet).map(|beside| beside.distance_m),
            )
        });
        WorldFix { place, time, feet, keys, speed, world, before, reckoned, new_life, drift_view, on_route: None, notes }
    }
}
