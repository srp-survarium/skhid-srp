//! The ambushes of a mission: they stand in the files of its encounters.

use std::collections::BTreeMap;

use mission::ambush::{Ambush, Post, Spring, Withdrawal};
use mission::{Metres, Name};

use crate::definitions::Definitions;
use crate::read::Given;
use crate::reader::Reader;

/// How close a foe stands who springs an ambush, metres, where its line says nothing.
const NEAR: f64 = 6.0;

pub(crate) fn read(definitions: &mut Definitions) -> BTreeMap<Name, Ambush> {
    definitions.told("encounters", "ambush", ambush)
}

fn ambush(reader: &mut Reader, line: Given) -> Ambush {
    let block = line.block();
    let spring = block.once("spring");
    reader.not_yet_values(spring, &["who", "at-least", "after"]);
    let posts = block.all("post").map(|post| Post {
        at: post.one("at"),
        face: post.one("face"),
        rear: post.flag("rear"),
    });
    let tells = block.all("tell").filter_map(|tell| {
        reader.not_yet_values(tell, &["trap", "round"]);
        tell.at_most_one("remark")
    });
    let tells = tells.collect();
    let withdraw = block.at_most_once("then").map(|then| Withdrawal {
        to: then.one("to"),
        after: then.at_most_one("after"),
        dead: then.at_most_one("dead"),
    });
    Ambush {
        group: line.one("group"),
        posts: posts.collect(),
        kill: block.once("kill").one("area"),
        spring: Spring {
            carrier_of: spring.at_most_one("carrier-of"),
            near: spring.at_most_one("near").unwrap_or(Metres(NEAR)),
        },
        withdraw,
        tells,
    }
}
