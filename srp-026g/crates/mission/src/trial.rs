//! A run of a mission by test players in a match.

use serde::{Deserialize, Serialize};

use crate::condition::Condition;
use crate::names::{Asks, NameKind, all};
use crate::words::{Never, PlayerWord, TestResult};
use crate::{Metres, Name, Percent, Seconds, Whereabouts};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trial {
    pub humans: i64,
    /// The difficulty it is played at, one that the mission offers.
    pub level: Name,
    /// Of whatever the match draws that the test does not name, and of its men's chances.
    pub seed: u64,
    /// The options of variants that it names: a variant and its option.
    pub draws: Vec<(Name, Name)>,
    /// Things that lie at the named one of their places: a thing and the point.
    pub lies: Vec<(Name, Name)>,
    /// The stage it starts from; None: the first.
    pub from: Option<Name>,
    /// Done to the world at the start.
    pub acts: Vec<Act>,
    /// The posts that this run mans beside those that are always manned; none: its seed draws them.
    pub posts: Vec<Name>,
    /// The routes that this run walks where one of several is drawn; none: its seed draws them.
    pub routes: Vec<Name>,
    /// What the players do in each stage.
    pub stages: Vec<(Name, Vec<Hint>)>,
    pub expect: Vec<Expect>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Act {
    Kill(Name),
    /// Every player dies.
    KillHumans,
    /// His health is set to so much of a whole.
    Hurt {
        character: Name,
        to: Percent,
    },
    /// That player's game goes away for so long, and comes back.
    Disconnect {
        player: u8,
        away: Seconds,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Hint {
    /// Walk to this point, round that group.
    Walk {
        to: Name,
        avoid: Option<Name>,
    },
    /// Walk there unseen: crouched, waiting for the gaps in the watch, and where there is room no nearer than 3 m to a
    /// man. The run fails if anybody of a hostile side becomes more alert than he was as a sneak began.
    Sneak {
        to: Name,
    },
    Use(Whereabouts),
    /// Fight that group until none is left.
    Clear(Name),
    /// Fight that group until so many more of it are dead than when this began, or none is left.
    Thin {
        group: Name,
        kill: u8,
    },
    Answer(Pick),
    /// Take the job, in the open brief.
    Start,
    /// Go back to the questions, in the open brief.
    Back,
    /// Walk to him until the panel offers the word and say it; "follow" from afar too, with the call key. The run fails
    /// if he is dead or a foe by then.
    Tell {
        character: Name,
        word: PlayerWord,
    },
    /// Go to the stash and search it.
    Search(Name),
    /// Stay so near to him, until the stage is over, or the next hint is to skip a scene that runs.
    KeepNear {
        character: Name,
        within: Metres,
    },
    /// Stay inside the area and fight, until the stage is over or no foe has lived for a while.
    Defend(Name),
    /// Do nothing for so long.
    Idle(Seconds),
    /// The player of this number lets himself be shot down; the others have nothing to do in it.
    Fall {
        player: u8,
    },
    /// The others help the player of this number up; he lies until he stands.
    Help {
        player: u8,
    },
    /// Vote to skip the short scene that runs.
    Skip,
    /// Say "ready" where the squad is asked whether it is.
    Ready,
}

/// Something to pick in an open talk or question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pick {
    Topic(Name),
    Answer(Name),
}

/// What must come out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Expect {
    pub result: Option<TestResult>,
    pub within: Option<Seconds>,
    /// The players die so many times in all at the most; None: as often as they like.
    pub deaths: Option<i64>,
    /// The story reaches this stage.
    pub stage: Option<Name>,
    /// So many restarts were used in all.
    pub restarts_used: Option<i64>,
    /// What does not happen in the whole run.
    pub never: Option<Never>,
    /// It holds when the run ends.
    pub holds: Option<Condition>,
}

impl Asks for Trial {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Trial {
            humans: _,
            level,
            seed: _,
            draws,
            lies,
            from,
            acts,
            posts,
            routes,
            stages,
            expect,
        } = self;
        each(NameKind::Difficulty, level);
        for (variant, option) in draws {
            each(NameKind::Variant, variant);
            each(NameKind::Option, option);
        }
        for (thing, point) in lies {
            each(NameKind::Thing, thing);
            each(NameKind::Point, point);
        }
        all(NameKind::Stage, from, each);
        all(NameKind::Post, posts, each);
        all(NameKind::Route, routes, each);
        acts.asks(each);
        for (stage, hints) in stages {
            each(NameKind::Stage, stage);
            hints.asks(each);
        }
        expect.asks(each);
    }
}

impl Asks for Expect {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        all(NameKind::Stage, &mut self.stage, each);
        self.holds.asks(each);
    }
}

impl Asks for Act {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Act::Kill(name) | Act::Hurt { character: name, to: _ } => each(NameKind::Character, name),
            Act::KillHumans | Act::Disconnect { player: _, away: _ } => {}
        }
    }
}

impl Asks for Hint {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        match self {
            Hint::Walk { to, avoid } => {
                each(NameKind::Point, to);
                all(NameKind::Group, avoid, each);
            }
            Hint::Use(at) => at.asks(each),
            Hint::Clear(group) | Hint::Thin { group, kill: _ } => each(NameKind::Group, group),
            Hint::Answer(Pick::Topic(topic)) => each(NameKind::Topic, topic),
            Hint::Answer(Pick::Answer(answer)) => each(NameKind::Answer, answer),
            Hint::Sneak { to } => each(NameKind::Point, to),
            Hint::Tell { character, word: _ } => each(NameKind::Character, character),
            Hint::Search(stash) => each(NameKind::Thing, stash),
            Hint::KeepNear { character, within: _ } => each(NameKind::Character, character),
            Hint::Defend(area) => each(NameKind::Area, area),
            Hint::Start | Hint::Back | Hint::Idle(_) | Hint::Fall { player: _ } | Hint::Help { player: _ } | Hint::Skip | Hint::Ready => {}
        }
    }
}
