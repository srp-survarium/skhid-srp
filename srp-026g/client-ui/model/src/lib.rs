//! Interface between the compiled controls and the view that owns them.
//!
//! A control can invoke another control, adjust a child or send an action.
//! Only the view resolves handles. An event runs to completion on that view,
//! including any synchronous replies. No handler can retain a borrow through
//! another handler or keep a reference to the game.
#![forbid(unsafe_code)]

mod controller;
pub use controller::Controller;

pub mod choice;
pub mod kit;
pub mod languages;
pub mod performance;
pub mod range;
pub mod rooms;
pub mod settings;
pub mod slots;
pub mod video;

/// Per-lobby controllers own the state that outlives a particular
/// button, dialog or timeline frame. No game memory is stored here.
#[derive(Default)]
pub struct Lobby {
    pub range: range::Launch,
}

/// Indices in a single view. Only live nodes referenced by that view
/// survive between events. Strings have their own table and lifetime.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct Id(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct Text(pub u32);

/// The types shared by named controls, dynamic game rows and event arguments.
/// An absent member and an explicitly cleared member have distinct meanings.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Value {
    #[default]
    Undefined,
    Null,
    Flag(bool),
    Number(f64),
    Text(Text),
    Object(Id),
}

impl Value {
    pub fn missing(self) -> bool {
        matches!(self, Self::Undefined | Self::Null)
    }

    pub fn id(self) -> Option<Id> {
        if let Self::Object(id) = self {
            Some(id)
        } else {
            None
        }
    }

    pub fn arg(args: &[Self], index: usize) -> Self {
        args.get(index).copied().unwrap_or_default()
    }
}

/// A failure never contains user text. A control may recover from a
/// missing optional resource. A view limit always ends the operation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fault {
    Target,
    UnknownClass,
    UnknownMethod,
    ReadOnly,
    Argument,
    Range,
    Rejected,
    Limit,
    Artwork,
}

impl Fault {
    pub fn fatal(self) -> bool {
        matches!(self, Self::Limit | Self::Artwork)
    }
}

pub type Reply<T = Value> = Result<T, Fault>;
pub type Handler = fn(&dyn Ui, Value, &[Value]) -> Reply;
pub type Name = &'static str;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Any,
    Reference,
    Boolean,
    Int,
    Uint,
    Number,
    String,
}

impl Kind {
    pub const fn initial(self) -> Value {
        match self {
            Self::Any => Value::Undefined,
            Self::Reference | Self::String => Value::Null,
            Self::Boolean => Value::Flag(false),
            Self::Int | Self::Uint => Value::Number(0.0),
            Self::Number => Value::Number(f64::NAN),
        }
    }
}

/// Native method tables. A getter and a setter may be inherited separately.
pub enum Member {
    Field(Name, Kind),
    Method(Name, Handler),
    Read(Name, Handler),
    Write(Name, Handler),
}

/// The shared panel definition. Class storage is per view. A panel
/// constructor runs once per node, including each new timeline placement.
pub struct Panel {
    pub name: Name,
    pub base: Name,
    pub interfaces: &'static [Name],
    pub shared: &'static [Member],
    pub instance: &'static [Member],
    pub start: Option<Handler>,
    pub create: Option<Handler>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    ParseInt,
    ParseFloat,
    IsNan,
    IsFinite,
    DecodeUri,
    EncodeUri,
    Escape,
    Unescape,
    Definition,
    ClassName,
    Time,
    Timeout,
    Interval,
    CancelTimeout,
    CancelInterval,
}

/// How a control consumes translated text. The view drops the
/// registration as soon as the receiver is no longer reachable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caption {
    Text,
    Button,
    Callback,
}

/// The view's operations for a compiled panel. Names used for linkage
/// are fixed at build time. An index can be a string, integer, or an
/// object identity for dictionaries. A property call observes inherited
/// overrides, while a base call starts at the declared parent.
pub trait Ui {
    /// A controller is shared only by handlers on this display object.
    fn controller(&self, owner: Value) -> Reply<std::rc::Rc<Controller>>;
    fn install_translations(&self, dictionary: Value) -> Reply;
    fn watch_caption(&self, destination: Value, key: Value, kind: Caption) -> Reply;
    fn translated(&self, key: Value) -> Value;
    fn word(&self, key: &str) -> Value {
        self.translated(self.text(key))
    }
    /// The first field is the translation key. The remaining fields
    /// replace its numbered placeholders, in any display order.
    fn formatted(&self, fields: &[Value]) -> Reply;
    fn lobby(&self) -> Reply<&Lobby>;
    /// Elapsed time in this view. This clock only moves on game ticks.
    fn elapsed(&self) -> std::time::Duration;
    /// Read a string for a native parser without borrowing the arena.
    fn label(&self, value: Value) -> std::rc::Rc<str>;
    fn text(&self, value: &str) -> Value;
    fn string(&self, value: Value) -> Value;
    fn number(&self, value: Value) -> f64;
    fn truth(&self, value: Value) -> bool;
    fn coerce(&self, value: Value, kind: Kind) -> Value;
    fn plus(&self, left: Value, right: Value) -> Value;
    fn equals(&self, left: Value, right: Value) -> bool;
    fn compare(&self, left: Value, right: Value, op: Comparison) -> bool;
    fn class(&self, name: Name) -> Reply;
    fn is(&self, value: Value, class: Value) -> bool;
    fn type_of(&self, value: Value) -> Value;
    fn list(&self, items: &[Value]) -> Value;
    /// Snapshot an array or vector before invoking handlers that can
    /// replace or resize it. Records and missing values are rejected.
    fn elements(&self, list: Value) -> Reply<Vec<Value>>;
    fn record(&self, fields: &[(Name, Value)]) -> Value;
    /// A named still image. Its data comes from the source pictures and
    /// stays compressed until the view needs it.
    fn picture(&self, class: Value) -> Reply;
    fn pattern(&self, expression: Name, flags: Name) -> Reply;
    fn keys(&self, target: Value) -> Reply<Vec<Value>>;
    fn has(&self, key: Value, target: Value) -> bool;
    fn remove(&self, target: Value, key: Value) -> Reply;
    #[cfg_attr(debug_assertions, track_caller)]
    fn get(&self, target: Value, name: Name) -> Reply;
    #[cfg_attr(debug_assertions, track_caller)]
    fn set(&self, target: Value, name: Name, value: Value) -> Reply;
    #[cfg_attr(debug_assertions, track_caller)]
    fn at(&self, target: Value, index: Value) -> Reply;
    #[cfg_attr(debug_assertions, track_caller)]
    fn put(&self, target: Value, index: Value, value: Value) -> Reply;
    fn base_get(&self, target: Value, parent: Name, name: Name) -> Reply;
    fn base_set(&self, target: Value, parent: Name, name: Name, value: Value) -> Reply;
    fn bind(&self, scope: Value, callback: Handler) -> Value;
    #[cfg_attr(debug_assertions, track_caller)]
    fn call(&self, callback: Value, args: &[Value]) -> Reply;
    #[cfg_attr(debug_assertions, track_caller)]
    fn send(&self, target: Value, name: Name, args: &[Value]) -> Reply;
    fn base_send(&self, target: Value, parent: Name, name: Name, args: &[Value]) -> Reply;
    #[cfg_attr(debug_assertions, track_caller)]
    fn construct(&self, class: Value, args: &[Value]) -> Reply;
    fn base_init(&self, target: Value, parent: Name, args: &[Value]) -> Reply;
    fn builtin(&self, op: Builtin, args: &[Value]) -> Reply;
    fn iteration(&self) -> Reply<()>;

    #[cfg_attr(debug_assertions, track_caller)]
    fn path(&self, mut target: Value, keys: &[Name]) -> Reply {
        for &key in keys {
            target = self.get(target, key)?;
        }
        Ok(target)
    }

    fn add(&self, terms: &[Value]) -> Value {
        terms
            .iter()
            .copied()
            .reduce(|left, right| self.plus(left, right))
            .unwrap_or_default()
    }

    fn cast(&self, value: Value, class: Value) -> Value {
        if self.is(value, class) {
            value
        } else {
            Value::Null
        }
    }

    fn int(&self, value: Value) -> i32 {
        to_int(self.number(value))
    }
}

/// A UI int truncates and wraps at 32 bits. Rust's float-to-int cast
/// alone would clamp negative indices and large colours.
pub fn to_int(number: f64) -> i32 {
    (number % 4_294_967_296.0) as i64 as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_conversions_keep_low_bits() {
        for (number, expected) in [
            (-0.9, 0),
            (1.9, 1),
            (-1.9, -1),
            (4_294_967_295., -1),
            (-4_294_967_297., -1),
            (f64::INFINITY, 0),
            (f64::NAN, 0),
        ] {
            assert_eq!(to_int(number), expected);
        }
    }
}
