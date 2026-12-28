use std::collections::BTreeMap;

use mission::Name;
use mission::shared::{BarkRule, Faction, Said, SaidBy};

use crate::definitions::Definitions;
use crate::lists::ROW;
use crate::read::Given;
use crate::reader::Reader;
use crate::{Fault, Unfit};

/// The rules for the short lines, as the table orders them. Rows with a text for one event and the same men are one
/// rule: one of its texts is said, and then the rule has its pause.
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
            let mut before = rules.iter_mut();
            let is_same = |other: &BarkRule| (other.event, &other.by) == (rule.event, &rule.by);
            match before.find(|(_, other)| is_same(other)) {
                Some((first, other)) => {
                    let slip = join(*first, other, rule).err();
                    slip.into_iter()
                        .for_each(|slip| reader.fault(Fault::new(line, slip)));
                }
                None => rules.push((line, rule)),
            }
        }
        rules
    });
    let rules = tables.into_iter().flatten();
    rules.map(|(_, rule)| rule).collect()
}

/// A take is spoken in the voice of a faction. A friend of the players may be of any, also of one without a voice.
fn can_be_heard(rule: &BarkRule, factions: &BTreeMap<Name, Faction>) -> bool {
    match (&rule.said, &rule.by) {
        (Said::Texts(_), SaidBy::Faction(_) | SaidBy::Friend) => true,
        (Said::Take(_), SaidBy::Faction(faction)) => factions[faction].voice.is_some(),
        (Said::Take(_), SaidBy::Friend) => false,
    }
}

/// Takes the texts of another row into the rule that stands at the line `first`. A kind of take has its choice in the
/// game's data, so it stands alone.
fn join(first: u32, rule: &mut BarkRule, row: BarkRule) -> Result<(), Unfit> {
    let how = |rule: &BarkRule| (rule.caption, rule.cooldown, rule.one_of_group);
    let is_said_alike = how(rule) == how(&row);
    match (&mut rule.said, row.said) {
        (Said::Texts(_), Said::Texts(_)) if !is_said_alike => Err(Unfit::BarksDiffer { first }),
        (Said::Texts(texts), Said::Texts(more)) => {
            texts.extend(more);
            Ok(())
        }
        (Said::Take(_), _) | (_, Said::Take(_)) => Err(Unfit::BarkTwice { first }),
    }
}

/// None: it has a take and a text, or neither.
fn rule(reader: &Reader, row: Given) -> Option<BarkRule> {
    let said = match (row.at_most_one("voice"), row.at_most_one("line")) {
        (Some(take), None) => Said::Take(take),
        (None, Some(text)) => Said::Texts(vec![text]),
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
