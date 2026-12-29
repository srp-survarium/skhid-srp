//! What a match does for the story's scenes in the world, which its players walk about in. A fight near those who play
//! holds one or cuts it (`on-fight`), so does walking away from it (`on-away`), and the death of one who plays a part
//! cuts it (`on-dead`). And it says when a man whom a `go` has sent somewhere is there.

#![forbid(unsafe_code)]

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::time::Duration;

use mission::cutscene::player_number;
use mission::scene::Scene as Staged;
use mission::story::Deed;
use mission::words::OnFight;
use mission::{Name, Played, Speaker};

use super::in_play::Scene;
use super::run::{Round, Run};
use super::tell::HEARD_WITHIN;
use super::watch::is_at;

/// So long nobody is threatened before what a fight has held goes on (a choice, the same for a talk and a scene: longer
/// than a foe is out of sight as he changes his cover).
pub(super) const QUIET_BEFORE: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct WorldScenes {
    /// By the name of each scene that plays.
    heeded: BTreeMap<Name, Heeded>,
}

/// What has befallen a scene that plays.
#[derive(Default)]
struct Heeded {
    /// When a fight last threatened it; None: none has since it last went on.
    threatened_at: Option<Duration>,
    /// Since when every player has been too far from it.
    away_since: Option<Duration>,
}

impl WorldScenes {
    /// Takes the scenes that play on to this moment. What comes of it is added to the `round`.
    pub fn round(&mut self, run: &mut Run, scene: &Scene, round: &mut Round) {
        say_who_has_arrived(run, scene);
        let mission = run.shared_mission();
        let playing: Vec<Name> = run
            .playing_now()
            .filter_map(|played| match played {
                Played::Scene(name) => Some(name.clone()),
                Played::Talk(_) | Played::Cutscene(_) => None,
            })
            .collect();
        self.heeded.retain(|name, _| playing.contains(name));
        for name in playing {
            let heeded = self.heeded.entry(name.clone()).or_default();
            heeded.heed(&name, &mission.scenes[&name], run, scene, round);
        }
    }
}

impl Heeded {
    fn heed(&mut self, name: &Name, staged: &Staged, run: &mut Run, scene: &Scene, round: &mut Round) {
        let now = scene.sight.at;
        let played = Played::Scene(name.clone());
        let mut parts = staged.roles.keys();
        if parts.any(|part| scene.sight.dead_men.contains(&run.man(part))) {
            round.append(run.break_off_for_death(&played, now, scene.world));
            return;
        }
        let fight = staged.on_fight.as_ref();
        let does = fight.map_or(OnFight::Pause, |fight| fight.does);
        if does != OnFight::Ignore && is_threatened(staged, scene) {
            if does == OnFight::Stop {
                round.append(run.break_off(&played, now, scene.world));
                return;
            }
            self.threatened_at = Some(now);
        }
        let is_fought = self.threatened_at.is_some_and(|at| now.saturating_sub(at) < QUIET_BEFORE);
        let away = staged.on_away.as_ref().filter(|away| is_deserted(staged, away.distance.0, scene));
        match away {
            None => self.away_since = None,
            Some(away) => {
                let is_new = self.away_since.is_none();
                let since = *self.away_since.get_or_insert(now);
                if now.saturating_sub(since) >= away.stop_after.duration() {
                    round.append(run.break_off(&played, now, scene.world));
                    return;
                }
                if let Some(call) = away.call.as_ref().filter(|_| is_new && !is_fought) {
                    round.deeds.extend(caller(staged, &played, run).map(|speaker| Deed::Say {
                        speaker,
                        line: call.clone(),
                        gesture: None,
                        shares: Vec::new(),
                        low: false,
                    }));
                }
            }
        }
        if is_fought || self.away_since.is_some() {
            run.hold(&played, now);
        } else if run.is_held(&played) {
            // What he says on coming back is for after a fight: to who walked away he says his last line again.
            let after_a_fight = self.threatened_at.take().is_some();
            let resume = fight.filter(|_| after_a_fight).and_then(|fight| fight.resume.clone());
            run.take_up(&played, resume, now);
        }
    }
}

/// Those who play in it, by the names under which the match knows them.
fn players_of(staged: &Staged) -> impl Iterator<Item = &Name> {
    staged.actors.iter().chain(staged.roles.keys())
}

/// Whether a fight threatens one who plays in it, an actor in it is already suspicious/alerted, or a player is near enough to hear them.
fn is_threatened(staged: &Staged, scene: &Scene) -> bool {
    let threatened = &scene.sight.threatened;
    let alerted = &scene.sight.alerted;
    let mut its_own = players_of(staged).filter_map(|name| scene.around.place_of(name));
    let mut hearers = threatened.iter().filter(|place| scene.sight.players.contains_key(place));
    its_own.any(|place| threatened.contains(&place) || alerted.contains(&place))
        || hearers.any(|&place| is_within(staged, place, HEARD_WITHIN, scene))
}

fn is_within(staged: &Staged, place: usize, metres: f64, scene: &Scene) -> bool {
    let mut distances = players_of(staged).filter_map(|name| scene.around.distance(place, name));
    distances.any(|distance| distance <= metres)
}

/// Whether there are players on their feet and every one of them is farther than this from all who play in it.
fn is_deserted(staged: &Staged, metres: f64, scene: &Scene) -> bool {
    let mut players = scene.sight.players.keys().peekable();
    players.peek().is_some() && !players.any(|&place| is_within(staged, place, metres, scene))
}

/// Who calls after those who walk away: who spoke last, or else the first who plays in it.
fn caller(staged: &Staged, played: &Played, run: &Run) -> Option<Speaker> {
    let spoke = run.last_speaker(played).cloned();
    spoke.or_else(|| players_of(staged).next().cloned().map(Speaker::Character))
}

/// So near to its point an actor who is a player has walked there, metres: his game stops him within 0.2.
const ACTOR_THERE_M: f64 = 0.5;

/// Whether the man whom this name means is at the point.
pub(super) fn has_arrived(run: &Run, scene: &Scene, who: &Name, to: &Name) -> bool {
    let map = &run.mission().map;
    // A short scene's actor is a player, and stops at the point itself.
    if let Some(number) = player_number(who) {
        let place = run.actors().get(usize::from(number) - 1);
        let feet = place.and_then(|place| scene.sight.players.get(place)).map(|player| player.feet);
        return feet.is_some_and(|feet| map.points[to].position.distance(feet) <= ACTOR_THERE_M);
    }
    let feet = scene.sight.men.get(&run.man(who));
    feet.is_some_and(|&feet| is_at(map, to, feet))
}

/// Tells the story of the men whom its sequences have sent somewhere and who are there.
fn say_who_has_arrived(run: &mut Run, scene: &Scene) {
    let there: Vec<(Name, Name)> = run
        .walks()
        .filter(|(who, to)| has_arrived(run, scene, who, to))
        .map(|(who, to)| (who.clone(), to.clone()))
        .collect();
    there.iter().for_each(|(who, to)| run.arrived(who, to));
}
