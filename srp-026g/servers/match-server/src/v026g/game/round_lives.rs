//! Which of a match's round starts were a player's lives. The rule with
//! rounds (Artifact Hunt, Freeze Tag) counts the match's; a player had those
//! after it came in, by which srp holds what it is charged for its supplies
//! (`session::v026g::autobuy::used`).

/// By place: the match's round starts when its player first came in, `None`
/// before. A player back in its place keeps the lives it had there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RoundLives(Vec<Option<u16>>);

impl RoundLives {
    pub(super) fn new(places: usize) -> Self {
        Self(vec![None; places])
    }

    /// The roster grew by a place nobody came into yet.
    pub(super) fn push_place(&mut self) {
        self.0.push(None);
    }

    /// The player at `index` came in, `counted` the match's round starts in
    /// the last trusted world. That world is a little older than the entry:
    /// a round start between the two counts as the player's, so the count
    /// can be too high by it and is never too low.
    pub(super) fn came_in(&mut self, index: usize, counted: u16) {
        if let Some(before) = self.0.get_mut(index) {
            before.get_or_insert(counted);
        }
    }

    /// The round starts since the player at `index` came in, of the match's
    /// `counted`; none for one that never did.
    pub(super) fn of(&self, index: usize, counted: u16) -> u16 {
        self.0
            .get(index)
            .copied()
            .flatten()
            .map_or(0, |before| counted.saturating_sub(before))
    }
}

#[cfg(test)]
mod tests {
    use srp_validate::world::freeze::FreezeTag;
    use survarium::v026g::match_msgs::snapshot::{Rules, SrpState, Timelimit};

    use super::super::{MatchEnd, Moment, Observed, RetireOrder, Settings};
    use super::*;
    use crate::v026g::tests::{Bench, MAP_BATTERIES};

    #[test]
    fn a_player_back_in_its_place_keeps_the_lives_it_had_there() {
        let mut lives = RoundLives::new(1);
        lives.push_place();
        lives.came_in(0, 1);
        lives.came_in(0, 4);
        assert_eq!([0, 1].map(|place| lives.of(place, 5)), [4, 0]);
    }

    /// A trusted world of a Freeze Tag whose rounds started again `starts`
    /// times (every one a double wipe's replay: no team has a point).
    fn world(starts: u16) -> Observed {
        let mut rule = FreezeTag::EMPTY.bytes();
        rule[9..11].copy_from_slice(&starts.to_le_bytes());
        let rule = FreezeTag::read(&rule).expect("a rule between two rounds");
        assert_eq!(rule.round_starts(), starts);
        let time = 60_000 * u32::from(starts);
        Observed {
            time,
            vouchers: 2,
            statistics: None,
            rules: Some(Rules {
                timelimit: Timelimit { start: Some(20_000), current: time, players_mask: 0b11, state: 2 },
                respawn: None,
                gather: None,
                tdm: None,
                own: SrpState::None,
                research: None,
                free_for_all: None,
                freeze_tag: Some(rule),
                artefact_hunt: None,
                catch_the_battery: None,
                arms_race: None,
                kills_deaths: Vec::new(),
                team_respawn: [true, true],
            }),
            standing: None,
            supplies: vec![None; 2],
            retire: RetireOrder::Teams(Default::default()),
        }
    }

    #[test]
    fn the_result_gives_a_late_joiner_the_round_starts_after_it_came_in() {
        // The test data has no map of a mode with rounds: the count is the
        // rule's in the world, whatever the map.
        let mut bench = Bench::growing(2, MAP_BATTERIES, Settings::default());
        // A match is made when its first client comes.
        bench.clients[0].connect();
        assert!(bench.until(1_000, |bench| bench.clients[0].model.options.is_some()));
        let now = bench.now();
        let game = bench.server.games.get_mut(&bench.match_id).expect("the match is running");
        game.roster_change(None, 0, true, 1_000, now);
        // Three rounds started again before the second player, two after.
        game.state = Some(world(3));
        game.roster_change(None, 1, true, 200_000, now);
        game.state = Some(world(5));
        let at = Moment { clock: 320_000, present: vec![true, true], events: game.events.len() };
        let result = game.build_result(MatchEnd::ModeRule, &at);
        assert_eq!(result.players.iter().map(|player| player.round_starts).collect::<Vec<_>>(), [5, 2]);
    }
}
