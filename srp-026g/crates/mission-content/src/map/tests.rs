use mission::map::{
    Area, Camera, Entry, Gathering, Ground, Leg, Map, NoiseAnswer, OutsideNoise, Point, Position,
    Post, PostPlace, Relief, Round, Route, Seat, Site, Stop, WhenWary,
};
use mission::words::{Gun, PostKind, Rest};
use mission::{Degrees, Metres, Name, Span};

use crate::files::Texts;
use crate::files::tests::{compiled, files};
use crate::read::asked;

pub(crate) const POINTS: &str = "format 1
map \"meadow\"
point tree_1 x=1 y=-2.5 z=3
point bridge x=5 y=0 z=0 yaw=270 entry=#true
point room x=6 y=0 z=0 entry=#true min-distance=12
respawn-group meadow_start {
    tree_1
    bridge
}
crate box at=bridge
project \"valley/day\"
";
pub(crate) const CAMERAS: &str = "format 1
map \"meadow\"
camera loft x=1 y=2 z=3 fov=40
camera floor x=1 y=0 z=3
";
pub(crate) const SEATS: &str = "format 1
map \"meadow\"
seat log x=4 y=0 z=1 facing=180 height=0.42 kind=seat
";
pub(crate) const AREAS: &str = "format 1
map \"meadow\"
area bridge_end circle at=bridge r=5
area meadow polygon low=21 high=24.5 {
    v -36.5 -62
    v -20 -66
    v -16 -89
}
";
pub(crate) const ROUTES: &str = "format 1
map \"meadow\"
route loop loop=#true either-way=#true {
    stop at=bridge wait=\"5 12\" look=\"room log\" pose=sit gun=down do=look meet=#true
    fork {
        leg near {
            stop at=tree_1
        }
        leg far {
            stop at=room
            stop at=log
        }
    }
    stop at=room
}
route brook loop=#false when-wary=loop {
    stop at=bridge wait=\"5 12\" look=\"room\"
    stop at=log wait=\"5 12\" do=look
}
route ring {
    stop at=bridge
    stop at=room
}
";
pub(crate) const SITES: &str = "format 1
map \"meadow\"
site herd center=bridge {
    post door guard prio=45 at=bridge look=\"room log\" face=room
    post fire sit prio=10 at=log behind=0.75
    post round walk prio=20 route=loop
    post bed inside prio=5
    gather fire posts=\"door fire\" kinds=\"talk\"
    relief post=door every=\"240 360\"
    radio at=room
    alarm at=bridge
    entry at=room
    entry at=bridge
    when-wary keep=\"door\" man=\"round\" pairs=#true leave=\"fire bed\"
}
site barn center=room {
    post stall inside prio=1
    post boss stand prio=2 at=room
    entry at=log
    when-wary keep=\"stall\" boss-inside=#true
    outside-noise area=bridge_end answer=wary
}
";

/// The small mission with these files of its map, and the motions and pastimes they name.
fn texts() -> Texts {
    let mut texts = files();
    for (path, text) in [
        ("maps/meadow/points.kdl", POINTS),
        ("maps/meadow/cameras.kdl", CAMERAS),
        ("maps/meadow/seats.kdl", SEATS),
        ("maps/meadow/areas.kdl", AREAS),
        ("maps/meadow/routes.kdl", ROUTES),
        ("maps/meadow/sites.kdl", SITES),
        ("shared/motions.kdl", "format 1\npose sit\nact look\n"),
        (
            "shared/pastimes.kdl",
            "format 1\npastime talk men=\"2 4\" lasts=\"40 120\" {\n}\n",
        ),
    ] {
        texts.insert(path.to_owned(), text.to_owned());
    }
    // Not in POINTS: other tests put doors on those points and give each its own leaf.
    let points = texts.get_mut("maps/meadow/points.kdl").unwrap();
    points.push_str("leaf x=30 y=0 z=30 shut=90 open=0 width=1 height=2 model=pale\n");
    texts
}

fn map() -> Map {
    compiled(&texts(), super::read).unwrap()
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

fn names(words: &[&str]) -> Vec<Name> {
    words.iter().map(|word| name(word)).collect()
}

#[test]
fn everything_the_lists_have_for_a_maps_files_is_read() {
    map();
    // The format is read before the lines are.
    for block in ["points", "cameras", "seats", "areas", "routes", "sites"] {
        assert_eq!(asked::missed(block), [format!("{block}: format")]);
    }
}

#[test]
fn a_seat_is_a_point_too() {
    let map = map();
    let point = |x, y, z| Point {
        position: Position { x, y, z },
        yaw: None,
        entry: None,
        seat: None,
        on_ground: false,
    };
    let entry = |min_distance| Some(Entry { min_distance });
    let bridge = Point {
        yaw: Some(Degrees(270.0)),
        entry: entry(None),
        ..point(5.0, 0.0, 0.0)
    };
    let room = Point {
        entry: entry(Some(Metres(12.0))),
        ..point(6.0, 0.0, 0.0)
    };
    let log = Point {
        yaw: Some(Degrees(180.0)),
        seat: Some(Seat {
            height: Metres(0.42),
            kind: Rest::Seat,
        }),
        ..point(4.0, 0.0, 1.0)
    };
    let expected = [
        (name("tree_1"), point(1.0, -2.5, 3.0)),
        (name("bridge"), bridge),
        (name("room"), room),
        (name("log"), log),
    ];
    assert_eq!(map.points, expected.into());
    let start = [(name("meadow_start"), names(&["tree_1", "bridge"]))];
    assert_eq!(map.respawn_groups, start.into());
    assert_eq!(map.crates, [(name("box"), name("bridge"))].into());
    let camera = |y, field_of_view| Camera {
        position: Position { x: 1.0, y, z: 3.0 },
        field_of_view,
    };
    assert_eq!(
        map.cameras,
        [
            (name("loft"), camera(2.0, Some(Degrees(40.0)))),
            (name("floor"), camera(0.0, None)),
        ]
        .into()
    );
}

#[test]
fn an_area_is_a_circle_or_a_polygon() {
    let front = Area {
        ground: Ground::Circle {
            at: name("bridge"),
            r: Metres(5.0),
        },
        low: None,
        high: None,
    };
    let meadow = Area {
        ground: Ground::Polygon(vec![[-36.5, -62.0], [-20.0, -66.0], [-16.0, -89.0]]),
        low: Some(21.0),
        high: Some(24.5),
    };
    assert_eq!(
        map().areas,
        [(name("bridge_end"), front), (name("meadow"), meadow)].into()
    );
}

#[test]
fn a_route_goes_from_stop_to_stop_as_the_file_orders_them() {
    let stop = |at| Stop {
        at: name(at),
        wait: None,
        look: vec![],
        pose: None,
        gun: None,
        act: None,
        meet: false,
    };
    let bridge = Stop {
        wait: Some(Span {
            low: 5.0,
            high: 12.0,
        }),
        look: names(&["room", "log"]),
        pose: Some(name("sit")),
        gun: Some(Gun::Down),
        act: Some(name("look")),
        meet: true,
        ..stop("bridge")
    };
    let fork = [
        (name("near"), vec![stop("tree_1")]),
        (name("far"), vec![stop("room"), stop("log")]),
    ];
    let route = |round, when_wary, way| Route {
        round,
        when_wary,
        way,
    };
    let way = vec![
        Leg::Stop(bridge),
        Leg::Fork(fork.into()),
        Leg::Stop(stop("room")),
    ];
    let to_room = vec![Leg::Stop(stop("bridge")), Leg::Stop(stop("room"))];
    let wait = Some(Span {
        low: 5.0,
        high: 12.0,
    });
    let brook = vec![
        Leg::Stop(Stop {
            wait,
            look: names(&["room"]),
            ..stop("bridge")
        }),
        Leg::Stop(Stop {
            wait,
            act: Some(name("look")),
            ..stop("log")
        }),
    ];
    let expected = [
        (name("loop"), route(Round::EitherWay, None, way)),
        (
            name("brook"),
            route(Round::ThereAndBack, Some(name("loop")), brook),
        ),
        (name("ring"), route(Round::OneWay, None, to_room)),
    ];
    assert_eq!(map().routes, expected.into());
}

#[test]
fn a_site_has_posts_and_what_changes_after_an_alarm() {
    let post = |word, kind, priority, place| Post {
        name: name(word),
        kind,
        priority,
        always: false,
        weight: 1,
        place,
        look: vec![],
        face: None,
        behind: None,
    };
    let at = |point| PostPlace::Point(name(point));
    let posts = vec![
        Post {
            look: names(&["room", "log"]),
            face: Some(name("room")),
            ..post("door", PostKind::Guard, 45, at("bridge"))
        },
        Post {
            behind: Some(Metres(0.75)),
            ..post("fire", PostKind::Sit, 10, at("log"))
        },
        post(
            "round",
            PostKind::Walk,
            20,
            PostPlace::Route(vec![name("loop")]),
        ),
        post("bed", PostKind::Inside, 5, PostPlace::Inside),
    ];
    let gathering = Gathering {
        posts: names(&["door", "fire"]),
        pastimes: names(&["talk"]),
    };
    let herd = Site {
        center: name("bridge"),
        posts,
        gatherings: [(name("fire"), gathering)].into(),
        reliefs: vec![Relief {
            post: name("door"),
            every: Span {
                low: 240.0,
                high: 360.0,
            },
        }],
        radio: Some(name("room")),
        alarm: Some(name("bridge")),
        entries: names(&["room", "bridge"]),
        when_wary: Some(WhenWary {
            keep: names(&["door"]),
            man: names(&["round"]),
            leave: names(&["fire", "bed"]),
            pairs: true,
            boss_inside: false,
        }),
        outside_noise: None,
    };
    let barn = Site {
        center: name("room"),
        posts: vec![
            post("stall", PostKind::Inside, 1, PostPlace::Inside),
            post("boss", PostKind::Stand, 2, PostPlace::Point(name("room"))),
        ],
        gatherings: [].into(),
        reliefs: vec![],
        radio: None,
        alarm: None,
        entries: names(&["log"]),
        when_wary: Some(WhenWary {
            keep: names(&["stall"]),
            man: vec![],
            leave: vec![],
            pairs: false,
            boss_inside: true,
        }),
        outside_noise: Some(OutsideNoise { area: name("bridge_end"), answer: NoiseAnswer::Wary }),
    };
    assert_eq!(
        map().sites,
        [(name("herd"), herd), (name("barn"), barn)].into()
    );
}

#[test]
fn what_the_lists_cannot_see_in_a_maps_files_is_told_with_its_line() {
    let ground = "a circle has at= and r= and no corners; a polygon has three corners or more, and no at= and r=";
    let stays = "a man stays at this post: it has at= and no route=";
    let walks = "a man walks a 'walk' post: it has route= and no at=";
    let stops = "a route has two stops or more, whichever ways its forks take";
    let inside = "the holder of an 'inside' post has no body: it has no at= and no route=";
    let others = "the post 'stall' is another site's: the people of a site hold its own posts";
    for (file, old, new, message) in [
        (
            "points",
            "point tree_1 x=1",
            "point tree_1 min-distance=12 x=1",
            "3: min-distance= is for a point where a body may appear: entry=#true",
        ),
        (
            "areas",
            "at=bridge r=5",
            "at=bridge",
            &format!("3: {ground}"),
        ),
        ("areas", "at=bridge r=5", "r=5", &format!("3: {ground}")),
        (
            "areas",
            "at=bridge r=5",
            "at=bridge r=5 {\n    v 1 1\n}\narea more circle at=bridge r=5",
            &format!("3: {ground}"),
        ),
        ("areas", "    v -20 -66\n", "", &format!("4: {ground}")),
        (
            "areas",
            "polygon low=21",
            "polygon r=5 low=21",
            &format!("4: {ground}"),
        ),
        (
            "areas",
            "polygon low=21",
            "polygon at=bridge low=21",
            &format!("4: {ground}"),
        ),
        (
            "areas",
            "low=21 high=24.5",
            "low=24.5 high=24.5",
            "4: nobody is ever inside: low=24.5 is not under high=24.5",
        ),
        (
            "routes",
            "loop=#false",
            "loop=#false either-way=#true",
            "16: a there-and-back route (loop=#false) goes one way: either-way= is for one that goes round",
        ),
        (
            "routes",
            "        leg near {\n            stop at=tree_1\n        }\n",
            "",
            "5: a fork has two or three ways, this one has 1",
        ),
        (
            "routes",
            "    stop at=log wait=\"5 12\" do=look\n}",
            "}",
            &format!("16: {stops}"),
        ),
        // The way over "short" comes back to the same stop.
        (
            "routes",
            "route ring {\n    stop at=bridge\n    stop at=room\n",
            "route ring {\n    stop at=bridge\n    fork {\n        leg short {\n        }\n        leg long {\n            stop at=room\n        }\n    }\n",
            &format!("20: {stops}"),
        ),
        ("sites", "at=bridge look=", "look=", &format!("4: {stays}")),
        (
            "sites",
            "at=bridge look=",
            "at=bridge route=loop look=",
            &format!("4: {stays}"),
        ),
        (
            "sites",
            "prio=20 route=loop",
            "prio=20",
            &format!("6: {walks}"),
        ),
        (
            "sites",
            "prio=20 route=loop",
            "prio=20 route=loop at=bridge",
            &format!("6: {walks}"),
        ),
        (
            "sites",
            "inside prio=5",
            "inside prio=5 at=bridge",
            &format!("7: {inside}"),
        ),
        (
            "sites",
            "inside prio=5",
            "inside prio=5 route=loop",
            &format!("7: {inside}"),
        ),
        // The other site has the stall.
        (
            "sites",
            "gather fire posts=\"door fire\"",
            "gather fire posts=\"door stall\"",
            &format!("8: {others}"),
        ),
        (
            "sites",
            "relief post=door",
            "relief post=stall",
            &format!("9: {others}"),
        ),
        (
            "sites",
            "keep=\"door\"",
            "keep=\"door stall\"",
            &format!("14: {others}"),
        ),
        (
            "sites",
            "man=\"round\"",
            "man=\"stall\"",
            &format!("14: {others}"),
        ),
        (
            "sites",
            "leave=\"fire bed\"",
            "leave=\"stall\"",
            &format!("14: {others}"),
        ),
    ] {
        let mut texts = texts();
        let path = format!("maps/meadow/{file}.kdl");
        let text = texts.get_mut(&path).unwrap();
        assert_eq!(text.matches(old).count(), 1, "{old}");
        *text = text.replace(old, new);
        assert_eq!(
            compiled(&texts, super::read).unwrap_err(),
            [format!("{path}:{message}")],
            "{new}"
        );
    }
}

#[test]
fn a_post_can_be_always_manned_or_drawn_by_its_weight_and_walk_one_of_several_routes() {
    let drawn = SITES.replace(
        "post round walk prio=20 route=loop",
        "post round walk prio=20 route=\"loop brook\" always=#true weight=3",
    );
    assert_ne!(drawn, SITES);
    let mut texts = texts();
    texts.insert("maps/meadow/sites.kdl".to_owned(), drawn);
    let map = compiled(&texts, super::read).unwrap();
    let posts = &map.sites[&name("herd")].posts;
    let round = posts
        .iter()
        .find(|post| post.name == name("round"))
        .expect("the round");
    assert_eq!((round.always, round.weight), (true, 3));
    assert_eq!(round.place, PostPlace::Route(names(&["loop", "brook"])));
}
