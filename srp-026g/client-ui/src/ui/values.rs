//! Conversion at the widget boundaries. The settings pages in particular
//! compare numbers received as strings with numeric control values.
use super::*;

pub(super) fn numeric(s: &str) -> f64 {
    let s = s.trim();
    if s.is_empty() {
        0.
    } else if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).map_or(f64::NAN, |n| n as f64)
    } else {
        s.parse().unwrap_or(f64::NAN)
    }
}

pub(super) fn number_string(n: f64) -> String {
    if n == 0. {
        "0".into()
    } else if n.is_infinite() {
        if n.is_sign_positive() {
            "Infinity"
        } else {
            "-Infinity"
        }
        .into()
    } else if n.abs() >= 1e21 {
        format!("{n:e}").replace('e', "e+")
    } else if n.abs() < 1e-6 {
        format!("{n:e}")
    } else {
        n.to_string()
    }
}

impl View {
    pub(in crate::ui) fn to_number(&self, value: V) -> f64 {
        match value {
            Undefined => f64::NAN,
            Null => 0.,
            Flag(flag) => f64::from(flag),
            Number(n) => n,
            V::Text(s) => numeric(self.store.borrow().text(s)),
            Object(_) => numeric(&self.describe(value)),
        }
    }

    pub(in crate::ui) fn to_bool(&self, value: V) -> bool {
        match value {
            Undefined | Null => false,
            Flag(flag) => flag,
            Number(n) => n != 0. && !n.is_nan(),
            V::Text(s) => !self.store.borrow().text(s).is_empty(),
            Object(_) => true,
        }
    }

    pub(in crate::ui) fn describe(&self, value: V) -> Rc<str> {
        self.describe_at(value, 0)
    }

    fn describe_at(&self, value: V, depth: u8) -> Rc<str> {
        match value {
            Undefined => "undefined".into(),
            Null => "null".into(),
            Flag(false) => "false".into(),
            Flag(true) => "true".into(),
            Number(n) => number_string(n).into(),
            V::Text(s) => self.store.borrow().string(s),
            Object(_) if depth >= 16 => "".into(),
            Object(id) => {
                let store = self.store.borrow();
                let node = store.node(id);
                match &node.body {
                    Body::Class(name) => format!("[class {}]", simple(name)).into(),
                    Body::Function(_) => "function Function() {}".into(),
                    Body::Array(items) => {
                        let mut text = String::new();
                        for (i, &item) in items.iter().enumerate() {
                            if i > 0 {
                                text.push(',');
                            }
                            if !item.missing() {
                                text.push_str(&self.describe_at(item, depth + 1));
                            }
                            if text.len() > MAX_STRING {
                                break;
                            }
                        }
                        text.into()
                    }
                    Body::Bytes(bytes) => String::from_utf8_lossy(bytes).into(),
                    _ => format!("[object {}]", simple(node.class)).into(),
                }
            }
        }
    }

    pub(in crate::ui) fn typed(&self, value: V, kind: Kind) -> V {
        match kind {
            Kind::Any => value,
            Kind::Reference if value == Undefined => Null,
            Kind::Reference => value,
            Kind::String if value.missing() => Null,
            Kind::String => self.string(value),
            Kind::Number => Number(self.number(value)),
            Kind::Int => Number(f64::from(self.int(value))),
            Kind::Uint => Number(f64::from(self.int(value) as u32)),
            Kind::Boolean => Flag(self.truth(value)),
        }
    }

    pub(in crate::ui) fn primitive(&self, value: V) -> V {
        if matches!(value, Object(_)) {
            self.string(value)
        } else {
            value
        }
    }

    pub(in crate::ui) fn sum(&self, a: V, b: V) -> V {
        if let (Number(a), Number(b)) = (a, b) {
            return Number(a + b);
        }
        let (a, b) = (self.primitive(a), self.primitive(b));
        if matches!(a, V::Text(_)) || matches!(b, V::Text(_)) {
            let (left, right) = (self.describe(a), self.describe(b));
            if left.len() + right.len() > MAX_STRING {
                self.exhaust();
                return Undefined;
            }
            let mut s = String::with_capacity(left.len() + right.len());
            s.push_str(&left);
            s.push_str(&right);
            self.text(&s)
        } else {
            Number(self.number(a) + self.number(b))
        }
    }

    pub(in crate::ui) fn equal(&self, a: V, b: V) -> bool {
        match (a, b) {
            (V::Text(_), V::Text(_)) | (Object(_), Object(_)) => a == b,
            _ if a.missing() || b.missing() => a.missing() && b.missing(),
            (Object(_), V::Text(_)) | (V::Text(_), Object(_)) => {
                self.describe(a) == self.describe(b)
            }
            _ => self.number(a) == self.number(b),
        }
    }

    pub(in crate::ui) fn ordering(&self, a: V, b: V, comparison: Comparison) -> bool {
        use std::cmp::Ordering::*;
        let order = match (self.primitive(a), self.primitive(b)) {
            (V::Text(a), V::Text(b)) => {
                let store = self.store.borrow();
                Some(
                    store
                        .text(a)
                        .encode_utf16()
                        .cmp(store.text(b).encode_utf16()),
                )
            }
            (a, b) => self.number(a).partial_cmp(&self.number(b)),
        };
        match comparison {
            Comparison::Less => order == Some(Less),
            Comparison::Greater => order == Some(Greater),
            Comparison::LessEqual => matches!(order, Some(Less | Equal)),
            Comparison::GreaterEqual => matches!(order, Some(Greater | Equal)),
        }
    }

    pub(in crate::ui) fn class_of(&self, value: V) -> Name {
        match value {
            Undefined => "void",
            Null => "null",
            Flag(_) => "Boolean",
            V::Text(_) => "String",
            Number(_) => "Number",
            Object(id) => self.store.borrow().node(id).class,
        }
    }

    pub(in crate::ui) fn is_class(&self, value: V, class: Name) -> bool {
        match (value, class) {
            (Undefined | Null, _) => false,
            (Number(n), "int") => f64::from(n as i32) == n,
            (Number(n), "uint") => f64::from(n as u32) == n,
            _ => self.library.inherits(self.class_of(value), class),
        }
    }

    pub(in crate::ui) fn category(&self, value: V) -> V {
        self.text(match self.class_of(value) {
            "void" => "undefined",
            "Number" => "number",
            "Boolean" => "boolean",
            "String" => "string",
            "Function" => "function",
            _ => "object",
        })
    }

    pub(in crate::ui) fn class_name(&self, class: V) -> Option<Name> {
        if let Scope::Shared(name) = self.scope(class) {
            Some(name)
        } else {
            None
        }
    }

    pub(in crate::ui) fn scope(&self, target: V) -> Scope {
        if let Object(id) = target {
            self.store.borrow().node(id).scope()
        } else {
            Scope::Instance(self.class_of(target))
        }
    }
}

pub(super) fn simple(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels_use_display_number_formatting() {
        assert_eq!(number_string(-0.), "0");
        assert_eq!(number_string(1e-7), "1e-7");
        assert_eq!(number_string(1e21), "1e+21");
        assert_eq!(number_string(1e-6), "0.000001");
        assert_eq!(numeric("  0xff "), 255.);
        assert!(numeric("three").is_nan());
    }
}
