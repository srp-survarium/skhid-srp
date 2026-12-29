//! Event flow is captured at dispatch. A listener can reparent its target,
//! remove another listener or send a second event synchronously. Snapshot
//! one phase at a time and release the store before invoking user code.
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

static FAILURES: AtomicUsize = AtomicUsize::new(0);

/// Number of uncaught listener, timeline and timer failures across all UI
/// threads. Used by mounted integration tests, with no user data retained.
pub fn unhandled_errors() -> usize {
    FAILURES.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Flow {
    Continue,
    Stop,
    Immediate,
}

#[derive(Clone, Copy)]
pub(super) struct Event {
    flow: Flow,
    prevented: bool,
}

impl Default for Event {
    fn default() -> Self {
        Self {
            flow: Flow::Continue,
            prevented: false,
        }
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Phase {
    Capture,
    Target,
    Bubble,
}

impl Phase {
    fn number(self) -> f64 {
        match self {
            Self::Capture => 1.,
            Self::Target => 2.,
            Self::Bubble => 3.,
        }
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Direction {
    Capture,
    Outward,
}

#[derive(Clone, Copy)]
pub(super) struct Listener {
    pub event: Text,
    pub callback: V,
    direction: Direction,
    priority: i32,
    pub weak: bool,
}

#[derive(Default)]
pub(super) struct Broadcasts(RefCell<FxHashMap<Name, Vec<Id>>>);

impl Broadcasts {
    pub(in crate::ui) fn retain(&self, live: impl Fn(Id) -> bool) {
        for listeners in self.0.borrow_mut().values_mut() {
            listeners.retain(|&id| live(id));
        }
    }

    fn key(name: &str) -> Option<Name> {
        [
            "enterFrame",
            "frameConstructed",
            "exitFrame",
            "render",
            "activate",
            "deactivate",
        ]
        .into_iter()
        .find(|&s| s == name)
    }
}

impl View {
    pub(in crate::ui) fn callback_result(&self, result: Reply) -> Reply<()> {
        if let Err(fault) = result {
            FAILURES.fetch_add(1, Ordering::Relaxed);
            if self.diagnostics {
                eprintln!("ui {:?} unhandled {fault:?}", self.movie);
            }
            #[cfg(windows)]
            crate::trace::fault(self.movie, fault);
            if fault.fatal() {
                return Err(fault);
            }
        }
        Ok(())
    }

    fn listener(&self, id: Id, event: Text, args: &[V], add: bool) -> Reply {
        let callback = arg(args, 1);
        if !self.is_class(callback, "Function") {
            return Err(Fault::Argument);
        }
        let direction = if self.truth(arg(args, 2)) {
            Direction::Capture
        } else {
            Direction::Outward
        };
        let priority = self.int(arg(args, 3));
        let weak = self.truth(arg(args, 4));
        let mut store = self.store.borrow_mut();
        let broadcast = Broadcasts::key(store.text(event));
        let list = &mut store.node_mut(id).listeners;
        let found = list
            .iter()
            .position(|l| l.event == event && l.callback == callback && l.direction == direction);
        if add && found.is_none() {
            let at = list.partition_point(|l| l.priority >= priority);
            list.insert(
                at,
                Listener {
                    event,
                    callback,
                    direction,
                    priority,
                    weak,
                },
            );
            if let Some(key) = broadcast {
                let mut all = self.broadcasts.0.borrow_mut();
                let ids = all.entry(key).or_default();
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        } else if !add && let Some(at) = found {
            list.remove(at);
            if let Some(key) = broadcast
                && !list.iter().any(|l| l.event == event)
                && let Some(list) = self.broadcasts.0.borrow_mut().get_mut(key)
            {
                list.retain(|&target| target != id);
            }
        }
        Ok(Undefined)
    }

    pub(in crate::ui) fn listen_method(&self, object: V, method: Name, args: &[V]) -> Reply {
        let id = object.id().ok_or(Fault::Target)?;
        if method == "dispatchEvent" {
            return Ok(Flag(self.emit(id, arg(args, 0))?));
        }
        let V::Text(event) = self.string(arg(args, 0)) else {
            return Err(Fault::Argument);
        };
        match method {
            "addEventListener" | "removeEventListener" => {
                self.listener(id, event, args, method == "addEventListener")
            }
            "hasEventListener" | "willTrigger" => {
                let mut current = Some(id);
                while let Some(node) = current {
                    if self
                        .store
                        .borrow()
                        .node(node)
                        .listeners
                        .iter()
                        .any(|l| l.event == event)
                    {
                        return Ok(Flag(true));
                    }
                    current = if method == "willTrigger" {
                        self.parent(node)
                    } else {
                        None
                    };
                }
                Ok(Flag(false))
            }
            _ => Err(Fault::UnknownMethod),
        }
    }

    pub(in crate::ui) fn event_method(&self, event: V, method: Name, args: &[V]) -> Reply {
        let id = event.id().ok_or(Fault::Target)?;
        match method {
            "clone" => return self.duplicate_event(event),
            "formatToString" => return Ok(self.string(arg(args, 0))),
            "updateAfterEvent" => return Ok(Undefined),
            _ => {}
        }
        let cancelable = self.truth(self.field(event, "cancelable").unwrap_or_default());
        let mut store = self.store.borrow_mut();
        let Body::Event(state) = &mut store.node_mut(id).body else {
            return Err(Fault::Target);
        };
        match method {
            "preventDefault" => {
                if cancelable {
                    state.prevented = true;
                }
            }
            "isDefaultPrevented" => return Ok(Flag(state.prevented)),
            "stopPropagation" => {
                if state.flow == Flow::Continue {
                    state.flow = Flow::Stop;
                }
            }
            "stopImmediatePropagation" => state.flow = Flow::Immediate,
            _ => return Err(Fault::UnknownMethod),
        }
        Ok(Undefined)
    }

    fn duplicate_event(&self, event: V) -> Reply {
        let id = event.id().ok_or(Fault::Target)?;
        let mut store = self.store.borrow_mut();
        let original = store.node(id);
        let mut node = Node::new(original.class, Body::Event(Event::default()));
        node.fields = original.fields.clone();
        let copy = store.add(node);
        store.set(copy.id().unwrap(), "target", Null);
        Ok(copy)
    }

    pub(in crate::ui) fn event(
        &self,
        class: Name,
        kind: &str,
        bubbles: bool,
        cancelable: bool,
    ) -> V {
        let kind = self.text(kind);
        let mut store = self.store.borrow_mut();
        let mut node = Node::new(class, Body::Event(Event::default()));
        for (key, value) in [
            ("type", kind),
            ("bubbles", Flag(bubbles)),
            ("cancelable", Flag(cancelable)),
            ("target", Null),
            ("currentTarget", Null),
            ("eventPhase", Number(2.)),
        ] {
            node.fields.insert(store.intern(key), value);
        }
        store.add(node)
    }

    fn status(&self, event: Id) -> Reply<Event> {
        match self.store.borrow().node(event).body {
            Body::Event(state) => Ok(state),
            _ => Err(Fault::Argument),
        }
    }

    fn phase(&self, target: Id, kind: Text, event: Id, phase: Phase) -> Reply<Flow> {
        let direction = if phase == Phase::Capture {
            Direction::Capture
        } else {
            Direction::Outward
        };
        let handlers: Vec<_> = self
            .store
            .borrow()
            .node(target)
            .listeners
            .iter()
            .filter(|l| l.event == kind && l.direction == direction)
            .map(|l| l.callback)
            .collect();
        if handlers.is_empty() {
            return Ok(Flow::Continue);
        }
        let current = self
            .field(Object(target), "$dispatcher")
            .unwrap_or(Object(target));
        self.write_field(Object(event), "currentTarget", current)?;
        self.write_field(Object(event), "eventPhase", Number(phase.number()))?;
        for callback in handlers {
            let active = self
                .store
                .borrow()
                .node(target)
                .listeners
                .iter()
                .any(|l| l.event == kind && l.direction == direction && l.callback == callback);
            if !active {
                continue;
            }
            let result = self.call(callback, &[Object(event)]);
            if self.diagnostics && result.is_err() {
                eprintln!(
                    "ui {:?} event on {} at {}",
                    self.movie,
                    self.class_of(Object(target)),
                    phase.number()
                );
            }
            self.callback_result(result)?;
            if self.status(event)?.flow == Flow::Immediate {
                break;
            }
        }
        Ok(self.status(event)?.flow)
    }

    pub(in crate::ui) fn emit(&self, target: Id, event: V) -> Reply<bool> {
        let event = if !self.field(event, "target").unwrap_or_default().missing() {
            self.duplicate_event(event)?
        } else {
            event
        };
        let id = event.id().ok_or(Fault::Argument)?;
        let Some(V::Text(kind)) = self.field(event, "type") else {
            return Err(Fault::Argument);
        };
        let bubbles = self.truth(self.field(event, "bubbles").unwrap_or_default());
        let current = self
            .field(Object(target), "$dispatcher")
            .unwrap_or(Object(target));
        self.write_field(event, "target", current)?;
        // A non-bubbling event still visits capture listeners on its way
        // down. For example, the key-binding prompt listens above a row.
        let ancestors = self.ancestors(target);
        for &parent in ancestors.iter().rev() {
            if self.phase(parent, kind, id, Phase::Capture)? != Flow::Continue {
                return Ok(!self.status(id)?.prevented);
            }
        }
        if self.phase(target, kind, id, Phase::Target)? == Flow::Continue && bubbles {
            for parent in ancestors {
                if self.phase(parent, kind, id, Phase::Bubble)? != Flow::Continue {
                    break;
                }
            }
        }
        Ok(!self.status(id)?.prevented)
    }

    pub(in crate::ui) fn notify(&self, id: Id, kind: Name, bubbles: bool) -> Reply<()> {
        // A looping timeline can replace hundreds of shapes per tick.
        // Don't allocate a full event for each added/removed shape unless
        // its dispatch path contains a listener that can observe it.
        {
            let store = self.store.borrow();
            let Some(name) = store.symbol(kind) else {
                return Ok(());
            };
            let mut at = id;
            loop {
                if store.node(at).listeners.iter().any(|listener| {
                    listener.event == name
                        && if at == id {
                            listener.direction == Direction::Outward
                        } else {
                            bubbles || listener.direction == Direction::Capture
                        }
                }) {
                    break;
                }
                let Some(parent) = self.parent(at) else {
                    return Ok(());
                };
                at = parent;
            }
        }
        self.emit(id, self.event("Event", kind, bubbles, false))?;
        Ok(())
    }

    pub(in crate::ui) fn listens(&self, id: Id, kind: Name) -> bool {
        let store = self.store.borrow();
        store
            .symbol(kind)
            .is_some_and(|event| store.node(id).listeners.iter().any(|l| l.event == event))
    }

    pub(in crate::ui) fn broadcast(&self, name: Name) -> Reply<()> {
        let Some(ids) = self.broadcasts.0.borrow().get(name).cloned() else {
            return Ok(());
        };
        // Broadcast events are delivered to subscribers directly. They
        // have neither a capture pass nor a bubbling pass.
        for id in ids {
            if self.listens(id, name) {
                let event = self.event("Event", name, false, false);
                self.write_field(event, "target", Object(id))?;
                let kind = self.store.borrow().symbol(name).ok_or(Fault::Argument)?;
                self.phase(id, kind, event.id().ok_or(Fault::Argument)?, Phase::Target)?;
            }
        }
        Ok(())
    }

    pub fn layout(&self) -> Reply<()> {
        if self.invalidation.get() == Invalidation::Pending {
            // Invalidation during this pass belongs to the current frame.
            // A second paint without a tick must not reconfigure a panel.
            self.broadcast("render")?;
            self.invalidation.set(Invalidation::Clean);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use store::Pass;

    #[test]
    fn weak_subscriptions_do_not_follow_a_reused_callback_slot() {
        let mut store = Store::default();
        let old = store.add(Node::new("Container", Body::Record));
        store.collect(Pass::Full, vec![old]);
        let new = store.add(Node::new("Control", Body::Record));
        let event = store.intern("added");
        let strong = store.add(Node::new(
            "Function",
            Body::Function(Callback::Native(old, "play")),
        ));
        let transient = store.add(Node::new(
            "Function",
            Body::Function(Callback::Native(new, "stop")),
        ));
        for owner in [old, new] {
            for (callback, weak) in [(strong, false), (transient, true)] {
                store
                    .node_mut(owner.id().unwrap())
                    .listeners
                    .push(Listener {
                        event,
                        callback,
                        direction: Direction::Outward,
                        priority: 0,
                        weak,
                    });
            }
        }
        store.collect(Pass::Recent, vec![old, new, transient]);
        assert_eq!(store.node(old.id().unwrap()).listeners.len(), 2);
        store.collect(Pass::Recent, vec![old, new]);
        assert_eq!(store.add(Node::new("Object", Body::Record)), transient);
        for owner in [old, new] {
            let callbacks = &store.node(owner.id().unwrap()).listeners;
            assert_eq!(callbacks.len(), 1);
            assert_eq!(callbacks[0].callback, strong);
            assert_eq!(store.text(callbacks[0].event), "added");
        }
        store.collect(Pass::Full, vec![new]);
        assert_eq!(store.usage(), (3, 1));
    }
}
