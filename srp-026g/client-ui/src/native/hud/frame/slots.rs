//! The places of the HUD's parts: their order on the screen, and where
//! each hangs.
#![forbid(unsafe_code)]
use super::layout::Hang;
use crate::native::layout::Align::{Centre, End, Start};

/// Every place a part draws in, bottom to top. A part draws into the group
/// of its slot and nowhere else, so the order is decided here alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::native::hud) enum Slot {
    /// Pain, blood and a grenade's flash.
    Effects,
    /// The view closing while dead.
    DeathView,
    /// The black between rounds.
    Black,
    HitMarks,
    Shades,
    Map,
    QuickSlots,
    /// The body with its stamina, and the ammunition: one block.
    Player,
    Tasks,
    TaskTexts,
    Chat,
    Feed,
    MatchBar,
    /// What a mode shows under the bar.
    Rows,
    Speakers,
    Countdown,
    ModeNotice,
    Crosshair,
    Warning,
    /// The game's short message.
    Announcement,
    FreezeResult,
    Prompt,
    TabList,
    Kits,
    /// The fps line with the resync mark.
    Status,
    Readout,
}

/// Where a slot is drawn. It decides the unit its part draws in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::native::hud) enum Layer {
    /// Under the interface, in screen pixels.
    Behind,
    /// The interface, in HUD units.
    Interface,
    /// Over it, in screen pixels.
    Over,
}

impl Slot {
    pub const ALL: [Self; 26] = [
        Self::Effects,
        Self::DeathView,
        Self::Black,
        Self::HitMarks,
        Self::Shades,
        Self::Map,
        Self::QuickSlots,
        Self::Player,
        Self::Tasks,
        Self::TaskTexts,
        Self::Chat,
        Self::Feed,
        Self::MatchBar,
        Self::Rows,
        Self::Speakers,
        Self::Countdown,
        Self::ModeNotice,
        Self::Crosshair,
        Self::Warning,
        Self::Announcement,
        Self::FreezeResult,
        Self::Prompt,
        Self::TabList,
        Self::Kits,
        Self::Status,
        Self::Readout,
    ];

    pub fn layer(self) -> Layer {
        match self {
            Self::Effects | Self::DeathView | Self::Black => Layer::Behind,
            Self::Status | Self::Readout => Layer::Over,
            _ => Layer::Interface,
        }
    }

    /// The node's name, for `Stage::node` and traces.
    pub fn name(self) -> &'static str {
        match self {
            Self::Effects => "effects",
            Self::DeathView => "death_view",
            Self::Black => "black",
            Self::HitMarks => "hit_marks",
            Self::Shades => "shades",
            Self::Map => "map",
            Self::QuickSlots => "quick_slots",
            Self::Player => "player",
            Self::Tasks => "tasks",
            Self::TaskTexts => "task_texts",
            Self::Chat => "chat",
            Self::Feed => "feed",
            Self::MatchBar => "match_bar",
            Self::Rows => "rows",
            Self::Speakers => "speakers",
            Self::Countdown => "countdown",
            Self::ModeNotice => "mode_notice",
            Self::Crosshair => "crosshair",
            Self::Warning => "warning",
            Self::Announcement => "announcement",
            Self::FreezeResult => "freeze_result",
            Self::Prompt => "prompt",
            Self::TabList => "tab_list",
            Self::Kits => "kits",
            Self::Status => "status",
            Self::Readout => "readout",
        }
    }

    /// Where the slot hangs until its part says otherwise (`Frame::hang`):
    /// the map with its setting, the feed under the tasks, and all that a
    /// mode moves.
    pub(in crate::native::hud) fn hangs(self) -> Hang {
        let boxed = |across, down| Hang::Box { across, down };
        match self {
            Self::Map => boxed(Start(78.), End(-36.)),
            Self::QuickSlots => boxed(Centre(0.), End(-15.)),
            Self::Player => boxed(End(-26.), End(-51.)),
            Self::Tasks => boxed(End(44.), Start(25.)),
            Self::TaskTexts => boxed(End(-126.), Start(22.)),
            Self::Chat => boxed(Centre(0.), End(-150.)),
            Self::Feed => boxed(End(-56.), Start(120.)),
            Self::Speakers => boxed(End(-56.), Centre(50.)),
            // Aside of the middle until the first word on the points.
            Self::MatchBar => boxed(Centre(230.), Start(56.)),
            Self::Countdown => boxed(Centre(0.), Start(10.)),
            Self::Warning => boxed(Centre(0.), Start(145.)),
            Self::Prompt => boxed(Centre(289.), Centre(0.)),
            Self::TabList => boxed(Centre(-40.), Centre(-100.)),
            Self::Crosshair => Hang::MiddlePixel,
            Self::Kits => Hang::KitRow,
            Self::Effects => Hang::Painting,
            // In screen pixels.
            Self::Status => boxed(Start(20.), Start(8.)),
            Self::DeathView
            | Self::Black
            | Self::HitMarks
            | Self::Shades
            | Self::Rows
            | Self::ModeNotice
            | Self::Announcement
            | Self::FreezeResult
            | Self::Readout => Hang::Screen,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_slot_is_listed_once_in_its_order() {
        for (at, slot) in Slot::ALL.into_iter().enumerate() {
            assert_eq!(slot as usize, at, "{slot:?}");
        }
        // The layers follow each other: one group a layer holds the order.
        let layers = Slot::ALL.map(|slot| slot.layer() as usize);
        assert!(layers.is_sorted());
        let mut names = Slot::ALL.map(Slot::name);
        names.sort_unstable();
        assert!(names.windows(2).all(|pair| pair[0] != pair[1]));
    }
}
