//! Artifact Hunt as both teams' screens show it ([`HuntShown`]): made once a world, at the boundary, from the rule's own picture of its
//! HUD (`artefact_hunt_rule::Rule::hud`; `docs/notes/artefact_hunt.md`). The rule's state never comes here: it holds two things that are
//! on no screen, when the artefact appears and what the next points are drawn from.

use artefact_hunt_rule::{ArtefactView, Hud, Params, Phase, SuddenShown};
use mapdata::Vec3;
use survarium::v026g::maps::MapMode;

use super::super::side::{TEAMS, Team};
use super::{ArtefactOnMap, NextRound, PutRule, RestartShown, RestartStep, RoundClock, RoundShown, TakeRule};

/// Artifact Hunt as every player sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HuntShown {
    pub(crate) map: HuntMap,
    pub(crate) round: RoundShown<HuntArtefact>,
}

/// The artefact while a round is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum HuntArtefact {
    /// On no map: it has not appeared yet, or nobody took it and it is gone. When it comes is not shown.
    Awaited,
    OnMap(ArtefactOnMap),
}

/// What stays the same all match and every player knows: the map's numbers of the mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HuntMap {
    params: &'static Params,
    /// By the team's index: what puts the artefact into its base.
    bases: [PutRule; 2],
    /// What the artefact adds to its carrier's speed factor (`MapMode::artefact_carrier_movement`).
    carrier_term: f32,
}

impl HuntMap {
    /// Of `map`; none in another mode.
    pub(crate) fn of_map(map: &MapMode) -> Option<Self> {
        Some(Self::of(map.artefact_hunt?, map.artefact_carrier_movement?))
    }

    fn of(params: &'static Params, carrier_term: f32) -> Self {
        Self { params, bases: TEAMS.map(|team| PutRule::of(params, team)), carrier_term }
    }

    /// What takes the artefact where it lies.
    pub(crate) fn take_rule(&self) -> TakeRule {
        TakeRule::Hunt(self.params)
    }

    /// `team`'s base, which the maps show, and what puts the artefact into it.
    pub(crate) fn put_by(&self, team: Team) -> PutRule {
        self.bases[team.index()]
    }

    pub(crate) fn carrier_term(&self) -> f32 {
        self.carrier_term
    }

    /// The share of everyone's walk that the carrier has.
    pub(crate) fn carrier_pace(&self) -> f32 {
        1.0 + self.carrier_term
    }
}

impl HuntShown {
    /// Before a world showed a round.
    pub(crate) fn before(map: HuntMap) -> Self {
        Self { map, round: RoundShown::NotBegun }
    }
}

impl RoundShown<HuntArtefact> {
    /// Where the match stands in the world of `time` (match ms), by the HUD of the rule on a map with `params`. The HUD tells every time as
    /// what is left of it.
    pub(crate) fn of_hunt(hud: &Hud, params: &'static Params, time: u32) -> Self {
        let until = time.wrapping_add(hud.phase_ms);
        let restart = |step| Self::Restart(RestartShown { step, until });
        match hud.phase {
            Phase::Pregame => Self::NotBegun,
            Phase::Waiting | Phase::Spawned | Phase::Dropped | Phase::Carried => {
                let of = match hud.artefact {
                    ArtefactView::Lying { at, .. } => {
                        let at = Vec3::from_array(at.metres());
                        HuntArtefact::OnMap(ArtefactOnMap::Lying { at, until, take: TakeRule::Hunt(params) })
                    }
                    ArtefactView::Carried { by, .. } => HuntArtefact::OnMap(ArtefactOnMap::Carried { by: by.index() }),
                    // Waited for; or its carrier has no team, and no map shows him.
                    ArtefactView::Nowhere => HuntArtefact::Awaited,
                };
                Self::Play { clock: clock(hud, time), of }
            }
            Phase::Brought => restart(RestartStep::Decided),
            Phase::Fade => restart(RestartStep::Fade),
            Phase::Countdown => restart(RestartStep::Countdown {
                next: match hud.sudden_death {
                    SuddenShown::On => NextRound::SuddenDeath { left_ms: hud.clock_ms },
                    SuddenShown::Off | SuddenShown::Armed => NextRound::Regular,
                },
            }),
            Phase::Finished => Self::Over,
        }
    }

    /// The artefact, while the maps show it.
    pub(crate) fn artefact(self) -> Option<ArtefactOnMap> {
        match self {
            Self::Play { of: HuntArtefact::OnMap(artefact), .. } => Some(artefact),
            Self::Play { of: HuntArtefact::Awaited, .. } | Self::NotBegun | Self::Restart(_) | Self::Over => None,
        }
    }
}

/// A played round's clock: the HUD shows the next wave in regular play alone.
fn clock(hud: &Hud, time: u32) -> RoundClock {
    match hud.wave {
        Some(wave) => RoundClock::Regular { next_wave: time.wrapping_add(wave.left_ms), every_ms: wave.total_ms },
        None => RoundClock::SuddenDeath { until: time.wrapping_add(hud.clock_ms) },
    }
}

#[cfg(test)]
impl HuntMap {
    /// A map with the teams' bases at `bases`, one place of the artefact at the origin, and the slowness the eight maps have.
    pub(crate) fn for_test(bases: [Vec3; 2]) -> Self {
        Self::with_places(&[Vec3::ZERO], bases)
    }

    /// [`Self::for_test`] with the places of the artefact at `places`.
    pub(crate) fn with_places(places: &[Vec3], bases: [Vec3; 2]) -> Self {
        let TakeRule::Hunt(params) = TakeRule::hunt_for_test(0.3, places, bases) else { panic!("it is the hunt's") };
        Self::of(params, -0.2)
    }
}

#[cfg(test)]
impl HuntShown {
    /// A round played on its regular clock at `now`, 10 s before a wave, the artefact awaited; the teams' bases at `bases`.
    pub(crate) fn awaited_for_test(now: u32, bases: [Vec3; 2]) -> Self {
        let clock = RoundClock::Regular { next_wave: now + 10_000, every_ms: 20_000 };
        Self { map: HuntMap::for_test(bases), round: RoundShown::Play { clock, of: HuntArtefact::Awaited } }
    }

    /// A map's numbers of the mode as the eight maps have them (`docs/notes/artefact_hunt.md`, "Data"): one point at the origin, team 0's
    /// base 30 m to the west and team 1's 30 m to the east.
    pub(crate) fn rule_for_test() -> &'static Params {
        static RULE: std::sync::LazyLock<HuntMap> =
            std::sync::LazyLock::new(|| HuntMap::for_test([Vec3::new(-30.0, 0.0, 0.0), Vec3::new(30.0, 0.0, 0.0)]));
        RULE.params
    }
}

#[cfg(test)]
mod tests {
    use artefact_hunt_rule::{Event, Place, Position, Rule, Team, Time};
    use survarium::v026g::maps::GameMode;

    use super::*;

    type Round = RoundShown<HuntArtefact>;

    /// The match's start, not 0, so that no moment is taken for a length.
    const START: u32 = 20_000;
    const TICK: u32 = 50;

    /// The rule run as a game runs it: two players a team, a step every [`TICK`].
    struct Match {
        rule: Rule,
        now: u32,
    }

    impl Match {
        fn before(seed: u32) -> Self {
            let mut game = Self { rule: Rule::new(seed), now: START };
            for (place, team) in [(0, Team::Zero), (1, Team::Zero), (2, Team::One), (3, Team::One)] {
                game.send(Event::Entered { place: Self::place(place), team, now: Time::from_ms(0) });
            }
            game
        }

        fn started(seed: u32) -> Self {
            let mut game = Self::before(seed);
            game.send(Event::Start { now: Time::from_ms(START) });
            game
        }

        fn place(place: u8) -> Place {
            Place::new(place).expect("a place")
        }

        fn send(&mut self, event: Event) {
            self.rule = self.rule.step(HuntShown::rule_for_test(), event).0;
        }

        fn shown(&self) -> Round {
            let params = HuntShown::rule_for_test();
            Round::of_hunt(&self.rule.hud(params, Time::from_ms(self.now)), params, self.now)
        }

        /// Steps until the picture is as `asked`, a minute and a half at most; that picture.
        fn until(&mut self, asked: impl Fn(&Round) -> bool) -> Round {
            for _ in 0..90_000 / TICK {
                self.now += TICK;
                self.send(Event::Tick { now: Time::from_ms(self.now) });
                if asked(&self.shown()) {
                    return self.shown();
                }
            }
            panic!("never: {:?}", self.shown())
        }

        fn run_to(&mut self, ms: u32) {
            while self.now < START + ms {
                self.now += TICK;
                self.send(Event::Tick { now: Time::from_ms(self.now) });
            }
        }

        fn take(&mut self, place: u8) {
            self.send(Event::Take { place: Self::place(place), now: Time::from_ms(self.now) });
        }

        fn deliver(&mut self, place: u8) {
            let (place, now) = (Self::place(place), Time::from_ms(self.now));
            self.send(Event::Deliver { place, now, ground: Position::from_metres([0.0; 3]).expect("on the map") });
        }

        /// From the wait to `place`'s delivery, at the first moment the artefact lies.
        fn brings(&mut self, place: u8) {
            self.until(lies);
            self.take(place);
            self.deliver(place);
        }
    }

    fn lies(shown: &Round) -> bool {
        matches!(shown, Round::Play { of: HuntArtefact::OnMap(ArtefactOnMap::Lying { .. }), .. })
    }

    fn step_is(step: RestartStep) -> impl Fn(&Round) -> bool {
        move |shown| matches!(shown, Round::Restart(restart) if restart.step == step)
    }

    fn counts_down(shown: &Round) -> bool {
        matches!(shown, Round::Restart(RestartShown { step: RestartStep::Countdown { .. }, .. }))
    }

    /// A round from the wait to the next one, a phase at a time. A moment told stays the same while its phase lasts.
    #[test]
    fn the_picture_follows_a_round_through_every_phase() {
        assert_eq!(Match::before(1).shown(), Round::NotBegun);
        let mut game = Match::started(1);
        let clock = |next_wave: u32| RoundClock::Regular { next_wave: START + next_wave, every_ms: 20_000 };
        assert_eq!(game.shown(), Round::Play { clock: clock(20_000), of: HuntArtefact::Awaited });
        game.run_to(20_000);
        assert_eq!(game.shown(), Round::Play { clock: clock(40_000), of: HuntArtefact::Awaited }, "the wave of this step has come");

        let take = TakeRule::Hunt(HuntShown::rule_for_test());
        let lying = game.until(lies);
        let (appeared, next_wave) = (game.now, (game.now - START) / 20_000 * 20_000 + 20_000);
        let of = HuntArtefact::OnMap(ArtefactOnMap::Lying { at: Vec3::ZERO, until: appeared + 120_000, take });
        assert_eq!(lying, Round::Play { clock: clock(next_wave), of });
        game.run_to(appeared - START + 150);
        assert!(matches!(game.shown(), Round::Play { of: now, .. } if now == of), "{:?}", game.shown());

        game.take(1);
        let carried = HuntArtefact::OnMap(ArtefactOnMap::Carried { by: 1 });
        assert!(matches!(game.shown(), Round::Play { of, .. } if of == carried), "{:?}", game.shown());
        game.send(Event::Drop {
            place: Match::place(1),
            now: Time::from_ms(game.now),
            ground: Position::from_metres([-10.0, 0.0, 0.0]).expect("on the map"),
        });
        let Round::Play { of: HuntArtefact::OnMap(ArtefactOnMap::Lying { at, until, .. }), .. } = game.shown() else {
            panic!("{:?}", game.shown())
        };
        assert!((at - Vec3::new(-10.0, 0.13, 0.0)).length() < 0.01, "{at:?}");
        assert_eq!(until, game.now + 60_000);

        game.take(0);
        game.deliver(0);
        let restart = |step, until| Round::Restart(RestartShown { step, until });
        let decided = game.now + 3_000;
        assert_eq!(game.shown(), restart(RestartStep::Decided, decided));
        game.run_to(decided - START - 1_000);
        assert_eq!(game.shown(), restart(RestartStep::Decided, decided));
        assert_eq!(game.until(step_is(RestartStep::Fade)), restart(RestartStep::Fade, decided + 1_000));
        assert_eq!(game.until(counts_down), restart(RestartStep::Countdown { next: NextRound::Regular }, decided + 6_000));
        let next = game.until(|shown| matches!(shown, Round::Play { .. }));
        assert!(matches!(next, Round::Play { clock: RoundClock::Regular { .. }, of: HuntArtefact::Awaited }), "{next:?}");
        assert_eq!(game.now, decided + 6_000, "the round begins as the countdown told");
    }

    /// After a late delivery comes the end, or sudden death where it made the scores level: its countdown shows its clock already. Sudden death
    /// has that clock, and no wave.
    #[test]
    fn after_a_late_delivery_comes_the_end_or_sudden_death() {
        let mut game = Match::started(1);
        game.run_to(815_000);
        game.brings(0);
        assert!(step_is(RestartStep::Decided)(&game.shown()), "{:?}", game.shown());
        assert_eq!(game.until(|shown| !step_is(RestartStep::Decided)(shown)), Round::Over);

        let mut game = Match::started(1);
        game.brings(0);
        game.run_to(815_000);
        game.brings(2);
        // Its clock runs from the delivery, less the fade's second.
        let from = game.now + 8_000;
        let counted = game.until(counts_down);
        let next = NextRound::SuddenDeath { left_ms: 180_000 };
        assert_eq!(counted, Round::Restart(RestartShown { step: RestartStep::Countdown { next }, until: from + 1_000 }));
        let clock = RoundClock::SuddenDeath { until: from + 180_000 };
        assert_eq!(game.until(|shown| matches!(shown, Round::Play { .. })), Round::Play { clock, of: HuntArtefact::Awaited });
        assert_eq!(game.now, from + 1_000);
    }

    /// What the screens show in each of `worlds`: a line of heading, then a world's time and the rule's bytes a line, as real games wrote them.
    fn shown_in(worlds: &str, take: TakeRule) -> Vec<Round> {
        let TakeRule::Hunt(params) = take else { panic!("it is the hunt's") };
        let shown = |line: &str| {
            let (time, bytes) = line.split_once(' ').expect("a time and the bytes");
            let bytes: Vec<u8> = (0..bytes.len()).step_by(2).map(|k| u8::from_str_radix(&bytes[k..k + 2], 16).expect("a byte")).collect();
            let time = time.parse().expect("a time");
            let (rule, _) = Rule::read_back(params, &bytes).unwrap_or_else(|why| panic!("the world of {time}: {why:?}"));
            Round::of_hunt(&rule.hud(params, Time::from_ms(time)), params, time)
        };
        worlds.lines().skip(1).map(shown).collect()
    }

    /// The rule on a map whose place `n` of the artefact is at `at`, the others at the origin.
    fn take_at(n: usize, at: Vec3) -> TakeRule {
        let mut places = [Vec3::ZERO; 10];
        places[n] = at;
        TakeRule::hunt_for_test(0.3, &places, [Vec3::new(-30.0, 0.0, 0.0), Vec3::new(30.0, 0.0, 0.0)])
    }

    fn regular(next_wave: u32, of: HuntArtefact) -> Round {
        Round::Play { clock: RoundClock::Regular { next_wave, every_ms: 20_000 }, of }
    }

    /// The rule as real games wrote it into their worlds, over one match of level_05 (its start at 20.8 s), is read as their screens showed it.
    #[test]
    fn the_worlds_of_a_real_match_are_read_as_its_screens() {
        let at = Vec3::new(0.2, 6.723, -28.049);
        let take = take_at(7, at);
        let restart = |step, until| Round::Restart(RestartShown { step, until });
        let lies = |at, until| HuntArtefact::OnMap(ArtefactOnMap::Lying { at, until, take });
        let screens = [
            Round::NotBegun,
            regular(40_800, HuntArtefact::Awaited),
            regular(100_800, lies(at, 206_900)),
            regular(120_800, HuntArtefact::OnMap(ArtefactOnMap::Carried { by: 6 })),
            restart(RestartStep::Decided, 123_900),
            restart(RestartStep::Fade, 124_900),
            restart(RestartStep::Countdown { next: NextRound::Regular }, 129_900),
            regular(500_800, lies(Vec3::new(-2.672, 6.906, 43.043), 548_450)),
            Round::Over,
        ];
        assert_eq!(shown_in(include_str!("../tests/data/hunt_worlds.txt"), take), screens);
    }

    /// So is a match that sudden death decided (its start at 21.1 s, the regular time 120 s): its own clock runs from the regular time's end
    /// through the hunt that was under way, and the delivery ends the match.
    #[test]
    fn the_worlds_of_a_real_sudden_death_are_read_as_its_screens() {
        let at = Vec3::new(0.898, 10.062, -22.35);
        let take = take_at(2, at);
        let lies = HuntArtefact::OnMap(ArtefactOnMap::Lying { at, until: 201_700, take });
        let sudden_death = |of| Round::Play { clock: RoundClock::SuddenDeath { until: 321_100 }, of };
        let screens = [
            Round::NotBegun,
            regular(41_100, HuntArtefact::Awaited),
            regular(101_100, lies),
            sudden_death(lies),
            sudden_death(HuntArtefact::OnMap(ArtefactOnMap::Carried { by: 10 })),
            Round::Over,
        ];
        assert_eq!(shown_in(include_str!("../tests/data/hunt_sudden_death_worlds.txt"), take), screens);
    }

    /// Two rules that differ only in what no screen shows, when the artefact appears and what the points are drawn from, give the same
    /// picture until it does.
    #[test]
    fn the_wait_tells_nothing_of_its_end() {
        let mut games: Vec<Match> = (1..=8).map(Match::started).collect();
        assert!(games.windows(2).any(|two| two[0].rule != two[1].rule), "the rules do differ");
        // The wait is 50 to 70 s.
        for ms in (0..50_000).step_by(1_000) {
            games.iter_mut().for_each(|game| game.run_to(ms));
            let first = games[0].shown();
            assert!(games.iter().all(|game| game.shown() == first), "at {ms}: {first:?}");
        }
    }

    /// The rule can say "carried" while no map shows a carrier (he has no team): nothing to go for.
    #[test]
    fn a_carrier_on_no_map_is_no_carrier() {
        let mut game = Match::started(1);
        game.until(lies);
        game.take(1);
        let params = HuntShown::rule_for_test();
        let hud = Hud { artefact: ArtefactView::Nowhere, ..game.rule.hud(params, Time::from_ms(game.now)) };
        assert_eq!(hud.phase, Phase::Carried);
        assert!(matches!(Round::of_hunt(&hud, params, game.now), Round::Play { of: HuntArtefact::Awaited, .. }));
    }

    /// The artefact's places, each team's base and the carrier's slowness are the map's; a map of another mode has none.
    #[test]
    fn a_maps_numbers_are_told_once() {
        let of_teams = survarium::v026g::maps::playable_in(GameMode::TeamDeathmatch).next().expect("a Team Deathmatch in the test data");
        assert_eq!(HuntMap::of_map(of_teams), None);
        let row = MapMode { artefact_hunt: Some(HuntShown::rule_for_test()), artefact_carrier_movement: Some(-0.3), ..*of_teams };
        let map = HuntMap::of_map(&row).expect("the mode's numbers");
        assert_eq!((map.take_rule().places(), map.carrier_term()), (vec![Vec3::ZERO], -0.3));
        assert_eq!(TEAMS.map(|team| map.put_by(team).team()), TEAMS);
        assert_eq!(TEAMS.map(|team| map.put_by(team).base()), [Vec3::new(-30.0, 0.0, 0.0), Vec3::new(30.0, 0.0, 0.0)]);
    }
}
