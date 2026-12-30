//! Whole sessions, over the trees players have. The rows are the game's
//! (`fill_character_data` 0x224420) and the server's (`preset_list`).
use super::super::action::Few;
use super::super::ids::{BranchId, SkillId};
use super::super::kits::{self, loadouts::Build};
use super::super::message::{Message, tests::answer as routed};
use super::super::wire::tests::object;
use super::super::{account, skills};
use super::action::{Action, Points, Ranks as Bought};
use super::board::{Counter, Lock, Standing};
use super::event::{Event, Input};
use super::ranks::Paid;
use super::state::{Refusal, Skills};
use crate::Value;
use std::time::Duration;

const SURVIVAL: BranchId = BranchId(2);
const TECHNICAL: BranchId = BranchId(3);
const ANOMALIES: BranchId = BranchId(4);

/// The account of `scripts/set-skill-points`: level 32, 22 points spent,
/// and a set worn for each of three trees.
const LEVEL: u32 = 32;
const OWN: [(u32, u32); 7] = [
    (201, 3),
    (204, 3),
    (208, 5),
    (209, 4),
    (342, 1),
    (502, 5),
    (512, 1),
];
const FIRST: &str = "S;1;0;201.3,204.3,208.5,209.4,342.1,502.5,512.1";
const SECOND: &str = "S;2;104;101.2,102.3,104.1";
const SETS: &str = "T;1;302.2,324.3,401.3,404.2,501.3,513.1,534.1";
const SURVIVAL_SET: &str = "P;3:5:1:st_srp_set_pathfinder";
const TECHNICAL_SET: &str = "P;4:5:4:st_srp_set_shturm";
const ANOMALIES_SET: &str = "P;5:5:2:st_srp_set_firefighter";
const WORN: [&str; 6] = [
    FIRST,
    SETS,
    SECOND,
    SURVIVAL_SET,
    TECHNICAL_SET,
    ANOMALIES_SET,
];

fn build(number: u32) -> Build {
    Build::numbered(number).unwrap()
}

fn rows<const N: usize>(rows: impl Iterator<Item = [(&'static str, Value); N]>) -> Value {
    Value::List(rows.map(object).collect())
}

/// The game's row of each skill.
fn tree() -> Vec<[u32; 7]> {
    let file = include_str!("tests/tree.tsv");
    let skill = |line: &str| {
        let fields: Vec<u32> = line
            .split('\t')
            .map(|field| field.parse().unwrap_or(0))
            .collect();
        fields.try_into().unwrap()
    };
    file.lines()
        .filter(|line| !line.starts_with('#'))
        .map(skill)
        .collect()
}

fn list(items: impl IntoIterator<Item = Value>) -> Value {
    Value::List(items.into_iter().collect())
}

struct Session {
    skills: Skills,
    now: Duration,
}

impl Session {
    /// The trees, as the lobby opens.
    fn opened() -> Self {
        let mut session = Self {
            skills: Skills::new(),
            now: Duration::from_secs(100),
        };
        let skills = tree()
            .into_iter()
            .map(|[id, column, row, ranks, needs, excludes, icon]| {
                let effects = (0..=ranks).map(|rank| rank.to_string().into());
                [
                    ("id", id.into()),
                    ("branch", (id / 100 - 1).into()),
                    ("branch_points", needs.into()),
                    ("max_value", ranks.into()),
                    ("name", format!("Skill {id}").into()),
                    ("description_2", list(effects)),
                    ("icon", icon.into()),
                    ("column", column.into()),
                    ("row", row.into()),
                    ("antiskills", list((excludes > 0).then(|| excludes.into()))),
                ]
            });
        session.told("fill_skills_properties", rows(skills));
        session
    }

    /// By the lobby's router, as every call comes.
    fn told(&mut self, name: &str, arg: Value) {
        let message = Message::parse(name, &[arg]).unwrap();
        self.route(message);
    }

    fn route(&mut self, message: Message) {
        let event = match &message {
            Message::Skills(message) => Event::Game(message.clone()),
            Message::Account(account::message::Message::Character(character)) => {
                Event::Level(character.level)
            }
            Message::Kits(kits::message::Message::Loadouts(list)) => Event::Loadouts(list),
            other => panic!("{other:?}"),
        };
        assert_eq!(self.skills.apply(event, self.now), None);
    }

    /// What the game says of the build worn, after every answer about it.
    fn character(&mut self, own: &[(u32, u32)]) {
        let of = |id| own.iter().find(|row| row.0 == id).map_or(0, |row| row.1);
        let ranks = tree()
            .into_iter()
            .map(|[id, ..]| [("id", id.into()), ("value", of(id).into())]);
        self.told("fill_skills", rows(ranks));
        let spent = |branch: u32| -> u32 {
            let in_it = |row: &&(u32, u32)| row.0 / 100 == branch + 1;
            own.iter().filter(in_it).map(|row| row.1).sum()
        };
        let branches = (0..5u32).map(|branch| {
            [
                ("id", branch.into()),
                ("points", spent(branch).into()),
                ("total_points", 31u32.into()),
                ("name", format!("Tree {branch}").into()),
            ]
        });
        self.told("fill_skills_progress", rows(branches));
        let all: u32 = (0..5).map(spent).sum();
        self.told(
            "fill_char_info",
            object([
                ("points_available", (LEVEL - all).into()),
                ("points_unlocked", LEVEL.into()),
                ("experience_current", 500u32.into()),
                ("experience_next_level", 2000u32.into()),
            ]),
        );
    }

    /// The server's list: what it answers, the build worn, and its rows.
    fn listed(&mut self, answer: &str, worn: u32, rows: &[&str]) {
        let head = format!("P2;L;{answer};1;0;-1");
        let first = format!("1;1;9;{worn}");
        let mut lines = vec![
            &*head, &*first, "2;0;-1;1", "3;0;-1;1", "4;0;-1;1", "5;0;-1;1",
        ];
        lines.extend(["K;1:0:0,2:0:0,3:0:0", "Q;1:0,2:0,3:0"]);
        lines.extend(rows);
        self.route(routed(2_090_000_000, &lines).unwrap());
    }

    /// The lobby as the account has it.
    fn up() -> Self {
        let mut session = Self::opened();
        session.character(&OWN);
        session.listed("0;0", 1, &WORN);
        session
    }

    fn input(&mut self, input: Input) -> Option<Action> {
        self.skills.apply(Event::Input(input), self.now)
    }

    fn pick(&mut self, skill: u32) -> (u8, u8) {
        assert_eq!(self.input(Input::Pick(SkillId(skill))), None);
        self.paid(skill)
    }

    fn back(&mut self, skill: u32) -> (u8, u8) {
        assert_eq!(self.input(Input::TakeBack(SkillId(skill))), None);
        self.paid(skill)
    }

    fn standing(&self, skill: u32) -> Standing {
        self.skills.board().standing(SkillId(skill)).unwrap()
    }

    /// Own ranks and a set's.
    fn paid(&self, skill: u32) -> (u8, u8) {
        match self.standing(skill) {
            Standing::Taken { paid, .. } => (paid.own, paid.set),
            _ => (0, 0),
        }
    }

    fn free(&self) -> u32 {
        match self.skills.board().counter() {
            Counter::Free(free) => free.count(),
            Counter::Spent(_) => panic!("another's"),
        }
    }

    /// Of the points a set gives to a tree.
    fn set_free(&self, branch: BranchId) -> Option<u32> {
        let purse = self.skills.board().set_purse(branch)?;
        Some(purse.free.count())
    }

    fn confirm(&mut self) -> Vec<(u32, u8, Points)> {
        let Some(Action::Apply(ranks)) = self.input(Input::Confirm) else {
            panic!("nothing is confirmed")
        };
        let row = |bought: &Bought| (bought.skill.0, bought.ranks, bought.with);
        ranks.as_slice().iter().map(row).collect()
    }
}

#[test]
fn before_the_list_the_build_worn_is_all_there_is() {
    let mut s = Session::opened();
    // No level yet: nothing to pay with.
    assert_eq!(s.standing(201), Standing::Open { next: None });
    s.character(&OWN);
    assert_eq!(s.free(), 10);
    assert_eq!(s.paid(208), (5, 0));
    assert_eq!(s.skills.board().spent(BranchId(1)), 15);
    assert_eq!(s.skills.names()[2], (SURVIVAL, "Tree 2".to_owned()));
    assert_eq!((s.skills.shown(), s.skills.buttons()), (None, None));
    assert_eq!(s.set_free(TECHNICAL), None);
    assert_eq!(s.input(Input::Choose(build(2))), None);
    assert_eq!(s.input(Input::Name(build(1), SkillId(201))), None);
    // An edit works without it.
    assert_eq!(s.pick(101), (1, 0));
    assert_eq!(s.confirm()[0], (101, 1, Points::Own));
}

#[test]
fn a_skill_is_locked_open_or_taken() {
    let mut s = Session::up();
    // The set's five open the second row, for any point.
    let own = Some(Points::Own);
    assert_eq!(s.standing(411), Standing::Open { next: own });
    let needs = |needs| Standing::Locked(Lock::Row { needs });
    assert_eq!(s.standing(422), needs(8));
    assert_eq!(s.standing(441), needs(16));
    let taken = |own, set, next| Standing::Taken {
        paid: Paid { own, set },
        next,
    };
    assert_eq!(s.standing(404), taken(0, 2, None));
    assert_eq!(s.standing(209), taken(4, 0, own));
    assert_eq!(s.skills.board().standing(SkillId(206)), None);
    // Each of the two locks the other.
    s.pick(413);
    let by = |by| Standing::Locked(Lock::Excluded { by: SkillId(by) });
    assert_eq!(s.standing(414), by(413));
    assert_eq!(s.pick(414), (0, 0));
    assert_eq!(s.back(413), (0, 0));
    assert_eq!(s.pick(414), (1, 0));
    assert_eq!(s.standing(413), by(414));
}

/// The clicks of `SetPointsHarness.as`.
#[test]
fn own_points_go_first_and_a_sets_last() {
    let mut s = Session::up();
    assert_eq!((s.free(), s.set_free(TECHNICAL)), (10, Some(0)));
    for (skill, paid) in [
        (411, (1, 0)),
        (411, (2, 0)),
        (411, (3, 0)),
        // At its last rank.
        (411, (3, 0)),
        (412, (1, 0)),
        (413, (1, 0)),
        (413, (2, 0)),
        (422, (1, 0)),
        (423, (1, 0)),
        (431, (1, 0)),
        (431, (2, 0)),
    ] {
        assert_eq!(s.pick(skill), paid, "{skill}");
    }
    assert_eq!(s.free(), 0);
    assert_eq!(s.standing(402), Standing::Open { next: None });
    assert_eq!(s.pick(402), (0, 0));
    // Back they come the other way round.
    assert_eq!(s.back(404), (0, 1));
    assert_eq!((s.free(), s.set_free(TECHNICAL)), (0, Some(1)));
    assert_eq!(s.back(431), (1, 0));
    assert_eq!(s.pick(402), (1, 0));
    assert_eq!(s.pick(402), (1, 1));
    assert_eq!((s.free(), s.set_free(TECHNICAL)), (0, Some(0)));
    assert_eq!(s.back(402), (1, 0));
    // A set's points are its tree's alone.
    assert_eq!(s.pick(101), (0, 0));
}

#[test]
fn a_point_that_holds_a_row_open_is_not_taken_back() {
    let mut s = Session::up();
    s.pick(411);
    // Four of the five are enough for it.
    assert_eq!(s.back(404), (0, 1));
    assert_eq!(s.skills.refusal(), None);
    let refused = Refusal {
        skill: SkillId(401),
        holds: vec![SkillId(411)],
    };
    assert_eq!(s.back(401), (0, 3));
    assert_eq!(s.skills.refusal(), Some(&refused));
    s.input(Input::Leave);
    assert_eq!(s.skills.refusal(), None);
    for input in [Input::Open(SURVIVAL), Input::Cancel] {
        s.back(401);
        s.input(input);
        assert_eq!(s.skills.refusal(), None, "{input:?}");
    }
    // With nothing left to hold, it goes.
    assert_eq!(s.back(401), (0, 2));
    // There is none to take back.
    assert_eq!(s.back(402), (0, 0));
    assert_eq!(s.skills.refusal(), None);
}

#[test]
fn confirm_sends_the_build_whole() {
    let mut s = Session::up();
    // The technical set is taken off. Its ranks stay in the build.
    let rows = [FIRST, SETS, SECOND, SURVIVAL_SET, ANOMALIES_SET];
    s.listed("0;0", 1, &rows);
    assert_eq!((s.paid(401), s.set_free(TECHNICAL)), ((0, 0), None));
    assert!(!s.skills.is_changed());
    assert_eq!(s.input(Input::Confirm), None);
    s.back(302);
    s.back(302);
    s.pick(302);
    s.pick(101);
    s.pick(503);
    // The four of 209 hold the row of 208 open.
    assert_eq!(s.back(209), (4, 0));
    s.back(208);
    assert!(s.skills.is_changed());
    use Points::{Own, Set};
    let sent = [
        // The first and second trees, in the game's order.
        (101, 1, Own),
        (201, 3, Own),
        (204, 3, Own),
        (208, 4, Own),
        (209, 4, Own),
        // A point taken back and spent again is an own one.
        (302, 1, Own),
        (324, 3, Set),
        (342, 1, Own),
        // The fifth, before the fourth.
        (501, 3, Set),
        (502, 5, Own),
        (512, 1, Own),
        (513, 1, Set),
        (534, 1, Set),
        (503, 1, Own),
        // The set's nobody wears.
        (401, 3, Set),
        (404, 2, Set),
    ];
    assert_eq!(s.confirm(), sent);
    // Once, until something else is changed.
    assert!(!s.skills.is_changed());
    assert_eq!(s.input(Input::Confirm), None);
    assert_eq!(s.paid(101), (1, 0));
    s.input(Input::Cancel);
    assert_eq!(s.paid(101), (1, 0));
    // Everything taken back is a build too.
    let mut s = Session::opened();
    s.character(&[(101, 1)]);
    s.back(101);
    let nothing = Few::new(vec![]).unwrap();
    assert_eq!(s.input(Input::Confirm), Some(Action::Apply(nothing)));
}

#[test]
fn the_server_takes_or_refuses_what_is_confirmed() {
    let mut s = Session::up();
    s.pick(101);
    s.confirm();
    s.character(&[&OWN[..], &[(101, 1)]].concat());
    assert_eq!((s.paid(101), s.free()), ((1, 0), 9));
    // Refused, it says the ranks as they are.
    s.pick(101);
    s.confirm();
    s.character(&[&OWN[..], &[(101, 1)]].concat());
    assert_eq!((s.paid(101), s.free()), ((1, 0), 9));
    assert!(!s.skills.is_changed());
}

#[test]
fn the_answer_to_the_first_confirm_ends_a_second_edit() {
    let mut s = Session::up();
    s.pick(101);
    s.confirm();
    // Made on what was sent, it holds both.
    s.pick(102);
    assert!(s.skills.is_changed());
    let both = [&OWN[..], &[(101, 1), (102, 1)]].concat();
    s.character(&both[..8]);
    assert_eq!((s.paid(101), s.paid(102)), ((1, 0), (0, 0)));
    assert!(!s.skills.is_changed());
    // Confirmed before the answer, it has its own.
    s.pick(102);
    assert_eq!(
        s.confirm()[..2],
        [(101, 1, Points::Own), (102, 1, Points::Own)]
    );
    s.character(&both);
    assert_eq!((s.paid(101), s.paid(102)), ((1, 0), (1, 0)));
}

#[test]
fn cancel_shows_the_ranks_as_they_are() {
    let mut s = Session::up();
    s.pick(411);
    s.back(324);
    s.input(Input::Cancel);
    assert_eq!((s.paid(411), s.paid(324)), ((0, 0), (0, 3)));
    assert_eq!((s.free(), s.set_free(SURVIVAL)), (10, Some(0)));
    assert!(!s.skills.is_changed());
    // Taken and given back is no change, but a set's point for an own one is.
    s.pick(411);
    s.back(411);
    assert!(!s.skills.is_changed());
    s.back(324);
    s.pick(324);
    assert_eq!(s.paid(324), (1, 2));
    assert!(s.skills.is_changed());
}

#[test]
fn another_build_is_shown_until_the_server_answers() {
    let mut s = Session::up();
    let shown = |s: &Session| s.skills.shown().unwrap().number();
    assert_eq!(s.input(Input::Choose(build(1))), None);
    s.pick(411);
    // What was picked in the first is gone.
    assert_eq!(
        s.input(Input::Choose(build(2))),
        Some(Action::Choose(build(2)))
    );
    assert_eq!((shown(&s), s.free()), (2, 26));
    assert_eq!((s.paid(102), s.paid(401)), ((3, 0), (0, 0)));
    assert_eq!(s.set_free(TECHNICAL), Some(5));
    assert!(!s.skills.is_changed());
    // A list that answers something else leaves it.
    s.listed("9;1", 1, &WORN);
    assert_eq!(shown(&s), 2);
    // Taken: the build's ranks, then the list.
    s.character(&[(101, 2), (102, 3), (104, 1)]);
    s.listed("7;2", 2, &WORN);
    assert_eq!((shown(&s), s.free()), (2, 26));
    // Refused, on the way to a match.
    s.input(Input::Choose(build(3)));
    assert_eq!((shown(&s), s.free()), (3, 32));
    s.listed("8;3", 2, &WORN);
    assert_eq!((shown(&s), s.paid(102)), (2, (3, 0)));
    // Lost: the first list after five seconds ends it.
    s.input(Input::Choose(build(3)));
    s.now += Duration::from_secs(5);
    s.listed("0;0", 2, &WORN);
    assert_eq!(shown(&s), 3);
    s.now += Duration::from_millis(1);
    s.listed("0;0", 2, &WORN);
    assert_eq!(shown(&s), 2);
}

#[test]
fn a_build_is_named_by_a_skill() {
    let mut s = Session::up();
    let icon = |s: &Session, number: u32| {
        let button = s.skills.buttons().unwrap()[number as usize - 1];
        let id = |skill: Option<SkillId>| skill.map(|skill| skill.0);
        (id(button.named), id(button.icon), button.spent)
    };
    // Of two skills of five ranks the one of the deeper row.
    assert_eq!(icon(&s, 1), (None, Some(208), 22));
    assert_eq!(icon(&s, 2), (Some(104), Some(104), 6));
    assert_eq!(icon(&s, 3), (None, None, 0));
    let named = |skill: Option<u32>| {
        Some(Action::Icon {
            build: build(1),
            skill: skill.map(SkillId),
        })
    };
    let press = Input::Name(build(1), SkillId(502));
    assert_eq!(s.input(press), named(Some(502)));
    assert_eq!(icon(&s, 1), (Some(502), Some(502), 22));
    // Pressed again, it is named by none.
    assert_eq!(s.input(press), named(None));
    assert_eq!(icon(&s, 1), (None, Some(208), 22));
    s.input(press);
    s.listed("0;0", 1, &WORN);
    assert_eq!(icon(&s, 1).0, Some(502));
    // The answer has the icon as it now is: here, refused.
    s.listed("10;1", 1, &WORN);
    assert_eq!(icon(&s, 1).0, None);
    s.input(press);
    s.now += Duration::from_secs(6);
    s.listed("0;0", 1, &WORN);
    assert_eq!(icon(&s, 1).0, None);
}

#[test]
fn a_tree_with_own_points_can_be_reset() {
    let mut s = Session::up();
    let reset = |s: &mut Session, branch| {
        s.input(Input::Open(branch));
        s.input(Input::Reset)
    };
    assert_eq!(s.skills.open(), BranchId(0));
    assert_eq!(reset(&mut s, ANOMALIES), Some(Action::Reset(ANOMALIES)));
    // All the technical tree has is a set's.
    assert_eq!(reset(&mut s, TECHNICAL), None);
    // A point not confirmed is not the server's to take back.
    s.pick(411);
    assert_eq!(s.input(Input::Reset), None);
}

#[test]
fn an_edit_lasts_as_long_as_what_it_was_made_on() {
    let mut s = Session::up();
    s.back(404);
    s.pick(411);
    s.listed("0;0", 1, &WORN);
    assert_eq!((s.paid(404), s.paid(411)), ((0, 1), (1, 0)));
    // The set is off: the ranks it paid are out of the window, and its
    // points never below none.
    s.listed("0;0", 1, &[FIRST, SETS, SURVIVAL_SET, ANOMALIES_SET]);
    assert!(!s.skills.is_changed());
    assert_eq!((s.paid(404), s.paid(411)), ((0, 0), (0, 0)));
    assert_eq!((s.free(), s.set_free(TECHNICAL)), (10, None));
    // The trees anew, as the lobby opens again after a match.
    s.pick(101);
    let free = s.free();
    s.skills
        .apply(Event::Game(skills::message::Message::Tree(vec![])), s.now);
    assert!(!s.skills.is_changed() && s.free() > free);
}

#[test]
fn another_players_build_is_only_looked_at() {
    let s = Session::up();
    let ranks = [(401, 3), (404, 1), (411, 2)].map(|(skill, ranks)| (SkillId(skill), ranks));
    let board = s.skills.board_of(&ranks).unwrap();
    assert_eq!(board.counter(), Counter::Spent(6));
    assert_eq!(board.set_purse(TECHNICAL), None);
    assert_eq!(
        board.standing(SkillId(411)),
        Some(Standing::Taken {
            paid: Paid { own: 2, set: 0 },
            next: None
        })
    );
    assert_eq!(
        board.standing(SkillId(402)),
        Some(Standing::Open { next: None })
    );
    // No skill of these trees, and more ranks than it has.
    for foreign in [(206, 1), (411, 4)] {
        assert!(
            s.skills
                .board_of(&[(SkillId(foreign.0), foreign.1)])
                .is_none()
        );
    }
}
