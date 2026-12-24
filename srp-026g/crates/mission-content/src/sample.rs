//! For tests: lines with everything their forms in the lists can have.

use crate::kdl::{Node, Number, Value};
use crate::lists::{Kind, Line, Unit, lists};
use crate::names::Names;
use crate::read::Lines;

/// One name for every kind of thing: that of a `point` is `a_point`.
pub(crate) fn names() -> Names {
    let things: Vec<_> = lists().kinds().flat_map(Kind::things).collect();
    let given = things.iter().map(|thing| (thing.0, sample_name(thing.0)));
    let given: Vec<(&str, String)> = given.collect();
    let given: Vec<_> = given
        .iter()
        .map(|(thing, name)| (*thing, name.as_str(), None))
        .collect();
    Names::made_of(&given)
}

fn sample_name(thing: &str) -> String {
    format!("a_{}", thing.replace('-', "_"))
}

/// A line with every value of its `form`, and with these lines in its block.
pub(crate) fn full(form: &Line, block: Vec<Node>) -> Node {
    let named = form.named.iter();
    Node {
        line: 1,
        word: form.word.to_owned(),
        values: form.values.iter().map(|slot| value(&slot.kind)).collect(),
        named: named
            .map(|slot| (slot.name.to_owned(), value(&slot.kind)))
            .collect(),
        block: Some(block),
    }
}

/// One line of every form in a block of the lists, with nothing in its own block.
pub(crate) fn every(block: &str) -> Vec<Node> {
    let forms = lists().block(block).iter();
    forms.map(|form| full(form, Vec::new())).collect()
}

fn value(kind: &Kind) -> Value {
    let text = |text: &str| Value::Text(text.to_owned());
    match kind {
        Kind::New(thing) => Value::Word(sample_name(thing.0)),
        Kind::Names(kind) => match value(kind) {
            Value::Word(word) | Value::Text(word) => Value::Text(word),
            other => panic!("names are words, not {other}"),
        },
        Kind::Word(list) => Value::Word(lists().words(list)[0].word.to_owned()),
        Kind::Number(Unit::Whole, _) => Value::Number(Number::Whole(1)),
        Kind::Number(..) => Value::Number(Number::Decimal(1.0)),
        Kind::Span => text("1 2"),
        Kind::Bool => Value::Bool(true),
        Kind::Condition => text("1 == 1"),
        Kind::Game(_) | Kind::Text { .. } | Kind::Quoted => text("text"),
        Kind::Flag => panic!("a flag stands in a table"),
        kind => Value::Word(sample_name(kind.things()[0].0)),
    }
}

/// These lines, as if they had been checked.
pub(crate) fn lines<'a>(nodes: &'a [Node], block: &'static str) -> Lines<'a> {
    Lines::of(nodes, block)
}
