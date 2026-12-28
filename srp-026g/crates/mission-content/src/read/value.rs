//! What a checked value is read as.

use mission::words::{
    Alarm, Armour, Artefact, ArtefactWhen, Audience, BarePart, Bark, Base, BodyPart, Bracket, Breathing, CamSide, Caption, Cut, EffectKind, Enemies, Formation, GoPace, Gun, How,
    HumanEvent, IfNobody, LampColour, LeafModel, Never, Noise, OnDead, OnFight, OnOff, OpensFire, PlayerWord, PostKind, PropKind, Relation, RevealHow, WornThing, Rest, Role, ShownHow, ShotEase,
    Softness,
    SkillFrom, TaskVerb, TestResult, ThingKind, Way, Word,
};
use mission::{Degrees, Metres, Name, Percent, Seconds, Span, Text};

use crate::condition::Written;
use crate::forms::{BriefWord, DoorStarts, HelpWayWord, HurtBy, NerveWord, NoiseAnswerWord, OrderWayWord, Shape, TextState, WaveTiming};
use crate::kdl::{Number, Value, plain_number};
use crate::lists::{Kind, Unit};

/// A type that a value is read as.
pub(crate) trait Read: Sized {
    /// Whether every value of this kind can be read so.
    fn reads(kind: &Kind) -> bool;
    /// None for a value of another kind.
    fn read(value: &Value) -> Option<Self>;
}

impl Read for Name {
    fn reads(kind: &Kind) -> bool {
        matches!(kind, Kind::New(_) | Kind::NameOf(_))
    }

    fn read(value: &Value) -> Option<Name> {
        word(value).and_then(Name::new)
    }
}

impl Read for String {
    fn reads(kind: &Kind) -> bool {
        matches!(kind, Kind::Quoted | Kind::Game(_) | Kind::Counted)
    }

    fn read(value: &Value) -> Option<String> {
        text(value).map(str::to_owned)
    }
}

impl Read for Text {
    fn reads(kind: &Kind) -> bool {
        matches!(kind, Kind::Text { .. })
    }

    fn read(value: &Value) -> Option<Text> {
        text(value).and_then(|text| Text::read(text).ok())
    }
}

/// The word where a thing of one of several kinds is named, or a word of the language stands in its place.
#[derive(Clone)]
pub(crate) struct Mention(pub String);

impl Read for Mention {
    fn reads(kind: &Kind) -> bool {
        !kind.things().is_empty() && !matches!(kind, Kind::Names(_))
    }

    fn read(value: &Value) -> Option<Mention> {
        word(value).map(|word| Mention(word.to_owned()))
    }
}

/// Several in one text.
impl Read for Vec<Mention> {
    fn reads(kind: &Kind) -> bool {
        matches!(kind, Kind::Names(kind) if Mention::reads(kind))
    }

    fn read(value: &Value) -> Option<Vec<Mention>> {
        let words = text(value)?.split_whitespace();
        Some(words.map(|word| Mention(word.to_owned())).collect())
    }
}

impl Read for Written {
    fn reads(kind: &Kind) -> bool {
        *kind == Kind::Condition
    }

    fn read(value: &Value) -> Option<Written> {
        text(value).and_then(|text| Written::read(text).ok())
    }
}

/// Names in one text.
impl Read for Vec<Name> {
    fn reads(kind: &Kind) -> bool {
        matches!(kind, Kind::Names(kind) if Name::reads(kind))
    }

    fn read(value: &Value) -> Option<Vec<Name>> {
        let names = text(value).or_else(|| word(value))?;
        names.split_whitespace().map(Name::new).collect()
    }
}

/// Names of the game's data in one text.
impl Read for Vec<String> {
    fn reads(kind: &Kind) -> bool {
        matches!(kind, Kind::Names(kind) if matches!(**kind, Kind::Game(_)))
    }

    fn read(value: &Value) -> Option<Vec<String>> {
        let names = text(value)?.split_whitespace();
        Some(names.map(str::to_owned).collect())
    }
}

/// Several words of the language in one text.
impl Read for Vec<BarePart> {
    fn reads(kind: &Kind) -> bool {
        matches!(kind, Kind::Names(kind) if **kind == Kind::Word(BarePart::LIST))
    }

    fn read(value: &Value) -> Option<Vec<BarePart>> {
        text(value)?.split_whitespace().map(BarePart::of).collect()
    }
}

impl Read for bool {
    fn reads(kind: &Kind) -> bool {
        matches!(kind, Kind::Bool | Kind::Flag)
    }

    fn read(value: &Value) -> Option<bool> {
        match value {
            Value::Bool(bool) => Some(*bool),
            // An x in a cell.
            Value::Word(_) => Some(true),
            _ => None,
        }
    }
}

impl Read for i64 {
    fn reads(kind: &Kind) -> bool {
        matches!(kind, Kind::Number(Unit::Whole, _))
    }

    fn read(value: &Value) -> Option<i64> {
        match value {
            Value::Number(Number::Whole(whole)) => Some(*whole),
            _ => None,
        }
    }
}

impl Read for Span {
    fn reads(kind: &Kind) -> bool {
        *kind == Kind::Span
    }

    fn read(value: &Value) -> Option<Span> {
        let numbers = text(value)?.split_whitespace().map(plain_number);
        match numbers.collect::<Option<Vec<_>>>()?.as_slice() {
            [low, high] => Some(Span {
                low: low.get(),
                high: high.get(),
            }),
            _ => None,
        }
    }
}

fn text(value: &Value) -> Option<&str> {
    match value {
        Value::Text(text) => Some(text),
        _ => None,
    }
}

fn word(value: &Value) -> Option<&str> {
    match value {
        Value::Word(word) => Some(word),
        _ => None,
    }
}

macro_rules! read_numbers {
    ($($unit:ident as $type:ty = $make:expr;)*) => {
        $(impl Read for $type {
            fn reads(kind: &Kind) -> bool {
                matches!(kind, Kind::Number(Unit::$unit, _))
            }

            fn read(value: &Value) -> Option<$type> {
                match value {
                    Value::Number(number) => Some($make(number.get())),
                    _ => None,
                }
            }
        })*
    };
}

read_numbers! {
    Plain as f64 = f64::from;
    Seconds as Seconds = Seconds;
    Percent as Percent = Percent;
    Metres as Metres = Metres;
    Degrees as Degrees = Degrees;
}

macro_rules! read_words {
    ($($words:ident in $list:expr;)*) => {
        $(impl Read for $words {
            fn reads(kind: &Kind) -> bool {
                *kind == Kind::Word($list)
            }

            fn read(value: &Value) -> Option<$words> {
                word(value).and_then($words::of)
            }
        })*
    };
}

read_words! {
    BriefWord in "brief-word";
    HelpWayWord in "help-way";
    NerveWord in "nerve";
    NoiseAnswerWord in "noise-answer";
    OrderWayWord in "order-way";
    DoorStarts in "door-state";
    HurtBy in "hurt-by";
    Shape in "shape";
    TextState in "text-state";
    WaveTiming in "wave-timing";
}

macro_rules! read_words_of_a_mission {
    ($($words:ident)*) => {
        read_words! { $($words in $words::LIST;)* }
    };
}

read_words_of_a_mission! {
    Alarm Armour Artefact ArtefactWhen Audience Bark Base BodyPart Bracket Breathing CamSide Caption Cut EffectKind Enemies Formation GoPace Gun How HumanEvent IfNobody LampColour LeafModel
    Never Noise OnDead OnFight
    OnOff
    OpensFire
    PlayerWord PostKind PropKind Relation RevealHow Rest Role ShownHow SkillFrom TaskVerb TestResult ThingKind Way WornThing
    ShotEase
    Softness
}
