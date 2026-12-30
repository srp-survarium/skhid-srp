//! Whole sessions, against the server's answers: a page from the first place
//! on comes after the count and the own row (`dispatch.rs`, `ranking`).
use super::super::catalogue::entry::tests::rifle;
use super::super::catalogue::{Catalogue, icons::Icon, message::Message as Lists};
use super::super::message::Message as Told;
use super::super::player_info::action::Action as Kits;
use super::super::player_menu::Who;
use super::super::rooms::event::Who as Listed;
use super::super::wire::tests::object;
use super::action::Action as Call;
use super::event::{Action, Event, Input, Tab};
use super::message::Place;
use super::state::{Page, Players, Row};
use crate::Value;

const RIFLE: u32 = 3;

/// The window, and the ranking as the server has it: names by place.
struct Session {
    players: Players,
    ranking: Vec<String>,
}

fn row(place: u32, name: &str) -> Value {
    // The first ten have a favourite weapon.
    let (kills, weapon) = if place <= 10 {
        (500 - place, RIFLE)
    } else {
        (0, 0)
    };
    object([
        ("place", place.into()),
        ("nickname", name.into()),
        ("ranking", kills.into()),
        ("ranking_diff", (kills as i32 - weapon as i32).into()),
    ])
}

fn ask(from: u32, count: u8) -> Action {
    Action::Call(Call::Ask { from, count })
}

fn menu(name: &str, place: u32) -> Vec<Action> {
    vec![Action::Menu(Who::Listed(Listed {
        name: name.to_owned(),
        kits: Kits::Ranked(Place::at(place - 1)),
    }))]
}

impl Session {
    /// Signed in, as one of so many.
    fn new(place: u32, count: u32) -> Self {
        let mut session = Self {
            players: Players::default(),
            ranking: Vec::new(),
        };
        session.ranked(place, count);
        assert_eq!(session.counted(), []);
        // The page of the sign-in, which nobody asked for.
        let top = session.ranking.iter().zip(1..=100);
        let mut rows: Vec<_> = top.map(|(name, place)| row(place, name)).collect();
        rows.resize(255, row(1, "P1"));
        assert_eq!(session.told("ranking_set_data", Value::List(rows)), []);
        assert_eq!(session.players.page(), Page::Unasked);
        session
    }

    fn ranked(&mut self, place: u32, count: u32) {
        let name = |at| {
            if at == place {
                "Me".to_owned()
            } else {
                format!("P{at}")
            }
        };
        self.ranking = (1..=count).map(name).collect();
    }

    /// By the lobby's router, as every call comes.
    fn told(&mut self, name: &str, value: Value) -> Vec<Action> {
        match Told::parse(name, &[value]).unwrap() {
            Told::Players(message) => self.players.apply(Event::Told(message)),
            other => panic!("{other:?}"),
        }
    }

    fn does(&mut self, input: Input) -> Vec<Action> {
        self.players.apply(Event::Input(input))
    }

    fn counted(&mut self) -> Vec<Action> {
        let count = self.ranking.len() as u32;
        let mut asked = self.told("ranking_set_players_total_count", count.into());
        let own = self.ranking.iter().position(|name| name == "Me").unwrap();
        asked.extend(self.told("ranking_set_player", row(own as u32 + 1, "Me")));
        asked
    }

    /// The server's answer, and what is asked because of it.
    fn answered(&mut self, from: u32, count: u8) -> Vec<Action> {
        let asked = if from == 0 { self.counted() } else { vec![] };
        let names = self.ranking.iter().zip(1..).skip(from as usize);
        let rows = names
            .take(count.into())
            .map(|(name, place)| row(place, name));
        let rows = Value::List(rows.collect());
        assert_eq!(self.told("ranking_set_data", rows), []);
        asked
    }

    /// The tab's lines: a name, the own with a star, or a dash for a row
    /// that has not come.
    fn lines(&self) -> Vec<String> {
        let Page::Shown(rows) = self.players.page() else {
            panic!("{:?}", self.players.page())
        };
        let line = |row: Option<Row<'_>>| match row {
            None => "-".to_owned(),
            Some(row) if row.is_own => format!("*{}", row.player.name),
            Some(row) => row.player.name.clone(),
        };
        rows.into_iter().map(line).collect()
    }

    /// The first and the last place whose rows have come, and that all
    /// between have.
    fn held(&self) -> (usize, usize) {
        let lines = self.lines();
        let first = lines.iter().position(|line| line != "-").unwrap();
        let last = lines.iter().rposition(|line| line != "-").unwrap();
        assert!(lines[first..=last].iter().all(|line| line != "-"));
        (first, last)
    }
}

#[test]
fn the_top_is_asked_at_each_opening() {
    let mut session = Session::new(7, 5_000);
    assert_eq!(session.does(Input::Open), [ask(0, 100)]);
    assert_eq!(session.players.page(), Page::Waiting);
    assert_eq!(session.answered(0, 100), []);
    let lines = session.lines();
    assert_eq!((lines.len(), session.held()), (100, (0, 99)));
    assert_eq!((&*lines[0], &*lines[6], &*lines[99]), ("P1", "*Me", "P100"));
    // It holds all of it, however far the list moves.
    assert_eq!(session.does(Input::Scroll(80)), []);

    // Nothing of it is kept, and an answer to a closed window is dropped.
    assert_eq!(session.does(Input::Close), []);
    assert_eq!(session.answered(0, 100), []);
    assert_eq!(session.players.page(), Page::Unasked);
    session.ranked(3, 5_000);
    assert_eq!(session.does(Input::Open), [ask(0, 100)]);
    assert_eq!(session.players.page(), Page::Waiting);
    session.answered(0, 100);
    assert_eq!(session.lines()[2], "*Me");
}

#[test]
fn around_the_own_place_rows_are_asked_as_the_list_moves() {
    let mut session = Session::new(500, 5_000);
    session.does(Input::Open);
    session.answered(0, 100);
    // The own row is the tenth of the twenty in sight.
    let asked = session.does(Input::Tab(Tab::Mine));
    assert_eq!(asked, [ask(485, 30), Action::Scroll(40)]);
    assert_eq!(session.players.page(), Page::Waiting);
    session.answered(485, 30);
    let lines = session.lines();
    assert_eq!((lines.len(), session.held()), (100, (35, 64)));
    assert_eq!((&*lines[35], &*lines[49]), ("P486", "*Me"));

    // More than three rows from where it was asked last.
    assert_eq!(session.does(Input::Scroll(43)), []);
    assert_eq!(session.does(Input::Scroll(44)), [ask(515, 4)]);
    // The rows on their way are not asked for again.
    assert_eq!(session.does(Input::Scroll(48)), [ask(519, 4)]);
    session.answered(515, 4);
    session.answered(519, 4);
    assert_eq!(session.held(), (35, 72));
    assert_eq!(session.does(Input::Scroll(30)), [ask(475, 10)]);
    session.answered(475, 10);
    // As far as the league goes, and all that is in sight.
    assert_eq!(session.does(Input::Scroll(80)), [ask(525, 25)]);
    session.answered(525, 25);
    assert!(session.lines()[75..].iter().all(|line| line != "-"));
    assert_eq!(session.does(Input::Scroll(0)), [ask(450, 25)]);
    session.answered(450, 25);
    // The two that the jump passed over.
    assert_eq!(session.does(Input::Scroll(60)), [ask(523, 2)]);
    session.answered(523, 2);
    assert_eq!(session.held(), (0, 99));

    // Back and forth, with all of it told.
    assert_eq!(session.does(Input::Tab(Tab::Top)), [Action::Scroll(0)]);
    assert_eq!(session.lines()[0], "P1");
    let again = session.does(Input::Tab(Tab::Mine));
    assert_eq!(again, [Action::Scroll(40)]);

    // The tab stays when the window closes.
    session.does(Input::Close);
    assert_eq!(session.players.tab(), Tab::Mine);
    let asked = session.does(Input::Open);
    assert_eq!(asked, [ask(0, 100), ask(485, 30), Action::Scroll(40)]);
}

#[test]
fn a_league_ends_with_the_ranking() {
    // Place, count; the first place of the league, the first row in sight,
    // and what is asked past the first hundred.
    for (place, count, first, sight, asked) in [
        (30, 30, 1, 10, None),
        (5, 5_000, 1, 0, None),
        (50, 5_000, 1, 40, None),
        (100, 105, 6, 80, Some((100, 5))),
        (4_999, 5_000, 4_901, 80, Some((4_975, 25))),
    ] {
        let mut session = Session::new(place, count);
        assert_eq!(session.does(Input::Open), [ask(0, count.min(100) as u8)]);
        session.answered(0, 100);
        let mut expected = Vec::from_iter(asked.map(|(from, count)| ask(from, count)));
        expected.push(Action::Scroll(sight));
        assert_eq!(session.does(Input::Tab(Tab::Mine)), expected, "{place}");
        if let Some((from, count)) = asked {
            session.answered(from, count);
        }
        let own = session.lines().iter().position(|line| line == "*Me");
        assert_eq!(own, Some((place - first) as usize));
        assert_eq!(session.lines().len(), count.min(100) as usize);
    }
}

#[test]
fn rows_stand_at_their_own_places() {
    let mut session = Session::new(500, 5_000);
    session.does(Input::Open);
    session.does(Input::Tab(Tab::Mine));
    // The second answer first, and a shorter one than was asked.
    session.answered(485, 30);
    assert_eq!(session.held(), (35, 64));
    session.answered(0, 60);
    session.does(Input::Tab(Tab::Top));
    assert_eq!(session.held(), (0, 59));
    // Past the last player.
    assert_eq!(session.told("ranking_set_data", Value::List(vec![])), []);
    assert_eq!(session.held(), (0, 59));
}

#[test]
fn a_new_count_or_place_asks_for_what_it_brings() {
    // Somebody signed up since the count was told.
    let mut session = Session::new(3, 30);
    assert_eq!(session.does(Input::Open), [ask(0, 30)]);
    session.ranked(3, 31);
    assert_eq!(session.answered(0, 30), [ask(30, 1)]);
    session.answered(30, 1);
    assert_eq!((session.players.count(), session.held()), (31, (0, 30)));

    // Matches were played since the last page.
    let mut session = Session::new(500, 5_000);
    session.does(Input::Tab(Tab::Mine));
    session.does(Input::Open);
    session.ranked(300, 5_000);
    let asked = session.answered(0, 100);
    assert_eq!(asked, [ask(285, 30), Action::Scroll(40)]);
    session.answered(285, 30);
    assert_eq!(session.lines()[49], "*Me");
    assert_eq!(session.players.own().unwrap().place, Place::at(299));
}

#[test]
fn a_new_sign_in_asks_again_for_what_was_on_its_way() {
    let mut session = Session::new(500, 5_000);
    session.does(Input::Open);
    session.answered(0, 100);
    session.does(Input::Tab(Tab::Mine));
    session.answered(485, 30);
    assert_eq!(session.players.apply(Event::SignedIn), []);
    session.does(Input::Scroll(50));
    let again = session.players.apply(Event::SignedIn);
    assert_eq!(again, [ask(515, 10)]);
    session.does(Input::Close);
    assert_eq!(session.players.apply(Event::SignedIn), []);
}

#[test]
fn a_test_bot_has_no_place() {
    let mut session = Session::new(3, 5_000);
    session.told("ranking_set_player", row(0, "Bot"));
    assert_eq!(session.players.own(), None);
    assert_eq!(session.does(Input::OwnMenu), []);
    session.does(Input::Open);
    // The first hundred again.
    assert_eq!(session.does(Input::Tab(Tab::Mine)), [Action::Scroll(0)]);
}

#[test]
fn a_row_opens_the_menu_on_its_player() {
    let mut session = Session::new(500, 5_000);
    session.does(Input::Open);
    let on = |place: u32| Input::Menu(Place::at(place - 1));
    assert_eq!(session.does(on(4)), []);
    session.answered(0, 100);
    assert_eq!(session.does(on(4)), menu("P4", 4));
    assert_eq!(session.does(on(101)), []);
    assert_eq!(session.does(Input::OwnMenu), menu("Me", 500));
}

#[test]
fn a_favourite_weapon_has_the_inventorys_icon() {
    let mut catalogue = Catalogue::default();
    let list = [Value::List(vec![rifle()])];
    catalogue.told(Lists::parse("_itemDescriptor.setItemsDictionary", &list).unwrap());
    let own = |place| {
        let mut session = Session::new(place, 5_000);
        session.counted();
        session.players.own().unwrap().favourite
    };
    let favourite = own(7).unwrap();
    assert_eq!(favourite.kills, 493);
    let icon = favourite.icon(&catalogue);
    assert!(matches!(icon, Some(Icon::Weapon(_))), "{icon:?}");
    assert_eq!(favourite.icon(&Catalogue::default()), None);
    assert_eq!(own(11), None);
}
