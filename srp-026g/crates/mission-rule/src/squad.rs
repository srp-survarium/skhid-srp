//! The squad: the players of a mission, and what the rule keeps of each of them beside the game's own life
//! and death. A player who is hit dead falls instead of dying, if a mate stands and somebody has a medkit: he
//! lies until a mate has helped him up, and dies if nobody does in time.
//!
//! [`State::step_squad`] is the one step of it, once a world step, from what every game has ([`Member`]). The
//! crate counts, times and decides; the game looks, shoots rays and writes its bodies ([`Actions`]). What
//! happens between two steps comes in as it happens ([`State::hit`], [`State::gives_up`]) and is part of the
//! world like the rest, so a game that rolls back has it.
//!
//! Times are the world's, in ms.

use match_place::{PLACES, Place};

use crate::blow::Blow;
use crate::state::State;
use crate::tables::Tables;
use crate::Places;

mod helper;

pub use helper::{Engaged, HelperStep, helper_step, room_probes};

/// How long a fallen player lies before he dies, unless somebody is helping him then.
pub const DOWN_MS: u32 = 30_000;
/// How long a mate holds the use key to help him up.
pub const HELP_MS: u32 = 5_000;
/// The medicines that a help takes one of, by their ids in the game's dictionary: the Medikit, the Military, the
/// Science and the Black Market Medkit.
pub const MEDKITS: [u16; 4] = [67, 390, 391, 1196];
/// How near a mate has to stand to help, from feet to feet.
pub const REACH_M: f32 = 1.8;
/// A mate looks at a fallen player if he looks past his middle, this high above his feet at most, at no more
/// than this distance.
const MIDDLE_M: f32 = 1.0;
const PAST_M: f32 = 0.5;
/// The half round a fallen player from which a mate pulls him up by the hand is that of his belly and his feet, as
/// he lies in his clip. Its middle is 61 degrees to the left of the way he faced as he fell (measured on the clip):
/// here as that angle's cosine and sine, to the right.
const PULL_SIDE: (f32, f32) = (0.485, -0.875);

/// One place at a step, as every game has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Member {
    /// No game plays him: not in yet, left, or closed.
    Absent,
    /// Dead by the game's own death; he comes back by its rule.
    Dead,
    Alive(Alive),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alive {
    /// The game's deferred death is set: he was hit dead.
    pub hit_dead: bool,
    pub feet: [f32; 3],
    /// The way his body faces, level: x and z, a unit vector. A fallen player's stays as it was when he fell.
    pub ahead: [f32; 2],
    /// The fallen mate he holds the use key on: seen by him with a clear line, or the one he is helping already, at
    /// whom the rule has turned him. The game's test.
    pub uses: Option<Place>,
    /// Where he helps a mate, nothing stands in the way of pulling that one up and the ground is level: the game's
    /// rays over [`room_probes`].
    pub room: bool,
    /// He has a medkit in a pocket.
    pub medkit: bool,
}

/// Whose medkit a help would take: the fallen player's own first, else the helper's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Medkit {
    /// Neither has one, so no help begins.
    Nobodys,
    TheFallens,
    TheHelpers,
}

/// How a player of the squad is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stance {
    #[default]
    Stands,
    /// Fallen since then.
    Down { since: u32, help: Option<Help> },
    /// Helped, and saved: pulled up since then by the mate at `by`, or getting up alone by a clip that began then.
    /// He counts as standing, and a hit reaches him as any man who stands: one that is deadly fells him anew, or kills
    /// him, by the same rule.
    Rising { since: u32, by: Option<Place> },
    /// The rule has let the game kill him.
    Dying,
}

/// A clip that a fallen player or his helper plays in place of his own. They stand in this order in the standing
/// table of their list of clips, which the content makes (scripts/downed/clips.tsv).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SquadClip {
    Fall,
    /// A loop: it goes on until a mate has helped him, or his time is over.
    Lie,
    /// Up by the helper's hand.
    Pulled,
    Alone,
    /// The end of the lie while a mate helps: its time runs from the key, and it is seen from then or from the end of
    /// the fall, up to the end of the help, in the pose from which `Pulled` goes on.
    Helped,
    /// The helper walks in, kneels and works.
    Kneel,
    /// The helper rises, walks round to the feet and pulls.
    Pull,
}

impl SquadClip {
    pub const ALL: [SquadClip; 7] = [
        SquadClip::Fall,
        SquadClip::Lie,
        SquadClip::Pulled,
        SquadClip::Alone,
        SquadClip::Helped,
        SquadClip::Kneel,
        SquadClip::Pull,
    ];

    /// How long the clip is; of the loop, one round.
    pub const fn ms(self) -> u32 {
        match self {
            SquadClip::Fall => 2_533,
            SquadClip::Lie => 5_967,
            SquadClip::Pulled => 6_633,
            SquadClip::Alone => 3_567,
            SquadClip::Helped | SquadClip::Kneel => 5_400,
            SquadClip::Pull => 6_633,
        }
    }

    /// Where he faces at the clip's end, in degrees to the right of the way his body faces as it plays: the fallen
    /// player's as he fell, the helper's as he kneels.
    pub const fn turn_degrees(self) -> i16 {
        match self {
            SquadClip::Fall | SquadClip::Lie | SquadClip::Helped => -87,
            SquadClip::Pulled => -154,
            SquadClip::Alone => -79,
            SquadClip::Kneel => 0,
            SquadClip::Pull => 136,
        }
    }
}

impl Stance {
    /// The clip that one who is down or getting up plays at the time `now`, and since when. A helper's is not in his
    /// own stance: [`State::clip`].
    fn clip(self, now: u32) -> Option<(SquadClip, u32)> {
        match self {
            // The fall is seen whole, whoever helps meanwhile: the end of the lie is then joined where it has got to.
            Stance::Down { since, .. } if now.saturating_sub(since) < SquadClip::Fall.ms() => {
                Some((SquadClip::Fall, since))
            }
            Stance::Down { help: Some(help), .. } => Some((SquadClip::Helped, help.since)),
            Stance::Down { since, .. } => Some((SquadClip::Lie, since.saturating_add(SquadClip::Fall.ms()))),
            Stance::Rising { since, by } => Some((rise(by), since)),
            Stance::Stands | Stance::Dying => None,
        }
    }
}

/// How one gets up whom the mate at `by` pulls, or nobody.
const fn rise(by: Option<Place>) -> SquadClip {
    match by {
        Some(_) => SquadClip::Pulled,
        None => SquadClip::Alone,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Help {
    pub by: Place,
    pub since: u32,
}

/// What a game does with a player at a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// He falls: his death is not to happen.
    Fall,
    /// The help is done: he begins to get up. The game makes him whole and takes its deferred death back.
    Rise,
    /// He is up.
    Stand,
    /// The death that was put off is to happen.
    Die,
}

/// What the games do after a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Actions {
    acts: [Option<Act>; PLACES as usize],
    /// What each who dies at this step dies of.
    blows: [Option<Blow>; PLACES as usize],
    spent: Places,
}

impl Actions {
    pub fn act(&self, place: Place) -> Option<Act> {
        self.acts[usize::from(place.get())]
    }

    /// The hit that the one at `place` dies of now: his death is to be counted.
    pub fn blow(&self, place: Place) -> Option<Blow> {
        self.blows[usize::from(place.get())]
    }

    /// Whether a medkit is taken from this place's pocket at this step.
    pub fn spends(&self, place: Place) -> bool {
        self.spent.contains(place)
    }
}

/// What the rule keeps of the squad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Squad {
    pub(crate) stances: [Stance; PLACES as usize],
    /// What each would die of: from the hit until he dies of it or begins to get up.
    pub(crate) blows: [Option<Blow>; PLACES as usize],
    /// How often each was helped up in the life he has.
    pub(crate) got_up: [u8; PLACES as usize],
    /// Whom a hit has taken health from since the last step.
    pub(crate) hit: Places,
    /// Who has pressed the key to give up since the last step.
    pub(crate) gave_up: Places,
}

impl Squad {
    pub(crate) const EMPTY: Squad = Squad {
        stances: [Stance::Stands; PLACES as usize],
        blows: [None; PLACES as usize],
        got_up: [0; PLACES as usize],
        hit: Places::NONE,
        gave_up: Places::NONE,
    };

    /// Whatever the player at `place` was is over with the body he had.
    pub(crate) fn forget(&mut self, place: Place) {
        let at = usize::from(place.get());
        self.stances[at] = Stance::Stands;
        self.blows[at] = None;
        self.got_up[at] = 0;
    }
}

impl Squad {
    /// Whether the player at `by`, who is as `helper` says, could help up the one at `fallen` if he looked at him and held
    /// the use key: he is on his feet, the other lies, and he is near him. Whose medkit that would take.
    fn could_help(&self, by: Place, helper: &Alive, fallen: Place, lies: &Alive) -> Option<Medkit> {
        let stance = |place: Place| self.stances[usize::from(place.get())];
        let could = stance(by) == Stance::Stands
            && !matches!(self.engaged(by), Some(Engaged::Pulls { .. }))
            && !helper.hit_dead
            && matches!(stance(fallen), Stance::Down { .. })
            && in_reach(helper.feet, lies.feet);
        let medkit = match (lies.medkit, helper.medkit) {
            (true, _) => Medkit::TheFallens,
            (false, true) => Medkit::TheHelpers,
            (false, false) => Medkit::Nobodys,
        };
        could.then_some(medkit)
    }
}

impl State {
    /// Whether the player at `by` could help up the one at `fallen` if he looked at him and held the use key, and whose
    /// medkit that would take. The step asks the same before it lets him.
    pub fn could_help(&self, by: Place, helper: &Alive, fallen: Place, lies: &Alive) -> Option<Medkit> {
        self.squad.could_help(by, helper, fallen, lies)
    }

    pub fn stance(&self, place: Place) -> Stance {
        self.squad.stances[usize::from(place.get())]
    }

    /// Whoever lives at `place` was hit dead by `blow`. If the rule puts his death off ([`holds`](Self::holds)), nobody has died
    /// yet and nobody has killed: that is so once he dies of it ([`Actions::blow`]).
    pub fn hit_dead(&mut self, place: Place, blow: Blow) {
        self.squad.blows[usize::from(place.get())] = Some(blow);
    }

    /// How often the one who lives at `place` was helped up in this life: which of his falls the next one is.
    pub fn got_up(&self, place: Place) -> u8 {
        self.squad.got_up[usize::from(place.get())]
    }

    /// A hit took health of whoever lives at `place`: it breaks the help that he gives.
    pub fn hit(&mut self, place: Place) {
        self.squad.hit.put(place);
    }

    /// The one who lives at `place` pressed the key to give up.
    pub fn gives_up(&mut self, place: Place) {
        self.squad.gave_up.put(place);
    }

    /// Whether the game holds the body at `place`, so that it neither acts nor dies: one that lies or gets up,
    /// and one hit dead of whom the rule has not decided yet. `hit_dead`: the game's deferred death is set.
    pub fn holds(&self, tables: &Tables, place: Place, hit_dead: bool) -> bool {
        match self.stance(place) {
            Stance::Down { .. } | Stance::Rising { .. } => true,
            Stance::Dying => false,
            Stance::Stands => hit_dead && !tables.bodies().contains(place),
        }
    }

    /// The squad taken on to the time `now`: `members` by their places. The story's bodies are none of it.
    ///
    /// All places are judged from the squad as it is at the start of the step, so their order changes
    /// nothing: two who are hit dead at once, with nobody else standing, both die.
    pub fn step_squad(
        &mut self,
        tables: &Tables,
        now: u32,
        members: &[Member; PLACES as usize],
    ) -> Actions {
        let before = self.squad;
        let player = |place: Place| match members[usize::from(place.get())] {
            Member::Alive(alive) if !tables.bodies().contains(place) => Some(alive),
            Member::Alive(_) | Member::Absent | Member::Dead => None,
        };
        let squad = Picture {
            players: core::array::from_fn(|at| Place::new(at as u8).and_then(player)),
            before,
            // No clock and no key kills where nobody is hurt.
            harmless: self.harmless(),
            now,
        };
        let mut actions = Actions {
            acts: [None; PLACES as usize],
            blows: [None; PLACES as usize],
            spent: Places::NONE,
        };
        for place in (0..PLACES).filter_map(Place::new) {
            let at = usize::from(place.get());
            let Some(alive) = squad.players[at] else {
                self.squad.forget(place);
                continue;
            };
            let (stance, act) = squad.next(place, alive, &mut actions.spent);
            self.squad.stances[at] = stance;
            actions.acts[at] = act;
            match act {
                // Nobody is to die of a blow that he stands after.
                None if stance == Stance::Stands => self.squad.blows[at] = None,
                None | Some(Act::Fall) => {}
                Some(Act::Rise) => self.squad.blows[at] = None,
                Some(Act::Stand) => {}
                Some(Act::Die) => actions.blows[at] = self.squad.blows[at].take(),
            }
            // The help has saved him once he is up, or felled anew on his way up: his next fall is another one.
            let was_helped = matches!(before.stances[at], Stance::Rising { .. });
            if was_helped && matches!(act, Some(Act::Stand | Act::Fall)) {
                self.squad.got_up[at] = self.squad.got_up[at].wrapping_add(1);
            }
        }
        self.squad.break_off(&squad.players, now);
        self.squad.hit = Places::NONE;
        self.squad.gave_up = Places::NONE;
        actions
    }
}

/// The squad as a step finds it.
struct Picture {
    players: [Option<Alive>; PLACES as usize],
    before: Squad,
    harmless: bool,
    now: u32,
}

impl Picture {
    /// What the player at `place` is after the step, and what the games do with him.
    fn next(&self, place: Place, alive: Alive, spent: &mut Places) -> (Stance, Option<Act>) {
        let gave_up = self.before.gave_up.contains(place) && !self.harmless;
        match self.before.stances[usize::from(place.get())] {
            // Hit dead on his feet, or on his way up to them.
            Stance::Stands | Stance::Rising { .. } if alive.hit_dead => {
                if !gave_up && self.may_fall(place) {
                    (Stance::Down { since: self.now, help: None }, Some(Act::Fall))
                } else {
                    (Stance::Dying, Some(Act::Die))
                }
            }
            Stance::Stands => (Stance::Stands, None),
            Stance::Down { .. } if gave_up => (Stance::Dying, Some(Act::Die)),
            Stance::Down { since, help } => self.lying(place, since, help, spent),
            Stance::Rising { since, by } if self.now.saturating_sub(since) >= rise(by).ms() => {
                (Stance::Stands, Some(Act::Stand))
            }
            rising @ Stance::Rising { .. } => (rising, None),
            // The game has not killed him yet, unless it has let go of the death itself.
            Stance::Dying if alive.hit_dead => (Stance::Dying, None),
            Stance::Dying => (Stance::Stands, None),
        }
    }

    /// A fallen player's step: the help goes on, begins or breaks off, and his time runs.
    fn lying(&self, fallen: Place, since: u32, help: Option<Help>, spent: &mut Places) -> (Stance, Option<Act>) {
        if let Some((help, medkit)) = help.and_then(|help| Some((help, self.helps(help.by, fallen)?))) {
            if self.now.saturating_sub(help.since) < HELP_MS {
                return (Stance::Down { since, help: Some(help) }, None);
            }
            let whose = match medkit {
                Medkit::Nobodys => None,
                Medkit::TheFallens => Some(fallen),
                Medkit::TheHelpers => Some(help.by),
            };
            if let Some(whose) = whose {
                spent.put(whose);
                let by = self.pulls(help.by, fallen).then_some(help.by);
                return (Stance::Rising { since: self.now, by }, Some(Act::Rise));
            }
        }
        // No help runs: another who holds the key begins one, also in the step in which the last one broke off.
        let next = (0..PLACES)
            .filter_map(Place::new)
            .find(|&by| self.helps(by, fallen).is_some_and(|medkit| medkit != Medkit::Nobodys))
            .map(|by| Help { by, since: self.now });
        let late = self.now.saturating_sub(since) >= DOWN_MS && !self.harmless;
        match next {
            None if late => (Stance::Dying, Some(Act::Die)),
            help => (Stance::Down { since, help }, None),
        }
    }

    /// Whether the mate at `by` is where he can pull the one at `fallen` up by the hand, with room for it: else that
    /// one gets up alone.
    fn pulls(&self, by: Place, fallen: Place) -> bool {
        let there = |place: Place| self.players[usize::from(place.get())].as_ref();
        there(by).zip(there(fallen)).is_some_and(|(helper, lies)| helper.room && on_pull_side(lies, helper.feet))
    }

    /// Whether a player who is hit dead falls: another stands, and somebody of the squad has a medkit.
    fn may_fall(&self, fallen: Place) -> bool {
        let another = (0..PLACES)
            .filter_map(Place::new)
            .any(|place| place != fallen && self.stands(place).is_some());
        another && self.players.iter().flatten().any(|alive| alive.medkit)
    }

    /// The player at `place` if he stands: alive, not hit dead, and on his feet or getting up.
    fn stands(&self, place: Place) -> Option<Alive> {
        let at = usize::from(place.get());
        let player = self.players[at];
        match self.before.stances[at] {
            Stance::Stands | Stance::Rising { .. } => player.filter(|alive| !alive.hit_dead),
            Stance::Down { .. } | Stance::Dying => None,
        }
    }

    /// Whose medkit the player at `by` helps the one at `fallen` with at this step; none if he does not.
    fn helps(&self, by: Place, fallen: Place) -> Option<Medkit> {
        let there = |place: Place| self.players[usize::from(place.get())].as_ref();
        let (helper, lies) = there(by).zip(there(fallen))?;
        let does = helper.uses == Some(fallen) && !self.before.hit.contains(by);
        self.before.could_help(by, helper, fallen, lies).filter(|_| does)
    }
}

/// Whether one whose feet are here can help one whose feet are there.
pub fn in_reach(one: [f32; 3], other: [f32; 3]) -> bool {
    let squared: f32 = one.iter().zip(other).map(|(a, b)| (a - b) * (a - b)).sum();
    squared <= REACH_M * REACH_M
}

/// Whether one whose feet are here stands on the side of the fallen `lies` from which he is pulled up: not behind
/// his back and not beyond his head.
fn on_pull_side(lies: &Alive, feet: [f32; 3]) -> bool {
    let [x, z] = lies.ahead;
    let (cos, sin) = PULL_SIDE;
    // To the right of the way (x, z) is (z, -x).
    let side = [cos * x + sin * z, cos * z - sin * x];
    side[0] * (feet[0] - lies.feet[0]) + side[1] * (feet[2] - lies.feet[2]) > 0.0
}

/// How far, squared, the view from `eye` along `look`, a unit vector, goes past the middle of a fallen player whose
/// feet are at `feet`: the line from there to [`MIDDLE_M`] above. None: he does not look at him.
pub fn looks_past(eye: [f32; 3], look: [f32; 3], feet: [f32; 3]) -> Option<f32> {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let from_feet = [eye[0] - feet[0], eye[1] - feet[1], eye[2] - feet[2]];
    let (rise, ahead) = (look[1], dot(from_feet, look));
    // The two lines' nearest points: `height` up the body, `far` along the view.
    let slant = 1.0 - rise * rise;
    let height = if slant > 1e-4 { (from_feet[1] - rise * ahead) / slant } else { 0.0 };
    let height = height.clamp(0.0, MIDDLE_M);
    let far = height * rise - ahead;
    if far <= 0.0 {
        return None;
    }
    let apart: [f32; 3] = core::array::from_fn(|at| from_feet[at] + far * look[at] - if at == 1 { height } else { 0.0 });
    Some(dot(apart, apart)).filter(|&past| past <= PAST_M * PAST_M)
}

#[cfg(test)]
mod tests;
