//! How a line looks: what stands before its message, which says when, by whom and how bad.

use alloc::vec::Vec;

use super::Verbosity;

/// A piece of what a line begins with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Text(Vec<u8>),
    /// The name of the thread that says it.
    Thread,
    Channel,
    /// To the millisecond.
    Time,
    /// To the second.
    TimeBrief,
    Verbosity,
}

/// What stands before every line's message; nothing before the game has said what.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Format(Vec<Piece>);

/// What a line says of itself.
#[derive(Clone, Copy)]
pub struct Heading<'a> {
    pub thread: Option<&'a [u8]>,
    pub channel: &'a [u8],
    pub verbosity: Verbosity,
}

/// A time of day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub millisecond: u16,
}

/// Where in its message a line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Its first, or its only one.
    First,
    Between,
    Last,
}

/// The room for what stands before a line's message.
pub const BEFORE: usize = 0x400;

/// What stands before a message, as it is put together; cut when there is no room left.
pub struct Before {
    bytes: [u8; BEFORE],
    len: usize,
}

impl Before {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }

    fn push(&mut self, text: &[u8]) {
        let len = text.len().min(BEFORE - self.len);
        self.bytes[self.len..][..len].copy_from_slice(&text[..len]);
        self.len += len;
    }

    /// `value` in at least `digits` digits.
    fn number(&mut self, value: u16, digits: usize) {
        let mut text = [b'0'; 5];
        let (mut at, mut left) = (text.len(), value);
        while left > 0 {
            at -= 1;
            text[at] = b'0' + (left % 10) as u8;
            left /= 10;
        }
        self.push(&text[at.min(text.len() - digits)..]);
    }

    fn time(&mut self, now: Clock) {
        self.number(now.hour, 2);
        self.push(b":");
        self.number(now.minute, 2);
        self.push(b":");
        self.number(now.second, 2);
    }
}

impl Format {
    pub const fn nothing() -> Format {
        Format(Vec::new())
    }

    pub fn new(before: Vec<Piece>) -> Format {
        Format(before)
    }

    pub fn before(&self, heading: &Heading<'_>, now: impl Fn() -> Clock) -> Before {
        let mut before = Before { bytes: [0; BEFORE], len: 0 };
        for piece in &self.0 {
            match piece {
                Piece::Text(text) => before.push(text),
                Piece::Thread => {
                    let name = heading.thread.unwrap_or(b"undefined");
                    before.push(name);
                    before.push(&b"        "[name.len().min(8)..]);
                }
                Piece::Channel if heading.channel.starts_with(b":") => {}
                Piece::Channel => heading.channel.split(|&byte| byte == b'/').enumerate().for_each(|(at, part)| {
                    before.push(if at == 0 { b"" } else { b":" });
                    before.push(part);
                }),
                Piece::Time => {
                    let now = now();
                    before.time(now);
                    before.push(b".");
                    before.number(now.millisecond, 3);
                }
                Piece::TimeBrief => before.time(now()),
                Piece::Verbosity => before.push(heading.verbosity.said().as_bytes()),
            }
        }
        before
    }
}

/// Says each line of a message, with what stands before it. The message is in `room` from [`BEFORE`] on, a zero after its
/// `len` bytes; each line is made in its place there, over what has been said already, and has a zero after it too.
pub fn say(room: &mut [u8], len: usize, before: impl Fn() -> Before, mut say: impl FnMut(&[u8], Place)) {
    let (mut from, end) = (BEFORE, BEFORE + len);
    let mut first = true;
    loop {
        let newline = room[from..end].iter().position(|&byte| byte == b'\n').map(|at| from + at);
        let to = newline.unwrap_or(end);
        let before = before();
        let line = from - before.len..to + 1;
        room[line.start..from].copy_from_slice(before.bytes());
        room[to] = 0;
        let place = match (first, newline) {
            (true, _) => Place::First,
            (false, Some(_)) => Place::Between,
            (false, None) => Place::Last,
        };
        say(&room[line], place);
        if newline.is_none() {
            return;
        }
        (from, first) = (to + 1, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Clock = Clock { hour: 7, minute: 5, second: 59, millisecond: 42 };

    fn said(format: &Format, heading: &Heading<'_>, message: &str) -> Vec<(String, Place)> {
        let mut room = vec![0xCC; BEFORE];
        room.extend_from_slice(message.as_bytes());
        room.push(0);
        let mut lines = Vec::new();
        say(&mut room, message.len(), || format.before(heading, || NOW), |line, place| {
            let (zero, text) = line.split_last().expect("a zero");
            assert_eq!(*zero, 0);
            lines.push((String::from_utf8(text.to_vec()).expect("text"), place));
        });
        lines
    }

    const HEADING: Heading<'static> = Heading { thread: None, channel: b"render/models:skins", verbosity: Verbosity::Warning };

    #[test]
    fn a_line_says_when_and_by_whom() {
        let text = |text: &str| Piece::Text(text.as_bytes().to_vec());
        let format = Format::new(vec![text("["), Piece::Time, text("]\t<"), Piece::Channel, text("> "), Piece::Verbosity, text(" ")]);
        assert_eq!(said(&format, &HEADING, "lost"), [("[07:05:59.042]\t<render:models:skins> Warning lost".into(), Place::First)]);
        let format = Format::new(vec![Piece::TimeBrief, text("|"), Piece::Thread, text("|")]);
        assert_eq!(said(&format, &HEADING, ""), [("07:05:59|undefined|".into(), Place::First)]);
        let heading = Heading { thread: Some(b"main"), channel: b":", ..HEADING };
        assert_eq!(said(&format, &heading, "x")[0].0, "07:05:59|main    |x");
        assert_eq!(said(&Format::new(vec![Piece::Channel]), &heading, "x")[0].0, "x");
    }

    #[test]
    fn a_message_has_as_many_lines_as_it_says() {
        let format = Format::new(vec![Piece::Verbosity, Piece::Text(b" ".to_vec())]);
        let lines = said(&format, &HEADING, "a\n\nlonger\n");
        assert_eq!(lines, [("Warning a".into(), Place::First), ("Warning ".into(), Place::Between),
                           ("Warning longer".into(), Place::Between), ("Warning ".into(), Place::Last)]);
        assert_eq!(said(&Format::nothing(), &HEADING, "a\nb"), [("a".into(), Place::First), ("b".into(), Place::Last)]);
    }

    #[test]
    fn what_stands_before_is_cut_to_its_room() {
        let format = Format::new(vec![Piece::Text(vec![b'x'; BEFORE + 9])]);
        assert_eq!(said(&format, &HEADING, "end")[0].0.len(), BEFORE + 3);
    }
}
