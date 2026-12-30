//! The first row's place identifies the *requested* room. The room named in
//! the row can instead be an alternative to the one Quick play would find.
#![forbid(unsafe_code)]
use super::{Intent, Join, Key, OFFER, Seat};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Preset(u8);

impl Preset {
    pub fn number(self) -> u8 {
        self.0
    }

    pub(super) fn offset(self) -> u32 {
        u32::from(self.0 - 1) * 100_000
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Recommendation {
    Higher(Preset),
    Fits(Preset),
    Unfit(Preset),
    Manual,
}

impl Recommendation {
    pub fn preset(self) -> Option<Preset> {
        match self {
            Self::Higher(p) | Self::Fits(p) | Self::Unfit(p) => Some(p),
            Self::Manual => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alternative {
    Enter,
    Queue,
    Other { key: Key, players: u8, seat: Seat },
}

impl Alternative {
    pub fn target(self) -> Option<Key> {
        match self {
            Self::Other { key, .. } => Some(key),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Suggestion {
    pub recommendation: Recommendation,
    pub alternative: Alternative,
    pub level: u8,
    pub gear: u8,
    pub max: u8,
}

impl Suggestion {
    pub(super) fn for_intent(mut self, intent: Intent) -> Self {
        if matches!(
            intent,
            Intent::Listed(Join {
                seat: Seat::Queue,
                ..
            })
        ) && matches!(self.recommendation, Recommendation::Higher(_))
        {
            self.alternative = Alternative::Queue;
        }
        self
    }

    pub fn can_continue(self) -> bool {
        self.alternative != Alternative::Enter
            || matches!(self.recommendation, Recommendation::Higher(_))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Offer {
    pub(super) asked: Option<Key>,
    pub(super) suggestion: Option<Suggestion>,
}

impl Offer {
    pub fn parse(place: u32, row: &str) -> Option<Self> {
        let asked = match place.checked_sub(OFFER)? {
            0 => None,
            number => Some(Key::new(number)?),
        };
        let mut fields = row.strip_prefix("S1;O;")?.split(';');
        let room = fields.next()?.parse::<u32>().ok()?;
        if room > 99_999 || asked.is_some_and(|key| room != key.get()) {
            return None;
        }
        let kind = fields.next()?;
        let preset = fields.next()?.parse::<u8>().ok()?;
        let level = fields.next()?.parse().ok()?;
        let gear = fields.next()?.parse().ok()?;
        let max = fields.next()?.parse().ok()?;
        let alternative = match (asked, fields.next()?) {
            (_, "0") => Alternative::Enter,
            (None, "1") => Alternative::Queue,
            (None, about @ ("2" | "3")) => Alternative::Other {
                key: Key::new(room)?,
                players: fields.next()?.parse().ok()?,
                seat: if about == "2" {
                    Seat::Join
                } else {
                    Seat::Queue
                },
            },
            _ => return None,
        };
        if fields.next().is_some() {
            return None;
        }
        let recommendation = match (kind, preset) {
            ("0", 0) => {
                return Some(Self {
                    asked,
                    suggestion: None,
                });
            }
            ("1", 1..=5) => Recommendation::Higher(Preset(preset)),
            ("2", 1..=5) => Recommendation::Fits(Preset(preset)),
            ("3", 1..=5) => Recommendation::Unfit(Preset(preset)),
            ("4", 0) if alternative.target().is_some() => Recommendation::Manual,
            _ => return None,
        };
        Some(Self {
            asked,
            suggestion: Some(Suggestion {
                recommendation,
                alternative,
                level,
                gear,
                max,
            }),
        })
    }
}
