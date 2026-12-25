//! Where in the log's file a line is: the console shows the file from any line on.

use alloc::vec::Vec;

/// How many lines there are, and where every [`Lines::GROUP`]th of them begins.
pub struct Lines {
    count: u32,
    groups: Vec<u64>,
}

impl Lines {
    /// How many lines are looked through at most for one of them.
    const GROUP: u32 = 0x100;
    /// The most groups that are kept: the last goes on to the file's end.
    const MOST: usize = 0x1000;

    pub fn new() -> Lines {
        Lines { count: 0, groups: Vec::from([0]) }
    }

    /// `text` came to stand at `at`.
    pub fn add(&mut self, at: u64, text: &[u8]) {
        let ends = text.iter().enumerate().filter(|(_, byte)| **byte == b'\n');
        for end in ends.map(|(index, _)| at + index as u64 + 1) {
            self.count += 1;
            if self.count.is_multiple_of(Lines::GROUP) && self.groups.len() < Lines::MOST {
                self.groups.push(end);
            }
        }
    }

    /// The lines that have ended.
    pub fn count(&self) -> u32 {
        self.count
    }

    /// Where to begin for line `line`, and how many lines to skip from there.
    fn near(&self, line: u32) -> (u64, u32) {
        let group = (line / Lines::GROUP).min(self.groups.len() as u32 - 1);
        (self.groups[group as usize], line - group * Lines::GROUP)
    }
}

/// Reads the file line by line, a kilobyte of it at a time.
pub struct Reader {
    at: u64,
    held: [u8; Reader::HELD],
    held_from: u64,
    held_len: usize,
}

impl Reader {
    const HELD: usize = 0x400;

    pub const fn new() -> Reader {
        Reader { at: 0, held: [0; Reader::HELD], held_from: 0, held_len: 0 }
    }

    /// The next byte, of a file that `read` reads from a place on.
    fn byte(&mut self, read: &mut impl FnMut(u64, &mut [u8]) -> usize) -> u8 {
        let index = usize::try_from(self.at.wrapping_sub(self.held_from)).ok().filter(|index| *index < self.held_len);
        let index = index.unwrap_or_else(|| {
            self.held_from = self.at;
            self.held_len = read(self.at, &mut self.held);
            0
        });
        self.at += 1;
        self.held[index]
    }

    /// Goes to line `line`, in a file of `end` bytes.
    pub fn go_to(&mut self, line: u32, lines: &Lines, end: u64, read: &mut impl FnMut(u64, &mut [u8]) -> usize) {
        let (at, skip) = lines.near(line);
        self.at = at;
        for _ in 0..skip {
            self.rest_of_line(end, read);
        }
    }

    /// The next line into `room` with its end, as much of it as there is room for: how much that is. None at the file's end.
    pub fn line(&mut self, room: &mut [u8], end: u64, read: &mut impl FnMut(u64, &mut [u8]) -> usize) -> Option<usize> {
        if self.at >= end {
            return None;
        }
        for (len, place) in room.iter_mut().enumerate() {
            if self.at >= end {
                return Some(len);
            }
            *place = self.byte(read);
            if *place == b'\n' {
                return Some(len + 1);
            }
        }
        self.rest_of_line(end, read);
        Some(room.len())
    }

    fn rest_of_line(&mut self, end: u64, read: &mut impl FnMut(u64, &mut [u8]) -> usize) {
        while self.at < end && self.byte(read) != b'\n' {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file of `count` lines: "0", "1", ...
    fn file(count: u32) -> (Vec<u8>, Lines) {
        let (mut file, mut lines) = (Vec::new(), Lines::new());
        for number in 0..count {
            for text in [number.to_string().as_str(), "\r\n"] {
                lines.add(file.len() as u64, text.as_bytes());
                file.extend_from_slice(text.as_bytes());
            }
        }
        (file, lines)
    }

    fn reads(file: &[u8]) -> impl FnMut(u64, &mut [u8]) -> usize + '_ {
        |at, room| {
            let from = &file[at as usize..];
            let len = from.len().min(room.len());
            room[..len].copy_from_slice(&from[..len]);
            len
        }
    }

    #[test]
    fn any_line_is_found() {
        let (file, lines) = file(1000);
        assert_eq!((lines.count(), lines.groups.len()), (1000, 4));
        let (mut reader, end, mut read) = (Reader::new(), file.len() as u64, reads(&file));
        for line in [0, 1, 255, 256, 257, 511, 512, 999, 3] {
            reader.go_to(line, &lines, end, &mut read);
            let mut room = [0; 0x1FF];
            let len = reader.line(&mut room, end, &mut read).expect("a line");
            assert_eq!(&room[..len], format!("{line}\r\n").as_bytes());
        }
        reader.go_to(1000, &lines, end, &mut read);
        assert_eq!(reader.line(&mut [0; 9], end, &mut read), None);
    }

    #[test]
    fn a_long_line_is_cut() {
        let text = [&[b'x'; 2000][..], b"\r\nnext"].concat();
        let (mut reader, end, mut read) = (Reader::new(), text.len() as u64, reads(&text));
        let mut room = [0; 0x1FF];
        assert_eq!(reader.line(&mut room, end, &mut read), Some(0x1FF));
        assert_eq!(reader.line(&mut room, end, &mut read), Some(4));
        assert_eq!(&room[..4], b"next");
        assert_eq!(reader.line(&mut room, end, &mut read), None);
    }

    #[test]
    fn the_last_group_goes_on() {
        let mut lines = Lines::new();
        let text = [b'\n'; 0x10000];
        for at in 0..0x11 {
            lines.add(at * 0x10000, &text);
        }
        assert_eq!(lines.groups.len(), Lines::MOST);
        assert_eq!(lines.near(0x100010), (0xFFF00, 0x110));
    }
}
