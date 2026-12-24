use super::{BadRow, Holds, Kind, Lists, Need, Range, State, Thing, Times, Unit, lists};

/// A small list file, whole in itself.
const SMALL: &str = "\
# A comment, and an empty row.

family | later | What comes later | the server | small
member | later | node herd flee
member | later | prop herd flee to
member | later | prop herd wait how
member | later | enum pace run
file | built | */herd.kdl | herd | A herd
file | built | */text/*.tsv | table:text | Its lines
node | built | herd | point | id:def(point) x:number[-5..] | | - | A place
node | built | herd,tent | wait | s:seconds o:point? | for:int[1..9]! ~how:@pace | tent? | Waiting
node | proposed | herd | flee | p:point* | to:point | list(point) | Running away
node | built | rules | on | | $event if:cond | tent | A rule
node | built | tent | rules | | | rules | Rules
event | built | enter | point | who:who! | Somebody comes | lasting
event | built | left | - | | It is over | moment
reading | built | near | point point | metres | How far
enum | built | pace | calm ~run | How fast
column | built | text | english | text! | The line
count | herd | once | point
count | herd,tent | at-most-once | wait
column | built | text | note | string | Who speaks
";

/// The rows of `SMALL` with `old` replaced by `new` that do not read.
fn bad(old: &str, new: &str) -> Vec<String> {
    assert_eq!(SMALL.matches(old).count(), 1, "{old}");
    let text: &'static str = SMALL.replace(old, new).leak();
    let Err(rows) = Lists::read(text) else {
        panic!("it reads: {new}")
    };
    rows.iter().map(BadRow::to_string).collect()
}

#[test]
fn the_crates_lists_read() {
    let rows = Lists::read(include_str!("../../schema.txt"))
        .err()
        .unwrap_or_default();
    assert_eq!(rows, []);
}

#[test]
fn a_row_reads_into_its_form() {
    let lists = Lists::read(SMALL).unwrap_or_else(|rows| panic!("{rows:?}"));
    let later = State::Proposed {
        later: "What comes later",
    };
    let point = || Kind::NameOf(vec![Thing("point")]);
    let herd = lists.block("herd");
    assert_eq!(
        herd.iter().map(|line| line.word).collect::<Vec<_>>(),
        ["point", "wait", "flee"]
    );

    let wait = &herd[1];
    assert_eq!(
        (wait.state, wait.times, wait.on_event),
        (State::Built, Times::AtMostOnce, false)
    );
    let seconds = Kind::Number(
        Unit::Seconds,
        Range {
            least: Some(0.0),
            most: None,
        },
    );
    let slots: Vec<_> = wait
        .values
        .iter()
        .map(|slot| (slot.name, slot.kind.clone(), slot.need))
        .collect();
    assert_eq!(
        slots,
        [("s", seconds, Need::One), ("o", point(), Need::AtMostOne)]
    );
    let one_to_nine = Kind::Number(
        Unit::Whole,
        Range {
            least: Some(1.0),
            most: Some(9.0),
        },
    );
    let slots: Vec<_> = wait
        .named
        .iter()
        .map(|slot| (slot.name, slot.kind.clone(), slot.need, slot.state))
        .collect();
    let how = ("how", Kind::Word("pace"), Need::AtMostOne, later);
    assert_eq!(slots, [("for", one_to_nine, Need::One, State::Built), how]);
    assert_eq!(lists.block("tent")[0], *wait);

    assert_eq!((herd[2].state, herd[2].values[0].need), (later, Need::Many));
    assert!(lists.block("rules")[0].on_event);
    let enter = lists.event("enter").unwrap();
    let slots: Vec<_> = enter
        .line
        .named
        .iter()
        .map(|slot| (slot.name, slot.kind.clone(), slot.need))
        .collect();
    assert_eq!(
        slots,
        [("enter", point(), Need::One), ("who", Kind::Who, Need::One)]
    );
    assert_eq!((enter.is_bare(), enter.lasting), (false, true));
    let left = lists.event("left").unwrap();
    assert_eq!((left.is_bare(), left.lasting), (true, false));
    let near = lists.reading("near").unwrap();
    assert_eq!(
        (near.of.len(), near.gives.to_string().as_str()),
        (2, "<metres, 0 and up>")
    );
    let words: Vec<_> = lists
        .words("pace")
        .iter()
        .map(|word| (word.word, word.state))
        .collect();
    assert_eq!(words, [("calm", State::Built), ("run", later)]);
    let [english, note] = lists.row("text").named.as_slice() else {
        panic!("the table has two columns");
    };
    assert_eq!(
        (&english.kind, english.need),
        (&Kind::Text { most: None }, Need::One)
    );
    assert_eq!((&note.kind, note.need), (&Kind::Quoted, Need::AtMostOne));
}

#[test]
fn the_lists_know_the_kind_of_every_value() {
    let lists = Lists::read(SMALL).unwrap_or_else(|rows| panic!("{rows:?}"));
    let kinds: Vec<String> = lists.kinds().map(ToString::to_string).collect();
    let wait = [
        "<seconds, 0 and up>",
        "<point>",
        "<whole number, 1 to 9>",
        "<pace>",
    ];
    let herd = [
        ["NAME", "<number, -5 and up>"].as_slice(),
        &wait,
        &["<point>"; 3],
    ]
    .concat();
    let on_enter = ["<point>", "<who>"];
    let near = ["<point>"; 2];
    let expected = [
        &herd,
        ["\"condition\""].as_slice(),
        &wait,
        &["\"text\"", "\"string\""],
        &on_enter,
        &near,
    ];
    assert_eq!(kinds, expected.concat());
}

#[test]
fn a_file_is_known_by_its_path() {
    let holds = |path| lists().file(path).map(|file| file.holds);
    assert_eq!(
        holds("errand/mission.kdl"),
        Some(Holds::Lines("mission-file"))
    );
    assert_eq!(
        holds("maps/valley/points.kdl"),
        Some(Holds::Lines("points"))
    );
    assert_eq!(
        holds("errand/stages/market/chapter.kdl"),
        Some(Holds::Lines("chapter-file"))
    );
    assert_eq!(
        holds("errand/stages/market/asleep.kdl"),
        Some(Holds::Lines("stage-file"))
    );
    assert_eq!(holds("shared/text/uk.tsv"), Some(Holds::Table("text")));
    for path in [
        "mission.kdl",
        "errand/missions.kdl",
        "errand/stages/.kdl",
        "errand/stages/a/b/c.kdl",
    ] {
        assert_eq!(holds(path), None, "{path}");
    }
}

#[test]
fn a_line_is_printed_as_its_form() {
    let printed = |block, word| {
        let lines = lists().block(block).iter();
        lines
            .filter(|line| line.word == word)
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(printed("mission", "start"), ["start at=<respawn-group>"]);
    assert_eq!(printed("mission", "stages"), ["stages <stage> ..."]);
    assert_eq!(
        printed("steps", "hint"),
        ["hint \"text, at most 76 letters\""]
    );
    assert_eq!(
        printed("variant", "option"),
        ["option NAME [weight=<whole number, 1 and up>] [{ ... }]"]
    );
}

#[test]
fn a_row_that_does_not_fit_is_told_with_its_line() {
    for (old, new, message) in [
        (
            "file | built | */herd",
            "files | built | */herd",
            "8: no kind of row is called 'files'",
        ),
        (
            "| herd | A herd",
            "| herd",
            "8: a 'file' has 4 fields after its kind, this one 3",
        ),
        (
            "node | built | rules",
            "node | done | rules",
            "13: a form is built or proposed, not 'done'",
        ),
        ("x:number[-5..]", "x", "10: 'x' has no type"),
        (
            "x:number[-5..]",
            "x:number[5]",
            "10: 'number[5]' is no type",
        ),
        (
            "x:number[-5..]",
            "x:point[1..]",
            "10: 'point[1..]' is no type",
        ),
        (
            "x:number[-5..]",
            "x:text[5..]",
            "10: 'text[5..]' is no type",
        ),
        (
            "x:number[-5..]",
            "x:names(@pace)",
            "10: 'names(@pace)' is no type",
        ),
        ("x:number[-5..]", "x:number!", "10: a value has no sign '!'"),
        ("if:cond", "if:cond?", "13: a named value has no sign '?'"),
        (
            "s:seconds o:point?",
            "o:point? s:seconds",
            "11: 's' stands behind a value that may be left out or stand many times",
        ),
        (
            "s:seconds o:point?",
            "s:seconds s:point?",
            "11: two values are called 's'",
        ),
        (
            "p:point*",
            "p:point* q:point",
            "12: 'q' stands behind a value that may be left out or stand many times",
        ),
        (
            "s:seconds o:point?",
            "s:seconds o:pont?",
            "11: there is no line that names a 'pont'",
        ),
        (
            "~how:@pace",
            "~how:@speed",
            "11: there is no list of words 'speed'",
        ),
        (
            "~how:@pace",
            "how:@pace",
            "11: 'prop herd wait how' is built and still in a family of what is built later",
        ),
        (
            "for:int",
            "~for:int",
            "11: 'prop herd wait for' is proposed and in no family",
        ),
        (
            "| rules | Rules",
            "| rule | Rules",
            "14: there is no block 'rule'",
        ),
        (
            "node | built | herd | point",
            "node | built | tent | rules",
            "14: the block 'tent' has a line 'rules' already",
        ),
        (
            "| lasting",
            "| always",
            "15: an event is lasting or a moment, not 'always'",
        ),
        ("calm ~run", "calm calm ~run", "18: 'calm' stands twice"),
        (
            "count | herd | once | point",
            "count | herd | twice | point",
            "20: no count is called 'twice'",
        ),
        (
            "count | herd | once | point",
            "count | herd | once | pint",
            "20: the block 'herd' has no line 'pint'",
        ),
        (
            "count | herd | once | point",
            "count | tent | once | wait",
            "21: 'wait' is counted twice in the block 'tent'",
        ),
        (
            "member | later | node herd flee\n",
            "member | sooner | node herd flee\n",
            "4: there is no family 'sooner'",
        ),
    ] {
        let rows = bad(old, new);
        assert!(
            rows.contains(&format!("schema.txt:{message}")),
            "{new}: {rows:?}"
        );
    }
    // The rows are read in several steps and told in the order of the file.
    let twice = "count | herd | never | point\nfamily | later | Again | the server | small";
    let lines = bad("count | herd | once | point", twice);
    assert_eq!(
        lines.iter().map(|row| &row[..13]).collect::<Vec<_>>(),
        ["schema.txt:20", "schema.txt:21"]
    );
    let unused = "member | later | enum pace run\nmember | later | enum pace walk";
    assert_eq!(
        bad("member | later | enum pace run", unused),
        ["schema.txt:8: no proposed form is called 'enum pace walk'"]
    );
    let column = "column | built | text | english | text! | The line";
    let lonely = format!("{column}\n{}", column.replace("text | e", "tex | e"));
    assert_eq!(
        bad(column, &lonely),
        ["schema.txt:20: nothing uses the table 'tex'"]
    );
    let herd = format!("{column}\n{}", column.replace("text | e", "herd | e"));
    assert_eq!(
        bad(column, &herd),
        ["schema.txt:20: a block is called 'herd', like this table"]
    );
}
