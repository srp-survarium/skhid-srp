//! A short scene in a match: whom it waits for, what holds it off, who can skip it and what the panels are told.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use mission::map::Position;
use mission::story::Deed;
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
}

impl Show {
    /// The story begins with a player at each place, so far from the mark, each with his panel.
    fn of(players: &[(usize, f64)]) -> Show {
        let ground = Ground { metres: players.iter().copied().collect(), ..Ground::default() };
        let begun = scene(Duration::ZERO, &ground, |scene| InPlay::begin(mission(), scene));
        let (play, _) = begun.unwrap_or_else(|why| panic!("{why}"));
        let mut show = Show { play, ground, at: Duration::ZERO, told: Vec::new(), camera: None };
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
        while self.at + Duration::from_millis(50) < Duration::from_secs_f64(second) {
            self.at += Duration::from_millis(100);
            let due = scene(self.at, &self.ground, |scene| self.play.round(scene));
            self.takes(due);
        }
    }

    fn takes(&mut self, due: Due) {
        self.camera = due.camera.map(|(_, camera)| camera);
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
        world: &Meadow::default(),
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

/// A thing that goes into a man's hand at a mark of his clip is gone from its place in that same moment: a scene that
/// begins the act and switches the thing off so long after it keeps the two apart by exactly that, whatever the step.
#[test]
fn a_thing_is_switched_off_as_long_after_the_act_as_the_scene_says() {
    const TAKES: &str = "
    mark at=bridge
    needs calm-within=30 together=10 wait=5
    actors baker
    shot close=baker for=3 {
        at 0.3 {
            act baker bow
        }
        at 1.0 {
            switch blaze off
        }
    }
    captions-only {
        switch blaze off
    }";
    let bell = Bell {
        things: "effect blaze fire at=bridge on=#true",
        stages: &[("low", "\n    on entered {\n        show takes\n    }\n    on enter=orchard {\n        win\n    }")],
        cutscene: Some(("takes", TAKES)),
        ..Bell::default()
    };
    let mission = drawn(bell.compiled());
    for step in [20, 25].map(Duration::from_millis) {
        let ground = Ground { metres: [(0, 2.0)].into(), ..Ground::default() };
        let begun = scene(Duration::ZERO, &ground, |scene| InPlay::begin(mission.clone(), scene));
        let (mut play, _) = begun.unwrap_or_else(|why| panic!("{why}"));
        let (mut acted, mut gone, mut at) = (None, None, Duration::ZERO);
        while gone.is_none() && at < Duration::from_secs(10) {
            at += step;
            let due = scene(at, &ground, |scene| play.round(scene));
            if due.deeds.iter().any(|deed| matches!(deed, Deed::Act { .. })) {
                acted = Some(at);
            }
            if play.effects().any(|(_, _, on)| !on) {
                gone = Some(at);
            }
        }
        let (Some(acted), Some(gone)) = (acted, gone) else { panic!("the scene did not run: {acted:?} {gone:?}") };
        assert_eq!(gone - acted, Duration::from_millis(700), "with a step of {step:?}");
    }
}
