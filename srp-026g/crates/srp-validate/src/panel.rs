//! The lines of the mission panel on the match link (`docs/notes/mission_panel_link.md`): what the match server
//! tells the panel of a player's game, and what the panel says back. The form alone: what a line means is the
//! mission's and the panel's.
//!
//! - To the game: 0xF6 with [`TO_PANEL`] as its first byte, then one line or more, each ended by a zero byte.
//!   An upload request, 0xF6's other use, is shorter than any of these ([`crate::messages::UploadRequest`]).
//! - From the game: a client report ([`crate::report`]) whose body is [`Said`].

use core::ffi::CStr;

/// The first byte of a 0xF6 that brings lines to the panel.
pub const TO_PANEL: u8 = 2;

/// A line of the panel: text of 1 to [`Line::MAX`] bytes, no control character in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line<'a>(&'a str);

impl<'a> Line<'a> {
    pub const MAX: usize = 2000;

    pub fn new(text: &'a str) -> Option<Line<'a>> {
        let fits = (1..=Self::MAX).contains(&text.len());
        (fits && !text.contains(char::is_control)).then_some(Line(text))
    }

    pub fn as_str(self) -> &'a str {
        self.0
    }
}

/// The lines one 0xF6 brings to the panel, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lines<'a> {
    /// Each line with the zero byte that ends it, read once by [`Lines::parse`].
    ended: &'a [u8],
}

impl<'a> Lines<'a> {
    /// The longest payload, its first byte with it.
    pub const MAX_PAYLOAD: usize = 8000;

    /// Whether a 0xF6's payload brings lines to the panel, well formed or not.
    pub fn begins(payload: &[u8]) -> bool {
        matches!(payload, [TO_PANEL, _, _, ..])
    }

    /// The lines of a payload that [`Lines::begins`]; else the offset of the first line that is none.
    pub fn parse(payload: &'a [u8]) -> Result<Lines<'a>, usize> {
        if payload.len() > Self::MAX_PAYLOAD {
            return Err(Self::MAX_PAYLOAD);
        }
        let (_, ended) = payload.split_first().ok_or(0usize)?;
        let mut rest = ended;
        while !rest.is_empty() {
            let (_, after) = first_line(rest).ok_or(payload.len().saturating_sub(rest.len()))?;
            rest = after;
        }
        Ok(Lines { ended })
    }

    pub fn each(self) -> impl Iterator<Item = &'a CStr> {
        let mut rest = self.ended;
        core::iter::from_fn(move || {
            let (line, after) = first_line(rest)?;
            rest = after;
            Some(line)
        })
    }
}

/// The line that `ended` begins with, and the bytes after its zero byte.
fn first_line(ended: &[u8]) -> Option<(&CStr, &[u8])> {
    let line = CStr::from_bytes_until_nul(ended).ok()?;
    Line::new(line.to_str().ok()?)?;
    Some((line, ended.get(line.to_bytes_with_nul().len()..)?))
}

/// What a panel says to the match server, a line at a time: the body of its report, `u16 number, u8 length, line`.
/// The number is one more with each line of a game, so that a copy, sent again until it is acked, is told from the
/// next line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Said {
    pub number: u16,
    len: u8,
    text: [u8; Said::MAX_LINE],
}

impl Said {
    /// The longest line a panel says.
    pub const MAX_LINE: usize = 200;
    const HEADER: usize = 3;
    pub(crate) const MAX_BODY: usize = Said::HEADER + Said::MAX_LINE;

    /// `None`: the line is too long for a panel to say.
    pub fn new(number: u16, line: Line<'_>) -> Option<Said> {
        let mut text = [0; Said::MAX_LINE];
        text.get_mut(..line.0.len())?.copy_from_slice(line.0.as_bytes());
        Some(Said { number, len: u8::try_from(line.0.len()).ok()?, text })
    }

    pub fn line(&self) -> &str {
        let text = self.text.get(..usize::from(self.len)).unwrap_or_default();
        core::str::from_utf8(text).unwrap_or_default()
    }

    /// The bytes of the body that starts `bytes`.
    pub(crate) fn body_len(bytes: &[u8]) -> Option<usize> {
        Said::HEADER.checked_add(usize::from(*bytes.get(2)?))
    }

    pub(crate) fn write(&self, body: &mut [u8]) -> Option<usize> {
        let len = Said::HEADER.checked_add(usize::from(self.len))?;
        let (header, text) = body.get_mut(..len)?.split_first_chunk_mut::<{ Said::HEADER }>()?;
        let [low, high] = self.number.to_le_bytes();
        *header = [low, high, self.len];
        text.copy_from_slice(self.line().as_bytes());
        Some(len)
    }

    pub(crate) fn parse(body: &[u8]) -> Option<Said> {
        let (&[low, high, len], text) = body.split_first_chunk::<{ Said::HEADER }>()?;
        if usize::from(len) != text.len() {
            return None;
        }
        Said::new(u16::from_le_bytes([low, high]), Line::new(core::str::from_utf8(text).ok()?)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    fn lines(payload: &[u8]) -> Result<Vec<&str>, usize> {
        Lines::parse(payload).map(|lines| lines.each().map(|line| line.to_str().unwrap()).collect())
    }

    #[test]
    fn a_message_brings_its_lines_in_their_order() {
        assert_eq!(lines(b"\x02M|\0"), Ok(["M|"].to_vec()));
        let told = "\u{2}G 3 90 -|Перше завдання\0H 5|Тихо\0".as_bytes();
        assert_eq!(lines(told), Ok(["G 3 90 -|Перше завдання", "H 5|Тихо"].to_vec()));
    }

    #[test]
    fn a_line_that_is_none_is_refused_where_it_begins() {
        for (payload, at) in [
            (&b"\x02M|\0\0"[..], 4),
            (b"\x02M|\0cut", 4),
            (b"\x02M|\0two\nrows\0", 4),
            (b"\x02\xff\xfe\0", 1),
        ] {
            assert_eq!(lines(payload), Err(at), "{payload:?}");
        }
        let message = |line: usize, count: usize| {
            let mut payload = [TO_PANEL].to_vec();
            for _ in 0..count {
                payload.resize(payload.len() + line, b'a');
                payload.push(0);
            }
            payload
        };
        assert_eq!(lines(&message(Line::MAX, 1)).map(|lines| lines.len()), Ok(1));
        assert_eq!(lines(&message(Line::MAX + 1, 1)), Err(1));
        assert_eq!(lines(&message(1000, 7)).map(|lines| lines.len()), Ok(7));
        assert_eq!(lines(&message(1000, 8)), Err(Lines::MAX_PAYLOAD));
    }

    #[test]
    fn an_upload_request_brings_no_lines() {
        for request in [&[0][..], &[TO_PANEL], &[1, 200], &[TO_PANEL, 200], &[1, 2, 3]] {
            assert!(!Lines::begins(request), "{request:?}");
        }
        assert!(Lines::begins(b"\x02M\0"));
    }

    #[test]
    fn what_a_panel_says_is_read_back_and_nothing_else_is() {
        let said = Said::new(0x1234, Line::new("L uk").unwrap()).unwrap();
        let mut body = [0; Said::MAX_BODY];
        let len = said.write(&mut body).unwrap();
        assert_eq!(&body[..len], b"\x34\x12\x04L uk");
        assert_eq!(Said::body_len(&body), Some(len));
        assert_eq!(Said::parse(&body[..len]), Some(said));
        assert_eq!((said.number, said.line()), (0x1234, "L uk"));

        for bad in [
            &b"\x34\x12\x04L u"[..],
            b"\x34\x12\x04L uk!",
            b"\x34\x12\x00",
            b"\x34\x12\x02L\n",
            b"\x34\x12\x02L\xff",
            b"\x34\x12",
        ] {
            assert_eq!(Said::parse(bad), None, "{bad:?}");
        }
        let long = "x".repeat(Said::MAX_LINE + 1);
        assert_eq!(Said::new(0, Line::new(&long).unwrap()), None);
        assert!(Said::new(0, Line::new(&long[1..]).unwrap()).is_some());
    }
}
