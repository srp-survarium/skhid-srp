//! A short scene in a match: whom it waits for, what holds it off, who can skip it and what the panels are told.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use mission::map::Position;
use mission::{Drawn, Name};

use super::super::in_play::{Due, InPlay, Scene};
use super::super::meadow::{Bell, Meadow, drawn};
use super::super::run::Camera;
use super::super::tell::Around;
use super::super::watch::{Eye, Lying, Player, Sight};

/// Where the players stand: how far each is from the scene's mark, which of them are down, and whether a foe near the
/// mark is alarmed.
#[derive(Default)]
struct Ground {
    metres: BTreeMap<usize, f64>,
    down: BTreeSet<usize>,
    is_foe_alarmed: bool,
    /// The man who holds each post.
    holders: BTreeMap<Name, usize>,
}

impl Around for Ground {
    fn place_of(&self, _: &Name) -> Option<usize> {
        Some(7)
    }

    fn distance(&self, player: usize, _: &Name) -> Option<f64> {
        self.metres.get(&player).copied()
    }

    fn away(&self, player: usize, _: Position) -> Option<f64> {
        self.metres.get(&player).copied()
    }

    fn is_foe_alarmed_within(&self, _: Position, _: f64) -> bool {
        self.is_foe_alarmed
    }
}

const CHAT: &str = "
    mark at=bridge
    needs calm-within=30 together=10 wait=5
    actors baker
    shot close=baker for=3 {
        say baker \"One two three four five six seven eight nine ten eleven twelve.\"
    }
    captions-only {
        say baker \"Another time.\"
    }";

fn mission() -> Arc<Drawn> {
    let stage = "
    on entered {
        show chat
    }
    on done=chat {
        hint \"Go now.\"
    }
    on enter=orchard {
        win
    }";
    let bell = Bell {
        stages: &[("low", stage)],
        cutscene: Some(("chat", CHAT)),
        humans: Some((1, 3)),
        ..Bell::default()
    };
    drawn(bell.compiled())
}

struct Show {
    play: InPlay,
    ground: Ground,
    at: Duration,
    /// All that the panels have been told since this was last looked at.
    told: Vec<(usize, String)>,
    camera: Option<Camera>,
    /// So long after the one before the match looks again.
    step: Duration,
    /// The timeline, as the server's log gets it.
    noted: Vec<String>,
}

impl Show {
    /// The story begins with a player at each place, so far from the mark, each with his panel.
    fn of(players: &[(usize, f64)]) -> Show {
        Show::with(mission(), players)
    }

    fn with(mission: Arc<Drawn>, players: &[(usize, f64)]) -> Show {
        let ground = Ground { metres: players.iter().copied().collect(), ..Ground::default() };
        let begun = scene(Duration::ZERO, &ground, |scene| InPlay::begin(mission, scene));
        let (play, _) = begun.unwrap_or_else(|why| panic!("{why}"));
        let step = Duration::from_millis(100);
        let mut show = Show { play, ground, at: Duration::ZERO, told: Vec::new(), camera: None, step, noted: Vec::new() };
        for &(place, _) in players {
            show.says(place, "L en");
        }
        show
    }

    fn says(&mut self, from: usize, line: &str) {
        let due = scene(self.at, &self.ground, |scene| self.play.panel_says(from, line, scene));
        self.takes(due);
    }

    /// The match goes on to this second, ten looks a second.
    fn goes_on_to(&mut self, second: f64) {
        while self.at + self.step / 2 < Duration::from_secs_f64(second) {
            self.at += self.step;
            let due = scene(self.at, &self.ground, |scene| self.play.round(scene));
            self.takes(due);
        }
    }

    fn takes(&mut self, due: Due) {
        self.camera = due.camera.map(|(_, camera)| camera);
        self.noted.extend(due.noted.iter().map(|note| note.to_string()));
        self.told.extend(due.told.into_iter().map(|told| (told.to, told.line)));
    }

    /// The lines of this kind that this player's panel got since this was last asked.
    fn lines(&mut self, to: usize, kind: &str) -> Vec<String> {
        let (of_it, others) = std::mem::take(&mut self.told)
            .into_iter()
            .partition(|(place, line)| *place == to && line.starts_with(kind));
        self.told = others;
        let lines: Vec<(usize, String)> = of_it;
        lines.into_iter().map(|(_, line)| line).collect()
    }

    fn is_skipped(&self) -> bool {
        self.camera == Some(Camera::Black { next: None })
    }
}

fn scene<T>(at: Duration, ground: &Ground, does: impl FnOnce(&Scene) -> T) -> T {
    // At the bridge, and clear of the orchard, whose edge is 5 m from the tree.
    let feet = Position { x: 6.0, y: 0.0, z: 0.0 };
    let player = Player {
        feet,
        eye: Eye { at: Position { y: 1.5, ..feet }, ahead: Position { x: 1.0, y: 0.0, z: 0.0 } },
        medkit: false,
        health: 1.0,
        presses: Vec::new(),
    };
    let places = ground.metres.keys();
    let (down, players): (Vec<usize>, Vec<usize>) = places.copied().partition(|place| ground.down.contains(place));
    does(&Scene {
        sight: Sight {
            at,
            players: players.into_iter().map(|place| (place, player.clone())).collect(),
            down: down.into_iter().map(|place| (place, Lying { feet, medkit: false })).collect(),
            dead: BTreeSet::new(),
            dead_men: Default::default(),
            men: Default::default(),
            under_fire: Default::default(),
            threatened: Default::default(),
            threatened_men: Default::default(),
            shots: Default::default(),
            blasts: Default::default(),
            characters: BTreeMap::new(),
            friends: BTreeMap::new(),
            groups_call: Vec::new(),
            things: BTreeMap::new(),
            doors: Default::default(),
            waiting: Default::default(),
            is_clear: &|_, _| true,
        },
        world: &Meadow { holders: ground.holders.clone(), ..Meadow::default() },
        around: ground,
        done: &[],
        wrecked: &[],
        at_work: &[],
        held_for: Duration::ZERO,
    })
}

#[test]
fn it_begins_when_all_stand_near_its_mark_and_is_done_when_it_is_over() {
    let mut show = Show::of(&[(0, 2.0), (3, 20.0)]);
    show.goes_on_to(1.0);
    assert_eq!(show.camera, None);
    show.ground.metres.insert(3, 4.0);
    show.goes_on_to(1.2);
    assert_eq!(show.camera, Some(Camera::Own));
    assert_eq!(show.lines(3, "X"), ["X 0 2 0|"]);
    show.goes_on_to(20.0);
    assert_eq!(show.camera, None);
    assert_eq!(show.lines(3, "X"), ["X -|"]);
    assert!(show.lines(3, "H").iter().any(|line| line.contains("Go now.")));
}

#[test]
fn a_player_down_or_an_alarmed_foe_holds_it_off_and_then_it_is_captions_only() {
    for make_unfit in [
        |ground: &mut Ground| {
            ground.down.insert(3);
        },
        |ground: &mut Ground| ground.is_foe_alarmed = true,
    ] {
        let mut show = Show::of(&[(0, 2.0), (3, 20.0)]);
        show.ground.metres.insert(3, 2.0);
        make_unfit(&mut show.ground);
        show.goes_on_to(4.0);
        assert_eq!(show.camera, None);
        assert_eq!(show.lines(0, "S"), [""; 0]);
        show.goes_on_to(6.0);
        assert_eq!(show.camera, None);
        let said = show.lines(0, "S");
        assert!(said.len() == 1 && said[0].ends_with("|Another time."), "{said:?}");
        assert_eq!(show.lines(0, "X"), [""; 0]);
    }
}

#[test]
fn a_shot_lasts_as_long_as_its_lines_need() {
    let mut show = Show::of(&[(0, 2.0)]);
    show.goes_on_to(3.0);
    // Twelve words take longer to read than the shot's three seconds.
    let Some(Camera::Shot { shot: 0, lasts }) = show.camera else {
        panic!("no shot: {:?}", show.camera);
    };
    assert_eq!(lasts, Duration::from_millis(5_500));
}

#[test]
fn a_player_alone_skips_it_at_once() {
    let mut show = Show::of(&[(0, 2.0)]);
    show.goes_on_to(0.5);
    assert_eq!(show.lines(0, "X"), ["X 0 1 0|"]);
    show.says(0, "X");
    assert!(show.is_skipped());
}

#[test]
fn of_two_players_the_owner_of_the_room_skips_it() {
    let mut show = Show::of(&[(0, 2.0), (3, 2.0)]);
    show.goes_on_to(0.5);
    show.says(3, "X");
    assert!(!show.is_skipped());
    assert_eq!(show.lines(0, "X"), ["X 0 2 0|", "X 1 2 0|"]);
    assert_eq!(show.lines(3, "X"), ["X 0 2 0|", "X 1 2 1|"]);
    show.says(0, "X");
    assert!(show.is_skipped());
}

#[test]
fn of_three_players_two_skip_it() {
    let mut show = Show::of(&[(0, 2.0), (3, 2.0), (4, 2.0)]);
    show.goes_on_to(0.5);
    show.says(3, "X");
    show.says(3, "X");
    assert!(!show.is_skipped());
    show.says(4, "X");
    assert!(show.is_skipped());
}

#[test]
fn a_player_who_comes_back_during_it_is_told_the_count_again() {
    let mut show = Show::of(&[(0, 2.0), (3, 2.0)]);
    show.goes_on_to(0.5);
    show.says(3, "X");
    show.lines(3, "X");
    show.play.panel_leaves(3);
    show.goes_on_to(1.0);
    show.says(3, "L en");
    show.goes_on_to(1.2);
    assert_eq!(show.lines(3, "X"), ["X 1 2 1|"]);
}

/// The scene with a part that whoever holds the post `door` plays.
const CAST: &str = "
    mark at=bridge
    needs calm-within=30 together=10 wait=60
    actors baker
    role keeper holder-of=door if-nobody=skip
    shot close=keeper for=3 {
        say keeper \"Here.\"
    }
    captions-only {
        say keeper \"Another time.\"
    }";

const SHOWS_ONE: &str = "
    on entered {
        show chat
    }
    on done=chat {
        hint \"Go now.\"
    }
    on enter=orchard {
        win
    }";

const SHOWS_TWO: &str = "
    on entered {
        show chat
        show talk
    }
    on done=chat {
        hint \"Go now.\"
    }
    on done=talk {
        hint \"And again.\"
    }
    on enter=orchard {
        win
    }";

fn casting(chat: &str, second: Option<(&str, &str)>) -> Arc<Drawn> {
    let stage = if second.is_some() { SHOWS_TWO } else { SHOWS_ONE };
    let bell = Bell { stages: &[("low", stage)], cutscene: Some(("chat", chat)), second, ..Bell::default() };
    drawn(bell.compiled())
}

/// One player at the mark, with nobody at the post, and looks so far apart.
fn waiting(mission: Arc<Drawn>, tick_ms: u64) -> Show {
    let mut show = Show::with(mission, &[(0, 2.0)]);
    show.step = Duration::from_millis(tick_ms);
    show
}

fn man(show: &mut Show) {
    show.ground.holders.insert(Name::new("door").unwrap(), 0);
}

fn heard(show: &mut Show, words: &str) -> usize {
    show.lines(0, "H").iter().filter(|line| line.contains(words)).count()
}

const TICKS: [u64; 2] = [25, 20];

#[test]
fn one_whose_part_is_held_at_once_starts_at_once() {
    for tick in TICKS {
        let mut show = waiting(casting(CAST, None), tick);
        man(&mut show);
        show.goes_on_to(0.1);
        assert_eq!(show.camera, Some(Camera::Own), "at {tick} ms");
    }
}

#[test]
fn one_whose_part_is_held_later_starts_then_and_nothing_hears_it_done_before() {
    for tick in TICKS {
        let mut show = waiting(casting(CAST, None), tick);
        show.goes_on_to(3.0);
        assert_eq!((show.camera, heard(&mut show, "Go now.")), (None, 0), "at {tick} ms");
        man(&mut show);
        show.goes_on_to(3.1);
        assert_eq!((show.camera, heard(&mut show, "Go now.")), (Some(Camera::Own), 0), "at {tick} ms");
        show.goes_on_to(30.0);
        assert_eq!((show.camera, heard(&mut show, "Go now.")), (None, 1), "at {tick} ms");
    }
}

#[test]
fn one_whose_part_is_never_held_is_given_up_after_its_time_and_is_done() {
    for tick in TICKS {
        for (chat, seconds) in [(CAST.to_owned(), 15.0), (CAST.replace("actors baker", "actors baker\n    role other holder-of=door"), 15.0)] {
            let mut show = waiting(casting(&chat, None), tick);
            show.goes_on_to(seconds - 0.1);
            assert_eq!(heard(&mut show, "Go now."), 0, "at {tick} ms");
            show.goes_on_to(seconds + 0.1);
            assert_eq!((show.camera, heard(&mut show, "Go now.")), (None, 1), "at {tick} ms");
            let warned = show.noted.iter().filter(|note| note.contains("is given up") && note.contains("'door'"));
            assert_eq!(warned.count(), 1, "{:?}", show.noted);
        }
    }
}

#[test]
fn one_whose_holder_dies_before_the_players_come_is_given_up() {
    for tick in TICKS {
        let mut show = waiting(casting(CAST, None), tick);
        show.ground.metres.insert(0, 50.0);
        man(&mut show);
        show.goes_on_to(2.0);
        show.ground.holders.clear();
        show.goes_on_to(14.9);
        assert_eq!(heard(&mut show, "Go now."), 0, "at {tick} ms");
        show.ground.metres.insert(0, 2.0);
        show.goes_on_to(15.2);
        assert_eq!((show.camera, heard(&mut show, "Go now.")), (None, 1), "at {tick} ms");
    }
}

#[test]
fn an_alarm_while_a_part_is_waited_for_gives_the_scene_up_for_good() {
    for tick in TICKS {
        let mut show = waiting(casting(CAST, None), tick);
        show.goes_on_to(2.0);
        show.ground.is_foe_alarmed = true;
        show.goes_on_to(2.2);
        assert_eq!((show.camera, heard(&mut show, "Go now.")), (None, 1), "at {tick} ms");
        assert!(show.noted.iter().any(|note| note.contains("the men are alarmed")), "{:?}", show.noted);
        show.ground.is_foe_alarmed = false;
        man(&mut show);
        show.goes_on_to(5.0);
        assert_eq!(show.camera, None, "at {tick} ms");
    }
}

#[test]
fn the_words_of_cast_wait_say_how_long() {
    let chat = CAST.to_owned();
    let bell = Bell { stages: &[("low", SHOWS_ONE)], cutscene: Some(("chat", &chat)), ..Bell::default() };
    let mut mission = bell.compiled();
    let cutscene = mission.cutscenes.get_mut(&Name::new("chat").unwrap()).unwrap();
    assert_eq!(cutscene.cast_wait, mission::Seconds(15.0));
    cutscene.cast_wait = mission::Seconds(4.0);
    let mut show = waiting(drawn(mission), 25);
    show.goes_on_to(4.1);
    assert_eq!(heard(&mut show, "Go now."), 1);
}

#[test]
fn two_that_are_shown_one_after_the_other_each_wait_for_their_own_parts() {
    let second = CAST.replace("keeper", "warden");
    for tick in TICKS {
        let mut show = waiting(casting(CAST, Some(("talk", &second))), tick);
        show.goes_on_to(3.0);
        assert_eq!((heard(&mut show, "Go now."), show.camera), (0, None), "at {tick} ms");
        man(&mut show);
        show.goes_on_to(40.0);
        let mut told = show.lines(0, "H");
        told.retain(|line| line.contains("Go now.") || line.contains("And again."));
        assert_eq!(told.len(), 2, "at {tick} ms: {told:?}");
    }
}
