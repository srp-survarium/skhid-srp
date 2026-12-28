//! A stage of the commander pass (`commander.rs`): the plays given: the slot rule over every bot's candidates, then each changed bot's new play started.

use super::super::alert::Posing;
use super::super::{Asking, BotFacts, Ctx, Place, RouteEnd, plays, team, walks_crossing};
#[cfg(test)]
use super::super::{Go, escape};
use super::{CommanderPass, PlayEnded, update_suspended};

impl CommanderPass<'_> {
    /// The plays given: the slot rule over every bot's candidates, then each changed bot's new play started.
    pub(super) fn stage_assign(&mut self) {
        let Self { side, slot, now, view, tactics, tuning, .. } = *self;
        let notes = &mut *self.notes;
        let state = self.sides.state(slot);
        let (asked, commits) = (&self.asked, &self.commits);
        let asking = asked
            .iter()
            .map(|(place, candidates, current)| Asking {
                place: *place,
                candidates: candidates.clone(),
                current: current.as_ref(),
                commit: commits.iter().find(|(p, _)| p == place).map_or(team::Commit::Free, |&(_, c)| c),
            })
            .collect();
        let gap = state.signals.score_gap;
        // [pockets] Bots given up in a pocket (`escape.rs`) let their slots go.
        let given_up: Vec<Place> = asked
            .iter()
            .map(|&(place, _, _)| place)
            .filter(|&place| tactics.escapes.trapped(place).is_some_and(|t| t.gave_up))
            .collect();
        // [gang-up] The trade partners of the team's bots (not counted as a second bot on one enemy).
        let partners: Vec<(Place, Place)> = asked
            .iter()
            .filter_map(|&(place, _, _)| self.bots.get(place)?.playing.partner.map(|partner| (place, partner)))
            .collect();
        // Trailing focus targets for `gang_up`: active `HeldLine` (`kills >= 2`) shooters and marked top enemy.
        let mut focus: Vec<Place> = state
            .knowledge
            .orders.threat
            .held
            .iter()
            .filter(|l| l.kills >= 2)
            .map(|l| l.shooter)
            .collect();
        let top_rule = plays::pair_up::TopRule::of(|number| tuning.number(number));
        let reads = self.bots.scope().reads_the_screen();
        let shown = view.places.iter().filter(|p| reads && p.present && view.is_foe(side, p));
        if let Some(top) = top_rule.top(shown.map(|p| (p.place, p.kills, p.streak))) {
            focus.push(top);
        }
        focus.sort_unstable();
        focus.dedup();
        let gang = tuning
            .threat
            .gang_rule()
            .map(|rule| team::GangUp { rule, partners: &partners, focus: &focus, tally: &tactics.gang_tally });
        for decision in team::assign_trapped(
            asking,
            now,
            gap,
            &given_up,
            &self.shaky,
            team::Pass { gang: gang.as_ref(), held_in_pass: true },
        ) {
            let Some(me) = view.place(decision.place) else {
                continue;
            };
            let Some(bot) = self.bots.get_mut(decision.place) else {
                continue;
            };
            // [PL2] The match-end line's counts.
            self.sides.state_mut(slot).features.threat.play_counts.add(&decision, bot.playing.assignment.as_ref(), now);
            let team::Decision { place, assignment, changed, ranked, .. } = decision;
            // [fix-team 2] A held play an interrupter took is suspended; a suspension lasts while the bot's play is the
            // interrupter's, and ends with the play resumed or another taken. Check `was_held` from `commits` rather than
            // `team::held_kind` so all `Commit::Held` plays (including `tdm_strike` and `pincer`) suspend cleanly.
            let was_held = commits.iter().any(|&(p, c)| p == place && c == team::Commit::Held);
            update_suspended(
                &mut self.sides.state_mut(slot).suspended,
                place,
                &assignment,
                changed,
                was_held,
                bot.playing.assignment.as_ref(),
                now,
            );
            if !changed {
                bot.playing.assignment = Some(assignment);
                continue;
            }
            #[cfg(test)]
            if given_up.contains(&place)
                && bot.playing.assignment.as_ref().is_some_and(|a| a.slot.is_some())
            {
                escape::counts::handed();
            }
            #[cfg(test)]
            if let Some(old) = bot.playing.assignment.as_ref() {
                let incumbent = asked
                    .iter()
                    .find(|(p, _, _)| *p == place)
                    .and_then(|(_, c, _)| c.iter().find(|c| c.kind == old.kind && c.target == old.target))
                    .map(|c| (c.rank, c.score.get()));
                let dist = match bot.playing.intent.go {
                    Go::To { at, .. } => Some(me.feet.distance_xz(at)),
                    _ => None,
                };
                super::super::hold_trace::switched(
                    old.kind,
                    old.target,
                    now.saturating_sub(old.since),
                    incumbent,
                    assignment.kind,
                    asked
                        .iter()
                        .find(|(p, _, _)| *p == place)
                        .and_then(|(_, c, _)| {
                            c.iter().find(|c| c.kind == assignment.kind && c.target == assignment.target)
                        })
                        .map(|c| c.rank),
                    assignment.score,
                    assignment.reason,
                    dist,
                );
            }
            // The new play starts.
            bot.give_way(assignment.kind, now);
            // (Per start: a claim made by an earlier start of this pass is seen by the next.)
            let (state, crew) = (self.sides.state(slot), self.sides.crew_of(slot));
            let no_way = bot.routing.no_ways.no_ways_with_team(&crew.ground.no_ways, now);
            let shut_landings: Vec<super::super::stuck::Shut> = bot.stuck.shut_landings(now).collect();
            let cx = Ctx {
                now,
                view,
                me,
                bot: BotFacts {
                    personality: bot.personality(tuning),
                    skill: bot.tactics_skill,
                    weapon: bot.weapon(&self.features.weapons, tuning),
                    map_side: bot.map_side,
                    current: Some((assignment.kind, assignment.target, now)),
                    slot: assignment.slot,
                    last_ran: &bot.playing.last_ran,
                    duty: bot.features.alert.keeps(bot.playing.duty.as_ref()),
                    at_peace: bot.features.alert.posing != Posing::No,
                    in_scene: bot.features.alert.in_scene,
                    resumes: bot.playing.resumes.as_ref(),
                    hit_ms: bot.hits.fight_hit_ms,
                    errand: bot.features.alert.errand(),
                    withdrawal: bot.features.alert.withdrawal(),
                    ground: bot.features.alert.ground(),
                    hunters: bot.features.alert.hunters(),
                    at_ease: bot.features.alert.is_at_ease(),
                    is_unarmed: bot.features.alert.is_unarmed(),
                    keeps_to_post: bot.features.alert.keeps_to_post(),
                    ducks: bot.features.alert.ducks(),
                    gaps: bot.features.alert.gaps(),
                    partner: bot.playing.partner,
                    paired: bot.playing.paired,
                    pantry: &bot.features.stock.pantry,
                    pools: bot.features.stock.pools,
                    zone_armour: &bot.features.crossing.armour,
                    no_way_to: no_way.all(),
                    own_no_way_to: no_way.own(),
                    no_way: bot.routing.no_ways.held(),
                    set_aside: &bot.features.memory.set_aside,
                    failed_stands: &bot.features.memory.failed_stands,
                    prowling: &bot.features.memory.prowling,
                    at_stay: bot.features.memory.at_stay.as_deref(),
                    use_pressed: bot.playing.use_pressed,
                    dry: bot.reflex.dry(),
                    hit: bot.reflex.last_hit(),
                    ammo: bot.ammo(),
                    hands: bot.hand_times(),
                    crossing: walks_crossing(bot),
                    held_choke: bot.playing.held_choke,
                    in_take: None,
                    capture_arriving: None,
                    shut_landings: &shut_landings,
                },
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
            let mut rng = bot.rng.clone();
            let running = plays::start(
                assignment.kind,
                assignment.target,
                assignment.slot,
                &cx,
                &mut rng,
            );
            // A Crossfire on an enemy's last known place keeps the place
            // when the memory forgets him.
            let held_choke = match (assignment.kind, assignment.target) {
                (plays::PlayKind::Crossfire, plays::TargetRef::Place(who)) => {
                    cx.point_of(assignment.target).map(|at| (who, at, now))
                }
                _ => None,
            };
            bot.rng = rng;
            // [owner-5] The log's lines the play's start wrote.
            super::super::nav_log::Lines::write(cx.lines.take(), &mut bot.logs.nav_log, now);
            bot.note(
                notes,
                now,
                format!(
                    "takes {:?} {:?} (score {:.2}: {})",
                    assignment.kind, assignment.target, assignment.score, assignment.reason
                ),
            );
            // [threat.concede] A play taken whose target lies in a conceded area: the objective's (its cost, item 13) or
            // another (a fight or roam play is refused there; what remains is the bot's own or an alarm).
            if tuning.threat.concede.is_some()
                && cx.point_of(assignment.target).is_some_and(|to| state.knowledge.orders.threat.conceded_at(to).is_some())
            {
                let rank = plays::default_tuning(assignment.kind).rank;
                let tally = if rank == plays::Rank::Objective { super::super::concede::Tally::TakenObjective } else { super::super::concede::Tally::TakenOther };
                super::super::concede::tally(side, tally);
            }
            if self.trace.enabled() {
                let left = asked
                    .iter()
                    .find(|(p, _, _)| *p == place)
                    .and_then(|(_, _, was)| was.clone());
                let json = |c: &plays::Candidate| {
                    serde_json::json!({
                        "play": format!("{:?}", c.kind),
                        "target": format!("{:?}", c.target),
                        "rank": format!("{:?}", c.rank),
                        "score": c.score.get(),
                        "parts": c.why.parts.iter()
                            .map(|(i, v, s)| serde_json::json!([format!("{i:?}"), v, s]))
                            .collect::<Vec<_>>(),
                    })
                };
                // The play it leaves: its candidate now (null when it is
                // none), so a trace says why it was left.
                let left = left.map(|was| {
                    let now_as = ranked
                        .iter()
                        .find(|c| c.kind == was.kind && c.target == was.target)
                        .map(json);
                    serde_json::json!({
                        "play": format!("{:?}", was.kind),
                        "since": was.since,
                        "candidate": now_as,
                    })
                });
                let top: Vec<serde_json::Value> = ranked.iter().take(5).map(json).collect();
                // [TR2] Why the play before ended: the commander's word on a play it replaced, else the play's own end or the
                // bot's new life.
                let was = asked.iter().find(|(p, _, _)| *p == place).and_then(|(_, _, was)| was.as_ref());
                let ended = PlayEnded::of(
                    was.map(|was| {
                        let find = |kind, target| ranked.iter().find(|c| c.kind == kind && c.target == target).map(|c| c.rank);
                        (find(was.kind, was.target), find(assignment.kind, assignment.target))
                    }),
                    assignment.reason,
                    &bot.playing.last_ran,
                    me,
                );
                self.trace.line(serde_json::json!({
                    "t": now, "bot": place, "team": side.byte(),
                    "pos": me.feet.to_array(), "health": me.health,
                    "takes": format!("{:?}", assignment.kind),
                    "reason": assignment.reason,
                    "left": left,
                    "ended": ended.json(was.map(|was| was.kind), now),
                    "top": top,
                    "mods": [state.mods.aggression, state.mods.risk, state.mods.objective_urgency],
                    // The dial's now, and what this life plays at since its spawn: its aim and its tactics.
                    "skill": crew.dial.skill, "life_skill": bot.skill, "life_tactics_skill": bot.tactics_skill.get(),
                }));
            }
            bot.playing.held_choke = held_choke;
            // The route a Roam run is drawn on is claimed at once, for the draws that follow (`roam.fresh_claims`).
            let claim = running.route_claim();
            bot.playing.running = Some(running);
            bot.end_route(RouteEnd::NewAssignment, now);
            bot.playing.assignment = Some(assignment);
            bot.playing.plays_given = bot.playing.plays_given.wrapping_add(1);
            // [stale intent] Its think is due at once: the poll's thinks run after the commander and before the ticks, so
            // its first drive tick on the new play goes for the new play's goal (`Bot::intent_is_current`).
            bot.clocks.next_think = bot.clocks.next_think.min(now);
            bench!(super::super::intent_counts::count(super::super::intent_counts::GIVEN));
            let knowledge = &mut self.sides.state_mut(slot).knowledge;
            match (claim, bot.map_side) {
                (Some((route, drawn)), Some(map_side)) => {
                    knowledge.claim_route(place, map_side, route, drawn, now);
                    // For the log: which path drew the route, the start countdown's opening pass or the commander's pass in play.
                    let how = if self.opening_pass { "opening pass in the countdown" } else { "fresh claim in play" };
                    bot.note(notes, now, format!("draws route {route} of side {map_side} ({how})"));
                }
                _ => knowledge.release_route(place),
            }
        }
    }
}
