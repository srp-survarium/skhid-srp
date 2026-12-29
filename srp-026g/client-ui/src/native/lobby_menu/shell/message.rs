//! Calls to the frame.
use super::super::wire::{bit, flag, narrow, none, one, text, uint};
use crate::Value;
use std::collections::BTreeMap;
use ui_model::{Fault, Reply, slots::Slot};

/// What the game opens and closes by name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Subsystem {
    Skills,
    Inventory,
    Shop,
    Clan,
    Players,
    Missions,
    Friends,
    Play,
}

impl Subsystem {
    pub const ALL: [Self; 8] = [
        Self::Skills,
        Self::Inventory,
        Self::Shop,
        Self::Clan,
        Self::Players,
        Self::Missions,
        Self::Friends,
        Self::Play,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Skills => "SkillTree",
            Self::Inventory => "Inventory",
            Self::Shop => "Shop",
            Self::Clan => "Clan",
            Self::Players => "Rating",
            Self::Missions => "Quests",
            Self::Friends => "FriendList",
            Self::Play => "PlayButton",
        }
    }

    fn read(value: &Value) -> Reply<Self> {
        let name = text(value)?;
        Self::ALL
            .into_iter()
            .find(|subsystem| subsystem.name() == name)
            .ok_or(Fault::Argument)
    }
}

/// A window with a key of the player's, which the game tells.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum KeyWindow {
    Character,
    Shop,
    Inventory,
    Friends,
}

/// The two buttons in the corner. They stand over every dialog while the
/// lobby is up, and in the bar while a match loads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CornerButton {
    Exit,
    Settings,
}

/// The black over the 3D scene, under every panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Shade {
    Gone,
    Dark { per_mille: u16, spinner: bool },
}

/// A panel waits for the server's answer. The movie had locks for the 3D
/// character and the skills too, which no caller in the game sets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lock {
    Kit(KitLock),
    Shop(bool),
    Inventory(bool),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum KitLock {
    Open,
    /// The slot whose change is asked, when it is one of the kit's.
    Closed {
        slot: Option<Slot>,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    /// Every text by its key, at the start and when the language changes.
    Labels(BTreeMap<String, String>),
    /// Items' tips show their ids.
    DebugItems,
    /// An account signed in.
    SignedIn,
    /// The connection to the server is lost, or is back.
    Connected(bool),
    Corner {
        button: CornerButton,
        over_dialogs: bool,
    },
    Allow {
        subsystem: Subsystem,
        allowed: bool,
    },
    Close(Subsystem),
    Lock(Lock),
    /// One press of Esc. `Question::ActiveWindow` came before it.
    Escape,
    ToggleInterface,
    ToggleWindow(KeyWindow),
    Shade(Shade),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_localization_data" => match one(args)? {
                Value::Object(labels) => labels
                    .iter()
                    .map(|(key, label)| Ok((key.clone(), text(label)?)))
                    .collect::<Reply<_>>()
                    .map(Self::Labels),
                _ => Err(Fault::Argument),
            },
            "set_debug_items" => none(args, Self::DebugItems),
            "close_slide" => none(args, Self::SignedIn),
            "show_sync" => none(args, Self::Connected(false)),
            "close_sync" => none(args, Self::Connected(true)),
            "set_sybsystem_enabled" => match args {
                [subsystem, allowed] => Ok(Self::Allow {
                    subsystem: Subsystem::read(subsystem)?,
                    allowed: flag(allowed)?,
                }),
                _ => Err(Fault::Argument),
            },
            // The game only ever closes one so.
            "set_sybsystem_active" => match args {
                [subsystem, Value::Bool(false)] => Ok(Self::Close(Subsystem::read(subsystem)?)),
                _ => Err(Fault::Argument),
            },
            "set_ui_element_lock_state" => match args {
                [element, locked, slot] => {
                    let locked = flag(locked)?;
                    // The slot is a byte: also 100 and 200 for a move out of
                    // the kit, 0xFF for all of it.
                    let slot = narrow::<u8>(slot)?;
                    Ok(Self::Lock(match uint(element)? {
                        0 if locked => Lock::Kit(KitLock::Closed {
                            slot: Slot::from_index(slot.into()),
                        }),
                        0 => Lock::Kit(KitLock::Open),
                        1 => Lock::Shop(locked),
                        2 => Lock::Inventory(locked),
                        _ => return Err(Fault::Argument),
                    }))
                }
                _ => Err(Fault::Argument),
            },
            "close_active_window" => none(args, Self::Escape),
            "toggle_interface" => none(args, Self::ToggleInterface),
            "show_character_toggle" => none(args, Self::ToggleWindow(KeyWindow::Character)),
            "show_shop_toggle" => none(args, Self::ToggleWindow(KeyWindow::Shop)),
            "show_inventory_toggle" => none(args, Self::ToggleWindow(KeyWindow::Inventory)),
            "show_friends_toggle" => none(args, Self::ToggleWindow(KeyWindow::Friends)),
            "srp_scene_fade" => match args {
                [per_mille, spinner] => {
                    let spinner = bit(spinner)?;
                    Ok(Self::Shade(match narrow(per_mille)? {
                        0 => Shade::Gone,
                        per_mille @ 1..=1000 => Shade::Dark { per_mille, spinner },
                        _ => return Err(Fault::Argument),
                    }))
                }
                _ => Err(Fault::Argument),
            },
            _ => Err(Fault::UnknownMethod),
        }
    }

    /// The game enables an element it names by its path. Only these two
    /// are ever named: the others were the tutorial's.
    pub fn element(path: &str, enabled: bool) -> Reply<Self> {
        let button = match path {
            "statusPanel.btn_off" => CornerButton::Exit,
            "statusPanel.btn_settings" => CornerButton::Settings,
            _ => return Err(Fault::Target),
        };
        Ok(Self::Corner {
            button,
            over_dialogs: enabled,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::wire::tests::object;
    use super::*;

    fn parse(name: &str, args: &[Value]) -> Reply<Message> {
        Message::parse(name, args)
    }

    #[test]
    fn the_calls_without_arguments_take_none() {
        for (name, message) in [
            ("set_debug_items", Message::DebugItems),
            ("close_slide", Message::SignedIn),
            ("show_sync", Message::Connected(false)),
            ("close_sync", Message::Connected(true)),
            ("close_active_window", Message::Escape),
            ("toggle_interface", Message::ToggleInterface),
            (
                "show_friends_toggle",
                Message::ToggleWindow(KeyWindow::Friends),
            ),
        ] {
            assert_eq!(parse(name, &[]), Ok(message), "{name}");
            assert_eq!(parse(name, &[true.into()]), Err(Fault::Argument), "{name}");
        }
    }

    #[test]
    fn labels_are_texts_by_key() {
        let labels = object([("yes", "Так".into()), ("no", "Ні".into())]);
        let Ok(Message::Labels(read)) = parse("set_localization_data", &[labels]) else {
            panic!()
        };
        assert_eq!(read["yes"], "Так");
        assert_eq!(
            parse("set_localization_data", &[object([("yes", 1u32.into())])]),
            Err(Fault::Argument)
        );
    }

    /// The eight names at 0x22A200, and the two calls that carry them.
    #[test]
    fn a_subsystem_is_one_of_the_games_eight_names() {
        for subsystem in Subsystem::ALL {
            assert_eq!(
                parse(
                    "set_sybsystem_enabled",
                    &[subsystem.name().into(), true.into()]
                ),
                Ok(Message::Allow {
                    subsystem,
                    allowed: true
                })
            );
            assert_eq!(
                parse(
                    "set_sybsystem_active",
                    &[subsystem.name().into(), false.into()]
                ),
                Ok(Message::Close(subsystem))
            );
        }
        assert_eq!(
            parse("set_sybsystem_enabled", &["Chat".into(), true.into()]),
            Err(Fault::Argument)
        );
        assert_eq!(
            parse("set_sybsystem_active", &["Shop".into(), true.into()]),
            Err(Fault::Argument)
        );
    }

    #[test]
    fn a_lock_names_a_panel_and_the_kits_slot_if_it_is_one() {
        let lock = |element: u32, locked: bool, slot: u32| {
            parse(
                "set_ui_element_lock_state",
                &[element.into(), locked.into(), slot.into()],
            )
        };
        let kit = |slot| Ok(Message::Lock(Lock::Kit(KitLock::Closed { slot })));
        assert_eq!(lock(0, true, 7), kit(Some(Slot::Weapon1)));
        // 0x2A5BCA: all of it; 0x2892CB: a move to the inventory.
        assert_eq!(lock(0, true, 0xFF), kit(None));
        assert_eq!(lock(0, true, 100), kit(None));
        assert_eq!(
            lock(0, false, 0),
            Ok(Message::Lock(Lock::Kit(KitLock::Open)))
        );
        assert_eq!(lock(1, true, 0), Ok(Message::Lock(Lock::Shop(true))));
        assert_eq!(lock(2, false, 0), Ok(Message::Lock(Lock::Inventory(false))));
        assert_eq!(lock(3, true, 0), Err(Fault::Argument));
        assert_eq!(lock(0, true, 256), Err(Fault::Argument));
    }

    /// `Shade::arguments` of the patch.
    #[test]
    fn a_shade_is_gone_at_nothing() {
        let fade = |per_mille: u32, spinner: u32| {
            parse("srp_scene_fade", &[per_mille.into(), spinner.into()])
        };
        assert_eq!(fade(0, 0), Ok(Message::Shade(Shade::Gone)));
        assert_eq!(
            fade(1000, 1),
            Ok(Message::Shade(Shade::Dark {
                per_mille: 1000,
                spinner: true
            }))
        );
        assert_eq!(fade(1001, 0), Err(Fault::Argument));
        assert_eq!(fade(5, 2), Err(Fault::Argument));
    }

    #[test]
    fn only_the_corner_buttons_are_enabled_by_path() {
        assert_eq!(
            Message::element("statusPanel.btn_off", true),
            Ok(Message::Corner {
                button: CornerButton::Exit,
                over_dialogs: true
            })
        );
        assert_eq!(
            Message::element("statusPanel.playBtn", true),
            Err(Fault::Target)
        );
    }
}
