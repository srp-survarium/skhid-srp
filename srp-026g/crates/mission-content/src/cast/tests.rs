use mission::cast::{Character, Group, HelpWay, Helps, Missing, Mix, Patrol, People, Person, Returns, RollCall, Routine, Standing, Start};
use mission::words::{Formation, Gun, Relation};
use mission::{Cast, DeadEnd, Metres, Name, Seconds, Span, Text};

use crate::files::Texts;
use crate::files::tests::{compiled, files};
use crate::read::asked;

pub(crate) const CAST: &str = "format 1
side locals with-players=#true
side millers
relation millers locals hostile
group villagers side=locals {
    character baker name=villager look=villager profile=guide prefers=door head-top=0.2 {
        starts at=bridge body=#false
        needed if-dead=restart why=\"The baker is dead.\"
    }
    characters 2 look=villager profile=man name=villager
    character weaver name=villager look=villager profile=guide {
        starts at=bridge
    }
    life {
        patrol route=brook formation=pair-lead gap=\"3 6\"
    }
}
group herd side=millers stays-home=#true own-fight=40 {
    life {
        site meadow_herd
    }
    missing after=\"60 90\" send=2
}
group idle side=millers {
    helps herd how=watch after=6 hears=150 shots=4
    helps villagers
}
group raiders side=millers template=#true {
    mix look=villager profile=man name=villager share=2
    mix look=villager profile=guide name=villager share=1
}
roll-call caller=herd at=bridge asks=\"villagers idle\" every=\"60 90\"
";

fn texts() -> Texts {
    let mut texts = files();
    for (path, text) in [
        ("first/cast.kdl", CAST),
        (
            "maps/meadow/routes.kdl",
            "format 1\nmap \"meadow\"\nroute brook {\n    stop at=bridge\n}\n",
        ),
        (
            "maps/meadow/sites.kdl",
            "format 1\nmap \"meadow\"\nsite meadow_herd center=bridge {\n    post door guard prio=1 at=bridge\n}\n",
        ),
    ] {
        texts.insert(path.to_owned(), text.to_owned());
    }
    texts
}

fn why() -> Text {
    Text::read("The baker is dead.").unwrap()
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

#[test]
fn a_cast_is_sides_and_groups_of_people() {
    let person = |profile| Person {
        shown_name: name("villager"),
        look: name("villager"),
        profile: name(profile),
    };
    let character = |word, prefers, has_body, needed| {
        People::Character(Character {
            name: name(word),
            person: person("guide"),
            prefers,
            starts: Some(Start {
                at: name("bridge"),
                has_body,
                pose: None,
                gun: None,
            }),
            needed,
            face: None,
        })
    };
    let mix = |profile, share| Mix {
        person: person(profile),
        share,
    };
    let group = |side, people, life| Group {
        side: name(side),
        people,
        mix: Vec::new(),
        life,
        missing: None,
        helps: Vec::new(),
        returns: Vec::new(),
        night_vision: false,
        stays_home: None,
    };
    let patrol = Patrol {
        routes: vec![name("brook")],
        formation: Some(Formation::PairLead),
        gap: Some(Span {
            low: 3.0,
            high: 6.0,
        }),
    };
    let villagers = vec![
        character(
            "baker",
            Some(name("door")),
            false,
            Some(DeadEnd::Restart(why())),
        ),
        People::Unnamed {
            count: 2,
            per_player: None,
            person: person("man"),
        },
        character("weaver", None, true, None),
    ];
    let site = Routine::Site(name("meadow_herd"));
    let expected = Cast {
        sides: [name("locals"), name("millers")].into(),
        players: name("locals"),
        relations: vec![Standing {
            sides: [name("millers"), name("locals")],
            relation: Relation::Hostile,
        }],
        groups: [
            (
                name("villagers"),
                group("locals", villagers, Some(Routine::Patrol(patrol))),
            ),
            (
                name("herd"),
                Group {
                    missing: Some(Missing { after: Span { low: 60.0, high: 90.0 }, send: 2 }),
                    helps: Vec::new(),
                    returns: Vec::new(),
                    stays_home: Some(Metres(40.0)),
                    ..group("millers", vec![], Some(site))
                },
            ),
            (
                name("idle"),
                Group {
                    helps: vec![
                        Helps { group: name("herd"), how: HelpWay::Watch, after: Seconds(6.0), hears: Metres(150.0), shots: 4 },
                        Helps { group: name("villagers"), how: HelpWay::Flank, after: Seconds(4.0), hears: Metres(200.0), shots: 6 },
                    ],
                    returns: Vec::new(),
                    ..group("millers", vec![], None)
                },
            ),
            (
                name("raiders"),
                Group {
                    mix: vec![mix("man", 2), mix("guide", 1)],
                    ..group("millers", vec![], None)
                },
            ),
        ]
        .into(),
        joined: Default::default(),
        roll_calls: vec![RollCall {
            caller: name("herd"),
            at: name("bridge"),
            asks: vec![name("villagers"), name("idle")],
            every: Span {
                low: 60.0,
                high: 90.0,
            },
        }],
    };
    assert_eq!(compiled(&texts(), super::read), Ok(expected));
    // The kept mission is compiled from `CAST`, so the line for those who return is read from a copy.
    let line = "    missing after=\"60 90\" send=2\n";
    let words = "returns of=villagers name=villager look=villager profile=man per-player=0 most=1 from=\"bridge\" after=\"5 10\"";
    let mut with_returns = texts();
    with_returns.insert("first/cast.kdl".to_owned(), CAST.replace(line, &format!("{line}    {words}\n")));
    let read = compiled(&with_returns, super::read).expect("a cast with a group that men return to");
    let returns = Returns {
        of: name("villagers"),
        count: 1,
        per_player: Some(0.0),
        most: 1,
        person: person("man"),
        from: vec![name("bridge")],
        after: Span { low: 5.0, high: 10.0 },
        wave: 0,
    };
    assert_eq!(read.groups[&name("herd")].returns, [returns]);
    assert_eq!(asked::missed("cast"), ["cast: format"]);
}

#[test]
fn a_man_may_start_with_no_gun_to_be_seen() {
    let mut texts = texts();
    let cast = CAST.replace("starts at=bridge\n", "starts at=bridge gun=hidden\n");
    texts.insert("first/cast.kdl".to_owned(), cast);
    let cast = compiled(&texts, super::read).unwrap();
    let characters = cast.groups.values().flat_map(|group| &group.people).filter_map(|people| match people {
        People::Character(character) => character.starts.as_ref()?.gun,
        _ => None,
    });
    assert_eq!(characters.collect::<Vec<_>>(), [Gun::Hidden]);
}

#[test]
fn a_death_can_end_a_mission_or_lead_to_a_stage() {
    for (word, needed) in [
        ("fail", DeadEnd::Fail(why())),
        ("crossing", DeadEnd::Stage(name("crossing"))),
    ] {
        let mut texts = texts();
        let cast = CAST.replace("if-dead=restart", &format!("if-dead={word}"));
        texts.insert("first/cast.kdl".to_owned(), cast);
        let cast = compiled(&texts, super::read).unwrap();
        let People::Character(baker) = &cast.groups[&name("villagers")].people[0] else {
            panic!("the first of the villagers is Baker");
        };
        assert_eq!(baker.needed, Some(needed));
    }
}

#[test]
fn a_group_that_misses_a_man_sends_one_unless_it_says_more() {
    let mut texts = texts();
    texts.insert("first/cast.kdl".to_owned(), CAST.replace(" send=2", ""));
    let cast = compiled(&texts, super::read).unwrap();
    assert_eq!(cast.groups[&name("herd")].missing, Some(Missing { after: Span { low: 60.0, high: 90.0 }, send: 1 }));
}

#[test]
fn a_character_may_start_in_a_pose_with_his_gun_so() {
    let mut texts = texts();
    let cast = CAST.replace("body=#false", "body=#false pose=sit gun=hidden");
    texts.insert("first/cast.kdl".to_owned(), cast);
    let cast = compiled(&texts, super::read).unwrap();
    let starts = cast.men().into_iter().filter_map(|man| man.character?.starts.as_ref());
    let held: Vec<_> = starts.filter(|start| !start.has_body).map(|start| (start.pose.clone(), start.gun)).collect();
    assert_eq!(held, [(Some(name("sit")), Some(Gun::Hidden))]);
}

#[test]
fn what_a_cast_cannot_be_is_told_with_its_line() {
    let not_yet = |form: &str| format!("'{form}' cannot be compiled yet: nothing plays it");
    let life = || "people live at one site or walk one patrol".to_owned();
    let twice = || {
        let told = "these two sides have a relation already (line 4): one line says how the two stand to each other";
        told.to_owned()
    };
    for (old, new, line, message) in [
        (
            "millers locals hostile",
            "millers locals neutral goodwill=3",
            4,
            not_yet("relation goodwill="),
        ),
        (
            "if-dead=restart",
            "if-dead=restart through=crossing",
            8,
            not_yet("needed through="),
        ),
        (
            "group idle side=millers {\n",
            "group idle side=millers {\n    missing after=\"3 6\"\n",
            25,
            not_yet("missing in a group that holds no site"),
        ),
        (
            "asks=\"villagers idle\"",
            "asks=\"villagers herd\"",
            32,
            "a roll call asks other groups than the caller's own: he sees his own men".to_owned(),
        ),
        ("        site meadow_herd\n", "", 19, life()),
        (
            "relation millers locals hostile\n",
            "relation millers locals hostile\nrelation millers locals hostile\n",
            5,
            twice(),
        ),
        (
            "relation millers locals hostile\n",
            "relation millers locals hostile\nrelation locals millers neutral\n",
            5,
            twice(),
        ),
        (
            "relation millers locals",
            "relation millers millers",
            4,
            "a side has no relation to itself".to_owned(),
        ),
        (
            "        site meadow_herd\n",
            "        site meadow_herd\n        patrol route=brook\n",
            19,
            life(),
        ),
    ] {
        assert_eq!(CAST.matches(old).count(), 1, "{old}");
        let mut texts = texts();
        texts.insert("first/cast.kdl".to_owned(), CAST.replace(old, new));
        let told = vec![format!("first/cast.kdl:{line}: {message}")];
        assert_eq!(compiled(&texts, super::read), Err(told), "{new}");
    }
}
