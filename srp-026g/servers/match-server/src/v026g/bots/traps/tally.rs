use super::habit::{Ended, Refusal, Why};

/// Every log note of the habit starts so ("trap: plans ...", "trap: puts ...", "trap: gave up ..."): made from what the bot
/// already decided, they leave the bench's decision digest as it was (`tests/tallies/decisions.rs`, as `nav_log::PREFIX`).
pub(crate) const PREFIX: &str = "trap: ";
use crate::v026g::bots::plays::PlayKind;

/// [S3] A bot's trap line (its text begins with [`PREFIX`]) as a log-only note ([`crate::v026g::bots::NoteKind::Log`]).
pub(crate) fn note(place: usize, time: u32, text: String) -> crate::v026g::bots::Note {
    crate::v026g::bots::Note::log(place, time, text)
}

/// Why one of the eight candidate spots round the bot was refused ([`super::choose`]), in the order it is tested.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Candidate {
    /// Not level, no room to stand, a lip, a fall near, or not open all round (`good_floor`).
    Floor,
    /// No look of the pose lands there (the landing rule).
    NoLook,
    /// In a spawn area.
    Spawn,
    /// An own trap within `near_own_m`.
    Own,
    /// On its own route ahead (`lateral_m`).
    Route,
    /// On its own body.
    Body,
    /// A mate there now, in 2 s or in 4 s.
    Friend,
    /// No enemy human's lane cell within 6 m at all (presence 0).
    NoLane,
    /// Some lane presence, but the score under `min_score`.
    LowScore,
    /// Too close to a base container or battery spawner.
    Objective,
    /// [carrier ways] On a way home the team's carriers keep ([`super::on_carrier_way`]).
    CarrierWay,
    /// [own way out] Its placer would be shut in by it ([`super::shuts_placer_in`]).
    ShutsIn,
}

impl Candidate {
    pub(super) const ALL: [Self; 12] = [
        Self::Floor,
        Self::NoLook,
        Self::Spawn,
        Self::Own,
        Self::Route,
        Self::Body,
        Self::Friend,
        Self::NoLane,
        Self::LowScore,
        Self::Objective,
        Self::CarrierWay,
        Self::ShutsIn,
    ];

    pub(super) const fn index(self) -> usize {
        match self {
            Self::Floor => 0,
            Self::NoLook => 1,
            Self::Spawn => 2,
            Self::Own => 3,
            Self::Route => 4,
            Self::Body => 5,
            Self::Friend => 6,
            Self::NoLane => 7,
            Self::LowScore => 8,
            Self::Objective => 9,
            Self::CarrierWay => 10,
            Self::ShutsIn => 11,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Floor => "floor",
            Self::NoLook => "no look",
            Self::Spawn => "spawn area",
            Self::Own => "own trap near",
            Self::Route => "on its route",
            Self::Body => "its body",
            Self::Friend => "a mate",
            Self::NoLane => "no enemy lane",
            Self::LowScore => "score too low",
            Self::Objective => "container or spawner",
            Self::CarrierWay => "a carrier's way home",
            Self::ShutsIn => "shuts its placer in",
        }
    }
}

/// Which part of the enemy-near gate stopped a think ([`super::Refusal::Enemy`]), the first that holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EnemyNear {
    /// An enemy seen now.
    Seen,
    /// An enemy sensed within `enemy_quiet_s`.
    Sensed,
    /// An enemy known within `enemy_near_m`.
    Known,
}

impl EnemyNear {
    const ALL: [Self; 3] = [Self::Seen, Self::Sensed, Self::Known];

    const fn index(self) -> usize {
        match self {
            Self::Seen => 0,
            Self::Sensed => 1,
            Self::Known => 2,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Seen => "seen",
            Self::Sensed => "sensed lately",
            Self::Known => "known near",
        }
    }
}

/// The gate's refusals past the cheap part, by reason ([`super::gate`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gate {
    Play,
    Carrying,
    Health,
    Enemy,
    Hit,
    Reloading,
    Jump,
    CrewCap,
}

impl Gate {
    const ALL: [Self; 8] = [
        Self::Play,
        Self::Carrying,
        Self::Health,
        Self::Enemy,
        Self::Hit,
        Self::Reloading,
        Self::Jump,
        Self::CrewCap,
    ];

    const fn index(self) -> usize {
        match self {
            Self::Play => 0,
            Self::Carrying => 1,
            Self::Health => 2,
            Self::Enemy => 3,
            Self::Hit => 4,
            Self::Reloading => 5,
            Self::Jump => 6,
            Self::CrewCap => 7,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Play => "an urgent play",
            Self::Carrying => "carrying",
            Self::Health => "health",
            Self::Enemy => "an enemy near",
            Self::Hit => "hit lately",
            Self::Reloading => "reloading",
            Self::Jump => "a jump ahead",
            Self::CrewCap => "the crew's cap",
        }
    }

    /// The gate reason of a refusal; `None` for the cheap part's (no trap, life spent, busy), counted apart.
    fn of(refusal: Refusal) -> Option<Self> {
        match refusal {
            Refusal::Play(_) => Some(Self::Play),
            Refusal::Carrying => Some(Self::Carrying),
            Refusal::Health => Some(Self::Health),
            Refusal::Enemy => Some(Self::Enemy),
            Refusal::Hit => Some(Self::Hit),
            Refusal::Reloading => Some(Self::Reloading),
            Refusal::Jump => Some(Self::Jump),
            Refusal::CrewCap => Some(Self::CrewCap),
            Refusal::NoTrap | Refusal::LifeSpent | Refusal::Busy | Refusal::Skill => None,
        }
    }
}

/// One bot's counts (or a team's sum).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Tally {
    /// Thinks of a bot with a trap left: the cheap part's refusals (`life spent`, `busy`) and the thinks that went on.
    spent: u32,
    busy: u32,
    /// [fix-team 5 T8] Thinks of a life its skill gives no traps of its own.
    skill: u32,
    thinks: u32,
    gate: [u32; 8],
    enemy: [u32; 3],
    /// The urgent plays that stopped a think, by play.
    plays: Vec<(PlayKind, u32)>,
    chance: u32,
    /// Thinks of a bot that stays where it is, every player being alone.
    stayer: u32,
    no_look: u32,
    waited_wish: u32,
    waited_pass: u32,
    searched: u32,
    no_spot: u32,
    /// Every refused candidate of the searches, by [`Candidate`].
    candidates: [u32; Candidate::ALL.len()],
    planned: u32,
    pressed: u32,
    /// Presses whose head ray met no floor (nothing put down).
    pressed_air: u32,
    called_away: u32,
    /// Looks given up, by the last [`Why`] ([`Why::index`]), and with nothing to name.
    gave_up: [u32; Why::ALL.len()],
    gave_up_unjudged: u32,
}

impl Tally {
    /// A think stopped by the cheap part ([`super::Habit::may_plan`]): only `life spent` and `busy` are counted (a bot
    /// with no trap or with the habit off has nothing to count).
    pub(super) fn may_not(&mut self, refusal: Refusal) {
        match refusal {
            Refusal::LifeSpent => self.spent += 1,
            Refusal::Busy => self.busy += 1,
            Refusal::Skill => self.skill += 1,
            _ => {}
        }
    }

    pub(super) fn think(&mut self) {
        self.thinks += 1;
    }

    pub(super) fn refused(&mut self, refusal: Refusal, enemy: Option<EnemyNear>) {
        let Some(gate) = Gate::of(refusal) else {
            return;
        };
        self.gate[gate.index()] += 1;
        if let (Gate::Enemy, Some(near)) = (gate, enemy) {
            self.enemy[near.index()] += 1;
        }
        if let Refusal::Play(play) = refusal {
            match self.plays.iter_mut().find(|(p, _)| *p == play) {
                Some((_, n)) => *n += 1,
                None => self.plays.push((play, 1)),
            }
        }
    }

    pub(super) fn stays(&mut self) {
        self.stayer += 1;
    }

    pub(super) fn chance(&mut self) {
        self.chance += 1;
    }

    pub(super) fn jump(&mut self) {
        self.gate[Gate::Jump.index()] += 1;
    }

    pub(super) fn no_look(&mut self) {
        self.no_look += 1;
    }

    pub(super) fn waited_wish(&mut self) {
        self.waited_wish += 1;
    }

    pub(super) fn waited_pass(&mut self) {
        self.waited_pass += 1;
    }

    /// A search ran ([`super::choose`]): its refused candidates, and whether it found a spot.
    pub(super) fn searched(&mut self, refused: &[u32; Candidate::ALL.len()], found: bool) {
        self.searched += 1;
        for (sum, n) in self.candidates.iter_mut().zip(refused) {
            *sum += n;
        }
        if !found {
            self.no_spot += 1;
        }
    }

    pub(super) fn planned(&mut self) {
        self.planned += 1;
    }

    /// A look ended: let go of (on a floor or in the air), called away, or given up.
    pub(super) fn ended(&mut self, ended: Ended, landed: bool) {
        match ended {
            Ended::Placed if landed => self.pressed += 1,
            Ended::Placed => self.pressed_air += 1,
            Ended::CalledAway => self.called_away += 1,
            Ended::GaveUp(Some(why)) => self.gave_up[why.index()] += 1,
            Ended::GaveUp(None) => self.gave_up_unjudged += 1,
        }
    }

    pub(super) fn add(&mut self, other: &Self) {
        self.spent += other.spent;
        self.busy += other.busy;
        self.skill += other.skill;
        self.thinks += other.thinks;
        for (a, b) in self.gate.iter_mut().zip(&other.gate) {
            *a += b;
        }
        for (a, b) in self.enemy.iter_mut().zip(&other.enemy) {
            *a += b;
        }
        for &(play, n) in &other.plays {
            match self.plays.iter_mut().find(|(p, _)| *p == play) {
                Some((_, m)) => *m += n,
                None => self.plays.push((play, n)),
            }
        }
        self.chance += other.chance;
        self.no_look += other.no_look;
        self.stayer += other.stayer;
        self.waited_wish += other.waited_wish;
        self.waited_pass += other.waited_pass;
        self.searched += other.searched;
        self.no_spot += other.no_spot;
        for (a, b) in self.candidates.iter_mut().zip(&other.candidates) {
            *a += b;
        }
        self.planned += other.planned;
        self.pressed += other.pressed;
        self.pressed_air += other.pressed_air;
        self.called_away += other.called_away;
        for (a, b) in self.gave_up.iter_mut().zip(&other.gave_up) {
            *a += b;
        }
        self.gave_up_unjudged += other.gave_up_unjudged;
    }

    /// The log text of the counts.
    pub(super) fn line(&self) -> String {
        let gate = Gate::ALL
            .iter()
            .map(|g| format!("{} {}", g.name(), self.gate[g.index()]))
            .collect::<Vec<_>>()
            .join(", ");
        let enemy = EnemyNear::ALL
            .iter()
            .map(|e| format!("{} {}", e.name(), self.enemy[e.index()]))
            .collect::<Vec<_>>()
            .join(", ");
        let mut plays = self.plays.clone();
        plays.sort_by_key(|(p, n)| (std::cmp::Reverse(*n), format!("{p:?}")));
        let plays = plays.iter().map(|(p, n)| format!("{p:?} {n}")).collect::<Vec<_>>().join(", ");
        let candidates = Candidate::ALL
            .iter()
            .map(|c| format!("{} {}", c.name(), self.candidates[c.index()]))
            .collect::<Vec<_>>()
            .join(", ");
        let gave_up = Why::ALL
            .iter()
            .map(|w| format!("{} {}", w.name(), self.gave_up[w.index()]))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "life spent {}, busy {}, not by skill {}; thinks {}: refused by {gate} (the enemy: {enemy}; the plays: {plays}); \
                 the chance {}, a stayer {}, no look {}, waited for a wished spot {}, waited for the pass {}; searched {}, no spot {} \
                 (candidates refused: {candidates}); planned {}; pressed {} (in the air {}), called away {}, gave up {} \
                 ({gave_up}, unjudged {})",
            self.spent,
            self.busy,
            self.skill,
            self.thinks,
            self.chance,
            self.stayer,
            self.no_look,
            self.waited_wish,
            self.waited_pass,
            self.searched,
            self.no_spot,
            self.planned,
            self.pressed,
            self.pressed_air,
            self.called_away,
            self.gave_up.iter().sum::<u32>() + self.gave_up_unjudged,
            self.gave_up_unjudged,
        )
    }
}
