//! `mission.kdl`: the head of a mission.

use super::{Block, Context, Kind, Line, Need, Slot, Thing, Times};

const ANY_WHOLE: Kind = Kind::Whole { least: None };

pub static MISSION_FILE: Context = Context {
    name: "mission.kdl",
    lines: &[Line {
        word: "mission",
        times: Times::Once,
        values: &[one("id", Kind::New)],
        named: &[one("version", ANY_WHOLE)],
        block: Block::Must(&MISSION),
    }],
};

static MISSION: Context = Context {
    name: "a mission",
    lines: &[
        plain("title", Times::Once, &[one("t", Kind::Text)]),
        plain("about", Times::Once, &[one("t", Kind::Text)]),
        plain("map", Times::Once, &[one("id", Kind::Quoted)]),
        plain(
            "humans",
            Times::Once,
            &[one("least", ANY_WHOLE), one("most", ANY_WHOLE)],
        ),
        plain(
            "time-limit",
            Times::Once,
            &[one("s", Kind::Seconds { least: 1.0 })],
        ),
        plain(
            "restarts",
            Times::Once,
            &[one("n", Kind::Whole { least: Some(0) })],
        ),
        Line {
            word: "start",
            times: Times::Once,
            values: &[],
            named: &[one("at", Kind::NameOf(&[Thing::RespawnGroup]))],
            block: Block::None,
        },
        plain(
            "difficulties",
            Times::Once,
            &[many("d", Kind::NameOf(&[Thing::Difficulty]))],
        ),
        Line {
            word: "distances",
            times: Times::AtMostOnce,
            values: &[],
            named: &[
                at_most_one("near", Kind::Metres { least: 0.0 }),
                at_most_one("far", Kind::Metres { least: 0.0 }),
                at_most_one("floor", ANY_WHOLE),
            ],
            block: Block::None,
        },
        Line {
            word: "fact",
            times: Times::Any,
            values: &[one("id", Kind::New), one("start", ANY_WHOLE)],
            named: &[one("min", ANY_WHOLE), one("max", ANY_WHOLE)],
            block: Block::None,
        },
        Line {
            word: "variant",
            times: Times::Any,
            values: &[one("id", Kind::New)],
            named: &[],
            block: Block::Must(&VARIANT),
        },
        plain(
            "stages",
            Times::Once,
            &[many("s", Kind::NameOf(&[Thing::Stage]))],
        ),
        plain(
            "tracks",
            Times::AtMostOnce,
            &[many("t", Kind::NameOf(&[Thing::Track]))],
        ),
        Line {
            word: "pay",
            times: Times::AtMostOnce,
            values: &[],
            named: &[one("bonus", ANY_WHOLE)],
            block: Block::None,
        },
    ],
};

static VARIANT: Context = Context {
    name: "a variant",
    lines: &[Line {
        word: "option",
        times: Times::Any,
        values: &[one("id", Kind::New)],
        named: &[at_most_one("weight", Kind::Whole { least: Some(1) })],
        block: Block::May(&OPTION),
    }],
};

/// What the alias of an option can name.
const ALIASED: &[Thing] = &[
    Thing::Point,
    Thing::Area,
    Thing::Route,
    Thing::Site,
    Thing::Group,
    Thing::Scene,
    Thing::Camera,
];

static OPTION: Context = Context {
    name: "an option",
    lines: &[plain(
        "let",
        Times::Any,
        &[one("alias", Kind::New), one("is", Kind::NameOf(ALIASED))],
    )],
};

/// A line of values only.
const fn plain(word: &'static str, times: Times, values: &'static [Slot]) -> Line {
    Line {
        word,
        times,
        values,
        named: &[],
        block: Block::None,
    }
}

const fn one(name: &'static str, kind: Kind) -> Slot {
    Slot {
        name,
        kind,
        need: Need::One,
    }
}

const fn at_most_one(name: &'static str, kind: Kind) -> Slot {
    Slot {
        name,
        kind,
        need: Need::AtMostOne,
    }
}

const fn many(name: &'static str, kind: Kind) -> Slot {
    Slot {
        name,
        kind,
        need: Need::Many,
    }
}
