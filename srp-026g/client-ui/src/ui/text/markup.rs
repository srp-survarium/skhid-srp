//! The game's formatted descriptions and chat use a small markup
//! vocabulary. Keep the original label separate from the displayed text.
//! Only event links are actionable. No external document is opened.
use super::*;

#[derive(Clone, Debug)]
pub(super) struct Span {
    pub range: Range<usize>,
    pub style: Style,
}

#[derive(Clone, Default)]
pub(super) struct Content {
    pub raw: Option<Rc<str>>,
    pub text: Rc<str>,
    pub len: usize,
    pub spans: Vec<Span>,
}

fn normalized(s: Rc<str>) -> Rc<str> {
    if !s.contains('\n') {
        s
    } else {
        s.replace("\r\n", "\r").replace('\n', "\r").into()
    }
}

impl Content {
    pub fn plain(text: Rc<str>, style: &Style) -> Self {
        let text = normalized(text);
        let len = strings::len(&text);
        Self {
            raw: None,
            text,
            len,
            spans: vec![Span {
                range: 0..len,
                style: style.clone(),
            }],
        }
    }

    pub fn format(&mut self, range: Range<usize>, mut apply: impl FnMut(&mut Style)) {
        let mut spans = Vec::new();
        for mut span in self.spans.drain(..) {
            if span.range.end <= range.start || range.end <= span.range.start {
                spans.push(span);
                continue;
            }
            if span.range.start < range.start {
                spans.push(Span {
                    range: span.range.start..range.start,
                    style: span.style.clone(),
                });
                span.range.start = range.start;
            }
            let remaining = (span.range.end > range.end).then(|| {
                let tail = Span {
                    range: range.end..span.range.end,
                    style: span.style.clone(),
                };
                span.range.end = range.end;
                tail
            });
            apply(&mut span.style);
            spans.push(span);
            spans.extend(remaining);
        }
        self.spans = spans;
    }

    pub fn html(raw: Rc<str>, base: &Style, mut apply: impl FnMut(&mut Style, &str)) -> Self {
        let mut text = String::new();
        let mut len = 0;
        let mut spans = Vec::<Span>::new();
        let mut style = base.clone();
        let mut stack = Vec::new();
        let source = normalized(raw.clone());
        let mut rest = source.as_ref();
        while !rest.is_empty() {
            let item = if rest.starts_with('<')
                && let Some(n) = rest.find('>')
            {
                let tag = rest[1..n].trim();
                rest = &rest[n + 1..];
                let end = tag.starts_with('/');
                let tag = tag.trim_matches('/').trim();
                let (name, attrs) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
                let name = name.to_ascii_lowercase();
                if end {
                    if let Some(i) = stack.iter().rposition(|(tag, _)| tag == &name) {
                        style = stack.remove(i).1;
                        stack.truncate(i);
                    }
                    if !matches!(name.as_str(), "p" | "li") || text.ends_with('\r') {
                        continue;
                    }
                    "\r"
                } else if name == "br" {
                    "\r"
                } else if name == "tab" {
                    "\t"
                } else {
                    if stack.len() >= 64 {
                        continue;
                    }
                    stack.push((name.clone(), style.clone()));
                    apply(&mut style, &name);
                    match name.as_str() {
                        "b" | "strong" => style.bold = Some(true),
                        "i" | "em" => style.italic = Some(true),
                        "u" => style.underline = true,
                        _ => {}
                    }
                    for (key, value) in attributes(attrs) {
                        match key.to_ascii_lowercase().as_str() {
                            "color" => {
                                if let Some(c) = rgb(value) {
                                    style.color = c;
                                }
                            }
                            "face" => {
                                style.family = Some(value.into());
                                style.id = None;
                            }
                            "size" => {
                                if let Ok(mut size) = value.parse::<f64>()
                                    && size.is_finite()
                                {
                                    if value.starts_with(['-', '+']) {
                                        size += style.size;
                                    }
                                    style.size = size.clamp(1., 1024.);
                                }
                            }
                            "href" => style.href = Some(unescape(value).into()),
                            "align" => style.align = alignment(value),
                            "leading" => style.leading = value.parse().unwrap_or_default(),
                            "letterspacing" => style.spacing = value.parse().unwrap_or_default(),
                            "kerning" => style.kerning = value == "1",
                            "leftmargin" => style.left = value.parse().unwrap_or_default(),
                            "rightmargin" => style.right = value.parse().unwrap_or_default(),
                            "indent" => style.indent = value.parse().unwrap_or_default(),
                            "class" => {
                                apply(&mut style, value);
                                apply(&mut style, &format!(".{value}"));
                            }
                            _ => {}
                        }
                    }
                    continue;
                }
            } else {
                let n = if rest.starts_with('<') {
                    rest.len()
                } else {
                    rest.find('<').unwrap_or(rest.len())
                };
                let item = &rest[..n];
                rest = &rest[n..];
                item
            };
            let decoded = unescape(item);
            let start = len;
            len += strings::len(&decoded);
            text.push_str(&decoded);
            if let Some(previous) = spans.last_mut()
                && previous.style == style
            {
                previous.range.end = len;
            } else {
                spans.push(Span {
                    range: start..len,
                    style: style.clone(),
                });
            }
        }
        Self {
            raw: Some(raw),
            text: text.into(),
            len,
            spans,
        }
    }
}

fn attributes(mut s: &str) -> impl Iterator<Item = (&str, &str)> {
    std::iter::from_fn(move || {
        let (key, value) = s.trim_start().split_once('=')?;
        let value = value.trim_start();
        let (item, next) = if let Some(quote @ ('\'' | '"')) = value.chars().next() {
            value[1..].split_once(quote)?
        } else {
            value.split_once(char::is_whitespace).unwrap_or((value, ""))
        };
        s = next;
        Some((key.trim(), item))
    })
}

pub(super) fn rgb(value: &str) -> Option<Color> {
    let n = if let Some(hex) = value.strip_prefix('#').or_else(|| value.strip_prefix("0x")) {
        u32::from_str_radix(hex, 16).ok()?
    } else {
        value.parse().ok()?
    };
    Some(Color::from_rgb(n, 255))
}

pub(super) fn alignment(value: &str) -> TextAlign {
    match value.to_ascii_lowercase().as_str() {
        "center" => TextAlign::Center,
        "right" => TextAlign::Right,
        "justify" => TextAlign::Justify,
        _ => TextAlign::Left,
    }
}

fn unescape(source: &str) -> std::borrow::Cow<'_, str> {
    if !source.contains('&') {
        return source.into();
    }
    let mut result = String::with_capacity(source.len());
    let mut rest = source;
    while let Some((before, after)) = rest.split_once('&') {
        result.push_str(before);
        rest = after;
        if let Some(n) = after.as_bytes().iter().take(12).position(|&b| b == b';') {
            let code = &after[..n];
            let c = match code {
                "lt" => Some('<'),
                "gt" => Some('>'),
                "amp" => Some('&'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some('\u{a0}'),
                _ => code
                    .strip_prefix("#x")
                    .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                    .or_else(|| code.strip_prefix('#')?.parse().ok())
                    .and_then(char::from_u32),
            };
            if let Some(c) = c {
                result.push(c);
                rest = &after[n + 1..];
                continue;
            }
        }
        result.push('&');
    }
    result.push_str(rest);
    result.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chat_offsets_survive_markup_entities_and_astral_characters() {
        let text = Content::html(
            "А&#x1F310;<a href='event:42'><font color='#EE1100'>й&amp;</font></a><br>x".into(),
            &Style::default(),
            |_, _| {},
        );
        assert_eq!(&*text.text, "А🌐й&\rx");
        assert_eq!(text.len, 7);
        let span = &text.spans[1];
        assert_eq!(span.range, 3..5);
        assert_eq!(span.style.color, Color::from_rgb(0xee1100, 255));
        assert_eq!(span.style.href.as_deref(), Some("event:42"));
        assert!(text.spans.last().unwrap().style.href.is_none());
    }

    #[test]
    fn formatting_part_of_a_label_keeps_the_rest() {
        let mut text = Content::plain("abcd".into(), &Style::default());
        text.format(1..3, |s| s.color = Color::RED);
        assert_eq!(text.spans.len(), 3);
        assert_eq!(text.spans[0].range, 0..1);
        assert_eq!(text.spans[1].style.color, Color::RED);
        assert_eq!(text.spans[2].range, 3..4);
    }
}
