//! A stage of the commander pass (`commander.rs`): the attacks the comeback rule holds back or lets go (`mods.comeback`).

use super::super::{Place, Vec3, plays, team, tuning};
use super::CommanderPass;

impl CommanderPass<'_> {
    /// The attacks the comeback rule holds back or lets go (`mods.comeback`).
    pub(super) fn stage_comeback(&mut self) {
        let Self { team, now, view, tuning, .. } = *self;
        let state = &self.teams[usize::from(team)];
        // [fix-team 4 `mods.comeback`] By each attack's local confidence: outnumbered there, no new attack (a running one goes
        // on); its group decimated or the target held by clearly more known enemies, a running one is let go too (Killzone 3's
        // decimated attack reported up; Days Gone's fall back).
        if let Some(rule) = tuning.mods.comeback {
            let container_at = |target: plays::TargetRef| match target {
                plays::TargetRef::Container(id) => view.containers.iter().find(|k| k.id == id).map(|k| k.at),
                _ => None,
            };
            let mates: Vec<(Place, Vec3)> = view.team(team).filter(|p| p.alive).map(|p| (p.place, p.feet)).collect();
            let raiders: Vec<(Place, Vec3, Vec3)> = self
                .asked
                .iter()
                .filter_map(|(place, _, current)| {
                    let a = current.as_ref().filter(|a| a.kind.attacks_container())?;
                    Some((*place, view.place(*place).filter(|p| p.alive)?.feet, container_at(a.target)?))
                })
                .collect();
            let enemies = self.known_enemies(team);
            // The kill feed's deaths: an enemy's is our kill, ours a loss.
            let (mut kills, mut losses) = (Vec::new(), Vec::new());
            for d in &view.deaths {
                match view.place(d.place).map(|p| p.team == team) {
                    Some(true) => losses.push((d.at, d.time)),
                    Some(false) => kills.push((d.at, d.time)),
                    None => {}
                }
            }
            let picture = team::AttackPicture { mates: &mates, raiders: &raiders, enemies: &enemies, kills: &kills, losses: &losses, now };
            for (place, candidates, current) in &mut self.asked {
                let Some(feet) = view.place(*place).map(|p| p.feet) else {
                    continue;
                };
                let before = candidates.len();
                candidates.retain(|c| {
                    let Some(target) = container_at(c.target).filter(|_| c.kind.attacks_container()) else {
                        return true;
                    };
                    if tuning.mods.push.is_some()
                        && matches!(
                            state.knowledge.orders.push.role(*place),
                            Some(super::super::push::Role::Taker(pt)) if pt.play() == (c.kind, c.target)
                        )
                    {
                        let gate = rule.gate(team::local_confidence(&picture, *place, feet, target, &rule));
                        if gate != tuning::AttackGate::Open {
                            log::debug!(
                                "commander: team {team} bot {place} push taker exempted from mods.comeback {gate:?} on {:?} at {now} ms",
                                c.target
                            );
                        }
                        return true;
                    }
                    let running = current.as_ref().is_some_and(|a| a.kind == c.kind && a.target == c.target);
                    match rule.gate(team::local_confidence(&picture, *place, feet, target, &rule)) {
                        tuning::AttackGate::Open => true,
                        tuning::AttackGate::NoStart => running,
                        tuning::AttackGate::Drop => false,
                    }
                });
                team::comeback_counts::add(team::comeback_counts::Count::AttacksHeldBack, (before - candidates.len()) as u64);
            }
        }
    }
}
