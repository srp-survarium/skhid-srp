//! What the server commands a mission's games ([`mission_rule::Command`]): on whose lane, and what got lost.

use std::collections::BTreeMap;

use mission_rule::{Command, Place, State};

use super::super::RELAY_TAKEN_MS;

/// The latest time whose plays no game can change any more in a world of the time `now`. None: it can change them all.
pub(super) fn settled(now: u32) -> Option<u32> {
    now.checked_sub(RELAY_TAKEN_MS)
}

/// What the games were commanded and no world has shown yet. A line that carries nothing for a while loses a command, as its
/// values go no more once a game could not take them at their ticks, and in a match of one game no other game shows that it is
/// missing.
#[derive(Debug, Default)]
pub(super) struct Commanded {
    /// Each with the time after its last value.
    open: Vec<(u32, Command)>,
    /// How many commands about a place, or about none, were lost or given up.
    lost: BTreeMap<Option<u8>, usize>,
}

impl Commanded {
    pub(super) fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    pub(super) fn add(&mut self, at: u32, command: Command) {
        self.open.retain(|&(_, earlier)| !command.replaces(earlier));
        self.open.push((at, command));
    }

    /// The place on whose lane the games are told of a command: the one that it is about, or else a body's. A player's game that
    /// comes back is not told what lies on its own player's lane. After each command that was lost it is the next body's: a late
    /// copy of an old value could else come between the new ones. None: there is no body, or it is about a place that is none.
    pub(super) fn lane_of(&self, command: Command, bodies: &[usize]) -> Option<usize> {
        let of_a_body = |place: Place| bodies.iter().position(|&body| body == usize::from(place.get()));
        let first = match command.place() {
            // A player's hands, and where he stands, are told of on a body's lane too.
            Some(place) if matches!(command, Command::Job { .. } | Command::Teleport { .. } | Command::Stow { .. } | Command::Direct { .. } | Command::Pair { .. }) => {
                of_a_body(place).unwrap_or(0)
            }
            // Spread over the other lanes: on the first, where the players are held from, they would hold that up.
            Some(place) if matches!(command, Command::Keep(_)) => usize::from(place.get()) + 1,
            // Not on the man's own lane, where it would wait behind the motion that it goes with.
            Some(place) if matches!(command, Command::Ease { .. }) => of_a_body(place)? + 1,
            Some(place) => of_a_body(place)?,
            None => 0,
        };
        let lost = self.lost.get(&about(command)).copied().unwrap_or(0);
        bodies.get((first + lost).checked_rem(bodies.len())?).copied()
    }

    /// A command about this place was lost on the way, as its sender has found out: what follows goes on another lane.
    pub(super) fn lost_one(&mut self, place: usize) {
        *self.lost.entry(Some(named(place).get())).or_default() += 1;
    }

    /// What was commanded for this place does not matter any more, for it did not come.
    pub(super) fn give_up(&mut self, place: usize) {
        let place = named(place);
        self.open.retain(|(_, command)| command.place() != Some(place));
        *self.lost.entry(Some(place.get())).or_default() += 1;
    }

    /// Nothing of what was commanded matters any more.
    pub(super) fn give_all_up(&mut self) {
        self.open.clear();
    }

    /// What has to be commanded again, by the rule of a world of this time that the match trusts.
    pub(super) fn missing(&mut self, time: u32, rule: &State) -> Vec<Command> {
        let settled = settled(time);
        let settled = self.open.extract_if(.., |(at, _)| settled.is_some_and(|settled| *at <= settled));
        let commands = settled.map(|(_, command)| command);
        let missing: Vec<Command> = commands.filter(|&command| !rule.has(command)).collect();
        for &command in &missing {
            *self.lost.entry(about(command)).or_default() += 1;
        }
        missing
    }
}

fn about(command: Command) -> Option<u8> {
    command.place().map(Place::get)
}

/// The match's place at `index`, as a command names it.
pub(super) fn named(index: usize) -> Place {
    Place::of_index(index).expect("a match has no more places than a command can name")
}

#[cfg(test)]
mod tests {
    use mission_rule::tables::{Character, Point};
    use mission_rule::{CharacterRow, Comes, Landing, Life, PLACES, PointRow, Spot, Tables, Verdict};

    use super::*;

    fn spawn(place: usize, point: u16) -> Command {
        let point = PointRow::new(point).expect("a row");
        let character = CharacterRow::new(0).expect("a row");
        Command::Spawn { place: named(place), life: Life { point, character }, comes: Comes::New }
    }

    fn played(commands: &[Command]) -> State {
        let mut rule = State::EMPTY;
        let bodies = (2..PLACES).filter_map(Place::new).collect();
        let tables = Tables::of(bodies, &[Point::default()], &[Character::default()], &[]).expect("rows");
        for value in commands.iter().flat_map(|command| command.values()) {
            rule.step(&tables, 0, named(0), value);
        }
        rule
    }

    #[test]
    fn a_command_goes_on_the_lane_of_its_place_and_the_verdict_on_a_bodys() {
        let commanded = Commanded::default();
        assert_eq!(commanded.lane_of(spawn(5, 7), &[2, 3, 4, 5]), Some(5));
        assert_eq!(commanded.lane_of(Command::End(Verdict::Won), &[2, 3, 4, 5]), Some(2));
        assert_eq!(commanded.lane_of(Command::End(Verdict::Won), &[]), None, "no player's");
        assert_eq!(commanded.lane_of(spawn(0, 7), &[2, 3]), None, "a player's place");
    }

    #[test]
    fn a_man_is_eased_on_the_lane_next_to_his_own_so_that_it_does_not_wait_behind_his_motion() {
        let commanded = Commanded::default();
        let to = Spot::at([1.0, 1.0], 0.0);
        let ease = |place| Command::Ease { place: named(place), to };
        assert_eq!(commanded.lane_of(ease(3), &[2, 3, 4]), Some(4));
        assert_eq!(commanded.lane_of(ease(4), &[2, 3, 4]), Some(2));
        assert_eq!(commanded.lane_of(ease(2), &[2]), Some(2), "there is no other");
    }

    #[test]
    fn a_teleport_that_got_lost_is_not_done_late() {
        let mut commanded = Commanded::default();
        let landing = Landing::on(PointRow::new(0).expect("a row"));
        for (place, to) in [(0, None), (2, Some(landing))] {
            commanded.add(5_000, Command::Teleport { place: named(place), to });
        }
        commanded.add(5_000, Command::Ease { place: named(2), to: Spot::at([0.0, 0.0], 0.0) });
        assert_eq!(commanded.missing(60_000, &State::EMPTY), []);
    }

    #[test]
    fn what_follows_a_lost_command_goes_on_the_next_bodys_lane() {
        let bodies = [2, 3, 4];
        let (life, end) = (spawn(4, 7), Command::End(Verdict::Won));
        let mut commanded = Commanded::default();
        let mut lanes = Vec::new();
        for _ in 0..3 {
            commanded.give_up(4);
            lanes.push(commanded.lane_of(life, &bodies));
        }
        assert_eq!(lanes, [2, 3, 4].map(Some), "never a player's");
        assert_eq!([commanded.lane_of(spawn(3, 7), &bodies), commanded.lane_of(end, &bodies)], [3, 2].map(Some), "the others keep theirs");
        commanded.add(5_000, end);
        assert_eq!(commanded.missing(60_000, &State::EMPTY), [end]);
        assert_eq!(commanded.lane_of(end, &bodies), Some(3));
        commanded.give_up(2);
        assert_eq!(commanded.lane_of(spawn(2, 7), &[2]), Some(2), "there is no other");
    }

    #[test]
    fn a_command_that_the_settled_world_does_not_have_is_missing_once() {
        let (has, lacks) = (spawn(4, 7), Command::End(Verdict::Won));
        let rule = played(&[has]);
        let mut commanded = Commanded::default();
        commanded.add(5_000, has);
        commanded.add(5_100, lacks);
        assert_eq!(commanded.missing(5_100 + RELAY_TAKEN_MS - 1, &rule), [], "it may still come");
        assert_eq!(commanded.missing(5_100 + RELAY_TAKEN_MS, &rule), [lacks]);
        assert_eq!(commanded.missing(60_000, &rule), [], "whoever sends it again adds it again");
    }

    #[test]
    fn what_a_newer_command_replaced_is_not_missing() {
        let (first, second, other) = (spawn(4, 7), spawn(4, 8), spawn(5, 7));
        let mut commanded = Commanded::default();
        for command in [first, other, second] {
            commanded.add(5_000, command);
        }
        assert_eq!(commanded.missing(60_000, &played(&[other])), [second]);
    }
}
