//! The game's calls into the menu, parsed once: eleven of the 0.26g
//! executable and eight of our patches. The old movie had one more
//! function, for promotion codes, that nothing calls.
#![forbid(unsafe_code)]
use super::{
    keys::{self, Action},
    ours::{self, Answer},
    scale::{Closed, closed},
    stock::{self, Described, List, Tab},
    texts::{Captions, HudTexts, WeaponTexts},
};
use crate::Value;
use std::collections::BTreeMap;
use ui_model::{Fault, Reply};

closed! {
    /// A button of the Esc menu. "Leave match" is there only over a match.
    Button { Back, Settings, LeaveMatch, ExitToSystem }
}

/// The calls, by the part of the menu they are for.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Message {
    /// The first of all calls, once when the movie loads.
    Captions(Captions),
    /// The Esc menu's buttons, each time the menu is shown.
    Buttons(Vec<(Button, String)>),
    Settings(Told),
    Keys(KeysTold),
}

/// What the game tells the settings.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Told {
    /// The window opened by the lobby's settings button, or closed as the
    /// whole menu closes.
    Show(bool),
    /// A page's rows, once when the movie loads and before their values.
    Rows(Tab, Vec<Described>),
    /// What is saved: a page's values at load and after each
    /// `accept_changes`, one row's after `cancel_changes`.
    Saved(Vec<stock::Value>),
    /// The game moved a row that waits for Apply. It takes the new value
    /// only when the row's setter is called with it.
    Moved(stock::Value),
    /// The resolutions of the monitor just picked.
    Resolutions(Vec<String>),
    Answer(Answer),
    HudTexts(Box<HudTexts>),
    WeaponTexts(WeaponTexts),
    /// The microphone test's button, as it reads now.
    MicrophoneTest(String),
}

/// What the game tells of the keys.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum KeysTold {
    /// The actions, once when the movie loads.
    Listed(Vec<keys::Listed>),
    /// An action's key by its text, "" for none.
    Key {
        action: Action,
        text: String,
        saved: bool,
    },
    /// A key, a mouse button or the wheel ended the wait for one.
    WaitOver,
    /// The key has other actions: "already used".
    Conflict(String),
    Table(Box<keys::Table>),
}

pub(super) fn uint(value: &Value) -> Reply<u32> {
    match value {
        Value::Number(n) if *n >= 0. && *n <= f64::from(u32::MAX) && n.fract() == 0. => {
            Ok(*n as u32)
        }
        _ => Err(Fault::Argument),
    }
}

fn text(value: &Value) -> Reply<&str> {
    match value {
        Value::String(text) => Ok(text),
        _ => Err(Fault::Argument),
    }
}

fn list(value: &Value) -> Reply<&[Value]> {
    match value {
        Value::List(items) => Ok(items),
        _ => Err(Fault::Argument),
    }
}

pub(super) fn texts(value: &Value) -> Reply<Vec<String>> {
    list(value)?
        .iter()
        .map(|item| text(item).map(str::to_owned))
        .collect()
}

fn object(value: &Value) -> Reply<&BTreeMap<String, Value>> {
    match value {
        Value::Object(fields) => Ok(fields),
        _ => Err(Fault::Argument),
    }
}

/// Two texts of a row.
fn pair(row: &Value, [first, second]: [&str; 2]) -> Reply<(String, String)> {
    let fields = object(row)?;
    let field = |name| text(fields.get(name).ok_or(Fault::Argument)?).map(str::to_owned);
    Ok((field(first)?, field(second)?))
}

fn tab(value: &Value) -> Reply<Tab> {
    Tab::numbered(uint(value)?)
}

fn row(tab: Tab, id: &Value) -> Reply<stock::Row> {
    tab.rows()
        .get(uint(id)? as usize)
        .copied()
        .ok_or(Fault::Argument)
}

fn button(row: &Value) -> Reply<(Button, String)> {
    let (action, label) = pair(row, ["action", "label"])?;
    let button = match action.as_str() {
        "back" => Button::Back,
        "settings" => Button::Settings,
        "leave_match" => Button::LeaveMatch,
        "exit_to_os" => Button::ExitToSystem,
        _ => return Err(Fault::Argument),
    };
    Ok((button, label))
}

impl Told {
    fn rows(page: &Value, rows: &Value) -> Reply<Self> {
        let (tab, rows) = (tab(page)?, list(rows)?);
        // A row is known by its place alone, so a list of another length
        // would name the wrong ones.
        if rows.len() != tab.rows().len() {
            return Err(Fault::Argument);
        }
        let described = tab
            .rows()
            .iter()
            .zip(rows)
            .map(|(&row, raw)| Described::parse(row, raw))
            .collect::<Reply<_>>()?;
        Ok(Self::Rows(tab, described))
    }

    fn values(page: &Value, values: &Value) -> Reply<Self> {
        let tab = tab(page)?;
        let value = |raw| {
            let fields = object(raw)?;
            let id = fields.get("id").ok_or(Fault::Argument)?;
            let value = fields.get("value").ok_or(Fault::Argument)?;
            stock::Value::parse(row(tab, id)?, value)
        };
        Ok(Self::Saved(
            list(values)?.iter().map(value).collect::<Reply<_>>()?,
        ))
    }
}

impl Message {
    /// A call by its name under the root. A name the game never calls is
    /// no method of this screen, and a known one with other arguments is
    /// a fault of the sender.
    pub fn parse(path: &str, args: &[Value]) -> Reply<Self> {
        // Our patches send texts only.
        let ours = || args.iter().map(text).collect::<Reply<Vec<&str>>>();
        let answer = |answer| Self::Settings(Told::Answer(answer));
        Ok(match (path, args) {
            ("set_labels", [rows]) => Self::Captions(Captions::new(
                list(rows)?
                    .iter()
                    .map(|row| pair(row, ["name", "label"]))
                    .collect::<Reply<Vec<_>>>()?,
            )),
            ("set_options", [rows]) => {
                Self::Buttons(list(rows)?.iter().map(button).collect::<Reply<_>>()?)
            }
            ("show_settings", [Value::Bool(shown)]) => Self::Settings(Told::Show(*shown)),
            ("set_settings", [page, rows]) => Self::Settings(Told::rows(page, rows)?),
            // The third says these are the saved values, and is always true.
            ("set_values", [page, values, Value::Bool(true)]) => {
                Self::Settings(Told::values(page, values)?)
            }
            ("set_value", [page, id, value, saved]) => {
                let value = stock::Value::parse(row(tab(page)?, id)?, value)?;
                // A number here, where the calls above and below have a Bool.
                Self::Settings(match uint(saved)? {
                    0 => Told::Moved(value),
                    1 => Told::Saved(vec![value]),
                    _ => return Err(Fault::Argument),
                })
            }
            ("set_data_provider", [page, id, choices]) => {
                if row(tab(page)?, id)? != stock::Row::List(List::Resolution) {
                    return Err(Fault::Argument);
                }
                Self::Settings(Told::Resolutions(texts(choices)?))
            }
            ("set_keybindings", [rows]) => Self::Keys(KeysTold::Listed(
                list(rows)?
                    .iter()
                    .map(keys::Listed::parse)
                    .collect::<Reply<_>>()?,
            )),
            ("set_keybind", [action, key, Value::Bool(saved)]) => Self::Keys(KeysTold::Key {
                action: Action(uint(action)?),
                text: text(key)?.to_owned(),
                saved: *saved,
            }),
            ("end_keybind", []) => Self::Keys(KeysTold::WaitOver),
            ("show_reassign_message", [question]) => {
                Self::Keys(KeysTold::Conflict(text(question)?.to_owned()))
            }
            ("srp_keys", [table]) => {
                Self::Keys(KeysTold::Table(Box::new(keys::Table::parse(text(table)?)?)))
            }
            ("srp_hud_texts", _) => {
                Self::Settings(Told::HudTexts(Box::new(HudTexts::parse(&ours()?)?)))
            }
            ("srp_weapon_view_texts", _) => {
                Self::Settings(Told::WeaponTexts(WeaponTexts::parse(&ours()?)?))
            }
            ("srp_check_option", _) => answer(Answer::check(&ours()?)?),
            ("srp_slider_option", _) => answer(Answer::slider(&ours()?)?),
            ("srp_language", _) => answer(Answer::Language(ours::Languages::parse(&ours()?)?)),
            ("srp_microphone", _) => {
                answer(Answer::Microphone(ours::Microphones::parse(&ours()?)?))
            }
            ("srp_mic_test", [reads]) => {
                Self::Settings(Told::MicrophoneTest(text(reads)?.to_owned()))
            }
            (
                "set_labels"
                | "set_options"
                | "show_settings"
                | "set_settings"
                | "set_values"
                | "set_value"
                | "set_data_provider"
                | "set_keybindings"
                | "set_keybind"
                | "end_keybind"
                | "show_reassign_message"
                | "srp_keys"
                | "srp_mic_test",
                _,
            ) => return Err(Fault::Argument),
            _ => return Err(Fault::UnknownMethod),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        scale::{Place, Scale, Steps},
        stock::{About, Check, Choices, Setter, Slider},
        texts::hud_texts,
    };
    use super::*;
    use stock::Row;

    fn object(fields: &[(&str, Value)]) -> Value {
        Value::Object(
            fields
                .iter()
                .map(|(name, value)| ((*name).to_owned(), value.clone()))
                .collect(),
        )
    }

    fn strings(values: &[&str]) -> Vec<Value> {
        values.iter().map(|&text| text.into()).collect()
    }

    fn refused(path: &str, args: &[Value]) {
        let answer = Message::parse(path, args);
        assert_eq!(answer, Err(Fault::Argument), "{path} {args:?}");
    }

    /// The Controls page as the game sends it.
    fn controls() -> Vec<Value> {
        let range = object(&[
            ("minimum", f64::from(0.01_f32).into()),
            ("maximum", 10u32.into()),
            ("snapInterval", f64::from(0.05_f32).into()),
        ]);
        vec![
            object(&[("label", "Invert mouse".into()), ("setter", 16u32.into())]),
            object(&[
                ("label", "Mouse sensitivity".into()),
                ("setter", 17u32.into()),
                ("dataProvider", range),
            ]),
        ]
    }

    #[test]
    fn a_page_is_described_whole_and_by_the_kind_of_each_row() {
        let parse = |rows| Message::parse("set_settings", &[1u32.into(), Value::List(rows)]);
        let scale = Scale::new(Steps(1), Steps(1000), 100, 5, 1).unwrap();
        assert_eq!(
            parse(controls()),
            Ok(Message::Settings(Told::Rows(
                Tab::Controls,
                vec![
                    Described::Check(
                        Check::InvertMouse,
                        About {
                            caption: "Invert mouse".into(),
                            setter: Setter::Function(16),
                            kind: stock::Tick,
                        }
                    ),
                    Described::Slider(
                        Slider::Sensitivity,
                        About {
                            caption: "Mouse sensitivity".into(),
                            setter: Setter::Function(17),
                            kind: scale,
                        }
                    ),
                ]
            )))
        );
        let refuse = |rows| assert_eq!(parse(rows), Err(Fault::Argument));
        refuse(controls()[..1].to_vec());
        refuse([controls(), controls()].concat());
        let mut swapped = controls();
        swapped.reverse();
        refuse(swapped);
        let with = |name: &str, value: Option<Value>| {
            let mut rows = controls();
            let Value::Object(fields) = &mut rows[1] else {
                unreachable!()
            };
            match value {
                Some(value) => fields.insert(name.to_owned(), value),
                None => fields.remove(name),
            };
            rows
        };
        refuse(with("label", None));
        refuse(with("setter", None));
        refuse(with("setter", Some(false.into())));
        refuse(with("setter", Some(1.5.into())));
        refuse(with("dataProvider", None));
        refuse(with("dataProvider", Some(Value::List(vec![]))));
        refuse(with(
            "dataProvider",
            Some(object(&[
                ("minimum", 2u32.into()),
                ("maximum", 1u32.into()),
                ("snapInterval", 1u32.into()),
            ])),
        ));
        assert!(parse(with("setter", Some(true.into()))).is_ok());
        refused("set_settings", &[4u32.into(), Value::List(controls())]);
        refused("set_settings", &[Value::List(controls())]);
    }

    #[test]
    fn a_list_row_takes_texts_even_none() {
        let row = Row::List(List::CrosshairType);
        let raw = |choices| {
            object(&[
                ("label", "Crosshair".into()),
                ("setter", 6u32.into()),
                ("dataProvider", choices),
            ])
        };
        let Ok(Described::List(_, about)) = Described::parse(row, &raw(Value::List(vec![]))) else {
            panic!()
        };
        assert_eq!(about.kind, Choices(vec![]));
        let wrong = raw(Value::List(vec![1u32.into()]));
        assert_eq!(Described::parse(row, &wrong), Err(Fault::Argument));
    }

    #[test]
    fn a_saved_value_and_one_the_game_moved_are_told_apart_by_a_number() {
        let parse = |args: &[Value]| Message::parse("set_value", args);
        let numbers = |n: [u32; 4]| n.map(Value::from);
        // The sender at 0x2614B4: a quality row left its preset.
        assert_eq!(
            parse(&numbers([2, 8, 5, 0])),
            Ok(Message::Settings(Told::Moved(stock::Value::List(
                List::Preset,
                Place(5)
            ))))
        );
        assert_eq!(
            parse(&[0u32.into(), 10u32.into(), true.into(), 1u32.into()]),
            Ok(Message::Settings(Told::Saved(vec![stock::Value::Check(
                Check::QuestProgress,
                true
            )])))
        );
        for wrong in [
            &numbers([2, 8, 5, 2])[..],
            &numbers([2, 20, 5, 0]),
            &numbers([4, 0, 0, 0]),
            &numbers([2, 8, 5, 0])[..3],
            // A check box's value is a Bool, and `saved` is not.
            &numbers([0, 10, 1, 1]),
            &[2u32.into(), 8u32.into(), 5u32.into(), false.into()],
        ] {
            refused("set_value", wrong);
        }
    }

    #[test]
    fn saved_values_name_their_rows() {
        let row = |id: u32, value: Value| object(&[("id", id.into()), ("value", value)]);
        let values = |rows| [3u32.into(), Value::List(rows), true.into()];
        assert_eq!(
            Message::parse(
                "set_values",
                &values(vec![row(0, 80u32.into()), row(4, false.into())])
            ),
            Ok(Message::Settings(Told::Saved(vec![
                stock::Value::Slider(Slider::TotalVolume, Steps(8000)),
                stock::Value::Check(Check::Microphone, false),
            ])))
        );
        refused("set_values", &values(vec![row(7, 0u32.into())]));
        refused("set_values", &values(vec![row(0, "80".into())]));
        refused("set_values", &values(vec![object(&[("id", 0u32.into())])]));
        let mut unsaved = values(vec![]);
        unsaved[2] = false.into();
        refused("set_values", &unsaved);
        refused("set_values", &unsaved[..2]);
    }

    #[test]
    fn only_the_resolutions_are_ever_replaced() {
        let list = Value::List(strings(&["1920x1080", "1280x720"]));
        let call = |id: u32| [2u32.into(), id.into(), list.clone()];
        assert_eq!(
            Message::parse("set_data_provider", &call(1)),
            Ok(Message::Settings(Told::Resolutions(vec![
                "1920x1080".into(),
                "1280x720".into()
            ])))
        );
        refused("set_data_provider", &call(0));
        refused("set_data_provider", &[2u32.into(), 1u32.into(), "x".into()]);
    }

    #[test]
    fn the_menu_has_four_kinds_of_button() {
        let row = |action: &str| object(&[("action", action.into()), ("label", "Text".into())]);
        let parse = |rows| Message::parse("set_options", &[Value::List(rows)]);
        let actions = ["back", "settings", "leave_match", "exit_to_os"];
        assert_eq!(
            parse(actions.map(row).to_vec()),
            Ok(Message::Buttons(
                Button::ALL.iter().map(|&b| (b, "Text".into())).collect()
            ))
        );
        assert_eq!(parse(vec![row("logoff")]), Err(Fault::Argument));
        assert_eq!(
            parse(vec![object(&[("action", "back".into())])]),
            Err(Fault::Argument)
        );
        // The old movie's second argument, which the game never gives.
        refused("set_options", &[Value::List(vec![]), true.into()]);
    }

    #[test]
    fn the_keys_come_as_rows_and_one_by_one() {
        let row = |group: u32, kind: u32| {
            object(&[
                ("action_id", 8u32.into()),
                ("group_id", group.into()),
                ("type", kind.into()),
                ("label", "Sprint ".into()),
            ])
        };
        let parse = |row| Message::parse("set_keybindings", &[Value::List(vec![row])]);
        assert_eq!(
            parse(row(2, 1)),
            Ok(Message::Keys(KeysTold::Listed(vec![keys::Listed {
                action: Action(8),
                group: keys::Group::Match,
                bindable: true,
                caption: "Sprint".into()
            }])))
        );
        assert_eq!(parse(row(3, 1)), Err(Fault::Argument));
        assert_eq!(parse(row(0, 2)), Err(Fault::Argument));
        assert_eq!(parse("Sprint".into()), Err(Fault::Argument));
        assert_eq!(
            Message::parse("set_keybind", &[4u32.into(), "Space".into(), false.into()]),
            Ok(Message::Keys(KeysTold::Key {
                action: Action(4),
                text: "Space".into(),
                saved: false
            }))
        );
        refused("set_keybind", &[4u32.into(), "Space".into(), 0u32.into()]);
        refused("set_keybind", &[4u32.into(), Value::Null, true.into()]);
        refused("srp_keys", &["K\tkSPACE\t57".into()]);
    }

    #[test]
    fn only_the_games_calls_are_taken_and_only_with_their_types() {
        for (path, args) in [
            ("show_settings", vec![true.into()]),
            ("end_keybind", vec![]),
            ("show_reassign_message", vec!["Used by Jump".into()]),
            ("srp_mic_test", vec!["Recording 7".into()]),
            (
                "srp_check_option",
                strings(&["srp_map_names", "Names", "1"]),
            ),
            (
                "srp_slider_option",
                strings(&["srp_hold_time", "Hold", "40", "20", "100", "40"]),
            ),
            (
                "srp_language",
                strings(&[
                    "Language", "Note", "english", "english", "english", "English",
                ]),
            ),
            ("srp_microphone", strings(&["Microphone", "Default", ""])),
            (
                "srp_hud_texts",
                hud_texts().into_iter().map(Value::from).collect(),
            ),
            (
                "set_labels",
                vec![Value::List(vec![object(&[
                    ("name", "button_ok".into()),
                    ("label", "OK".into()),
                ])])],
            ),
        ] {
            assert!(Message::parse(path, &args).is_ok(), "{path}");
            // One argument too many, and one of another type.
            refused(path, &[&args[..], &[Value::Null]].concat());
            if let Some((_, rest)) = args.split_last() {
                refused(path, &[rest, &[7u32.into()]].concat());
            }
        }
        for unknown in [
            "handle_promo_key_validation",
            "set_viewport",
            "settings_window.selectIndex",
            "srp_bind_key",
            "",
        ] {
            assert_eq!(
                Message::parse(unknown, &[]),
                Err(Fault::UnknownMethod),
                "{unknown:?}"
            );
        }
    }
}
