//! One line of a file: its tokens, then the node they make.

use mission::MOST_DIGITS;

use super::{Node, Number, Slip, Value};

const BLANKS: [char; 2] = [' ', '\t'];

pub(super) enum Line {
    /// Nothing, or a comment only.
    Empty,
    /// A node; one that opens a block has an empty one. `off`: `/-` stands before it.
    Node { node: Node, off: bool },
    /// `}`
    Close,
}

#[derive(PartialEq)]
enum Token {
    Value(Value),
    Equals,
    Open,
    Close,
    Off,
}

pub(super) fn read(number: u32, text: &str) -> Result<Line, Slip> {
    let tokens = tokens(text)?;
    let (off, tokens) = match tokens.as_slice() {
        [] => return Ok(Line::Empty),
        [Token::Close] => return Ok(Line::Close),
        [Token::Open] => return Err(Slip::OpenAlone),
        [Token::Off, node @ ..] => (true, node),
        node => (false, node),
    };
    let (opens, tokens) = match tokens {
        [node @ .., Token::Open] => (true, node),
        node => (false, node),
    };
    if tokens.contains(&Token::Off) || tokens.is_empty() {
        return Err(Slip::OffNotBeforeANode);
    }
    if tokens.contains(&Token::Open) {
        return Err(Slip::OpenNotLast);
    }
    if tokens.contains(&Token::Close) {
        return Err(Slip::CloseNotAlone);
    }
    let [Token::Value(Value::Word(word)), rest @ ..] = tokens else {
        return Err(Slip::NoWord);
    };
    if let Some((word, _)) = word.split_once(':') {
        return Err(Slip::Colon(word.to_owned()));
    }
    if rest.first() == Some(&Token::Equals) {
        return Err(Slip::WordWithEquals(word.clone()));
    }
    let mut node = Node {
        line: number,
        word: word.clone(),
        values: Vec::new(),
        named: Vec::new(),
        block: opens.then(Vec::new),
    };
    fill(&mut node, rest)?;
    Ok(Line::Node { node, off })
}

/// Puts the values and the named values of `tokens` into `node`.
fn fill(node: &mut Node, mut tokens: &[Token]) -> Result<(), Slip> {
    loop {
        tokens = match tokens {
            [] => return Ok(()),
            [
                Token::Value(Value::Word(key)),
                Token::Equals,
                Token::Value(value),
                rest @ ..,
            ] => {
                if node.named.iter().any(|(named, _)| named == key) {
                    return Err(Slip::NamedTwice(key.clone()));
                }
                node.named.push((key.clone(), value.clone()));
                rest
            }
            [Token::Value(Value::Word(key)), Token::Equals, ..] => {
                return Err(Slip::NoValue(key.clone()));
            }
            [Token::Value(value), rest @ ..] => {
                node.values.push(value.clone());
                rest
            }
            [..] => return Err(Slip::NoKey),
        };
    }
}

fn tokens(text: &str) -> Result<Vec<Token>, Slip> {
    let mut tokens = Vec::new();
    let mut rest = text.trim_start_matches(BLANKS);
    while let Some(first) = rest.chars().next() {
        if rest.starts_with("//") {
            break;
        }
        let (token, after) = token(first, rest)?;
        tokens.push(token);
        rest = after.trim_start_matches(BLANKS);
    }
    Ok(tokens)
}

/// The token at the start of `rest`, whose first character is `first`, and what follows it.
fn token(first: char, rest: &str) -> Result<(Token, &str), Slip> {
    let single = |token| Ok((token, &rest[1..]));
    match first {
        '"' => text(rest),
        '#' => keyword(rest),
        '{' => single(Token::Open),
        '}' => single(Token::Close),
        '=' if rest.starts_with("==") => Err(Slip::BareCondition),
        '=' => single(Token::Equals),
        '/' if rest.starts_with("/-") => Ok((Token::Off, &rest[2..])),
        '/' if rest.starts_with("/*") => Err(Slip::BlockComment),
        ';' => Err(Slip::Semicolon),
        ',' => Err(Slip::Comma),
        '\\' => Err(Slip::CarriedOn),
        '(' => Err(Slip::TypeNote),
        '<' | '>' | '!' => Err(Slip::BareCondition),
        '\'' | '‘' | '’' | '“' | '”' | '„' | '«' | '»' => Err(Slip::OtherQuotes(first)),
        _ => word(rest),
    }
}

fn text(rest: &str) -> Result<(Token, &str), Slip> {
    if rest.starts_with("\"\"\"") {
        return Err(Slip::LongText);
    }
    let mut text = String::new();
    let mut chars = rest[1..].chars();
    loop {
        match chars.next() {
            None => return Err(Slip::TextNotClosed),
            Some('"') => break,
            Some('\\') => match chars.next() {
                Some(escaped @ ('"' | '\\')) => text.push(escaped),
                Some(other) => return Err(Slip::Escape(other)),
                None => return Err(Slip::TextNotClosed),
            },
            Some(letter) => text.push(letter),
        }
    }
    let after = chars.as_str();
    if after.is_empty() || after.starts_with([' ', '\t', '{', '}', '=']) || after.starts_with("//")
    {
        Ok((Token::Value(Value::Text(text)), after))
    } else if after.starts_with(',') {
        Err(Slip::Comma)
    } else if after.starts_with(';') {
        Err(Slip::Semicolon)
    } else {
        Err(Slip::MoreAfterText(text))
    }
}

/// What begins with `#`: yes and no, and what else KDL writes with it.
fn keyword(rest: &str) -> Result<(Token, &str), Slip> {
    if rest.trim_start_matches('#').starts_with('"') {
        return Err(Slip::RawText);
    }
    let (word, after) = run(&rest[1..]);
    let bool = match word {
        "true" => true,
        "false" => false,
        "null" | "inf" | "-inf" | "nan" => return Err(Slip::NoSuchValue(format!("#{word}"))),
        _ => return Err(Slip::Hash),
    };
    parted(rest, after)?;
    Ok((Token::Value(Value::Bool(bool)), after))
}

/// A word or a number: what stands without quotes.
fn word(rest: &str) -> Result<(Token, &str), Slip> {
    let (word, after) = run(rest);
    match after.chars().next() {
        Some(letter) if !letter.is_ascii() => return Err(Slip::NotLatin(letter)),
        Some('(') => return Err(Slip::BareCondition),
        Some(other) if word.is_empty() => return Err(Slip::Character(other)),
        _ => parted(rest, after)?,
    }
    Ok((Token::Value(bare(word)?), after))
}

/// Parts `rest` where a word at its start ends.
fn run(rest: &str) -> (&str, &str) {
    let ends = |c: char| c.is_whitespace() || !c.is_ascii() || "\"=;,'{}()\\#<>!".contains(c);
    let ends = [rest.find(ends), rest.find("//")];
    rest.split_at(ends.into_iter().flatten().min().unwrap_or(rest.len()))
}

/// Whether what stands before `after` in `rest` is parted from a text or a `#` that follows.
fn parted(rest: &str, after: &str) -> Result<(), Slip> {
    if after.starts_with(['"', '#']) {
        return Err(Slip::NoSpaceAfter(
            rest[..rest.len() - after.len()].to_owned(),
        ));
    }
    Ok(())
}

/// What a `word` without quotes is.
fn bare(word: &str) -> Result<Value, Slip> {
    if ["true", "false"]
        .iter()
        .any(|bool| word.eq_ignore_ascii_case(bool))
    {
        return Err(Slip::BareBool(word.to_owned()));
    }
    if ["null", "inf", "-inf", "nan"].contains(&word) {
        return Err(Slip::NoSuchValue(word.to_owned()));
    }
    if word
        .trim_start_matches(['-', '+', '.'])
        .starts_with(|c: char| c.is_ascii_digit())
    {
        return number(word).map(Value::Number);
    }
    if let Some(other) = word
        .chars()
        .find(|&c| !c.is_ascii_alphanumeric() && !"_-:".contains(c))
    {
        return Err(Slip::Character(other));
    }
    if word.contains(|c: char| c.is_ascii_uppercase()) {
        return Err(Slip::Capital(word.to_owned()));
    }
    if let Some(word) = word.strip_suffix(':') {
        return Err(Slip::Colon(word.to_owned()));
    }
    if !word.starts_with(|c: char| c.is_ascii_lowercase()) {
        return Err(Slip::NoLetterFirst(word.to_owned()));
    }
    Ok(Value::Word(word.to_owned()))
}

pub(super) fn number(word: &str) -> Result<Number, Slip> {
    let unsigned = word.strip_prefix('-').unwrap_or(word);
    let (whole, decimals) = match unsigned.split_once('.') {
        Some((whole, decimals)) => (whole, Some(decimals)),
        None => (unsigned, None),
    };
    let digits = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    let plain =
        digits(whole) && decimals.is_none_or(digits) && (whole == "0" || !whole.starts_with('0'));
    if !plain {
        return Err(not_plain(word));
    }
    if whole.len() + decimals.map_or(0, str::len) > MOST_DIGITS {
        return Err(Slip::LongNumber(word.to_owned()));
    }
    let read = match decimals {
        None => word.parse().map(Number::Whole).ok(),
        Some(_) => word.parse().map(Number::Decimal).ok(),
    };
    Ok(read.unwrap_or_else(|| panic!("the plain number '{word}' does not read")))
}

/// How a `word` that begins like a number is not written plainly.
fn not_plain(word: &str) -> Slip {
    let slip = if ["0x", "0o", "0b"]
        .iter()
        .any(|base| word.trim_start_matches('-').starts_with(base))
    {
        Slip::OtherBase
    } else if word.contains(|c: char| c.is_ascii_alphabetic() || c == '%') {
        Slip::NumberWithLetters
    } else if word.contains('_') {
        Slip::UnderscoreInNumber
    } else {
        Slip::NotPlainNumber
    };
    slip(word.to_owned())
}
