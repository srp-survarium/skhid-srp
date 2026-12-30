//! Who holds the interface, and what shows of it then.
#![forbid(unsafe_code)]
use super::slots::Slot;

/// A mode that hides the interface for the whole match.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::native::hud) enum Forced {
    Blackout,
    FactionWars,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Holder {
    /// The player, with the key that hides the interface.
    Player { hidden: bool },
    /// A mode. The key does nothing, and only what the player asks for shows.
    Mode(Forced),
}

/// What the player looks at now, by the game's own calls. A replay and a
/// spectator have no state of their own: the game sends them the same calls.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::native::hud) enum Look {
    /// The Tab list is held up or let go.
    List(bool),
    /// The kits are offered (dead, or before the start) or taken away.
    Kits(bool),
    /// The chat is typed in or left.
    Typing(bool),
}

/// How much of the match bar shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::native::hud) enum Bar {
    Whole,
    /// A mode holds the interface: the match's time alone, with the Tab list.
    TimeOnly,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::native::hud) struct Interface {
    holder: Holder,
    list: bool,
    kits: bool,
    typing: bool,
}

impl Default for Interface {
    fn default() -> Self {
        Self {
            holder: Holder::Player { hidden: false },
            list: false,
            kits: false,
            typing: false,
        }
    }
}

impl Interface {
    /// The key. A mode's hold is the match's, not the player's.
    pub fn key(self, hidden: bool) -> Self {
        match self.holder {
            Holder::Player { .. } => Self {
                holder: Holder::Player { hidden },
                ..self
            },
            Holder::Mode(_) => self,
        }
    }

    /// A match told what its mode does. Without a hold the interface shows,
    /// whatever the key did before.
    pub fn force(self, forced: Option<Forced>) -> Self {
        Self {
            holder: forced.map_or(Holder::Player { hidden: false }, Holder::Mode),
            ..self
        }
    }

    pub fn look(self, look: Look) -> Self {
        match look {
            Look::List(list) => Self { list, ..self },
            Look::Kits(kits) => Self { kits, ..self },
            Look::Typing(typing) => Self { typing, ..self },
        }
    }

    /// Another match: the list and the kits are away, and the interface
    /// shows. A mode keeps its hold until the new match tells its own, and
    /// a line being typed is not lost.
    pub fn new_match(self) -> Self {
        self.key(false)
            .look(Look::List(false))
            .look(Look::Kits(false))
    }

    pub fn forced(self) -> Option<Forced> {
        match self.holder {
            Holder::Player { .. } => None,
            Holder::Mode(forced) => Some(forced),
        }
    }

    /// The answer to the game's key: what it calls hidden.
    pub fn hidden(self) -> bool {
        match self.holder {
            Holder::Player { hidden } => hidden,
            Holder::Mode(_) => true,
        }
    }

    pub fn typing(self) -> bool {
        self.typing
    }

    pub fn kits(self) -> bool {
        self.kits
    }

    pub fn bar(self) -> Bar {
        match self.holder {
            Holder::Player { .. } => Bar::Whole,
            Holder::Mode(_) => Bar::TimeOnly,
        }
    }

    /// Whether the chat's last lines stay on the screen instead of fading:
    /// they are read with Tab in a forced interface. A line being typed
    /// holds them itself.
    pub fn holds_chat(self) -> bool {
        self.forced().is_some() && self.list && !self.typing
    }

    /// Whether a slot may show. Its part still decides whether it has
    /// anything to show there.
    pub fn shows(self, slot: Slot) -> bool {
        use Slot::*;
        match (self.holder, slot) {
            // The scene's, not the interface's.
            (_, Effects | DeathView | Black) => true,
            (Holder::Player { hidden: true }, _) => false,
            (Holder::Player { hidden: false }, TabList | TaskTexts) => self.list,
            (Holder::Player { hidden: false }, Kits) => self.kits,
            (Holder::Player { hidden: false }, _) => true,
            (Holder::Mode(_), Countdown | Prompt | ModeNotice) => true,
            (Holder::Mode(_), Chat) => self.list || self.typing,
            (Holder::Mode(_), MatchBar | Speakers | TabList) => self.list,
            (Holder::Mode(_), Player | QuickSlots) => self.list && !self.kits,
            (Holder::Mode(_), Kits) => self.list && self.kits,
            (
                Holder::Mode(_),
                HitMarks | Shades | Map | Tasks | TaskTexts | Feed | Rows | Crosshair | Warning
                | Announcement | FreezeResult | Status | Readout,
            ) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(interface: Interface) -> Vec<Slot> {
        Slot::ALL
            .into_iter()
            .filter(|&slot| interface.shows(slot))
            .collect()
    }

    #[test]
    fn the_key_hides_all_but_the_scenes_own_layers() {
        let open = Interface::default();
        let asked = [Slot::TaskTexts, Slot::TabList, Slot::Kits];
        let rest = Slot::ALL.into_iter().filter(|slot| !asked.contains(slot));
        assert_eq!(shown(open), rest.collect::<Vec<_>>());
        let hidden = open.key(true);
        assert!(hidden.hidden());
        assert_eq!(shown(hidden), [Slot::Effects, Slot::DeathView, Slot::Black]);
        // Tab, the kits and the chat open under it and show nothing.
        let busy = hidden
            .look(Look::List(true))
            .look(Look::Kits(true))
            .look(Look::Typing(true));
        assert_eq!(shown(busy), shown(hidden));
        assert_eq!(shown(busy.key(false)), Slot::ALL);
    }

    #[test]
    fn a_mode_takes_the_interface_from_the_key_and_hands_it_back_shown() {
        for mode in [Forced::Blackout, Forced::FactionWars] {
            let forced = Interface::default().key(true).force(Some(mode));
            assert!(forced.hidden());
            assert_eq!(forced.key(false), forced);
            assert_eq!(forced.key(true), forced);
            assert_eq!(forced.bar(), Bar::TimeOnly);
            let back = forced.force(None);
            assert!(!back.hidden() && back.forced().is_none());
            assert_eq!(back.bar(), Bar::Whole);
        }
        // A plain match is told so too, and that undoes the key.
        assert!(!Interface::default().key(true).force(None).hidden());
    }

    #[test]
    fn a_forced_interface_shows_what_the_player_asks_for() {
        use Slot::*;
        let forced = Interface::default().force(Some(Forced::Blackout));
        let always = [Effects, DeathView, Black, Countdown, ModeNotice, Prompt];
        assert_eq!(shown(forced), always);
        assert_eq!(shown(forced.look(Look::Kits(true))), always);
        let with = |more: &[Slot]| {
            Slot::ALL
                .into_iter()
                .filter(|slot| always.contains(slot) || more.contains(slot))
                .collect::<Vec<_>>()
        };
        assert_eq!(shown(forced.look(Look::Typing(true))), with(&[Chat]));
        let tab = forced.look(Look::List(true));
        assert_eq!(
            shown(tab),
            with(&[Player, QuickSlots, MatchBar, Chat, Speakers, TabList])
        );
        assert_eq!(
            shown(tab.look(Look::Kits(true))),
            with(&[MatchBar, Chat, Speakers, TabList, Kits])
        );
        assert!(tab.holds_chat() && !forced.holds_chat());
        assert!(!tab.look(Look::Typing(true)).holds_chat());
        assert!(!tab.force(None).holds_chat());
    }

    #[test]
    fn a_new_match_keeps_a_modes_hold_and_a_line_being_typed() {
        let busy = Interface::default()
            .key(true)
            .look(Look::List(true))
            .look(Look::Kits(true))
            .look(Look::Typing(true));
        assert_eq!(
            busy.new_match(),
            Interface::default().look(Look::Typing(true))
        );
        let forced = busy.force(Some(Forced::FactionWars));
        assert_eq!(forced.new_match().forced(), Some(Forced::FactionWars));
        assert!(!forced.new_match().shows(Slot::TabList));
    }
}
