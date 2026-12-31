//! A man of a mission's group makes something of what he senses (`alert.rs`): this stage of a think turns it into what the machine
//! knows ([`Event`]), and hands on to his group what he calls out. Here is also what is kept of it from one think to the next, by each
//! man ([`BotState`]) and by his group ([`Watch`]).

mod bullets;
mod did;
mod fallen;
mod giving_ground;
mod home;
mod late_word;
mod order_back;
mod shouts;

pub(crate) use bullets::passes_close;
pub(crate) use giving_ground::{Haven, spot};
pub(crate) use home::Stays;
pub(crate) use order_back::{Radio, Terms};
use home::{AtHome, Walker};

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::mem;
use std::sync::Arc;
use std::time::Duration;

use camp_tactics::Spot;
use camp_tactics::home::{Out, OwnFight};
use camp_tactics::retreat::Order as Withdraws;
use mapdata::Vec3;
use mission::{Name, Who};
use mission::wielder::Wielder;
use mission::words::{Alarm, Alert, Bark};

use super::super::alert::{Around, Ease, Gestures, Hazard, Posing, Turns, Heeding, Warned};
use super::super::alert::{
    Awareness, Bearing, Call, Does, Errand, Event, Eyes, Gap, Goes, Ground, Group, GroupAlarm, GroupEvent, Guard, Gun, HELP_RUNS, Job, KeptGroup, Kind, LastKnown, LookPhase, Man,
    Mark, News, Noise, Numbers, Order, Quarry, Sign, SignKind, Signal, Task, Tell, Time, Trouble, Turn, Where, Withdrawal,
};
use super::super::features::{Feature, Life};
use super::super::geom::{view_dir, yaw_to};
use super::super::rng::Rng;
use super::super::know::{Percept, Source, Word, is_at};
use super::super::pitch::LOOK_OVER_M;
use super::super::plays::duty::{Duty, InAFight};
use super::super::plays::sentry::SitsOn;
use super::super::plays::look_into::{THERE_M, there_m};
use super::super::side_states::SideState;
use super::super::tuning::{AlertTuning, Metres};
use super::super::alert::Known;
#[cfg(test)]
use super::super::tuning::LevelTimes;
use super::super::view::{Blast, Blasts, Heard, MatchView, Place, PlaceView, SoundKind};
use super::super::Bot;
use super::Due;
pub use did::Did;
use fallen::Fallen;

/// The way by which a man goes to a friend's fight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rally {
    /// The point by which he goes round, until he has been there.
    pub(crate) via: Option<Vec3>,
    pub(crate) to: Vec3,
}

/// How near the point of a rally a man has come to it, metres.
const RALLY_M: f32 = 6.0;

/// A bot's part.
#[derive(Clone, Debug, Default)]
pub(crate) struct BotState {
    /// What a mission's author says of his kind.
    kind: Kind,
    goes_by: GoesBy,
    /// No gun is seen on him: he does not fire, whatever he is ordered.
    is_unarmed: bool,
    /// What he has said of hazards.
    warned: Warned,
    /// What his duty has him do in a fight ([`BotState::takes_up`]).
    in_a_fight: InAFight,
    /// What he has had news of. None: he has not thought in this life yet, and what was before it is no news to him.
    knows: Option<CaughtUp>,
    /// How many of the match's silenced shots he has made something of.
    bullets: Heard,
    /// And how many of the hits on the mission's things.
    thing_strikes: Heard,
    /// What he does that the players are told of.
    record: did::Record,
    /// What he says while he fights.
    shouts: shouts::Shouts,
    /// His use of the artefact that he carries.
    pub(super) wielder: Wielder,
    /// What mates have still to tell him who said it beyond his shout.
    late_word: late_word::LateWord,
    /// The player with whom he talks.
    pub(crate) talks_with: Option<Place>,
    /// Where the story has turned him.
    pub(crate) turns: Turns,
    /// What he notices and glances at, as his kind says.
    pub(crate) heeding: Heeding,
    /// A man of another side who is no foe of his and whom he sees, at his last think: he turns to him.
    pub(crate) stranger: Option<Place>,
    /// The last stranger whom he has told to keep away.
    told_off: Option<Place>,
    pub(crate) gestures: Gestures,
    /// Set by each poll for a man whose post has a pose.
    pub(crate) posing: Posing,
    /// The story has him keep his gun at the ready: he is not shown calm.
    pub(crate) keeps_gun_ready: bool,
    /// A short scene holds him: nothing worries him while it lasts, and only the story has his gun at the ready.
    pub(crate) in_scene: bool,
    /// Until this time of the match's clock the story has him where he is: he is being set down there, or a motion of
    /// two has him. He neither walks nor turns.
    pub(crate) stands_fast_until: u32,
    /// When to send a zero-net two-tick wake turn while standing fast so clients apply a teleported yaw.
    pub(crate) wake_yaw: Option<(u32, u8)>,
    /// The seat on which he sits.
    pub(crate) sits: Option<SitsOn>,
    /// Until then he gets up from his seat.
    pub(crate) rises_until: Option<Time>,
    /// The home that he stays on, as his group has it at his last think.
    home: Option<AtHome>,
    /// The last hit that he has made something of, by its time.
    felt: Option<u32>,
    /// What his group sends him to look into, until his next think.
    sent: Option<SentOut>,
    /// The mates sent to look into what he has turned to, each with where he stood, until his next think.
    mates_sent: Vec<(Place, Vec3)>,
    /// Where he stood at his last think. There his mates have him, whatever has become of him since.
    stood: Option<Vec3>,
    /// From where it counts how far he leaves his post: the post that he was at last, or where he was on his way to it or on his round.
    /// None: he has not been on duty in this life yet.
    post: Option<Vec3>,
    /// While he believes in an enemy: his group has him go there. None: he stays at his post and faces the place.
    out: Option<Goes>,
    /// He is the one who runs to the bell.
    bell: Option<Run>,
    /// He is the one who runs to the radio for help.
    help: Option<Run>,
    /// The bell that he has struck, until the match takes it.
    struck: Option<Strike>,
    /// What he is to wreck.
    job: Option<Job>,
    /// Where the thing is at which it is his turn.
    wrecks: Option<Vec3>,
    /// The radio at which he is to speak.
    radio: Option<Vec3>,
    /// He is the one who tells of his camp's order back over the radio, with how long that takes.
    report: Option<(Run, Duration)>,
    /// A noise from outside the ground that his group keeps to: at his post he faces it until then.
    heeds: Option<(Vec3, Time)>,
    /// He is out after a silent group, until he is back within a shout of his post.
    road: Option<Road>,
    /// What he does by the plan of his group.
    does: Option<Does>,
    /// What the story has him do in a fight. It stands above the plan.
    told: Option<Does>,
    /// What he does while his group gives ground: it stands above the plan and the story's order.
    withdraws: Option<Withdrawal>,
    /// Where he is sent to a friend's fight: it stands above the plan, below the story's order.
    rally: Option<Rally>,
    rallies_to: Option<Does>,
    /// He has been on the ground that he was to attack.
    arrived: bool,
    /// Whom he goes at, and the last that he knows of where one of them was.
    mark: Option<(Who, LastKnown)>,
    /// That is somewhere else than he was going: he sets out anew, unless he fights.
    turns_to_it: bool,
    /// The story has sent him somewhere: his group does not reckon with him for its plan.
    has_an_order: bool,
}

/// The way of a man who is out after a silent group. Until it ends all that he says goes by radio: he is out of every shout's reach.
#[derive(Clone, Debug, PartialEq)]
struct Road {
    /// Where he has still to look, the next place first.
    places: VecDeque<Vec3>,
    until: Time,
    /// The post that he left for it. He may be given another one before he is back.
    from: Vec3,
    /// From there to the farthest of them.
    reach_m: f32,
}

impl Road {
    /// A sign for the next place. None: he has been everywhere, or his time is over.
    fn next(&self, now: Time) -> Option<Event> {
        let at = *self.places.front().filter(|_| now < self.until)?;
        let sign = Sign { kind: SignKind::NoAnswer, at: Where::At(at), time: now };
        Some(Event::SentByRadio { sign, until: self.until })
    }

    /// How he says this from there. Those at his camp wait for him also where a noise draws him, and none of them leaves a sign of his own
    /// to him.
    fn says(call: Call, now: Time, numbers: &Numbers) -> Call {
        match call {
            Call::Look(sign) => Call::Goes { to: sign.at, until: now.after(numbers.walk) },
            Call::Goes { .. } | Call::Nothing(_) | Call::BreaksOff | Call::Trouble(_) => call,
        }
    }
}

/// The enemy or the trouble that a man goes after. None: he goes after none.
fn trouble_of(awareness: &Awareness) -> Option<Where> {
    match awareness {
        Awareness::Fighting { enemy: trouble, .. } | Awareness::Searching { round: trouble, .. } => Some(*trouble),
        Awareness::AtPost { .. } | Awareness::Suspicious { .. } | Awareness::Looking { .. } => None,
    }
}

/// A bell is struck: where it hangs, and when, on the match's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    pub at: Vec3,
    pub ms: u32,
}

/// A man's run to a thing that he is to work ([`Signal`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    at: Vec3,
    /// Since when he has been there.
    there_since: Option<Time>,
}

impl Run {
    fn to(at: Vec3) -> Self {
        Self { at, there_since: None }
    }

    /// Whether he has been at it for as long as that takes. `runs_there`: it is what he does now.
    fn is_through(&mut self, runs_there: bool, me: &PlaceView, takes: Duration, now: Time) -> bool {
        if !(runs_there && is_at(me.feet, self.at, THERE_M)) {
            self.there_since = None;
            return false;
        }
        self.there_since.get_or_insert(now).after(takes) <= now
    }
}

/// The call for help that the plan of a group asks for.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Help {
    pub(crate) signal: Signal,
    /// How long a man is on the radio.
    takes: Duration,
    /// Since a man who ran for it was lost, nobody runs before then.
    pub(crate) again_at: Option<Time>,
}

/// What tells a bot when to use his gun.
#[derive(Clone, Debug, Default)]
enum GoesBy {
    /// Nothing: he aims and fires whenever he can.
    #[default]
    Himself,
    /// What he makes of what he senses, and what his group calls out.
    Alarm(Man),
    /// The players' fight.
    Players(Company),
    /// Nothing that is a fight or a search: he keeps to his place or his order.
    Aside,
}

/// What a man who goes with the players knows of their fight.
#[derive(Clone, Debug)]
struct Company {
    /// What he does with his gun, if he is of a kind that holds its fire until they fight.
    gun: Gun,
    /// Where their enemies are who search or fight.
    hunters: Vec<Vec3>,
    /// What is known of the stops to which he wants to lead them past the others.
    gaps: Vec<(Vec3, Gap)>,
    /// Whether he walks calmly.
    ease: Ease,
    /// How far he has yet to go in this tick, metres; none while he does not go calmly anywhere.
    to_go_m: Option<f32>,
}

/// A word to a man to go and look, and when his group no longer waits for him to set out.
#[derive(Clone, Copy, Debug)]
struct SentOut {
    sign: Sign,
    lapses: Time,
    /// Whose doing the sign is, as [`Did::caused_by`].
    caused_by: Option<Place>,
}

/// Longer than a man takes from one think to the next (`ThinkTuning::think_ms`).
const SETS_OUT_WITHIN: Duration = Duration::from_secs(1);

/// A man as his mates have him.
pub(crate) struct Mate {
    pub(crate) man: Place,
    pub(crate) stands: Vec3,
    pub(crate) post: Vec3,
    pub(crate) kind: Kind,
    pub(crate) awareness: Awareness,
    /// He goes to the trouble that he believes in.
    pub(crate) is_out: bool,
    /// He has just been told to go and look.
    pub(crate) is_sent: bool,
    /// What he is to wreck.
    pub(crate) job: Option<Job>,
    /// What he does by the plan of his group.
    pub(crate) does: Option<Does>,
    /// The ground that he holds or goes to by what he does.
    ground: Option<Arc<Ground>>,
    /// The ground that nothing takes him off.
    home: Option<Arc<Ground>>,
    /// The story has sent him somewhere.
    pub(crate) has_an_order: bool,
}

impl Mate {
    fn ground(&self) -> Option<&Ground> {
        self.ground.as_deref()
    }

    /// Whether he goes to look at a thing.
    pub(crate) fn goes_as_far_as(&self, to: Where) -> bool {
        let goes = self.ground().map_or_else(|| self.kind.goes_as_far_as(to, self.post), |ground| self.kind.may_leave() && has(ground, to));
        goes && self.home.as_ref().is_none_or(|home| has(home, to))
    }

    /// Whether he comes to a trouble there; none: wherever it is. Whoever may go only a part of the way goes that far.
    pub(crate) fn comes(&self, to: Option<Where>) -> bool {
        let is_on = |ground: &Ground| to.is_none_or(|to| has(ground, to));
        self.kind.may_leave() && self.ground().is_none_or(is_on) && self.home.as_deref().is_none_or(is_on)
    }
}

/// Whether a thing is on the ground. Of one of which he knows only the way it came from nobody can say so.
fn has(ground: &Ground, thing: Where) -> bool {
    matches!(thing, Where::At(place) if ground.has(place))
}

/// What a checkpoint keeps of a group's watch.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KeptWatch {
    group: KeptGroup,
    bell: Option<Signal>,
    order: Option<order_back::CampOrder>,
    ordered: Option<order_back::Ordered>,
}

/// So long a man faces a noise that he does not walk out for.
const HEEDS: Duration = Duration::from_secs(6);

/// A group's part.
#[derive(Clone, Debug)]
pub(crate) struct Watch {
    group: Group,
    numbers: Numbers,
    /// All that its men have called out in the match and all that they have heard from men of allied sides, in order.
    calls: Vec<Said>,
    /// So many of the calls have been passed on to allied sides.
    passed_on: usize,
    /// Its men who died, in order.
    fallen: Vec<Fallen>,
    /// The last sign that a man of it has turned to, until it is settled who goes.
    faced: Option<Faced>,
    /// The bell of its site.
    bell: Option<Signal>,
    /// Its plan has a man call for help.
    help: Option<Help>,
    /// Where it gives ground to, and what it has been through. None: it never gives any.
    camp: Option<giving_ground::Camp>,
    /// The order back of its camp, if its author gave it one.
    order: Option<order_back::CampOrder>,
    /// It has been ordered back.
    ordered: Option<order_back::Ordered>,
    /// Where its men have shouted, until the match takes it.
    shouted: Vec<Vec3>,
    /// The ground that it does not walk out of for a noise.
    keeps_in: Option<Arc<Ground>>,
    /// The home that its men stay on.
    home: Option<Arc<Stays>>,
    /// Whether it has a fight of its own.
    own_fight: OwnFight,
    /// The man who has just called for help, until the match takes it.
    called: Option<Place>,
    /// Another group did not answer, until it is settled who goes to look.
    unanswered: Option<Unanswered>,
    /// A man of it was waited for and did not come, until it is settled who goes to look.
    awaited: Option<Awaited>,
    /// Those of its men who were missed and have been found again, until they are missed once more.
    found: BTreeSet<Place>,
    /// Whose turn it is at each thing that its men are to wreck.
    turns: BTreeMap<Name, Turn>,
    /// The things at which a man of it has done his work, until the match takes them: each lost a life.
    wrecked: Vec<Name>,
    /// What its men do now by its plan, the first task first.
    tasks: Vec<Task>,
    /// What the plan has the group do with its ground, if anything.
    course: Option<Course>,
    /// Environmental changes (`S-28`) already spotted and acknowledged by a guard in this group.
    seen_changes: BTreeSet<u32>,
    /// What a man of it has yet to say of a change of that.
    to_say: Option<Bark>,
    /// The match's stream for its men's own times.
    draws: Rng,
}

/// What a group does with its ground by its plan.
#[derive(Clone, Debug, PartialEq)]
enum Course {
    Holds(Arc<Ground>),
    Attacks(Arc<Ground>),
    GoesAt(Who),
}

impl Course {
    /// Of tasks as they are filled: an attack is told of before what the others hold meanwhile.
    fn of(tasks: &[Task]) -> Option<Self> {
        let attacks = tasks.iter().find_map(|task| match &task.does {
            Does::Attacks(ground) => Some(Self::Attacks(ground.clone())),
            Does::GoesAt(quarry) => Some(Self::GoesAt(quarry.of.clone())),
            Does::Keeps | Does::Holds(_) | Does::Calls { .. } => None,
        });
        attacks.or_else(|| {
            tasks.iter().find_map(|task| match &task.does {
                Does::Holds(ground) => Some(Self::Holds(ground.clone())),
                Does::Keeps | Does::Attacks(_) | Does::GoesAt(_) | Does::Calls { .. } => None,
            })
        })
    }

    /// What is said as a group that did `was` does this. Who gives up what it did for another ground to hold falls back.
    fn told_after(&self, was: Option<&Self>) -> Bark {
        match self {
            Self::Attacks(_) | Self::GoesAt(_) => Bark::Pushes,
            Self::Holds(_) if was.is_some() => Bark::FallsBack,
            Self::Holds(_) => Bark::DigsIn,
        }
    }
}

/// The man at the radio has asked in vain for a group.
#[derive(Clone, Debug)]
pub(crate) struct Unanswered {
    pub(crate) by: Place,
    /// Where to look for it, one place after the other.
    pub(crate) places: Vec<Vec3>,
}

/// A man of the group has waited in vain for a mate.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Awaited {
    /// Who did not come.
    pub(crate) mate: Place,
    /// The one who waited.
    pub(crate) by: Place,
    /// Where to look for the mate.
    pub(crate) at: Vec3,
    /// So many go.
    pub(crate) send: usize,
}

/// A man has turned to a sign.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Faced {
    pub(crate) by: Place,
    pub(crate) stands: Vec3,
    pub(crate) sign: Sign,
    /// Whose doing it is, as [`Did::caused_by`].
    pub(crate) caused_by: Option<Place>,
}

/// How much of a group's match a man has had news of: so many of its calls and of its dead, its bell, and of what has gone off.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CaughtUp {
    calls: usize,
    fallen: usize,
    bell: bool,
    blasts: Heard,
}

/// A call, and where the man stood who made it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Said {
    by: Place,
    from: Vec3,
    call: Call,
    by_radio: bool,
    /// A man of an allied side said it, and it is not passed on again.
    of_ally: bool,
    /// Whose doing it is, as [`Did::caused_by`].
    caused_by: Option<Place>,
}

impl Feature for BotState {
    fn new_life(&mut self, _life: &Life) {
        self.begins_anew();
    }
}

impl BotState {
    /// He goes back to his post, and learns there what his group knows. What it said before is said. So in a new life, and
    /// as a restart from a checkpoint begins the groups anew.
    pub(crate) fn begins_anew(&mut self) {
        let Self {
            kind: _,
            goes_by,
            is_unarmed: _,
            warned: _,
            knows,
            bullets: _,
            thing_strikes: _,
            record: _,
            shouts,
            wielder,
            late_word,
            talks_with,
            turns,
            heeding,
            stranger,
            told_off,
            gestures,
            posing,
            // The match says it anew.
            keeps_gun_ready: _,
            in_scene: _,
            stands_fast_until: _,
            wake_yaw,
            sits,
            rises_until,
            // The group says it at each think.
            home: _,
            felt: _,
            sent,
            mates_sent,
            stood: _,
            post,
            out,
            bell,
            help,
            struck: _,
            job,
            wrecks,
            radio,
            report,
            heeds,
            road,
            does,
            withdraws,
            rally,
            rallies_to,
            arrived,
            mark,
            turns_to_it,
            // Whoever gave these takes them.
            in_a_fight: _,
            told: _,
            has_an_order: _,
        } = self;
        if let GoesBy::Alarm(man) = goes_by {
            *man = Man::at_post(Guard::Calm);
        }
        *gestures = Gestures::default();
        *shouts = shouts::Shouts::default();
        *wielder = Wielder::default();
        late_word.clear();
        *turns = Turns::default();
        *heeding = Heeding::default();
        *posing = Posing::No;
        (*sits, *rises_until) = (None, None);
        (*knows, *sent, *post, *out, *bell, *help, *radio, *road, *does, *talks_with) = (None, None, None, None, None, None, None, None, None, None);
        (*job, *wrecks, *withdraws) = (None, None, None);
        (*report, *heeds) = (None, None);
        (*rally, *rallies_to) = (None, None);
        (*arrived, *mark, *turns_to_it) = (false, None, false);
        (*stranger, *told_off) = (None, None);
        *wake_yaw = None;
        mates_sent.clear();
    }
}

impl BotState {
    /// Where he looks while he stands: at what he glances at, or else where the story has turned him, or else at who talks to him, and with nobody to
    /// talk to, at a stranger whom he sees.
    ///
    /// Given as a play's look takes it ([`super::super::plays::Look::At`]): the view goes [`LOOK_OVER_M`] above it.
    pub(crate) fn looks_at(&self, view: &MatchView) -> Option<Vec3> {
        let talker = || self.talks_with.or(self.stranger).and_then(|place| view.place(place)).map(PlaceView::eye);
        // A look back at the last of the players comes after everything else that has him turned.
        let notices = self.heeding.look().filter(|_| !self.heeding.looks_back() && !self.in_scene);
        // what he is turned to, and who talks to him, are what the view goes to itself
        let turned = || self.turns.look().or_else(talker).map(|seen| seen - Vec3::new(0.0, LOOK_OVER_M, 0.0));
        notices.or_else(turned).or_else(|| self.heeding.look().filter(|_| !self.in_scene))
    }

    /// He is a man of a group from now on, calm.
    pub(crate) fn stands_guard(&mut self) {
        self.goes_by = GoesBy::Alarm(Man::at_post(Guard::Calm));
    }

    /// Whether a gun is seen on him from now on.
    pub(crate) fn sees_gun(&mut self, seen: bool) {
        self.is_unarmed = !seen;
    }

    pub(crate) fn is_unarmed(&self) -> bool {
        self.is_unarmed
    }

    /// Somebody is by this hazard now, or by none. Whether he says so.
    pub(in crate::v026g::bots) fn comes_by_hazard(&mut self, hazard: Option<Hazard>, now: u32) -> bool {
        self.warned.comes_by(hazard, now)
    }

    /// He takes no part in the alarm of the group that he is of.
    pub(crate) fn stands_aside(&mut self) {
        self.goes_by = GoesBy::Aside;
    }

    /// He is a friend of the players from now on, who do not fight.
    pub(crate) fn goes_with_the_players(&mut self, ease: Ease) {
        self.goes_by = GoesBy::Players(Company { gun: Gun::Down, hunters: Vec::new(), gaps: Vec::new(), ease, to_go_m: None });
    }

    /// What a man who goes with the players has around him now.
    pub(crate) fn takes_stock(&mut self, now: Time, around: Around, settles: Duration) {
        if let GoesBy::Players(company) = &mut self.goes_by {
            company.ease.step(now, around, settles);
        }
    }

    /// The way that lies before him in this tick. Only a man who goes with the players has a reason to mind it: a
    /// group on its round never hurries.
    pub(crate) fn has_to_go(&mut self, metres: Option<f32>) {
        if let GoesBy::Players(company) = &mut self.goes_by {
            company.to_go_m = metres;
        }
    }

    pub(crate) fn to_go_m(&self) -> Option<f32> {
        match &self.goes_by {
            GoesBy::Players(company) => company.to_go_m,
            _ => None,
        }
    }

    /// Whether he is a man who goes with the players and a trouble of a moment ago is still on his mind.
    pub(crate) fn minds_a_trouble(&self, now: Time) -> bool {
        matches!(&self.goes_by, GoesBy::Players(company) if company.ease.minds_a_trouble(now))
    }

    /// Whether he is a man who goes with the players and is at ease.
    pub(crate) fn is_at_ease(&self) -> bool {
        matches!(&self.goes_by, GoesBy::Players(company) if company.ease.is_at_ease())
    }

    /// Whether he is a man of a group who has nothing on: no trouble, no errand, nothing to say or to run to.
    pub(crate) fn has_nothing_on(&self) -> bool {
        let is_on_an_errand = self.sent.is_some() || self.out.is_some() || self.road.is_some() || self.job.is_some();
        let is_running = self.bell.is_some() || self.help.is_some() || self.radio.is_some() || self.wrecks.is_some() || self.report.is_some();
        self.man().is_some_and(Man::has_nothing_on) && self.mates_sent.is_empty() && !is_on_an_errand && !is_running
    }

    /// He is again the man that he was when he left the match.
    pub(crate) fn is_again(&mut self, mut man: Man) {
        man.forgets_whom_he_has_lost();
        self.goes_by = GoesBy::Alarm(man);
    }

    /// The mate whom he knows by this place is gone from the match: the next one there is another man.
    pub(crate) fn knows_no_more_of(&mut self, mate: Place) {
        if let GoesBy::Alarm(man) = &mut self.goes_by {
            man.knows_no_more_of(mate);
        }
    }

    pub(crate) fn is_with_the_players(&self) -> bool {
        matches!(self.goes_by, GoesBy::Players(_))
    }

    /// He goes with the players and fires only in their fight.
    pub(crate) fn fires_with_the_players(&self) -> bool {
        self.is_with_the_players() && self.kind.fires_with_players
    }

    /// The players fight, or do not, for a man who goes with them.
    pub(crate) fn players_fight(&mut self, fight: bool) {
        if let GoesBy::Players(company) = &mut self.goes_by {
            company.gun = if fight { Gun::Free } else { Gun::Down };
        }
    }

    /// The enemies who search or fight are at these places, for a man who goes with the players.
    pub(crate) fn hunters_are_at(&mut self, places: &[Vec3]) {
        if let GoesBy::Players(company) = &mut self.goes_by {
            company.hunters = places.to_vec();
        }
    }

    /// Where the enemies are who search or fight, as a man knows it who goes with the players.
    pub(crate) fn hunters(&self) -> &[Vec3] {
        match &self.goes_by {
            GoesBy::Players(company) => &company.hunters,
            GoesBy::Himself | GoesBy::Alarm(_) | GoesBy::Aside => &[],
        }
    }

    /// This is known now of the stops to which he wants to lead the players.
    pub(crate) fn knows_the_gaps(&mut self, gaps: Vec<(Vec3, Gap)>) {
        if let GoesBy::Players(company) = &mut self.goes_by {
            company.gaps = gaps;
        }
    }

    pub(crate) fn gaps(&self) -> &[(Vec3, Gap)] {
        match &self.goes_by {
            GoesBy::Players(company) => &company.gaps,
            GoesBy::Himself | GoesBy::Alarm(_) | GoesBy::Aside => &[],
        }
    }

    /// He says this kind of thing now, for the players near him, or for those within so many metres of him alone.
    pub(crate) fn says(&mut self, by: Place, what: Bark, within_m: Option<f32>) {
        self.record.says(by, what, within_m);
    }

    /// None for a bot that goes by no alarm.
    pub(crate) fn man(&self) -> Option<&Man> {
        match &self.goes_by {
            GoesBy::Alarm(man) => Some(man),
            GoesBy::Himself | GoesBy::Players(_) | GoesBy::Aside => None,
        }
    }

    pub(crate) fn kind(&self) -> Kind {
        self.kind
    }

    /// Of the `calls` newly made, those that reach him, and what he hears late of a mate who is back ([`late_word`]).
    /// `carries`: from a place to him.
    fn hears(&mut self, calls: impl Iterator<Item = Said>, carries: impl Fn(Vec3) -> bool, view: &MatchView, view_place: Place) -> Vec<Said> {
        let man = match &self.goes_by {
            GoesBy::Alarm(man) => Some(man),
            GoesBy::Himself | GoesBy::Players(_) | GoesBy::Aside => None,
        };
        let waits_for = |mate| man.is_some_and(|man| man.waits_for_mate(mate));
        let stands = |mate| view.place(mate).filter(|mate| mate.alive).map(|mate| mate.feet);
        let me = view_place;
        let is_of_me = |said: &Said| matches!(said.call, Call::Trouble(Trouble { news: News::Missed(mate), .. }) if mate == me);
        // Who hears that he himself is missed is there, and not alarmed by it.
        let mut heard = self.late_word.hears(calls, carries, waits_for, stands);
        heard.retain(|said| !is_of_me(said));
        heard
    }

    /// The mate for whom he is out or searches is there again: a shout from him reaches this man, or another of the group has
    /// found him so.
    fn finds_again(&mut self, watch: &mut Watch, carries: impl Fn(Vec3) -> bool, view: &MatchView, now: Time) -> Option<Event> {
        let mate = self.man()?.seeks()?;
        let stands = view.place(mate).filter(|mate| mate.alive)?.feet;
        if !carries(stands) && !watch.has_found_again(mate) {
            return None;
        }
        watch.finds_again(mate, now);
        Some(Event::Back(mate))
    }

    /// He is sent after this mate, who did not come.
    pub(crate) fn goes_to_seek(&mut self, mate: Place) {
        if let GoesBy::Alarm(man) = &mut self.goes_by {
            man.goes_to_seek(mate);
        }
    }

    /// Whether his kind has him get down when a bullet strikes by him, although he can answer.
    pub(crate) fn ducks(&self) -> bool {
        self.kind.heeds.ducks
    }

    /// Whether his kind has him never leave his post.
    pub(crate) fn keeps_to_post(&self) -> bool {
        // Who gives ground goes where that takes him: no fight from afar draws his legs elsewhere.
        !self.kind.may_leave() || self.is_withdrawing()
    }

    pub(crate) fn is_of(&mut self, kind: Kind) {
        self.kind = kind;
    }

    /// Whether he has night vision from now on.
    pub(crate) fn sees_in_dark(&mut self, sees: bool) {
        self.kind.night_vision = sees;
    }

    /// He has this duty from now on, or none.
    pub(crate) fn takes_up(&mut self, duty: Option<&Duty>) {
        self.in_a_fight = duty.map_or(InAFight::Joins, Duty::in_a_fight);
    }

    /// What he does with his gun now.
    pub(crate) fn gun(&self) -> Gun {
        if self.is_unarmed {
            return Gun::Down;
        }
        match &self.goes_by {
            _ if self.in_a_fight == InAFight::KeepsOut => Gun::Down,
            GoesBy::Alarm(man) => man.awareness().gun(),
            GoesBy::Players(company) if self.kind.fires_with_players => company.gun,
            GoesBy::Himself | GoesBy::Players(_) | GoesBy::Aside => Gun::Free,
        }
    }

    /// The stranger whom he sees now, if any, and how far away he is. It is no memory of an enemy and never a target. When a
    /// stranger comes close he is told once to keep away.
    pub(crate) fn notices(&mut self, by: Place, stranger: Option<(Place, f32)>) {
        self.stranger = stranger.map(|(him, _)| him);
        if let Some((him, away_m)) = stranger
            && away_m <= KEEP_AWAY_M
            && self.told_off != Some(him)
        {
            self.told_off = Some(him);
            self.says(by, Bark::Stranger, None);
        }
    }

    /// How worried he is. None for a bot that goes by no alarm.
    pub(crate) fn level(&self) -> Option<Alert> {
        self.man().map(Man::level)
    }

    /// Whether he fights an enemy whom he knows of. A bot that goes by no alarm always does.
    pub(crate) fn fights(&self) -> bool {
        !self.is_unarmed && self.man().is_none_or(|man| matches!(man.awareness(), Awareness::Fighting { .. }))
    }

    /// Whether his mates know what he knows. In a side of today every bot's do.
    pub(crate) fn has_told(&self) -> bool {
        self.gun() == Gun::Free
    }

    /// His group sends him to look into what a mate has turned to.
    pub(crate) fn send(&mut self, sign: Sign, caused_by: Option<Place>, now: Time) {
        self.sent = Some(SentOut { sign, lapses: now.after(SETS_OUT_WITHIN), caused_by });
    }

    /// His group sends this mate, who stands there, to look into what he has turned to.
    pub(crate) fn mate_is_sent(&mut self, mate: Place, stands: Vec3) {
        self.mates_sent.push((mate, stands));
    }

    /// His group has him go to the trouble he believes in. None: it has not.
    pub(crate) fn goes_out(&mut self, goes: Option<Goes>) {
        self.out = goes;
    }

    /// His group has him do this by its plan. None: nothing.
    pub(crate) fn has_task(&mut self, does: Option<Does>) {
        self.has_been_nowhere_if_new(|state| state.does = does);
    }

    /// The story has him do this in a fight. None: nothing of its own.
    pub(crate) fn is_told_to(&mut self, told: Option<Does>) {
        self.has_been_nowhere_if_new(|state| state.told = told);
    }

    fn has_been_nowhere_if_new(&mut self, change: impl FnOnce(&mut Self)) {
        let was = (self.task().map(mem::discriminant), self.task_ground().cloned());
        change(self);
        match self.quarry().map(|quarry| (quarry.of.clone(), quarry.told.clone())) {
            Some((of, Some(told))) => self.hears_of(&of, &told),
            Some((_, None)) => {}
            // What he knew of them goes with the order.
            None => self.mark = None,
        }
        self.arrived &= (self.task().map(mem::discriminant), self.task_ground().cloned()) == was;
    }

    /// What he does in a fight: what the story tells him, else where a friend's fight calls him, else what the plan of his
    /// group has him do.
    fn task(&self) -> Option<&Does> {
        self.told.as_ref().or(self.rallies_to.as_ref()).or(self.does.as_ref())
    }

    /// Whether nothing keeps him from going to a friend's fight.
    pub(crate) fn can_come(&self) -> bool {
        let has_errand = self.radio.is_some() || self.road.is_some() || self.help.is_some() || self.bell.is_some() || self.report.is_some();
        self.kind.may_leave() && !has_errand && self.told.is_none()
    }

    /// He is sent this way to a friend's fight from now on; none: not any more.
    pub(crate) fn rallies(&mut self, rally: Option<Rally>) {
        if self.rally == rally {
            return;
        }
        self.rally = rally;
        self.goes_to(rally.map(|rally| rally.via.unwrap_or(rally.to)));
    }

    fn goes_to(&mut self, at: Option<Vec3>) {
        let does = at.map(|at| Does::Attacks(Arc::new(Ground::round(at, RALLY_M))));
        self.has_been_nowhere_if_new(|state| state.rallies_to = does);
    }

    /// Whom he goes at.
    pub(crate) fn quarry(&self) -> Option<&Quarry> {
        match self.task()? {
            Does::GoesAt(quarry) => Some(quarry),
            Does::Keeps | Does::Holds(_) | Does::Attacks(_) | Does::Calls { .. } => None,
        }
    }

    /// One of those whom `of` names was there then. Only a newer word than he has changes where he goes.
    pub(crate) fn hears_of(&mut self, of: &Who, news: &LastKnown) {
        match &mut self.mark {
            Some((whom, word)) if whom == of => {
                if news.ms <= word.ms {
                    return;
                }
                if word.ground.has(news.ground.middle()) {
                    word.ms = news.ms;
                    return;
                }
                *word = news.clone();
            }
            Some(_) | None => self.mark = Some((of.clone(), news.clone())),
        }
        (self.arrived, self.turns_to_it) = (false, true);
    }

    /// The ground that he holds or goes to by what he does.
    fn task_ground(&self) -> Option<&Arc<Ground>> {
        if let Some(haven) = self.haven() {
            return Some(haven);
        }
        let does = self.task()?;
        let marked = self.quarry().and_then(|quarry| self.mark.as_ref().filter(|(whom, _)| *whom == quarry.of));
        let ground = marked.map(|(_, word)| &word.ground).or_else(|| does.ground());
        // Whoever stays home takes no task to a ground elsewhere.
        ground.filter(|ground| self.home.as_ref().is_none_or(|home| home.has(ground.middle(), if home.is_fighting { Out::Sortie } else { Out::Stays })))
    }

    /// He is of another group from now on: what the one he leaves had him do is done with.
    pub(crate) fn leaves_his_group(&mut self) {
        self.knows = None;
        self.withdraws = None;
        self.sent = None;
        self.mates_sent.clear();
        self.post = None;
        self.out = None;
        self.bell = None;
        self.help = None;
        self.radio = None;
        self.report = None;
        self.heeds = None;
        self.rally = None;
        self.rallies_to = None;
        self.late_word.clear();
    }

    /// The ground to which he is falling back.
    fn haven(&self) -> Option<&Arc<Ground>> {
        let withdrawal = self.withdraws.as_ref()?;
        matches!(withdrawal.order, Withdraws::FallBack { .. }).then_some(&withdrawal.haven)
    }

    /// What he has been told to do while his group gives ground, when that is to fall back.
    pub(crate) fn withdrawal(&self) -> Option<&Withdrawal> {
        self.withdraws.as_ref().filter(|_| self.is_withdrawing())
    }

    /// Whether he is on his way to safety or in it.
    pub(crate) fn is_withdrawing(&self) -> bool {
        self.haven().is_some()
    }

    /// The ground that he attacks and has not been on.
    fn attacks(&self) -> Option<&Ground> {
        if self.haven().is_some() {
            return None;
        }
        match self.task()? {
            Does::Attacks(_) | Does::GoesAt(_) if !self.arrived => self.task_ground().map(Arc::as_ref),
            Does::Attacks(_) | Does::GoesAt(_) | Does::Holds(_) | Does::Keeps | Does::Calls { .. } => None,
        }
    }

    /// [`Bots::has_an_order`](super::super::Bots::has_an_order).
    pub(crate) fn has_an_order(&mut self, has: bool) {
        self.has_an_order = has;
    }

    /// The ground that he holds; none while he is on his way to the one that he attacks. With nothing else to hold, the one
    /// that he stays home on.
    pub(crate) fn ground(&self) -> Option<&Ground> {
        // On the way to an attack he holds no ground, and whoever stays home goes no farther than a sortie does.
        if self.attacks().is_some() {
            return self.home.as_ref().map(|home| home.ground(Out::Sortie));
        }
        let out = if self.seeks_a_mate() { Out::Sortie } else { Out::Stays };
        self.task_ground().map(Arc::as_ref).or_else(|| self.home.as_ref().map(|home| home.ground(out)))
    }

    /// Where the place of a missing mate is beyond as far as he goes, he finds where on his way to it he stops.
    fn finds_where_to_stop(&mut self, walker: Walker<'_>) {
        if !self.seeks_a_mate() {
            return;
        }
        let looked_for = self.wanted_errand().and_then(Errand::looked_for_at);
        if let (Some(home), Some(to)) = (self.home.as_mut(), looked_for) {
            home.finds_the_stop(walker, to);
        }
    }

    /// Whether he is out for a mate who did not come.
    fn seeks_a_mate(&self) -> bool {
        self.man().is_some_and(|man| man.seeks().is_some())
    }

    /// He stands at `feet`.
    pub(crate) fn stands_at(&mut self, feet: Vec3) {
        self.arrived |= self.attacks().is_some_and(|ground| ground.has(feet));
        // He is round the side: now in from there.
        if let Some(rally) = self.rally.filter(|rally| self.arrived && rally.via.is_some()) {
            self.rally = Some(Rally { via: None, ..rally });
            self.goes_to(Some(rally.to));
        }
    }

    /// Where a man sets out to who is to attack a ground and has not been there: one at ease, or one who was on his way
    /// elsewhere when he learned where those are whom he goes at.
    fn sets_out_to(&mut self) -> Option<Where> {
        let awareness = self.man()?.awareness();
        // Whose gun still comes up is left to that: no order takes the time of it from the player.
        if matches!(awareness, Awareness::Searching { tell: Tell::Startled { .. }, .. }) {
            return None;
        }
        let is_at_ease = matches!(awareness, Awareness::AtPost { .. });
        let turns = mem::take(&mut self.turns_to_it);
        self.attacks().filter(|_| is_at_ease || turns).map(|ground| Where::At(ground.middle()))
    }

    /// He is the one of his group who runs to the bell there, or not any more.
    pub(crate) fn runs_to_the_bell(&mut self, at: Option<Vec3>) {
        if self.bell.map(|run| run.at) != at {
            self.bell = at.map(Run::to);
        }
    }

    /// He is the one of his group who runs to the radio there for help, or not any more.
    pub(crate) fn runs_for_help(&mut self, at: Option<Vec3>) {
        if self.help.map(|run| run.at) != at {
            self.help = at.map(Run::to);
        }
    }

    /// Whether he is free to tell of his camp's order back.
    fn can_report(&self) -> bool {
        self.man().is_some() && self.radio.is_none() && self.road.is_none() && self.help.is_none() && self.bell.is_none() && self.told.is_none()
    }

    /// Whether he is the one who tells of it now, on the way to the radio or at it.
    pub(crate) fn is_reporting(&self) -> bool {
        self.report.is_some()
    }

    /// He tells of it at the radio there, which takes this long, or not any more. Whether he sets out to do it now.
    fn reports(&mut self, at: Option<Vec3>, takes: Duration) -> bool {
        if self.report.map(|(run, _)| run.at) == at {
            return false;
        }
        self.report = at.map(|at| (Run::to(at), takes));
        at.is_some()
    }

    /// Whether he has now spoken for as long as it takes.
    fn has_reported(&mut self, me: &PlaceView, now: Time) -> bool {
        let at = self.report.map(|(run, _)| run.at);
        let runs_there = matches!(self.errand(), Some(Errand::CallsHelp(to)) if Some(to) == at);
        self.report.as_mut().is_some_and(|(run, takes)| run.is_through(runs_there, me, *takes, now))
    }

    /// [`Bots::orders_to_wreck`](super::super::Bots::orders_to_wreck).
    pub(crate) fn has_job(&mut self, job: Option<Job>) {
        if job.is_none() {
            self.wrecks = None;
        }
        self.job = job;
    }

    /// The thing that he is to destroy by fire, if that is his order.
    pub(crate) fn mark(&self) -> Option<Mark> {
        self.job.as_ref().and_then(Job::mark)
    }

    /// It is his turn at the thing there, or not any more.
    pub(crate) fn goes_to_wreck(&mut self, at: Option<Vec3>) {
        self.wrecks = at;
    }

    /// What a man is to wreck who stands at his post with nothing to do: he goes out against it, and searches the ground round it.
    fn sets_out_against(&self) -> Option<Event> {
        let is_idle = matches!(self.man()?.awareness(), Awareness::AtPost { .. });
        let job = self.job.as_ref().filter(|_| is_idle)?;
        Some(Event::Order(Order::Against(Where::At(job.at))))
    }

    /// For whom he rings the bell now, once he has been at it for as long as that takes.
    fn rings(&mut self, me: &PlaceView, now: Time, numbers: &Numbers) -> Option<Where> {
        let runs_there = matches!(self.errand(), Some(Errand::Rings(_)));
        let round = match self.man()?.awareness() {
            Awareness::Searching { round, .. } => Some(*round),
            Awareness::AtPost { .. } | Awareness::Suspicious { .. } | Awareness::Looking { .. } | Awareness::Fighting { .. } => None,
        };
        let run = self.bell.as_mut()?;
        if !run.is_through(runs_there, me, numbers.ring, now) {
            return None;
        }
        // The way that a thing came from says nothing to those who stand elsewhere.
        let enemy = round.filter(|round| matches!(round, Where::At(_))).unwrap_or(Where::At(run.at));
        Some(enemy)
    }

    /// Whether he has now been on the radio long enough to have called for help.
    fn has_called(&mut self, me: &PlaceView, now: Time, takes: Duration) -> bool {
        let runs_there = matches!(self.errand(), Some(Errand::CallsHelp(_)));
        self.help.as_mut().is_some_and(|run| run.is_through(runs_there, me, takes, now))
    }

    /// He has thrown a grenade. A bot that goes by no alarm tells nobody.
    pub(crate) fn has_thrown(&mut self, by: Place) {
        if self.man().is_some() {
            self.record.does(by, Bark::Grenade);
        }
    }

    /// While he fights he says so now and then, and that he reloads as he begins to. `reload`: when his last reload began
    /// and when it is over. A bot that goes by no alarm says nothing.
    fn shouts_in_a_fight(&mut self, by: Place, now: u32, reload: Option<(u32, u32)>) -> bool {
        let is_fighting = self.man().is_some_and(|man| matches!(man.awareness(), Awareness::Fighting { tell: Tell::Told, .. }));
        let shout = self.shouts.step(now, is_fighting, reload);
        if let Some(what) = shout {
            self.record.does(by, what);
        }
        shout.is_some()
    }

    /// What he has done since the match last asked.
    pub(crate) fn take_done(&mut self) -> Vec<Did> {
        self.record.take()
    }

    /// Where he stands and how worried he is by what he knows himself, as he last thought. None: he goes by no alarm, or has not thought
    /// yet.
    pub(crate) fn on_watch(&self) -> Option<(Vec3, Alert)> {
        self.stood.zip(self.man().map(|man| man.awareness().level()))
    }

    /// He goes to the radio there and stays at it, or goes back to his duty.
    pub(crate) fn speaks_at(&mut self, radio: Option<Vec3>) {
        self.radio = radio;
    }

    /// Whether he is at the radio at which he is to speak, and nothing keeps him from it. None: something does.
    pub(crate) fn is_at_the_radio(&self) -> Option<bool> {
        let Some(Errand::Calls(radio)) = self.errand() else {
            return None;
        };
        let stands = self.stood?;
        Some(is_at(stands, radio, THERE_M))
    }

    /// His group sends him to these places, one after the other, after a group that gives no answer.
    pub(crate) fn send_by_radio(&mut self, places: Vec<Vec3>, until: Time, now: Time) {
        let Some(from) = self.post.or(self.stood) else {
            return;
        };
        let reach_m = places.iter().map(|place| place.distance_xz(from)).fold(0.0, f32::max);
        let road = Road { places: places.into(), until, from, reach_m };
        if let Some(Event::SentByRadio { sign, .. }) = road.next(now) {
            self.send(sign, None, now);
            self.road = Some(road);
        }
    }

    /// The bell that he has struck since the match last asked.
    pub(crate) fn take_strike(&mut self) -> Option<Strike> {
        self.struck.take()
    }

    /// What he has stopped his duty for.
    pub(crate) fn errand(&self) -> Option<Errand> {
        let errand = self.wanted_errand()?;
        // Whoever falls back goes where his camp's order says.
        let Some(home) = self.home.as_ref().filter(|_| self.withdraws.is_none()) else {
            return Some(errand);
        };
        // For a mate of his own group he goes as far as a sortie does, and looks on from there.
        if self.seeks_a_mate() {
            return Some(errand.drawn_in(|to| home.goes_toward(to)));
        }
        let out = if home.is_fighting && self.task_ground().is_some() { Out::Sortie } else { Out::Stays };
        Some(errand.kept_to(|at| home.has(at, out)))
    }

    /// What he would stop it for if he could go anywhere.
    fn wanted_errand(&self) -> Option<Errand> {
        let awareness = self.man()?.awareness();
        if matches!(awareness, Awareness::Searching { tell: Tell::Told, .. }) {
            let rings = self.bell.map(|run| Errand::Rings(run.at));
            if let Some(runs) = rings.or(self.help.map(|run| Errand::CallsHelp(run.at))) {
                return Some(runs);
            }
        }
        let is_startled = matches!(awareness, Awareness::Searching { tell: Tell::Startled { .. }, .. } | Awareness::Fighting { tell: Tell::Startled { .. }, .. });
        if let Some(thing) = self.wrecks.filter(|_| !is_startled) {
            return Some(Errand::Wrecks(thing));
        }
        if let (Some(radio), Awareness::AtPost { .. }) = (self.radio, awareness) {
            return Some(Errand::Calls(radio));
        }
        if let Some((run, _)) = self.report.filter(|_| !is_startled) {
            return Some(Errand::CallsHelp(run.at));
        }
        // It holds whether he still searches or not: he stays in until his group goes out again.
        if let Some(withdrawal) = self.withdraws.as_ref().filter(|_| !is_startled) {
            return Some(match withdrawal.order {
                Withdraws::FallBack { from } => Errand::Holds(Where::At(self.on_his_level(from))),
                Withdraws::Look { at } => Errand::GoesTo(self.on_his_level(at)),
            });
        }
        let errand = awareness.errand();
        if let (Some((at, _)), None, Awareness::AtPost { .. }) = (self.heeds, errand, awareness) {
            return Some(Errand::Faces(Where::At(at)));
        }
        // Who attacks goes where his search takes him, however few of his group are out.
        if self.attacks().is_some() {
            return errand;
        }
        if let Some(holds) = self.ground().and_then(|ground| self.holds(ground, awareness)) {
            return Some(holds);
        }
        match errand {
            Some(errand) if self.out.is_none() && self.job.is_none() => Some(errand.at_his_post()),
            None | Some(Errand::Searches(_)) => self.halts_before(awareness).or(errand),
            Some(_) => errand,
        }
    }

    /// A believed place carries no height: it is taken to be level with him.
    fn on_his_level(&self, at: Spot) -> Vec3 {
        Vec3::new(at.x, self.stood.map_or(0.0, |stands| stands.y), at.z)
    }

    /// What a man does who holds this ground, and is off it or knows of a trouble off it. None: he does as every man, on that ground. One
    /// who never leaves his post does not leave it for a ground either. Nor does one come to it who knows of nothing: out of earshot and
    /// told by nobody, he stays where he is.
    fn holds(&self, ground: &Ground, awareness: &Awareness) -> Option<Errand> {
        let (Awareness::Fighting { tell: Tell::Told, .. } | Awareness::Searching { tell: Tell::Told, .. }) = awareness else {
            return None;
        };
        let trouble = trouble_of(awareness).filter(|_| self.kind.may_leave())?;
        let is_on_it = self.stood.is_some_and(|stands| ground.has(stands));
        let fights = matches!(awareness, Awareness::Fighting { .. });
        (!is_on_it || !fights && !has(ground, trouble)).then_some(Errand::Holds(trouble))
    }

    /// What a man does who would go on, after an enemy or to a trouble, and is as far from his post as he goes. None: he goes on.
    fn halts_before(&self, awareness: &Awareness) -> Option<Errand> {
        // Whoever has a thing to wreck was sent from wherever he stood; whoever has a ground is kept by that.
        if self.job.is_some() || self.task_ground().is_some() && self.kind.may_leave() {
            return None;
        }
        let trouble = trouble_of(awareness)?;
        // Who never leaves his post is at his limit wherever he stands: he may be in a fight before he has once been at ease
        // there, with no post of it in mind yet.
        let halts = !self.kind.may_leave()
            || self.stood.zip(self.post).is_some_and(|(stands, post)| {
                let is_led_on = matches!(self.out, Some(Goes::ToHimWhoCalled { reach_m }) if stands.distance_xz(post) < reach_m);
                !is_led_on && self.kind.is_at_his_limit(stands, post) && !self.kind.goes_as_far_as(trouble, post)
            });
        halts.then_some(match trouble {
            Where::At(place) if !self.kind.may_leave() => Errand::StandsTo(place),
            Where::At(_) | Where::Towards(_) => Errand::Faces(trouble),
        })
    }

    /// `duty`, if he keeps it now: a man of a group leaves it for a fight, and for an errand but the one that keeps him at his post. Whoever
    /// goes with the players fights as he goes, and a hunt is itself a fight.
    pub(crate) fn keeps<'a>(&self, duty: Option<&'a Duty>) -> Option<&'a Duty> {
        let keeps_it = self.man().is_none()
            || match self.errand() {
                None => self.gun() == Gun::Down,
                Some(errand) => matches!(errand, Errand::StandsTo(_)),
            };
        duty.filter(|duty| keeps_it || matches!(duty, Duty::Hunt(_)))
    }

    /// Whether he has come to the place that he goes to look at.
    fn arrives(&self, me: &PlaceView, view: &MatchView) -> bool {
        matches!(self.errand(), Some(Errand::GoesTo(at)) if me.feet.distance_xz(at) <= there_m(view, me.side, at))
    }

    /// He has news of all that has happened to his group by now. What he had news of before.
    fn catches_up(&mut self, watch: &Watch, blasts: &Blasts) -> CaughtUp {
        let mut heard = Heard::default();
        heard.take(blasts);
        let all = CaughtUp { calls: watch.calls.len(), fallen: watch.fallen.len(), bell: watch.heard_the_bell().is_some(), blasts: heard };
        self.knows.replace(all).unwrap_or(all)
    }

    #[cfg(test)]
    pub(crate) fn happens(&mut self, event: Event, now: Time, me: &PlaceView, watch: &mut Watch) {
        self.goes_through(vec![event], now, me, watch);
    }

    /// He goes through `events`, which have happened to him since his last think. What he calls out, his group knows.
    fn goes_through(&mut self, events: Vec<Event>, now: Time, me: &PlaceView, watch: &mut Watch) {
        let GoesBy::Alarm(man) = &mut self.goes_by else {
            return;
        };
        let shout_m = watch.numbers.shout.get();
        let is_far_from = |post: Vec3| me.feet.distance_xz(post) > shout_m;
        let mut events = VecDeque::from(events);
        events.push_back(Event::Quiet);
        while let Some(event) = events.pop_front() {
            let was = man.awareness().clone();
            let calls;
            (*man, calls) = man.clone().step(now, event, &watch.numbers);
            if matches!(man.awareness(), Awareness::Searching { .. }) && !matches!(was, Awareness::Searching { .. }) {
                man.searches_for(watch.draws_search());
            }
            self.record.steps(me.place, event, &was, man.awareness(), &calls);
            for call in calls {
                let by_radio = self.road.is_some();
                let call = if by_radio { Road::says(call, now, &watch.numbers) } else { call };
                // Whom he sees before he has left his camp is the camp's enemy.
                let goes_to_help = match self.out {
                    Some(Goes::ToHimWhoCalled { reach_m }) if self.post.is_some_and(is_far_from) => Some(reach_m),
                    Some(_) | None => None,
                };
                let from_afar = self.road.as_ref().map(|road| road.reach_m).or(goes_to_help);
                let said = Said { by: me.place, from: me.feet, call, by_radio, of_ally: false, caused_by: self.record.stirred_by() };
                watch.is_told(said, from_afar, now);
                if let Some(road) = &mut self.road {
                    match call {
                        Call::Nothing(Sign { kind: SignKind::NoAnswer, .. }) => {
                            road.places.pop_front();
                        }
                        Call::BreaksOff | Call::Trouble(_) => road.places.clear(),
                        Call::Look(_) | Call::Goes { .. } | Call::Nothing(_) => {}
                    }
                }
            }
            // A noise on his way has kept him, or the place that he has seen was not the last.
            if matches!(man.awareness(), Awareness::AtPost { .. }) && self.sent.is_none() && self.road.is_some() {
                match self.road.as_ref().and_then(|road| road.next(now)) {
                    Some(goes_on) => events.push_front(goes_on),
                    None => self.road = self.road.take().filter(|road| is_far_from(road.from)),
                }
            }
        }
    }
}

impl Watch {
    /// What the group knows of this man of its own.
    #[cfg(test)]
    pub(crate) fn known(&self, man: Place) -> Option<Known> {
        self.group.known(man)
    }

    /// [`Group::alert`] at `now` of the match's clock, with these men of it alive.
    pub(crate) fn alert<'a>(&self, men: impl IntoIterator<Item = &'a BotState>, now: u32) -> Alert {
        self.group_at(now).alert(men.into_iter().filter_map(BotState::man))
    }

    /// Whether the group stays on guard for the rest of the run and, for all that it knows, none of `men` looks, searches or fights any
    /// more. A man who died unseen as he searched is back at his post for it when the time of a search is over.
    pub(crate) fn has_settled_on_guard<'a>(&self, men: impl IntoIterator<Item = &'a Bot>, now: u32) -> bool {
        let time = Time::of_clock(now);
        let mut mates = men.into_iter().filter_map(|man| self.mate(man, time));
        self.group_at(now).alarm() == GroupAlarm::OnGuard(Guard::WARY_FOR_GOOD) && mates.all(|mate| mate.awareness.level() <= Alert::Wary)
    }

    /// Whether the group is raised at `now` of the match's clock.
    pub(crate) fn is_raised(&self, now: u32) -> bool {
        matches!(self.group_at(now).alarm(), GroupAlarm::Raised { .. })
    }

    /// Whether the group is more watchful than calm at `now` of the match's clock.
    pub(crate) fn is_on_guard(&self, now: u32) -> bool {
        !matches!(self.group_at(now).guard(), Guard::Calm)
    }

    /// The group at `now`: its own time runs only while one of its men thinks.
    fn group_at(&self, now: u32) -> Group {
        let mut group = self.group.clone();
        group.step(Time::of_clock(now), GroupEvent::Quiet, &self.numbers);
        group
    }

    /// Whether the group counts on this man of its own ([`Group::counts_on`]).
    pub(crate) fn counts_on(&self, man: Place) -> bool {
        self.group.counts_on(man)
    }

    /// [`Group::was_alarmed`].
    pub(crate) fn was_alarmed(&self) -> Alarm {
        self.group.was_alarmed()
    }

    /// One of its men says this. `from_afar`: the metres of [`GroupEvent::CalledFromAfar`].
    fn is_told(&mut self, said: Said, from_afar: Option<f32>, now: Time) {
        let Said { by, call, .. } = said;
        let event = match from_afar {
            Some(reach_m) => GroupEvent::CalledFromAfar { by, reach_m, call },
            None => GroupEvent::Called { by, call },
        };
        self.group.step(now, event, &self.numbers);
        if !said.by_radio {
            self.shouted.push(said.from);
        }
        if let Call::Trouble(Trouble { news, .. }) = call
            && let Some(man) = news.mate()
        {
            self.has_found(man);
        }
        self.calls.push(said);
    }

    /// Who has said something that its men have heard, in order.
    #[cfg(test)]
    pub(crate) fn callers(&self) -> Vec<Place> {
        self.calls.iter().map(|said| said.by).collect()
    }

    /// The shouts of trouble that its own men have raised since the last call of this: what men of allied sides hear too.
    pub(crate) fn shouts_to_pass_on(&mut self) -> Vec<Said> {
        let new = self.calls[self.passed_on..].iter().filter(|said| !said.of_ally && matches!(said.call, Call::Trouble(_)));
        let shouts = new.copied().collect();
        self.passed_on = self.calls.len();
        shouts
    }

    /// A man of an allied side has shouted this: its men hear it within a shout of him, as they hear a mate. What his group
    /// knows stays his group's.
    pub(crate) fn hears_an_ally(&mut self, said: Said) {
        self.calls.push(Said { by_radio: false, of_ally: true, ..said });
    }

    /// What the mates of this man have called out since he had news of so many calls.
    fn called_since(&self, had: usize, man: Place) -> impl Iterator<Item = &Said> {
        let start = had.min(self.calls.len());
        self.calls[start..].iter().filter(move |said| said.by != man)
    }

    /// Of a group with these men, calm.
    pub(crate) fn new(men: impl IntoIterator<Item = Place>, numbers: Numbers, draws: Rng) -> Self {
        let group = Group::new(men, Guard::Calm);
        Self { group, numbers, passed_on: 0, calls: Vec::new(), fallen: Vec::new(), faced: None, bell: None, help: None, camp: None, order: None, ordered: None, shouted: Vec::new(), keeps_in: None, home: None, own_fight: OwnFight::default(), called: None, unanswered: None, awaited: None, tasks: Vec::new(), course: None, to_say: None, turns: BTreeMap::new(), wrecked: Vec::new(), found: BTreeSet::new(), seen_changes: BTreeSet::new(), draws }
    }

    pub(crate) fn as_kept(&self, now: Time) -> KeptWatch {
        let order = self.order.as_ref().map(order_back::CampOrder::as_kept);
        KeptWatch { group: self.group.as_kept(now), bell: self.bell.map(Signal::as_kept), order, ordered: self.ordered.clone() }
    }

    /// The watch made anew at `now`, with nobody of it in the match and nothing called out, holding what was kept.
    pub(crate) fn begun_anew(&self, kept: KeptWatch, now: Time) -> Watch {
        let mut anew = Watch::new([], self.numbers.clone(), self.draws.clone());
        anew.group.goes_on_from(kept.group, now);
        anew.bell = kept.bell;
        anew.keeps_in = self.keeps_in.clone();
        anew.home = self.home.clone();
        anew.order = kept.order;
        if let Some(ordered) = kept.ordered {
            anew.is_ordered_back(ordered);
        }
        anew
    }

    /// How long a man of it searches, drawn as he begins: no two of them tire together.
    fn draws_search(&mut self) -> Duration {
        let (soonest, latest) = (self.numbers.search_soonest.as_secs_f32(), self.numbers.search_latest.as_secs_f32());
        Duration::from_secs_f32(self.draws.range(soonest, latest))
    }

    /// From now on it does not walk out of this ground for a noise.
    pub(crate) fn leaves_outside_noises(&mut self, ground: Arc<Ground>) {
        self.keeps_in = Some(ground);
    }

    /// From now on nothing takes its men off this ground.
    pub(crate) fn stays_home(&mut self, home: Arc<Stays>) {
        self.home = Some(home);
    }

    /// A man of it comes in at this place.
    pub(crate) fn is_joined_by(&mut self, man: Place) {
        self.group.is_joined_by(man);
    }

    pub(crate) fn group(&mut self) -> &mut Group {
        &mut self.group
    }

    /// `bot` as his mates have him at `now`; none if they do not count on him. This is the one answer to who is left of a group: it asks
    /// what the group knows, and never who is alive.
    pub(crate) fn mate(&self, bot: &Bot, now: Time) -> Option<Mate> {
        let BotState { sent, stood, post, kind, out, job, has_an_order, .. } = &bot.features.alert;
        let man = bot.features.alert.man().filter(|_| self.group.counts_on(bot.place))?;
        Some(Mate {
            man: bot.place,
            stands: (*stood)?,
            post: post.or(*stood)?,
            kind: *kind,
            awareness: man.by_now(now, &self.numbers),
            is_out: out.is_some(),
            is_sent: sent.is_some_and(|sent| now < sent.lapses),
            job: job.clone(),
            does: bot.features.alert.task().cloned(),
            ground: bot.features.alert.task_ground().cloned(),
            home: bot.features.alert.home.as_ref().map(|home| home.core().clone()),
            has_an_order: *has_an_order,
        })
    }

    /// It is on guard from now on: a man of it was posted so.
    pub(crate) fn stands_guard(&mut self) {
        self.group.stands_guard();
    }

    /// Its men do this from now on, until it is told again.
    pub(crate) fn plans(&mut self, tasks: Vec<Task>) {
        let call = tasks.iter().find_map(|task| match task.does {
            Does::Calls { at, takes } => Some((at, takes)),
            Does::Keeps | Does::Holds(_) | Does::Attacks(_) | Does::GoesAt(_) => None,
        });
        // A call that is asked for still goes on as it was: whoever has run for it has not run in vain.
        self.help = call.map(|(at, takes)| {
            let goes_on = self.help.filter(|help| help.signal.hangs_at() == at);
            goes_on.unwrap_or(Help { signal: Signal::at(at, HELP_RUNS), takes, again_at: None })
        });
        let course = Course::of(&tasks);
        if course != self.course {
            self.to_say = course.as_ref().map(|course| course.told_after(self.course.as_ref()));
            self.course = course;
        }
        self.tasks = tasks;
    }

    /// What one of its men is to say now that he knows what is going on. Once for each change.
    pub(crate) fn take_word(&mut self) -> Option<Bark> {
        self.to_say.take()
    }

    pub(crate) fn help(&self) -> Option<Help> {
        self.help
    }

    pub(crate) fn has_help(&mut self, help: Help) {
        self.help = Some(help);
    }

    /// `man` has called for help, if nobody had yet.
    fn help_is_called(&mut self, man: Place) {
        if let Some(help) = self.help.as_mut().filter(|help| help.signal.has_rung().is_none()) {
            help.signal.rings(Where::At(help.signal.hangs_at()));
            self.called = Some(man);
        }
    }

    pub(crate) fn take_call(&mut self) -> Option<Place> {
        self.called.take()
    }

    pub(crate) fn tasks(&self) -> &[Task] {
        &self.tasks
    }

    /// Whether nothing worries this man of it, nor his group: he takes over its guard at his next think.
    pub(crate) fn leaves_calm(&self, man: &BotState) -> bool {
        man.level() == Some(Alert::Calm) && self.group.guard() == Guard::Calm
    }

    /// Whether this man stands aside with no gun to be seen on him while nothing worries the group. He goes by no alarm
    /// of his own, so only the group's tells whether he may stay as the story has him.
    pub(crate) fn leaves_aside_in_peace(&self, man: &BotState) -> bool {
        matches!(man.goes_by, GoesBy::Aside) && man.is_unarmed() && self.group.guard() == Guard::Calm
    }

    /// Whose turn it is at this thing; anybody's from `now` on where nobody has had one.
    pub(crate) fn turn_at(&self, target: &Name, now: Time) -> Turn {
        self.turns.get(target).copied().unwrap_or(Turn::Free { from: now })
    }

    pub(crate) fn has_turn(&mut self, target: Name, turn: Turn) {
        self.turns.insert(target, turn);
    }

    /// The things at which a man of it works at `now`, each with the time that his work still takes.
    pub(crate) fn at_work(&self, now: Time) -> impl Iterator<Item = (&Name, Duration)> {
        self.turns.iter().filter_map(move |(target, turn)| Some((target, turn.work_left(now)?)))
    }

    /// The things at which a man of it works at `now`, each with the man.
    pub(crate) fn workers(&self, now: Time) -> impl Iterator<Item = (&Name, Place)> {
        self.turns.iter().filter_map(move |(target, turn)| Some((target, turn.work_left(now).and(turn.man())?)))
    }

    /// Forgets the turns at the things that nobody is to wreck.
    pub(crate) fn turns_only_at(&mut self, is_wanted: impl Fn(&Name) -> bool) {
        self.turns.retain(|target, _| is_wanted(target));
    }

    pub(crate) fn has_wrecked(&mut self, target: Name) {
        self.wrecked.push(target);
    }

    /// The things that its men have wrecked a part of since it was last asked.
    pub(crate) fn take_wrecked(&mut self) -> Vec<Name> {
        std::mem::take(&mut self.wrecked)
    }

    pub(crate) fn bell(&self) -> Option<Signal> {
        self.bell
    }

    pub(crate) fn has_bell(&mut self, bell: Signal) {
        self.bell = Some(bell);
    }

    /// For whom its bell has rung.
    fn heard_the_bell(&self) -> Option<Where> {
        self.bell.and_then(Signal::has_rung)
    }

    /// Its man `by` gets no answer from a group: they are on guard from now on, and one of them goes to look for it at `places`.
    pub(crate) fn hears_no_answer(&mut self, by: Place, places: Vec<Vec3>, now: Time) {
        self.group.step(now, GroupEvent::Radio, &self.numbers);
        self.unanswered = Some(Unanswered { by, places }).filter(|unanswered| !unanswered.places.is_empty());
    }

    /// Its man `mate` does not come where `awaited` waits for him: he is missed, and the group is on guard from now on.
    pub(crate) fn misses(&mut self, mate: Place, awaited: Awaited, now: Time) {
        self.group.step(now, GroupEvent::Missed(mate), &self.numbers);
        self.found.remove(&mate);
        self.awaited = Some(awaited);
    }

    /// Its man `mate`, who was missed, is there again: nobody is sent after him any more.
    fn finds_again(&mut self, mate: Place, now: Time) {
        self.group.step(now, GroupEvent::Back(mate), &self.numbers);
        self.found.insert(mate);
        self.awaited = self.awaited.take().filter(|awaited| awaited.mate != mate);
    }

    /// Whether a man of it has found `mate` again since he was missed.
    fn has_found_again(&self, mate: Place) -> bool {
        self.found.contains(&mate) && self.group.known(mate) == Some(Known::Present)
    }

    /// Whom a man has waited for in vain since it was last asked.
    pub(crate) fn awaited(&mut self) -> Option<Awaited> {
        self.awaited.take()
    }

    /// The last group that did not answer since it was last asked.
    pub(crate) fn unanswered(&mut self) -> Option<Unanswered> {
        self.unanswered.take()
    }

    /// Its bell rings for an enemy at `at`: every man of it hears that at his next think, wherever he is.
    pub(crate) fn bell_rings(&mut self, at: Where) {
        if let Some(bell) = &mut self.bell {
            bell.rings(at);
        }
    }

    /// Raises the group to fighting alarm immediately (story `alarm <site>`).
    pub(crate) fn raise_alarm(&mut self, at: Where, now: Time) {
        if let Some(bell) = &mut self.bell {
            bell.rings(at);
        }
        self.group.step(now, GroupEvent::EnemyAbout, &self.numbers);
    }

    /// It is raised, or was in this run.
    pub(crate) fn has_been_raised(&self) -> bool {
        self.group.was_alarmed() == Alarm::Fighting
    }

    /// The last sign that a man of it has turned to since it was last asked.
    pub(crate) fn faced(&mut self) -> Option<Faced> {
        self.faced.take()
    }
}

/// How the bot sees while it neither searches nor fights; none if it does, or is no man of a group: then it senses as every bot does.
pub(in super::super) fn eyes(bot: &Bot, state: &SideState, tuning: &AlertTuning) -> Option<Eyes> {
    let (man, watch) = bot.features.alert.man().zip(state.features.alert.as_ref())?;
    Eyes::of(man.level(), &bot.features.alert.kind, watch.numbers.notice, &tuning.eyes)
}

/// The enemies whom the bot neither sees nor hears now: they go unnoticed by whoever neither searches nor fights.
pub(super) fn overlooked(bot: &Bot, view: &MatchView) -> Vec<Place> {
    if bot.features.alert.level().is_none_or(|level| level >= Alert::Searching) {
        return Vec::new();
    }
    view.enemies_of(bot.side).map(|enemy| enemy.place).filter(|&enemy| view.relations.treated(enemy).unnoticed).collect()
}

#[cfg(test)]
impl Watch {
    /// Of a group with these men, by the times of the design's middle level.
    pub(super) fn for_test(men: impl IntoIterator<Item = Place>) -> Self {
        Self::new(men, Numbers::of(&AlertTuning::default(), &LevelTimes::NORMAL).expect("times to go by"), Rng::new(1))
    }
}

/// So near a stranger is told to keep away: a choice.
const KEEP_AWAY_M: f32 = 4.0;

/// What has happened to the bot since its last think, and what it makes of that. `percepts`: what it has sensed itself. Nothing for a bot
/// that is no man of a group.
pub(super) fn stage(due: &Due, bot: &mut Bot, state: &mut SideState, percepts: &[Percept], env_changes: &[super::super::view::EnvChange]) {
    let Due { now, view, me, tuning, .. } = *due;
    let eyes = eyes(bot, state, &tuning.alert);
    let overlooked = overlooked(bot, view);
    let SideState { knowledge, features, .. } = state;
    let Some(watch) = features.alert.as_mut() else {
        return;
    };
    if matches!(bot.features.alert.goes_by, GoesBy::Aside) {
        return;
    }
    let time = Time::of_clock(now);
    // A man who lies in wait is deaf and silent, and calm when he stands up: what he notices springs nothing by his own
    // word, for the server springs his ambush.
    if bot.playing.duty.as_ref().is_some_and(Duty::lies_in_wait) {
        bot.features.alert.mates_sent.clear();
        bot.features.alert.goes_through(vec![Event::Order(Order::LieInWait)], time, me, watch);
        bot.features.alert.stood = Some(me.feet);
        return;
    }
    // Before the calls: a mate who has set out since says so in one of them.
    let mates_sent = std::mem::take(&mut bot.features.alert.mates_sent);
    let mut events: Vec<Event> = mates_sent.into_iter().map(|(mate, at)| Event::MateSent { mate, stands: Where::At(at) }).collect();
    let had = bot.features.alert.catches_up(watch, &view.blasts);
    let carries = |from: Vec3| knowledge.reach(Word::Call, from).reaches(me.feet);
    let calls = bot.features.alert.hears(watch.called_since(had.calls, bot.place).copied(), carries, view, bot.place);
    events.extend(calls.iter().map(|said| Event::Heard { by: said.by, call: said.call }));
    events.extend(bot.features.alert.finds_again(watch, carries, view, time));
    let rung = watch.heard_the_bell().filter(|_| !had.bell);
    events.extend(rung.map(Event::Bell));
    events.push(Event::Group(watch.group.guard()));
    events.extend(bot.features.alert.sets_out_against());
    events.extend(bot.features.alert.sets_out_to().map(|at| Event::Order(Order::Against(at))));
    let round = bot.features.alert.keeps(bot.playing.duty.as_ref()).and_then(Duty::round);
    let with = fallen::Company { beside: &bot.playing.beside, follows: round.and_then(|round| round.behind).map(|behind| behind.first) };
    let of_the_dead = fallen::events(due, eyes.as_ref(), watch, with, had.fallen);
    let killer = of_the_dead.iter().find_map(|event| watch.killer_in(event));
    events.extend(of_the_dead);
    let mut felt_from = None;
    if let Some(hit) = bot.hits.fight_hit_ms.filter(|_| bot.features.alert.felt != bot.hits.fight_hit_ms) {
        bot.features.alert.felt = Some(hit);
        felt_from = Some(hit_from(bot, me));
        events.push(Event::EnemyHit(hit_from(bot, me)));
    }
    watch.hears_fire(due, percepts, felt_from);
    let sure_of = |percept: &&Percept| percept.source == Source::Seen && bot.memory.seen(percept.who, now, view.clock).is_some();
    let touch_m = tuning.sense.touch_m;
    let cone_deg = tuning.alert.eyes.cone_deg.get();
    let seen: Vec<Event> = percepts
        .iter()
        .filter(sure_of)
        .map(|percept| {
            let behind_touch = me.feet.distance_xz(percept.at) <= touch_m
                && !super::super::sense::in_view(me.feet, me.yaw, percept.at, cone_deg);
            if behind_touch { Event::EnemyBehind(Where::At(percept.at)) } else { Event::Enemy(Where::At(percept.at)) }
        })
        .collect();
    let sees_an_enemy = !seen.is_empty();
    events.extend(seen);
    let heard = percepts.iter().filter(|percept| percept.source == Source::Heard);
    let mut heard: Vec<Sign> = heard.map(|percept| sign_of(due, percept)).collect();
    let mut since = had.blasts;
    let blasts = since.take(&view.blasts);
    heard.extend(blasts.iter().filter_map(|blast| sign_of_blast(due, blast)));
    let is_foe = |by: &Place| view.enemies_of(bot.side).any(|enemy| enemy.place == *by);
    let thrown_by = blasts.iter().rev().filter(|blast| sign_of_blast(due, blast).is_some()).find_map(|blast| blast.by.filter(is_foe));
    let mut things = bullets::thing_signs(due, &mut bot.features.alert.thing_strikes);
    // A group that keeps to its ground takes a noise from off it as one from far away: it is wary, and faces it.
    // Close sprints (<= 7 m) are exempt so a player sprinting right behind a fence still triggers Looking.
    let keeps_in = watch.keeps_in.clone().filter(|_| !sees_an_enemy && felt_from.is_none() && !watch.is_raised(now));
    let mut is_noise_afar = false;
    if let Some(ground) = keeps_in {
        for sign in heard.iter_mut().chain(&mut things) {
            if let Where::At(place) = sign.at
                && sign.kind.is_only_a_noise()
                && !(sign.kind == SignKind::Heard(Noise::Run) && me.feet.distance_xz(place) <= CLOSE_RUN_EXEMPT_M)
                && !ground.has(place)
            {
                sign.kind = SignKind::FarBang;
                bot.features.alert.heeds = Some((place, time.after(HEEDS)));
                is_noise_afar = true;
            }
        }
    }
    let bang = heard.iter().find(|sign| sign.kind == SignKind::NearBang).map(|sign| sign.at);
    events.extend(heard.into_iter().map(Event::Sign));
    // First unalarmed guard to see a newly darkened lamp or opened closed-by-default door investigates once (`S-28`).
    if eyes.is_some() && !env_changes.is_empty() {
        let veil = view.smoke.veil(view.clock, &tuning.smoke);
        for change in env_changes {
            if watch.seen_changes.contains(&change.id) {
                continue;
            }
            if change.by_side.is_some_and(|side| view.relations.are_allies(bot.side, side)) {
                continue;
            }
            let target = change.at + Vec3::new(0.0, 0.5, 0.0);
            if me.feet.distance_xz(change.at) <= 25.0
                && super::super::sense::in_view(me.feet, me.yaw, change.at, cone_deg)
                && !veil.hides(me.eye(), target)
                && due.tactics.world.sight.visible(me.eye(), target)
            {
                watch.seen_changes.insert(change.id);
                events.push(Event::Sign(Sign { kind: SignKind::Heard(Noise::Changed), at: Where::At(change.at), time }));
            }
        }
    }
    let bullets = bullets::signs(due, &mut bot.features.alert.bullets, percepts, &overlooked);
    let fired = bullets.last().map(|(by, _)| *by);
    events.extend(bullets.into_iter().map(|(_, sign)| Event::Sign(sign)));
    events.extend(things.into_iter().map(Event::Sign));
    if let Some(stays) = &watch.home {
        let stops_short = bot.features.alert.home.as_ref().and_then(|home| home.stops_short);
        let at_home = AtHome { stays: stays.clone(), is_fighting: false, stops_short };
        let is_near = |at: Vec3| at_home.has(at, Out::Sortie);
        let shoots_near = |percept: &&Percept| {
            let sign = sign_of(due, percept);
            let is_shot = matches!(sign.kind, SignKind::NearBang | SignKind::FarBang | SignKind::Heard(Noise::QuietShot));
            sign.kind == SignKind::ShotAt || is_shot && is_near(percept.at)
        };
        let shot = percepts.iter().filter(|percept| percept.source == Source::Heard && is_foe(&percept.who)).any(|percept| shoots_near(&percept));
        let blast = blasts.iter().any(|blast| blast.by.is_some_and(|by| is_foe(&by)) && is_near(blast.at));
        if sees_an_enemy || felt_from.is_some() || fired.is_some() || shot || blast {
            watch.own_fight.goes_on(now);
        }
        bot.features.alert.home = Some(AtHome { is_fighting: watch.own_fight.is_on(now), ..at_home });
    }
    let half_seen: Vec<&PlaceView> = view.enemies_of(bot.side).filter(|enemy| bot.memory.glimpsed(enemy.place, view.clock)).collect();
    let senses = |source| percepts.iter().rfind(|percept| percept.source == source).map(|percept| percept.who);
    let glimpsed = half_seen.last().map(|enemy| enemy.place);
    let sent = bot.features.alert.sent.take();
    let sent_after = sent.and_then(|sent| sent.caused_by);
    // Of all whom he is sure of, a player is the one to tell of: the players read of him, and the story asks who saw one of them.
    let is_player = |place| view.place(place).is_some_and(|there| !there.bot);
    let player = percepts.iter().rfind(|percept| sure_of(percept) && is_player(percept.who)).map(|percept| percept.who);
    let stirred_by = player.or_else(|| senses(Source::Seen)).or(fired).or(thrown_by).or(glimpsed).or_else(|| senses(Source::Heard)).or(killer).or(sent_after);
    let called = calls.iter().rev().find_map(|said| said.caused_by);
    let is_at_ease = matches!(bot.features.alert.man().map(Man::awareness), Some(Awareness::AtPost { .. }));
    bot.features.alert.record.stirs(stirred_by, called, is_at_ease);
    events.extend(half_seen.into_iter().map(|enemy| Event::Sign(Sign { kind: SignKind::Glimpse, at: Where::At(enemy.feet), time })));
    let sets_out = |sent: SentOut| match (&bot.features.alert.road, sent.sign.kind) {
        (Some(road), SignKind::NoAnswer) => Event::SentByRadio { sign: sent.sign, until: road.until },
        _ => Event::Sent(sent.sign),
    };
    events.extend(sent.map(sets_out));
    if bot.features.alert.arrives(me, view) {
        events.push(Event::Arrived);
    }
    bot.features.alert.goes_through(events, time, me, watch);
    if bot.features.alert.shouts_in_a_fight(me.place, now, bot.reflex.reload_began()) {
        watch.shouted.push(me.feet);
    }
    bot.features.alert.stood = Some(me.feet);
    bot.features.alert.heeds = bot.features.alert.heeds.filter(|&(_, until)| until > time);
    if bot.features.alert.has_reported(me, time) {
        watch.has_reported();
        bot.features.alert.reports(None, Duration::ZERO);
    }
    // Another group of the site may have rung it before him.
    let rings = bot.features.alert.rings(me, time, &watch.numbers).filter(|_| watch.heard_the_bell().is_none());
    if let Some(enemy) = rings {
        watch.bell_rings(enemy);
        bot.features.alert.struck = watch.bell.map(|bell| Strike { at: bell.hangs_at(), ms: now });
        bot.features.alert.record.does(bot.place, Bark::Bell);
        // He is through with it before the commander says so.
        bot.features.alert.runs_to_the_bell(None);
    }
    if watch.help.is_some_and(|help| bot.features.alert.has_called(me, time, help.takes)) {
        watch.help_is_called(bot.place);
        bot.features.alert.runs_for_help(None);
    }
    if matches!(bot.features.alert.man().map(Man::awareness), Some(Awareness::AtPost { .. })) {
        let given = bot.playing.duty.as_ref().and_then(Duty::post).map(|post| post.at);
        let has_been_there = |post: &Vec3| bot.features.alert.post == Some(*post) || is_at(me.feet, *post, THERE_M);
        bot.features.alert.post = Some(given.filter(has_been_there).unwrap_or(me.feet));
    }
    if let Some(Awareness::Looking { into, phase: LookPhase::Facing, .. }) = bot.features.alert.man().map(Man::awareness) {
        let caused_by = bot.features.alert.record.stirred_by();
        watch.faced = Some(Faced { by: bot.place, stands: me.feet, sign: *into, caused_by });
    }
    let is_known = sees_an_enemy && bot.features.alert.gun() == Gun::Free;
    if let Some(at) = bang {
        watch.group.step(time, GroupEvent::Bang(at), &watch.numbers);
    }
    // As the first of them believes in it: a group of which nobody does sends nobody.
    if let Some(at) = rung {
        watch.group.step(time, GroupEvent::Bell(at), &watch.numbers);
    }
    if is_noise_afar {
        watch.group.step(time, GroupEvent::NoiseAfar, &watch.numbers);
    }
    let of_the_group = if is_known { GroupEvent::EnemyAbout } else { GroupEvent::Quiet };
    watch.group.step(time, of_the_group, &watch.numbers);
    if let Some(Duty::Round(round)) = &mut bot.playing.duty {
        round.follows_only(|first| watch.group.counts_on(first));
    }
    bot.features.alert.finds_where_to_stop(Walker { tactics: due.tactics, feet: me.feet, map_side: bot.map_side, now });
}

/// Where the bot's last hit came from, as it makes it out. It looks on the way it looked if it cannot tell.
fn hit_from(bot: &Bot, me: &PlaceView) -> Where {
    match bot.reflex.hit_from() {
        Some((_, Some(bearing))) => Where::Towards(Bearing(bearing)),
        Some((at, None)) => Where::At(at),
        None => Where::Towards(Bearing(me.yaw)),
    }
}

/// What the bot has heard of an enemy.
fn sign_of(due: &Due, percept: &Percept) -> Sign {
    let kind = heard(due, percept);
    // A shot from far away he hears, and sees nobody: he has the way that it came from.
    let at = if kind == SignKind::ShotAt { Where::Towards(Bearing(yaw_to(due.me.feet, percept.at))) } else { Where::At(percept.at) };
    Sign { kind, at, time: Time::of_clock(due.now) }
}

/// Maximum distance a grenade/explosion is heard in open air, metres.
const BLAST_HEAR_M: f32 = 75.0;
/// Wall-occlusion hearing multiplier for blasts behind geometry (~48.75 m max, ~39 m NearBang).
const BLAST_WALL_SCALE: f32 = 0.65;
/// Close sprints within this distance are never downgraded to `FarBang` by `keeps_in`.
const CLOSE_RUN_EXEMPT_M: f32 = 7.0;

/// What has gone off near or far is to him a loud gun with no bullet, capped and attenuated by geometry.
fn sign_of_blast(due: &Due, blast: &Blast) -> Option<Sign> {
    let raw_m = (blast.at - due.me.feet).length();
    let clear = due.tactics.world.sight.visible(due.me.eye(), blast.at + Vec3::new(0.0, 1.0, 0.0));
    let max_m = if clear { BLAST_HEAR_M } else { BLAST_HEAR_M * BLAST_WALL_SCALE };
    if raw_m > max_m {
        return None;
    }
    let eff_m = if clear { raw_m } else { raw_m / BLAST_WALL_SCALE };
    let kind = SignKind::of_bang(Metres::of(eff_m), None, &due.tuning.alert.hears);
    Some(Sign { kind, at: Where::At(blast.at), time: Time::of_clock(blast.time) })
}

fn heard(due: &Due, percept: &Percept) -> SignKind {
    let Due { view, me, tuning, .. } = *due;
    let sound = view.sounds.iter().find(|sound| sound.from == percept.who && sound.time == percept.time);
    if let Some(bang) = sound.filter(|sound| sound.kind == SoundKind::Shot && !sound.is_quiet_shot()) {
        let passes = view.place(percept.who).and_then(|shooter| passes(due, shooter));
        let raw_m = (bang.at - me.feet).length();
        // By where the gun is and not by where he takes it to be: a player learns how near is near.
        // Max loud-shot hearing behind walls is attenuated in `sense.rs` (120 -> 90 m); keep `NearBang` (60 m) whole.
        return SignKind::of_bang(Metres::of(raw_m), passes, &tuning.alert.hears);
    }
    SignKind::Heard(match sound.map(|sound| sound.kind) {
        Some(SoundKind::Shot) => Noise::QuietShot,
        Some(SoundKind::Reload | SoundKind::Switch | SoundKind::PinPull) => Noise::Handling,
        Some(SoundKind::Use) => Noise::Use,
        Some(SoundKind::Door) => Noise::Door,
        Some(SoundKind::StockBlow) => Noise::StockBlow,
        Some(SoundKind::Sprint | SoundKind::Jump) => Noise::Run,
        Some(SoundKind::Trap) => Noise::TrapSnap,
        None if view.place(percept.who).is_some_and(PlaceView::crouched) => Noise::CrouchedStep,
        None => Noise::Step,
    })
}

/// How near to the bot a bullet comes that `shooter` fires now. None: it goes another way, or a wall stops it before.
fn passes(due: &Due, shooter: &PlaceView) -> Option<Metres> {
    let (from, way) = (shooter.eye(), view_dir(shooter.yaw, shooter.pitch));
    let ahead = (due.me.chest() - from).dot(way);
    let nearest = from + way * ahead;
    let comes = ahead > 0.0 && due.tactics.world.sight.visible(from, nearest);
    comes.then(|| Metres::of((due.me.chest() - nearest).length()))
}

#[cfg(test)]
mod tests {
    use super::super::super::alert::{News, Shot, Trouble, Until};
    use super::super::super::objective::{Mode, TeamMode};
    use super::super::super::plays::tests::Scenario;
    use super::super::super::plays::duty::Told;
    use super::super::super::plays::lead::{How, Keeps, Lead};
    use super::super::super::plays::sentry::Post;
    use super::super::super::side::Side;
    use super::super::super::tuning::Tuning;
    use super::super::super::view::Sound;
    use super::fallen::Whose;
    use super::*;

    /// A group that fought is on guard after it, has no man until one comes in, and keeps the most it was. Its bell is as
    /// it was: whoever was on his way to ring it has his run again.
    #[test]
    fn a_group_made_anew_is_no_more_than_wary_and_its_bell_is_as_it_was() {
        let now = Time::of_clock(10_000);
        let mut watch = Watch::for_test([0, 1]);
        watch.has_bell(Signal::at(Vec3::ZERO, 1));
        watch.group.step(now, GroupEvent::EnemyAbout, &watch.numbers);
        let mut bell = watch.bell().expect("a bell");
        bell.is_run_for_by(0);
        watch.has_bell(bell);
        let anew = watch.begun_anew(watch.as_kept(now), Time::of_clock(90_000));
        assert_eq!(anew.group.alarm(), GroupAlarm::OnGuard(Guard::WARY_FOR_GOOD));
        assert_eq!(anew.group.was_alarmed(), Alarm::Fighting);
        assert_eq!(anew.group.known(0), None);
        assert_eq!(anew.bell(), Some(Signal::at(Vec3::ZERO, 1)));
    }

    /// The rest of a small scare is kept as a span, not as a moment of the match.
    #[test]
    fn a_small_scare_has_as_long_left_as_it_had() {
        let until = |ms| Guard::Wary { until: Until::At(Time::of_clock(ms)) };
        let kept = Group::new([0], until(70_000)).as_kept(Time::of_clock(10_000));
        let mut anew = Group::new([], Guard::Calm);
        anew.goes_on_from(kept, Time::of_clock(200_000));
        assert_eq!(anew.alarm(), GroupAlarm::OnGuard(until(260_000)));
    }

    /// The two men of a group, and what stands with it.
    struct Pair {
        men: [(BotState, PlaceView); 2],
        watch: Watch,
    }

    impl Pair {
        fn on_guard() -> Self {
            let man = |place: Place| {
                let mut state = BotState::default();
                state.stands_guard();
                (state, PlaceView::for_test(place, Side::party(1), Vec3::ZERO))
            };
            Self { men: [0, 1].map(man), watch: Watch::for_test([0, 1]) }
        }

        /// What this man does with his gun after `events` at `s` seconds, and whether he keeps his post.
        fn gets(&mut self, man: Place, s: f32, events: Vec<Event>) -> (Gun, bool) {
            let (state, me) = &mut self.men[man];
            state.goes_through(events, Time::of_clock((s * 1000.0) as u32), me, &mut self.watch);
            (state.gun(), keeps_post(state))
        }

        fn hears(&mut self, man: Place) -> Vec<Place> {
            let had = self.men[man].0.catches_up(&self.watch, &Blasts::default());
            self.watch.called_since(had.calls, man).map(|said| said.by).collect()
        }
    }

    fn keeps_post(state: &BotState) -> bool {
        state.keeps(Some(&Duty::Post(Post { at: Vec3::ZERO, looks: Vec::new(), pace: None, pose: None, seat: None }))).is_some()
    }

    const ENEMY: Event = Event::Enemy(Where::At(Vec3::new(20.0, 0.0, 0.0)));

    /// He has two seconds in which his gun comes up, a fight that ends 8 s after he saw the enemy, and a search of a time of his own, 25 to
    /// 40 s, for which he leaves his post only if his group has him go.
    #[test]
    fn a_man_leaves_his_post_for_an_enemy_and_is_back_at_it_after_the_search() {
        let mut pair = Pair::on_guard();
        assert_eq!(pair.gets(0, 1.0, vec![]), (Gun::Down, true));
        assert_eq!(pair.gets(0, 2.0, vec![ENEMY]), (Gun::ComesUp, false));
        assert_eq!(pair.gets(0, 3.9, vec![]), (Gun::ComesUp, false));
        assert_eq!(pair.gets(0, 4.0, vec![]), (Gun::Free, false));
        assert_eq!(pair.gets(0, 13.0, vec![]), (Gun::Free, true));
        pair.men[0].0.goes_out(Some(Goes::ToTheTrouble));
        assert_eq!(pair.gets(0, 34.9, vec![]), (Gun::Free, false));
        assert_eq!(pair.gets(0, 50.0, vec![]), (Gun::Down, true));
    }

    /// The other man has called from afar, and he goes to help him.
    #[test]
    fn a_helper_who_sees_an_enemy_at_the_camp_calls_everybody() {
        for (away_m, goes) in [(33.0, Goes::ToTheTrouble), (35.0, Goes::ToHimWhoCalled { reach_m: 60.0 })] {
            let mut pair = Pair::on_guard();
            let call = Call::Trouble(Trouble { news: News::Enemy, at: Where::At(Vec3::new(60.0, 0.0, 0.0)) });
            let called = GroupEvent::CalledFromAfar { by: 1, reach_m: 60.0, call };
            pair.watch.group.step(Time::of_clock(1_000), called, &pair.watch.numbers);
            pair.men[0].0.post = Some(Vec3::ZERO);
            pair.men[0].0.goes_out(Some(pair.watch.group.goes()));
            pair.men[0].1.feet = Vec3::new(away_m, 0.0, 0.0);
            pair.gets(0, 2.0, vec![ENEMY]);
            pair.gets(0, 4.0, vec![]);
            assert_eq!(pair.watch.group.goes(), goes, "{away_m} m from his post");
        }
    }

    /// He has looked at the only place, and the camp gives him another post meanwhile.
    #[test]
    fn a_man_is_on_the_radio_until_he_is_back_where_he_came_from() {
        let mut pair = Pair::on_guard();
        assert!(pair.hears(1).is_empty(), "he has news of nothing yet");
        let place = Vec3::new(40.0, 0.0, 0.0);
        pair.men[0].0.post = Some(Vec3::ZERO);
        pair.men[0].0.send_by_radio(vec![place], Time::of_clock(60_000), Time::of_clock(1_000));
        pair.men[0].0.sent = None;
        pair.men[0].1.feet = place;
        pair.gets(0, 1.0, vec![]);
        pair.gets(0, 10.0, vec![Event::Arrived]);
        pair.gets(0, 30.0, vec![]);
        assert_eq!(pair.hears(1), [0, 0], "he goes, and has found nothing");
        pair.men[0].0.post = Some(place);
        for (away_m, is_out) in [(40.0, true), (35.0, true), (33.0, false)] {
            pair.men[0].1.feet = Vec3::new(away_m, 0.0, 0.0);
            pair.gets(0, 31.0, vec![]);
            assert_eq!(pair.men[0].0.road.is_some(), is_out, "{away_m} m from the post that he left");
        }
    }

    #[test]
    fn a_call_is_heard_once_and_not_by_him_who_made_it() {
        let mut pair = Pair::on_guard();
        pair.gets(0, 2.0, vec![ENEMY]);
        assert!([0, 1].iter().all(|&man| pair.hears(man).is_empty()), "he has not told yet");
        pair.gets(0, 4.0, vec![]);
        assert!(pair.hears(0).is_empty());
        assert_eq!(pair.hears(1), [0]);
        assert!(pair.hears(1).is_empty());
    }

    /// Not from under the floor on which it hangs, and not a man who has stopped to fight.
    #[test]
    fn who_runs_to_the_bell_rings_it_when_he_has_been_there_for_a_second() {
        let enemy = Where::At(Vec3::new(50.0, 0.0, 0.0));
        for (up_m, sees_him, rings) in [(0.0, false, Some(enemy)), (3.0, false, None), (0.0, true, None)] {
            let mut pair = Pair::on_guard();
            let bell = pair.men[0].1.feet + Vec3::new(0.0, up_m, 0.0);
            pair.gets(0, 1.0, vec![Event::Bell(enemy)]);
            pair.men[0].0.runs_to_the_bell(Some(bell));
            if sees_him {
                pair.gets(0, 1.0, vec![Event::Enemy(enemy)]);
            }
            let Pair { men: [(man, stands), _], watch } = &mut pair;
            let mut rung_at = |ms: u32| man.rings(stands, Time::of_clock(ms), &watch.numbers);
            assert_eq!([1_000, 1_900, 2_000].map(&mut rung_at), [None, None, rings], "{up_m} m over him, sees the enemy: {sees_him}");
        }
    }

    /// He listens, and then a mate calls out and dies. To the man in his next life both are over, and what comes after them is news.
    #[test]
    fn a_man_who_comes_in_has_no_news_of_what_was_before() {
        let mut pair = Pair::on_guard();
        assert!(pair.hears(1).is_empty());
        pair.gets(0, 2.0, vec![ENEMY]);
        pair.gets(0, 4.0, vec![]);
        pair.watch.falls(Fallen { whose: Whose::ItsOwn, man: 0, at: Vec3::ZERO, by: None, quiet: fallen::QuietKind::Melee }, 5_000, Shot::Quiet);
        pair.men[1].0.new_life(&Life { kit: 0 });
        assert_eq!(pair.men[1].0.catches_up(&pair.watch, &Blasts::default()), CaughtUp { calls: 1, fallen: 1, bell: false, blasts: Heard::default() });
        pair.watch.falls(Fallen { whose: Whose::ItsOwn, man: 0, at: Vec3::ZERO, by: None, quiet: fallen::QuietKind::Melee }, 6_000, Shot::Quiet);
        assert_eq!(pair.men[1].0.catches_up(&pair.watch, &Blasts::default()), CaughtUp { calls: 1, fallen: 1, bell: false, blasts: Heard::default() });
        assert_eq!(pair.men[1].0.catches_up(&pair.watch, &Blasts::default()), CaughtUp { calls: 1, fallen: 2, bell: false, blasts: Heard::default() });
    }

    #[test]
    fn a_man_with_no_gun_to_be_seen_does_not_fire_nor_fight_and_one_aside_has_no_alarm() {
        let mut bot = BotState::default();
        bot.sees_gun(false);
        assert_eq!((bot.gun(), bot.fights()), (Gun::Down, false));
        bot.goes_with_the_players(Ease::resting(Duration::from_secs(1)));
        bot.players_fight(true);
        assert_eq!(bot.gun(), Gun::Down);
        bot.stands_aside();
        assert_eq!((bot.gun(), bot.level(), bot.errand().is_none(), keeps_post(&bot)), (Gun::Down, None, true, true));
    }

    #[test]
    fn a_man_whose_duty_keeps_him_out_of_fights_has_his_gun_down_whatever_the_players_do() {
        let lead = |in_a_fight| Duty::Lead(Lead { way: Vec::new(), how: How::Cover, in_a_fight, keeps: Keeps::default(), told: Told::ToCome });
        let mut man = BotState::default();
        man.goes_with_the_players(Ease::resting(Duration::from_secs(10)));
        man.is_of(Kind { fires_with_players: true, ..Kind::ANY_MAN });
        man.players_fight(true);
        for (duty, gun) in [(Some(lead(InAFight::KeepsOut)), Gun::Down), (Some(lead(InAFight::Joins)), Gun::Free), (None, Gun::Free)] {
            man.takes_up(duty.as_ref());
            assert_eq!(man.gun(), gun, "{duty:?}");
        }
    }

    #[test]
    fn a_bot_of_no_group_fires_when_it_can_and_its_post_is_its_own() {
        let bot = BotState::default();
        assert_eq!((bot.gun(), keeps_post(&bot)), (Gun::Free, true));
    }

    #[test]
    fn what_goes_off_is_to_him_a_loud_gun_wherever_it_is_and_near_or_far_by_where() {
        let s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        // z = 30 clears the test field's wall at x = 40 (z = 0..25).
        let me = PlaceView::for_test(0, Side::party(1), Vec3::new(0.0, 0.0, 30.0));
        let due = Due { now: 1_100, view: &s.view, me: &me, tactics: &s.tactics, tuning: &Tuning::default() };
        for (away_m, kind) in [(20.0, Some(SignKind::NearBang)), (70.0, Some(SignKind::FarBang)), (100.0, None)] {
            let at = Vec3::new(away_m, 0.0, 30.0);
            let sign = sign_of_blast(&due, &Blast { at, time: 1_000, by: None });
            assert_eq!(sign.map(|s| (s.kind, s.at)), kind.map(|k| (k, Where::At(at))));
        }
        // Behind the x = 40 wall at z = 0, a 55 m blast exceeds the occluded cap (75 * 0.65 = 48.75 m).
        let walled_me = PlaceView::for_test(0, Side::party(1), Vec3::ZERO);
        let walled_due = Due { now: 1_100, view: &s.view, me: &walled_me, tactics: &s.tactics, tuning: &Tuning::default() };
        assert_eq!(sign_of_blast(&walled_due, &Blast { at: Vec3::new(55.0, 0.0, 0.0), time: 1_000, by: None }), None);
    }

    #[test]
    fn a_man_hears_once_what_goes_off_and_nothing_of_what_went_off_before_he_listened() {
        let blast = |time| Blast { at: Vec3::ZERO, time, by: None };
        let mut pair = Pair::on_guard();
        let mut blasts = Blasts::default();
        blasts.push(blast(1_000));
        let mut hears = |blasts: &Blasts| {
            let had = pair.men[0].0.catches_up(&pair.watch, blasts);
            let mut since = had.blasts;
            since.take(blasts).iter().map(|blast| blast.time).collect::<Vec<_>>()
        };
        assert_eq!(hears(&blasts), Vec::<u32>::new());
        blasts.push(blast(2_000));
        assert_eq!(hears(&blasts), [2_000]);
        assert_eq!(hears(&blasts), Vec::<u32>::new());
    }

    /// A rifle 65 m away, past the wall, whose shooter looks so many metres beside the man; one behind the wall, and one just near enough to be
    /// near wherever it is aimed. The man takes each for 6 m farther to the side than it is.
    #[test]
    fn a_shot_from_far_away_that_passes_close_by_was_meant_for_him() {
        let stands = Vec3::new(10.0, 0.0, 32.0);
        for (from, beside_m, kind) in [
            (Vec3::new(69.9, 0.0, 32.0), 14.0, SignKind::NearBang),
            (Vec3::new(75.0, 0.0, 32.0), 0.0, SignKind::ShotAt),
            (Vec3::new(75.0, 0.0, 32.0), 7.0, SignKind::ShotAt),
            (Vec3::new(75.0, 0.0, 32.0), 14.0, SignKind::FarBang),
            (Vec3::new(75.0, 0.0, 10.0), 0.0, SignKind::FarBang),
        ] {
            let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
            s.bot(0, 0, stands);
            s.human(1, 1, from).yaw = yaw_to(from, stands + Vec3::new(0.0, 0.0, beside_m));
            s.view.sounds.push(Sound { from: 1, kind: SoundKind::Shot, at: from, time: 1_000, reach_m: Some(240.0) });
            let due = Due { now: 1_100, view: &s.view, me: &s.view.places[0], tactics: &s.tactics, tuning: &Tuning::default() };
            let made_out = from + Vec3::new(0.0, 0.0, 6.0);
            let percept = Percept { who: 1, at: made_out, error_m: 2.0, source: Source::Heard, time: 1_000, busy: false };
            let sign = sign_of(&due, &percept);
            assert_eq!(sign.kind, kind, "{beside_m} m beside him, from {from:?}");
            match sign.at {
                Where::Towards(Bearing(yaw)) => assert!(kind == SignKind::ShotAt && (yaw - yaw_to(stands, made_out)).abs() < 1e-3),
                Where::At(at) => assert!(kind != SignKind::ShotAt && at == made_out),
            }
        }
    }

    #[test]
    fn env_change_is_checked_once_by_first_unalarmed_guard_and_allies_ignored() {
        let mut s = Scenario::field(Mode::Mission);
        let me = s.bot(0, 0, Vec3::ZERO);
        me.yaw = 0.0;
        let foe_side = Side::party(1);
        let scope = me.scope();
        let own_side = me.side;
        let tuning = Tuning::default();
        let mut states = crate::v026g::bots::side_states::SideStates::new(
            &[(scope, true)],
            crate::v026g::bots::tuning::CrewTunings::new(Arc::new(tuning.clone())),
        );
        let state = states.of_mut(scope);
        state.features.alert = Some(Watch::for_test([0, 1]));
        let mut bot = Bot::new(0, 0, own_side, None, &tuning);
        bot.features.alert.stands_guard();
        let due = Due { now: 1_000, view: &s.view, me: &s.view.places[0], tactics: &s.tactics, tuning: &tuning };
        let lamp_change = super::super::super::view::EnvChange { id: 0x1000_0001, at: Vec3::new(0.0, 1.5, 10.0), by_side: Some(foe_side) };
        let own_change = super::super::super::view::EnvChange { id: 0x1000_0002, at: Vec3::new(0.0, 1.5, 8.0), by_side: Some(own_side) };
        stage(&due, &mut bot, state, &[], &[own_change, lamp_change]);
        assert_eq!(bot.features.alert.level(), Some(Alert::Looking), "first guard seeing darkened lamp must investigate");
        assert!(state.features.alert.as_ref().unwrap().seen_changes.contains(&lamp_change.id));
        assert!(!state.features.alert.as_ref().unwrap().seen_changes.contains(&own_change.id), "allied change ignored");
        // Second guard seeing the same acknowledged change stays Calm.
        let mut bot2 = Bot::new(1, 0, own_side, None, &tuning);
        bot2.features.alert.stands_guard();
        stage(&due, &mut bot2, state, &[], &[lamp_change]);
        assert_eq!(bot2.features.alert.level(), Some(Alert::Calm), "already-acknowledged change must not re-alert");
    }
}
