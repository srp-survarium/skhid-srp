use std::collections::BTreeMap;

use mission::Name;
use mission::shared::{BarkRule, Faction, Said, SaidBy};

use crate::definitions::Definitions;
use crate::lists::ROW;
use crate::read::Given;
use crate::reader::Reader;
use crate::{Fault, Unfit};

/// The rules for the short lines, as the table orders them.
pub(super) fn read(
    definitions: &mut Definitions,
    factions: &BTreeMap<Name, Faction>,
) -> Vec<BarkRule> {
    let tables = definitions.files("barks", |reader, rows| {
        let mut rules: Vec<(u32, BarkRule)> = Vec::new();
        for row in rows.all(ROW) {
            let line = row.node.line;
            let Some(rule) = rule(reader, row) else {
                reader.fault(Fault::new(line, Unfit::TakeOrText));
                continue;
            };
            if !can_be_heard(&rule, factions) {
                let by = rule.by.clone();
                reader.fault(Fault::new(line, Unfit::TakeWithoutVoice(by)));
            }
            let mut before = rules.iter();
            if let Some((first, _)) = before.find(|(_, other)| shut_out(other, &rule)) {
                reader.fault(Fault::new(line, Unfit::BarkTwice { first: *first }));
            }
            rules.push((line, rule));
        }
        rules
    });
    let rules = tables.into_iter().flatten();
    rules.map(|(_, rule)| rule).collect()
}

/// A take is spoken in the voice of a faction. A friend of the players may be of any, also of one without a voice.
fn can_be_heard(rule: &BarkRule, factions: &BTreeMap<Name, Faction>) -> bool {
    match (&rule.said, &rule.by) {
        (Said::Text(_), SaidBy::Faction(_) | SaidBy::Friend) => true,
        (Said::Take(_), SaidBy::Faction(faction)) => factions[faction].voice.is_some(),
        (Said::Take(_), SaidBy::Friend) => false,
    }
}

/// Whether the two are for one event and the same men, and are not both texts. Of several texts one is chosen; a kind of
/// take has its choice in the game's data.
fn shut_out(one: &BarkRule, other: &BarkRule) -> bool {
    let are_texts = matches!((&one.said, &other.said), (Said::Text(_), Said::Text(_)));
    (one.event, &one.by) == (other.event, &other.by) && !are_texts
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
