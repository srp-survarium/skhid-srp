//! What the server commands a mission's games ([`mission_rule::Command`]): on whose lane, and what got lost.

use mission_rule::{Command, Place, State};

use super::super::RELAY_TAKEN_MS;

/// The latest time whose plays no game can change any more in a world of the time `now`. None: it can change them all.
pub(super) fn settled(now: u32) -> Option<u32> {
    now.checked_sub(RELAY_TAKEN_MS)
}

/// What the games were commanded and no world has shown yet, each with the time after its last value. A line that
/// carries nothing for a while loses a command, and in a match of one game no other game shows that it is missing.
#[derive(Debug, Default)]
pub(super) struct Commanded(Vec<(u32, Command)>);

impl Commanded {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn add(&mut self, at: u32, command: Command) {
        self.0.retain(|&(_, earlier)| !command.replaces(earlier));
        self.0.push((at, command));
    }

    /// What was commanded for this place does not matter any more.
    pub(super) fn forget(&mut self, place: usize) {
        self.0.retain(|(_, command)| command.place() != Some(named(place)));
    }

    /// What has to be commanded again, by the rule of a world of this time that the match trusts.
    pub(super) fn missing(&mut self, time: u32, rule: &State) -> Vec<Command> {
        let settled = settled(time);
        let settled = self.0.extract_if(.., |(at, _)| settled.is_some_and(|settled| *at <= settled));
        let commands = settled.map(|(_, command)| command);
        commands.filter(|&command| !rule.has(command)).collect()
    }
}

/// The place on whose lane the games are told of a command: the one that it is about, or else a body's. A player's game
/// that comes back is not told what lies on its own player's lane.
pub(super) fn lane_of(command: Command, bodies: &[usize]) -> usize {
    let own = command.place().map(|place| usize::from(place.get()));
    own.or(bodies.first().copied()).unwrap_or(0)
}

/// The match's place at `index`, as a command names it.
pub(super) fn named(index: usize) -> Place {
    let place = u8::try_from(index).ok().and_then(Place::new);
    place.expect("a match has no more places than a command can name")
}

#[cfg(test)]
mod tests {
    use mission_rule::{CharacterRow, Life, PointRow, Verdict};

    use super::*;

    fn spawn(place: usize, point: u16) -> Command {
        let point = PointRow::new(point).expect("a row");
        let character = CharacterRow::new(0).expect("a row");
        Command::Spawn { place: named(place), life: Life { point, character } }
    }

    fn played(commands: &[Command]) -> State {
        let mut rule = State::EMPTY;
        for value in commands.iter().flat_map(|command| command.values()) {
            rule.step(named(0), value);
        }
        rule
    }

    #[test]
    fn a_command_goes_on_the_lane_of_its_place_and_the_verdict_on_a_bodys() {
        assert_eq!(lane_of(spawn(5, 7), &[2, 3, 4, 5]), 5);
        assert_eq!(lane_of(Command::End(Verdict::Won), &[2, 3, 4, 5]), 2);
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
