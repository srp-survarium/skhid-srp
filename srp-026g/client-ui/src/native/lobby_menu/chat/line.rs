//! A line of the chat: when it was said, by whom, and its pieces as they
//! are drawn.
use super::message::{Incoming, Said};
use crate::native::chat::{Channel, Colour, Look};
use chrono::{DateTime, TimeDelta, TimeZone, Timelike, Utc};
use std::borrow::Cow;

/// A moment of the player's clock.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Moment(DateTime<Utc>);

/// How long ago a kept line was said.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Age(TimeDelta);

impl Age {
    pub fn seconds(count: u32) -> Self {
        Self(TimeDelta::seconds(count.into()))
    }
}

impl Moment {
    pub fn now() -> Self {
        Self(Utc::now())
    }

    #[cfg(test)]
    pub fn at(hour: u32, minute: u32, second: u32) -> Self {
        let time = Utc.with_ymd_and_hms(2026, 12, 29, hour, minute, second);
        Self(time.unwrap())
    }

    pub fn before(self, age: Age) -> Self {
        Self(self.0 - age.0)
    }

    /// The time of day, as the player's own clock (`chrono::Local`) says it.
    /// A line of another day has no date.
    fn written(self, zone: &impl TimeZone) -> String {
        let time = self.0.with_timezone(zone);
        let (hour, minute, second) = (time.hour(), time.minute(), time.second());
        format!("{hour:02}:{minute:02}:{second:02} ")
    }
}

/// The name of who said a line. It can be clicked wherever a `Run` has it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Name(String);

impl Name {
    pub fn new(name: String) -> Self {
        Self(name)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What stands before a name. Two are the server's own people's.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Tag {
    Admin,
    Vg,
    Clan(String),
}

impl Tag {
    pub fn new(tag: String) -> Self {
        match tag.as_str() {
            "admin" => Self::Admin,
            "VG" => Self::Vg,
            _ => Self::Clan(tag),
        }
    }

    fn written(&self) -> String {
        let tag = match self {
            Self::Admin => "admin",
            Self::Vg => "VG",
            Self::Clan(tag) => tag,
        };
        format!("[{tag}] ")
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Sender {
    pub name: Name,
    pub tag: Option<Tag>,
}

/// In whose name a line is.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Voice {
    Nobody(Colour),
    /// The game's own notice, as "System".
    Game(Sender, Colour),
    Own(Sender),
    /// Whoever else: the clan's news too, in a name like any other.
    Other(Sender, Colour),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Style {
    /// The field's own: between the pieces, and a name of no colour.
    Field,
    Time,
    Own,
    OwnText,
    Admin,
    AdminText,
    Vg,
    VgText,
    Of(Colour),
}

impl Style {
    pub fn look(self) -> Look {
        match self {
            Self::Field => Look::default(),
            Self::Time => Look::plain(0xA2_A2_A2),
            Self::Own => Colour::Yellow.look(),
            Self::OwnText => Look::plain(0xE9_E8_A1),
            Self::Admin => Look::plain(0x70_75_CC),
            Self::AdminText => Look::plain(0x74_77_A6),
            Self::Vg => Look::plain(0xEC_78_20),
            Self::VgText => Look::plain(0xE4_73_27),
            Self::Of(colour) => colour.look(),
        }
    }
}

/// A piece of a line. Its letters are drawn as they are.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Run<'a> {
    Text(Cow<'a, str>, Style),
    /// Another player's name, which can be clicked: `Input::Address` with
    /// the left button, `Input::Menu` with the right one.
    Name(&'a Name, Style),
}

impl Run<'_> {
    /// Of a name all of it is the link, the colon and the space too.
    pub fn letters(&self) -> Cow<'_, str> {
        match self {
            Self::Text(text, _) => Cow::Borrowed(text),
            Self::Name(name, _) => Cow::Owned(called(name)),
        }
    }

    pub fn style(&self) -> Style {
        match *self {
            Self::Text(_, style) | Self::Name(_, style) => style,
        }
    }
}

fn called(name: &Name) -> String {
    format!("{}: ", name.0)
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Line {
    said: Moment,
    voice: Voice,
    text: String,
}

impl Line {
    /// Whose a line is stays as it was when it came.
    pub fn new(incoming: Incoming, own: Option<&str>, on_channel: Colour, now: Moment) -> Self {
        let colour = incoming.colour.unwrap_or(on_channel);
        let voice = match incoming.sender {
            None => Voice::Nobody(colour),
            Some(sender) if incoming.channel == Channel::System => Voice::Game(sender, colour),
            Some(sender) if own == Some(sender.name.as_str()) => Voice::Own(sender),
            Some(sender) => Voice::Other(sender, colour),
        };
        Self {
            said: match incoming.said {
                Said::Now => now,
                Said::Before(age) => now.before(age),
            },
            voice,
            text: incoming.text,
        }
    }

    /// `12:03:09  [tag] name:  text`, from left to right. The text may have
    /// more than one row: the clan's message of the day keeps its own.
    pub fn runs(&self, zone: &impl TimeZone) -> Vec<Run<'_>> {
        let gap = || Run::Text(Cow::Borrowed(" "), Style::Field);
        let (sender, styles) = match &self.voice {
            Voice::Nobody(colour) => (None, (Style::Field, Style::Of(*colour))),
            Voice::Game(sender, colour) => {
                let style = Style::Of(*colour);
                (Some(sender), (style, style))
            }
            Voice::Own(sender) => (Some(sender), (Style::Own, Style::OwnText)),
            Voice::Other(sender, colour) => {
                let styles = match (&sender.tag, colour) {
                    (Some(Tag::Admin), _) => (Style::Admin, Style::AdminText),
                    (Some(Tag::Vg), _) => (Style::Vg, Style::VgText),
                    (_, Colour::White) => (Style::Field, Style::Of(Colour::White)),
                    (_, colour) => (Style::Of(*colour), Style::Of(*colour)),
                };
                (Some(sender), styles)
            }
        };
        let (named, said) = styles;
        let mut runs = vec![
            Run::Text(Cow::Owned(self.said.written(zone)), Style::Time),
            gap(),
        ];
        if let Some(Sender { name, tag }) = sender {
            if let Some(tag) = tag {
                runs.push(Run::Text(Cow::Owned(tag.written()), named));
            }
            runs.push(match self.voice {
                Voice::Other(..) => Run::Name(name, named),
                _ => Run::Text(Cow::Owned(called(name)), named),
            });
            runs.push(gap());
        }
        runs.push(Run::Text(Cow::Borrowed(&self.text), said));
        runs
    }
}
