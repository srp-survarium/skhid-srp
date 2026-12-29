//! Value operations used by the compiled controls.
use super::*;
use chrono::{Local, TimeZone, Timelike};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

const URI: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');
const ESCAPE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'@')
    .remove(b'*')
    .remove(b'_')
    .remove(b'+')
    .remove(b'-')
    .remove(b'.')
    .remove(b'/');

fn parse_integer(s: &str, mut radix: i32) -> f64 {
    let source = s.trim_start();
    let sign = if source.starts_with('-') { -1. } else { 1. };
    let mut digits = source.strip_prefix(['-', '+']).unwrap_or(source);
    if matches!(radix, 0 | 16)
        && let Some(hex) = digits
            .strip_prefix("0x")
            .or_else(|| digits.strip_prefix("0X"))
    {
        radix = 16;
        digits = hex;
    }
    if radix == 0 {
        radix = 10;
    }
    if !(2..=36).contains(&radix) {
        return f64::NAN;
    }
    let mut value = None;
    for digit in digits.chars().map_while(|c| c.to_digit(radix as u32)) {
        value = Some(value.unwrap_or(0.) * f64::from(radix) + f64::from(digit));
    }
    sign * value.unwrap_or(f64::NAN)
}

fn parse_float(s: &str) -> f64 {
    let s = s.trim_start();
    let bytes = s.as_bytes();
    let mut n = usize::from(matches!(bytes.first(), Some(b'-' | b'+')));
    if s[n..].starts_with("Infinity") {
        return if bytes[0] == b'-' {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    while bytes.get(n).is_some_and(u8::is_ascii_digit) {
        n += 1;
    }
    if bytes.get(n) == Some(&b'.') {
        n += 1;
        while bytes.get(n).is_some_and(u8::is_ascii_digit) {
            n += 1;
        }
    }
    if matches!(bytes.get(n), Some(b'e' | b'E')) {
        let start = n;
        n += 1;
        if matches!(bytes.get(n), Some(b'-' | b'+')) {
            n += 1;
        }
        let first = n;
        while bytes.get(n).is_some_and(u8::is_ascii_digit) {
            n += 1;
        }
        if n == first {
            n = start;
        }
    }
    s[..n].parse().unwrap_or(f64::NAN)
}

impl View {
    pub(in crate::ui) fn global(&self, op: Builtin, args: &[V]) -> Reply {
        use Builtin::*;
        let value = arg(args, 0);
        Ok(match op {
            ParseInt => Number(parse_integer(&self.describe(value), self.int(arg(args, 1)))),
            ParseFloat => Number(parse_float(&self.describe(value))),
            IsNan => Flag(self.number(value).is_nan()),
            IsFinite => Flag(self.number(value).is_finite()),
            DecodeUri | Unescape => {
                self.text(&percent_decode_str(&self.describe(value)).decode_utf8_lossy())
            }
            EncodeUri | Escape => self.text(
                &utf8_percent_encode(
                    &self.describe(value),
                    if op == Escape { ESCAPE } else { URI },
                )
                .to_string(),
            ),
            Definition => return self.class_for(&self.describe(value)),
            ClassName => {
                let name = self
                    .class_name(value)
                    .unwrap_or_else(|| self.class_of(value));
                if let Some((package, local)) = name.rsplit_once('.') {
                    self.text(&format!("{package}::{local}"))
                } else if self.library.panel(name).is_some() {
                    self.text(name)
                } else {
                    let package = match name {
                        "Shape"
                        | "Stage"
                        | "Sprite"
                        | "MovieClip"
                        | "Bitmap"
                        | "BitmapData"
                        | "DisplayObject"
                        | "DisplayObjectContainer" => "display",
                        "TextField" | "TextFormat" => "text",
                        "Point" | "Rectangle" | "Matrix" => "geom",
                        "Dictionary" | "Timer" => "utils",
                        _ => return Ok(self.text(name)),
                    };
                    self.text(&format!("flash.{package}::{name}"))
                }
            }
            Time => Number(f64::from(self.elapsed().as_millis() as i32)),
            Timeout | Interval | CancelTimeout | CancelInterval => return self.timeout(op, args),
        })
    }

    pub(in crate::ui) fn static_method(&self, class: Name, key: Name, args: &[V]) -> Reply {
        let a = arg(args, 0);
        match (class, key) {
            ("ExternalInterface", "call") => {
                self.external(&self.describe(a), args.get(1..).unwrap_or_default())
            }
            ("Font", "enumerateFonts") => Ok(self.fonts()),
            ("String", "fromCharCode") => {
                let units: Vec<_> = args.iter().map(|&x| self.int(x) as u16).collect();
                Ok(self.text(&String::from_utf16_lossy(&units)))
            }
            ("Math", _) => {
                let x = self.number(a);
                let y = self.number(arg(args, 1));
                Ok(Number(match key {
                    "abs" => x.abs(),
                    "sqrt" => x.sqrt(),
                    "sin" => x.sin(),
                    "cos" => x.cos(),
                    "tan" => x.tan(),
                    "atan2" => x.atan2(y),
                    "pow" => x.powf(y),
                    "ceil" => x.ceil(),
                    "floor" => x.floor(),
                    "round" => (x + 0.5).floor(),
                    "min" | "max" => {
                        let max = key == "max";
                        let mut n = if max {
                            f64::NEG_INFINITY
                        } else {
                            f64::INFINITY
                        };
                        for &v in args {
                            let next = self.number(v);
                            if next.is_nan() {
                                return Ok(Number(f64::NAN));
                            }
                            if (next > n) == max {
                                n = next;
                            }
                        }
                        n
                    }
                    "random" => {
                        // View-local cosmetic choices never advance game simulation.
                        let mut state = self.random.get();
                        state ^= state << 13;
                        state ^= state >> 17;
                        state ^= state << 5;
                        self.random.set(state);
                        f64::from(state) / 4294967296.
                    }
                    _ => return Err(Fault::UnknownMethod),
                }))
            }
            _ => Err(Fault::UnknownMethod),
        }
    }

    pub(in crate::ui) fn date(&self, object: V, key: &str) -> Option<V> {
        let ms = self.num(object, "time");
        let local = Local.timestamp_millis_opt(ms as i64).single()?;
        Some(Number(match key {
            "time" | "getTime" => ms,
            "hours" | "getHours" => local.hour().into(),
            "minutes" | "getMinutes" => local.minute().into(),
            "seconds" | "getSeconds" => local.second().into(),
            "milliseconds" | "getMilliseconds" => local.timestamp_subsec_millis().into(),
            _ => return None,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_in_labels_stop_at_suffix() {
        assert_eq!(parse_integer(" -0xFFmore", 0), -255.);
        assert_eq!(parse_integer("020r", 10), 20.);
        assert_eq!(parse_float("+1.25e-2ms"), 0.0125);
        assert!(parse_integer("", 10).is_nan());
        assert!(parse_float("abc").is_nan());
    }
}
