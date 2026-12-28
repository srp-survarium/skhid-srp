//! The rule's state, and what changes it: a command's value, a body's death, a body's entry.

use match_place::{PLACES, Place};

use crate::directed::{Directed, Direction};
use crate::ease::Ease;
use crate::kept::Numbers;
use crate::teleport::Blackout;
use crate::command::{BLASTS, CalmPace, CharacterRow, Command, Comes, DOORS, Life, PointRow, SOUNDS, TRAPS, TrapRow, Verdict};
use crate::doors::{DoorState, Pace, Turned};
use crate::friendly::{Friendly, Pain};
use crate::tables::RANKED_PLAYERS;
use crate::voices::{LINES, Line};
use crate::health::Health;
use crate::held::Held;
use crate::motions::{MotionRow, Playing, Told};
use crate::light::TurnedSky;
use crate::music::Cue;
use night_vision::Issue;
use crate::sides::Side;
use crate::squad::Squad;
use crate::tables::{Character, Point, Tables};
use crate::places::Places;
use crate::hits::{HIT_THINGS, SHOOTERS, Sums};
use crate::thing::{Hold, Thing};
use crate::value::{Bits, Code, DATA_BITS, Payload, Value};

/// A mission match's rule in its world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    /// Each body that the server has given a life. A player's place never is one.
    pub(crate) bodies: [Option<Body>; PLACES as usize],
    /// Which of the mission's traps the server has laid.
    pub(crate) laid: [bool; TRAPS as usize],
    /// Since when each of the mission's sounds plays.
    pub(crate) sounds: [Option<u32>; SOUNDS as usize],
    /// Which rows of the mission's scenery the server has turned, a bit each.
    pub(crate) turned: u32,
    /// When each of the mission's blasts last went off.
    pub(crate) blasts: [Option<u32>; BLASTS as usize],
    /// The recorded lines that the men speak or spoke last.
    pub(crate) lines: [Option<Line>; LINES as usize],
    /// What bullets and grenades have done to the things that they hurt.
    pub(crate) hits: [Sums; HIT_THINGS],
    /// What the server has made of each of the mission's doors.
    pub(crate) doors: [DoorState; DOORS as usize],
    /// The commands travel as the profile inputs of a place, any place's: its lane.
    pub(crate) lanes: [Lane; PLACES as usize],
    pub(crate) outcome: Outcome,
    /// The players: who has fallen and who helps him.
    pub(crate) squad: Squad,
    /// Of each body's place, the character of the man who lives or lay there last: from his entry until the next one.
    /// Its side and name are the place's in every game.
    pub(crate) worn: [Option<CharacterRow>; PLACES as usize],
    /// Of each body's place, what the last man who left it alive had left. If he came back, he began his life with it.
    pub(crate) left_with: [Option<Health>; PLACES as usize],
    /// None: the players are free.
    pub(crate) held: Option<Held>,
    /// The bodies that the server keeps from harm.
    pub(crate) guarded: Places,
    /// Whose own pictures are black for a teleport.
    pub(crate) blackout: Blackout,
    /// Of each place, the way onto the spot of a motion that its man is eased along, or was last.
    pub(crate) eases: [Option<Ease>; PLACES as usize],
    /// Where each player stood whom a scene brought from far off.
    pub(crate) kept: [Numbers; PLACES as usize],
    pub(crate) thing: Thing,
    /// How often the run has begun anew.
    pub(crate) restarts: u8,
    /// The row of the table of points at which the first player's life begins.
    pub(crate) players_from: PointRow,
    /// What players have done to the men on their own side ([`State::hurt_own`]).
    pub(crate) friendly: Friendly,
    /// Of each place, the last that it was told of the work of its hands.
    pub(crate) jobs: [Option<Told>; PLACES as usize],
    /// Whose gun is not to be seen.
    pub(crate) stowed: [bool; PLACES as usize],
    /// What the server last said of the music, and since when.
    pub(crate) music: Option<(Cue, u32)>,
    /// What a short scene has its player actors do.
    pub(crate) directed: Directed,
    /// The light the server has turned the world to, and how it gets there.
    pub(crate) light: Option<TurnedSky>,
    /// The night vision that the squad has.
    pub(crate) night_vision: Option<Issue>,
    /// Whose goggles are down, as their games said.
    pub(crate) goggles_down: Places,
    /// Whose backs have the goggles' bag.
    pub(crate) bags_on: Places,
    /// Who of the mission's men have their goggles pushed up on the brow.
    pub(crate) goggles_up: Places,
}

/// How far the mission has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Playing,
    /// The fighting is over, the verdict not yet given.
    FightOver,
    Decided(Verdict),
}

/// A place whose lives the server gives out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Body {
    /// Its next life, or the one it lives: kept until the server commands another.
    pub(crate) life: Life,
    pub(crate) stage: Stage,
    /// It died and has not entered the match since.
    pub(crate) held: bool,
    /// How it goes calmly in the life it lives or, while it is held, in its next; none: it does not.
    pub(crate) calm: Option<CalmPace>,
    /// The last that he was told of a motion since he was called calm.
    pub(crate) told: Option<Told>,
}

/// How far a life is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    /// It waits for the place's entry.
    Waits(Comes),
    /// The place has entered the match with it, and needs another to enter it again.
    Begun,
}

/// What a lane has brought.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Lane {
    /// The commands done on it, modulo 256: by it the server sees that a game's copy is its own.
    pub(crate) done: u8,
    pub(crate) coming: Option<Coming>,
}

/// A command that is not whole yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Coming {
    pub(crate) code: Code,
    /// The data values that have come, fewer than the code's.
    pub(crate) got: u8,
    pub(crate) payload: Payload,
}

impl Coming {
    pub(crate) fn begun(code: Code) -> Coming {
        Coming {
            code,
            got: 0,
            payload: Payload::default(),
        }
    }

    pub(crate) fn with(self, bits: Bits<DATA_BITS>) -> Coming {
        Coming {
            got: self.got + 1,
            payload: self.payload.with(self.got, bits),
            ..self
        }
    }

    pub(crate) fn is_whole(self) -> bool {
        self.got >= self.code.data()
    }
}

/// What a value did at its lane's tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stepped {
    /// A command begins.
    Begun,
    /// More of the command coming.
    Received,
    /// Its last value: the command is done.
    Done(Command),
    /// What the server never sends.
    Fault(Fault),
}

/// A value the server never sends on a lane. A command it ends is gone; the rest is as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// A code while the command before it was not whole. The new command has begun.
    Dropped,
    /// Data with no command coming.
    DataWithoutCode,
    /// The code and its data are no command.
    NoCommand,
    /// A life for the place of a player, whose lives are the game's own.
    NoBody,
    /// Calm or a motion, for a place that has had no life: a player's, or a body's whose first got lost.
    NoLife,
    /// A motion for a man who is not calm.
    NotCalm,
    /// A motion that the match has not.
    NoMotion,
    /// A shot that the match has not, or one about other men than its row asks for.
    NoShot,
    /// Another verdict than the one that stands, or a restart of a mission that has ended.
    Decided(Verdict),
    /// A restart that is not the next one.
    NotNext,
}

/// Who comes in where the match server lets a place enter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// A player: his life begins by the game's own rule, at this point if the tables lay the players' rows.
    Player(Option<Point>),
    /// A body, for the life that waits for it.
    Body { point: Point, character: Character, comes: Comes },
    /// Nobody: the life of this body has not come whole, or names what the match has not. The place
    /// stays out, unless what is missing still comes and the entry is played again.
    Nobody,
}

impl State {
    /// The state a match starts with.
    pub const EMPTY: State = State {
        bodies: [None; PLACES as usize],
        laid: [false; TRAPS as usize],
        sounds: [None; SOUNDS as usize],
        turned: 0,
        blasts: [None; BLASTS as usize],
        lines: [None; LINES as usize],
        hits: [[0; SHOOTERS]; HIT_THINGS],
        doors: [DoorState { turned: Turned::AsStarted, locked: false, pace: Pace::Pushed, step: None }; DOORS as usize],
        lanes: [Lane {
            done: 0,
            coming: None,
        }; PLACES as usize],
        outcome: Outcome::Playing,
        squad: Squad::EMPTY,
        worn: [None; PLACES as usize],
        left_with: [None; PLACES as usize],
        held: None,
        guarded: Places::NONE,
        blackout: Blackout::NONE,
        eases: [None; PLACES as usize],
        kept: [[None; 4]; PLACES as usize],
        thing: Thing::NOWHERE,
        restarts: 0,
        players_from: PointRow::FIRST,
        friendly: [[Pain { struck: 0, burst: 0 }; RANKED_PLAYERS]; PLACES as usize],
        jobs: [None; PLACES as usize],
        stowed: [false; PLACES as usize],
        music: None,
        directed: Directed::NOBODY,
        light: None,
        night_vision: None,
        goggles_down: Places::NONE,
        bags_on: Places::NONE,
        goggles_up: Places::NONE,
    };

    /// `lane`'s value played at its tick `now`: the one transition, total over the values.
    pub fn step(&mut self, tables: &Tables, now: u32, lane: Place, value: Value) -> Stepped {
        let at = usize::from(lane.get());
        match (value, self.lanes[at].coming) {
            (Value::Code(code), before) => {
                self.lanes[at].coming = Some(Coming::begun(code));
                match before {
                    None => Stepped::Begun,
                    Some(_) => Stepped::Fault(Fault::Dropped),
                }
            }
            (Value::Data(_), None) => Stepped::Fault(Fault::DataWithoutCode),
            (Value::Data(bits), Some(coming)) => {
                let coming = coming.with(bits);
                if !coming.is_whole() {
                    self.lanes[at].coming = Some(coming);
                    return Stepped::Received;
                }
                self.lanes[at].coming = None;
                match self.finish(tables, now, coming) {
                    Ok(command) => {
                        self.lanes[at].done = self.lanes[at].done.wrapping_add(1);
                        Stepped::Done(command)
                    }
                    Err(fault) => Stepped::Fault(fault),
                }
            }
        }
    }

    /// The effect of a command that has come whole.
    fn finish(&mut self, tables: &Tables, now: u32, whole: Coming) -> Result<Command, Fault> {
        let command = Command::unpack(whole.code, whole.payload).ok_or(Fault::NoCommand)?;
        match command {
            Command::Spawn { place, .. } if !tables.bodies().contains(place) => return Err(Fault::NoBody),
            Command::Spawn { place, life, comes } => {
                let body = self.bodies[usize::from(place.get())].get_or_insert(Body {
                    life,
                    stage: Stage::Waits(comes),
                    held: false,
                    calm: None,
                    told: None,
                });
                body.life = life;
                body.stage = Stage::Waits(comes);
            }
            Command::Calm { place, calm } => {
                let body = self.bodies[usize::from(place.get())].as_mut().ok_or(Fault::NoLife)?;
                body.calm = calm;
                if calm.is_none() {
                    body.told = None;
                }
            }
            Command::End(verdict) => match self.outcome {
                Outcome::Decided(stands) if stands != verdict => return Err(Fault::Decided(stands)),
                _ => self.outcome = Outcome::Decided(verdict),
            },
            Command::FightEnded => {
                if self.outcome == Outcome::Playing {
                    self.outcome = Outcome::FightOver;
                }
            }
            Command::LayTrap(trap) => self.laid[usize::from(trap.get())] = true,
            Command::TakeTrap(trap) => self.laid[usize::from(trap.get())] = false,
            Command::Motion { place, motion } => {
                let body = self.bodies[usize::from(place.get())].as_mut().ok_or(Fault::NoLife)?;
                if body.calm.is_none() {
                    return Err(Fault::NotCalm);
                }
                body.told = told_next(body.told, motion, tables, now)?;
            }
            Command::Pair { places, motions } => self.begin_pair(places, motions, tables, now)?,
            Command::Job { place, motion } => {
                let at = usize::from(place.get());
                self.jobs[at] = told_next(self.jobs[at], motion, tables, now)?;
            }
            Command::Stow { place, stowed } => self.stowed[usize::from(place.get())] = stowed,
            Command::Direct { place, direction: None } => self.release_actor(place),
            Command::Direct { place, direction } => self.directed.tell(place, direction),
            Command::Teleport { place, to: None } => self.black_out(place, now),
            // each game moves the body
            Command::Teleport { place, to: Some(_) } => self.leaves_where_he_was(place),
            Command::Ease { place, to } => {
                let at = usize::from(place.get());
                self.bodies[at].as_ref().ok_or(Fault::NoLife)?;
                self.eases[at] = Some(Ease { to, since: now });
            }
            Command::BeginSound(sound) => {
                if self.stroke(tables, sound, now).is_none() {
                    self.sounds[usize::from(sound.get())] = Some(now);
                }
            }
            Command::EndSound(sound) => self.sounds[usize::from(sound.get())] = None,
            Command::Turn { row, turned } => self.turn(row, turned),
            Command::Blast(blast) => self.blasts[usize::from(blast.get())] = Some(now),
            Command::Say(said) => self.speak(said, now),
            Command::Door(door, word) => self.tell_door(tables, now, door, word),
            Command::Hold(view) => self.hold(tables, now, view)?,
            Command::GoOn => {
                self.go_on(now);
                self.release_actors();
            }
            Command::Guard(places) => self.guarded = places,
            Command::Keep(stood) => self.keeps(stood),
            // each game moves the bodies, as for a teleport
            Command::PutBack(places) => {
                for place in (0..PLACES).filter_map(Place::new).filter(|&place| places.contains(place)) {
                    self.leaves_where_he_was(place);
                    self.forgets_where_he_stood(place);
                }
            }
            Command::Music(cue) => self.cue_music(cue, now),
            Command::Light(relight) => self.relight(relight, now),
            Command::NightVision(issue) => self.give_night_vision(issue),
            Command::GogglesDown(places) => self.goggles_down = places,
            Command::BagsOn(places) => self.bags_on = places,
            Command::GogglesUp(places) => self.goggles_up = places,
            Command::Thing(moved) => {
                self.thing.step(moved);
                // He died while it was on its way.
                if let Some(place) = self.carrier() && self.held(place) {
                    self.thing.leaves(place);
                }
            }
            Command::PlayersFrom(row) => self.players_begin_at(row),
            Command::Restart { nth, from } => self.restart(nth, from)?,
        }
        Ok(command)
    }

    /// The scene has no more use for the player at `place`: what it had his hands do ends, his gun is his again.
    /// Nothing happens to one who is no actor.
    fn release_actor(&mut self, place: Place) {
        if self.directed.of(place).is_some() {
            self.jobs[usize::from(place.get())] = None;
            self.stowed[usize::from(place.get())] = false;
            self.directed.tell(place, None);
        }
    }

    fn release_actors(&mut self) {
        for (place, _) in self.directed.0.into_iter().flatten() {
            self.release_actor(place);
        }
    }

    /// Both of the two begin their parts at `now`, or neither: each body has a life, is calm and has a row for his
    /// part. A player, who has no body of the mission's, plays his part as work of his hands.
    fn begin_pair(&mut self, places: [Place; 2], motions: [MotionRow; 2], tables: &Tables, now: u32) -> Result<(), Fault> {
        for (place, motion) in places.into_iter().zip(motions) {
            if tables.bodies().contains(place) {
                let body = self.bodies[usize::from(place.get())].as_ref().ok_or(Fault::NoLife)?;
                if body.calm.is_none() {
                    return Err(Fault::NotCalm);
                }
            }
            tables.motion(motion).ok_or(Fault::NoMotion)?;
        }
        for (place, motion) in places.into_iter().zip(motions) {
            let at = usize::from(place.get());
            let told = Some(Told::Plays { motion, since: now });
            match &mut self.bodies[at] {
                Some(body) if tables.bodies().contains(place) => body.told = told,
                _ => self.jobs[at] = told,
            }
        }
        Ok(())
    }

    /// Whether the body at `place` plays what [`Command::Motion`] tells him, or has no use for it any more: his death has
    /// ended it too, and one that got lost while he lives is played late.
    fn has_motion(&self, place: Place, motion: Option<MotionRow>) -> bool {
        match self.body(place) {
            None => motion.is_none(),
            Some(body) if body.held && body.stage == Stage::Begun => true,
            Some(body) => has_told(body.told, motion),
        }
    }

    /// Whether the games of this state have had `command`, or one that stands against it for good.
    pub fn has(&self, command: Command) -> bool {
        match command {
            Command::Spawn { place, life, comes } => self.body(place).is_some_and(|body| {
                body.life == life && match body.stage {
                    Stage::Waits(who) => who == comes,
                    Stage::Begun => true,
                }
            }),
            // the death of the life it was for has ended it
            Command::Calm { place, calm } => {
                let body = self.body(place);
                body.is_some_and(|body| body.calm == calm || body.held && body.stage == Stage::Begun)
            }
            Command::End(_) => self.verdict().is_some(),
            Command::FightEnded => self.fight_over(),
            Command::LayTrap(trap) => self.laid(trap),
            Command::TakeTrap(trap) => !self.laid(trap),
            Command::Motion { place, motion } => self.has_motion(place, motion),
            Command::Pair { places, motions } => places.into_iter().zip(motions).all(|(place, motion)| {
                has_told(self.jobs[usize::from(place.get())], Some(motion)) || self.has_motion(place, Some(motion))
            }),
            Command::Job { place, motion } => has_told(self.jobs[usize::from(place.get())], motion),
            Command::Stow { place, stowed } => self.stowed(place) == stowed,
            // one who has more actors than a scene has places is not told, and is not asked again
            Command::Direct { place, direction } => {
                self.direction(place) == direction || direction.is_some() && self.directed.of(place).is_none() && self.directed.is_full()
            }
            // one that got lost is not done late: by then the story may have him elsewhere
            Command::Teleport { .. } => true,
            // nor is he eased late: by then his motion has run on
            Command::Ease { .. } => true,
            Command::BeginSound(sound) => self.sound(sound).is_some(),
            Command::EndSound(sound) => self.sound(sound).is_none(),
            Command::Turn { row, turned } => self.turned(row) == turned,
            Command::Blast(blast) => self.blast(blast).is_some(),
            // one that got lost is not said late
            Command::Say(_) => true,
            Command::Door(door, word) => self.door_state(door).has(word),
            Command::Hold(view) => self.view().is_some_and(|(seen, _)| seen == view),
            Command::GoOn => self.view().is_none(),
            Command::Guard(places) => self.guarded == places,
            Command::Keep(stood) => self.keeps_already(stood),
            // one that got lost is done late: he is still where the scene left him
            Command::PutBack(places) => self.keeps_none_of(places),
            Command::Music(cue) => self.has_music(cue),
            Command::Light(relight) => self.has_light(relight),
            Command::NightVision(issue) => self.night_vision == issue,
            Command::GogglesDown(places) => self.goggles_down == places,
            Command::BagsOn(places) => self.bags_on == places,
            Command::GogglesUp(places) => self.goggles_up == places,
            Command::Thing(moved) => self.thing.has(moved),
            Command::PlayersFrom(row) => self.players_from == row,
            Command::Restart { nth, .. } => self.restarts >= nth,
        }
    }

    /// Whoever lived at `place` died. A body stays dead until the server lets it enter again, and its
    /// next life is a calm one only if the server says so anew; a player comes back by the game's own
    /// rule.
    pub fn died(&mut self, place: Place) {
        self.thing.leaves(place);
        self.release_actor(place);
        self.jobs[usize::from(place.get())] = None;
        self.eases[usize::from(place.get())] = None;
        self.forgets_where_he_stood(place);
        self.falls_silent(place);
        if let Some(body) = &mut self.bodies[usize::from(place.get())] {
            body.held = true;
            body.calm = None;
            body.told = None;
        }
    }

    /// Who comes in if `place`, which is out of the match, enters it now.
    pub fn entry(&self, place: Place, tables: &Tables) -> Entry {
        if !tables.bodies().contains(place) {
            return Entry::Player(self.players_point(tables, place));
        }
        let Some(Body { life, stage: Stage::Waits(comes), .. }) = self.body(place) else { return Entry::Nobody };
        match tables.rows(life) {
            Some((point, character)) => Entry::Body { point, character, comes },
            None => Entry::Nobody,
        }
    }

    /// `place` entered the match: a body's new life.
    pub fn entered(&mut self, place: Place) {
        if let Some(body) = &mut self.bodies[usize::from(place.get())] {
            if body.stage == Stage::Waits(Comes::New) {
                self.left_with[usize::from(place.get())] = None;
            }
            body.stage = Stage::Begun;
            body.held = false;
            self.worn[usize::from(place.get())] = Some(body.life.character);
        }
        self.squad.forget(place);
    }

    /// `place`, which was in the match, left it: the life it had is over. One commanded meanwhile waits on. `health`: what he had
    /// left who lived there; none for a dead man.
    pub fn left(&mut self, place: Place, health: Option<Health>) {
        self.thing.leaves(place);
        self.release_actor(place);
        self.falls_silent(place);
        let at = usize::from(place.get());
        if let Some(body) = self.bodies[at] {
            self.left_with[at] = health;
            if body.stage == Stage::Begun {
                self.bodies[at] = None;
            }
        }
    }

    /// What the man at the body's place `place`, who has just entered, begins his life with. None: whole.
    pub fn begins_with(&self, place: Place) -> Option<Health> {
        self.left_with[usize::from(place.get())]
    }

    /// Whether `place` is a body that died and must not come back by itself.
    pub fn held(&self, place: Place) -> bool {
        self.body(place).is_some_and(|body| body.held)
    }

    /// How the man at `place` goes calmly: a body that is calm and not dead, or a player who is a scene's actor, who
    /// walks. None for anyone else.
    pub fn calm(&self, place: Place) -> Option<CalmPace> {
        if self.direction(place).is_some() {
            return Some(CalmPace::Walk);
        }
        self.body(place).filter(|body| !body.held)?.calm
    }

    /// What the body at `place` plays of his motion at the time `now`: a man who is not dead and calm. The clip is
    /// the one for `ahead` ms later, the left hand's place the one at `now`.
    pub fn motion(&self, tables: &Tables, place: Place, now: u32, ahead: u32) -> Option<Playing> {
        let body = self.body(place).filter(|body| body.calm.is_some() && !body.held)?;
        plays(tables, body.told?, now, ahead)
    }

    /// What the man at `place`, a player too, plays of the work of his hands at `now`: one who is in the match and stands.
    pub fn job(&self, tables: &Tables, place: Place, now: u32) -> Option<Playing> {
        let is_able = !self.held(place) && !self.lies(place);
        plays(tables, self.jobs[usize::from(place.get())].filter(|_| is_able)?, now, 0)
    }

    /// Since when the man at `place` is at what [`job`](Self::job) or else [`motion`](Self::motion) play. None once he
    /// has been told to end it: it has long taken him over.
    pub fn began(&self, place: Place) -> Option<u32> {
        let told = self.jobs[usize::from(place.get())].or_else(|| self.body(place)?.told);
        match told? {
            Told::Plays { since, .. } => Some(since),
            Told::Ends { .. } => None,
        }
    }

    /// What a short scene has the player at `place` do; none: nothing.
    pub fn direction(&self, place: Place) -> Option<Direction> {
        self.directed.of(place).filter(|_| !self.lies(place))
    }

    /// Whether the man at `place` has no gun to be seen.
    pub fn stowed(&self, place: Place) -> bool {
        self.stowed[usize::from(place.get())]
    }

    /// The motion that the body at `place` was told last, whether it is over or not.
    pub fn told(&self, place: Place) -> Option<MotionRow> {
        self.body(place)?.told.map(Told::motion)
    }

    /// The character of the man who is at the body's place `place`, or lay there last. None: the place has had none,
    /// and is as it came into the match. A life that waits for the place changes nothing until its entry.
    pub fn wears(&self, place: Place) -> Option<CharacterRow> {
        self.worn[usize::from(place.get())]
    }

    /// Where a life of `place` begins, and as whom; none for a player's place, whose spawn is the
    /// game's own.
    pub fn life(&self, place: Place) -> Option<Life> {
        self.body(place).map(|body| body.life)
    }

    fn body(&self, place: Place) -> Option<Body> {
        self.bodies[usize::from(place.get())]
    }

    /// Whether the server has laid `trap` and not taken it away since. It says nothing of what became
    /// of the trap: the game lays its own at the step that changes this and takes it away so. One that
    /// went off or was disarmed is therefore taken away before it is laid again. The rule does not know
    /// the match's tables: it keeps a trap that they do not have as laid, as it keeps a life of a row
    /// that is not there, and it is for whoever checks a world to refuse both.
    pub fn laid(&self, trap: TrapRow) -> bool {
        self.laid[usize::from(trap.get())]
    }

    /// Whether `trap` lets the one who lives at `place` pass: a player as one of the players' own
    /// side, a body as one of the character's who is there ([`wears`](Self::wears)). No one passes by a row that
    /// `tables` do not have.
    pub fn lets_pass(&self, tables: &Tables, trap: TrapRow, place: Place) -> bool {
        let side = if tables.bodies().contains(place) {
            self.wears(place).and_then(|row| tables.character(row)).map(|character| character.side)
        } else {
            Some(Side::PLAYERS)
        };
        let spares = tables.trap(trap).map(|(_, spares)| spares);
        side.zip(spares)
            .is_some_and(|(side, spares)| spares.contains(side))
    }

    /// Who has the thing in his hands, or is to have it: the game gives it to him while this says so.
    pub fn carrier(&self) -> Option<Place> {
        self.thing.carrier()
    }

    /// The point at which the server has the thing lie. None: it is nowhere, in somebody's hands, or where it fell from them.
    pub fn thing_lies(&self) -> Option<PointRow> {
        self.thing.point()
    }

    /// Whether the thing has left the hands that the server gave it into, and has not been laid or given anew: it is where the
    /// game let it fall.
    pub fn thing_fell(&self) -> bool {
        self.thing.hold == Hold::LetGo
    }

    /// Whether the thing has been in its carrier's hands: from then on he does not get it back if it is not there.
    pub fn thing_taken(&self) -> bool {
        self.thing.hold == Hold::Taken
    }

    /// Whether whoever carries the thing may strike with it.
    pub fn thing_strikes(&self) -> bool {
        self.thing.strikes()
    }

    /// The thing is in the hands of whoever lives at `place`.
    pub fn takes(&mut self, place: Place) {
        self.thing.taken(place);
    }

    /// Whoever lives at `place` has let the thing go, or cannot hold it.
    pub fn lets_go(&mut self, place: Place) {
        self.thing.leaves(place);
    }

    /// How the mission ended, once it has.
    pub fn verdict(&self) -> Option<Verdict> {
        match self.outcome {
            Outcome::Decided(verdict) => Some(verdict),
            Outcome::Playing | Outcome::FightOver => None,
        }
    }

    /// Whether the fighting is over: by the command that says so, or by the verdict.
    pub fn fight_over(&self) -> bool {
        self.outcome != Outcome::Playing
    }

    /// The commands done on `lane`, modulo 256.
    pub fn commands_done(&self, lane: Place) -> u8 {
        self.lanes[usize::from(lane.get())].done
    }
}

/// What a man is told after `told` by a command for `motion`, or for none.
fn told_next(told: Option<Told>, motion: Option<MotionRow>, tables: &Tables, now: u32) -> Result<Option<Told>, Fault> {
    Ok(match (motion, told) {
        // what is still played goes on, so a command that comes again changes nothing
        (Some(row), Some(told @ Told::Plays { motion, .. })) if row == motion && plays(tables, told, now, 0).is_some() => Some(told),
        (Some(row), _) => {
            tables.motion(row).ok_or(Fault::NoMotion)?;
            Some(Told::Plays { motion: row, since: now })
        }
        (None, Some(Told::Plays { motion, .. })) => Some(Told::Ends { motion, since: now }),
        (None, told) => told,
    })
}

/// Whether what a man was told is what a command for `motion`, or for none, tells him.
fn has_told(told: Option<Told>, motion: Option<MotionRow>) -> bool {
    match motion {
        Some(row) => matches!(told, Some(Told::Plays { motion, .. }) if motion == row),
        None => !matches!(told, Some(Told::Plays { .. })),
    }
}

/// The clip that is played at `now` of what a man was `told`.
fn plays(tables: &Tables, told: Told, now: u32, ahead: u32) -> Option<Playing> {
    tables.motion(told.motion())?.playing(told, now, ahead)
}
