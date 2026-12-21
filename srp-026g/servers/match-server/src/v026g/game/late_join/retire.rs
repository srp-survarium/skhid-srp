//! Which of the server's bots leave a match being played for the newcomers
//! who take their places ([`Game::replacements`]), by the newest trusted
//! world ([`Game::retirement_order`]).

use super::*;

impl Game {
    /// The latest trusted world is the only source of life, objective and
    /// ticket status. Missing information leaves the bot in play. Among
    /// living bots prefer the one furthest from its nearest opponent.
    pub(in crate::v026g::game) fn retirement_order(
        &self,
        checked: &world_validation::Checked,
        rules: Option<&Rules>,
    ) -> [Vec<usize>; 2] {
        let mut order = [Vec::new(), Vec::new()];
        if !self.replaces_bots() {
            return order;
        }
        let bodies = || {
            self.formed
                .places
                .iter()
                .zip(&checked.places)
                .enumerate()
                .filter_map(|(i, (place, world))| {
                    let world = world.as_ref()?;
                    Some((
                        i,
                        place.team,
                        world.motion.as_ref()?,
                        world.carried.is_some(),
                    ))
                })
        };
        let mut choices = Vec::new();
        for (i, team, motion, carrying) in bodies() {
            if self.drives[i].is_none() || carrying {
                continue;
            }
            let distance = if motion.alive {
                if !rules.is_some_and(|r| r.team_respawn[usize::from(team)]) {
                    continue;
                }
                let Some(body) = &motion.body else { continue };
                let [x, y, z] = body.feet();
                bodies()
                    .filter(|(_, other, m, _)| *other != team && m.alive)
                    .filter_map(|(_, _, m, _)| {
                        let [a, b, c] = m.body.as_ref()?.feet();
                        Some((a - x).powi(2) + (b - y).powi(2) + (c - z).powi(2))
                    })
                    .fold(f32::MAX, f32::min)
            } else {
                f32::INFINITY
            };
            choices.push((distance, team, i));
        }
        choices.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, team, i) in choices {
            order[usize::from(team)].push(i);
        }
        order
    }

    /// Resolve a whole admission against the current roster, including any
    /// partial failure. No bot leaves until all required exits are safe.
    pub(super) fn replacements(&self, entering: &[usize], clock: u32) -> Option<Vec<usize>> {
        let mut leaving = Vec::new();
        if !self.replaces_bots() {
            return Some(leaving);
        }
        let mut bots = [0; 2];
        let mut total = [0; 2];
        for (index, place) in self.formed.places.iter().enumerate() {
            let team = usize::from(place.team);
            if place.driven {
                if self.drives[index].is_none() {
                    continue;
                }
                bots[team] += 1;
            } else if !entering.contains(&index)
                && (self.waiting_entry(index)
                    || self.given_up.get(index).copied().unwrap_or(false)
                    || (self.held_places >> index & 1 == 0
                        && self.peers[index]
                            .as_ref()
                            .is_none_or(|peer| peer.stage == Stage::Gone)))
            {
                continue;
            }
            total[team] += 1;
        }
        let counts = session::matchmaking_policy::retire_bots(total, bots)?;
        for (side, count) in counts.into_iter().enumerate() {
            if count == 0 {
                continue;
            }
            let state = self
                .state
                .as_ref()
                .filter(|s| clock.saturating_sub(s.time) <= FRESH_SNAPSHOT_MS)?;
            let before = leaving.len();
            leaving.extend(
                state.retire[side]
                    .iter()
                    .copied()
                    .filter(|&i| self.drives[i].is_some())
                    .take(count),
            );
            if leaving.len() - before < count {
                return None;
            }
        }
        Some(leaving)
    }
}
