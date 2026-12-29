//! Memory belongs to one open view. A call may synchronously enter another
//! handler, so no reference into the store is exposed to a handler. Nodes
//! can refer to parents, child controls and bound listeners in both
//! directions. Reclaim cycles only between outermost dispatches.
use super::*;

use indexmap::IndexMap;
use rustc_hash::FxBuildHasher;

#[derive(Clone, Copy)]
pub(super) enum Callback {
    Compiled(V, Handler),
    Native(V, Name),
    Game(exchange::Binding),
}

pub(super) enum Body {
    Record,
    Event(events::Event),
    Class(Name),
    Function(Callback),
    Array(Vec<V>),
    Dictionary(Vec<(V, V)>),
    Pattern(regex::Regex, Replace),
    Bytes(Vec<u8>),
    Display(Box<Display>),
    Graphics(Id),
    Transform(Id),
    Pixels(Image),
}

#[derive(Clone, Copy)]
pub(super) enum Replace {
    First,
    All,
}

pub(super) struct Node {
    pub class: Name,
    pub body: Body,
    pub fields: IndexMap<Text, V, FxBuildHasher>,
    pub listeners: Vec<Listener>,
    // Getting a bound method twice must give the same listener identity.
    pub bound: Vec<(Name, V)>,
}

impl Node {
    pub fn new(class: Name, body: Body) -> Self {
        Self {
            class,
            body,
            fields: IndexMap::default(),
            listeners: Vec::new(),
            bound: Vec::new(),
        }
    }

    pub fn scope(&self) -> Scope {
        if let Body::Class(name) = self.body {
            Scope::Shared(name)
        } else {
            Scope::Instance(self.class)
        }
    }

    fn trace(&self, pending: &mut Vec<V>) {
        for (&key, &value) in &self.fields {
            pending.extend([V::Text(key), value]);
        }
        pending.extend(self.bound.iter().map(|&(_, callback)| callback));
        for listener in &self.listeners {
            pending.push(V::Text(listener.event));
            if !listener.weak {
                pending.push(listener.callback);
            }
        }
        match &self.body {
            Body::Function(Callback::Compiled(scope, _) | Callback::Native(scope, _)) => {
                pending.push(*scope)
            }
            Body::Array(items) => pending.extend(items),
            Body::Dictionary(entries) => {
                for &(key, value) in entries {
                    pending.extend([key, value]);
                }
            }
            Body::Display(node) => node.trace(pending),
            Body::Graphics(owner) | Body::Transform(owner) => pending.push(Object(*owner)),
            Body::Class(_)
            | Body::Function(Callback::Game(_))
            | Body::Pattern(..)
            | Body::Event(_)
            | Body::Record
            | Body::Bytes(_)
            | Body::Pixels(_) => {}
        }
    }
}

struct Slots<T> {
    entries: Vec<Option<T>>,
    free: Vec<u32>,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            free: Vec::new(),
        }
    }
}

impl<T> Slots<T> {
    fn insert(&mut self, item: T) -> u32 {
        if let Some(slot) = self.free.pop() {
            self.entries[slot as usize] = Some(item);
            slot
        } else {
            let slot = self.entries.len() as u32;
            self.entries.push(Some(item));
            slot
        }
    }

    fn sweep(&mut self, marked: &[bool], mut drop: impl FnMut(T)) {
        for (i, slot) in self.entries.iter_mut().enumerate() {
            if !marked[i]
                && let Some(item) = slot.take()
            {
                self.free.push(i as u32);
                drop(item);
            }
        }
    }

    #[cfg(test)]
    fn live(&self) -> usize {
        self.entries.len() - self.free.len()
    }
}

#[derive(Default)]
pub(super) struct Store {
    objects: Slots<Box<Node>>,
    strings: Slots<Rc<str>>,
    symbols: FxHashMap<Rc<str>, Text>,
    pub classes: FxHashMap<Name, V>,
    pub patterns: FxHashMap<(Name, Name), V>,
    pub allocations: usize,
}

impl Store {
    pub fn intern(&mut self, s: &str) -> Text {
        if let Some(&symbol) = self.symbols.get(s) {
            return symbol;
        }
        let text: Rc<str> = s.into();
        let symbol = Text(self.strings.insert(Rc::clone(&text)));
        self.symbols.insert(text, symbol);
        self.allocations += 1;
        symbol
    }

    pub fn symbol(&self, s: &str) -> Option<Text> {
        self.symbols.get(s).copied()
    }

    pub fn text(&self, id: Text) -> &str {
        self.strings.entries[id.0 as usize]
            .as_deref()
            .expect("live text")
    }

    pub fn string(&self, id: Text) -> Rc<str> {
        Rc::clone(
            self.strings.entries[id.0 as usize]
                .as_ref()
                .expect("live text"),
        )
    }

    pub fn add(&mut self, node: Node) -> V {
        self.allocations += 1;
        Object(Id(self.objects.insert(Box::new(node))))
    }

    pub fn live(&self, id: Id) -> bool {
        self.objects.entries[id.0 as usize].is_some()
    }

    pub fn node(&self, id: Id) -> &Node {
        self.objects.entries[id.0 as usize]
            .as_deref()
            .expect("live control")
    }

    pub fn node_mut(&mut self, id: Id) -> &mut Node {
        self.objects.entries[id.0 as usize]
            .as_deref_mut()
            .expect("live control")
    }

    pub fn field(&self, id: Id, name: &str) -> Option<V> {
        self.node(id).fields.get(&self.symbol(name)?).copied()
    }

    pub fn set(&mut self, id: Id, name: &str, value: V) {
        let key = self.intern(name);
        self.node_mut(id).fields.insert(key, value);
    }

    #[cfg(test)]
    pub fn usage(&self) -> (usize, usize) {
        (self.objects.live(), self.strings.live())
    }

    pub fn collect(&mut self, mut pending: Vec<V>) {
        let mut objects = vec![false; self.objects.entries.len()];
        let mut strings = vec![false; self.strings.entries.len()];
        pending.extend(self.classes.values());
        pending.extend(self.patterns.values());
        while let Some(value) = pending.pop() {
            match value {
                Object(id) => {
                    let seen = &mut objects[id.0 as usize];
                    if !*seen {
                        *seen = true;
                        self.node(id).trace(&mut pending);
                    }
                }
                V::Text(text) => strings[text.0 as usize] = true,
                _ => {}
            }
        }
        self.objects.sweep(&objects, drop);
        for node in self.objects.entries.iter_mut().flatten() {
            node.listeners
                .retain(|l| !l.weak || l.callback.id().is_some_and(|id| objects[id.0 as usize]));
        }
        self.strings.sweep(&strings, |s| {
            self.symbols.remove(&s);
        });
        self.allocations = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detached_cycles_die_and_slot_reuse_does_not_restore_fields() {
        let mut store = Store::default();
        let a = store.add(Node::new("Array", Body::Array(vec![])));
        let b = store.add(Node::new("Object", Body::Record));
        store.set(a.id().unwrap(), "value", b);
        store.set(b.id().unwrap(), "owner", a);
        store.collect(vec![b]);
        assert_eq!(store.usage(), (2, 2));
        store.collect(vec![]);
        assert_eq!(store.usage(), (0, 0));
        let c = store.add(Node::new("Object", Body::Record));
        assert_eq!(store.field(c.id().unwrap(), "owner"), None);
    }
}
