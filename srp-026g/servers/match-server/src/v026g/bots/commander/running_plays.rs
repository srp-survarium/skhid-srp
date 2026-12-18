//! A stage of the commander pass (`commander.rs`): who runs what now, told to the team: searches, stations, Crossfires, position plays, raids and
//! Research's capturers' stands; and the batteries announced.

use super::super::{Go, plays};
use super::CommanderPass;

impl CommanderPass<'_> {
    /// Who runs what now, told to the team: searches, stations, Crossfires, position plays and raids; and the batteries
    /// announced.
    pub(super) fn stage_running_plays(&mut self) {
        let Self { team, view, .. } = *self;
        // The bots checking spawners' spots now, and where (no more of
        // them than batteries missing, and apart, `plays::collect`).
        let searching = self
            .bots
            .iter()
            .flatten()
            .filter(|b| b.team == team)
            .filter_map(|b| match b.playing.assignment.as_ref()? {
                a if a.kind == plays::PlayKind::Collect => match a.target {
                    plays::TargetRef::Spawner(index) => Some((b.place, index)),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        self.teams[usize::from(team)].knowledge.running.searching = searching;
        // The bots in a Station play now (timed batteries: they look for a battery just announced, `plays::collect`).
        let stationed = self
            .bots
            .iter()
            .flatten()
            .filter(|b| b.team == team)
            .filter(|b| b.playing.assignment.as_ref().is_some_and(|a| a.kind == plays::PlayKind::Station))
            .map(|b| b.place)
            .collect();
        self.teams[usize::from(team)].knowledge.running.stationed = stationed;
        // Timed batteries: when the team first saw the batteries announced so far (a new count is a battery's message).
        if let Some(placed) = view.battery_clock.map(|clock| clock.placed) {
            let knowledge = &mut self.teams[usize::from(team)].knowledge;
            if knowledge.loose.announced.is_none_or(|announced| announced.placed != placed) {
                knowledge.loose.announced = Some(crate::v026g::bots::know::Announced { placed, at: view.clock });
            }
        }
        // [A192] The bots running Crossfire now, and on which choke.
        let crossfiring = self
            .bots
            .iter()
            .flatten()
            .filter(|b| b.team == team)
            .filter_map(|b| b.playing.assignment.as_ref().filter(|a| a.kind == plays::PlayKind::Crossfire).map(|a| (b.place, a.target)))
            .collect();
        self.teams[usize::from(team)].knowledge.running.crossfiring = crossfiring;
        // [posts apart] The bots running a position play now.
        let posts = self
            .bots
            .iter()
            .flatten()
            .filter(|b| b.team == team)
            .filter_map(|b| b.playing.assignment.as_ref().filter(|a| a.kind.takes_post()).map(|a| (b.place, a.kind)))
            .collect();
        self.teams[usize::from(team)].knowledge.running.posts = posts;
        let raiders = self
            .bots
            .iter()
            .flatten()
            .filter(|b| b.team == team)
            .filter_map(|b| {
                b.playing.assignment.as_ref().filter(|a| a.kind == plays::PlayKind::Raid)?;
                let p = view.place(b.place).filter(|p| p.alive)?;
                let at = match b.playing.intent.go {
                    Go::To { at, .. } => at,
                    Go::Stay => p.feet,
                };
                Some((b.place, at))
            })
            .collect();
        self.teams[usize::from(team)].knowledge.running.raiders = raiders;
        // [Research] The bots running a Capture inside a unit, and the stand each holds or goes to.
        let capture_stands = self
            .bots
            .iter()
            .flatten()
            .filter(|b| b.team == team)
            .filter_map(|b| {
                let plays::TargetRef::Unit(unit) = b.playing.assignment.as_ref().filter(|a| a.kind == plays::PlayKind::Capture)?.target
                else {
                    return None;
                };
                Some((b.place, unit, b.playing.running.as_ref()?.capture_stand()?))
            })
            .collect();
        self.teams[usize::from(team)].knowledge.running.capture_stands = capture_stands;
    }
}
