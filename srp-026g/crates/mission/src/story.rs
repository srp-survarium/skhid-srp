//! What happens in a mission: its stages, their rules, and the steps that a rule or a talk takes.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::condition::{Condition, Quantity};
use crate::talk::{Answer, Row};
use crate::names::{Asks, NameKind, all};
use crate::shared::Bearing;
use crate::words::{Enemies, GoPace, How, HumanEvent, OnOff, Relation, RevealHow, TaskVerb, Bark, WornThing};
use crate::{Arrival, Metres, Mission, Name, Percent, Played, Seconds, Span, Speaker, Spot, Text, Whereabouts, Who};

/// Something that is asked of the players.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Objective {
    /// Its place in the list of all, the lowest first.
    pub order: i64,
    /// The line at the top of the screen while it is the present one.
    pub goal: Text,
    /// Its name in Tab and on the end screen. None: it is not listed there.
    pub short: Option<Text>,
    /// What it asks, for Tab.
    pub text: Option<Text>,
    /// The text for a run in which the task's thing lies at that point, so that a hint is true for the place drawn. A
    /// drawn mission has none: the one of its place is its [`Objective::text`].
    pub text_at: Vec<(Name, Text)>,
    pub is_optional: bool,
    /// An optional task that is still open at "win" is ticked by it.
    pub is_ticked_at_win: bool,
    /// It counts, and is ticked by itself once its count is reached.
    pub count: Option<Tally>,
}

/// What a task counts, and up to how many.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tally {
    pub of: i64,
    /// So many more for each player beyond the first; the match adds them as it is made, and then this is none.
    pub per_player: Option<f64>,
    pub counts: Quantity,
}

/// A part of the story. Its rules are live while it is the present stage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    /// The chapter of whose folder it is, if that folder shares something.
    pub chapter: Option<Name>,
    pub goal: Option<Goal>,
    /// Here a dead body may go after so long, even in sight.
    pub corpses: Option<Seconds>,
    /// From top to bottom, as they are asked.
    pub rules: Vec<Rule>,
}

/// What the stages of its folder share. It is entered with the first of them that is entered and left when a stage
/// outside it is. Its rules are asked before the stage's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chapter {
    /// The goal of those of its stages that name none.
    pub goal: Option<Goal>,
    pub corpses: Option<Seconds>,
    pub rules: Vec<Rule>,
}

/// A side track: rules that run beside the main line from the moment it is switched on until it is switched off,
/// over every change of the stage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    /// From top to bottom, as they are asked.
    pub rules: Vec<Rule>,
}

/// What a clock runs by that does not run all the time. Every line that starts the clock of one name says the same of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunsWhile {
    /// The clock runs only while this holds, and stands otherwise, with what it had left.
    pub condition: Condition,
    /// What the players read under the clock while it stands.
    pub why: Option<Text>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Goal {
    pub objective: Name,
    /// Where its pin stands.
    pub marker: Option<Whereabouts>,
    /// The clock that is shown with it.
    pub timer: Option<Name>,
}

impl Mission {
    /// What the stage shares with the others of its folder, if the folder shares anything.
    pub fn chapter_of(&self, stage: &Name) -> Option<&Chapter> {
        let chapter = self.stages[stage].chapter.as_ref();
        chapter.map(|chapter| &self.chapters[chapter])
    }

    /// The goal while this stage is the present one: the stage's own, else its chapter's.
    pub fn goal_in(&self, stage: &Name) -> Option<&Goal> {
        let own = self.stages[stage].goal.as_ref();
        own.or_else(|| self.chapter_of(stage)?.goal.as_ref())
    }

    /// After how long a dead body may go even in sight while this stage is the present one: by the stage's own word,
    /// else by its chapter's. None: it stays while it is seen.
    pub fn corpses_in(&self, stage: &Name) -> Option<Seconds> {
        self.stages[stage].corpses.or_else(|| self.chapter_of(stage)?.corpses)
    }

    /// Every rule of the mission with the name of the stage, chapter or track it stands in.
    pub fn every_rule(&self) -> impl Iterator<Item = (&Name, &Rule)> {
        let stages = self.stages.iter().map(|(name, stage)| (name, &stage.rules));
        let chapters = self.chapters.iter().map(|(name, chapter)| (name, &chapter.rules));
        let tracks = self.tracks.iter().map(|(name, track)| (name, &track.rules));
        let all = stages.chain(chapters).chain(tracks);
        all.flat_map(|(name, rules)| rules.iter().map(move |rule| (name, rule)))
    }

    /// Whether the squad is asked at some step whether it is ready: its clock waits for that ([`Step::Ready`]).
    pub fn asks_ready(&self) -> bool {
        let mut asks = false;
        for (_, rule) in self.every_rule() {
            Step::walk(&rule.steps, &mut |step| asks |= matches!(step, Step::Ready(_)));
        }
        asks
    }
}

/// On this event, if this holds, these steps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    /// Where it begins in the file of its stage.
    pub line: u32,
    pub on: Event,
    /// What players read where a use calls the rule. None: the word that the panel has for a man, a thing or a crate.
    pub prompt: Option<Text>,
    /// A key or a document that the squad has to have found, or the use that calls the rule does not happen.
    pub needs: Option<Name>,
    /// The motion of the player who holds the key for that use; None: he holds it as he is.
    pub motion: Option<Name>,
    pub only_if: Option<Condition>,
    pub fires: Fires,
    pub steps: Vec<Step>,
}

/// How often a rule fires, and whether what was before its stage counts for it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fires {
    /// What is already so as the stage begins counts, too.
    Once,
    /// Only what happens from the stage's beginning on counts.
    OnceFromNow,
    /// Each time from the stage's beginning on, but not sooner than so long after the last.
    Again(Seconds),
}

/// Everything but a [`Happening`] is made by the story itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    /// The stage has begun.
    Entered,
    /// This clock has run out.
    Timer(Name),
    /// It has become true.
    When(Condition),
    /// So long since the story last moved on.
    NoProgress(Seconds),
    Happening(Happening),
}

impl Event {
    /// Whether it leaves something that is so from then on, as a player who came in is inside. A rule that fires once
    /// counts that too, as its stage begins. (Of a condition a rule asks at that moment anyway.)
    pub fn lasts(&self) -> bool {
        match self {
            Event::Happening(
                Happening::Enter { .. }
                | Happening::Done(_)
                | Happening::Arrived { .. }
                | Happening::Destroyed(_)
                | Happening::Killed(_)
                | Happening::Taken { .. }
                | Happening::Delivered { .. }
                | Happening::Found(_)
                | Happening::Sprung(_)
                | Happening::Thrown(_)
                | Happening::Spent(_),
            ) => true,
            Event::Entered
            | Event::Timer(_)
            | Event::When(_)
            | Event::NoProgress(_)
            | Event::Happening(
                Happening::Use { .. }
                | Happening::Seen(_)
                | Happening::Missing(_)
                | Happening::BodyFound(_)
                | Happening::Human(_)
                | Happening::Damaged(_)
                | Happening::Mended(_)
                | Happening::Tripped(_)
                | Happening::Shouted { .. }
                | Happening::Dropped(_)
                | Happening::Shot(_)
                | Happening::Grenade(_)
                | Happening::Look { .. }
                | Happening::Pulled { .. }
                | Happening::Opened { .. }
                | Happening::Loses(_)
                | Happening::Does { .. },
            ) => false,
        }
    }
}

/// What of a player reaches a spot.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Regard {
    /// He has looked at it, with nothing of the map between, from within so far for so long.
    Eyes { within: Metres, hold: Seconds },
    /// The same down the sights of his gun.
    Sights { within: Metres, hold: Seconds },
    /// His fire, blow or grenade has hurt the character who is the spot.
    Harm,
    /// He is inside this area with a free line to the spot: what a rule that begins a talk waits for.
    Line { from: Name },
}

/// Something that happens in the match around the story. Of two at one moment the lesser one counts as the first: by their
/// kind, then by the names in them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Happening {
    /// One of these comes into this area.
    Enter { area: Name, who: Who },
    /// A player holds the use key at it; None: as long as every use takes.
    Use { spot: Spot, hold: Option<Seconds> },
    /// A member of this group has seen a player and told it.
    Seen(Name),
    /// This group has missed one of its own.
    Missing(Name),
    /// A member of this group has found a dead mate.
    BodyFound(Name),
    /// It has ended.
    Done(Played),
    /// The character has come to the point.
    Arrived { who: Name, at: Name },
    /// This has become of a player.
    Human(HumanEvent),
    /// The target has lost a life.
    Damaged(Name),
    /// A player has given the target a life back.
    Mended(Name),
    /// The target has lost its last life.
    Destroyed(Name),
    /// A man of them has died: a character, or any member of a group.
    Killed(Who),
    /// A trap of the mission has gone off.
    Tripped(Name),
    /// The thing is in somebody's hands; `by`: in the hands of one of these.
    Taken { thing: Name, by: Option<Who> },
    /// The thing lies on the ground again, where its carrier fell or let it go.
    Dropped(Name),
    /// The thing is put down for good; `by`: by one of these.
    Delivered { thing: Name, by: Option<Who> },
    /// A player has found this stash, document or key. The story makes it of the use that takes it; the match never says it.
    Found(Name),
    /// A player has fired a gun without a silencer inside this area.
    Shot(Name),
    /// A player's grenade has gone off inside this area.
    Grenade(Name),
    /// Something of a player has reached this spot: his eyes, his sights, his fire or a free line.
    Look { at: Spot, how: Regard },
    /// The ambush is sprung, which happens once.
    Sprung(Name),
    /// The last man of this pressure has come. The story knows it itself; the match never says it.
    Spent(Name),
    /// The levers of this name are thrown. The story makes it of the pulls; the match never says it.
    Thrown(Name),
    /// The player at this place has taken hold of the lever at this point, and so many players stand.
    Pulled { levers: Name, at: Name, by: usize, standing: usize },
    /// A player or a man of the mission has opened this door; `by`: one of these.
    Opened { door: Name, by: Option<Who> },
    /// A man of `group` has shouted within a shout of a man of `by`, who heard it.
    Shouted { group: Name, by: Name },
    /// The group counts one man fewer than it did: a death of one of its own that it knows of. The story makes it of the
    /// group's count; the match never says it.
    Loses(Name),
    /// One of these has just done what this kind of short line names.
    Does { who: Who, what: Bark },
}

/// How enemies treat a friend of the players in a way of his own. None: as before, at first as his profile has it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Treats {
    /// Calm enemies neither see nor hear him.
    pub unnoticed: Option<bool>,
    /// They aim at him only if there is nobody else to aim at.
    pub chosen_last: Option<bool>,
}

impl Treats {
    /// What it says takes the place of what was said before.
    pub fn then(self, later: Treats) -> Treats {
        Treats {
            unnoticed: later.unnoticed.or(self.unnoticed),
            chosen_last: later.chosen_last.or(self.chosen_last),
        }
    }
}

/// So many pins that steps set can a panel show at once, beside the goal's.
pub const MOST_PINS: usize = 8;

/// Everything but a [`Deed`] is done by the story itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Step {
    Goto(Name),
    Win,
    /// The mission is lost, and why.
    Fail(Text),
    Set {
        fact: Name,
        value: i64,
    },
    /// The fact goes up or down.
    Add {
        fact: Name,
        by: i64,
    },
    /// Starts this clock, anew if it runs.
    Timer {
        clock: Name,
        runs: Seconds,
    },
    /// Stops this clock, if it runs.
    Cancel(Name),
    Objective {
        objective: Name,
        verb: TaskVerb,
        /// The reason of a failed task, which its row in Tab and on the end screen shows.
        why: Option<Text>,
    },
    /// A pin on the maps, named on Tab's, which stays until it is taken away.
    Mark {
        at: Spot,
        label: Text,
        /// It stands in the world too, with its metres. There the goal's pin stands alone unless an author asks.
        in_world: bool,
    },
    /// Takes away the pin of this place.
    Unmark(Spot),
    /// A thing that is hidden is shown from now on, so that nobody is stuck.
    Reveal {
        thing: Name,
        how: RevealHow,
        /// The width of the circle, where it is not the thing's own.
        within: Option<Metres>,
    },
    /// The radio of this site is dead from now on.
    CutRadio(Name),
    /// From now on enemies treat this friend of the players so, in what the step says.
    Treat { who: Name, treats: Treats },
    /// Its group fights by this list from now on, in place of any other.
    Encounter(Name),
    /// How these two sides stand to each other from now on.
    Relation { sides: [Name; 2], to: Relation },
    /// The run is kept here for a restart, and from now on the players begin at this respawn group.
    Checkpoint {
        name: Name,
        group: Name,
    },
    /// Switches this side track on or off.
    Track {
        track: Name,
        to: OnOff,
    },
    /// Switches what is seen at a place: a lamp, a fire or a smoke.
    Switch {
        effect: Name,
        to: OnOff,
    },
    Deed(Deed),
    /// Steps that run one after another beside the rule, some of them waiting: a `do`.
    Sequence(Vec<Step>),
    /// A scene in the world begins, unless it was played before.
    Play(Name),
    /// A short scene with the camera begins, unless it was shown before.
    Show(Name),
    /// Steps that run beside those of a shot of a short scene, from a moment in it on.
    Beside {
        after: Seconds,
        steps: Vec<Step>,
    },
    /// So long before the next step of its sequence.
    Wait(Seconds),
    /// He walks to the point, and the next step of the sequence comes when he is there, or after `timeout`.
    Go {
        who: Name,
        to: Name,
        /// None: as he walks of himself.
        pace: Option<GoPace>,
        timeout: Seconds,
        /// What comes first of what is next, if he is not there in time.
        on_timeout: Vec<Step>,
    },
    /// A choice that the players make: its sequence waits for it, and goes on with the steps of the answer.
    Ask(Box<Ask>),
    /// The squad is asked whether it is ready: its sequence waits until enough of the players are, and the count to
    /// setting out has run. The mission's clock, by which its time limit goes, begins then. A mission has one at most.
    Ready(Box<Ready>),
    /// The steps of `then` if this holds as the story comes to them, and otherwise the others.
    If {
        only_if: Condition,
        then: Vec<Step>,
        otherwise: Vec<Step>,
    },
}

/// The card that asks the squad whether it is ready.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ready {
    /// What the count to setting out is called.
    pub title: Text,
    /// So long from when enough are ready until the squad sets out.
    pub countdown: Seconds,
    /// What stands on the card, as under a job's brief.
    pub rows: Vec<Row>,
}

impl Asks for Ready {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Ready { title, countdown: _, rows } = self;
        title.asks(each);
        rows.iter_mut().for_each(|row| row.asks(each));
    }
}

/// A choice in the middle of the story, as it is put to the players.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ask {
    /// By which conditions ask what was answered.
    pub question: Name,
    pub speaker: Speaker,
    pub text: Text,
    /// The squad votes on it; otherwise the first pick decides.
    pub is_voted: bool,
    /// Who is this near the speaker is asked. None: as near as a talk is heard.
    pub near: Option<Metres>,
    /// The answer that is taken if nobody picks in time.
    pub no_result: Name,
    pub answers: Vec<Offered>,
}

/// One of the answers of a choice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Offered {
    pub name: Name,
    pub answer: Answer,
}

/// What the story has others do.
/// What a step says of a door.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoorWord {
    Open,
    Shut,
    /// The same inside a short scene, which has one clock: the leaf moves now or stays open, and nothing waits for it.
    ShutAtOnce,
    Lock,
    Unlock,
}

/// What a blast does to what stands near it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BlastHarm {
    Harmless,
    /// It hurts as a grenade does: `damage` at its point, in the points of which a man has 100, less with the
    /// distance, nothing past `range`, and nothing behind a wall.
    Hurts { range: Metres, damage: u16 },
}

/// What a step says of the night vision.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Goggled {
    /// The squad has it; `put_on`: the goggles also come down over each player's eyes as it reaches him.
    Given { put_on: bool },
    #[default]
    Taken,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Deed {
    /// A line under the goal.
    Hint(Text),
    Say {
        speaker: Speaker,
        line: Text,
        /// The gesture that the man who says it makes as he does.
        gesture: Option<Gesturing>,
        /// What is done while the line is read.
        shares: Vec<AtShare>,
        /// In a low voice: small letters, and only those near him hear it.
        low: bool,
    },
    /// The man makes this gesture.
    Gesture {
        who: Name,
        gesture: Gesturing,
    },
    /// The man turns to the place.
    Face {
        who: Name,
        at: Whereabouts,
    },
    /// The man makes this act of the motions' table, once.
    Act {
        who: Name,
        act: Name,
    },
    /// The man holds himself so until told otherwise.
    Pose {
        who: Name,
        bearing: Bearing,
    },
    /// Two make one motion of the motions' table together.
    Pair(Pairing),
    /// The men of the gathering start this pastime now; `kept`: and draw no other until the gathering is freed.
    Pastime {
        gathering: Name,
        pastime: Name,
        kept: bool,
    },
    /// The gathering draws its pastimes by chance again.
    PastimeFree(Name),
    Talk(Name),
    /// The ambush is sprung now, if its men lie in wait.
    Spring(Name),
    /// Raises the site's groups to fighting alarm immediately.
    Alarm(Name),
    /// A sound of the game, heard from a point.
    Sound {
        name: Name,
        at: Name,
    },
    /// The sound of this name that goes on at a point ends.
    SoundOff {
        name: Name,
        at: Name,
    },
    /// A blast at a point, seen and heard.
    Blast { at: Name, harm: BlastHarm },
    /// A theme of the game that every player hears, from now on. None: it comes up as usual.
    Music {
        track: Name,
        fade: Option<Seconds>,
    },
    /// The music falls silent.
    MusicOff {
        fade: Option<Seconds>,
    },
    /// The sky is turned to this light for every player, over so long. None: as long as usual.
    Light {
        to: Name,
        fade: Option<Seconds>,
    },
    /// The squad is given night vision, or it is taken away.
    NightVision(Goggled),
    /// This man of the cast wears the thing on his back from now on; none: he wears nothing there any more.
    Wear {
        man: Name,
        thing: Option<WornThing>,
    },
    /// The fight is over for good: no more waves, the enemies who are left break off, nobody can be hurt.
    EndFight,
    /// They get bodies now; None: at an entry that nobody sees.
    Bring {
        who: Who,
        at: Option<Arrival>,
    },
    /// Those of them who live stand at these points from now on, one each, looking the point's way, with the life they have.
    Teleport {
        who: Who,
        at: Vec<Name>,
        /// A player who has his own picture has it go black for it.
        black: bool,
    },
    /// Instead of their daily life, until the next order or a release.
    Order {
        who: Who,
        order: Order,
    },
    Release(Who),
    /// He goes to the point and stays there: what a `go` has him do.
    Go {
        who: Name,
        to: Name,
        pace: Option<GoPace>,
    },
    /// What is to be of a door.
    Door {
        door: Name,
        word: DoorWord,
        /// The character who opens or shuts it with his motion; none: it moves by itself.
        who: Option<Name>,
    },
    /// The group goes out of the story: its people are none of its any more, and give their bodies back once nobody sees
    /// them go.
    Dismiss(Name),
    /// New people of a template group come in.
    Wave {
        /// From 0 up: [`crate::Mission::number_waves`]. The men of the cast say whose they are by it.
        wave: u16,
        group: Name,
        /// As the author orders them: they are tried one after the other.
        from: Vec<Name>,
        /// Seconds that pass before they come.
        after: Option<Seconds>,
        /// Seconds at those entries before any that nobody sees will do.
        entry_wait: Seconds,
        /// Seconds from when the wave is due that it waits for bodies. Whoever has none by then does not come.
        wait_at_most: Seconds,
        timing: Timing,
        order: Option<Order>,
        /// So many come with one player.
        count: i64,
        per_player: Option<f64>,
    },
    /// This man of the cast is given night vision of his own and has it over his eyes from now on: before it he has
    /// neither the sight nor the goggles on his head.
    Goggles { man: Name, up: bool },
}

/// Who decides when a wave comes, once its `after` has passed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Timing {
    /// The director, when the players can take it.
    Paced,
    /// Nobody: it comes at once.
    Now,
    /// Its men come one by one, as the fight loses them: the author's "pressure". The wave's `count` is how many come at most.
    Pressure(Pressure),
}

/// A fight that goes on while something holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pressure {
    /// What the author calls it, and `on spent=` waits for.
    pub name: Name,
    /// So many of its men are in the fight with one player: when fewer are, one more comes.
    pub keep: i64,
    pub per_player: Option<f64>,
    /// It ends when this no longer holds.
    pub holds: Condition,
    /// Seconds from one man to the next, at the least. None: the next one comes as soon as he is wanted.
    pub every: Option<Span>,
}

/// Who makes a motion of two: the first has the thing until the motion's mark, and the second from then on. One of the
/// two may be a player, never both.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Partners {
    /// Two characters.
    Men([Name; 2]),
    /// A character and whichever player presses the use key at them, who does what `player` says.
    Player { man: Name, player: PlayersPart },
}

impl Partners {
    pub fn has_player(&self) -> bool {
        matches!(self, Partners::Player { .. })
    }
}

/// Which way the thing goes between a character and a player, by what the player does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayersPart {
    /// The character has it first.
    Takes,
    /// The player has it first.
    Gives,
}

/// Two bodies and one motion of both.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pairing {
    pub partners: Partners,
    /// A pair of the motions' table. None: the usual one, or one whose clips show the thing.
    pub motion: Option<Name>,
    /// A prop in the hand.
    pub thing: Option<Name>,
    /// So long at the most the story waits for them.
    pub within: Seconds,
}

/// A gesture of the motions' table as a man is told to make it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gesturing {
    pub gesture: Name,
    /// What a pointing arm points at: he turns to it first.
    pub at: Option<Whereabouts>,
}

/// Steps that run beside what comes after a line, once so much of the line's time has passed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AtShare {
    pub percent: Percent,
    pub steps: Vec<Step>,
}

/// Where a man who is told to carry a thing takes it, and what becomes of it there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CarryTo {
    /// It is put down at this point for good: it is delivered.
    Deliver(Name),
    /// It is set at this point: it lies there, and whoever may carry it takes it up again.
    PutDown(Name),
}

impl CarryTo {
    pub fn point(&self) -> &Name {
        match self {
            CarryTo::Deliver(point) | CarryTo::PutDown(point) => point,
        }
    }

    /// For the walk over every name of a mission.
    fn point_mut(&mut self) -> &mut Name {
        match self {
            CarryTo::Deliver(point) | CarryTo::PutDown(point) => point,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Order {
    /// Go to this point and stay. With `pose` he holds himself so there while nothing is wrong: a row of the motions' poses.
    Stay { at: Name, pose: Option<Name> },
    /// Keep to them, behind. `listens`: a player's word holds him.
    Follow { who: Who, listens: bool },
    /// Go this way; with `led`, before them and at their pace.
    Walk { route: Name, led: Option<Led> },
    /// Fight inside this area and do not leave it.
    Hold(Name),
    /// Go to this area to fight there.
    Attack(Name),
    /// Keep the posts of this site.
    Man(Name),
    /// One man goes to the radio at this point and calls for so long.
    CallHelp { at: Name, seconds: Seconds },
    /// Wreck the target. With `seconds`, one man at a time goes to it and works at it for so long without a break, which takes
    /// one of its lives. Without, its men fire and throw at it, which wrecks a thing that fire hurts.
    Wreck { target: Name, seconds: Option<Seconds> },
    /// Go to the thing, unless he has it, and take it up. With `to` he carries it there and puts it down, else he keeps it
    /// through the orders that follow.
    Carry {
        thing: Name,
        to: Option<CarryTo>,
        /// None: he comes to it by a way of his own.
        trail: Option<Trail>,
    },
    /// Go at them to fight, by what is known of where they are. While nothing is known of any of them, `area` is attacked,
    /// if the order names one.
    AttackThem { target: Who, area: Option<Name> },
    /// Lie in wait at the posts of this ambush, silent, until it is sprung.
    Ambush(Name),
    /// Go for whoever carries this thing.
    Hunt(Name),
}

/// The way to a thing in the steps of the player who was at it first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trail {
    /// He goes round it to where that player came into it.
    pub area: Name,
    /// The way he takes where he cannot walk in those steps.
    pub fallback: Name,
}

/// Whom a man who walks a route takes with him.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Led {
    pub who: Who,
    /// He waits when they are further back.
    pub wait_beyond: Option<Metres>,
    pub how: Option<How>,
    /// What he does in a fight. None: he fights at their side.
    pub enemies: Option<Enemies>,
    /// A player's word holds him.
    pub listens: bool,
}

impl Asks for Objective {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Objective { order: _, goal, short, text, text_at, is_optional: _, is_ticked_at_win: _, count } = self;
        goal.asks(each);
        for line in short.iter_mut().chain(text) {
            line.asks(each);
        }
        for (point, line) in text_at {
            each(NameKind::Point, point);
            line.asks(each);
        }
        if let Some(tally) = count {
            tally.counts.asks(each);
        }
    }
}

impl Asks for Stage {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Stage {
            chapter,
            goal,
            corpses: _,
            rules,
        } = self;
        if let Some(chapter) = chapter {
            each(NameKind::Chapter, chapter);
        }
        goal.asks(each);
        rules.asks(each);
    }
}

impl Asks for Chapter {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Chapter {
            goal,
            corpses: _,
            rules,
        } = self;
        goal.asks(each);
        rules.asks(each);
    }
}

impl Asks for Track {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Track { rules } = self;
        rules.asks(each);
    }
}

impl Asks for RunsWhile {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let RunsWhile { condition, why } = self;
        condition.asks(each);
        why.asks(each);
    }
}

impl Asks for Goal {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        // A clock's name is asked for by nobody: it is there while it runs.
        let Goal {
            objective,
            marker,
            timer: _,
        } = self;
        each(NameKind::Objective, objective);
        marker.asks(each);
    }
}

impl Asks for Rule {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Rule {
            line: _,
            on,
            prompt,
            needs,
            motion,
            only_if,
            fires: _,
            steps,
        } = self;
        on.asks(each);
        prompt.asks(each);
        all(NameKind::Thing, needs, each);
        all(NameKind::Work, motion, each);
        only_if.asks(each);
        steps.asks(each);
    }
}

impl Asks for Event {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Event::When(condition) => condition.asks(each),
            Event::Happening(happening) => happening.asks(each),
            Event::Entered | Event::Timer(_) | Event::NoProgress(_) => {}
        }
    }
}

impl Asks for Happening {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Happening::Enter { area, who } => {
                each(NameKind::Area, area);
                who.asks(each);
            }
            Happening::Shot(area) | Happening::Grenade(area) => each(NameKind::Area, area),
            Happening::Look { at, how } => {
                at.asks(each);
                if let Regard::Line { from } = how {
                    each(NameKind::Area, from);
                }
            }
            Happening::Use { spot, hold: _ } => spot.asks(each),
            Happening::Seen(group) | Happening::Missing(group) | Happening::BodyFound(group) => {
                each(NameKind::Group, group);
            }
            Happening::Tripped(trap) => each(NameKind::Trap, trap),
            Happening::Shouted { group, by } => {
                each(NameKind::Group, group);
                each(NameKind::Group, by);
            }
            Happening::Sprung(ambush) => each(NameKind::Ambush, ambush),
            // The name of a pressure is like that of a clock: nothing is looked up by it.
            Happening::Spent(_) => {}
            Happening::Done(played) => played.asks(each),
            Happening::Arrived { who, at } => {
                each(NameKind::Character, who);
                each(NameKind::Point, at);
            }
            Happening::Human(_) => {}
            Happening::Damaged(target) | Happening::Mended(target) | Happening::Destroyed(target) => {
                each(NameKind::Target, target);
            }
            Happening::Killed(who) => who.asks(each),
            Happening::Loses(group) => each(NameKind::Group, group),
            Happening::Does { who, what: _ } => who.asks(each),
            Happening::Dropped(thing) => each(NameKind::Thing, thing),
            Happening::Taken { thing, by } | Happening::Delivered { thing, by } => {
                each(NameKind::Thing, thing);
                by.asks(each);
            }
            Happening::Found(thing) | Happening::Thrown(thing) => each(NameKind::Thing, thing),
            Happening::Pulled { levers, at, by: _, standing: _ } => {
                each(NameKind::Thing, levers);
                each(NameKind::Point, at);
            }
            Happening::Opened { door, by } => {
                each(NameKind::Door, door);
                by.asks(each);
            }
        }
    }
}

impl Step {
    /// Every step of these, and every step on either side of an "if" among them, in the order in which they stand.
    pub fn walk<'a>(steps: &'a [Step], each: &mut dyn FnMut(&'a Step)) {
        for step in steps {
            each(step);
            match step {
                Step::If { then, otherwise, .. } => {
                    Step::walk(then, each);
                    Step::walk(otherwise, each);
                }
                Step::Sequence(steps) | Step::Beside { steps, .. } | Step::Go { on_timeout: steps, .. } => Step::walk(steps, each),
                Step::Deed(Deed::Say { shares, .. }) => {
                    for share in shares {
                        Step::walk(&share.steps, each);
                    }
                }
                Step::Ask(ask) => {
                    for offered in &ask.answers {
                        Step::walk(&offered.answer.steps, each);
                    }
                }
                _ => {}
            }
        }
    }

    /// The same, to change them.
    pub fn walk_mut(steps: &mut [Step], each: &mut dyn FnMut(&mut Step)) {
        for step in steps {
            each(step);
            match step {
                Step::If { then, otherwise, .. } => {
                    Step::walk_mut(then, each);
                    Step::walk_mut(otherwise, each);
                }
                Step::Sequence(steps) | Step::Beside { steps, .. } | Step::Go { on_timeout: steps, .. } => Step::walk_mut(steps, each),
                Step::Deed(Deed::Say { shares, .. }) => {
                    for share in shares {
                        Step::walk_mut(&mut share.steps, each);
                    }
                }
                Step::Ask(ask) => {
                    for offered in &mut ask.answers {
                        Step::walk_mut(&mut offered.answer.steps, each);
                    }
                }
                _ => {}
            }
        }
    }
}

impl Asks for Step {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Step::Goto(stage) => each(NameKind::Stage, stage),
            Step::Set { fact, value: _ } | Step::Add { fact, by: _ } => each(NameKind::Fact, fact),
            Step::Objective { objective, verb: _, why } => {
                each(NameKind::Objective, objective);
                if let Some(why) = why {
                    why.asks(each);
                }
            }
            Step::Mark { at, label, in_world: _ } => {
                at.asks(each);
                label.asks(each);
            }
            Step::Unmark(at) => at.asks(each),
            Step::Reveal { thing, how: _, within: _ } => each(NameKind::Thing, thing),
            Step::CutRadio(site) => each(NameKind::Site, site),
            Step::Encounter(encounter) => each(NameKind::Encounter, encounter),
            Step::Checkpoint { name: _, group } => each(NameKind::RespawnGroup, group),
            Step::Track { track, to: _ } => each(NameKind::Track, track),
            Step::Switch { effect, to: _ } => each(NameKind::Effect, effect),
            Step::Fail(why) => why.asks(each),
            Step::Treat { who, treats: _ } => each(NameKind::Character, who),
            Step::Relation { sides, to: _ } => all(NameKind::Side, sides, each),
            Step::Deed(deed) => deed.asks(each),
            Step::If {
                only_if,
                then,
                otherwise,
            } => {
                only_if.asks(each);
                then.asks(each);
                otherwise.asks(each);
            }
            Step::Sequence(steps) => steps.asks(each),
            Step::Play(scene) => each(NameKind::Scene, scene),
            Step::Show(cutscene) => each(NameKind::Cutscene, cutscene),
            Step::Beside { after: _, steps } => steps.asks(each),
            Step::Go { who, to, pace: _, timeout: _, on_timeout } => {
                each(NameKind::Character, who);
                each(NameKind::Point, to);
                on_timeout.asks(each);
            }
            Step::Ask(ask) => ask.asks(each),
            Step::Ready(ready) => ready.asks(each),
            Step::Win | Step::Timer { .. } | Step::Cancel(_) | Step::Wait(_) => {}
        }
    }
}

impl Asks for Ask {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Ask {
            question,
            speaker,
            text,
            is_voted: _,
            near: _,
            no_result,
            answers,
        } = self;
        each(NameKind::Question, question);
        speaker.asks(each);
        text.asks(each);
        each(NameKind::Answer, no_result);
        for offered in answers {
            each(NameKind::Answer, &mut offered.name);
            offered.answer.asks(each);
        }
    }
}

impl Asks for Deed {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Deed::Hint(text) => text.asks(each),
            Deed::Say {
                speaker,
                line,
                gesture,
                shares,
                low: _,
            } => {
                speaker.asks(each);
                line.asks(each);
                if let Some(gesture) = gesture {
                    gesture.asks(each);
                }
                for AtShare { percent: _, steps } in shares {
                    steps.asks(each);
                }
            }
            Deed::Gesture { who, gesture } => {
                each(NameKind::Character, who);
                gesture.asks(each);
            }
            Deed::Face { who, at } => {
                each(NameKind::Character, who);
                at.asks(each);
            }
            Deed::Act { who, act } => {
                each(NameKind::Character, who);
                each(NameKind::Act, act);
            }
            Deed::Pose { who, bearing } => {
                each(NameKind::Character, who);
                bearing.asks(each);
            }
            Deed::Pair(Pairing { partners, motion, thing, within: _ }) => {
                match partners {
                    Partners::Men(men) => men.iter_mut().for_each(|man| each(NameKind::Character, man)),
                    Partners::Player { man, player: _ } => each(NameKind::Character, man),
                }
                motion.iter_mut().for_each(|motion| each(NameKind::Pair, motion));
                thing.iter_mut().for_each(|thing| each(NameKind::Prop, thing));
            }
            Deed::Pastime { gathering, pastime, kept: _ } => {
                each(NameKind::Gathering, gathering);
                each(NameKind::Pastime, pastime);
            }
            Deed::PastimeFree(gathering) => each(NameKind::Gathering, gathering),
            Deed::Talk(talk) => each(NameKind::Talk, talk),
            Deed::Bring { who, at } => {
                who.asks(each);
                at.asks(each);
            }
            Deed::Teleport { who, at, black: _ } => {
                who.asks(each);
                at.iter_mut().for_each(|point| each(NameKind::Point, point));
            }
            Deed::Order { who, order } => {
                who.asks(each);
                order.asks(each);
            }
            Deed::Release(who) => who.asks(each),
            Deed::Go { who, to, pace: _ } => {
                each(NameKind::Character, who);
                each(NameKind::Point, to);
            }
            Deed::Door { door, word: _, who } => {
                each(NameKind::Door, door);
                if let Some(who) = who {
                    each(NameKind::Character, who);
                }
            }
            Deed::Dismiss(group) => each(NameKind::Group, group),
            Deed::Spring(ambush) => each(NameKind::Ambush, ambush),
            Deed::Alarm(site) => each(NameKind::Site, site),
            Deed::Sound { name: _, at } | Deed::SoundOff { name: _, at } | Deed::Blast { at, harm: _ } => {
                each(NameKind::Point, at);
            }
            Deed::EndFight | Deed::Music { .. } | Deed::MusicOff { .. } | Deed::NightVision(_) => {}
            Deed::Light { to, fade: _ } => each(NameKind::Light, to),
            Deed::Goggles { man, .. } | Deed::Wear { man, .. } => each(NameKind::Character, man),
            Deed::Wave {
                wave: _,
                group,
                from,
                after: _,
                entry_wait: _,
                wait_at_most: _,
                timing,
                order,
                count: _,
                per_player: _,
            } => {
                if let Timing::Pressure(pressure) = timing {
                    pressure.holds.asks(each);
                }
                each(NameKind::Group, group);
                all(NameKind::Point, from, each);
                order.asks(each);
            }
        }
    }
}

impl Asks for Gesturing {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Gesturing { gesture, at } = self;
        each(NameKind::Gesture, gesture);
        if let Some(at) = at {
            at.asks(each);
        }
    }
}

impl Asks for Order {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Order::Stay { at, pose } => {
                each(NameKind::Point, at);
                all(NameKind::Pose, pose, each);
            }
            Order::CallHelp { at, seconds: _ } => each(NameKind::Point, at),
            Order::Hold(area) | Order::Attack(area) => each(NameKind::Area, area),
            Order::AttackThem { target, area } => {
                target.asks(each);
                all(NameKind::Area, area, each);
            }
            Order::Man(site) => each(NameKind::Site, site),
            Order::Ambush(ambush) => each(NameKind::Ambush, ambush),
            Order::Hunt(thing) => each(NameKind::Thing, thing),
            Order::Wreck { target, seconds: _ } => each(NameKind::Target, target),
            Order::Follow { who, listens: _ } => who.asks(each),
            Order::Walk { route, led } => {
                each(NameKind::Route, route);
                if let Some(Led {
                    who,
                    wait_beyond: _,
                    how: _,
                    enemies: _,
                    listens: _,
                }) = led
                {
                    who.asks(each);
                }
            }
            Order::Carry { thing, to, trail } => {
                each(NameKind::Thing, thing);
                if let Some(to) = to {
                    each(NameKind::Point, to.point_mut());
                }
                if let Some(Trail { area, fallback }) = trail {
                    each(NameKind::Area, area);
                    each(NameKind::Route, fallback);
                }
            }
        }
    }
}
