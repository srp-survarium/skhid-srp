//! The missions' window without its picture: which faction the player looks
//! at, and the missions of the one joined.
use super::super::action::Action;
use super::super::factions::Factions;
use super::super::ids::Faction;
use super::super::shell::action::Action as Shell;
use super::super::shell::message::Subsystem;
use super::action::Action as Call;
use super::message::{Message, Minutes, Mission, Multipliers, Reward};
use std::time::Duration;

/// The factions with missions, a tab each.
pub(crate) const TABS: [Faction; 4] = [
    Faction::Scavengers,
    Faction::BlackMarket,
    Faction::Renaissance,
    Faction::Border,
];

/// The two offered to who has joined none.
pub(crate) const FIRST: [Faction; 2] = [Faction::Scavengers, Faction::BlackMarket];

/// What the player did. Any may come at any time: what the page has no
/// button for does nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    /// The window was opened, by any way.
    Open,
    /// A faction's tab, or its button among the `FIRST`.
    Look(Faction),
    /// The button that turns from the missions to what their faction is, and
    /// back.
    Turn,
    Join,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Event {
    Told(Message),
    Input(Input),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Look {
    /// At the missions, or at the first factions while none is joined.
    Home,
    /// At what a faction is.
    About(Faction),
    /// The same after a press of Join, until the missions come.
    Joining(Faction),
}

/// What stands under a faction's description.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Button {
    /// Back to the missions: the faction is the player's.
    Missions,
    Join,
    /// Join, grey: the faction refuses the player, or was joined just now.
    NoJoin,
}

/// What the window shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Page {
    /// The `FIRST` to choose from. No tab is lit and no button is below.
    First,
    /// `Missions::rows`, and the button to what the faction is.
    Missions(Faction),
    About(Faction, Button),
}

impl Page {
    /// Whose tab is lit. The button to the shop is there with it, and opens
    /// the shop at this faction.
    pub fn faction(self) -> Option<Faction> {
        match self {
            Self::First => None,
            Self::Missions(faction) | Self::About(faction, _) => Some(faction),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Row<'a> {
    pub title: &'a str,
    pub text: &'a str,
    pub icon: u32,
    pub tasks: &'a [String],
    /// Multiplied.
    pub rewards: Vec<Reward>,
    pub left: Minutes,
}

#[derive(Debug)]
struct Given {
    mission: Mission,
    told: Duration,
}

impl Given {
    /// Every mission goes down with the minute of the movie's clock, all at
    /// once, whenever each was told.
    fn left(&self, now: Duration) -> Minutes {
        let minute = |at: Duration| at.as_secs() / 60;
        let gone = minute(now).saturating_sub(minute(self.told));
        let left = u64::from(self.mission.left.0).saturating_sub(gone);
        Minutes(left as u32)
    }

    fn row(&self, multipliers: Multipliers, now: Duration) -> Row<'_> {
        let rewards = self.mission.rewards.iter();
        Row {
            title: &self.mission.title,
            text: &self.mission.text,
            icon: self.mission.icon,
            tasks: &self.mission.tasks,
            rewards: rewards.map(|&reward| multipliers.of(reward)).collect(),
            left: self.left(now),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Missions {
    look: Look,
    /// In the game's order.
    given: Vec<Given>,
    multipliers: Multipliers,
}

impl Missions {
    pub fn new() -> Self {
        Self {
            look: Look::Home,
            given: Vec::new(),
            multipliers: Multipliers::NONE,
        }
    }

    /// `factions` has been told the message before. `now` is the movie's
    /// clock.
    pub fn apply(&mut self, event: Event, factions: &Factions, now: Duration) -> Option<Action> {
        match event {
            Event::Told(message) => {
                self.told(message, factions, now);
                None
            }
            Event::Input(input) => self.used(input, factions),
        }
    }

    fn told(&mut self, message: Message, factions: &Factions, now: Duration) {
        match message {
            Message::Clear => {
                self.given.clear();
                if let Look::Joining(faction) = self.look
                    && factions.active() == Some(faction)
                {
                    self.look = Look::Home;
                }
            }
            Message::Add(mission) => self.given.push(Given { mission, told: now }),
            // Each telling lights the tab of the player's faction, also when
            // it is the same one.
            Message::Active(active) => {
                let looked = match self.look {
                    Look::Home => None,
                    Look::About(faction) | Look::Joining(faction) => Some(faction),
                };
                if active.is_some() && active != looked {
                    self.look = Look::Home;
                }
            }
            Message::Multipliers(multipliers) => self.multipliers = multipliers,
        }
    }

    fn used(&mut self, input: Input, factions: &Factions) -> Option<Action> {
        match (input, self.page(factions)) {
            (Input::Open, _) => {
                if factions.active().is_none() {
                    self.look = Look::Home;
                }
                Some(Action::Shell(Shell::Opened(Subsystem::Missions)))
            }
            (Input::Look(faction), _) => {
                if factions.active() == Some(faction) {
                    self.look = Look::Home;
                } else if self.look != Look::Joining(faction) {
                    self.look = Look::About(faction);
                }
                None
            }
            (Input::Turn, Page::Missions(faction)) => {
                self.look = Look::About(faction);
                None
            }
            (Input::Turn, Page::About(_, Button::Missions)) => {
                self.look = Look::Home;
                None
            }
            (Input::Join, Page::About(faction, Button::Join)) => {
                self.look = Look::Joining(faction);
                Some(Action::Missions(Call::Join(faction)))
            }
            (Input::Turn | Input::Join, _) => None,
        }
    }

    pub fn page(&self, factions: &Factions) -> Page {
        let active = factions.active();
        match self.look {
            Look::Home => active.map_or(Page::First, Page::Missions),
            Look::About(faction) if active == Some(faction) => {
                Page::About(faction, Button::Missions)
            }
            Look::Joining(faction) if active == Some(faction) => {
                Page::About(faction, Button::NoJoin)
            }
            Look::About(faction) | Look::Joining(faction) => {
                let standing = factions.standing(faction);
                let takes = standing.is_some_and(|standing| standing.refusal.is_none());
                Page::About(faction, if takes { Button::Join } else { Button::NoJoin })
            }
        }
    }

    /// The missions of the faction joined. The window says nothing in the
    /// place of none.
    pub fn rows(&self, factions: &Factions, now: Duration) -> Vec<Row<'_>> {
        let active = factions.active();
        self.given
            .iter()
            .filter(|given| Some(given.mission.faction) == active)
            .map(|given| given.row(self.multipliers, now))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::ids::{Reputation, Silver};
    use super::super::super::message::Message as Lobby;
    use super::super::super::shared::Shared;
    use super::super::super::wire::tests::with;
    use super::super::message::tests::mission_row;
    use super::Faction::{BlackMarket, Border, Renaissance, Scavengers};
    use super::*;
    use crate::Value;

    /// The window among what the game tells the lobby.
    struct Window {
        shared: Shared,
        missions: Missions,
        now: Duration,
    }

    /// A day, as every mission has it.
    const DAY: u32 = 1440;

    fn row(faction: Faction, title: &str, minutes: u32) -> Value {
        let mission = with(&mission_row(), "faction_id", Some(faction.code().into()));
        let mission = with(&mission, "quest_label", Some(title.into()));
        with(&mission, "time_limit", Some(minutes.into()))
    }

    impl Window {
        /// A sign-in up to the first missions.
        fn new(active: Option<Faction>) -> Self {
            let mut window = Self {
                shared: Shared::default(),
                missions: Missions::new(),
                now: Duration::from_secs(90),
            };
            window.call(
                "set_quest_reward_multiplier",
                &[1.7f32.into(), 10.17f32.into()],
            );
            window.reputations(active);
            window
        }

        fn call(&mut self, name: &str, args: &[Value]) {
            let (_, message) = self.shared.told(Lobby::parse(name, args).unwrap());
            if let Some(Lobby::Missions(message)) = message {
                let asked = self.apply(Event::Told(message));
                assert_eq!(asked, None);
            }
        }

        fn apply(&mut self, event: Event) -> Option<Action> {
            self.missions.apply(event, &self.shared.factions, self.now)
        }

        fn input(&mut self, input: Input) -> Option<Action> {
            self.apply(Event::Input(input))
        }

        fn standing(&mut self, faction: Faction, refusal: &str) {
            let args = [
                faction.code().into(),
                0u32.into(),
                0u32.into(),
                refusal.into(),
            ];
            self.call("setup_player_progress", &args);
        }

        /// The server's `8E`, as 0x225A80 tells it.
        fn reputations(&mut self, active: Option<Faction>) {
            for faction in TABS {
                self.standing(faction, "");
            }
            let code = active.map_or(0, Faction::code);
            self.call("set_quest_active_faction", &[code.into()]);
            self.call("set_active_faction", &[code.into(), "".into()]);
        }

        /// The server's `92`, as 0x28DDD0 tells it.
        fn quests(&mut self, missions: &[(Faction, &str)]) {
            self.call("clear_quests", &[]);
            for &(faction, title) in missions {
                self.call("add_quest", &[row(faction, title, DAY)]);
            }
        }

        fn page(&self) -> Page {
            self.missions.page(&self.shared.factions)
        }

        fn rows(&self) -> Vec<Row<'_>> {
            self.missions.rows(&self.shared.factions, self.now)
        }

        fn titles(&self) -> Vec<&str> {
            self.rows().iter().map(|row| row.title).collect()
        }
    }

    const OPENED: Option<Action> = Some(Action::Shell(Shell::Opened(Subsystem::Missions)));

    fn joined(faction: Faction) -> Option<Action> {
        Some(Action::Missions(Call::Join(faction)))
    }

    #[test]
    fn the_missions_are_the_factions_in_the_games_order() {
        let mut window = Window::new(Some(Scavengers));
        assert_eq!(window.page(), Page::Missions(Scavengers));
        assert_eq!(window.titles(), [""; 0]);
        window.quests(&[
            (Scavengers, "Defend"),
            (Scavengers, "Accuracy"),
            (Scavengers, "Bring"),
        ]);
        assert_eq!(window.input(Input::Open), OPENED);
        assert_eq!(window.titles(), ["Defend", "Accuracy", "Bring"]);
        // A finished one is replaced, and all are told anew.
        window.quests(&[(Scavengers, "Accuracy"), (Scavengers, "Steal")]);
        assert_eq!(window.titles(), ["Accuracy", "Steal"]);
    }

    #[test]
    fn a_reward_is_multiplied_by_its_kind() {
        let mut window = Window::new(Some(Scavengers));
        window.quests(&[(Scavengers, "Defend")]);
        let rewards = |silver, points| {
            let with = BlackMarket;
            let points = Reputation(points);
            [
                Reward::Silver(Silver(silver)),
                Reward::Reputation { with, points },
            ]
        };
        assert_eq!(window.rows()[0].rewards[..2], rewards(5085, 85));
        assert!(matches!(
            window.rows()[0].rewards[2],
            Reward::Item { count: 1, .. }
        ));
        // Other gear, with the window open.
        window.call("set_quest_reward_multiplier", &[1.0.into(), 1.47.into()]);
        assert_eq!(window.rows()[0].rewards[..2], rewards(735, 50));
    }

    #[test]
    fn the_time_left_goes_down_with_the_clocks_minute() {
        let mut window = Window::new(Some(Scavengers));
        window.quests(&[(Scavengers, "Defend")]);
        // As the server sends one that ran out while a match was played.
        window.call("add_quest", &[row(Scavengers, "Bring", 0)]);
        for (seconds, left) in [
            (90, "24:00"),
            (119, "24:00"),
            (120, "23:59"),
            (3720, "22:59"),
            (60 * 1441, "00:00"),
            (60 * 5000, "00:00"),
        ] {
            window.now = Duration::from_secs(seconds);
            let shown = window.rows().into_iter().map(|row| row.left.to_string());
            assert_eq!(Vec::from_iter(shown), [left, "00:00"], "{seconds} s");
        }
    }

    #[test]
    fn a_faction_joined_shows_its_missions_once_they_come() {
        let mut window = Window::new(Some(Scavengers));
        window.quests(&[(Scavengers, "Defend")]);
        assert_eq!(window.input(Input::Look(Border)), None);
        assert_eq!(window.page(), Page::About(Border, Button::Join));
        assert_eq!(window.input(Input::Turn), None);
        assert_eq!(window.input(Input::Join), joined(Border));
        assert_eq!(window.input(Input::Look(Border)), None);
        assert_eq!(window.page(), Page::About(Border, Button::Join));

        window.reputations(Some(Border));
        assert_eq!(window.page(), Page::About(Border, Button::NoJoin));
        assert_eq!(window.input(Input::Join), None);
        assert_eq!(window.titles(), [""; 0]);
        window.quests(&[(Border, "Headshots")]);
        assert_eq!(window.page(), Page::Missions(Border));
        assert_eq!(window.titles(), ["Headshots"]);

        // One that has none to give now.
        window.input(Input::Look(Renaissance));
        assert_eq!(window.input(Input::Join), joined(Renaissance));
        window.reputations(Some(Renaissance));
        window.quests(&[]);
        assert_eq!(window.page(), Page::Missions(Renaissance));
        assert_eq!(window.titles(), [""; 0]);
    }

    #[test]
    fn another_faction_looked_at_while_joining_gives_way_to_the_one_joined() {
        let mut window = Window::new(Some(Scavengers));
        window.input(Input::Look(Border));
        assert_eq!(window.input(Input::Join), joined(Border));
        window.input(Input::Look(Renaissance));
        assert_eq!(window.page(), Page::About(Renaissance, Button::Join));
        window.reputations(Some(Border));
        assert_eq!(window.page(), Page::Missions(Border));
    }

    #[test]
    fn the_players_own_faction_turns_between_its_missions_and_itself() {
        let mut window = Window::new(Some(Scavengers));
        assert_eq!(window.input(Input::Join), None);
        window.input(Input::Turn);
        let about = Page::About(Scavengers, Button::Missions);
        assert_eq!(window.page(), about);
        // Told again after a match, with the window as it was left.
        window.reputations(Some(Scavengers));
        window.quests(&[(Scavengers, "Defend")]);
        window.input(Input::Open);
        assert_eq!(window.page(), about);
        assert_eq!(window.input(Input::Join), None);
        window.input(Input::Turn);
        assert_eq!(window.page(), Page::Missions(Scavengers));
        window.input(Input::Turn);
        window.input(Input::Look(Scavengers));
        assert_eq!(window.page(), Page::Missions(Scavengers));

        // Another faction's page stays over a closing, not over a telling.
        window.input(Input::Look(BlackMarket));
        window.input(Input::Open);
        assert_eq!(window.page(), Page::About(BlackMarket, Button::Join));
        window.reputations(Some(Scavengers));
        assert_eq!(window.page(), Page::Missions(Scavengers));
    }

    #[test]
    fn who_has_joined_none_chooses_among_the_first() {
        let mut window = Window::new(None);
        window.quests(&[]);
        assert_eq!(window.input(Input::Open), OPENED);
        assert_eq!(
            (window.page(), window.page().faction()),
            (Page::First, None)
        );
        assert_eq!(window.input(Input::Turn), None);
        assert_eq!(window.input(Input::Join), None);
        assert_eq!(window.page(), Page::First);

        window.input(Input::Look(FIRST[1]));
        assert_eq!(window.page(), Page::About(BlackMarket, Button::Join));
        assert_eq!(window.page().faction(), Some(BlackMarket));
        window.reputations(None);
        assert_eq!(window.page(), Page::About(BlackMarket, Button::Join));
        window.input(Input::Open);
        assert_eq!(window.page(), Page::First);

        window.input(Input::Look(BlackMarket));
        assert_eq!(window.input(Input::Join), joined(BlackMarket));
        window.reputations(Some(BlackMarket));
        window.quests(&[(BlackMarket, "Grenades")]);
        assert_eq!(window.page(), Page::Missions(BlackMarket));
    }

    #[test]
    fn a_faction_that_refuses_the_player_is_not_joined() {
        let mut window = Window::new(Some(Scavengers));
        window.standing(Border, "Locked");
        window.input(Input::Look(Border));
        assert_eq!(window.page(), Page::About(Border, Button::NoJoin));
        assert_eq!(window.input(Input::Join), None);
        window.standing(Border, "");
        assert_eq!(window.page(), Page::About(Border, Button::Join));
    }

    #[test]
    fn a_window_of_nothing_told_is_the_first_choice() {
        let shared = Shared::default();
        let missions = Missions::new();
        assert_eq!(missions.page(&shared.factions), Page::First);
        assert_eq!(missions.rows(&shared.factions, Duration::ZERO), []);
    }
}
