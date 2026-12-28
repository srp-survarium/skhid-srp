//! A stage of the commander pass (`commander.rs`): what the team's senses teach it for the match: the enemy humans and the regions' danger.

use super::super::{Place, Vec3};
use super::CommanderPass;

impl CommanderPass<'_> {
    /// What the team's senses teach it for the match: the enemy humans and the regions' danger.
    pub(super) fn stage_sightings(&mut self) {
        let Self { side, slot, now, view, tactics, .. } = *self;
        // What the team knows of each enemy human, for the match (CG-12).
        let tracks = self
            .bots
            .iter()
            .flat_map(|b| b.told());
        self.sides.state_mut(slot)
            .knowledge
            .learn_humans_as(side, view, tracks, now, self.enemy_human_lanes);
        // Compact per-region danger & live presence map (exponential ~20 s half-life decay, zero raycasts).
        {
            let scope = self.bots.scope();
            let friendlies: Vec<Vec3> = view.mates_of(self.bots.scope()).filter(|p| p.alive).map(|p| p.feet).collect();
            let mut region_tracks: Vec<(Place, Vec3, u32)> = Vec::new();
            let mut heavy_hits: Vec<(Vec3, u32)> = Vec::new();
            for bot in self.bots.iter() {
                for t in bot.told() {
                    if let Some((at, time)) = t.own
                        && now.saturating_sub(time) <= 12_000
                        && view.place(t.who).is_some_and(|p| (p.alive || !scope.reads_the_screen()) && view.is_foe(side, p))
                    {
                        match region_tracks.iter_mut().find(|r| r.0 == t.who) {
                            Some(r) if r.2 < time => *r = (t.who, at, time),
                            Some(_) => {}
                            None => region_tracks.push((t.who, at, time)),
                        }
                    }
                }
                if bot.features.alert.has_told()
                    && let Some(hit_ms) = bot.hits.fight_hit_ms
                    && now.saturating_sub(hit_ms) <= 2_000
                    && let Some(p) = view.place(bot.place).filter(|p| p.alive && p.health <= 0.65)
                {
                    heavy_hits.push((p.feet, hit_ms));
                }
            }
            self.sides.state_mut(slot)
                .knowledge
                .update_region_field(tactics, now, &friendlies, &region_tracks, &heavy_hits);
        }
    }
}
