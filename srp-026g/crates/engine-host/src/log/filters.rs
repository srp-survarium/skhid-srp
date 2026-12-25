//! Which lines are written. A line has a channel ("render", or "a:b" for a part of "a") and a level; a rule says how much of
//! a channel is written, and with it of its parts, unless they have a rule of their own.

use alloc::vec::Vec;

/// How much of a channel is written, and the level of a line, the least first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verbosity {
    Silent = 1,
    Error,
    Warning,
    Info,
    Debug,
    Trace,
}

impl Verbosity {
    const ALL: [Verbosity; 6] =
        [Verbosity::Silent, Verbosity::Error, Verbosity::Warning, Verbosity::Info, Verbosity::Debug, Verbosity::Trace];

    pub fn of(level: u32) -> Option<Verbosity> {
        Verbosity::ALL.into_iter().find(|verbosity| *verbosity as u32 == level)
    }

    /// By its name in any case.
    pub fn named(name: &[u8]) -> Option<Verbosity> {
        Verbosity::ALL.into_iter().find(|verbosity| verbosity.name().as_bytes().eq_ignore_ascii_case(name))
    }

    /// As the settings and the command line name it.
    pub fn name(self) -> &'static str {
        match self {
            Verbosity::Silent => "silent",
            Verbosity::Error => "error",
            Verbosity::Warning => "warning",
            Verbosity::Info => "info",
            Verbosity::Debug => "debug",
            Verbosity::Trace => "trace",
        }
    }

    /// As a line of the log names its level.
    pub fn said(self) -> &'static str {
        match self {
            Verbosity::Error => "ERROR",
            Verbosity::Warning => "Warning",
            other => other.name(),
        }
    }
}

/// The most of a rule's channel that is kept.
const LONGEST_CHANNEL: usize = 31;

struct Rule {
    channel: Vec<u8>,
    verbosity: Verbosity,
}

/// A channel, its rule and its parts.
struct Node {
    name: Vec<u8>,
    /// None: as the channel it is a part of.
    verbosity: Option<Verbosity>,
    parts: Vec<Node>,
}

impl Node {
    fn part(&mut self, name: &[u8]) -> &mut Node {
        let at = self.parts.iter().position(|part| part.name == name).unwrap_or_else(|| {
            self.parts.push(Node { name: name.to_vec(), verbosity: None, parts: Vec::new() });
            self.parts.len() - 1
        });
        &mut self.parts[at]
    }
}

/// The rules in the order they came. A later one goes over an earlier one whose channel begins with its own, letter by
/// letter: "ren" over "render", "" over all.
pub struct Filters {
    rules: Vec<Rule>,
    channels: Node,
}

impl Filters {
    /// Without a rule everything is written.
    pub const fn new() -> Filters {
        Filters { rules: Vec::new(), channels: Node { name: Vec::new(), verbosity: Some(Verbosity::Trace), parts: Vec::new() } }
    }

    pub fn push(&mut self, channel: &[u8], verbosity: Verbosity) {
        let channel = channel[..channel.len().min(LONGEST_CHANNEL)].to_vec();
        self.rules.push(Rule { channel, verbosity });
        self.channels.parts.clear();
        for (at, rule) in self.rules.iter().enumerate() {
            if self.rules[at + 1..].iter().any(|later| rule.channel.starts_with(&later.channel)) {
                continue;
            }
            let node = rule_parts(&rule.channel).fold(&mut self.channels, |node, name| node.part(name));
            node.verbosity = Some(rule.verbosity);
            node.parts.clear();
        }
    }

    /// Whether a line of `channel` and `level` is written.
    pub fn passes(&self, channel: &[u8], level: i32) -> bool {
        let mut node = &self.channels;
        let mut written = node.verbosity.unwrap_or(Verbosity::Silent);
        for name in channel_parts(channel) {
            let Some(part) = node.parts.iter().find(|part| part.name == name) else { break };
            written = part.verbosity.unwrap_or(written);
            node = part;
        }
        written as i32 >= level
    }

    /// The rules as the settings keep them: each channel once, where it first came, with what was said of it last.
    pub fn kept(&self) -> impl Iterator<Item = (&[u8], Verbosity)> {
        self.rules.iter().enumerate().filter_map(|(at, rule)| {
            let first = !self.rules[..at].iter().any(|earlier| earlier.channel == rule.channel);
            let last = self.rules.iter().rfind(|later| later.channel == rule.channel)?;
            first.then_some((&*rule.channel, last.verbosity))
        })
    }
}

/// A rule as the console and the settings say it: "<channel> <verbosity>", or a verbosity alone, for all.
pub fn rule(text: &[u8]) -> Option<(&[u8], Verbosity)> {
    let mut words = text.splitn(3, |&byte| byte == b' ');
    let first = words.next()?;
    let (channel, verbosity) = words.next().map_or((&b""[..], first), |second| (first, second));
    Some((channel, Verbosity::named(verbosity)?))
}

/// The parts of a rule's channel: "a:b" and "a:b:" have two, "" has none.
fn rule_parts(channel: &[u8]) -> impl Iterator<Item = &[u8]> {
    let named = (!channel.is_empty()).then(|| channel.strip_suffix(b":").unwrap_or(channel));
    named.into_iter().flat_map(|channel| channel.split(|&byte| byte == b':'))
}

/// The parts of a line's channel; one that begins with a colon has none.
fn channel_parts(channel: &[u8]) -> impl Iterator<Item = &[u8]> {
    let named = !channel.is_empty() && !channel.starts_with(b":");
    named.then_some(channel).into_iter().flat_map(|channel| channel.split(|&byte| byte == b':'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filters(rules: &[(&str, Verbosity)]) -> Filters {
        let mut filters = Filters::new();
        for (channel, verbosity) in rules {
            filters.push(channel.as_bytes(), *verbosity);
        }
        filters
    }

    #[test]
    fn a_channel_goes_by_its_nearest_rule() {
        assert!(Filters::new().passes(b"render", 6));
        let filters = filters(&[("", Verbosity::Info), ("render", Verbosity::Error), ("render:models:skins", Verbosity::Trace)]);
        assert!(filters.passes(b"core", 4) && !filters.passes(b"core", 5));
        assert!(filters.passes(b"render", 2) && !filters.passes(b"render", 3));
        // models has none of its own
        assert!(!filters.passes(b"render:models", 3));
        assert!(filters.passes(b"render:models:skins", 6) && filters.passes(b"render:models:skins:any", 6));
        assert!(filters.passes(b"renderer", 4));
        // without a name: the rule of all
        assert!(filters.passes(b"", 4) && filters.passes(b":render", 4));
    }

    #[test]
    fn a_later_rule_goes_over_those_it_begins() {
        let filters = filters(&[("render", Verbosity::Trace), ("core", Verbosity::Error), ("ren", Verbosity::Silent)]);
        assert!(filters.passes(b"render", 6), "no rule of its own is left: the one of all, everything");
        assert!(!filters.passes(b"ren", 2) && !filters.passes(b"core", 3));
        let filters = self::filters(&[("render", Verbosity::Trace), ("", Verbosity::Error)]);
        assert!(!filters.passes(b"render", 3));
    }

    #[test]
    fn the_settings_keep_a_channel_once() {
        let filters = filters(&[("", Verbosity::Info), ("a", Verbosity::Error), ("b", Verbosity::Debug), ("a", Verbosity::Trace)]);
        let kept: Vec<_> = filters.kept().collect();
        assert_eq!(kept, [(&b""[..], Verbosity::Info), (b"a", Verbosity::Trace), (b"b", Verbosity::Debug)]);
    }

    #[test]
    fn a_rule_is_said_in_a_word_or_two() {
        assert_eq!(rule(b"debug"), Some((&b""[..], Verbosity::Debug)));
        assert_eq!(rule(b" info"), Some((&b""[..], Verbosity::Info)));
        assert_eq!(rule(b"render:models Error and more"), Some((&b"render:models"[..], Verbosity::Error)));
        assert_eq!([rule(b""), rule(b"render"), rule(b"render  info"), rule(b"info ")], [None; 4]);
    }

    #[test]
    fn a_verbosity_has_a_name() {
        assert_eq!(Verbosity::named(b"WaRning"), Some(Verbosity::Warning));
        assert_eq!(Verbosity::named(b""), None);
        assert_eq!(Verbosity::of(6), Some(Verbosity::Trace));
        assert_eq!((Verbosity::of(0), Verbosity::of(7)), (None, None));
        assert_eq!(Verbosity::Error.said(), "ERROR");
    }
}
