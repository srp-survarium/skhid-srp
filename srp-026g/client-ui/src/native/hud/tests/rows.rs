//! What stands under the match bar in the modes with a row, and when.
use super::*;
use crate::NodeView;

/// The first team's match: A held by the enemy alone, B with everyone in it
/// and the viewed player, C the enemy's, which nobody disputes.
const UNITS: [f64; 35] = [
    0., 1., 2., 100., 3., //
    0., 10., 20., 0., 1., 40., 0., 2., 0., //
    1., 30., 20., 2., 0., 50., 1., 1., 1., //
    2., 50., 20., 1., 1., 100., 0., 1., 0., //
    7001., 0., 0.,
];

/// Two lie, and one of them returns within ten seconds.
const LYING: [f64; 18] = [
    0., 0., 180., 2., 60_000., 10., -20., 59_900., 5., 5., 9500., 0., 0., 0., 1., 7., 0., 0.,
];

/// The hunt's 30 numbers: none lies yet and a wave comes in 8.6 s. Others in
/// some places.
fn hunt(changes: &[(usize, f64)]) -> Vec<f64> {
    let mut values = vec![
        0., 1., 2., 5., 2., 0., 0., 0., 512_000., 900_000., 0., 0., 5., 0., 4., 0., 0., 0., 255.,
        2., 0., 8600., 20_000., 2., 0., -60., 20., 1., 80., -60.,
    ];
    for &(at, value) in changes {
        values[at] = value;
    }
    values
}

const NO_WAVE: [(usize, f64); 2] = [(21, 0.), (22, 0.)];

impl Game {
    fn row(&self, part: &str) -> Option<NodeView> {
        self.0.node(&format!("interface.rows.row{part}"))
    }

    /// What a part of the row says, nothing while it is hidden.
    fn says(&self, part: &str) -> String {
        let part = self.row(part).expect("a text of the row");
        let text = part.text.filter(|_| part.visible);
        text.unwrap_or_default()
    }

    fn hunts(&mut self, changes: &[(usize, f64)]) -> [String; 4] {
        self.tell("artefact_hunt_update", numbers(&hunt(changes)));
        [".wave", ".sudden_death", ".caption", ".round"].map(|part| self.says(part))
    }

    fn texts(&mut self) {
        let texts = [
            ("st_srp_hud_artefact_hunt_sudden_death", "Sudden death"),
            ("st_srp_hud_artefact_hunt_carrying", "You carry it"),
            ("st_round_restart_in", "Round restarts in"),
            ("st_final_countdown", "Match starts in"),
        ];
        let texts = texts.map(|(key, text)| (key.to_owned(), text.into()));
        self.tell("set_localization_data", vec![Value::Object(texts.into())]);
    }
}

#[test]
fn a_mode_has_its_own_row_and_the_next_match_none_of_it() {
    let mut game = Game::open();
    for (game_type, path, values, part) in [
        (5., "research_update", UNITS.to_vec(), ".unit0"),
        (13., "artefact_hunt_update", hunt(&[]), ".circle"),
        (19., "catch_battery_update", LYING.to_vec(), ".circle0"),
    ] {
        game.start(game_type);
        game.tell(path, numbers(&values));
        assert!(game.row(part).is_some(), "{path}");
        game.start(game_type);
        assert!(game.row(".unit0").is_none() && game.row(".circle0").is_none());
        assert!(
            game.row(".circle")
                .is_none_or(|_| !game.row("").unwrap().visible)
        );
        game.start(4.);
        assert!(game.row("").is_none(), "{path}");
    }
}

#[test]
fn a_unit_shows_its_time_and_its_alarm() {
    let mut game = Game::open();
    game.start(5.);
    game.tell("research_update", numbers(&UNITS));
    let lefts = [".left0", ".left1", ".left2"].map(|part| game.says(part));
    assert_eq!(lefts, ["0:08", "", ""], "rounded up");
    let signs = |game: &Game, unit: &str| {
        let sign = |part: &str| game.row(&format!("{unit}.alert{part}")).unwrap().visible;
        sign("").then(|| (sign(".swords"), sign(".warning")))
    };
    assert_eq!(
        signs(&game, ".unit0"),
        Some((false, true)),
        "the enemy takes it"
    );
    assert_eq!(signs(&game, ".unit1"), Some((true, false)), "contested");
    assert_eq!(signs(&game, ".unit2"), None);
    let place = |unit: &str| {
        let unit = game.row(unit).unwrap();
        (unit.x, unit.scale)
    };
    assert_eq!(place(".unit0"), (-48., 1.));
    assert_eq!(
        place(".unit1"),
        (0., 34. / 24.),
        "the viewed player is in it"
    );
    // The signs pulse, and one unit fewer goes with its time.
    game.wait();
    assert!(game.row(".unit0.alert").unwrap().alpha < 0.2);
    let one = [&UNITS[..4], &[1.], &UNITS[5..14], &[0.]].concat();
    game.tell("research_update", numbers(&one));
    assert_eq!(game.row(".unit0").unwrap().x, 0.);
    assert_eq!(game.says(".left0"), "");
    assert_eq!(signs(&game, ".unit0"), None, "it stands still");
    assert!(game.row(".unit1").is_none() && game.row(".left1").is_none());
}

#[test]
fn the_hunts_lines_follow_its_round() {
    let mut game = Game::open();
    game.start(13.);
    game.texts();
    game.tell("set_match_time", vec!["08:32".into()]);
    let stage = |phase: f64, left: f64, whole: f64| [(4, phase), (5, left), (6, whole)];
    let still = |changes: &[(usize, f64)]| [&NO_WAVE[..], changes].concat();
    let size = |game: &Game| game.row(".circle").unwrap().scale;

    game.hunts(&still(&[(4, 0.)]));
    assert!(!game.row("").unwrap().visible, "before the start");
    assert_eq!(game.hunts(&[]), ["9", "", "", ""]);
    assert!(game.row("").unwrap().visible);
    let lying = [&stage(3., 83_500., 120_000.)[..], &[(15, 1.), (16, 25.)]].concat();
    assert_eq!(game.hunts(&lying), ["9", "", "1:24", ""]);
    game.wait();
    assert_eq!(game.says(".wave"), "8", "the times run on");
    assert_eq!(game.says(".caption"), "1:23");

    let carried = |viewed: f64| [(4, 4.), (15, 2.), (18, 3.), (19, 0.), (20, viewed)];
    assert_eq!(game.hunts(&carried(0.)), ["9", "", "", ""]);
    assert_eq!(size(&game), 1.);
    assert_eq!(game.hunts(&carried(1.)), ["9", "", "You carry it", ""]);
    assert_eq!(size(&game), 34. / 24.);
    let caption = game.row(".caption").unwrap();
    assert_eq!(caption.text_color, Some(0xF4_E6A2));

    let brought = |after: f64, sudden: f64| {
        still(&[&stage(6., 2400., 3000.)[..], &[(7, after), (10, sudden)]].concat())
    };
    assert_eq!(game.hunts(&brought(1., 0.)), [""; 4], "the match ends");
    assert_eq!(
        game.hunts(&brought(2., 0.)),
        ["", "", "", "Round restarts in 00:03"]
    );
    assert_eq!(
        game.hunts(&brought(2., 1.)),
        ["", "Sudden death", "", "Round restarts in 00:03"]
    );
    let sudden = |phase: f64| {
        let heads = [(10, 2.), (11, 5.), (13, 4.)];
        still(&[&stage(phase, 5000., 5000.)[..], &heads].concat())
    };
    assert_eq!(game.hunts(&sudden(7.)), ["", "Sudden death", "", ""]);
    assert_eq!(
        game.hunts(&sudden(8.)),
        ["", "Sudden death", "", "Match starts in 00:05"]
    );
}

#[test]
fn an_artefact_that_lies_shows_when_it_returns() {
    let mut game = Game::open();
    game.start(19.);
    game.tell("catch_battery_update", numbers(&LYING));
    assert_eq!(
        [".left0", ".left1"].map(|part| game.says(part)),
        ["1:00", "0:10"]
    );
    assert_eq!(game.row(".circle0").unwrap().x, -24.);
    game.wait();
    assert_eq!(
        [".left0", ".left1"].map(|part| game.says(part)),
        ["0:59", "0:09"]
    );
    // Before play none returns, and one alone stands in the middle.
    let still = [
        0., 0., 180., 1., 0., 10., -20., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0.,
    ];
    game.tell("catch_battery_update", numbers(&still));
    assert_eq!(game.says(".left0"), "");
    assert_eq!(game.row(".circle0").unwrap().x, 0.);
    assert!(game.row(".circle1").is_none());
}

#[test]
fn the_countdown_and_the_respawn_line_stand_under_the_row() {
    let mut game = Game::open();
    let height = |game: &Game, node: &str| game.0.node(node).unwrap().y;
    let countdown = "interface.countdown.text";
    game.start(5.);
    game.tell("show_pregame", vec![true.into()]);
    game.tell("set_pregame", vec!["Awaiting match start: 00:20".into()]);
    game.tell("set_respawn_time", vec!["Respawn in 00:09.".into()]);
    game.tell("research_update", numbers(&UNITS));
    game.wait();
    let respawn = "interface.match_bar.respawn";
    let both = (height(&game, countdown), height(&game, respawn));
    assert!(game.0.node(respawn).unwrap().visible);
    assert!(
        !game
            .0
            .node("interface.match_bar.bar.respawn_time")
            .unwrap()
            .visible
    );
    game.tell("show_pregame", vec![false.into()]);
    assert!(!game.0.node(countdown).unwrap().visible);
    assert!(height(&game, respawn) < both.1, "in the countdown's place");
    // A row without a time is lower, and what is under it goes up with it.
    let one = [&UNITS[..4], &[1.], &UNITS[23..32], &[0.]].concat();
    let before = height(&game, respawn);
    game.tell("research_update", numbers(&one));
    game.wait();
    assert!(height(&game, respawn) < before);

    // The art's place again, in a mode without a row.
    game.start(4.);
    game.tell("show_pregame", vec![true.into()]);
    game.tell("set_pregame", vec!["Awaiting match start: 00:20".into()]);
    assert_eq!(height(&game, countdown), 0.);
    assert_eq!(height(&game, "interface.countdown"), 10.);
    assert!(both.0 > 10.);
    assert!(game.0.node(respawn).is_none());
}
