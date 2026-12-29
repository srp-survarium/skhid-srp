//! Per-screen language data. A translation lookup is a direct lookup
//! between interned names. The current sheet is a root, whereas controls
//! and their bound callbacks are weak and die with their screen subtree.
#![forbid(unsafe_code)]

use super::*;
use indexmap::IndexMap;
use rustc_hash::FxBuildHasher;
use ui_model::Caption;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Watch {
    key: Text,
    destination: Caption,
}

#[derive(Default)]
pub(super) struct Labels {
    current: Option<Id>,
    watches: IndexMap<Id, Watch, FxBuildHasher>,
}

impl Labels {
    pub fn trace(&self, pending: &mut Vec<V>) {
        pending.extend(self.current.map(Object));
    }

    pub fn sweep(&mut self, live: &[bool], strings: &mut [bool]) {
        self.watches.retain(|id, watch| {
            let alive = live[id.0 as usize];
            if alive {
                strings[watch.key.0 as usize] = true;
            }
            alive
        });
    }

    /// The original controls expect their fields to be ready when
    /// notified. A handler can create more controls or load new labels.
    fn ordered(&self) -> impl Iterator<Item = (Id, Watch)> + '_ {
        let watchers = self.watches.iter().map(|(&id, &watch)| (id, watch));
        watchers
            .clone()
            .filter(|(_, watch)| watch.destination != Caption::Callback)
            .chain(watchers.filter(|(_, watch)| watch.destination == Caption::Callback))
    }
}

impl Store {
    fn lookup(&self, key: Text) -> Option<V> {
        self.node(self.labels.current?)
            .fields
            .get(&key)
            .copied()
            .filter(|v| !v.missing())
    }

    fn install(&mut self, id: Id) -> Reply<Vec<(Id, Watch)>> {
        let incoming = self.node(id);
        if !matches!(incoming.body, Body::Record | Body::Dictionary { .. }) {
            return Err(Fault::Argument);
        }
        // The game can repeat the entire dictionary on a rebind. A
        // repeated dictionary must not reset tab, edit or hover state.
        if self
            .labels
            .current
            .is_some_and(|current| self.node(current).fields == incoming.fields)
        {
            return Ok(Vec::new());
        }
        self.labels.current = Some(id);
        Ok(self.labels.ordered().collect())
    }
}

impl View {
    pub(super) fn set_language(&self, data: V) -> Reply {
        if data.missing() {
            self.store.borrow_mut().labels.current = None;
            return Ok(Undefined);
        }
        let source = data.id().ok_or(Fault::Argument)?;
        let pending = self.store.borrow_mut().install(source)?;
        for (target, watch) in pending {
            self.iteration()?;
            {
                let store = self.store.borrow();
                if store.labels.current != Some(source) {
                    break;
                }
                if store.labels.watches.get(&target) != Some(&watch) {
                    continue;
                }
            }
            self.fill_caption(target, watch)?;
        }
        Ok(Undefined)
    }

    pub(super) fn watch(&self, target: V, key: V, destination: Caption) -> Reply {
        let receiver = target.id().ok_or(Fault::Target)?;
        let V::Text(key) = self.string(key) else {
            return Err(Fault::Argument);
        };
        let watch = Watch { key, destination };
        let ready = {
            let mut store = self.store.borrow_mut();
            store.labels.watches.insert(receiver, watch);
            store.labels.current.is_some()
        };
        if ready {
            self.fill_caption(receiver, watch)?;
        }
        Ok(Undefined)
    }

    fn fill_caption(&self, target: Id, watch: Watch) -> Reply<()> {
        let label = self.translated(V::Text(watch.key));
        match watch.destination {
            Caption::Button => self.set(Object(target), "label", label)?,
            Caption::Text => self.set(Object(target), "text", label)?,
            Caption::Callback => self.call(Object(target), &[label])?,
        };
        Ok(())
    }

    pub(super) fn translation(&self, key: V) -> V {
        let V::Text(id) = self.string(key) else {
            unreachable!("interned string")
        };
        let value = self.store.borrow().lookup(id);
        if let Some(value) = value {
            return self.string(value);
        }
        self.text(&format!("#{}", self.describe(key)))
    }

    pub(super) fn translate_args(&self, args: &[V]) -> Reply {
        let Some((&key, args)) = args.split_first() else {
            return Err(Fault::Argument);
        };
        let label = self.translated(key);
        if args.is_empty() {
            return Ok(label);
        }
        let text = self.label(label);
        let result = interpolate(&text, |index| args.get(index).map(|&v| self.label(v)))?;
        Ok(result.map_or(label, |s| self.text(&s)))
    }
}

/// Expand the dictionary's numbered placeholders once. A player's name
/// or a room title can itself contain a string like "%2$s". It is data.
fn interpolate(
    source: &str,
    mut argument: impl FnMut(usize) -> Option<Rc<str>>,
) -> Reply<Option<String>> {
    fn append(text: &mut String, part: &str) -> Reply<()> {
        if part.len() > MAX_STRING.saturating_sub(text.len()) {
            return Err(Fault::Limit);
        }
        text.push_str(part);
        Ok(())
    }

    let mut result = String::new();
    let mut copied = 0;
    for (offset, _) in source.match_indices('%') {
        let rest = &source[offset + 1..];
        if !matches!(rest.as_bytes().first(), Some(b'1'..=b'9')) {
            continue;
        }
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if !rest[digits..].starts_with("$s") {
            continue;
        }
        let Ok(position) = rest[..digits].parse::<usize>() else {
            continue;
        };
        let Some(value) = argument(position - 1) else {
            continue;
        };
        append(&mut result, &source[copied..offset])?;
        append(&mut result, &value)?;
        copied = offset + digits + 3;
    }
    if copied == 0 {
        return Ok(None);
    }
    append(&mut result, &source[copied..])?;
    Ok(Some(result))
}

#[cfg(test)]
mod tests {
    use super::super::store::Pass;
    use super::*;

    #[test]
    fn placeholders_reorder_and_repeat_without_interpreting_inserted_text() {
        let args = ["Гість %2$s", "Łódź"];
        let value = |i: usize| args.get(i).map(|&s| Rc::from(s));
        assert_eq!(
            interpolate("%2$s — %1$s | %2$s 100%!", value)
                .unwrap()
                .as_deref(),
            Some("Łódź — Гість %2$s | Łódź 100%!")
        );
        let missing = "%0$s %01$s %3$s %1 %1$d %18446744073709551616$s";
        assert_eq!(interpolate(missing, value), Ok(None));
        assert_eq!(
            interpolate("%%10$s%3$s %0$s %1$s", |i| Some(Rc::from(i.to_string())))
                .unwrap()
                .as_deref(),
            Some("%92 %0$s 0")
        );
        let long: Rc<str> = Rc::from("a".repeat(MAX_STRING));
        assert_eq!(
            interpolate("%1$s%1$s", |_| Some(long.clone())),
            Err(Fault::Limit)
        );
    }

    fn record(s: &mut Store) -> Id {
        s.add(Node::new("Object", Body::Record)).id().unwrap()
    }

    #[test]
    fn receivers_are_weak_and_cannot_refer_to_reused_slots() {
        let mut s = Store::default();
        let receiver = record(&mut s);
        let watch = Watch {
            key: s.intern("room"),
            destination: Caption::Button,
        };
        s.labels.watches.insert(receiver, watch);
        s.collect(Pass::Recent, vec![Object(receiver)]);
        assert_eq!(s.text(watch.key), "room");
        let labels = record(&mut s);
        let text = V::Text(s.intern("Room"));
        s.set(labels, "room", text);
        assert_eq!(s.install(labels).unwrap().len(), 1);
        s.collect(Pass::Full, vec![Object(receiver)]);
        assert!(s.live(labels));
        assert_eq!(s.lookup(watch.key), Some(text));
        let duplicate = record(&mut s);
        s.set(duplicate, "room", text);
        assert!(s.install(duplicate).unwrap().is_empty());
        s.collect(Pass::Full, vec![]);
        assert!(!s.live(receiver));
        assert!(s.labels.watches.is_empty());
        assert_eq!(s.lookup(watch.key), Some(text));
    }

    #[test]
    fn fields_precede_callbacks_and_rebinding_replaces_the_key() {
        let mut s = Store::default();
        let on_change = record(&mut s);
        let text = record(&mut s);
        let button = record(&mut s);
        for (id, destination, key) in [
            (on_change, Caption::Callback, "start"),
            (text, Caption::Text, "hint"),
            (button, Caption::Button, "go"),
            (text, Caption::Text, "moved"),
        ] {
            let key = s.intern(key);
            s.labels.watches.insert(id, Watch { key, destination });
        }
        let labels = record(&mut s);
        let ordered = s.install(labels).unwrap();
        assert_eq!(
            ordered.iter().map(|&(id, _)| id).collect::<Vec<_>>(),
            [text, button, on_change]
        );
        assert_eq!(s.text(ordered[0].1.key), "moved");
    }
}
