//! A stage of the commander pass (`commander.rs`): what the team keeps of the match so far: old facts forgotten, looks settled, traps, goals with no way, stuck spots
//! and dead links.

use super::super::Vec3;
use super::{CommanderPass, dead_links_poll, learn_no_way};

impl CommanderPass<'_> {
    /// What the team keeps of the match so far: old facts forgotten, looks settled, traps, goals with no way, stuck spots
    /// and dead links.
    pub(super) fn stage_team_memory(&mut self) {
        let Self { team, now, view, tactics, tuning, .. } = *self;
        let notes = &mut *self.notes;
        let state = &mut self.teams[usize::from(team)];
        state.knowledge.forget_old(now);
        state.knowledge.settle_looks(team, view);
        state.refresh_traps(&tactics.world.grid, tuning.traps.ring_m, Some(tuning.traps.keep_off));
        for bot in self.bots.iter_mut().flatten().filter(|b| b.team == team) {
            super::super::traps::take_fields(bot, state, &tactics.world.grid, tuning.traps.ring_m, Some(tuning.traps.keep_off));
        }
        // What a bot of the team proved no way to lately, the whole team
        // leaves for longer, from the proof on.
        state.features.stuck.no_way_to.retain(|&(_, until)| now < until);
        for bot in self.bots.iter_mut().flatten().filter(|b| b.team == team) {
            learn_no_way(&mut state.features.stuck.no_way_to, &bot.no_way_to, now);
            state.features.stuck.spots.learn(now, &bot.stuck.tell());
        }
        // Where its bots got stuck or fell, every bot keeps clear of.
        let spots = state.features.stuck.spots.avoided();
        for bot in self.bots.iter_mut().flatten().filter(|b| b.team == team) {
            bot.stuck.share(spots.clone());
        }
        // [held link] The living humans' bodies as their last worlds showed them (the world's feet at its time, not the reckoning),
        // for the walks they cross.
        let humans: Vec<(usize, u32, u32, Vec3)> = view
            .places
            .iter()
            .filter(|p| p.present && p.alive && !p.bot)
            .filter_map(|p| Some((p.place, p.spawned, p.seen_at, p.fix_feet?)))
            .collect();
        dead_links_poll(&mut self.features.dead_links, self.bots, team, &tactics.world.grid, tuning, self.level, self.mode, now, &humans, notes);
    }
}
