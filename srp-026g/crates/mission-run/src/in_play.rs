//! A mission as a match plays it: its story, what its players do and what their panels show, taken on together.
//!
//! The match looks at itself ten times a second and hands over what it sees, the [`Scene`]. What it has to do for the
//! mission comes back, the [`Due`].

#![forbid(unsafe_code)]

mod remarks;
pub(crate) mod foes;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use mission::encounter::OrderWay;
use mission::cast::Changed;
use mission::condition::Condition;
use mission::words::WornThing;
use mission::story::{Deed, DoorWord, Gesturing, Goggled, Happening, Partners, Timing, Treats};
use mission::things::{Effect, Find};
use mission::{Company, Drawn, Language, Name, Played, Seconds, Text, Who};

use super::blame::{Blame, Fire, Strike, Victim};
use super::hurts::Hurts;
use mission_rule::Friendly;
use super::director::Director;
use super::ready::{self, ReadyCheck, Squad};
use super::run::{Camera, End, Happened, Loss, Mark, NoStage, Note, Noted, Plan, Round, Run, State, World};
use super::scenes::{Pick, Readers, Scenes};
use super::short_scenes::ShortScenes;
use super::world_scenes::WorldScenes;
use super::speech::{Voiced, Voices};
use survarium::v026g::lobby::MissionFacts;

use super::tell::{Around, Does, Moment, Pauses, Teller, Told, filled_in, reading_time, said_language};
use super::watch::{Handled, Offer, Seen, Sight, ToldAFriend, Watch, offered};
use super::word::FriendWord;

/// The match around the mission at one moment.
pub struct Scene<'a> {
    pub sight: Sight<'a>,
    pub world: &'a dyn World,
    pub around: &'a dyn Around,
    /// What the mission's people have done since the last look.
    pub done: &'a [Does],
    /// The things that the mission's people have wrecked a part of since the last look, each once for each part.
    pub wrecked: &'a [Name],
    /// So long has the story's time, [`Sight::at`], stood still while the players are held for a short scene. The scene
    /// goes on by the two together.
    pub held_for: Duration,
    /// The things at which they work now, each with the time that the work still takes.
    pub at_work: &'a [(Name, Duration)],
    /// Who of the mission's people works at which of them, by his number in the cast's list.
    pub workers: &'a [(Name, usize)],
    /// Those of them who are calling for help by radio: on the way to it or at it.
    pub calling: &'a [usize],
}

/// What the match does for the mission now.
#[derive(Debug, Default, PartialEq)]
pub struct Due {
    /// What the story has others do, in this order.
    pub deeds: Vec<Deed>,
    /// The paced wave that the director lets come now. It was sent among the deeds of this moment or of an earlier one.
    pub released: Option<u16>,
    /// The waves of pressures of which one more man comes now.
    pub pressed: Vec<u16>,
    /// The waves of which whoever has not come yet never does.
    pub called_off: Vec<u16>,
    /// What the panels are told, in this order.
    pub told: Vec<Told>,
    /// The recorded lines that the men begin to say now.
    pub voices: Vec<Voiced>,
    /// The recorded lines of text that the games are to play now.
    pub spoken: Vec<Told>,
    /// The groups whose plan for a fight has changed.
    pub plans: Vec<Plan>,
    /// What players have told the friends who go with them.
    pub words: Vec<ToldAFriend>,
    /// Men who have begun a line of a talk with a gesture, each with the gesture.
    pub gestures: Vec<(Name, Gesturing)>,
    /// What players have done with a carried thing.
    pub handled: Vec<Handled>,
    /// What players have told doors with the use key.
    pub turned: BTreeMap<Name, DoorWord>,
    /// The players who have pressed to make a motion of two ([`super::watch::Seen::joined`]).
    pub joined: BTreeMap<Name, usize>,
    /// The players who are at a motion of their hands, all of them, by the newest look; none in what no look made.
    pub working: Option<Vec<(usize, Name)>>,
    /// For the timeline of the match.
    pub noted: Vec<Note>,
    /// The mission has ended just now.
    pub end: Option<End>,
    /// The mission has come to a checkpoint: what it keeps, and among which deeds it stands.
    pub checkpoint: Option<Mark<Kept>>,
    /// The squad is to go back to the last checkpoint, and why.
    pub restart: Option<Loss>,
    /// The short scene whose camera holds the players now, and what they see; None: nobody is held. While it is some,
    /// the story's time is to stand.
    pub camera: Option<(Name, Camera)>,
    /// The places of the players who are that scene's actors, `player_1` first.
    pub actors: Vec<usize>,
    /// The players whose places the games are to keep now, far from the scene that begins.
    pub keep: Vec<usize>,
    /// The players who are to stand again where their places were kept.
    pub put_back: Vec<usize>,
    /// The characters who are not to be hurt now.
    pub protected: BTreeSet<Name>,
    /// The players at these places are out of the mission from now on.
    pub put_out: Vec<usize>,
}

/// A mission that is being played.
pub struct InPlay {
    /// The remarks' lines that are on their way ([`remarks`]).
    coming: Vec<remarks::Coming>,
    /// When the voice of each player who was speaking a moment ago was last heard.
    spoke: BTreeMap<usize, Duration>,
    hurts: Hurts,
    /// What the players have done to the characters since the last round.
    hurt: Vec<Happening>,
    run: Run,
    watch: Watch,
    teller: Teller,
    scenes: Scenes,
    short_scenes: ShortScenes,
    world_scenes: WorldScenes,
    ready: ReadyCheck,
    director: Director,
    voices: Voices,
    /// The traps that have gone off since the last look.
    tripped: Vec<Name>,
    /// The shouts that one group has heard of another since the last round: whose, and who heard.
    shouted: Vec<(Name, Name)>,
    /// The ambushes that the match has sprung since the last round.
    sprung: Vec<Name>,
    /// The doors that men of the mission have opened since the last look, each with who did it.
    opened: Vec<(Name, Who)>,
    /// The lives that shots and blasts have taken since the last look, each target once for each of its own.
    shot: Vec<Name>,
    /// The plans as the match was last told of them.
    plans: Vec<Plan>,
    /// The next telling tells every group of its plan, also one whose plan reads as it did.
    plans_due_anew: bool,
    /// Who took what was taken at the last look, by the thing.
    takers: BTreeMap<Name, usize>,
    blame: Blame,
    /// The strikes since the last round.
    strikes: Vec<Strike>,
    /// The players' names by their places, as last heard with their fire.
    names: BTreeMap<usize, String>,
}

/// All that a mission remembers, as of one moment. Not what was just being said or shown, and no key that was held: whoever goes on from
/// here begins with free hands, where he stood.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    story: State,
    watch: Watch,
    pauses: Pauses,
    director: Director,
}

impl InPlay {
    pub fn begin(mission: Arc<Drawn>, scene: &Scene) -> Result<(InPlay, Due), NoStage> {
        let (run, round) = Run::begin(mission, scene.world)?;
        let mut play = InPlay {
            run,
            watch: Watch::default(),
            teller: Teller::default(),
            scenes: Scenes::default(),
            short_scenes: ShortScenes::default(),
            world_scenes: WorldScenes::default(),
            ready: ReadyCheck::default(),
            director: Director::default(),
            voices: Voices::default(),
            tripped: Vec::new(),
            shouted: Vec::new(),
            sprung: Vec::new(),
            opened: Vec::new(),
            shot: Vec::new(),
            plans: Vec::new(),
            plans_due_anew: false,
            takers: BTreeMap::new(),
            blame: Blame::default(),
            strikes: Vec::new(),
            names: BTreeMap::new(),
            coming: Vec::new(),
            spoke: BTreeMap::new(),
            hurts: Hurts::default(),
            hurt: Vec::new(),
        };
        let mut due = play.due(round, scene);
        play.tell_plans(scene, &mut due);
        Ok((play, due))
    }

    /// A trusted world's word on the players' fire on their own; `name_of` a player's place. Nothing counts once the
    /// mission has ended.
    pub fn hears_fire(&mut self, fire: &Fire, name_of: impl Fn(usize) -> String) {
        if self.run.state().end.is_some() {
            return;
        }
        self.names.extend(fire.players.iter().flatten().map(|&place| (place, name_of(place))));
        let strikes = self.blame.hear(fire);
        for strike in &strikes {
            if let (true, Victim::Friend(friend)) = (strike.is_out, &strike.victim) {
                self.run.pardon(friend.clone());
            }
        }
        self.strikes.extend(strikes);
    }

    /// The stage it is in.
    pub fn stage(&self) -> &Name {
        &self.run.state().stage
    }

    /// What the story remembers now.
    pub fn state(&self) -> &State {
        self.run.state()
    }

    /// Whether the condition holds in this scene.
    pub fn holds(&self, condition: &Condition, scene: &Scene) -> bool {
        self.run.holds(condition, scene.world)
    }

    /// Takes the mission on to the moment of this scene. After its end nothing comes of it.
    pub fn round(&mut self, scene: &Scene) -> Due {
        let had_ended = self.run.state().end.is_some();
        let Seen { mut happened, told: words, handled, turned, joined, working, fates, takers } = self.watch.look(&scene.sight, &self.run, scene.world);
        self.takers = takers;
        happened.extend(self.scenes.ended().into_iter().map(|talk| Happened {
            at: scene.sight.at,
            what: Happening::Done(Played::Talk(talk)),
        }));
        let shot = std::mem::take(&mut self.shot);
        happened.extend(scene.wrecked.iter().chain(&shot).map(|target| Happened {
            at: scene.sight.at,
            what: Happening::Damaged(target.clone()),
        }));
        happened.extend(std::mem::take(&mut self.hurt).into_iter().map(|what| Happened { at: scene.sight.at, what }));
        happened.extend(std::mem::take(&mut self.sprung).into_iter().map(|ambush| Happened {
            at: scene.sight.at,
            what: Happening::Sprung(ambush),
        }));
        happened.extend(std::mem::take(&mut self.tripped).into_iter().map(|trap| Happened {
            at: scene.sight.at,
            what: Happening::Tripped(trap),
        }));
        happened.extend(std::mem::take(&mut self.shouted).into_iter().map(|(group, by)| Happened {
            at: scene.sight.at,
            what: Happening::Shouted { group, by },
        }));
        happened.extend(std::mem::take(&mut self.opened).into_iter().map(|(door, by)| Happened {
            at: scene.sight.at,
            what: Happening::Opened { door, by: Some(by) },
        }));
        happened.extend(self.done_by_name(scene));
        let round = self.run.round(scene.sight.at, happened, scene.world);
        let mut due = self.due(round, scene);
        self.tell_plans(scene, &mut due);
        // After the story's round, so that a wave that it has just sent can come at once.
        due.released = self.director.round(&scene.sight).filter(|_| due.end.is_none());
        due.told.extend(self.people(scene));
        due.voices = self.voices(scene);
        // In the timeline, what became of the players stands before what the story made of it.
        let fates = fates.into_iter().map(|(place, fate)| Note { at: scene.sight.at, what: Noted::Player { place, fate } });
        due.noted.splice(0..0, fates);
        Due {
            words,
            handled,
            turned,
            joined,
            working: Some(working),
            end: due.end.filter(|_| !had_ended),
            ..due
        }
    }

    /// [`Due::camera`].
    fn camera(&self) -> Option<(Name, Camera)> {
        self.run.camera().map(|(name, camera)| (name.clone(), camera))
    }

    /// [`Run::parts`].
    pub fn parts(&self) -> &BTreeMap<Name, usize> {
        self.run.parts()
    }

    /// [`Run::relations`].
    pub fn relations(&self) -> &Changed {
        self.run.relations()
    }

    /// [`Run::treats`].
    pub fn treats(&self) -> &BTreeMap<Name, Treats> {
        self.run.treats()
    }

    /// [`Run::corpses_fade`].
    pub fn corpses_fade(&self) -> Option<Seconds> {
        self.run.corpses_fade()
    }

    /// Whether the thing of this name has lost all its lives.
    pub fn is_destroyed(&self, target: &Name) -> bool {
        self.run.state().lives.get(target) == Some(&0)
    }

    /// A trusted world's sums of what the players have done to each body; `bodies`: the story's characters, each with his
    /// body's place in the match. The story takes what they show at its next round.
    pub fn hears_hurt(&mut self, sums: &Friendly, bodies: &[(Name, usize)]) {
        if self.run.state().end.is_none() {
            self.hurt.extend(self.hurts.hear(sums, bodies));
        }
    }

    /// Shots and blasts have done `points` of damage to `target` ([`Run::take_fire`]). The story takes the lives that
    /// go by it at its next round.
    pub fn target_shot(&mut self, target: &Name, points: u32) {
        let lives = self.run.take_fire(target, points);
        self.shot.extend(std::iter::repeat_n(target.clone(), usize::from(lives)));
    }

    /// A man of the mission has opened a door. The story takes it at its next round.
    pub fn door_opened(&mut self, door: Name, by: Who) {
        self.opened.push((door, by));
    }

    /// A trap of the mission has gone off. The story takes it at its next round.
    /// The match says that this ambush is sprung.
    pub fn ambush_sprung(&mut self, ambush: Name) {
        self.sprung.push(ambush);
    }

    /// A man of `by` has heard one of `group` shout. The story takes it at its next round.
    pub fn shout_heard(&mut self, group: Name, by: Name) {
        self.shouted.push((group, by));
    }

    pub fn trap_tripped(&mut self, trap: Name) {
        self.tripped.push(trap);
    }

    /// [`Run::finds`].
    pub fn finds(&self) -> impl Iterator<Item = (&Name, &Find, bool)> {
        self.run.finds()
    }

    /// [`Run::effects`].
    pub fn effects(&self) -> impl Iterator<Item = (&Name, &Effect, bool)> {
        self.run.effects()
    }

    /// [`Run::night_vision`].
    pub fn night_vision(&self) -> Goggled {
        self.run.night_vision()
    }

    /// [`Run::has_night_vision`].
    pub fn has_night_vision(&self, man: usize) -> bool {
        self.run.has_night_vision(man)
    }

    /// [`Run::has_goggles_up`].
    pub fn has_goggles_up(&self, man: usize) -> bool {
        self.run.has_goggles_up(man)
    }

    /// [`Run::wears`].
    pub fn wears(&self, man: usize) -> Option<WornThing> {
        self.run.wears(man)
    }

    /// [`Run::stashes`].
    pub fn stashes(&self) -> impl Iterator<Item = (&Name, bool)> {
        self.run.stashes()
    }

    /// [`Run::has_radio`].
    /// [`Run::help_called`], at the moment of this scene.
    pub fn help_called(&mut self, group: &Name, scene: &Scene) -> Due {
        let had_ended = self.run.state().end.is_some();
        let round = self.run.help_called(group, scene.sight.at, scene.world);
        let mut due = self.due(round, scene);
        self.tell_plans(scene, &mut due);
        Due {
            end: due.end.filter(|_| !had_ended),
            ..due
        }
    }

    /// [`Run::ordered_back`], at the moment of this scene.
    pub fn ordered_back(&mut self, group: &Name, way: OrderWay, scene: &Scene) -> Due {
        let had_ended = self.run.state().end.is_some();
        let round = self.run.ordered_back(group, way, scene.sight.at, scene.world);
        let mut due = self.due(round, scene);
        self.tell_plans(scene, &mut due);
        Due {
            end: due.end.filter(|_| !had_ended),
            ..due
        }
    }

    pub fn has_radio(&self, site: &Name) -> bool {
        self.run.has_radio(site)
    }

    pub fn keep(&self) -> Kept {
        let state = self.run.state();
        self.kept_with(state.as_kept(state.time, None))
    }

    /// What is kept beside this state of the story.
    fn kept_with(&self, story: State) -> Kept {
        let InPlay {
            run: _,
            watch,
            teller,
            scenes: _,
            short_scenes: _,
            world_scenes: _,
            ready: _,
            director,
            voices: _,
            // What the match has told and the story not yet taken is of the moment, not of the story.
            tripped: _,
            shouted: _,
            shot: _,
            opened: _,
            plans: _,
            plans_due_anew: _,
            takers: _,
            sprung: _,
            // A strike is its player's for the whole match: no checkpoint takes it back.
            blame: _,
            strikes: _,
            names: _,
            // A line that was on its way is not said after a restart, and what was done to a body counts no more.
            coming: _,
            spoke: _,
            hurts: _,
            hurt: _,
        } = self;
        Kept {
            story,
            watch: watch.as_kept(),
            pauses: teller.pauses().clone(),
            director: director.as_kept(),
        }
    }

    /// Takes the mission back to a checkpoint, its clock too: the times of the scenes go on from there. One restart more is
    /// used, and [`InPlay::resume`] goes on.
    pub fn put_back(&mut self, kept: Kept) {
        let Kept {
            story,
            watch,
            pauses,
            director,
        } = kept;
        self.run.put_back(story);
        self.director = director;
        self.watch = watch;
        self.teller.goes_on_from(pauses, &self.run);
        self.scenes.forget();
        self.short_scenes = ShortScenes::default();
        self.world_scenes = WorldScenes::default();
        self.ready.forget_what_was_said();
        self.voices = Voices::default();
        self.tripped.clear();
        self.shouted.clear();
        self.shot.clear();
        self.coming.clear();
        self.spoke.clear();
        self.hurt.clear();
        // The match's groups are new ones: every plan is told them again, and whoever had one and has none now hears that.
        self.plans_due_anew = true;
    }

    /// Goes on from the checkpoint that the mission was put back to: what stands behind it is done again.
    pub fn resume(&mut self, scene: &Scene) -> Due {
        let round = self.run.resume(scene.world);
        self.due(round, scene)
    }

    /// The motion of these two is over, or will never be. `now`: the story's time.
    pub fn pair_is_over(&mut self, partners: &Partners, now: Duration) {
        self.run.pair_is_over(partners, now);
        self.scenes.pair_is_over(partners, now);
    }

    /// With whom a talk is held now, and one of the players who talk with him, by his place in the match.
    pub fn talk(&self) -> Option<(Name, usize)> {
        let (speaker, player) = self.scenes.held()?;
        Some((speaker.clone(), player))
    }

    /// The panel of the player at this place in the match says a line.
    pub fn panel_says(&mut self, from: usize, line: &str, scene: &Scene) -> Due {
        if let Some(pick) = Pick::read(line) {
            let had_ended = self.run.state().end.is_some();
            let readers = self.teller.readers();
            self.scenes.hears(from, pick, &mut self.run, scene, &readers);
            let due = self.due(Round::default(), scene);
            return Due {
                end: due.end.filter(|_| !had_ended),
                ..due
            };
        }
        // The panel's word that its player wants to skip the short scene.
        if line == "X" {
            let had_ended = self.run.state().end.is_some();
            self.short_scenes.wants_to_skip(from, &self.run);
            let due = self.due(Round::default(), scene);
            return Due {
                end: due.end.filter(|_| !had_ended),
                ..due
            };
        }
        if let Some(is_ready) = ready::said(line) {
            let had_ended = self.run.state().end.is_some();
            self.ready.says(from, is_ready, scene.sight.at + scene.held_for);
            let due = self.due(Round::default(), scene);
            return Due {
                end: due.end.filter(|_| !had_ended),
                ..due
            };
        }
        let offered = offered(&scene.sight, &self.run, scene.world);
        let moment = moment(&self.run, scene, &offered);
        let mut told = self.teller.hears(from, line, moment);
        if said_language(line).is_some() {
            let language = self.teller.readers().remove(&from).flatten();
            told.extend(self.scenes.shown_to(from, language, &self.run, scene));
            self.short_scenes.forget_panel(from);
            self.ready.forget_panel(from);
        }
        Due {
            told,
            voices: Vec::new(),
            spoken: Vec::new(),
            words: called(from, line, scene).into_iter().collect(),
            camera: self.camera(),
            actors: self.run.actors().to_vec(),
            protected: self.run.protected(),
            ..Due::default()
        }
    }

    /// What the player at this place would be shown of the mission if his part ended now; None without a panel.
    pub fn facts(&self, place: usize) -> Option<&MissionFacts> {
        self.teller.facts(place)
    }

    /// The panel of the player at this place is gone, or another has taken its place.
    pub fn panel_leaves(&mut self, from: usize) {
        self.teller.leaves(from);
        self.short_scenes.forget_panel(from);
        self.ready.forget_panel(from);
    }

    /// Tells the match of every group whose open tasks are others than before.
    fn tell_plans(&mut self, scene: &Scene, due: &mut Due) {
        let mut now = self.run.plans(scene.world);
        // The story was put back to before its encounter.
        let has_none = |old: &&Plan| now.iter().all(|plan| plan.group != old.group);
        let without: Vec<Plan> = self.plans.iter().filter(has_none).map(|old| Plan { group: old.group.clone(), tasks: Vec::new(), retreat: None, order_back: None }).collect();
        now.extend(without);
        let all_anew = std::mem::take(&mut self.plans_due_anew);
        for plan in now.iter().filter(|plan| all_anew || !self.plans.contains(plan)) {
            let (group, tasks) = (plan.group.clone(), plan.tasks.iter().map(|task| task.name.clone()).collect());
            due.noted.push(Note { at: scene.sight.at, what: Noted::Plan { group, tasks } });
            due.plans.push(plan.clone());
        }
        self.plans = now;
    }

    /// The director holds the paced waves among these deeds, and none once the fight is over.
    fn direct(&mut self, deeds: &[Deed], at: Duration) {
        for deed in deeds {
            match deed {
                Deed::Wave { wave, timing: Timing::Paced, after, .. } => {
                    let after = after.map_or(Duration::ZERO, |after| after.duration());
                    self.director.holds(*wave, at.saturating_add(after));
                }
                Deed::EndFight => self.director.calls_off(),
                _ => {}
            }
        }
    }

    /// A line that a sequence says is waited for by all who read it, as long as the slowest of their languages takes.
    fn time_the_sequences(&mut self, readers: &Readers, scene: &Scene) {
        let times: Vec<_> = self.run.lines_to_time().map(|line| slowest_reading(line, &self.run, scene, readers)).collect();
        self.run.time_lines(scene.sight.at, times);
    }

    /// What the mission's people have just done, by their names and their groups', for the story to hear of.
    fn done_by_name(&self, scene: &Scene) -> Vec<Happened> {
        let men = self.run.mission().cast.men();
        let done = scene.done.iter().filter_map(|does| Some((men.get(does.man)?, does.what)));
        let named = done.flat_map(|(man, what)| {
            let group = Who::Company(Company::Group(man.group.clone()));
            let character = man.character.map(|character| Who::Character(character.name.clone()));
            character.into_iter().chain([group]).map(move |who| Happening::Does { who, what })
        });
        named.map(|what| Happened { at: scene.sight.at, what }).collect()
    }

    fn people(&mut self, scene: &Scene) -> Vec<Told> {
        let offered = offered(&scene.sight, &self.run, scene.world);
        let moment = moment(&self.run, scene, &offered);
        self.teller.people(scene.done, moment)
    }

    /// Takes the `ready` step on: the squad sets out when enough of it is ready ([`ReadyCheck`]).
    fn gets_ready(&mut self, scene: &Scene, readers: &Readers, round: &mut Round) -> Vec<Told> {
        let playing = scene.sight.players.keys().chain(scene.sight.down.keys()).copied().collect();
        let squad = Squad { playing, readers };
        let offered = BTreeMap::new();
        // By the time that goes on also while a short scene holds the story's.
        let at = scene.sight.at + scene.held_for;
        let moment = moment(&self.run, scene, &offered);
        let (sets_out, told) = self.ready.round(self.run.asks_ready(), &squad, at, moment);
        if sets_out {
            round.append(self.run.set_out(scene.sight.at, scene.world));
        }
        told
    }

    fn voices(&mut self, scene: &Scene) -> Vec<Voiced> {
        let offered = offered(&scene.sight, &self.run, scene.world);
        self.voices.say(scene.done, moment(&self.run, scene, &offered))
    }

    fn due(&mut self, mut round: Round, scene: &Scene) -> Due {
        let readers = self.teller.readers();
        let mut told = self.scenes.round(&mut self.run, scene, &readers, &mut round);
        told.retain(|told| readers.contains_key(&told.to));
        self.teller.talks_with(self.scenes.hearers());
        self.short_scenes.round(&mut self.run, scene, &mut round);
        self.world_scenes.round(&mut self.run, scene, &mut round);
        told.extend(self.gets_ready(scene, &readers, &mut round));
        self.time_the_sequences(&readers, scene);
        let read_for = |run: &Run, line: &Text| slowest_reading(line, run, scene, &readers);
        self.short_scenes.time_the_shots(&mut self.run, scene, &mut round, &read_for);
        // A shot's first line, just said, is timed as the others are.
        self.time_the_sequences(&readers, scene);
        told.extend(self.short_scenes.count_the_wishes(&mut self.run, scene, &readers, &mut round));
        let is_spoken = {
            let offered = offered(&scene.sight, &self.run, scene.world);
            self.teller.is_speaking(moment(&self.run, scene, &offered))
        };
        // A remark waits for no room: it is dropped over a talk or another line. One that warns of an ambush is not.
        let is_taken = self.scenes.is_open()
            || self.run.camera().is_some()
            || is_spoken
            || round.deeds.iter().any(|deed| matches!(deed, Deed::Say { .. }));
        let foes = foes::take(&mut round.remarks);
        self.makes_remarks(&mut round, scene, is_taken);
        let offered = offered(&scene.sight, &self.run, scene.world);
        let moment = moment(&self.run, scene, &offered);
        // The talk's lines come first: what its speaker calls after it has to find the panel free of it. Then what was found, before the
        // story's deeds: a hint of the same round takes its place.
        for thing in &round.found {
            told.extend(self.teller.finds(thing, self.takers.get(thing).copied(), moment));
        }
        told.extend(self.teller.round(&round.deeds, &round.near, moment));
        // An enemy calls only where nobody else speaks, after all that the story and its friends say now.
        let is_taken = self.scenes.is_open() || self.run.camera().is_some() || round.deeds.iter().any(|deed| matches!(deed, Deed::Say { .. }));
        if !is_taken {
            let mut foes = foes::in_turn(foes, &scene.sight, &self.run).into_iter();
            told.extend(foes.find_map(|said| self.teller.foe_says(&said, moment)).into_iter().flatten());
        }
        let mut strikes = std::mem::take(&mut self.strikes);
        if self.run.state().end.is_none() {
            strikes.extend(self.blame.judge_things(|thing| self.run.state().lives.get(thing) == Some(&0)));
        }
        let strikes: Vec<(Strike, String)> = strikes
            .into_iter()
            .map(|strike| {
                let name = self.names.get(&strike.by).cloned().unwrap_or_default();
                (strike, name)
            })
            .collect();
        told.extend(self.teller.strikes(&strikes, moment));
        let put_out = strikes.iter().filter(|(strike, _)| strike.is_out).map(|(strike, _)| strike.by).collect();
        self.direct(&round.deeds, scene.sight.at);
        let checkpoint = round.checkpoint.map(|mark| mark.map(|story| self.kept_with(story)));
        let end = self.run.state().end.clone();
        Due {
            camera: self.camera(),
            actors: self.run.actors().to_vec(),
            protected: self.run.protected(),
            restart: round.restart.filter(|_| end.is_none()),
            keep: round.keep,
            put_back: round.put_back,
            checkpoint,
            deeds: round.deeds,
            released: None,
            pressed: round.pressed,
            called_off: round.called_off,
            gestures: self.scenes.gestures(),
            told,
            voices: Vec::new(),
            spoken: {
                let mut spoken = self.scenes.spoken();
                spoken.extend(self.teller.spoken());
                spoken
            },
            plans: Vec::new(),
            words: Vec::new(),
            handled: Vec::new(),
            turned: BTreeMap::new(),
            joined: BTreeMap::new(),
            working: None,
            noted: round.noted,
            end,
            put_out,
        }
    }
}

/// How long the slowest of the players' languages takes to read the line.
fn slowest_reading(line: &Text, run: &Run, scene: &Scene, readers: &Readers) -> Duration {
    let offered = BTreeMap::new();
    let moment = moment(run, scene, &offered);
    let time = |language: Option<Language>| reading_time(&filled_in(line, language, moment));
    let slowest = readers.values().map(|language| time(*language)).max();
    Duration::from_secs(slowest.unwrap_or_else(|| time(None)))
}

/// `C 7`: a living player calls the friend at place 7 of the match, from however far, who waits by a player's word. None: the line says
/// nothing of the kind, or somebody else has called him already.
fn called(from: usize, line: &str, scene: &Scene) -> Option<ToldAFriend> {
    let place: usize = line.strip_prefix("C ")?.parse().ok()?;
    let mut friends = scene.sight.friends.iter();
    let (name, friend) = friends.find(|(name, _)| scene.around.place_of(name) == Some(place))?;
    let word = friend.offers.filter(|&word| word != FriendWord::Wait)?;
    scene.sight.players.contains_key(&from).then(|| ToldAFriend {
        by: from,
        friend: name.clone(),
        word,
    })
}

fn moment<'a>(
    run: &'a Run,
    scene: &'a Scene<'a>,
    offered: &'a BTreeMap<usize, Offer<'a>>,
) -> Moment<'a> {
    Moment {
        run,
        world: scene.world,
        around: scene.around,
        offered,
        friends: &scene.sight.friends,
        things: &scene.sight.things,
        at_work: scene.at_work,
        workers: scene.workers,
        calling: scene.calling,
    }
}
