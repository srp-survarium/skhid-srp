//! What the bots of a match keep by side ([`SideState`]: what they know of their enemies, their orders, when their commander
//! runs) and by crew ([`CrewState`]: their tuning, the difficulty dial, the score's part of the skill, the memory of bad ground),
//! for any number of sides, in one owner ([`SideStates`]). A state is one [`Scope`]'s: it is reached by its [`SideSlot`], a crew's by
//! the side's [`Crew`]. The bots themselves of one scope: [`ScopeBots`].

mod scope_bots;

use std::sync::Arc;

use super::alert::ManSkill;
use super::cheats::CheatClock;
use super::commander::{CommanderClock, Wake};
use super::features::SideFeatures;
use super::know::TeamKnowledge;
use super::objective::DialReads;
use super::score_skill::ScoreSkill;
use super::side::{Crew, MatchShape, Part, Relations, Scope, Side, TEAMS};
use super::signals::{LifeSkill, MatchSignals, Mods, Skill};
use super::stuck::CrewGround;
use super::team;
use super::tuning::{BotTier, CrewTunings, LaneSource, Tuning};

pub(super) use scope_bots::{ScopeBots, scope_bots};

/// The place of a side's state in its match's [`SideStates`]. Only `SideStates` makes one, so it is always in range. Slots compare in
/// slot order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct SideSlot(usize);

/// What the bots of one scope share: what they know of their enemies, their orders, when their commander runs.
#[derive(Debug)]
pub(super) struct SideState {
    /// Whose it is.
    pub(super) scope: Scope,
    /// The crew its bots are of.
    pub(super) crew: Crew,
    /// What the side knows of the match. A lone side has all of it too: the parts only a team's stages write stay empty
    /// (`bots/ARCHITECTURE.md`, "Each side's state").
    pub(super) knowledge: TeamKnowledge,
    pub(super) mods: Mods,
    pub(super) signals: MatchSignals,
    /// When each cheat last spoke. None: the side gets no cheat percept (one without a base).
    pub(super) cheats: Option<CheatClock>,
    /// Whose lanes its trap habit reads: the humans' for a team until its commander sees no enemy human in the match
    /// (`commander/trap_lanes.rs`), every enemy's for a lone side.
    pub(super) trap_lanes: LaneSource,
    /// When its commander ran and runs next (`commander/clock.rs`).
    pub(super) clock: CommanderClock,
    /// What each feature keeps of the side ([`super::features`]).
    pub(super) features: SideFeatures,
    /// [fix-team 2 `commit.hold_started`] Its bots' held plays an interrupter suspended (`team::Commit::Resumes`): one a bot
    /// at most, kept while the bot's play is the interrupter's (`team::INTERRUPT_REASON`), gone with the bot's life.
    pub(super) suspended: Vec<team::Suspended>,
}

impl SideState {
    /// A scope's at the match's start, its bots of `crew`, which plays by `tuning`.
    fn new(scope: Scope, crew: Crew, tuning: &Tuning) -> Self {
        let side = scope.side();
        Self {
            scope,
            crew,
            knowledge: TeamKnowledge::of(scope, tuning),
            mods: Mods::default(),
            signals: MatchSignals::default(),
            cheats: side.has_base().then(CheatClock::default),
            trap_lanes: LaneSource::of(side, true),
            clock: CommanderClock::default(),
            features: SideFeatures::default(),
            suspended: Vec::new(),
        }
    }

    /// The side its bots play for.
    pub(super) fn side(&self) -> Side {
        self.scope.side()
    }

    /// Everyone was put at a spawn point for a new round: what the side knew of where the others were and what they held is about bodies that
    /// are no longer there, and its joint moves are over. Its traps stand in the world, and what it goes by of the players themselves stays:
    /// so do its crew's skill and what it learned of the map's ground (`CrewState`).
    pub(super) fn round_began(&mut self) {
        let Self {
            scope: _,
            crew: _,
            knowledge,
            // Made anew at every pass of its commander.
            mods: _,
            signals: _,
            // When each last spoke: a cheat has no memory of a place.
            cheats: _,
            // Whose ways its trap habit goes by: the same people play the next round.
            trap_lanes: _,
            // The caller's: whether the side opens again is the match's to say.
            clock: _,
            features: SideFeatures { alert: _, lanes, threat, traps: _ },
            suspended,
        } = self;
        knowledge.round_began();
        threat.round_began();
        *lanes = Default::default();
        suspended.clear();
    }

    /// Its commander's pass is due at `time`, or sooner if it was: something it decides by is another now.
    pub(super) fn decide_by(&mut self, time: u32) {
        self.clock.wake(Wake::By(time));
    }
}

/// A side made alone, for the tests of what a think does with it.
#[cfg(test)]
impl SideState {
    pub(super) fn fresh(side: Side) -> Self {
        Self::new(Scope::whole(side), Crew::of(side), &Tuning::default())
    }
}

/// What a crew's bots share that is no knowledge of an enemy.
pub(super) struct CrewState {
    /// The tuning every decision of its bots and of their commanders reads.
    pub(super) tuning: Arc<Tuning>,
    /// The difficulty dial: the skill its bots play at, balanced by how they do against the humans (`signals::Skill`).
    pub(super) dial: Skill,
    /// What the score gives that skill or takes from it (`score_skill.rs`): nothing in a lone room, whose score nobody looks at.
    pub(super) by_score: ScoreSkill,
    /// Where its bots got stuck or killed themselves, and the goals they proved no way to: flaws of the map's ground.
    pub(super) ground: CrewGround,
}

impl CrewState {
    /// A crew playing by `tuning`, its dial the lowest tier's and still till the match gives it its own ([`SideStates::set_dials`]).
    fn new(tuning: Arc<Tuning>) -> Self {
        let dial = Skill::new(&tuning.skill, BotTier::default(), None);
        Self { dial, by_score: ScoreSkill::default(), tuning, ground: CrewGround::default() }
    }

    /// The skill of a life of its bots that begins now: the dial's with the score's part.
    pub(super) fn life_skill(&self) -> LifeSkill {
        self.dial.life(self.by_score.part())
    }

    /// The same for one of them, who has `own` skill if a mission gave him one.
    pub(super) fn life_skill_of(&self, own: Option<ManSkill>) -> LifeSkill {
        own.map_or_else(|| self.life_skill(), |own| own.life(&self.tuning.skill, &self.dial))
    }
}

/// Every side's state and every crew's, of one match.
pub(super) struct SideStates {
    /// The match's shape. The slots are made by it, and the commanders' clock asks it (`commander/clock.rs`): two teams time their passes
    /// by a rule of their own.
    shape: MatchShape,
    /// A side's state a slot, in slot order.
    sides: Vec<SideState>,
    /// A crew's state by [`Crew::index`].
    crews: Vec<CrewState>,
    /// The tuning of what exists once for the match: the first crew's ([`Self::match_wide`]).
    match_wide: Arc<Tuning>,
}

impl SideStates {
    /// The states of a match whose places are of `places` (a place's scope, and whether one of the server's bots plays it), its
    /// crews by `tunings`. Two teams: a slot a team, by the team's index, both made also for a team with no bot. Else a slot for each
    /// scope that has a bot, in the order of their first bots' places, and none for one of people alone (nobody there asks it).
    pub(super) fn new(places: &[(impl Into<Scope> + Copy, bool)], tunings: CrewTunings) -> Self {
        let places: Vec<(Scope, bool)> = places.iter().map(|&(scope, bot)| (scope.into(), bot)).collect();
        let shape = places.first().map_or(MatchShape::Teams, |(scope, _)| scope.side().shape());
        let scopes: Vec<Scope> = match shape {
            MatchShape::Teams => TEAMS.map(Scope::of_team).to_vec(),
            MatchShape::Parties | MatchShape::Alone => {
                let mut with_a_bot = Vec::new();
                for &(scope, _) in places.iter().filter(|(_, bot)| *bot) {
                    if !with_a_bot.contains(&scope) {
                        with_a_bot.push(scope);
                    }
                }
                with_a_bot
            }
        };
        let state = |scope: Scope| {
            let crew = tunings.crew_of(scope.side());
            SideState::new(scope, crew, tunings.of(crew))
        };
        let sides: Vec<SideState> = scopes.into_iter().map(state).collect();
        // The crews up to the last one a side is of, whichever of them the first slot's is.
        let count = sides.iter().map(|state| state.crew.index() + 1).max().unwrap_or(0);
        let crews = Crew::ALL[..count].iter().map(|&crew| CrewState::new(tunings.of(crew).clone())).collect();
        bench!(super::side::tell_columns(sides.iter().map(|state| (state.side(), state.crew)).collect()));
        Self { shape, sides, crews, match_wide: tunings.match_wide().clone() }
    }

    /// A state for `scope` too, whose bots come later: of the crew that every bot of a match without teams is of.
    pub(super) fn have(&mut self, scope: Scope) {
        if self.slot(scope).is_none()
            && let Some(first) = self.sides.first()
        {
            let crew = first.crew;
            self.sides.push(SideState::new(scope, crew, &self.crews[crew.index()].tuning));
        }
    }

    /// Every crew's dial made anew: of bots of `tier`, by what the match's mode has it read (`ObjectiveMap::dial_reads`).
    pub(super) fn set_dials(&mut self, tier: BotTier, reads: Option<DialReads>) {
        for crew in &mut self.crews {
            crew.dial = Skill::new(&crew.tuning.skill, tier, reads);
        }
    }

    /// The match's shape.
    pub(super) fn shape(&self) -> MatchShape {
        self.shape
    }

    /// The slot of `scope`'s state; none for a scope that has none (of people alone, in a match without teams).
    pub(super) fn slot(&self, scope: Scope) -> Option<SideSlot> {
        self.sides.iter().position(|state| state.scope == scope).map(SideSlot)
    }

    /// The slot of a scope that has a state: a bot's own, a team's. Any other stops the match with the scope's name.
    pub(super) fn slot_of(&self, scope: Scope) -> SideSlot {
        self.slot(scope).unwrap_or_else(|| panic!("{scope} came to code that knows the sides of the server's bots only"))
    }

    /// Every slot, in slot order. It borrows nothing: the states may change while it runs.
    pub(super) fn slots(&self) -> impl Iterator<Item = SideSlot> + use<> {
        (0..self.sides.len()).map(SideSlot)
    }

    /// The slots that learn of a death on `side`, at the hands of men of `killers`, in slot order: those of its foes. A whole side reads it
    /// in the kill feed; of a side in groups, a group knows what its own men did.
    pub(super) fn that_learn_of_a_death(&self, side: Side, killers: &[Scope], relations: &Relations) -> Vec<SideSlot> {
        let learns = |scope: Scope| match scope.part() {
            Part::Whole => true,
            Part::Group(_) => killers.contains(&scope),
        };
        let scope = |slot| self.state(slot).scope;
        self.slots().filter(|&slot| relations.foes(side, scope(slot).side()) && learns(scope(slot))).collect()
    }

    pub(super) fn state(&self, slot: SideSlot) -> &SideState {
        &self.sides[slot.0]
    }

    pub(super) fn state_mut(&mut self, slot: SideSlot) -> &mut SideState {
        &mut self.sides[slot.0]
    }

    /// The state of a scope that has one ([`Self::slot_of`]).
    pub(super) fn of(&self, scope: Scope) -> &SideState {
        self.state(self.slot_of(scope))
    }

    pub(super) fn of_mut(&mut self, scope: Scope) -> &mut SideState {
        self.state_mut(self.slot_of(scope))
    }

    /// The state of `slot`'s crew.
    pub(super) fn crew_of(&self, slot: SideSlot) -> &CrewState {
        &self.crews[self.sides[slot.0].crew.index()]
    }

    pub(super) fn crew_of_mut(&mut self, slot: SideSlot) -> &mut CrewState {
        &mut self.crews[self.sides[slot.0].crew.index()]
    }

    /// `slot`'s side and its crew, both to change.
    pub(super) fn parts_mut(&mut self, slot: SideSlot) -> (&mut SideState, &mut CrewState) {
        let state = &mut self.sides[slot.0];
        let crew = &mut self.crews[state.crew.index()];
        (state, crew)
    }

    /// Every side's state, in slot order.
    pub(super) fn iter(&self) -> impl Iterator<Item = &SideState> {
        self.sides.iter()
    }

    pub(super) fn iter_mut(&mut self) -> impl Iterator<Item = &mut SideState> {
        self.sides.iter_mut()
    }

    /// Every side's state with its crew's, in slot order.
    pub(super) fn iter_with_crews_mut(&mut self) -> impl Iterator<Item = (&mut SideState, &CrewState)> {
        let crews = &self.crews;
        self.sides.iter_mut().map(move |state| {
            let crew = &crews[state.crew.index()];
            (state, crew)
        })
    }

    /// Every crew's state, in crew order.
    pub(super) fn crews(&self) -> impl Iterator<Item = &CrewState> {
        self.crews.iter()
    }

    pub(super) fn crews_mut(&mut self) -> impl Iterator<Item = &mut CrewState> {
        self.crews.iter_mut()
    }

    /// `items`, each of a side, summed by crew ([`Crew::index`]): the two columns of the logs' counts. A match of one crew leaves
    /// the second as it began. A side with no state is of no crew, and its items are in no column.
    pub(super) fn by_crew<T, S: Default>(&self, items: impl IntoIterator<Item = (Side, T)>, mut add: impl FnMut(&mut S, T)) -> [S; Crew::MOST] {
        let mut sums: [S; Crew::MOST] = std::array::from_fn(|_| S::default());
        for (side, item) in items {
            if let Some(state) = self.sides.iter().find(|state| state.side() == side) {
                add(&mut sums[state.crew.index()], item);
            }
        }
        sums
    }

    /// What the log says a list of bare numbers, one a crew, goes by.
    pub(super) fn crew_kind(&self) -> &'static str {
        match self.shape {
            MatchShape::Teams => "team",
            MatchShape::Parties | MatchShape::Alone => "crew",
        }
    }

    /// What the log calls `crew` of this match ([`Crew::name`]).
    pub(super) fn crew_name(&self, crew: Crew) -> String {
        crew.name(self.shape, self.crews.len())
    }

    /// [`Self::crew_name`] of every crew of the match, in crew order.
    pub(super) fn crew_names(&self) -> impl Iterator<Item = String> {
        Crew::ALL[..self.crews.len()].iter().map(|&crew| self.crew_name(crew))
    }

    /// Where each crew's dial has been, for the match's end: "the room's from ..", or "crew 0's from ..; crew 1's from ..".
    pub(super) fn dial_line(&self) -> String {
        self.crew_names().zip(&self.crews).map(|(name, crew)| format!("{name}'s {}", crew.dial.line())).collect::<Vec<_>>().join("; ")
    }

    /// A log line of the match's crews: "team 0: ..; team 1: ..", or "the room: ..", each by `line`.
    pub(super) fn crew_lines<S>(&self, sums: &[S; Crew::MOST], line: impl Fn(&S) -> String) -> String {
        self.crew_names().zip(sums).map(|(name, sum)| format!("{name}: {}", line(sum))).collect::<Vec<_>>().join("; ")
    }

    /// The traps the other sides of `slot`'s crew have standing: with its own side's, what the crew's limit counts
    /// (`TrapTuning::cap_crew`). None for a team, a crew of its own.
    pub(super) fn others_standing_traps(&self, slot: SideSlot) -> usize {
        let crew = self.state(slot).crew;
        let others = self.slots().filter(|&other| other != slot).map(|other| self.state(other)).filter(|state| state.crew == crew);
        others.map(|state| state.knowledge.trapping.traps.standing_count()).sum()
    }

    /// The tuning `slot`'s side plays by: every decision of one of its bots or of its commander reads this.
    pub(super) fn tuning(&self, slot: SideSlot) -> &Arc<Tuning> {
        &self.crew_of(slot).tuning
    }

    /// [`Self::tuning`] of a scope that has a state ([`Self::slot_of`]).
    pub(super) fn tuning_of(&self, scope: Scope) -> &Arc<Tuning> {
        self.tuning(self.slot_of(scope))
    }

    /// The tuning of what exists once for the match: the map's tactics, the bodies' reckoning (`kin`), the ray budget of a poll,
    /// the board of live zones and the use ray the tactics and the tracker count with. These cannot differ by crew (a one-sided
    /// run has the first crew's for them), so no decision of a bot or a side reads this: that is [`Self::tuning`].
    pub(super) fn match_wide(&self) -> &Tuning {
        &self.match_wide
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::side::Party;
    use super::super::tuning::FirstHas;

    fn tunings() -> CrewTunings {
        CrewTunings::new(Arc::new(Tuning::default()))
    }

    /// Two teams have their two slots, by team, whoever plays: also a team of humans alone, or a team with no place.
    #[test]
    fn two_teams_have_a_slot_each_by_team() {
        for places in [&[(Side::FIRST, true), (Side::SECOND, false)][..], &[(Side::SECOND, true)], &[]] {
            let states = SideStates::new(places, tunings());
            let sides: Vec<Side> = states.iter().map(|state| state.side()).collect();
            assert_eq!(sides, [Side::FIRST, Side::SECOND], "{places:?}");
            assert_eq!(states.shape(), MatchShape::Teams);
            assert_eq!(states.slots().map(|slot| states.state(slot).side()).collect::<Vec<_>>(), sides);
            assert_eq!([Side::FIRST, Side::SECOND].map(|side| states.slot(Scope::whole(side))), [Some(SideSlot(0)), Some(SideSlot(1))]);
            assert_eq!(states.iter().map(|state| state.crew.index()).collect::<Vec<_>>(), [0, 1], "a team is a crew");
            assert!(states.iter().all(|state| state.cheats.is_some() && state.clock.last.is_none()));
        }
    }

    /// Every player alone: a slot a bot, in place order, none for a human; one crew; no cheats.
    #[test]
    fn lone_sides_have_a_slot_a_bot_and_one_crew() {
        let places = [(Side::Lone(0), false), (Side::Lone(1), true), (Side::Lone(2), true), (Side::Lone(3), false), (Side::Lone(4), true)];
        let states = SideStates::new(&places, tunings());
        let sides: Vec<Side> = states.iter().map(|state| state.side()).collect();
        assert_eq!(sides, [Side::Lone(1), Side::Lone(2), Side::Lone(4)]);
        assert_eq!(states.shape(), MatchShape::Alone);
        assert_eq!(states.slot(Scope::whole(Side::Lone(0))), None, "a human has no state");
        assert_eq!(states.slot_of(Scope::whole(Side::Lone(4))), SideSlot(2));
        assert_eq!(states.crews().count(), 1);
        assert!(states.iter().all(|state| state.crew == states.state(SideSlot(0)).crew && state.cheats.is_none()));
        assert!(states.iter().all(|state| state.trap_lanes == LaneSource::Enemies), "their traps are for everyone");
    }

    /// Parties: a slot for each that has a bot, once, in the order of their first places; one crew; no cheats.
    #[test]
    fn a_match_of_parties_has_a_slot_for_each_with_a_bot_and_one_crew() {
        let [players, bandits, army, captive] = [0, 1, 4, 5].map(Side::party);
        let places = [(players, false), (army, true), (bandits, true), (bandits, true), (army, true), (captive, false)];
        let states = SideStates::new(&places, tunings());
        assert_eq!(states.iter().map(|state| state.side()).collect::<Vec<_>>(), [army, bandits]);
        assert_eq!(states.shape(), MatchShape::Parties);
        assert_eq!([players, captive].map(|side| states.slot(Scope::whole(side))), [None; 2], "nobody there asks it");
        assert_eq!(states.crews().count(), 1);
        assert!(states.iter().all(|state| state.crew == Crew::FIRST && state.cheats.is_none()));
        assert!(states.iter().all(|state| state.trap_lanes == LaneSource::Enemies), "their traps are for everyone");
        assert_eq!(states.crew_names().collect::<Vec<_>>(), ["the match"]);
    }

    /// The bench's two arms in one room: a crew an arm, by place, each with its own tuning, whichever arm has the first place.
    #[test]
    fn two_arms_split_a_lone_room_by_place() {
        let mut other = Tuning::default();
        other.feel.landing_cancel_deg = 0.0;
        let places: Vec<(Side, bool)> = (0..5).map(|place| (Side::Lone(place), true)).collect();
        for (first_has, crews) in [(FirstHas::Even, [0, 1, 0, 1, 0]), (FirstHas::Odd, [1, 0, 1, 0, 1])] {
            let mut given = tunings();
            given.give_second(Arc::new(other.clone()));
            given.split_by_place(first_has);
            let states = SideStates::new(&places, given);
            assert_eq!(states.iter().map(|state| state.crew.index()).collect::<Vec<_>>(), crews, "{first_has:?}");
            assert_eq!(states.crews().count(), 2);
            for (state, crew) in states.iter().zip(crews) {
                assert_eq!(states.tuning_of(state.scope).feel.landing_cancel_deg == 0.0, crew == 1, "{first_has:?} {}", state.side());
            }
            let first = states.iter().find(|state| state.crew.index() == 0).expect("the first crew has a place");
            assert!(std::ptr::eq(states.match_wide(), Arc::as_ptr(states.tuning_of(first.scope))), "what exists once is the first crew's");
        }
    }

    /// A party in groups: a slot for each group with a bot, in the order of their first places, and none for the party as a whole; one crew.
    #[test]
    fn a_party_in_groups_has_a_slot_for_each_with_a_bot() {
        let [camp, pair, empty] = [1, 2, 3].map(|group| Scope::of_group(Party::numbered(1), group));
        let states = SideStates::new(&[(camp, true), (pair, true), (camp, true), (empty, false)], tunings());
        assert_eq!(states.iter().map(|state| state.scope).collect::<Vec<_>>(), [camp, pair]);
        assert_eq!([Scope::whole(Side::party(1)), empty].map(|scope| states.slot(scope)), [None; 2]);
        assert_eq!((states.shape(), states.crews().count()), (MatchShape::Parties, 1));
    }

    /// A death is told to a whole side of foes by the kill feed, whoever did it; of a party in groups, to those whose men did it.
    #[test]
    fn a_death_is_told_to_whole_sides_and_to_the_groups_that_did_it() {
        let teams = SideStates::new(&[(Side::FIRST, true), (Side::SECOND, false)], tunings());
        let told = |states: &SideStates, side, killers: &[Scope]| -> Vec<Scope> {
            states.that_learn_of_a_death(side, killers, &Relations::default()).into_iter().map(|slot| states.state(slot).scope).collect()
        };
        let enemies = |states: &SideStates, side| told(states, side, &[]).into_iter().map(Scope::side).collect::<Vec<_>>();
        assert_eq!(enemies(&teams, Side::FIRST), [Side::SECOND]);
        assert_eq!(enemies(&teams, Side::SECOND), [Side::FIRST]);
        let places = [(Side::Lone(0), false), (Side::Lone(1), true), (Side::Lone(2), true), (Side::Lone(3), true)];
        let lone = SideStates::new(&places, tunings());
        assert_eq!(enemies(&lone, Side::Lone(2)), [Side::Lone(1), Side::Lone(3)]);
        assert_eq!(enemies(&lone, Side::Lone(0)), [Side::Lone(1), Side::Lone(2), Side::Lone(3)], "a human's: every bot's");
        let [players, bandits, army] = [0, 1, 4].map(Side::party);
        let parties = SideStates::new(&[(players, false), (bandits, true), (bandits, true), (army, true)], tunings());
        assert_eq!(enemies(&parties, bandits), [army]);
        assert_eq!(enemies(&parties, players), [bandits, army]);
        let [camp, pair] = [1, 2].map(|group| Scope::of_group(Party::numbered(1), group));
        let groups = SideStates::new(&[(Scope::whole(players), false), (camp, true), (pair, true)], tunings());
        for killers in [&[][..], &[pair], &[camp, pair]] {
            assert_eq!(told(&groups, players, killers), killers);
        }
        assert_eq!(told(&groups, bandits, &[pair]), [], "a mate's bullet");
    }

    /// A count by crew: two teams, each team's own column, its humans' in it; every player alone, the bots' one column, a human's
    /// items in none, and one line in the log.
    #[test]
    fn a_count_by_crew_has_a_column_a_team_or_one_for_the_lone_bots() {
        let teams = SideStates::new(&[(Side::FIRST, true), (Side::SECOND, false)], tunings());
        let items = [(Side::FIRST, 1), (Side::SECOND, 20), (Side::FIRST, 300)];
        let sums = teams.by_crew(items, |sum: &mut u32, n| *sum += n);
        assert_eq!(sums, [301, 20]);
        assert_eq!(teams.crew_lines(&sums, u32::to_string), "team 0: 301; team 1: 20");
        let lone = SideStates::new(&[(Side::Lone(0), false), (Side::Lone(1), true), (Side::Lone(2), true)], tunings());
        let items = [(Side::Lone(0), 1), (Side::Lone(1), 20), (Side::Lone(2), 300)];
        let sums = lone.by_crew(items, |sum: &mut u32, n| *sum += n);
        assert_eq!(sums, [320, 0]);
        assert_eq!(lone.crew_lines(&sums, u32::to_string), "the room: 320");
    }

    /// The log names whose dial it is: a team's, the room's, or a crew's where the room has two.
    #[test]
    fn a_dial_is_named_by_its_crew_where_the_match_has_two() {
        let path = "from 0.50 to 0.50 in 0 steps (lowest 0.50, highest 0.50)";
        let lone = [(Side::Lone(0), false), (Side::Lone(1), true), (Side::Lone(2), true)];
        assert_eq!(SideStates::new(&lone, tunings()).dial_line(), format!("the room's {path}"));
        let mut arms = tunings();
        arms.split_by_place(FirstHas::Even);
        assert_eq!(SideStates::new(&lone, arms).dial_line(), format!("crew 0's {path}; crew 1's {path}"));
        let teams = SideStates::new(&[(Side::FIRST, true), (Side::SECOND, false)], tunings());
        assert_eq!(teams.dial_line(), format!("team 0's {path}; team 1's {path}"));
    }

    #[test]
    #[should_panic(expected = "place 3 came to code that knows the sides of the server's bots only")]
    fn a_side_with_no_state_stops_the_match_where_one_is_needed() {
        let states = SideStates::new(&[(Side::Lone(1), true), (Side::Lone(3), false)], tunings());
        states.slot_of(Scope::whole(Side::Lone(3)));
    }

    /// The crew's limit counts the traps of every side of it: a team's own alone, every bot's where all are alone.
    #[test]
    fn a_crews_other_sides_traps_are_counted_with_a_lone_sides_own() {
        let promise = |states: &mut SideStates, side, n: usize| {
            for k in 0..n {
                states.of_mut(Scope::whole(side)).knowledge.trapping.traps.promise(1, mapdata::Vec3::new(10.0 * k as f32, 0.0, 0.0), 1_000);
            }
        };
        let mut teams = SideStates::new(&[(Side::FIRST, true), (Side::SECOND, true)], tunings());
        promise(&mut teams, Side::SECOND, 3);
        assert_eq!([Side::FIRST, Side::SECOND].map(|side| teams.others_standing_traps(teams.slot_of(Scope::whole(side)))), [0, 0]);
        let mut lone = SideStates::new(&[(Side::Lone(0), false), (Side::Lone(1), true), (Side::Lone(2), true), (Side::Lone(3), true)], tunings());
        promise(&mut lone, Side::Lone(1), 1);
        promise(&mut lone, Side::Lone(3), 2);
        assert_eq!([1, 2, 3].map(|place| lone.others_standing_traps(lone.slot_of(Scope::whole(Side::Lone(place))))), [2, 3, 1]);
    }

    /// A side's crew is reached from its slot, also to change both at once.
    #[test]
    fn a_side_and_its_crew_are_changed_together() {
        let mut states = SideStates::new(&[(Side::FIRST, true), (Side::SECOND, true)], tunings());
        let second = states.slot_of(Scope::SECOND);
        let (state, crew) = states.parts_mut(second);
        state.clock.next = 7;
        crew.ground.self_kills.push(9);
        assert_eq!(states.state(second).clock.next, 7);
        assert_eq!(states.crew_of(second).ground.self_kills, [9]);
        assert!(states.crew_of(states.slot_of(Scope::FIRST)).ground.self_kills.is_empty(), "the other crew's is its own");
    }

    /// The match-wide tuning is the first crew's; the second crew plays by the first's until a one-sided run gives it another.
    #[test]
    fn the_second_crew_has_its_own_tuning_only_when_given() {
        let states = SideStates::new(&[(Side::FIRST, true), (Side::SECOND, true)], tunings());
        assert!(Arc::ptr_eq(states.tuning_of(Scope::FIRST), states.tuning_of(Scope::SECOND)));
        let mut other = Tuning::default();
        other.feel.landing_cancel_deg = 0.0;
        let mut given = tunings();
        given.give_second(Arc::new(other));
        let states = SideStates::new(&[(Side::FIRST, true), (Side::SECOND, true)], given);
        let [first, second] = [Side::FIRST, Side::SECOND].map(|side| states.tuning_of(Scope::whole(side)).feel.landing_cancel_deg);
        assert_ne!(first, second);
        assert!(std::ptr::eq(states.match_wide(), &**states.tuning_of(Scope::FIRST)), "the first crew's");
    }
}
