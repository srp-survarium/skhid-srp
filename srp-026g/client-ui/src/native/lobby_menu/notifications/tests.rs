//! Whole sessions, in the order the server and the game bring them. The
//! rows are the game's and the lines of a replay the server's.
use super::super::action::Sound;
use super::super::ids::{Faction, Level, MatchId, Silver};
use super::super::message::{Message, tests::answer as routed};
use super::super::missions::message::tests::mission_row;
use super::super::results::message::tests::read_report;
use super::super::results::totals::Totals;
use super::super::wire::tests::{object, with};
use super::action::Action as Call;
use super::event::{Action, Event, Input};
use super::message::NoReplay;
use super::notice::{Ended, LineId, NewLevel, NewRank, Notice, PastMatch};
use super::popups::Life;
use super::replay::{Ending, Progress, Prompt};
use super::state::{History, Notifications};
use crate::Value;
use chrono::NaiveTime;
use std::num::NonZeroU64;
use std::time::Duration;

/// The id the server's own tests ask for.
const MATCH: MatchId = MatchId(0x1F07_C8FB);

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

struct Session {
    lobby: Notifications,
    now: Duration,
}

/// An important message as the game writes it, of any type.
fn important(kind: u32) -> Value {
    object([
        ("id", 9u32.into()),
        ("type", kind.into()),
        ("sender_name", "Scavengers".into()),
        ("message_body", "New goods are open to you".into()),
        ("faction_id", 1u32.into()),
        ("level", 2u32.into()),
        ("nickname", "Fox".into()),
        ("reward", 500u32.into()),
        ("skill_level", 14u32.into()),
        ("reward_amount", 3000u32.into()),
    ])
}

fn rank() -> NewRank {
    NewRank {
        faction: Faction::Scavengers,
        rank: 2,
        text: "New goods are open to you".into(),
    }
}

/// The report of `read_report` as a line.
fn played() -> PastMatch {
    let report = read_report();
    let at = NaiveTime::from_hms_opt(18, 42, 0).unwrap();
    PastMatch::new(&report, Totals::of(&report, []), at)
}

impl Session {
    fn new() -> Self {
        Self {
            lobby: Notifications::new(),
            now: ms(60_000),
        }
    }

    fn apply(&mut self, event: Event) -> Vec<Action> {
        self.lobby.apply(event, self.now)
    }

    fn input(&mut self, input: Input) -> Vec<Action> {
        self.apply(Event::Input(input))
    }

    /// As the game calls the lobby.
    fn call(&mut self, name: &str, args: &[Value]) -> Vec<Action> {
        match Message::parse(name, args) {
            Ok(Message::Notifications(message)) => self.apply(Event::Told(message)),
            other => panic!("{other:?}"),
        }
    }

    fn plain(&mut self, text: &str) {
        let label = format!("<white>{text}</white>");
        let line = object([("label", label.into())]);
        assert_eq!(self.call("add_notification", &[line]), []);
    }

    fn mission(&mut self, status: u32) {
        let row = with(&mission_row(), "status", Some(status.into()));
        let args = [0u32.into(), "quest_message".into(), row];
        assert_eq!(self.call("show_system_message", &args), []);
    }

    fn told_rank(&mut self) {
        let told = self.call("add_important_message", &[important(2)]);
        let sound = Action::Sound(Sound::Invitation);
        assert_eq!(told, [sound, Action::Rank(rank())]);
    }

    /// The server's answer to a poll.
    fn answer(&mut self, line: &str) -> Option<Prompt> {
        match routed(2_200_000_000, &[line]) {
            Ok(Message::Notifications(message)) => {
                assert_eq!(self.apply(Event::Told(message)), []);
            }
            other => panic!("{other:?}"),
        }
        self.lobby.prompt()
    }

    fn after(&mut self, passed: Duration) -> Vec<Action> {
        self.now += passed;
        self.apply(Event::Clock)
    }

    /// The popups' lines by number, from the top down, those that go apart.
    fn popups(&self) -> (Vec<usize>, Vec<usize>) {
        let shown = self.lobby.popups();
        let is_here = |life| matches!(life, Life::Here { .. });
        let (here, going): (Vec<_>, Vec<_>) = shown
            .map(|(line, _, life)| (line.0, is_here(life)))
            .partition(|&(_, here)| here);
        let lines = |popups: Vec<(usize, bool)>| popups.into_iter().map(|(line, _)| line);
        (lines(here).collect(), lines(going).collect())
    }

    fn here(&self) -> Vec<usize> {
        self.popups().0
    }

    fn line(&self, place: usize) -> &Notice {
        self.lobby.lines().nth(place).unwrap().1
    }
}

#[test]
fn each_kind_is_a_line_with_what_its_row_shows() {
    let mut session = Session::new();
    let sound = || Action::Sound(Sound::Invitation);
    session.plain("The clan was disbanded");
    session.mission(2);
    session.mission(3);
    assert_eq!(
        session.call("add_important_message", &[important(6)]),
        [sound()]
    );
    assert_eq!(session.apply(Event::Match(played())), []);
    session.told_rank();
    let level = NewLevel {
        level: Level(14),
        silver: Some(Silver(3000)),
    };
    assert_eq!(
        session.call("add_important_message", &[important(8)]),
        [sound(), Action::Level(level)]
    );

    let missions = [1, 2].map(|place| match session.line(place) {
        Notice::Mission(mission) => (&*mission.title, mission.ended, mission.rewards.len()),
        other => panic!("{other:?}"),
    });
    assert_eq!(
        missions,
        [
            ("Two wins", Ended::Completed, 2),
            ("Two wins", Ended::Failed, 2)
        ]
    );
    let Notice::Referral(referral) = session.line(3) else {
        panic!()
    };
    assert_eq!(
        (&*referral.nickname, referral.level, referral.reward),
        ("Fox", Level(2), Silver(500))
    );
    let Notice::Match(line) = session.line(4) else {
        panic!()
    };
    assert_eq!((&*line.map, line.won, line.score), ("Rudnya", true, [4, 8]));
    assert_eq!(
        (line.gave.silver, line.faction),
        (1206, Some(Faction::Scavengers))
    );
    assert_eq!(session.line(5), &Notice::Rank(rank()));
    assert_eq!(session.line(6), &Notice::Level(level));
    assert_eq!(session.apply(Event::Bought("AK-74".into())), []);
    assert_eq!(session.line(7), &Notice::Bought("AK-74".into()));

    // The plain ones and a match stay for 5 s, the others for 15.
    session.after(ms(5_000));
    assert_eq!(session.here(), [0, 1, 2, 3, 4, 5, 6, 7]);
    session.after(ms(1));
    assert_eq!(session.popups(), (vec![1, 2, 3, 5, 6], vec![0, 4, 7]));
    session.after(ms(10_000));
    assert_eq!(session.popups(), (vec![], vec![1, 2, 3, 5, 6]));
    session.after(ms(501));
    assert_eq!(session.popups(), (vec![], vec![]));
    assert_eq!(session.lobby.lines().len(), 8);
}

#[test]
fn a_popup_goes_at_its_time_its_cross_or_a_press_elsewhere() {
    let mut session = Session::new();
    for name in ["First", "Second", "Third"] {
        session.plain(name);
        session.after(ms(1_000));
    }
    let came = |place: u64| Life::Here {
        since: ms(60_000 + place * 1_000),
    };
    let lives: Vec<_> = session.lobby.popups().map(|(.., life)| life).collect();
    assert_eq!(lives, [came(0), came(1), came(2)]);

    // The cross of the middle one, still where it was as it fades.
    assert_eq!(session.input(Input::Dismiss(LineId(1))), []);
    let went = session.now;
    let lives: Vec<_> = session.lobby.popups().map(|(.., life)| life).collect();
    assert_eq!(lives, [came(0), Life::Going { since: went }, came(2)]);
    session.after(ms(500));
    assert_eq!(session.popups(), (vec![0, 2], vec![1]));
    // Pressed again it does not begin anew.
    session.input(Input::Dismiss(LineId(1)));
    session.after(ms(1));
    assert_eq!(session.popups(), (vec![0, 2], vec![]));
    session.input(Input::Dismiss(LineId(1)));
    assert_eq!(session.popups(), (vec![0, 2], vec![]));

    assert_eq!(session.input(Input::PressElsewhere), []);
    assert_eq!(session.popups(), (vec![], vec![0, 2]));
    session.plain("Fourth");
    assert_eq!(session.popups(), (vec![3], vec![0, 2]));
}

#[test]
fn the_oldest_popup_makes_room() {
    let mut session = Session::new();
    for _ in 0..15 {
        session.told_rank();
    }
    session.apply(Event::Crowded);
    session.apply(Event::Crowded);
    let (here, going) = session.popups();
    assert_eq!((here[0], here.len(), going), (2, 13, vec![0, 1]));
    let mut empty = Session::new();
    empty.apply(Event::Crowded);
    assert_eq!(empty.popups(), (vec![], vec![]));
}

/// The server's order after a match: the results come up, their report, and
/// what else the match brought.
#[test]
fn no_time_runs_under_the_results() {
    let mut session = Session::new();
    session.plain("Before the match");
    session.after(ms(4_000));
    assert_eq!(session.apply(Event::ResultsOpened), []);
    session.apply(Event::Match(played()));
    session.told_rank();
    session.mission(2);
    session.after(ms(60_000));
    // The press is on the results.
    session.input(Input::PressElsewhere);
    assert_eq!(session.here(), [0, 1, 2, 3]);
    // Its cross would do.
    session.input(Input::Dismiss(LineId(3)));
    assert_eq!(session.popups(), (vec![0, 1, 2], vec![3]));
    session.after(ms(501));
    assert_eq!(session.popups(), (vec![0, 1, 2], vec![]));

    // All have their whole time then, the first one too.
    assert_eq!(session.apply(Event::ResultsClosed), []);
    session.after(ms(4_999));
    session.plain("After them");
    // Closed once more it gives them no more.
    session.apply(Event::ResultsClosed);
    session.after(ms(2));
    assert_eq!(session.popups(), (vec![2, 4], vec![0, 1]));
    session.after(ms(5_000));
    assert_eq!(session.here(), [2]);
}

#[test]
fn history_keeps_the_lines_and_nothing_comes_up_over_it() {
    let mut session = Session::new();
    // Grey without a line.
    assert_eq!(session.input(Input::History), []);
    assert_eq!(session.input(Input::LeaveHistory), []);
    assert_eq!(session.lobby.history(), History::Closed);

    session.plain("First");
    session.input(Input::Dismiss(LineId(0)));
    session.plain("Second");
    assert_eq!(session.input(Input::History), [Action::HistoryOpened]);
    assert_eq!(session.lobby.history(), History::Open);
    // One on its way out goes on under it.
    assert_eq!(session.popups(), (vec![], vec![0]));
    session.told_rank();
    assert_eq!(session.popups(), (vec![], vec![0]));
    assert_eq!(session.input(Input::History), [Action::HistoryClosed]);
    session.plain("Fourth");
    assert_eq!(session.here(), [3]);

    session.input(Input::History);
    assert_eq!(session.input(Input::LeaveHistory), [Action::HistoryClosed]);
    assert_eq!(session.input(Input::LeaveHistory), []);
    let ids = session.lobby.lines().map(|(line, _)| line.0);
    assert_eq!(ids.collect::<Vec<_>>(), [0, 1, 2, 3]);
}

#[test]
fn a_press_opens_a_matchs_report_or_a_ranks_dialog() {
    let mut session = Session::new();
    session.plain("First");
    session.mission(2);
    session.call("add_important_message", &[important(6)]);
    session.call("add_important_message", &[important(8)]);
    session.told_rank();
    session.apply(Event::Match(played()));
    let press = |place| Input::Press(LineId(place));
    for place in 0..4 {
        assert_eq!(session.input(press(place)), [], "{place}");
    }
    assert_eq!(session.input(press(5)), [Action::Report(MatchId(4242))]);
    assert_eq!(session.here(), [0, 1, 2, 3, 4, 5]);
    // The rank's popup goes for its dialog.
    assert_eq!(session.input(press(4)), [Action::Rank(rank())]);
    assert_eq!(session.popups(), (vec![0, 1, 2, 3, 5], vec![4]));

    session.input(Input::History);
    assert_eq!(session.input(press(4)), [Action::Rank(rank())]);
    assert_eq!(session.input(press(5)), [Action::Report(MatchId(4242))]);
}

/// The calls of a prompt open for so many seconds, each a little late.
fn seconds(session: &mut Session, count: u32) -> Vec<Action> {
    let mut calls = Vec::new();
    for _ in 0..count {
        calls.extend(session.after(ms(1_000)));
    }
    calls
}

/// A session whose player just asked for the replay of `MATCH`.
fn asked() -> Session {
    let mut session = Session::new();
    let asked = session.input(Input::Watch(MATCH));
    assert_eq!(asked, [Action::Call(Call::AskReplay(MATCH))]);
    // The clock's steps are a little past each second from here on.
    session.after(ms(1));
    session
}

fn progress(prompt: Option<Prompt>) -> Progress {
    match prompt {
        Some(Prompt::Waiting(wait)) => wait.progress,
        other => panic!("{other:?}"),
    }
}

const POLL: Action = Action::Call(Call::PollReplay);

#[test]
fn a_replay_is_asked_for_made_ready_and_started() {
    let mut session = asked();
    assert_eq!(progress(session.lobby.prompt()), Progress::Asked);
    // One at a time.
    assert_eq!(session.input(Input::Watch(MatchId(7))), []);
    assert_eq!(seconds(&mut session, 1), [POLL]);
    let place = |place| Progress::BeingMade(NonZeroU64::new(place));
    for (line, expected) in [
        // The server was started again, or answers the ask before.
        ("R1;none;00000000;0", Progress::Asked),
        ("R1;ready;0000002a;12", Progress::Asked),
        ("R1;preparing;1f07c8fb;0", place(0)),
        ("R1;preparing;1f07c8fb;2", place(2)),
        ("R1;preparing;1f07c8fb;1", place(1)),
    ] {
        assert_eq!(progress(session.answer(line)), expected, "{line}");
        assert_eq!(seconds(&mut session, 1), [POLL]);
    }
    let Some(Prompt::Waiting(wait)) = session.lobby.prompt() else {
        panic!()
    };
    assert_eq!((session.now - wait.asked).as_secs(), 6);

    let ready = session.answer("R1;ready;1f07c8fb;4404019");
    assert_eq!(ready, Some(Prompt::Ready { bytes: 4_404_019 }));
    assert_eq!(seconds(&mut session, 5), []);
    // A late answer to the last poll.
    assert_eq!(session.answer("R1;ready;1f07c8fb;4404019"), ready);
    assert_eq!(session.input(Input::Accept), [Action::Call(Call::Download)]);
    assert_eq!(session.lobby.prompt(), Some(Prompt::Started));
    assert_eq!(seconds(&mut session, 5), []);
    assert_eq!(session.input(Input::Accept), []);
    assert_eq!(session.lobby.prompt(), None);
}

#[test]
fn a_replay_that_will_not_come_says_why() {
    let mut session = asked();
    for (word, why) in [
        ("not_recorded", NoReplay::NotRecorded),
        ("gone", NoReplay::Gone),
        ("not_yours", NoReplay::NotYours),
        ("old_game", NoReplay::OldGame),
        ("incompatible", NoReplay::Incompatible),
        ("busy", NoReplay::Busy),
        ("failed", NoReplay::Failed),
        ("off", NoReplay::Off),
    ] {
        let prompt = session.answer(&format!("R1;{word};1f07c8fb;0"));
        let ended = Prompt::Ended(Ending::Refused(why));
        assert_eq!(prompt, Some(ended));
        assert_eq!(seconds(&mut session, 2), []);
        // It can be asked for again.
        let again = session.input(Input::Watch(MATCH));
        assert_eq!(again, [Action::Call(Call::AskReplay(MATCH))]);
    }
}

#[test]
fn a_replay_is_waited_for_30_polls_or_3_minutes_or_until_closed() {
    let mut session = asked();
    let polls = seconds(&mut session, 30);
    assert_eq!(polls, vec![POLL; 30]);
    assert_eq!(seconds(&mut session, 1), []);
    let ended = |session: &Session| match session.lobby.prompt() {
        Some(Prompt::Ended(ending)) => ending,
        other => panic!("{other:?}"),
    };
    assert_eq!(ended(&session), Ending::NoAnswer);

    let mut session = asked();
    seconds(&mut session, 30);
    session.answer("R1;preparing;1f07c8fb;3");
    assert_eq!(seconds(&mut session, 149).len(), 149);
    assert_eq!(seconds(&mut session, 1), []);
    assert_eq!(ended(&session), Ending::StillBeingMade);

    // Closed, or Enter where there is nothing to download.
    for close in [Input::ClosePrompt, Input::Accept] {
        let mut session = asked();
        seconds(&mut session, 1);
        assert_eq!(session.input(close), []);
        assert_eq!(session.lobby.prompt(), None);
        assert_eq!(session.answer("R1;ready;1f07c8fb;12"), None);
        assert_eq!(seconds(&mut session, 3), []);
    }
}
