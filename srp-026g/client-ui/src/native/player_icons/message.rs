//! The game's calls into the markers, parsed once. The stock game makes
//! five of them (create, name, type, the enemy list, the changed rows) and
//! our patches six more. Nothing else of the old movie is ever called.
#![forbid(unsafe_code)]
use crate::Value;
use ui_model::{Fault, Reply};

/// The game's icon id: its players' places first, then the match's objects
/// (batteries, thrown grenades, traps).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct IconId(u32);

impl IconId {
    const FIRST_OBJECT: u32 = 37;
    const PLACES: u32 = 20;

    pub fn is_object(self) -> bool {
        self.0 >= Self::FIRST_OBJECT
    }

    /// Whether a mask of the players' places names this icon.
    pub fn in_places(self, mask: u32) -> bool {
        self.0 < Self::PLACES && mask & (1 << self.0) != 0
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    /// An arrow with a name and a carry mark: a player, a battery.
    Nameplate,
    /// A thrown grenade or a trap.
    Glyph,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Place {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

/// One icon's changes of a frame. The game sends only what changed.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Row {
    pub id: IconId,
    pub carrying: Option<bool>,
    pub visible: Option<bool>,
    pub place: Option<Place>,
    pub name: Option<String>,
    pub name_visible: Option<bool>,
    pub rgb: Option<u32>,
    /// 0 to 255.
    pub alpha: Option<f64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Team {
    First,
    Second,
}

/// A Research unit on the screen. Its distance is sent too, and unused:
/// a unit is one size at any distance.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Unit {
    pub point: u32,
    pub x: f64,
    pub y: f64,
    pub owner: Option<Team>,
    pub capturing: Option<Team>,
    /// 0 to 100, of the capturing team.
    pub progress: f64,
    /// Milliseconds of the running capture or neutralisation, 0 without one.
    pub left: f64,
    pub inside: bool,
    pub contested: bool,
    /// The only team inside, which during a neutralisation is not the
    /// team whose progress remains.
    pub advancing: Option<Team>,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Research {
    pub own: Option<Team>,
    /// A unit off the screen or behind the camera is `None`.
    pub units: Vec<Option<Unit>>,
    pub aiming: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Message {
    Create {
        id: IconId,
        kind: Kind,
        base_scale: f64,
    },
    Name(IconId, String),
    Type(IconId, u32),
    Enemies(Vec<IconId>),
    Rows(Vec<Row>),
    Research(Research),
    Frozen(u32),
    ShowEnemies(bool),
    ShowCarriers(bool),
    Force {
        forced: bool,
        faction_wars: bool,
    },
    Hide(bool),
}

fn number(value: &Value) -> Reply<f64> {
    match value {
        Value::Number(n) => Ok(*n),
        _ => Err(Fault::Argument),
    }
}

fn uint(value: &Value) -> Reply<u32> {
    let n = number(value)?;
    if n >= 0. && n <= f64::from(u32::MAX) && n.fract() == 0. {
        Ok(n as u32)
    } else {
        Err(Fault::Argument)
    }
}

fn flag(value: &Value) -> Reply<bool> {
    match value {
        Value::Bool(flag) => Ok(*flag),
        _ => Err(Fault::Argument),
    }
}

fn id(value: &Value) -> Reply<IconId> {
    uint(value).map(IconId)
}

fn team(value: &Value) -> Reply<Option<Team>> {
    match uint(value)? {
        0 => Ok(Some(Team::First)),
        1 => Ok(Some(Team::Second)),
        2 => Ok(None),
        _ => Err(Fault::Argument),
    }
}

impl Row {
    fn parse(value: &Value) -> Reply<Self> {
        let Value::Object(fields) = value else {
            return Err(Fault::Argument);
        };
        let field = |name| {
            fields
                .get(name)
                .filter(|value| !matches!(value, Value::Undefined | Value::Null))
        };
        let place = match (field("x"), field("y"), field("z")) {
            (None, ..) => None,
            (Some(x), Some(y), Some(z)) => Some(Place {
                x: number(x)?,
                y: number(y)?,
                scale: number(z)?,
            }),
            _ => return Err(Fault::Argument),
        };
        Ok(Self {
            id: id(field("id").ok_or(Fault::Argument)?)?,
            carrying: field("modifier_visible").map(flag).transpose()?,
            visible: field("visible").map(flag).transpose()?,
            place,
            name: match field("name") {
                None => None,
                Some(Value::String(name)) => Some(name.clone()),
                Some(_) => return Err(Fault::Argument),
            },
            name_visible: field("name_visible").map(flag).transpose()?,
            rgb: field("rgb").map(uint).transpose()?,
            alpha: field("a").map(number).transpose()?,
        })
    }
}

impl Research {
    /// The game's own team, the number of units, ten numbers a unit, then
    /// three optional tails: contested a unit, aiming, the advancing team
    /// a unit. An older sender leaves tails out: nothing is assumed of them.
    fn parse(values: &[Value]) -> Reply<Self> {
        const ROW: usize = 10;
        let [own, count, rest @ ..] = values else {
            return Err(Fault::Argument);
        };
        let count = uint(count)? as usize;
        let rows = rest.as_chunks::<ROW>().0.iter().take(count);
        let tail = |index: usize| ROW.checked_mul(count).and_then(|at| rest.get(at + index));
        let mut units = Vec::with_capacity(rows.len());
        for (i, row) in rows.enumerate() {
            units.push(if uint(&row[1])? == 0 {
                None
            } else {
                Some(Unit {
                    point: uint(&row[0])?,
                    x: number(&row[2])?,
                    y: number(&row[3])?,
                    owner: team(&row[5])?,
                    capturing: team(&row[6])?,
                    progress: number(&row[7])?,
                    left: number(&row[8])?,
                    inside: uint(&row[9])? != 0,
                    contested: tail(i).map(uint).transpose()?.is_some_and(|flag| flag != 0),
                    advancing: tail(count + 1 + i).map(team).transpose()?.flatten(),
                })
            });
        }
        Ok(Self {
            own: team(own)?,
            aiming: count > 0
                && tail(count)
                    .map(uint)
                    .transpose()?
                    .is_some_and(|flag| flag != 0),
            units,
        })
    }
}

impl Message {
    /// A call by its name under the root. A name the game never calls is
    /// no method of this screen, and a known one with other arguments is
    /// a fault of the sender.
    pub fn parse(path: &str, args: &[Value]) -> Reply<Self> {
        match path {
            "create_player_icon" => match args {
                [icon, rest @ ..] if rest.len() <= 2 => Ok(Self::Create {
                    id: id(icon)?,
                    kind: match rest.first().map(uint).transpose()? {
                        None | Some(0) => Kind::Nameplate,
                        Some(1) => Kind::Glyph,
                        Some(_) => return Err(Fault::Argument),
                    },
                    base_scale: rest.get(1).map_or(Ok(1.), number)?,
                }),
                _ => Err(Fault::Argument),
            },
            "set_player_icon_name" => match args {
                [icon, Value::String(name)] => Ok(Self::Name(id(icon)?, name.clone())),
                _ => Err(Fault::Argument),
            },
            "set_player_icon_type" => match args {
                [icon, kind] => Ok(Self::Type(id(icon)?, uint(kind)?)),
                _ => Err(Fault::Argument),
            },
            "set_enemy_icon_ids" => match args {
                [Value::List(ids)] => Ok(Self::Enemies(ids.iter().map(id).collect::<Reply<_>>()?)),
                _ => Err(Fault::Argument),
            },
            "set_player_icons_props" => match args {
                [Value::List(rows)] => Ok(Self::Rows(
                    rows.iter().map(Row::parse).collect::<Reply<_>>()?,
                )),
                _ => Err(Fault::Argument),
            },
            "research_markers" => Ok(Self::Research(Research::parse(args)?)),
            "freeze_tag_markers" => match args {
                [mask] => Ok(Self::Frozen(uint(mask)?)),
                _ => Err(Fault::Argument),
            },
            "srp_show_enemies" => match args {
                [shown] => Ok(Self::ShowEnemies(flag(shown)?)),
                _ => Err(Fault::Argument),
            },
            "srp_show_carriers" => match args {
                [shown] => Ok(Self::ShowCarriers(flag(shown)?)),
                _ => Err(Fault::Argument),
            },
            "force_interface_hidden" => match args {
                [forced, rest @ ..] if rest.len() <= 1 => Ok(Self::Force {
                    forced: flag(forced)?,
                    faction_wars: rest.first().map_or(Ok(false), flag)?,
                }),
                _ => Err(Fault::Argument),
            },
            "hide_interface" => match args {
                [hidden] => Ok(Self::Hide(flag(hidden)?)),
                _ => Err(Fault::Argument),
            },
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(values: &[f64]) -> Vec<Value> {
        values.iter().map(|&n| Value::Number(n)).collect()
    }

    #[test]
    fn a_research_report_keeps_its_optional_tails_apart() {
        let unit = [1., 1., 300., 200., 40., 2., 0., 50., 900., 1.];
        let off_screen = [0., 0., 0., 0., 0., 0., 1., 0., 0., 0.];
        let mut values = vec![1., 2.];
        values.extend(unit);
        values.extend(off_screen);
        let short = Research::parse(&numbers(&values)).unwrap();
        assert_eq!(short.own, Some(Team::Second));
        assert!(!short.aiming);
        let first = short.units[0].unwrap();
        assert_eq!(
            (first.point, first.owner, first.capturing),
            (1, None, Some(Team::First))
        );
        assert!(first.inside && !first.contested && first.advancing.is_none());
        assert_eq!(short.units[1], None);

        values.extend([1., 0., 1., 0., 2.]);
        let full = Research::parse(&numbers(&values)).unwrap();
        assert!(full.aiming);
        let first = full.units[0].unwrap();
        assert!(first.contested);
        assert_eq!(first.advancing, Some(Team::First));
        // A cut row is not a unit, and the cleared report has none.
        assert_eq!(Research::parse(&numbers(&values[..11])).unwrap().units, []);
        assert_eq!(Research::parse(&numbers(&[0., 0.])).unwrap().units, []);
    }

    #[test]
    fn only_the_games_calls_are_taken_and_only_with_their_types() {
        let parse = |path, args: &[Value]| Message::parse(path, args);
        assert_eq!(
            parse("create_player_icon", &numbers(&[40., 1., 0.5])),
            Ok(Message::Create {
                id: IconId(40),
                kind: Kind::Glyph,
                base_scale: 0.5
            })
        );
        assert_eq!(
            parse("force_interface_hidden", &[true.into()]),
            Ok(Message::Force {
                forced: true,
                faction_wars: false
            })
        );
        assert_eq!(
            parse("srp_show_enemies", &numbers(&[1.])),
            Err(Fault::Argument)
        );
        assert_eq!(
            parse("create_player_icon", &numbers(&[-1.])),
            Err(Fault::Argument)
        );
        assert_eq!(
            parse("create_player_icon", &numbers(&[1., 2.])),
            Err(Fault::Argument)
        );
        assert_eq!(
            parse("set_player_color", &numbers(&[1., 255., 0., 0.])),
            Err(Fault::UnknownMethod)
        );
        let row = Value::Object(
            [
                ("id".to_owned(), 3u32.into()),
                ("x".to_owned(), 1.5.into()),
                ("visible".to_owned(), Value::Undefined),
            ]
            .into(),
        );
        assert_eq!(
            parse("set_player_icons_props", &[Value::List(vec![row])]),
            Err(Fault::Argument)
        );
        assert!(IconId(19).in_places(1 << 19) && !IconId(20).in_places(u32::MAX));
        assert!(IconId(37).is_object() && !IconId(36).is_object());
    }
}
