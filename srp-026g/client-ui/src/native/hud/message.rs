//! The game's calls into the HUD: one closed set, parsed once. Each part
//! parses its own in its own file. This one knows only the parts.
#![forbid(unsafe_code)]
use super::*;

/// A call by the part it is for.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Message {
    Frame(frame::Message),
    Status(status::Message),
    Player(player::Message),
    Weapon(weapon::Message),
    Crosshair(crosshair::Message),
    Effects(effects::Message),
    QuickSlots(quick_slots::Message),
    Maps(maps::Message),
    TabList(tab_list::Message),
    RowMenu(row_menu::Message),
    Speakers(speakers::Message),
    Kits(kits::Message),
    Chat(chat::Message),
    Feed(feed::Message),
    Prompt(prompt::Message),
    Warning(warning::Message),
    Readout(readout::Message),
    Tasks(tasks::Message),
}

type Parser = fn(&str, &[Value]) -> Reply<Message>;

/// The parts' parsers. Each refuses a name of another part with
/// `Fault::UnknownMethod`, and the next is asked. No name has two parts.
const PARTS: &[Parser] = &[
    |name, args| frame::Message::parse(name, args).map(Message::Frame),
    |name, args| status::Message::parse(name, args).map(Message::Status),
    |name, args| player::Message::parse(name, args).map(Message::Player),
    |name, args| weapon::Message::parse(name, args).map(Message::Weapon),
    |name, args| crosshair::Message::parse(name, args).map(Message::Crosshair),
    |name, args| effects::Message::parse(name, args).map(Message::Effects),
    |name, args| quick_slots::Message::parse(name, args).map(Message::QuickSlots),
    |name, args| maps::Message::parse(name, args).map(Message::Maps),
    |name, args| tab_list::Message::parse(name, args).map(Message::TabList),
    |name, args| row_menu::Message::parse(name, args).map(Message::RowMenu),
    |name, args| speakers::Message::parse(name, args).map(Message::Speakers),
    |name, args| kits::Message::parse(name, args).map(Message::Kits),
    |name, args| chat::Message::parse(name, args).map(Message::Chat),
    |name, args| feed::Message::parse(name, args).map(Message::Feed),
    |name, args| prompt::Message::parse(name, args).map(Message::Prompt),
    |name, args| warning::Message::parse(name, args).map(Message::Warning),
    |name, args| readout::Message::parse(name, args).map(Message::Readout),
    |name, args| tasks::Message::parse(name, args).map(Message::Tasks),
    // THE MODES (HM1) are asked here, for their 25 calls: the two tables of
    // "Calls in" in hud-modes.md and `set_parameterized_message`. A parser
    // that answers `None` for another part's name goes in as
    //     |name, args| modes::Message::parse(name, args)
    //         .unwrap_or(Err(Fault::UnknownMethod))
    //         .map(Message::Modes),
    // with `Modes(modes::Message)` above and its arm in `Hud::handle`. There
    // the word on a forced interface goes to `Frame::change`.
];

impl Message {
    /// A call by its path under the root.
    pub fn parse(path: &str, args: &[Value]) -> Reply<Self> {
        PARTS
            .iter()
            .map(|parse| parse(path, args))
            .find(|message| !matches!(message, Err(Fault::UnknownMethod)))
            .unwrap_or(Err(Fault::UnknownMethod))
    }

    /// A field of the old movie the game writes. All of them are the Tab
    /// list's.
    pub fn parse_field(path: &str, value: &Value) -> Reply<Self> {
        tab_list::Message::parse_field(path, value).map(Self::TabList)
    }
}

#[cfg(test)]
mod tests;
