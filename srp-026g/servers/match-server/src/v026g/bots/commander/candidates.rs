//! A stage of the commander pass (`commander.rs`): each living bot asked for its candidates, and how its running play is held.

use super::super::{Assignment, Ctx, Go, Place, goal_shut, plays, team, threat};
use super::{CommanderPass, bot_facts, push_commit};

impl CommanderPass<'_> {
    /// Each living bot asked for its candidates, and how its running play is held.
    pub(super) fn stage_candidates(&mut self) {
        let Self { side, slot, now, view, tactics, tuning, .. } = *self;
        let (state, crew) = (self.sides.side(slot), self.sides.crew_of(slot));
        let mut asked: Vec<(Place, Vec<plays::Candidate>, Option<Assignment>)> = Vec::new();
        let mut asked_lines: Vec<(Place, Vec<super::super::nav_log::Line>)> = Vec::new();
        let mut asked_offers: Vec<(Place, Vec<(threat::Role, threat::Offer)>)> = Vec::new();
        let mut asked_grabs: Vec<(Place, plays::grab::Answer)> = Vec::new();
        let mut blocks = Vec::new();
        // Bots with no fresh hold on a slot (`team::HOLD_FRESH_MS`): a way
        // to their goal or their play's target failed lately, or a carrier.
        let mut shaky: Vec<Place> = Vec::new();
        // How each bot's running play is held (`team::Commit`); a bot not listed: free.
        let mut commits: Vec<(Place, team::Commit)> = Vec::new();
        for bot in self
            .bots
            .iter()
            .flatten()
            .filter(|b| b.side == side && b.life.entered.is_some())
        {
            let Some(me) = view.place(bot.place).filter(|p| p.alive) else {
                continue;
            };
            let no_way = bot.routing.no_ways.no_ways_with_team(&crew.ground.no_ways, now);
            let shut_landings: Vec<super::super::stuck::Shut> = bot.stuck.shut_landings(now).collect();
            let cx = Ctx {
                now,
                view,
                me,
                bot: bot_facts(bot, me, tactics, tuning, &self.features.weapons, &no_way, &shut_landings),
                memory: &bot.memory,
                team: &state.knowledge,
                sig: &state.signals,
                mods: &state.mods,
                tactics,
                tuning,
                memo: self.memo,
                lines: Default::default(),
                offers: Default::default(),
                grab: Default::default(),
            };
            let _take_scope = self.memo.bot_take_scope(bot.place, now);
            let mut candidates = Vec::new();
            plays::candidates(&cx, &mut candidates);
            // [fix-team push] A push's escort follows its taker (CoverHuman on it, in the objective band).
            let push_role = tuning.mods.push.and(state.knowledge.orders.push.role(bot.place));
            if let Some(super::super::push::Role::Escort { taker }) = push_role {
                candidates.extend(plays::cover_human::push_candidate(&cx, taker));
            }
            // [owner-5] The log's lines the candidates wrote, for the bot's log once this pass lets go of the bots.
            asked_lines.push((bot.place, cx.lines.take()));
            // [A391] The job role offers the candidates made, for the bot's last offers (written back with the lines).
            asked_offers.push((bot.place, cx.offers.take()));
            asked_grabs.extend(cx.grab.get().map(|answer| (bot.place, answer)));
            #[cfg(test)]
            if let Some(a) = bot.playing.assignment.as_ref()
                && !candidates.iter().any(|c| c.kind == a.kind && c.target == a.target)
            {
                let dist = match bot.playing.intent.go {
                    Go::To { at, .. } => Some(me.feet.distance_xz(at)),
                    _ => None,
                };
                super::super::hold_trace::dropped(
                    a.kind,
                    a.target,
                    now.saturating_sub(a.since),
                    &cx.drop_reason(a.kind, a.target),
                    dist,
                );
            }
            // Collect's answers read, not asked again (`take_blocks`).
            blocks.push((bot.place, plays::collect::take_blocks(&cx, &candidates)));
            #[cfg(test)]
            if self.bench_human == Some(bot.place)
                && candidates.iter().any(|c| c.kind == self.bench_human_takes)
            {
                candidates.retain(|c| c.kind == self.bench_human_takes);
            }
            let goal = match bot.playing.intent.go {
                Go::To { at, .. } => Some(at),
                _ => None,
            };
            let target = bot.playing.assignment.as_ref().and_then(|a| cx.point_of(a.target));
            if bot.playing.running.as_ref().is_some_and(plays::Running::in_zone_take) {
                // [anomaly batteries] A take inside an energy core's zones walks out by its own way first (its straight steps
                // are no route the shut-goal tests read).
                commits.push((bot.place, team::Commit::ZoneWalk));
            } else if cx.view.objective().shaky_slot(me)
                || goal_shut(&bot.playing.intent, me, cx.view.objective(), bot.routing.no_ways.proven_no_ways(), now)
                || goal.into_iter().chain(target).any(|at| cx.no_way_lately(at))
            {
                shaky.push(bot.place);
            } else if let Some(commit) = push_role.and_then(|role| {
                push_commit(
                    matches!(state.knowledge.orders.push, super::super::push::Push::Commit { .. }),
                    role,
                    bot.playing.assignment.as_ref()?,
                )
            }) {
                // [fix-team push] A member's push play is held: the taker's take against all but a named interrupter (an alarm,
                // survival), an escort's cover of the taker Held in Push::Commit and Band in Push::Gather.
                commits.push((bot.place, commit));
            } else if let Some(role) = tuning.tdm.strike.and(state.knowledge.orders.tdm_strike.role(bot.place))
                && bot.playing.assignment.as_ref().is_some_and(|a| (a.kind, a.target) == role.play())
            {
                // Coordinated TDM strike: hold the active strike play (`Gather`/`Commit`) against all but Survival/Alarm.
                commits.push((bot.place, team::Commit::Held));
            } else if let Some(a) = bot.playing.assignment.as_ref()
                && bot.playing.running.as_ref().is_some_and(|r| r.finishing_take(a.target, a.slot, &cx) || r.capturing(a.target, &cx))
            {
                // [A394 (b)] A take within reach, unseen, before its first press: finished first; the artefact's by a bot its team
                // sends too, seen or not. [Research] So is a
                // capturer inside its unit with its team's ring running (design 5.2: kept against all but a heal, a
                // retreat or a survival play).
                commits.push((bot.place, team::Commit::Finish));
            } else if let Some(s) = state.suspended.iter().find(|s| s.place == bot.place) {
                // [fix-team 2] Its held play waits for the interrupter it runs to be over.
                commits.push((bot.place, team::Commit::Resumes { kind: s.kind, target: s.target }));
            } else if bot.playing.assignment.is_some()
                && bot.features.lane.pincer().is_some_and(|p| p.phase != super::super::pincer::Phase::In)
            {
                // [pincer] A pincer under way holds its play as a started play is held: against all but a named interrupter, while
                // its play is still a candidate (`pincer`).
                commits.push((bot.place, team::Commit::Held));
            } else if bot.playing.assignment.as_ref().is_some_and(|a| team::held(a, now)) {
                // [fix-team 2] A started raid, job or Breach role, cover of a human (its first seconds) or Collect run: held.
                commits.push((bot.place, team::Commit::Held));
            } else if bot.playing.running.as_ref().is_some_and(plays::Running::travelling) {
                // A hold still walking to its spot (no way lately: not).
                commits.push((bot.place, team::Commit::Band));
            } else if bot.playing.assignment.as_ref().is_some_and(|a| now < a.since.saturating_add(team::FRESH_MS)) {
                // [PL2] A play taken lately: kept against its band but a survival play and the team's roles (no way lately: not).
                commits.push((bot.place, team::Commit::Fresh));
            }
            asked.push((bot.place, candidates, bot.playing.assignment.clone()));
        }
        for (place, lines) in asked_lines {
            if let Some(Some(bot)) = self.bots.get_mut(place) {
                super::super::nav_log::Lines::write(lines, &mut bot.logs.nav_log, now);
            }
        }
        for (place, offers) in asked_offers {
            if let Some(Some(bot)) = self.bots.get_mut(place) {
                for (role, offer) in offers {
                    bot.dangers.offers.note(role, offer);
                }
            }
        }
        for (place, answer) in asked_grabs {
            self.features.holds.asked(place, answer);
        }
        self.asked = asked;
        self.blocks = blocks;
        self.shaky = shaky;
        self.commits = commits;
    }
}
