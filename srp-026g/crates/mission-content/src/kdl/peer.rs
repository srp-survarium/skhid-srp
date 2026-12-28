//! Our reader beside a whole KDL 2 reader that somebody else wrote: what ours takes, the other reads the
//! same. In the crate's tests [`read`] asks this of every text that it takes.

use kdl::{KdlDocument, KdlNode, KdlValue};

use super::{Node, Number, Value, read};

/// A node as far as two readers can be held to each other. A name without quotes and a text in quotes are
/// both a string of KDL.
#[derive(Debug, PartialEq)]
struct Plain {
    word: String,
    values: Vec<KdlValue>,
    named: Vec<(String, KdlValue)>,
    block: Option<Vec<Plain>>,
}

fn ours(nodes: &[Node]) -> Vec<Plain> {
    let value = |value: &Value| match value {
        Value::Word(word) | Value::Text(word) => KdlValue::String(word.clone()),
        Value::Number(Number::Whole(whole)) => KdlValue::Integer((*whole).into()),
        Value::Number(Number::Decimal(decimal)) => KdlValue::Float(*decimal),
        Value::Bool(bool) => KdlValue::Bool(*bool),
    };
    let plain = |node: &Node| Plain {
        word: node.word.clone(),
        values: node.values.iter().map(value).collect(),
        named: node
            .named
            .iter()
            .map(|(key, his)| (key.clone(), value(his)))
            .collect(),
        block: node.block.as_deref().map(ours),
    };
    nodes.iter().map(plain).collect()
}

fn theirs(nodes: &[KdlNode]) -> Vec<Plain> {
    let plain = |node: &KdlNode| {
        let (named, values): (Vec<_>, Vec<_>) = node
            .entries()
            .iter()
            .partition(|entry| entry.name().is_some());
        let named = named.into_iter().filter_map(|entry| {
            let key = entry.name()?.value().to_owned();
            Some((key, entry.value().clone()))
        });
        Plain {
            word: node.name().value().to_owned(),
            values: values.iter().map(|entry| entry.value().clone()).collect(),
            named: named.collect(),
            block: node.children().map(|block| theirs(block.nodes())),
        }
    };
    nodes.iter().map(plain).collect()
}

fn others(text: &str) -> Vec<Plain> {
    let document = KdlDocument::parse(text);
    let document =
        document.unwrap_or_else(|why| panic!("the other reader refuses {text:?}: {why:?}"));
    theirs(document.nodes())
}

/// Panics unless the other reader reads these nodes from this text.
pub(super) fn assert_agrees(text: &str, nodes: &[Node]) {
    assert_eq!(ours(nodes), others(text), "ours and theirs of {text:?}");
}

#[test]
fn a_difference_of_any_kind_is_seen() {
    let nodes = read("stash box 1 open=#true {\n}\n").expect("a node");
    for other in [
        "sack box 1 open=#true {\n}\n",
        "stash bag 1 open=#true {\n}\n",
        "stash box 2 open=#true {\n}\n",
        "stash box 1.0 open=#true {\n}\n",
        "stash box 1 shut=#true {\n}\n",
        "stash box 1 open=#false {\n}\n",
        "stash box 1 open=#true\n",
        "stash box 1 open=#true {\n    stash\n}\n",
    ] {
        assert_ne!(ours(&nodes), others(other), "{other:?}");
    }
}
