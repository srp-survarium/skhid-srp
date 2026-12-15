//! A stage of the commander pass (`commander.rs`): the team's fights and who answers each, quiet holders among them.

use super::super::{Bot, Place, group, know, plays, team};
use super::CommanderPass;

impl CommanderPass<'_> {
    /// The team's fights and who answers each, quiet holders among them.
    pub(super) fn stage_support(&mut self) {
        let Self { team, now, view, tuning, .. } = *self;
        // [fix-team 3 `threat.support`] A mate's fight is answered in every mode by
        // the support rules (play 21's cover in the fight band, `plays/trade.rs`).
        let support = tuning.threat.support;
        // [fix-team 3] A support answers only from a bot whose play is under the objective band: the cover (fight band) could
        // not take a bot on an objective or an alarm, and the fight would wait for an answerer that never comes.
        let rank_of = |kind: plays::PlayKind| tuning.plays.get(&kind).map_or_else(|| plays::default_tuning(kind).rank, |play| play.rank);
        let may_support = |b: &Bot| {
            support.is_none()
                || team::may_support(b.playing.assignment.as_ref().map(|a| (a, rank_of(a.kind))), true, now)
        };
        // [fix-team `threat.support_attackers`] With the support on, every enemy attacking a mate is a fight of its own.
        let attackers = tuning.threat.support_attackers.filter(|_| support.is_some());
        // The team's bots in a fight now (their reflex targets): their mates answer them (play 21's cover).
        let fighting = if support.is_some() {
            let targets: Vec<(Place, Place)> = match attackers {
                Some(rule) => {
                    let mut all: Vec<(Place, group::Attacker)> = self
                        .bots
                        .iter()
                        .flatten()
                        .filter(|b| b.team == team)
                        .filter_map(|b| view.place(b.place).filter(|p| p.alive).map(|me| (b, me)))
                        .flat_map(|(b, me)| {
                            let window_ms = (rule.window_s.get() * 1000.0) as u32;
                            group::attackers(
                                me,
                                b.reflex.target(),
                                b.reflex.last_hit(),
                                b.memory.tracks(),
                                view,
                                group::Senses { now, window_ms, view_deg: tuning.sense.view_deg, aim_deg: tuning.aim.combat.hit_match_deg },
                            )
                            .into_iter()
                            .map(move |a| (b.place, a))
                        })
                        .collect();
                    // The most dangerous first, over the whole team: one the mate does not face, then hits, then the nearest.
                    all.sort_by(|(_, a), (_, b)| a.rank(b));
                    all.into_iter().map(|(mate, a)| (mate, a.enemy)).collect()
                }
                None => self
                    .bots
                    .iter()
                    .flatten()
                    .filter(|b| b.team == team && view.place(b.place).is_some_and(|p| p.alive))
                    .filter_map(|b| b.reflex.target().map(|enemy| (b.place, enemy)))
                    .collect(),
            };
            group::fighting(&targets, &self.teams[usize::from(team)].knowledge.fights.fighting, now)
        } else {
            Vec::new()
        };
        // Who answers which fight: each fight the nearest free mover within `answer_m` (not in a fight, not a carrier,
        // not holding an angle: `Play::holds_angle`).
        // When trailing (`behind > 0.3`) under `threat.support`, quiet `Crossfire`/`HoldExit`/`Cut` holders (no enemy seen
        // for >= 8 s) may pivot within 18 m so losing TDM teams can refrag instead of watching mates die beside them.
        let behind_share = self.teams[usize::from(team)].signals.behind();
        let mut idle_hold_candidates: Vec<Place> = Vec::new();
        let answers = match support.map(|g| g.answer_m.get()) {
            Some(answer_m) => {
                let fights: Vec<(Place, mapdata::Vec3)> =
                    fighting.iter().filter_map(|f| view.place(f.mate).filter(|p| p.alive).map(|p| (f.mate, p.feet))).collect();
                let mut free: Vec<group::Helper> = Vec::new();
                for b in self
                    .bots
                    .iter()
                    .flatten()
                    .filter(|b| b.team == team && !fighting.iter().any(|f| f.mate == b.place))
                    .filter(|b| may_support(b))
                {
                    let Some(p) = view.place(b.place).filter(|p| p.alive && p.carrying.is_none()) else {
                        continue;
                    };
                    let holding_angle = b.playing.assignment.as_ref().is_some_and(|a| a.kind.holds_angle());
                    if !holding_angle {
                        free.push(group::Helper { place: b.place, at: p.feet, max_m: answer_m });
                    } else if let Some(a) = b.playing.assignment.as_ref() {
                        let last_seen_ms = [
                            (b.reflex.last_seen() > 0).then_some(b.reflex.last_seen()),
                            b.memory
                                .tracks()
                                .iter()
                                .filter(|t| t.source == know::Source::Seen)
                                .map(|t| t.time)
                                .max(),
                        ]
                        .into_iter()
                        .flatten()
                        .max();
                        let seen_age = last_seen_ms.map(|t| now.saturating_sub(t));
                        if group::idle_hold_can_pivot(a.kind, behind_share, seen_age) {
                            idle_hold_candidates.push(b.place);
                            free.push(group::Helper {
                                place: b.place,
                                at: p.feet,
                                max_m: answer_m.min(group::IDLE_HOLD_PIVOT_M),
                            });
                        }
                    }
                }
                // The enemy of a mate's first fight (the one answer the single-target rules give him).
                let first_enemy = |mate: Place| fighting.iter().find(|f| f.mate == mate).map(|f| f.enemy);
                let single = |pairs: Vec<(Place, Place)>| -> Vec<know::Answer> {
                    pairs.into_iter().filter_map(|(mate, bot)| first_enemy(mate).map(|enemy| know::Answer { mate, enemy, bot })).collect()
                };
                if attackers.is_some() {
                    // [fix-team `threat.support_attackers`] Up to one helper per attacker, the most dangerous first.
                    let each: Vec<(Place, Place, mapdata::Vec3)> = fighting
                        .iter()
                        .filter_map(|f| view.place(f.mate).filter(|p| p.alive).map(|p| (f.mate, f.enemy, p.feet)))
                        .collect();
                    group::answer_each_by_reach(&each, &free).into_iter().map(|(mate, enemy, bot)| know::Answer { mate, enemy, bot }).collect()
                } else {
                    single(group::answerers_by_reach(&fights, &free))
                }
            }
            None => Vec::new(),
        };
        let idle_hold_pivots: Vec<(Place, Place)> = answers
            .iter()
            .filter(|a| idle_hold_candidates.contains(&a.bot))
            .map(|a| (a.bot, a.mate))
            .collect();
        for &(bot_place, mate) in &idle_hold_pivots {
            log::debug!(
                "commander: team {team} idle holder {bot_place} pivots to support mate {mate} at {now} ms (behind={behind_share:.2})"
            );
        }
        let k = &mut self.teams[usize::from(team)].knowledge;
        k.fights.fighting = fighting;
        k.fights.answers = answers;
        self.idle_hold_pivots = idle_hold_pivots;
    }
}
