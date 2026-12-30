//! Memory belongs to one open view. A call may synchronously enter another
//! handler, so no reference into the store is exposed to a handler. Nodes
//! can refer to parents, child controls and bound listeners in both
//! directions. Reclaim cycles only between outermost dispatches.
use super::*;

use indexmap::IndexMap;
use rustc_hash::FxBuildHasher;
use ui_model::Controller;

#[derive(Clone, Copy)]
pub(super) enum Callback {
    Compiled(V, Handler),
    Native(V, Name),
    Game(exchange::Binding),
}

/// A translation or hint registered against a control must not keep an
/// entire detached tab alive. Ordinary dictionaries retain their keys.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Keys {
    Strong,
    Weak,
}

pub(super) enum Body {
    Record,
    Event(events::Event),
    Class(Name),
    Function(Callback),
    Array(Vec<V>),
    // Only object keys have identity. Scalar keys share the node's
    // named fields, including when a numeric id is read back as text.
    Dictionary {
        keys: Keys,
        entries: IndexMap<Id, V, FxBuildHasher>,
    },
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

// Nodes survive until a full trace or belong to the current batch. Changes
// to an older node can make a new value reachable, including through a key,
// bound method or child. Remember the owner on the first mutable borrow.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Age {
    New,
    Stable,
    Changed,
}

pub(super) struct Node {
    age: Age,
    pub class: Name,
    pub body: Body,
    controller: Option<Rc<Controller>>,
    pub fields: IndexMap<Text, V, FxBuildHasher>,
    pub listeners: Vec<Listener>,
    // Getting a bound method twice must give the same listener identity.
    pub bound: Vec<(Name, V)>,
}

impl Node {
    pub fn new(class: Name, body: Body) -> Self {
        Self {
            age: Age::New,
            class,
            body,
            controller: None,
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

    fn trace(&self, pending: &mut Vec<V>, marked: &[bool], waiters: &mut FxHashMap<Id, Vec<V>>) {
        if let Some(state) = &self.controller {
            state.trace(pending);
        }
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
            Body::Dictionary {
                keys: Keys::Strong,
                entries,
            } => {
                for (&key, &value) in entries {
                    pending.extend([Object(key), value]);
                }
            }
            Body::Dictionary {
                keys: Keys::Weak,
                entries,
            } => {
                for (&key, &value) in entries {
                    if !matches!(value, V::Object(_) | V::Text(_)) {
                        continue;
                    }
                    // Trace the value only if another path keeps this
                    // key alive. This also handles a value -> key cycle.
                    if marked[key.0 as usize] {
                        pending.push(value);
                    } else {
                        waiters.entry(key).or_default().push(value);
                    }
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
    recent: Vec<usize>,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            free: Vec::new(),
            recent: Vec::new(),
        }
    }
}

impl<T> Slots<T> {
    fn insert(&mut self, item: T) -> u32 {
        let id = if let Some(slot) = self.free.pop() {
            self.entries[slot as usize] = Some(item);
            slot
        } else {
            let slot = self.entries.len() as u32;
            self.entries.push(Some(item));
            slot
        };
        self.recent.push(id as usize);
        id
    }

    fn marks(&self, pass: Pass) -> Vec<bool> {
        let mut marks = vec![pass == Pass::Recent; self.entries.len()];
        if pass == Pass::Recent {
            for &slot in &self.recent {
                marks[slot] = false;
            }
        }
        marks
    }

    fn sweep(&mut self, pass: Pass, marked: &[bool], mut drop: impl FnMut(T)) {
        let mut keep = |&slot: &usize| {
            if !marked[slot]
                && let Some(item) = self.entries[slot].take()
            {
                self.free.push(slot as u32);
                drop(item);
            }
            marked[slot]
        };
        match pass {
            Pass::Recent => self.recent.retain(keep),
            Pass::Full => {
                for slot in 0..marked.len() {
                    keep(&slot);
                }
                self.recent.clear();
            }
        }
    }

    #[cfg(test)]
    fn live(&self) -> usize {
        self.entries.len() - self.free.len()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Pass {
    Full,
    Recent,
}

#[derive(Default)]
pub(super) struct Store {
    pub labels: labels::Labels,
    objects: Slots<Box<Node>>,
    strings: Slots<Rc<str>>,
    symbols: FxHashMap<Rc<str>, Text>,
    pub classes: FxHashMap<Name, V>,
    pub patterns: FxHashMap<(Name, Name), V>,
    changed: Vec<usize>,
    since_full: usize,
    allocations: usize,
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
        let slot = id.0 as usize;
        let node = self.objects.entries[slot]
            .as_deref_mut()
            .expect("live control");
        if node.age == Age::Stable {
            self.changed.push(slot);
            node.age = Age::Changed;
        }
        node
    }

    /// A transition can retain a new object (e.g. a pocket item) on an
    /// already stable panel. Always register the owner with this batch.
    pub fn controller(&mut self, id: Id, library: &Library) -> Reply<Rc<Controller>> {
        let node = self.node_mut(id);
        if let Some(controller) = &node.controller {
            return Ok(Rc::clone(controller));
        }
        // Skinned controls can inherit their controller from the base
        // class. Resolve it once, at the first state transition.
        let mut class = node.class;
        let controller = loop {
            if let Some(state) = Controller::attach(class) {
                break state;
            }
            class = library.panel(class).ok_or(Fault::Target)?.base;
        };
        node.controller = Some(Rc::clone(&controller));
        Ok(controller)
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

    // Bound a normal pass to a small batch of transient shapes and input
    // events. A scene change can also retire old objects. Do a full trace
    // when the live batch grows, and periodically even for a steady scene.
    pub fn due(&self) -> Option<Pass> {
        const BATCH: usize = 1024;
        if self.allocations < BATCH {
            return None;
        }
        let touched = self.objects.recent.len() + self.strings.recent.len() + self.changed.len();
        if self.since_full + self.allocations >= 128 * BATCH || touched >= 4 * BATCH {
            Some(Pass::Full)
        } else {
            Some(Pass::Recent)
        }
    }

    pub fn collect(&mut self, pass: Pass, mut pending: Vec<V>) {
        let mut objects = self.objects.marks(pass);
        let mut strings = self.strings.marks(pass);
        let mut waiters = FxHashMap::default();
        if pass == Pass::Recent {
            for &slot in &self.changed {
                self.objects.entries[slot]
                    .as_ref()
                    .expect("changed control")
                    .trace(&mut pending, &objects, &mut waiters);
            }
        }
        self.labels.trace(&mut pending);
        pending.extend(self.classes.values());
        pending.extend(self.patterns.values());
        while let Some(value) = pending.pop() {
            match value {
                Object(id) => {
                    let seen = &mut objects[id.0 as usize];
                    if !*seen {
                        *seen = true;
                        if !waiters.is_empty()
                            && let Some(values) = waiters.remove(&id)
                        {
                            pending.extend(values);
                        }
                        self.node(id).trace(&mut pending, &objects, &mut waiters);
                    }
                }
                V::Text(text) => strings[text.0 as usize] = true,
                _ => {}
            }
        }
        self.labels.sweep(&objects, &mut strings);
        self.objects.sweep(pass, &objects, drop);

        // Remove weak callbacks and keys before the slot can be reused.
        // Any stable owner with a new reference is in the changed batch.
        let unlink = |node: &mut Node| {
            if let Body::Dictionary {
                keys: Keys::Weak,
                entries,
            } = &mut node.body
            {
                entries.retain(|key, _| objects[key.0 as usize]);
            }
            node.listeners
                .retain(|l| !l.weak || l.callback.id().is_some_and(|id| objects[id.0 as usize]));
        };
        match pass {
            Pass::Full => {
                for node in self.objects.entries.iter_mut().flatten() {
                    node.age = Age::Stable;
                    unlink(node);
                }
                self.changed.clear();
                self.since_full = 0;
            }
            Pass::Recent => {
                for &slot in self.objects.recent.iter().chain(&self.changed) {
                    unlink(
                        self.objects.entries[slot]
                            .as_deref_mut()
                            .expect("retained control"),
                    );
                }
                self.since_full += self.allocations;
            }
        }
        self.strings.sweep(pass, &strings, |s| {
            self.symbols.remove(&s);
        });
        self.allocations = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionaries_retain_object_keys_by_identity_until_removed() {
        let mut store = Store::default();
        let first = store.add(Node::new("Object", Body::Record)).id().unwrap();
        let second = store.add(Node::new("Object", Body::Record)).id().unwrap();
        let mut keys = IndexMap::default();
        keys.insert(first, Object(second));
        keys.insert(second, Object(first));
        let map = store.add(Node::new(
            "Dictionary",
            Body::Dictionary {
                keys: Keys::Strong,
                entries: keys,
            },
        ));
        store.collect(Pass::Full, vec![map]);
        assert_eq!(store.usage(), (3, 0));
        let Body::Dictionary { entries, .. } = &mut store.node_mut(map.id().unwrap()).body else {
            unreachable!();
        };
        assert_eq!(entries.shift_remove(&first), Some(Object(second)));
        assert_eq!(entries.shift_remove(&second), Some(Object(first)));
        store.collect(Pass::Full, vec![map]);
        assert_eq!(store.usage(), (1, 0));
    }

    #[test]
    fn stable_panel_keeps_new_items_until_the_panel_closes() {
        use ui_model::{
            kit::{Contents, Event, Gear, Index, Selection},
            slots::Slot,
        };
        let mut store = Store::default();
        let library = Library::new(Movie::Hud);
        let panel = store.add(Node::new(Controller::KIT, Body::Record));
        let owner = panel.id().unwrap();
        store
            .controller(owner, &library)
            .unwrap()
            .kit(Event::Hide)
            .unwrap();
        store.collect(Pass::Full, vec![panel]);
        let item = store.add(Node::new("Item", Body::Record)).id().unwrap();
        let mut gear = Gear {
            occupied: [false; Slot::BINDINGS.len()],
            pockets: [None; Slot::POCKETS.len()],
            first_quick: 0,
        };
        gear.pockets[0] = Some(item);
        let selected = Selection {
            index: Index::First,
            gear,
            contents: Contents::new(1, 0),
        };
        store
            .controller(owner, &library)
            .unwrap()
            .kit(Event::Show(selected))
            .unwrap();
        store.collect(Pass::Recent, vec![panel]);
        assert!(store.live(item));
        store
            .controller(owner, &library)
            .unwrap()
            .kit(Event::Hide)
            .unwrap();
        store.collect(Pass::Recent, vec![panel]);
        assert!(!store.live(item));
        store.collect(Pass::Full, vec![]);
        assert_eq!(store.usage(), (0, 0));
    }

    #[test]
    fn weak_labels_release_their_key_before_its_node_can_be_reused() {
        let mut store = Store::default();
        let labels = store.add(Node::new(
            "Dictionary",
            Body::Dictionary {
                keys: Keys::Weak,
                entries: IndexMap::default(),
            },
        ));
        let map = labels.id().unwrap();
        store.collect(Pass::Full, vec![labels]);
        let text = store.intern("language title");
        let field = store.add(Node::new("TextField", Body::Record));
        let id = field.id().unwrap();
        let Body::Dictionary { entries, .. } = &mut store.node_mut(map).body else {
            unreachable!()
        };
        entries.insert(id, V::Text(text));
        store.collect(Pass::Recent, vec![field, labels]);
        assert_eq!(store.usage(), (2, 1));
        assert_eq!(store.text(text), "language title");
        store.collect(Pass::Recent, vec![labels]);
        assert_eq!(store.usage(), (1, 0));
        let replacement = store.add(Node::new("Button", Body::Record));
        assert_eq!(replacement, field);
        let Body::Dictionary { entries, .. } = &store.node(map).body else {
            unreachable!()
        };
        assert!(entries.is_empty());
    }

    #[test]
    fn weak_maps_follow_live_chains_and_drop_cycles_without_an_owner() {
        let mut store = Store::default();
        let first = store.add(Node::new("Field", Body::Record));
        let second = store.add(Node::new("Button", Body::Record));
        let third = store.add(Node::new("Label", Body::Record));
        store.set(third.id().unwrap(), "owner", first);
        let mut entries = IndexMap::default();
        entries.insert(first.id().unwrap(), second);
        entries.insert(second.id().unwrap(), third);
        let map = store.add(Node::new(
            "Dictionary",
            Body::Dictionary {
                keys: Keys::Weak,
                entries,
            },
        ));
        for roots in [vec![first, map], vec![map, first]] {
            store.collect(Pass::Full, roots);
            assert_eq!(store.usage(), (4, 1));
        }
        store.collect(Pass::Full, vec![map]);
        assert_eq!(store.usage(), (1, 0));
    }

    #[test]
    fn detached_cycles_die_and_slot_reuse_does_not_restore_fields() {
        let mut store = Store::default();
        let a = store.add(Node::new("Array", Body::Array(vec![])));
        let b = store.add(Node::new("Object", Body::Record));
        store.set(a.id().unwrap(), "value", b);
        store.set(b.id().unwrap(), "owner", a);
        store.collect(Pass::Full, vec![b]);
        assert_eq!(store.usage(), (2, 2));
        store.collect(Pass::Full, vec![]);
        assert_eq!(store.usage(), (0, 0));
        let c = store.add(Node::new("Object", Body::Record));
        assert_eq!(store.field(c.id().unwrap(), "owner"), None);
    }

    #[test]
    fn only_mutating_an_old_owner_can_retain_a_young_cycle() {
        let mut store = Store::default();
        let parent = store.add(Node::new("Container", Body::Record));
        let owner = parent.id().unwrap();
        store.collect(Pass::Full, vec![parent]);
        let text = store.intern("Test");
        let array = store.add(Node::new("Array", Body::Array(vec![V::Text(text)])));
        let object = store.add(Node::new(
            "Map",
            Body::Dictionary {
                keys: Keys::Strong,
                entries: Default::default(),
            },
        ));
        store.set(object.id().unwrap(), "caption", array);
        store.set(array.id().unwrap(), "map", object);
        store.set(owner, "data", object);
        store.set(owner, "data", object);
        assert_eq!(store.changed.len(), 1);
        for _ in 0..3 {
            store.collect(Pass::Recent, vec![parent]);
            assert_eq!(store.usage(), (3, 4));
            assert_eq!(store.field(owner, "data"), Some(object));
            assert_eq!(store.text(text), "Test");
        }
        store.set(owner, "data", Null);
        store.collect(Pass::Recent, vec![parent]);
        assert_eq!(store.usage(), (1, 1));
        assert_eq!(store.symbol("caption"), None);
        let replacement = store.intern("next");
        store.set(owner, "data", V::Text(replacement));
        store.collect(Pass::Full, vec![parent]);
        assert_eq!(store.usage(), (1, 2));
        assert_eq!(store.text(replacement), "next");
        assert!(store.changed.is_empty());
    }

    #[test]
    fn steady_churn_schedules_a_full_pass_even_with_no_survivors() {
        let mut store = Store::default();
        let retired = store.add(Node::new("Panel", Body::Record));
        store.collect(Pass::Full, vec![retired]);
        let mut recent = 0;
        for _ in 0..200_000 {
            store.add(Node::new("Event", Body::Record));
            if let Some(pass) = store.due() {
                store.collect(pass, vec![]);
                if pass == Pass::Full {
                    break;
                }
                recent += 1;
                assert_eq!(store.usage(), (1, 0));
            }
        }
        assert!(recent > 0);
        assert_eq!(store.usage(), (0, 0));
    }
}
