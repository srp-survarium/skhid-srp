//! The story of a mission in its match. Ten times a second the match looks at itself, the story goes on by what it sees, and
//! what comes of that is done: panels are told their lines, people are brought into the match, and in the end the match is
//! over with the story's verdict.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;
use std::time::Instant;

use mapdata::Vec3;
use ::mission::cast::Changed;
use ::mission::map::Position;
use ::mission::borrowed::Screen;
use ::mission::cast::Cast;
use ::mission::encounter::OrderWay;
use ::mission::story::{Deed, Goggled, Partners, Timing};
use ::mission::words::WornThing;
use ::mission::{Company, Drawn, Mission, Name, Seconds, Speaker, Who};
use mission_rule::{Command, Friendly, Places, PointRow, Track, Verdict};
use srp_validate::panel::Line;

use survarium::v026g::lobby::{MissionPage, PanelSpoke};

use super::driven::MAP_HOLD_CAP;
use super::mission_view::reckoned;
use super::mission::{KeptThing, Standing, Start, Waits};
use super::restart::Restart;
use mission_run::black::LeftBlack;
use super::story_music::FightWatch;
use super::mission::teleports::Ordered;
use mission_run::teleport::{Sight, WHOLE_BLACK_MS};
use crate::v026g::missions::{self, CalmHappens};
use super::{Game, MatchEnd, Moment};
use crate::v026g::bots::{ArmSignal, Bangs, GroupsKept};
use crate::v026g::missions::shots::{self, Meant};
use crate::v026g::missions::{Presence, run_of};
use mission_run::doors::DoorNow;
use mission_run::blame::Fire;
use mission_run::in_play::{Due, InPlay, Kept};
use mission_run::run::{Camera, Noted};
use crate::v026g::missions::observer::{Observer, Reckoning};
use mission_run::run::{End, Mark, NoStage};
use crate::v026g::missions::Sought;
use crate::v026g::missions::story_clock::{StoryClock, StoryTime};
use mission_run::tell::Told;
use crate::v026g::missions::unseen::{is_clear, position};

#[cfg(test)]
mod watched;

#[cfg(test)]
pub(crate) use watched::Watched;

/// What a look at the match brought about.
#[derive(Default)]
struct Look {
    due: Vec<Due>,
    /// Who signals with his arm.
    signals: Vec<(usize, ArmSignal)>,
    /// Who has turned to what he points at and makes his gesture now.
    pointed: Vec<(usize, Name)>,
    at_the_sites: Vec<CalmHappens>,
}

/// In milliseconds, from one look at the match to the next.
const LOOKS_EVERY: u32 = 100;
/// In milliseconds. The story begins with the play, or as soon as the match's map is read; so long it waits for that.
pub(super) const WAITS_FOR_ITS_MAP: u32 = MAP_HOLD_CAP.as_millis() as u32;

/// The times it is asked by are the match's, in milliseconds; what comes of them is in its clock's time.
pub(super) struct Story {
    pub(super) mission: Arc<Drawn>,
    clock: StoryClock,
    course: Course,
    observer: Observer,
    /// What the panels of the players at these places have said since the last look.
    said: Vec<(usize, String)>,
    /// The mission report of the player at each of these places, for his results.
    pages: BTreeMap<usize, MissionPage>,
    /// The groups a man of which has called for help since the last look.
    called: Vec<Name>,
    /// Which group a man of which other has heard shout since the last look: the shouting one first.
    shouted: Vec<(Name, Name)>,
    /// The groups whose camps have been ordered back since the last look, and how.
    ordered_back: Vec<(Name, OrderWay)>,
    /// The fights as the music hears them, and whether one has begun since the last thing done.
    fights: FightWatch,
    fight_began: bool,
    /// The short scene whose camera holds the players, and what the games were last told that they see.
    shown: Option<(Name, Camera)>,
    /// Since when the games have been told that the picture is black, while they still are.
    black_since: Option<u32>,
    /// The teleports of this round's steps, which are settled once it is known what the players see.
    teleports: Vec<Ordered>,
    /// The bodies that the games were last told to keep from harm.
    guarded: Places,
    /// How far it has heard what the players fire and throw.
    bangs: Bangs,
    /// For tests: what a trial asks of the story.
    #[cfg(test)]
    watched: Watched,
    /// Of the last checkpoint that the mission has come to; None before it begins.
    checkpoint: Option<Checkpoint>,
    /// The restart that is under way.
    restart: Option<Restart>,
    /// How often the squad has gone back.
    restarts: u8,
    /// The run was put back, and has not yet gone on from its checkpoint.
    resumes: bool,
    /// The light that a step last turned the sky to; none while it has the one the mission began with.
    pub(super) light: Option<Name>,
    pub(super) left_black: LeftBlack,
}

/// What a restart puts back. Which traps lay, the people keep ([`super::mission::People::keep`]).
#[derive(Clone)]
pub(super) struct Checkpoint {
    story: Kept,
    /// The story's time at which it was kept.
    at: StoryTime,
    pub(super) people: Standing,
    pub(super) thing: Option<KeptThing>,
    pub(super) light: Option<Name>,
    pub(super) doors: BTreeMap<Name, DoorNow>,
    pub(super) groups: GroupsKept,
    /// The respawn group where the players and their friends begin,
    pub(super) group: Name,
    /// and the first row of its points.
    from: PointRow,
}

/// How far the story is.
enum Course {
    /// It has not begun.
    Waits,
    Runs { play: InPlay, next_look: u32 },
    /// `at`: the match as it stood at the verdict, which its result judges the players by.
    Ended { verdict: Verdict, at: Moment, stashes_found: u8 },
}

impl Story {
    pub(super) fn of(mission: Arc<Drawn>) -> Story {
        Story {
            mission,
            clock: StoryClock::default(),
            course: Course::Waits,
            observer: Observer::default(),
            said: Vec::new(),
            pages: BTreeMap::new(),
            called: Vec::new(),
            shouted: Vec::new(),
            ordered_back: Vec::new(),
            fights: FightWatch::default(),
            fight_began: false,
            shown: None,
            black_since: None,
            teleports: Vec::new(),
            guarded: Places::default(),
            #[cfg(test)]
            watched: Watched::default(),
            checkpoint: None,
            bangs: Bangs::default(),
            restart: None,
            restarts: 0,
            resumes: false,
            light: None,
            left_black: LeftBlack::Nothing,
        }
    }

    pub(super) fn restart(&self) -> Option<Restart> {
        self.restart
    }

    pub(super) fn set_restart(&mut self, restart: Option<Restart>) {
        self.restart = restart;
    }

    pub(super) fn restarts(&self) -> u8 {
        self.restarts
    }

    /// The first row of the points at which the players begin after a restart. None before the mission begins.
    pub(super) fn checkpoint_row(&self) -> Option<PointRow> {
        self.checkpoint.as_ref().map(|checkpoint| checkpoint.from)
    }

    pub(super) fn kept_thing(&self) -> Option<KeptThing> {
        self.checkpoint.as_ref().and_then(|checkpoint| checkpoint.thing)
    }

    /// Men are of other groups than before: what the story asks and orders goes by this mission from now on.
    pub(super) fn knows_the_cast_of(&mut self, mission: &Arc<Drawn>) {
        self.mission = mission.clone();
    }

    pub(super) fn clock_mut(&mut self) -> &mut StoryClock {
        &mut self.clock
    }

    /// Takes the run back to the last checkpoint, its `nth` restart, at this time of the match: the story, its clock and
    /// what the server has heard since. Gives what was kept, for the others to put back theirs.
    pub(super) fn put_back(&mut self, nth: u8, time: u32) -> Option<Checkpoint> {
        let kept = self.checkpoint.clone()?;
        let Course::Runs { play, next_look } = &mut self.course else {
            return None;
        };
        play.put_back(kept.story.clone());
        *next_look = time;
        self.clock.set_back(kept.at, time);
        self.observer = Observer::default();
        self.said.clear();
        self.called.clear();
        self.shouted.clear();
        self.ordered_back.clear();
        self.restarts = nth;
        self.light.clone_from(&kept.light);
        Some(kept)
    }

    /// The restart is over: the story's clock goes on from this time of the match, and the run from its checkpoint.
    pub(super) fn go_on(&mut self, time: u32) {
        self.clock.go_on(time);
        self.restart = None;
        self.resumes = true;
        self.left_black = LeftBlack::Looks;
        // What the camera showed in the run that ended is not on the games' screens: the black is.
        self.shown = None;
    }

    /// Whether the story has not looked yet since it was last put back.
    pub(super) fn has_to_look(&self) -> bool {
        self.resumes
    }

    /// The camera that the games are told to show; none outside a short scene.
    pub(super) fn picture(&self) -> Option<Camera> {
        self.shown.as_ref().map(|&(_, camera)| camera)
    }

    /// The part of the player at this place ends now, whose panel `spoke`: what the story shows him as of now is kept for
    /// his results. After the verdict the story shows nothing new, and keeps what it kept at it.
    pub(super) fn keep_page(&mut self, place: usize, spoke: PanelSpoke) {
        if let Course::Runs { play, .. } = &self.course
            && let Some(facts) = play.facts(place)
        {
            self.pages.insert(place, MissionPage::new(spoke, facts.clone()));
        }
    }

    /// The report of the player at this place for his results; None where his panel never spoke.
    pub(super) fn page(&self, place: usize) -> Option<&MissionPage> {
        self.pages.get(&place)
    }

    /// A trusted world's word on the players' fire on their own; `name_of` a player's place.
    pub(super) fn hears_fire(&mut self, fire: &Fire, name_of: impl Fn(usize) -> String) {
        if let Course::Runs { play, .. } = &mut self.course {
            play.hears_fire(fire, name_of);
        }
    }

    /// A trusted world's sums of what the players have done to each body; `bodies`: the story's characters, each with his
    /// body's place in the match.
    pub(super) fn hears_hurt(&mut self, sums: &Friendly, bodies: &[(Name, usize)]) {
        if let Course::Runs { play, .. } = &mut self.course {
            play.hears_hurt(sums, bodies);
        }
    }

    /// For tests: the mission as this match has it, and the stage it is in. None: the story has not begun, or it is over.
    #[cfg(test)]
    pub(super) fn now(&self) -> (&Mission, Option<&Name>) {
        let stage = match &self.course {
            Course::Runs { play, .. } => Some(play.stage()),
            Course::Waits | Course::Ended { .. } => None,
        };
        (&self.mission, stage)
    }

    /// For tests: keeps from now on whether each of these conditions holds.
    #[cfg(test)]
    pub(super) fn watch_for(&mut self, conditions: Vec<::mission::condition::Condition>) {
        self.watched = Watched::asking(conditions);
    }

    #[cfg(test)]
    pub(super) fn watched(&self) -> &Watched {
        &self.watched
    }

    /// The panel of the player at this place says a line.
    pub(super) fn panel_says(&mut self, place: usize, line: &str) {
        self.said.push((place, line.to_owned()));
    }

    /// The game at this place has a new panel, which shows nothing yet.
    pub(super) fn panel_opens(&mut self, place: usize) {
        self.said.retain(|(from, _)| *from != place);
        if let Course::Runs { play, .. } = &mut self.course {
            play.panel_leaves(place);
        }
    }

    /// From this time on the player at this place holds the use key down, or not.
    pub(super) fn use_key(&mut self, place: usize, time: u32, is_down: bool) {
        self.observer.use_key(place, self.clock.at(time).duration(), is_down);
    }

    /// These are the places of the players whose voices are heard from now on.
    pub(super) fn hears(&mut self, speaking: BTreeSet<usize>) {
        self.observer.hears(speaking);
    }

    /// The player at this place holds the aim key down from now on, or not.
    pub(super) fn aim(&mut self, place: usize, is_down: bool) {
        self.observer.aim(place, is_down);
    }

    /// Whether the thing of this name has lost all its lives, in a story that runs.
    pub(super) fn is_destroyed(&self, target: &Name) -> bool {
        matches!(&self.course, Course::Runs { play, .. } if play.is_destroyed(target))
    }

    /// The team that has won, for the match's result: the players are team 0, and a lost mission is the others'. None: the
    /// story has no verdict, and nobody has won.
    pub(super) fn winner(&self) -> Option<u8> {
        match self.course {
            Course::Ended { verdict: Verdict::Won, .. } => Some(0),
            Course::Ended { verdict: Verdict::Lost, .. } => Some(1),
            Course::Waits | Course::Runs { .. } => None,
        }
    }

    /// The match as it stood at the story's verdict; `None`: it has none.
    pub(super) fn verdict_moment(&self) -> Option<&Moment> {
        match &self.course {
            Course::Ended { at, .. } => Some(at),
            Course::Waits | Course::Runs { .. } => None,
        }
    }

    /// Shots and blasts have done this damage to targets.
    pub(super) fn targets_shot(&mut self, taken: Vec<(Name, u32)>) {
        if let Course::Runs { play, .. } = &mut self.course {
            taken.iter().for_each(|(target, points)| play.target_shot(target, *points));
        }
    }

    /// How many stashes the squad had found at the verdict; 0 without one.
    pub(super) fn stashes_found(&self) -> u8 {
        match self.course {
            Course::Ended { stashes_found, .. } => stashes_found,
            Course::Waits | Course::Runs { .. } => 0,
        }
    }

    fn stashes_found_so_far(&self) -> u8 {
        let Course::Runs { play, .. } = &self.course else {
            return 0;
        };
        u8::try_from(play.stashes().filter(|&(_, is_found)| is_found).count()).unwrap_or(u8::MAX)
    }

    /// A man of the mission has opened a door.
    pub(super) fn door_opened(&mut self, door: Name, by: Who) {
        if let Course::Runs { play, .. } = &mut self.course {
            play.door_opened(door, by);
        }
    }

    /// A bear trap went off here. If it was one of the mission's, the story hears of it.
    pub(super) fn trap_went_off(&mut self, at: Position) {
        let Course::Runs { play, .. } = &mut self.course else {
            return;
        };
        for (name, trap) in &self.mission.traps {
            if trap.lies_at(at, &self.mission.map) {
                play.trap_tripped(name.clone());
            }
        }
    }

    /// The ambush of this name is sprung. It can be told at every look: the story hears of it once.
    pub(super) fn ambush_sprung(&mut self, name: &Name) {
        if let Course::Runs { play, .. } = &mut self.course {
            play.ambush_sprung(name.clone());
        }
    }

    /// Whether the radio at this point of the map works: it is no site's, or that of a site whose radio the story has not cut.
    pub(super) fn has_radio_at(&self, point: &Name) -> bool {
        let sites = self.mission.map.sites.iter();
        let mut there = sites.filter(|(_, site)| site.radio.as_ref() == Some(point));
        there.all(|(site, _)| match &self.course {
            Course::Runs { play, .. } => play.has_radio(site),
            Course::Waits | Course::Ended { .. } => true,
        })
    }

    /// The finds that have been found: a key among them opens its door. None unless the story runs.
    pub(super) fn found(&self) -> impl Iterator<Item = &Name> {
        let play = match &self.course {
            Course::Runs { play, .. } => Some(play),
            Course::Waits | Course::Ended { .. } => None,
        };
        play.into_iter().flat_map(|play| play.finds().filter(|(_, _, is_found)| *is_found).map(|(name, ..)| name))
    }

    /// The mission's finds as they stand: the world shows one with a model until it is found. None unless the story runs.
    pub(super) fn sought(&self) -> impl Iterator<Item = Sought<'_>> {
        let play = match &self.course {
            Course::Runs { play, .. } => Some(play),
            Course::Waits | Course::Ended { .. } => None,
        };
        play.into_iter().flat_map(|play| play.finds().map(|(name, _, is_found)| Sought { name, is_found }))
    }

    /// The mission's lamps, fires and smokes by their names, and whether each is on. None of them unless the story runs.
    pub(super) fn effects(&self) -> impl Iterator<Item = (&Name, bool)> {
        let play = match &self.course {
            Course::Runs { play, .. } => Some(play),
            Course::Waits | Course::Ended { .. } => None,
        };
        play.into_iter().flat_map(|play| play.effects().map(|(name, _, on)| (name, on)))
    }

    /// What the story says of the squad's night vision; none unless it runs.
    pub(super) fn night_vision(&self) -> Goggled {
        match &self.course {
            Course::Runs { play, .. } => play.night_vision(),
            Course::Waits | Course::Ended { .. } => Goggled::Taken,
        }
    }

    /// Whether this man of the mission sees in the dark and wears goggles; nobody does unless the story runs.
    pub(super) fn has_night_vision(&self, man: usize) -> bool {
        matches!(&self.course, Course::Runs { play, .. } if play.has_night_vision(man))
    }

    /// Whether this man of the mission has his goggles pushed up.
    pub(super) fn has_goggles_up(&self, man: usize) -> bool {
        matches!(&self.course, Course::Runs { play, .. } if play.has_goggles_up(man))
    }

    /// What this man of the mission wears on his back; nothing while the story does not run.
    pub(super) fn wears(&self, man: usize) -> Option<WornThing> {
        match &self.course {
            Course::Runs { play, .. } => play.wears(man),
            Course::Waits | Course::Ended { .. } => None,
        }
    }

    pub(super) fn is_due(&self, time: u32) -> bool {
        match self.course {
            Course::Waits => true,
            Course::Runs { next_look, .. } => next_look <= time,
            Course::Ended { .. } => false,
        }
    }

    /// Who plays each part of the story's scenes.
    fn parts(&self) -> BTreeMap<Name, usize> {
        match &self.course {
            Course::Runs { play, .. } => play.parts().clone(),
            Course::Waits | Course::Ended { .. } => BTreeMap::new(),
        }
    }

    /// The motion of these two is over, or will never be. `at`: the story's time.
    pub(super) fn pair_is_over(&mut self, partners: &Partners, at: std::time::Duration) {
        if let Course::Runs { play, .. } = &mut self.course {
            play.pair_is_over(partners, at);
        }
    }

    pub(super) fn clock(&self) -> StoryClock {
        self.clock
    }

    /// What the games have been told that the players see.
    pub(super) fn screen(&self) -> Screen {
        match (&self.shown, self.black_since) {
            (None, _) => Screen::Play,
            (Some(_), Some(since)) => Screen::Black { since },
            (Some(_), None) => Screen::Picture,
        }
    }

    /// After how long a dead body may go here even in sight ([`InPlay::corpses_fade`]).
    pub(super) fn corpses_fade(&self) -> Option<Seconds> {
        match &self.course {
            Course::Runs { play, .. } => play.corpses_fade(),
            Course::Waits | Course::Ended { .. } => None,
        }
    }

    /// How sides stand to each other where the story's steps have changed it.
    fn relations(&self) -> Changed {
        match &self.course {
            Course::Runs { play, .. } => play.relations().clone(),
            Course::Waits | Course::Ended { .. } => Changed::new(),
        }
    }

    /// Takes the story on to this time, or begins it, by what the server reckons of the match.
    fn look(&mut self, time: u32, reckoning: &Reckoning, is_clear: &dyn Fn(Position, Position) -> bool) -> Result<Vec<Due>, NoStage> {
        let at = self.clock.at(time).duration();
        let parts = self.parts();
        let look = self.observer.look(&self.mission, at, reckoning, &parts);
        let mut scene = look.scene(is_clear);
        scene.held_for = self.clock.held_for(time);
        let mut dues = Vec::new();
        if let Course::Waits = self.course {
            let (play, due) = InPlay::begin(self.mission.clone(), &scene)?;
            self.clock.begin(time);
            self.course = Course::Runs { play, next_look: time };
            dues.push(due);
        }
        if let Course::Runs { play, next_look } = &mut self.course {
            if std::mem::take(&mut self.resumes) {
                dues.push(play.resume(&scene));
            }
            for (group, by) in self.shouted.drain(..) {
                play.shout_heard(group, by);
            }
            dues.push(play.round(&scene));
            let called = self.called.drain(..);
            dues.extend(called.map(|group| play.help_called(&group, &scene)));
            let ordered_back = self.ordered_back.drain(..);
            dues.extend(ordered_back.map(|(group, way)| play.ordered_back(&group, way, &scene)));
            let said = self.said.drain(..);
            dues.extend(said.map(|(from, line)| play.panel_says(from, &line, &scene)));
            #[cfg(test)]
            self.watched.looks(play, &scene);
            // A match that was late catches up with its own beat.
            *next_look = time - self.clock.at(time).0 % LOOKS_EVERY + LOOKS_EVERY;
        }
        Ok(dues)
    }
}

/// Why a mission cannot be played to its end.
#[derive(Debug)]
enum Unplayable {
    /// The server's bots cannot play this match.
    NoBots,
    NoMap,
    /// Without this man, by his number in the mission's list, it cannot be played.
    NeverComes(usize),
    NoStage(NoStage),
    /// The squad is to go back and no checkpoint was kept to go back to.
    NoCheckpoint,
}

impl fmt::Display for Unplayable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unplayable::NoBots => f.write_str("the server's bots do not play its people"),
            Unplayable::NoMap => f.write_str("the server has not read its map"),
            Unplayable::NeverComes(man) => write!(f, "its man {man}, whom it needs, never comes into the match"),
            Unplayable::NoStage(why) => why.fmt(f),
            Unplayable::NoCheckpoint => f.write_str("the squad is to go back, and no checkpoint of its mission was kept"),
        }
    }
}

impl Game {
    /// For tests: [`Story::now`] of this match, a mission's.
    #[cfg(test)]
    pub(crate) fn story_now(&self) -> (&Mission, Option<&Name>) {
        self.own.story().expect("the match of a mission").now()
    }

    /// For tests: [`Story::watch_for`] of this match.
    #[cfg(test)]
    pub(crate) fn story_watches_for(&mut self, conditions: Vec<::mission::condition::Condition>) {
        self.with_story(|_, story| story.watch_for(conditions)).expect("the match of a mission");
    }

    /// For tests: [`Story::watched`] of this match.
    #[cfg(test)]
    pub(crate) fn story_watched(&self) -> &Watched {
        self.own.story().expect("the match of a mission").watched()
    }

    /// Takes a mission's story on, from the beginning of play to its end. A mission that cannot be played ends its match
    /// without a verdict.
    pub(super) fn play_story(&mut self, now: Instant) {
        if self.clock_start.is_none() || self.finished_at.is_some() || self.ending.is_some() || self.standstill.stands() {
            return;
        }
        let played = self.with_story(|game, story| {
            match story.course {
                Course::Ended { .. } => game.tell_end_again(now),
                Course::Waits | Course::Runs { .. } => match story.restart {
                    Some(restart) => game.advance_restart(story, restart, now),
                    None => {
                        game.run_ambushes(story, now);
                        game.run_the_hunt(story, now);
                        let Look { due, signals, pointed, at_the_sites } = game.look_for(story, now)?;
                        game.shows_calm_life(at_the_sites, now);
                        game.shows_stops(now);
                        for (place, signal) in signals {
                            game.make_gesture(place, signal.gesture(), now);
                        }
                        for (place, gesture) in pointed {
                            game.make_gesture(place, gesture.as_str(), now);
                        }
                        // Every round says so until the run is put back.
                        let goes_back = due.iter().any(|due| due.restart.is_some());
                        due.into_iter().for_each(|due| game.do_due(story, due, now));
                        game.lift_restart_black(story, now);
                        if let Course::Runs { play, .. } = &story.course {
                            game.treats_friends(play.treats());
                            game.stands_anew(play.relations());
                        }
                        game.go_on_with_pairs(story, now);
                        game.go_on_with_actors(story, now);
                        let found = story.found().cloned().collect();
                        for (door, by) in game.work_doors(&found, now) {
                            story.door_opened(door, by);
                        }
                        game.call_off_the_wrecking(|target| story.is_destroyed(target));
                        game.show_sought(story, now);
                        game.show_effects(story, now);
                        game.show_night_vision(story, now);
                        game.show_destroyed(|target| story.is_destroyed(target), now);
                        game.spare_the_things(|target| story.is_destroyed(target));
                        if goes_back {
                            story.checkpoint.as_ref().ok_or(Unplayable::NoCheckpoint)?;
                            game.begin_restart(story, now);
                        }
                    }
                },
            }
            let talk = match &story.course {
                Course::Runs { play, .. } => play.talk(),
                Course::Waits | Course::Ended { .. } => None,
            };
            game.turn_to_the_talker(talk);
            Ok::<(), Unplayable>(())
        });
        if let Some(Err(why)) = played {
            log::error!("Match {:#x}: its mission cannot be played, and nobody has won it: {why}", self.id);
            self.finish(MatchEnd::Deserted, now);
        }
    }

    /// What comes of the story now. Nothing while play has not begun, the map is being read, or the next look is not due.
    fn look_for(&mut self, story: &mut Story, now: Instant) -> Result<Look, Unplayable> {
        let time = self.clock(now);
        let clock = self.bots_clock(time);
        if !clock.match_runs || !story.is_due(time) {
            return Ok(Default::default());
        }
        let (Some(people), Some(walkers)) = (self.own.people_mut(), self.walkers.as_mut()) else {
            return Err(Unplayable::NoBots);
        };
        let Some(map) = people.map() else {
            let is_waited_for = clock.time.played_s * 1000.0 < WAITS_FOR_ITS_MAP as f32 && !people.has_no_map();
            return if is_waited_for { Ok(Default::default()) } else { Err(Unplayable::NoMap) };
        };
        if let Some(man) = people.never_comes() {
            return Err(Unplayable::NeverComes(man));
        }
        let view = walkers.bots.view(&clock);
        let at = story.clock.at(time).duration();
        let at_the_sites = people.live_calm(at, &view, &walkers.bots, time);
        let reckoned = reckoned(&view, |place| people.lies(place), |place| people.is_killed(place), |place| people.has_medkit(place));
        let is_clear = |from, to| is_clear(&map, from, to);
        story.targets_shot(people.take_shot_targets());
        walkers.bots.things_struck(people.take_struck_things(clock.clock));
        let done = walkers.bots.take_done();
        let wrecked = walkers.bots.take_wrecked();
        let threatened = walkers.bots.threatened(&view);
        let at_work = walkers.bots.at_work(time);
        let (working, ringing) = (walkers.bots.workers(time), walkers.bots.callers());
        // Nobody fights while a short scene holds the players.
        story.fight_began |= story.fights.begins(at, !threatened.is_empty()) && story.shown.is_none();
        let men = people.men();
        let bangs = story.bangs.hear(&view, |place| men.man_at(place).is_none());
        let heard_at = |places: Vec<Vec3>| places.into_iter().map(position).collect::<Vec<_>>();
        let (shots, blasts) = (heard_at(bangs.shots), heard_at(bangs.blasts));
        for man in walkers.bots.take_calls().into_iter().filter_map(|place| men.man_at(place)) {
            story.called.push(story.mission.cast.men()[man].group.clone());
        }
        let cast = &story.mission.cast;
        let named = |(group, by)| Some((missions::bots::group_of(cast, group)?.clone(), missions::bots::group_of(cast, by)?.clone()));
        story.shouted.extend(walkers.bots.take_heard_shouts().into_iter().filter_map(named));
        let camps = walkers.bots.take_orders_back().into_iter().filter_map(|(camp, by_radio)| {
            let way = if by_radio { OrderWay::Radio } else { OrderWay::Shout };
            Some((missions::bots::group_of(cast, camp)?.clone(), way))
        });
        story.ordered_back.extend(camps);
        let watch = |man: usize| {
            men.place_of(man).and_then(|place| Some((walkers.bots.alert_of(place, time)?, walkers.bots.was_alarmed(place)?)))
        };
        let counts_on = |man: usize| match people.presence(man) {
            Presence::Awaited | Presence::Coming | Presence::NeverCame | Presence::Dismissed => false,
            is @ (Presence::Alive | Presence::Dead) => {
                let mates_say = men.place_of(man).and_then(|place| walkers.bots.is_counted_on(place));
                mates_say.unwrap_or(is == Presence::Alive)
            }
        };
        let workers = working.into_iter().filter_map(|(target, place)| Some((target, men.man_at(place)?)));
        let workers: Vec<_> = workers.collect();
        let calling: Vec<usize> = ringing.into_iter().filter_map(|place| men.man_at(place)).collect();
        let relations = story.relations();
        let waiting = people.waiting_for_players();
        let reckoning = Reckoning {
            places: men,
            away: &|man| people.was_at(man),
            reckoned: &reckoned,
            presence: &|man| people.presence(man),
            is_held: &|man| people.is_held(man),
            friends: &|man| people.friend(man, at),
            watch: &watch,
            counts_on: &counts_on,
            done: &done,
            wrecked: &wrecked,
            threatened: &threatened,
            at_work: &at_work,
            workers: &workers,
            calling: &calling,
            things: &people.things(),
            sees: &|eye, him| walkers.bots.sees(eye, him, view.clock),
            holder: &|post| people.holder(post),
            doors: people.doors_now(),
            under_fire: &walkers.bots.under_fire(time),
            shots: &shots,
            blasts: &blasts,
            relations: &relations,
            waiting: &waiting,
        };
        let dues = story.look(time, &reckoning, &is_clear).map_err(Unplayable::NoStage)?;
        Ok(Look { due: dues, signals: walkers.bots.signals_to_make(&view), pointed: walkers.bots.gestures_due(&view), at_the_sites })
    }

    fn do_due(&mut self, story: &mut Story, due: Due, now: Instant) {
        // The match puts back nothing yet: a mission that asks for it is refused (missions/unmet.rs).
        let Due { deeds, released, pressed, called_off, told, voices, spoken, plans, words, gestures, noted, end, handled, turned, joined, working, checkpoint, restart: _, camera, actors, protected, put_out, keep, put_back } =
            due;
        for note in noted {
            match note.what {
                Noted::Skipped { .. } | Noted::GivenUp { .. } => log::warn!("Match {:#x}: the story: {note}", self.id),
                _ => log::info!("Match {:#x}: the story: {note}", self.id),
            }
        }
        for Told { to, line } in told.into_iter().chain(spoken) {
            match Line::new(&line) {
                Some(line) => self.tell_panel(to, line),
                None => log::error!("Match {:#x}: player {to}'s panel cannot be told {line:?}", self.id),
            }
        }
        self.says_lines(&voices, now);
        let at = story.clock.at(self.clock(now));
        words.iter().for_each(|told| self.tell_a_friend(told, at));
        handled.iter().for_each(|handled| self.handle_the_thing(handled, now));
        turned.iter().for_each(|(door, word)| self.tell_door(door, *word, now));
        for (name, &player) in &joined {
            self.join_pair(meant_man(&story.mission.cast, &story.parts(), name), player, at.duration());
        }
        if let Some(working) = working {
            self.players_work(&working, now);
        }
        // Before the deeds: a track that they start at the fight's beginning stays.
        if std::mem::take(&mut story.fight_began) {
            self.end_music_for_a_fight(now);
        }
        // Before the deeds, which may name them.
        self.casts(&actors);
        let parts = story.parts();
        let cut_changes = camera.as_ref().is_some_and(|(_, c)| matches!(c, Camera::Shot { .. })) && camera != story.shown;
        let mut cut_batch = super::mission::teleports::CutBatch::default();
        self.scene_holds(camera.as_ref().map(|(name, _)| name), &parts, now);
        // Before the teleports: where they stand is kept before anything moves them, and what `after` does of one who
        // is put back is commanded behind it.
        self.keeps_where_they_stand(&keep, now);
        self.puts_back(&put_back, now);
        for (name, gesture) in &gestures {
            if cut_changes && gesture.at.is_none() {
                self.collect_cut_gesture(&story.mission, &parts, name, gesture, &mut cut_batch);
            } else {
                self.has_him_make(meant_man(&story.mission.cast, &parts, name), gesture, now);
            }
        }
        plans.iter().for_each(|plan| self.plan(plan));
        // The deeds before a checkpoint are done when it is kept, and those after it are done again after a restart.
        let (before, after) = deeds.split_at(checkpoint.as_ref().map_or(deeds.len(), |mark| mark.deeds_before));
        let has_teleports = deeds.iter().any(|deed| matches!(deed, Deed::Teleport { .. }));
        story.teleports.extend(deeds.iter().filter_map(ordered));
        story.sees_the_light(before);
        before.iter().for_each(|deed| self.do_deed(&story.mission, &parts, deed, at, cut_changes, has_teleports, &mut cut_batch, now));
        if let Some(mark) = checkpoint {
            self.keep_checkpoint(story, mark, at, now);
        }
        story.sees_the_light(after);
        after.iter().for_each(|deed| self.do_deed(&story.mission, &parts, deed, at, cut_changes, has_teleports, &mut cut_batch, now));
        // After what he was told, as his panel goes with him.
        put_out.into_iter().for_each(|place| self.put_out(place, now));
        // After the deeds: the director can let a wave come at the moment at which it is sent.
        if let Some(wave) = released
            && let Some(people) = self.own.people_mut()
        {
            people.let_come(wave, at);
        }
        if let Some(people) = self.own.people_mut() {
            pressed.iter().for_each(|&wave| people.let_one_come(wave, at));
            called_off.iter().for_each(|&wave| people.call_off(wave));
        }
        // After the story's deeds: a man whom a shot is about has been brought by then.
        let was_black = story.black_since;
        let cut = self.show_the_camera(story, &parts, camera, now);
        if cut_changes {
            // Keep queued talk menus/captions behind every camera cut (including non-teleport
            // talk-list <-> talk-answer cuts). PanelLink::hold_until keeps any later deadline.
            self.hold_panels_until(self.clock(now).wrapping_add(200));
        }
        // Behind the picture: an actor who was told first would stand without his controls before the black.
        self.tell_actors(now);
        let sight = self.sight(story, was_black, now);
        let moving_men: BTreeSet<usize> = deeds
            .iter()
            .filter_map(|deed| match deed {
                Deed::Go { who, .. } => Some(meant(&story.mission.cast, &parts, &Who::Character(who.clone()))),
                _ => None,
            })
            .flatten()
            .collect();
        self.do_teleports(&story.mission, &parts, &std::mem::take(&mut story.teleports), &moving_men, cut_batch, sight, cut, now);
        let time = self.clock(now);
        story.clock.await_people(time, self.own.people().is_some_and(|people| people.holds_a_scene(time)));
        self.guard_the_protected(story, &parts, &protected, now);
        if let Some(end) = end {
            // Those who are here are shown the mission as it stands at its verdict.
            for (place, spoke) in self.panels_that_spoke() {
                story.keep_page(place, spoke);
            }
            let verdict = match end {
                End::Won => Verdict::Won,
                End::Lost(_) => Verdict::Lost,
            };
            let stashes_found = story.stashes_found_so_far();
            story.course = Course::Ended { verdict, at: self.moment(now), stashes_found };
            self.end_mission(verdict, now);
        }
    }

    /// Keeps the run as it stands at the mark, and has the players begin at its respawn group from now on.
    fn keep_checkpoint(&mut self, story: &mut Story, mark: Mark<Kept>, at: StoryTime, now: Instant) {
        let Mark { kept, deeds_before: _, group } = mark;
        let time = self.clock(now);
        // Where the mission begins: the players begin there by the tables alone.
        let is_start = story.checkpoint.is_none();
        let Some(from) = run_of(&story.mission, &group) else {
            log::error!("Match {:#x}: its tables lay no rows for the players of the respawn group '{group}'", self.id);
            return;
        };
        self.with_people(|game, people| {
            let Some(groups) = game.walkers.as_ref().map(|walkers| walkers.bots.groups_kept(time)) else {
                return;
            };
            if !is_start {
                game.command(people, Command::PlayersFrom(from), now);
            }
            let (standing, thing) = people.keep(time, at, is_start);
            let doors = people.doors_now().clone();
            let light = story.light.clone();
            story.checkpoint = Some(Checkpoint { story: kept, at, people: standing, thing, light, doors, groups, group, from });
        });
    }

    /// `at`: the story's time; `now`: the server's, at which the games are told what is commanded.
    #[allow(clippy::too_many_arguments)]
    fn do_deed(
        &mut self,
        mission: &Mission,
        parts: &BTreeMap<Name, usize>,
        deed: &Deed,
        at: StoryTime,
        cut_changes: bool,
        has_teleports: bool,
        cut_batch: &mut super::mission::teleports::CutBatch,
        now: Instant,
    ) {
        if has_teleports
            && let Deed::Face { who, at: target } = deed
        {
            cut_batch.deferred_faces.push((who.clone(), target.clone()));
            return;
        }
        if cut_changes {
            match deed {
                Deed::Gesture { who, gesture } if gesture.at.is_none() => {
                    self.collect_cut_gesture(mission, parts, who, gesture, cut_batch);
                    return;
                }
                Deed::Say { speaker: Speaker::Character(name), gesture: Some(gesture), .. } if gesture.at.is_none() => {
                    self.collect_cut_gesture(mission, parts, name, gesture, cut_batch);
                    return;
                }
                Deed::Act { who, act } => {
                    self.collect_cut_act(mission, parts, who, act, cut_batch);
                    return;
                }
                Deed::Pose { who, bearing } => {
                    if !self.collect_cut_actor_pose(mission, who, bearing, cut_batch) {
                        self.collect_cut_bot_pose(mission, parts, who, bearing, cut_batch);
                    }
                    return;
                }
                _ => {}
            }
        }
        if self.actor_deed(mission, deed, at.duration(), now) {
            return;
        }
        match deed {
            Deed::Say { speaker: Speaker::Character(name), gesture: Some(gesture), .. } => {
                self.has_him_make(meant_man(&mission.cast, parts, name), gesture, now);
            }
            // shown from the story's state, as its switched effects are
            Deed::NightVision(_) | Deed::Goggles { .. } | Deed::Wear { .. } => {}
            // The panels have been told, and the talk is the story's own.
            Deed::Hint(_) | Deed::Say { .. } | Deed::Talk(_) => {}
            // taken from the round's deeds, and settled after its camera
            Deed::Teleport { .. } => {}
            Deed::Spring(ambush) => self.spring_ambush(ambush, at.duration()),
            Deed::Alarm(site) => self.alarm_site(site, now),
            Deed::Pair(pairing) => self.meet(mission, pairing, parts, at.duration()),
            Deed::Sound { name, at } => self.sound_from(mission, at, name, now),
            Deed::SoundOff { name, at } => self.silences(mission, at, name, now),
            Deed::Blast { at, harm } => self.blast_at(mission, at, *harm, now),
            Deed::Gesture { who, gesture } => self.has_him_make(meant_man(&mission.cast, parts, who), gesture, now),
            Deed::Face { who, at } => self.has_him_face(meant_man(&mission.cast, parts, who), at),
            Deed::Act { who, act } => self.has_him_act(meant_man(&mission.cast, parts, who), act, now),
            Deed::Pose { who, bearing } => self.has_him_pose(meant_man(&mission.cast, parts, who), bearing),
            Deed::Pastime { gathering, pastime, kept } => {
                if let Some(people) = self.own.people_mut() {
                    people.start_pastime(gathering, pastime, *kept);
                }
            }
            Deed::PastimeFree(gathering) => {
                if let Some(people) = self.own.people_mut() {
                    people.free_pastimes(gathering);
                }
            }
            Deed::Order { who, order } => self.order(&meant(&mission.cast, parts, who), Some(order)),
            Deed::Release(who) => self.order(&meant(&mission.cast, parts, who), None),
            Deed::Go { who, to, pace } => {
                self.walk_to(&meant(&mission.cast, parts, &Who::Character(who.clone())), to, *pace);
            }
            Deed::EndFight => self.end_fight(now),
            Deed::Door { door, word, who: None } => self.tell_door(door, *word, now),
            Deed::Door { door, word, who: Some(man) } => self.has_him_turn(man, door, *word, now),
            Deed::Music { track, fade } => match Track::named(track.as_str()) {
                Some(track) => self.cue_music(Some(track), *fade, now),
                None => log::error!("Match {:#x}: no game has the track '{track}'", self.id),
            },
            Deed::MusicOff { fade } => self.cue_music(None, *fade, now),
            Deed::Light { to, fade } => self.turn_light(mission, to, *fade, now),
            Deed::Dismiss(group) => {
                if let Some(people) = self.own.people_mut() {
                    people.dismiss(&mission.cast.of(&Who::Company(Company::Group(group.clone()))));
                }
            }
            Deed::Bring { who, at: arrival } => {
                if let Some(people) = self.own.people_mut() {
                    people.bring(&mission.cast.of(who), arrival.as_ref(), at);
                }
            }
            Deed::Wave { wave, group: _, from, after, entry_wait, wait_at_most, timing, order, count: _, per_player: _ } => {
                if let Some(people) = self.own.people_mut() {
                    let waits = Waits { for_entry: *entry_wait, for_body: *wait_at_most };
                    let start = match timing {
                        Timing::Now => Start::After(*after),
                        // The director counts its `after`; a pressure's men come as the fight loses them.
                        Timing::Paced | Timing::Pressure(_) => Start::ByDirector,
                    };
                    people.send(*wave, from, start, waits, order.as_ref(), at);
                }
            }
        }
    }
}

impl Game {
    /// Holds the players and tells their games what they see, or lets them go: the server is the short scene's clock.
    /// The story stands meanwhile.
    /// Gives the camera of a new shot, which is not sent yet: it goes with whoever the shot sets down at its start.
    fn show_the_camera(&mut self, story: &mut Story, parts: &BTreeMap<Name, usize>, camera: Option<(Name, Camera)>, now: Instant) -> Option<Command> {
        let time = self.clock(now);
        match camera {
            Some(_) => story.clock.hold(time),
            None => story.clock.go_on(time),
        }
        if camera == story.shown {
            return None;
        }
        // A scene begins with each his own picture, before its black: not out of a restart's black.
        if story.left_black != LeftBlack::Nothing && matches!(camera, Some((_, Camera::Own))) {
            story.shown = camera;
            return None;
        }
        // A scene that takes its player actors into black has to come out of it: watched like a restart's.
        let has_actors = self.own.people().is_some_and(|people| !people.actors().is_empty());
        story.left_black = story.left_black.watching(time, story.shown.as_ref().map(|shown| shown.1), camera.as_ref().map(|camera| camera.1), has_actors);
        let id = self.id;
        let mut cut = None;
        self.with_people(|game, people| {
            let command = match &camera {
                None => Command::GoOn,
                Some((name, camera)) => {
                    let meant = Meant { cast: &story.mission.cast, parts, men: people.men(), actors: people.actors() };
                    let view = shots::view(&story.mission.cutscenes, name, *camera, &meant);
                    if view.shot.is_none() && !view.eyes && matches!(camera, Camera::Shot { .. }) {
                        log::warn!("Match {id:#x}: the short scene '{name}' has a shot of a man who is not there: it is black");
                    }
                    if matches!(camera, Camera::Shot { .. })
                        && let Some(scene) = story.mission.cutscenes.get(name)
                    {
                        for actor in &scene.actors {
                            let man = story.mission.cast.man(actor);
                            if people.men().place_of(man).is_none_or(|p| !people.has_body(p)) {
                                log::warn!("Match {id:#x}: the short scene '{name}' starts without a live body for actor '{actor}'");
                            }
                        }
                    }
                    Command::Hold(view)
                }
            };
            if matches!(camera, Some((_, Camera::Shot { .. }))) {
                cut = Some(command);
            } else {
                game.command(people, command, now);
            }
        });
        story.shown = camera;
        cut
    }

    /// What the players see after this round; `was_black`: since when it was black before it.
    fn sight(&self, story: &mut Story, was_black: Option<u32>, now: Instant) -> Sight {
        let time = self.clock(now);
        let black = matches!(story.shown, Some((_, Camera::Black { .. })));
        story.black_since = black.then(|| was_black.unwrap_or(time));
        match (&story.shown, story.black_since) {
            (_, Some(since)) => Sight::Black { since },
            (Some(_), None) => Sight::Camera,
            // A scene that has just ended its last black fades back from it: what is done now is not seen.
            (None, None) => was_black.map_or(Sight::Own, |_| Sight::Black { since: time.saturating_sub(WHOLE_BLACK_MS) }),
        }
    }

    /// Tells the games whom to keep from harm, when that is others than before: the protected who have a body.
    fn guard_the_protected(&mut self, story: &mut Story, parts: &BTreeMap<Name, usize>, protected: &BTreeSet<Name>, now: Instant) {
        self.with_people(|game, people| {
            let meant = Meant { cast: &story.mission.cast, parts, men: people.men(), actors: people.actors() };
            let guarded: Places = protected.iter().filter_map(|name| meant.place(name)).collect();
            if guarded != story.guarded {
                game.command(people, Command::Guard(guarded), now);
                story.guarded = guarded;
            }
        });
    }
}

fn ordered(deed: &Deed) -> Option<Ordered> {
    match deed {
        Deed::Teleport { who, at, black } => Some(Ordered { who: who.clone(), at: at.clone(), black: *black }),
        _ => None,
    }
}

/// The man of this name: the one who plays the part of it, or else the character.
pub(super) fn meant_man(cast: &Cast, parts: &BTreeMap<Name, usize>, name: &Name) -> usize {
    parts.get(name).copied().unwrap_or_else(|| cast.man(name))
}

/// The men whom `who` means.
pub(super) fn meant(cast: &Cast, parts: &BTreeMap<Name, usize>, who: &Who) -> Vec<usize> {
    match who {
        Who::Character(name) if parts.contains_key(name) => vec![parts[name]],
        who => cast.of(who),
    }
}
