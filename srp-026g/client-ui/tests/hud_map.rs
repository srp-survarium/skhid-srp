//! The HUD's corner map and the Tab map beside the converted panels, over
//! the whole screen but the boxes of the parts that are not written yet.
//! The game speaks to them in one order, 25 times a second: the objects
//! when one changed, the own player, then everyone to show.
#![forbid(unsafe_code)]
#[path = "support/compare.rs"]
mod compare;
mod support;

use compare::{
    From::{End, Middle, Start},
    Region,
    Step::{self, Advance, Call, Resize},
    around, hud_area,
};
use skhid_ui::{Movie, Value};

const SIZES: [(u32, u32); 3] = [(1280, 720), (1920, 1080), (2560, 1080)];

fn row(fields: &[(&str, Value)]) -> Value {
    Value::Object(
        fields
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
    )
}

fn call<const N: usize>(path: &'static str, args: [Value; N]) -> Step {
    Call(path, args.into())
}

/// A player of the match, as the Tab list has them.
const ROSTER: [(u32, u32, &str); 9] = [
    (0, 0, "Hunter"),
    (1, 0, "Wolf"),
    (2, 0, "[SKH] Кіт Баюн"),
    (3, 0, "Łódź"),
    (4, 0, "WWWWWWWWWWWWWWWWWWWWWWWW"),
    (10, 1, "Raven"),
    (11, 1, "Fox"),
    (12, 1, "Ящерица"),
    (13, 1, "[ab] i"),
];

fn roster(own_team: u32) -> Step {
    let rows = ROSTER.map(|(id, team, name)| {
        row(&[
            ("id", id.into()),
            ("team", (if team == own_team { 1u32 } else { 2 }).into()),
            ("ping", 66.into()),
            ("rank", 30.into()),
            ("artifacts", 0.into()),
            ("name", name.into()),
            ("squad_id", (if id == 2 { 1u32 } else { 0 }).into()),
            ("squad_state", (if id == 2 { 1u32 } else { 0 }).into()),
        ])
    });
    call("root.list_set_players", [Value::List(rows.into())])
}

#[derive(Clone, Copy)]
struct Dot {
    id: u32,
    x: f64,
    y: f64,
    carrying: bool,
    squad: bool,
}

const fn dot(id: u32, x: f64, y: f64) -> Dot {
    Dot {
        id,
        x,
        y,
        carrying: false,
        squad: false,
    }
}

/// `own` is the place of the player whose view it is.
fn players(own: u32, dots: &[Dot]) -> Step {
    let rows = dots
        .iter()
        .map(|dot| {
            let team = u32::from(dot.id >= 10);
            row(&[
                ("player_id", dot.id.into()),
                ("team", team.into()),
                ("player_pos_x", Value::Number(dot.x)),
                ("player_pos_y", Value::Number(dot.y)),
                ("player_rotation_in_rad", Value::Number(0.3)),
                ("is_local_player", (dot.id == own).into()),
                ("is_carrying_item", dot.carrying.into()),
                ("is_squad_player", dot.squad.into()),
            ])
        })
        .collect();
    call("root.update_players", [Value::List(rows)])
}

fn own(x: f64, y: f64, turn: f64, team: u32) -> Step {
    let [x, y, turn] = [x, y, turn].map(Value::Number);
    call("root.update_local_player", [x, y, turn, team.into()])
}

fn objects(rows: &[(u32, &str, f64, f64)]) -> Step {
    let rows = rows
        .iter()
        .map(|&(id, kind, x, y)| {
            row(&[
                ("id", id.into()),
                ("type", kind.into()),
                ("pos_x", Value::Number(x)),
                ("pos_y", Value::Number(y)),
            ])
        })
        .collect();
    call("root.update_objects", [Value::List(rows)])
}

fn map(project: &str) -> Step {
    call("root.set_minimap_props", [row(&[("map", project.into())])])
}

fn position(corner: u32) -> Step {
    call("root.set_minimap_position", [corner.into()])
}

fn turns(on: bool) -> Step {
    call("root.set_rotable", [on.into()])
}

/// Hit markers, scores and crosshair as they are by default.
fn names(on_map: bool, on_minimap: bool) -> Step {
    let [on_map, on_minimap] = [on_map, on_minimap].map(|on| u32::from(on).into());
    let shown = || Value::from(0u32);
    call(
        "root.srp_hud_options",
        [shown(), shown(), shown(), on_map, on_minimap],
    )
}

fn tab(open: bool) -> Step {
    call("root.show_player_list", [open.into()])
}

fn alt(held: bool) -> Step {
    call("root.show_map_names", [held.into()])
}

const RESET: Step = Call("root.reset", vec![]);

/// A walk over the ground from a spot, with everyone else on their way.
struct Match {
    /// Where it is, in the middle of the map's ground.
    middle: (f64, f64),
    own: u32,
    clock: f64,
    steps: Vec<Step>,
}

impl Match {
    /// What the game sends at a match's start, after the reset.
    fn start(project: &str, middle: (f64, f64), own: u32) -> Self {
        let steps = vec![roster(u32::from(own >= 10)), map(project), turns(false)];
        Self {
            middle,
            own,
            clock: 0.,
            steps,
        }
    }

    fn team(&self) -> u32 {
        u32::from(self.own >= 10)
    }

    /// Everyone the game lists now: the dead and the unseen are not.
    fn dots(&self) -> Vec<Dot> {
        let t = self.clock;
        let (x, y) = self.middle;
        let phase = (t as u32) % 24;
        let mut dots = vec![
            dot(0, x + 11. * t.cos(), y + 9. * t.sin()),
            dot(1, x + 20. + t, y - 14.),
            Dot {
                squad: true,
                carrying: (6..14).contains(&phase),
                ..dot(2, x - 17., y + 1.3 * t)
            },
            Dot {
                carrying: (3..9).contains(&phase),
                ..dot(3, x + 3.7, y + 24. - 0.9 * t)
            },
        ];
        if phase < 18 {
            dots.push(dot(4, x - 44. + 2. * t, y - 31.));
        }
        if phase % 7 > 2 {
            dots.push(dot(11, x + 26., y + 13. - t));
        }
        if (5..20).contains(&phase) || self.own == 10 {
            dots.push(dot(10, x - 8. - t, y - 21.));
            dots.push(dot(12, x + 70., y + 61.));
        }
        dots
    }

    fn objects(&self, carrying: bool) -> Step {
        let (x, y) = self.middle;
        let mut rows = vec![
            (
                0,
                if carrying { "base_highlighted" } else { "base" },
                x - 60.,
                y + 48.,
            ),
            (1, "base_enemy", x + 64.3, y - 51.),
            (2, "battery_spawn", x + 12., y + 6.),
            (3, "battery_spawn", x - 2.5, y - 95.),
            (7, "resupply", x - 23., y - 9.),
        ];
        if !carrying {
            rows.push((21, "artifact", x + 33., y + 17.));
        }
        objects(&rows)
    }

    /// One update of the HUD: the own player turns all the way round and
    /// over the ends of the half circle the game counts in.
    fn tick(&mut self) {
        self.clock += 1.;
        let turn = (self.clock * 0.37 + 3.) % std::f64::consts::TAU - std::f64::consts::PI;
        let dots = self.dots();
        let here = dots.iter().find(|dot| dot.id == self.own).unwrap();
        self.steps.push(own(here.x, here.y, turn, self.team()));
        self.steps.push(players(self.own, &dots));
        self.steps.push(Advance(40));
    }

    fn ticks(&mut self, count: usize) {
        (0..count).for_each(|_| self.tick());
    }

    fn say(&mut self, steps: impl IntoIterator<Item = Step>) {
        self.steps.extend(steps);
    }
}

/// The feed, the chat and the use prompt, whose boxes are never empty, and
/// the two teams' columns while Tab is held.
fn parts_not_written(screen: (u32, u32)) -> Vec<Region> {
    let teams = (Middle(-215.), 420.);
    vec![
        hud_area(screen, (End(-256.), 200.), (Start(120.), 300.)),
        hud_area(screen, (Middle(-275.), 550.), (End(-280.), 135.)),
        hud_area(screen, (Middle(-50.), 520.), (Middle(-50.), 100.)),
        hud_area(screen, (Middle(-662.), 425.), teams),
        hud_area(screen, (Middle(264.), 362.), teams),
    ]
}

fn the_same(sizes: &[(u32, u32)], script: impl Fn() -> Vec<Step>) {
    let outcome = compare::against_panels_in(
        Movie::Hud,
        sizes,
        |screen| around(screen, &parts_not_written(screen)),
        compare::silent,
        &script,
    );
    eprintln!("{} frames, {} drawn", outcome.frames, outcome.drawn);
    assert_eq!(outcome.frames, sizes.len() * script().len());
}

/// The corner map through one match: still and turning, at its three
/// places, with names and without.
fn corner() -> Vec<Step> {
    let mut game = Match::start("level_01", (12., 25.), 0);
    game.say([game.objects(false)]);
    game.ticks(9);
    game.say([names(false, true), Advance(40)]);
    game.ticks(4);
    game.say([game.objects(true), turns(true)]);
    game.ticks(12);
    game.say([position(0), Advance(40)]);
    game.ticks(3);
    // Unseen, the map lets the match go by and catches up at once.
    game.say([position(2), Advance(40), game.objects(false)]);
    game.ticks(5);
    game.say([names(false, false), position(1), Advance(40)]);
    game.ticks(3);
    game.say([
        names(false, true),
        call("root.hide_interface", [true.into()]),
    ]);
    game.ticks(3);
    game.say([call("root.hide_interface", [false.into()]), turns(false)]);
    game.ticks(3);
    let mut steps = vec![Advance(40), names(false, false), position(1), RESET];
    steps.append(&mut game.steps);
    steps
}

#[test]
fn the_corner_map_follows_its_player() {
    the_same(&SIZES, corner);
}

/// The Tab map: let go by while it is away, caught up when it opens, its
/// names by the setting and by Alt, at sizes changed under it.
fn tab_map() -> Vec<Step> {
    let mut game = Match::start("level_05", (4., 10.), 0);
    game.say([turns(true), game.objects(false)]);
    game.ticks(4);
    game.say([tab(true), Advance(40)]);
    game.ticks(4);
    game.say([alt(true), Advance(40)]);
    game.ticks(8);
    game.say([alt(false), game.objects(true)]);
    game.ticks(2);
    game.say([tab(false), Advance(40), alt(true), alt(false)]);
    game.ticks(4);
    game.say([game.objects(false), names(true, true), Advance(40)]);
    game.ticks(2);
    // The camera goes over to a teammate, as in a replay.
    game.own = 1;
    game.say([tab(true)]);
    game.ticks(10);
    game.say([alt(true)]);
    game.ticks(2);
    game.say([alt(false), call("root.hide_interface", [true.into()])]);
    game.ticks(2);
    game.say([call("root.hide_interface", [false.into()]), position(2)]);
    game.ticks(2);
    game.say([position(0)]);
    for size in [(1024, 768), (3440, 1440), (1366, 768), (1280, 720)] {
        game.say([Resize(size.0, size.1), Advance(40)]);
        game.ticks(1);
        game.say([
            tab(false),
            Resize(size.0, size.1 + 40),
            Advance(40),
            tab(true),
        ]);
        game.ticks(1);
    }
    let mut steps = vec![Advance(40), RESET];
    steps.append(&mut game.steps);
    steps
}

#[test]
fn the_tab_map_catches_up_when_it_opens() {
    the_same(&SIZES, tab_map);
}

/// A match joined late, its end with everything open, and the next one on
/// another map and in the other team.
fn matches() -> Vec<Step> {
    let mut late = Match::start("level_09", (0., 5.), 10);
    let dots = late.dots();
    late.say([
        names(true, true),
        players(10, &dots),
        Advance(40),
        tab(true),
    ]);
    late.say([Advance(40), players(10, &dots), Advance(40)]);
    late.say([late.objects(false), turns(true)]);
    late.ticks(8);
    let mut next = Match::start("level_08", (0., -35.), 0);
    next.say([next.objects(false)]);
    next.ticks(4);
    next.say([tab(true), Advance(40)]);
    next.ticks(4);
    let mut steps = vec![Advance(40), RESET];
    steps.append(&mut late.steps);
    // The kills go on while the last match's maps stand empty.
    steps.extend([RESET, Advance(40), RESET, Advance(40)]);
    steps.append(&mut next.steps);
    steps
}

#[test]
fn a_match_leaves_nobody_on_the_next_ones_maps() {
    the_same(&SIZES, matches);
}

/// Every map the game has a picture of, by its project's name, with a spot
/// of its ground.
const MAPS: [(&str, (f64, f64)); 29] = [
    ("level_01", (12., 25.)),
    ("level_02", (21., -105.)),
    ("level_03", (14., 42.)),
    ("level_03_rain", (14., 42.)),
    ("level_03_evn", (14., 42.)),
    ("level_04", (15., -43.)),
    ("level_05", (-1., 14.)),
    ("level_06", (30., -109.)),
    ("level_07", (0., 0.)),
    ("level_08", (0., -35.)),
    ("level_09", (0., 5.)),
    ("level_21", (-38., -4.)),
    ("v011e_level_03", (14., 42.)),
    ("v011e_level_04", (23., -43.)),
    ("v021d_level_03", (14., 42.)),
    ("v021d_level_05", (-10., 14.)),
    ("v021d_level_06", (30., -109.)),
    ("v032a_level_09", (0., 5.)),
    ("v044a_level_09", (0., 5.)),
    ("cs_mp_bath", (-7., -15.)),
    ("cs_mp_military_1", (-5., -12.)),
    ("cs_training_camp", (18., -6.)),
    ("cs_mp_rembasa", (2., 7.)),
    ("soc_ug_station", (170., 53.)),
    ("soc_ug_depository", (30., -7.)),
    ("cs_mp_firestation", (-8., -15.)),
    ("cop_close_combat", (-418., 355.)),
    // Unknown: London's.
    ("level_77", (0., 5.)),
    ("test", (0., 5.)),
];

fn every_map() -> Vec<Step> {
    let mut steps = vec![Advance(40)];
    for (project, spot) in MAPS {
        let mut game = Match::start(project, spot, 0);
        game.say([game.objects(true)]);
        game.tick();
        game.say([tab(true), Advance(40)]);
        steps.push(RESET);
        steps.append(&mut game.steps);
    }
    steps
}

#[test]
fn every_map_has_its_picture_in_its_frame() {
    the_same(&SIZES[1..2], every_map);
}
