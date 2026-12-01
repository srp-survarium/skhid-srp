//! Catch the Battery's holding score pays within what one match can give: a place counts event 20
//! once a mark of held time (`catch_battery_rule::MARK_MS`), and its rule counts no held time past
//! the target, so no place counts more than a whole win's marks (12). Only the payment copy is cut:
//! score, quests and rating keep the counters as played.

use survarium::v026g::match_msgs::snapshot::{Statistics, event};
use survarium::v026g::match_msgs::static_info::CATCH_BATTERY_WEIGHTS;

use super::battery_cap::cut;
use super::research_cap::Cut;

/// Each place's event 20 to `marks`, the most its rule counts in a match.
pub(crate) fn cap(statistics: &mut Statistics, marks: u32) -> Vec<Cut> {
    let weight = CATCH_BATTERY_WEIGHTS[0].1 as u32;
    let mut cuts = Vec::new();
    for (place, player) in statistics.players.iter_mut().enumerate() {
        let counted = player.total(event::PUT_VICTORY_ITEM_IN_CONTAINER);
        if counted > marks {
            cut(&mut player.events[event::PUT_VICTORY_ITEM_IN_CONTAINER], marks);
            cuts.push(Cut { place, scored: counted * weight, paid: marks * weight });
        }
    }
    cuts
}
