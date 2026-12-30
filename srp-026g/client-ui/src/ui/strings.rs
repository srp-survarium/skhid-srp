//! Widget string offsets are UTF-16 code units, including selection,
//! keyboard navigation and regular-expression matches.
use super::*;

pub(super) fn len(s: &str) -> usize {
    if s.is_ascii() {
        s.len()
    } else {
        s.encode_utf16().count()
    }
}

pub(super) fn unit_offset(s: &str, byte: usize) -> usize {
    len(&s[..byte])
}

pub(super) fn range(s: &str, from: usize, to: usize) -> String {
    if from >= to {
        return String::new();
    }
    if s.is_ascii() {
        return s[from.min(s.len())..to.min(s.len())].into();
    }
    let units: Vec<_> = s.encode_utf16().skip(from).take(to - from).collect();
    String::from_utf16_lossy(&units)
}

pub(super) fn relative(index: i32, len: usize) -> usize {
    if index < 0 {
        len.saturating_sub(index.unsigned_abs() as usize)
    } else {
        len.min(index as usize)
    }
}

impl View {
    fn regex(&self, value: V) -> Option<(regex::Regex, Replace)> {
        let store = self.store.borrow();
        if let Body::Pattern(re, mode) = &store.node(value.id()?).body {
            Some((re.clone(), *mode))
        } else {
            None
        }
    }

    pub(in crate::ui) fn string_method(&self, target: V, method: Name, args: &[V]) -> Reply {
        let s = self.describe(target);
        let n = len(&s);
        let a = arg(args, 0);
        let b = arg(args, 1);
        let index = || self.int(a);
        let end = || {
            if b == Undefined {
                n as i32
            } else {
                self.int(b)
            }
        };
        let clamp = |x: i32| (x.max(0) as usize).min(n);
        let result = match method {
            "toUpperCase" => s.to_uppercase(),
            "toLowerCase" => s.to_lowercase(),
            "charAt" => {
                let i = index();
                if i < 0 {
                    String::new()
                } else {
                    range(&s, i as usize, i as usize + 1)
                }
            }
            "charCodeAt" => {
                let i = index();
                return Ok(Number(
                    usize::try_from(i)
                        .ok()
                        .and_then(|i| s.encode_utf16().nth(i))
                        .map_or(f64::NAN, f64::from),
                ));
            }
            "slice" => range(&s, relative(index(), n), relative(end(), n)),
            "substr" => {
                let from = relative(index(), n);
                range(&s, from, from.saturating_add(end().max(0) as usize))
            }
            "substring" => {
                let (i, j) = (clamp(index()), clamp(end()));
                range(&s, i.min(j), i.max(j))
            }
            "indexOf" | "lastIndexOf" => {
                let needle = self.describe(a);
                let found = if method == "indexOf" {
                    let from = clamp(self.int(b));
                    let rest = range(&s, from, n);
                    rest.find(needle.as_ref())
                        .map(|i| from + unit_offset(&rest, i))
                } else {
                    let first = range(&s, 0, clamp(end()).saturating_add(len(&needle)));
                    first.rfind(needle.as_ref()).map(|i| unit_offset(&first, i))
                };
                return Ok(Number(found.map_or(-1., |i| i as f64)));
            }
            "split" => {
                let limit = if b == Undefined {
                    MAX_LIST
                } else {
                    (self.int(b) as u32 as usize).min(MAX_LIST)
                };
                let parts = if let Some((re, _)) = self.regex(a) {
                    re.split(&s).take(limit).map(|p| self.text(p)).collect()
                } else if a == Undefined {
                    vec![target]
                } else {
                    let separator = self.describe(a);
                    if separator.is_empty() {
                        s.encode_utf16()
                            .take(limit)
                            .map(|unit| self.text(&String::from_utf16_lossy(&[unit])))
                            .collect()
                    } else {
                        s.split(separator.as_ref())
                            .take(limit)
                            .map(|p| self.text(p))
                            .collect()
                    }
                };
                return Ok(self.array(parts));
            }
            "replace" => {
                let replacement = self.describe(b);
                if let Some((re, mode)) = self.regex(a) {
                    match mode {
                        Replace::First => re.replace(&s, replacement.as_ref()),
                        Replace::All => re.replace_all(&s, replacement.as_ref()),
                    }
                    .into_owned()
                } else {
                    s.replacen(self.describe(a).as_ref(), &replacement, 1)
                }
            }
            "search" | "match" => {
                let (re, mode) = if let Some(re) = self.regex(a) {
                    re
                } else {
                    let literal = regex::escape(&self.describe(a));
                    (
                        regex::Regex::new(&literal).map_err(|_| Fault::Argument)?,
                        Replace::First,
                    )
                };
                if method == "search" {
                    return Ok(Number(
                        re.find(&s)
                            .map_or(-1., |m| unit_offset(&s, m.start()) as f64),
                    ));
                }
                if let Replace::All = mode {
                    return Ok(self.array(
                        re.find_iter(&s)
                            .take(MAX_LIST)
                            .map(|m| self.text(m.as_str()))
                            .collect(),
                    ));
                }
                let Some(captures) = re.captures(&s) else {
                    return Ok(Null);
                };
                let values = self.array(
                    captures
                        .iter()
                        .map(|m| m.map_or(Undefined, |m| self.text(m.as_str())))
                        .collect(),
                );
                let index = captures.get(0).map_or(0, |m| unit_offset(&s, m.start()));
                self.write_field(values, "index", Number(index as f64))?;
                self.write_field(values, "input", target)?;
                return Ok(values);
            }
            "concat" => {
                let mut out = s.to_string();
                for &value in args {
                    out.push_str(&self.describe(value));
                    if out.len() > MAX_STRING {
                        return Err(Fault::Limit);
                    }
                }
                out
            }
            _ => return Err(Fault::UnknownMethod),
        };
        Ok(self.text(&result))
    }

    pub(in crate::ui) fn format_number(&self, n: f64, method: Name, arg: V) -> Reply {
        let digits = self.int(arg);
        let text = if !n.is_finite() {
            values::number_string(n)
        } else {
            match method {
                "toFixed" => {
                    let decimals = digits.clamp(0, 20) as usize;
                    format!("{n:.decimals$}")
                }
                "toPrecision" if arg != Undefined => {
                    let precision = digits.clamp(1, 21);
                    let exponent = if n == 0. {
                        0
                    } else {
                        n.abs().log10().floor() as i32
                    };
                    if exponent >= precision || exponent < -6 {
                        let p = (precision - 1) as usize;
                        let s = format!("{n:.p$e}");
                        if exponent >= 0 {
                            s.replace('e', "e+")
                        } else {
                            s
                        }
                    } else {
                        let p = (precision - exponent - 1) as usize;
                        format!("{n:.p$}")
                    }
                }
                "toString" if !arg.missing() && digits != 10 => {
                    if !(2..=36).contains(&digits) {
                        return Err(Fault::Range);
                    }
                    let mut absolute = n.abs() as u64;
                    let mut reversed = String::new();
                    loop {
                        reversed.push(
                            char::from_digit((absolute % digits as u64) as u32, digits as u32)
                                .ok_or(Fault::Range)?,
                        );
                        absolute /= digits as u64;
                        if absolute == 0 {
                            break;
                        }
                    }
                    if n < 0. {
                        reversed.push('-');
                    }
                    reversed.chars().rev().collect()
                }
                _ => values::number_string(n),
            }
        };
        Ok(self.text(&text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multilingual_selection_offsets() {
        assert_eq!(len("Ж🐏a"), 4);
        assert_eq!(range("Ж🐏a", 1, 3), "🐏");
        assert_eq!(range("Ж🐏a", 3, 6), "a");
        assert_eq!(range("abc", 8, 99), "");
        assert_eq!(relative(-4, 3), 0);
    }
}
