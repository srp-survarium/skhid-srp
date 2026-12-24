use mission::shared::{BarkRule, Said};

use crate::definitions::Definitions;
use crate::lists::ROW;
use crate::read::Given;
use crate::reader::Reader;
use crate::{Fault, Unfit};

/// The rules for the short lines, as the table orders them.
pub(super) fn read(definitions: &mut Definitions) -> Vec<BarkRule> {
    let tables = definitions.files("barks", |reader, rows| {
        let mut rules: Vec<(u32, BarkRule)> = Vec::new();
        for row in rows.all(ROW) {
            let line = row.node.line;
            let Some(rule) = rule(reader, row) else {
                reader.fault(Fault::new(line, Unfit::TakeOrText));
                continue;
            };
            let same =
                |(_, other): &&(u32, BarkRule)| (other.event, &other.by) == (rule.event, &rule.by);
            if let Some((first, _)) = rules.iter().find(same) {
                reader.fault(Fault::new(line, Unfit::BarkTwice { first: *first }));
            }
            rules.push((line, rule));
        }
        rules
    });
    let rules = tables.into_iter().flatten();
    rules.map(|(_, rule)| rule).collect()
}

/// None: it has a take and a text, or neither.
fn rule(reader: &Reader, row: Given) -> Option<BarkRule> {
    let said = match (row.at_most_one("voice"), row.at_most_one("line")) {
        (Some(take), None) => Said::Take(take),
        (None, Some(text)) => Said::Text(text),
        (Some(_), Some(_)) | (None, None) => return None,
    };
    Some(BarkRule {
        event: row.one("event"),
        by: reader.one(row, "who"),
        said,
        caption: row.one("caption"),
        cooldown: row.one("cooldown"),
        one_of_group: row.flag("group"),
    })
}
