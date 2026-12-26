use std::collections::BTreeMap;

use mission::condition::{Comparison, Condition, Quantity};
use mission::trial::{Act, Expect, Hint, Pick, Trial};
use mission::words::{Never, PlayerWord, TestResult};
use mission::{Metres, Name, Percent, Seconds, Spot, Whereabouts};

use crate::definitions::Definitions;
use crate::files::tests::{compiled, files, said};
use crate::files::{Layer, Part, Texts};
use crate::names::Seen;
use crate::read::asked;
use crate::reader::Reader;
use crate::sample;

pub(crate) const TRIALS: &str = "format 1
test run humans=2 difficulty=normal from=crossing seed=7 {
    draw way right
    lies sack tree_1
    do {
        kill baker
        kill-humans
        hurt baker to=35
        disconnect player=2 for=40
    }
    at crossing {
        walk to=bridge avoid=villagers
        walk to=tree_1
        use at=bridge
        clear villagers
        clear villagers kill=2
        answer who
        answer stay
        start
        back
        sneak to=tree_1
        tell baker wait
        search sack
        keep-near baker within=10
        defend bridge_end
        idle 5
        fall player=2
        help player=2
        skip
    }
    expect result=won within=600
    expect result=won deaths=0
    expect stage=crossing restarts-used=1 never=stuck
    expect holds=\"restarts-used() == 0\"
    expect never=shortage-of-bodies
    expect never=command-lost
    expect never=over-budget
}
test idle humans=1 {
    draw-posts posts=\"door fire\"
    draw-posts posts=\"bed\"
    draw-route loop
    expect within=60
}
";

fn texts(trials: &str) -> Texts {
    let mut texts = files();
    texts.insert("first/tests/run.kdl".to_owned(), trials.to_owned());
    let talk = "format 1\ntalk buy with=baker {\n    topic who \"What?\" {\n    }\n    leave \"Goodbye.\"\n}\n";
    texts.insert("first/talks/buy.kdl".to_owned(), talk.to_owned());
    // The posts and the route that a trial draws.
    let sites = "format 1\nmap \"meadow\"\nsite barn center=bridge {\n    post door guard prio=2 at=bridge\n    post fire guard prio=1 at=tree_1\n    post bed inside prio=1\n}\n";
    texts.insert("maps/meadow/sites.kdl".to_owned(), sites.to_owned());
    let routes =
        "format 1\nmap \"meadow\"\nroute loop {\n    stop at=bridge\n    stop at=tree_1\n}\n";
    texts.insert("maps/meadow/routes.kdl".to_owned(), routes.to_owned());
    texts
}

fn name(word: &str) -> Name {
    Name::new(word).unwrap()
}

/// As the compiler reads them, for a mission whose first level is `easy`.
fn read(definitions: &mut Definitions) -> BTreeMap<Name, Trial> {
    super::read(definitions, &name("easy"))
}

/// An expectation that asks nothing yet.
fn nothing() -> Expect {
    Expect {
        result: None,
        within: None,
        deaths: None,
        stage: None,
        restarts_used: None,
        never: None,
        holds: None,
    }
}

#[test]
fn a_trial_says_what_players_do_and_what_must_come_out() {
    let walk = |to, avoid| Hint::Walk {
        to: name(to),
        avoid,
    };
    let hints = vec![
        walk("bridge", Some(name("villagers"))),
        walk("tree_1", None),
        Hint::Use(Whereabouts::At(Spot::Point(name("bridge")))),
        Hint::Clear(name("villagers")),
        Hint::Thin { group: name("villagers"), kill: 2 },
        Hint::Answer(Pick::Topic(name("who"))),
        Hint::Answer(Pick::Answer(name("stay"))),
        Hint::Start,
        Hint::Back,
        Hint::Sneak { to: name("tree_1") },
        Hint::Tell {
            character: name("baker"),
            word: PlayerWord::Wait,
        },
        Hint::Search(name("sack")),
        Hint::KeepNear {
            character: name("baker"),
            within: Metres(10.0),
        },
        Hint::Defend(name("bridge_end")),
        Hint::Idle(Seconds(5.0)),
        Hint::Fall { player: 2 },
        Hint::Help { player: 2 },
        Hint::Skip,
    ];
    let run = Trial {
        humans: 2,
        level: name("normal"),
        seed: 7,
        draws: vec![(name("way"), name("right"))],
        lies: vec![(name("sack"), name("tree_1"))],
        from: Some(name("crossing")),
        acts: vec![
            Act::Kill(name("baker")),
            Act::KillHumans,
            Act::Hurt {
                character: name("baker"),
                to: Percent(35.0),
            },
            Act::Disconnect {
                player: 2,
                away: Seconds(40.0),
            },
        ],
        posts: vec![],
        routes: vec![],
        stages: vec![(name("crossing"), hints)],
        expect: vec![
            Expect {
                result: Some(TestResult::Won),
                within: Some(Seconds(600.0)),
                ..nothing()
            },
            Expect {
                result: Some(TestResult::Won),
                deaths: Some(0),
                ..nothing()
            },
            Expect {
                stage: Some(name("crossing")),
                restarts_used: Some(1),
                never: Some(Never::Stuck),
                ..nothing()
            },
            Expect {
                holds: Some(Condition::Numbers {
                    left: Quantity::RestartsUsed,
                    is: Comparison::Equal,
                    right: Quantity::Number(0.0),
                }),
                ..nothing()
            },
            Expect {
                never: Some(Never::ShortageOfBodies),
                ..nothing()
            },
            Expect {
                never: Some(Never::CommandLost),
                ..nothing()
            },
            Expect {
                never: Some(Never::OverBudget),
                ..nothing()
            },
        ],
    };
    let idle = Trial {
        humans: 1,
        level: name("easy"),
        seed: 1,
        draws: vec![],
        lies: vec![],
        from: None,
        acts: vec![],
        posts: ["door", "fire", "bed"].map(name).to_vec(),
        routes: vec![name("loop")],
        stages: vec![],
        expect: vec![Expect {
            within: Some(Seconds(60.0)),
            ..nothing()
        }],
    };
    assert_eq!(
        compiled(&texts(TRIALS), read),
        Ok([(name("run"), run), (name("idle"), idle)].into())
    );
    let missed = asked::missed("test-file");
    // Hints and acts have a test of their own.
    let by_kind =
        |missed: &&String| missed.starts_with("hints:") || missed.starts_with("test-acts:");
    let missed: Vec<_> = missed.iter().filter(|missed| !by_kind(missed)).collect();
    assert_eq!(missed, ["test-file: format"]);
}

#[test]
fn a_trial_expects_something() {
    let said = |new: &str| said(&texts(&TRIALS.replace("    expect within=60\n", new)));
    let lacks = "first/tests/run.kdl:38: the block 'test' needs a line 'expect'";
    assert_eq!(said(""), [lacks]);
    let trials = TRIALS.replace("expect within=60", "expect");
    let nothing = "first/tests/run.kdl:42: nothing is expected here: say how the mission ends, or what else must come out";
    let read = compiled(&texts(&trials), read);
    assert_eq!(read, Err(vec![nothing.to_owned()]));
}

#[test]
fn every_hint_and_act_is_compiled_or_told() {
    let names = sample::names();
    let asker = Layer::Mission(Part::Other);
    let mut reader = Reader::new(Seen::new(&names, &asker));
    for line in sample::lines(&sample::every("hints"), "hints").every() {
        super::hint(&mut reader, line);
    }
    for line in sample::lines(&sample::every("test-acts"), "test-acts").every() {
        super::act(line);
    }
    assert_eq!(asked::missed("hints"), [""; 0]);
    assert_eq!(asked::missed("test-acts"), [""; 0]);
}
