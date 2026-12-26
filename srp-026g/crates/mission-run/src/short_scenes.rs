//! What a match does for the story's short scenes with the camera: whether the players have gathered for one, how long
//! each of its shots lasts in their languages, who wants to skip it, and what their panels are told of that.

#![forbid(unsafe_code)]

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use mission::cutscene::{Cutscene, Needs};
use mission::{Name, Text};

use super::in_play::Scene;
use super::run::{Gathered, Round, Run};
use super::scenes::Readers;
use super::tell::Told;

/// The room's owner has the match's first place: of two players the owner decides.
const OWNER: usize = 0;

#[derive(Default)]
pub struct ShortScenes {
    /// Who wants to skip the scene that holds the players.
    wish: BTreeSet<usize>,
    /// What the panel of each player was last told of that.
    told: BTreeMap<usize, String>,
}

impl ShortScenes {
    /// Takes the short scene on to this moment. What its steps bring about is added to the `round`.
    pub fn round(&mut self, run: &mut Run, scene: &Scene, round: &mut Round) {
        let now = scene.sight.at + scene.held_for;
        run.forget_the_gone(|player| scene.sight.players.contains_key(&player));
        if let Some(uncast) = run.uncast(scene.world) {
            let mission = run.shared_mission();
            let is_alarmed = is_alarmed(&mission.cutscenes[&uncast.scene], run, scene);
            if is_alarmed || now >= uncast.until {
                round.append(run.give_up(&uncast, is_alarmed, now, scene.world));
            }
        } else if let Some((name, until)) = run.gathering() {
            let mission = run.shared_mission();
            let cutscene = &mission.cutscenes[name];
            if has_gathered(cutscene, run, scene) {
                let gathered = Gathered { actors: actors(cutscene, run, scene), far: far(cutscene, run, scene) };
                round.append(run.gathered(Some(gathered), now, scene.world));
            } else if now >= until {
                round.append(run.gathered(None, now, scene.world));
            }
        }
        round.append(run.show_goes_on(now, scene.world));
    }

    /// Says how long the shots that have just begun last, in the slowest of the players' languages, and takes their
    /// first steps.
    pub fn time_the_shots(&mut self, run: &mut Run, scene: &Scene, round: &mut Round, read_for: &dyn Fn(&Run, &Text) -> Duration) {
        let mission = run.shared_mission();
        let lasts = |(name, shot): (&Name, usize)| {
            let shot = mission.cutscenes[name].shot(shot);
            shot.camera_time(&|line| read_for(run, line))
        };
        let lasts: Vec<Duration> = run.shots_to_time().map(lasts).collect();
        if lasts.is_empty() {
            return;
        }
        let now = scene.sight.at + scene.held_for;
        run.time_shots(now, lasts);
        round.append(run.show_goes_on(now, scene.world));
    }

    /// The player at this place wants to skip the scene.
    pub fn wants_to_skip(&mut self, from: usize, run: &Run) {
        if run.camera().is_some() {
            self.wish.insert(from);
        }
    }

    /// Skips the scene if enough of those who can read of it want to, and says what their panels are to be told.
    pub fn count_the_wishes(&mut self, run: &mut Run, scene: &Scene, readers: &Readers, round: &mut Round) -> Vec<Told> {
        if run.camera().is_none() {
            self.wish.clear();
            let told = std::mem::take(&mut self.told).into_keys();
            let gone = told.filter(|to| readers.contains_key(to));
            return gone.map(|to| Told { to, line: skip_line(None) }).collect();
        }
        // A wish outlasts its player's panel, which may only be made anew; while it is away, it is not counted.
        let present: BTreeSet<usize> = self.wish.iter().copied().filter(|from| readers.contains_key(from)).collect();
        let (wanted, of) = (present.len(), readers.len());
        if is_skipped(&present, readers) {
            round.append(run.skip(scene.sight.at + scene.held_for, scene.world));
        }
        let mut lines = Vec::new();
        for &to in readers.keys() {
            let line = skip_line(Some((wanted, of, self.wish.contains(&to))));
            if self.told.get(&to) != Some(&line) {
                self.told.insert(to, line.clone());
                lines.push(Told { to, line });
            }
        }
        lines
    }

    /// The panel of the player at this place shows nothing of the scene: it is new, or gone.
    pub fn forget_panel(&mut self, place: usize) {
        self.told.remove(&place);
    }
}

/// What a panel is told of the skip: so many of so many want it, and whether its player is one of them. None: there
/// is nothing to skip any more.
fn skip_line(count: Option<(usize, usize, bool)>) -> String {
    match count {
        Some((wanted, of, is_mine)) => format!("X {wanted} {of} {}|", u8::from(is_mine)),
        None => "X -|".to_owned(),
    }
}

/// One player ends it at once; of two the room's owner does; of more, more than half of them.
fn is_skipped(wish: &BTreeSet<usize>, readers: &Readers) -> bool {
    match readers.len() {
        2 if readers.contains_key(&OWNER) => wish.contains(&OWNER),
        players => wish.len() * 2 > players,
    }
}

/// The places of the players who are the scene's actors: of the living who stand, the nearest to its mark first, and
/// of two as near the one of the lower place. A scene with no mark takes them by their places.
fn actors(cutscene: &Cutscene, run: &Run, scene: &Scene) -> Vec<usize> {
    let mark = cutscene.mark.as_ref().map(|mark| run.mission().map.points[mark].position);
    let away = |player: usize| mark.and_then(|mark| scene.around.away(player, mark));
    let standing = scene.sight.players.keys().copied().filter(|player| !scene.sight.down.contains_key(player));
    nearest(standing.map(|player| (player, away(player))), usize::from(cutscene.players))
}

/// The places of the living players who stand farther from the scene's mark than its `far-return`.
fn far(cutscene: &Cutscene, run: &Run, scene: &Scene) -> Vec<usize> {
    let (Some(limit), Some(mark)) = (cutscene.far_return, &cutscene.mark) else {
        return Vec::new();
    };
    let mark = run.mission().map.points[mark].position;
    let is_far = |&player: &usize| scene.around.away(player, mark).is_some_and(|metres| metres > limit.0);
    scene.sight.players.keys().copied().filter(|player| !scene.sight.down.contains_key(player) && is_far(player)).collect()
}

/// The first `most` of these places, by how far each is, then by the place; one who is nowhere comes last.
fn nearest(players: impl Iterator<Item = (usize, Option<f64>)>, most: usize) -> Vec<usize> {
    let mut players: Vec<(usize, f64)> = players.map(|(place, away)| (place, away.unwrap_or(f64::INFINITY))).collect();
    players.sort_by(|one, other| one.1.total_cmp(&other.1).then(one.0.cmp(&other.0)));
    players.into_iter().take(most).map(|(place, _)| place).collect()
}

/// Whether the scene needs calm, and a foe near its mark is alarmed.
fn is_alarmed(cutscene: &Cutscene, run: &Run, scene: &Scene) -> bool {
    let (Some(needs), Some(mark)) = (&cutscene.needs, &cutscene.mark) else {
        return false;
    };
    let mark = run.mission().map.points[mark].position;
    scene.around.is_foe_alarmed_within(mark, needs.calm_within.0)
}

/// Whether what the scene needs holds: no player is down, none is in a fight wherever he stands, no living foe is near
/// its mark, and every living player stands near it. A scene that needs nothing has what it needs.
fn has_gathered(cutscene: &Cutscene, run: &Run, scene: &Scene) -> bool {
    let (Some(needs), Some(mark)) = (&cutscene.needs, &cutscene.mark) else {
        return true;
    };
    let Needs { calm_within, together, wait: _ } = *needs;
    let mark = run.mission().map.points[mark].position;
    let is_near = |&player: &usize| scene.around.away(player, mark).is_some_and(|metres| metres <= together.0);
    scene.sight.down.is_empty()
        && !scene.sight.players.is_empty()
        && scene.sight.players.keys().all(is_near)
        && !is_in_a_fight(scene)
        && !scene.around.is_foe_within(mark, calm_within.0)
}

/// Whether a foe sees one of the players, or somebody has just been shooting at one.
fn is_in_a_fight(scene: &Scene) -> bool {
    let sight = &scene.sight;
    sight.players.keys().any(|player| sight.threatened.contains(player) || sight.under_fire.contains(player))
}
