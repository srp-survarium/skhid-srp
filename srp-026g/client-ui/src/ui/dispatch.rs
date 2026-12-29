//! Public properties and calls made by the compiled controls. The view
//! resolves names only where the author or the game can choose one at run
//! time. A call to an overridden base member starts at its declared parent.
use super::*;
use library::{Read, Write};

impl View {
    pub(in crate::ui) fn allocate(&self, class: Name, body: Body) -> V {
        self.store.borrow_mut().add(Node::new(class, body))
    }

    pub(in crate::ui) fn field(&self, target: V, key: &str) -> Option<V> {
        self.store.borrow().field(target.id()?, key)
    }

    pub(in crate::ui) fn write_field(&self, target: V, key: &str, value: V) -> Reply {
        self.store
            .borrow_mut()
            .set(target.id().ok_or(Fault::Target)?, key, value);
        Ok(value)
    }

    pub(in crate::ui) fn class_for(&self, name: &str) -> Reply {
        let name = name.replace("::", ".");
        let class = self
            .library
            .name(&name)
            .or_else(|| {
                name.strip_prefix("flash.")
                    .and_then(|_| self.library.name(values::simple(&name)))
            })
            .or_else(|| data::name(&name))
            .ok_or(Fault::UnknownClass)?;
        self.class(class)
    }

    pub(in crate::ui) fn shared(&self, name: Name) -> Reply {
        if let Some(&class) = self.store.borrow().classes.get(name) {
            return Ok(class);
        }

        // Publish the class before its static fields are initialised. A
        // singleton may construct an instance while initialising itself.
        let class = self.allocate("Class", Body::Class(name));
        self.store.borrow_mut().classes.insert(name, class);
        let init = if let Some(panel) = self.library.panel(name) {
            self.class(panel.base).and_then(|_| {
                if let Some(start) = panel.start {
                    self.run(start, class, &[], "<static>")
                } else {
                    Ok(Undefined)
                }
            })
        } else {
            self.start_native(name, class)
        };
        if let Err(fault) = init {
            self.store.borrow_mut().classes.remove(name);
            return Err(fault);
        }
        Ok(class)
    }

    pub(in crate::ui) fn create(&self, target: V, class: Name, args: &[V]) -> Reply {
        if let Some(panel) = self.library.panel(class) {
            if let Some(build) = panel.create {
                self.run(build, target, args, class)?;
            } else {
                self.create(target, panel.base, &[])?;
            }
        } else {
            self.init_native(target, class, args)?;
        }
        Ok(target)
    }

    fn method(&self, target: V, name: Name, callback: Callback) -> V {
        let Some(id) = target.id() else {
            return self.allocate("Function", Body::Function(callback));
        };
        let mut store = self.store.borrow_mut();
        if let Some(&(_, method)) = store.node(id).bound.iter().find(|(key, _)| *key == name) {
            return method;
        }
        let method = store.add(Node::new("Function", Body::Function(callback)));
        store.node_mut(id).bound.push((name, method));
        method
    }

    pub(in crate::ui) fn read(&self, target: V, scope: Scope, key: &str) -> Reply {
        if target.missing() {
            return Err(Fault::Target);
        }
        if let Some((name, member)) = self.library.read(scope, key) {
            return match member {
                Read::Getter(get) => self.run(get, target, &[], name),
                Read::Field(kind) => Ok(self.field(target, key).unwrap_or_else(|| kind.initial())),
                Read::Method(call) => {
                    Ok(self.method(target, name, Callback::Compiled(target, call)))
                }
            };
        }
        if let Some(value) = self.field(target, key) {
            return Ok(value);
        }
        if let Some(value) = self.read_native(target, scope, key)? {
            return Ok(value);
        }
        if let Some(name) = self.native_method(scope, key) {
            return Ok(self.method(target, name, Callback::Native(target, name)));
        }
        Ok(Undefined)
    }

    pub(in crate::ui) fn read_key(&self, target: V, key: &str) -> Reply {
        self.read(target, self.scope(target), key)
    }

    pub(in crate::ui) fn write(&self, target: V, scope: Scope, key: &str, value: V) -> Reply {
        let id = target.id().ok_or(Fault::Target)?;
        if let Some(write) = self.library.write(scope, key) {
            return match write {
                Write::Field(kind) => self.write_field(target, key, self.typed(value, kind)),
                Write::Setter(set) => {
                    self.run(set, target, &[value], "<setter>")?;
                    Ok(value)
                }
            };
        }
        if self.library.read(scope, key).is_some() {
            return Err(Fault::ReadOnly);
        }
        if !self.write_native(id, scope, key, value)? {
            self.write_field(target, key, value)?;
        }
        Ok(value)
    }

    pub(in crate::ui) fn write_key(&self, target: V, key: &str, value: V) -> Reply {
        self.write(target, self.scope(target), key, value)
    }

    pub(in crate::ui) fn invoke(&self, target: V, scope: Scope, key: &str, args: &[V]) -> Reply {
        if target.missing() {
            return Err(Fault::Target);
        }
        if let Some((name, Read::Method(call))) = self.library.read(scope, key) {
            return self.run(call, target, args, name);
        }
        if let Some(name) = self.native_method(scope, key)
            && self.field(target, key).is_none()
            && self.library.read(scope, key).is_none()
        {
            return self.nested(name, scope, || self.send_native(target, scope, name, args));
        }
        let callback = self.read(target, scope, key)?;
        self.call(callback, args)
    }

    pub(in crate::ui) fn send_key(&self, target: V, key: &str, args: &[V]) -> Reply {
        self.invoke(target, self.scope(target), key, args)
    }

    pub(in crate::ui) fn run(
        &self,
        handler: Handler,
        receiver: V,
        args: &[V],
        method: Name,
    ) -> Reply {
        self.nested(method, self.scope(receiver), || {
            handler(self, receiver, args)
        })
    }

    pub(in crate::ui) fn run_callback(&self, target: V, args: &[V]) -> Reply {
        let id = target.id().ok_or(Fault::UnknownMethod)?;
        let callback = {
            let store = self.store.borrow();
            match store.node(id).body {
                Body::Function(callback) => callback,
                Body::Class(name) => {
                    drop(store);
                    let value = arg(args, 0);
                    return match name {
                        "Number" => Ok(Number(self.number(value))),
                        "int" => Ok(self.typed(value, Kind::Int)),
                        "uint" => Ok(self.typed(value, Kind::Uint)),
                        "String" => Ok(self.string(value)),
                        "Boolean" => Ok(Flag(self.truth(value))),
                        "Array" => self.construct(target, args),
                        _ if self.is_class(value, name) || value.missing() => Ok(value),
                        _ => Err(Fault::Argument),
                    };
                }
                _ => return Err(Fault::UnknownMethod),
            }
        };
        match callback {
            Callback::Compiled(scope, handler) => self.run(handler, scope, args, "<listener>"),
            Callback::Native(object, method) => self.send(object, method, args),
            Callback::Game(callback) => self.game_call(callback, args),
        }
    }

    pub(in crate::ui) fn keyed(&self, target: V, index: V) -> Reply {
        if let Object(id) = target {
            let store = self.store.borrow();
            match &store.node(id).body {
                Body::Dictionary(entries) => {
                    return Ok(entries
                        .iter()
                        .find_map(|&(key, value)| (key == index).then_some(value))
                        .unwrap_or_default());
                }
                Body::Array(items) => {
                    if let Some(i) = array_index(index, &store) {
                        return Ok(items.get(i).copied().unwrap_or_default());
                    }
                }
                Body::Bytes(bytes) => {
                    if let Some(i) = array_index(index, &store) {
                        return Ok(bytes.get(i).map_or(Undefined, |&b| Number(f64::from(b))));
                    }
                }
                _ => {}
            }
        }
        self.read_key(target, &self.describe(index))
    }

    pub(in crate::ui) fn assign(&self, target: V, index: V, value: V) -> Reply {
        let id = target.id().ok_or(Fault::Target)?;
        {
            let mut store = self.store.borrow_mut();
            let i = array_index(index, &store);
            match &mut store.node_mut(id).body {
                Body::Dictionary(entries) => {
                    if let Some((_, item)) = entries.iter_mut().find(|(key, _)| *key == index) {
                        *item = value;
                    } else {
                        entries.push((index, value));
                    }
                    return Ok(value);
                }
                Body::Array(items) if let Some(i) = i => {
                    if i >= MAX_LIST {
                        return Err(Fault::Limit);
                    }
                    if i >= items.len() {
                        items.resize(i + 1, Undefined);
                    }
                    items[i] = value;
                    return Ok(value);
                }
                _ => {}
            }
        }
        self.write_key(target, &self.describe(index), value)
    }

    pub(in crate::ui) fn enumerate(&self, target: V) -> Reply<Vec<V>> {
        let Some(id) = target.id() else {
            return Ok(Vec::new());
        };
        let store = self.store.borrow();
        let node = store.node(id);
        let mut keys = match &node.body {
            Body::Array(items) => (0..items.len()).map(|i| Number(i as f64)).collect(),
            Body::Dictionary(entries) => entries.iter().map(|&(key, _)| key).collect(),
            _ => Vec::new(),
        };
        keys.extend(
            node.fields
                .keys()
                .filter(|&&key| self.library.read(node.scope(), store.text(key)).is_none())
                .copied()
                .map(V::Text),
        );
        Ok(keys)
    }

    pub(in crate::ui) fn contains(&self, target: V, key: V) -> bool {
        if let Object(id) = target {
            let store = self.store.borrow();
            let node = store.node(id);
            if let Body::Dictionary(entries) = &node.body {
                return entries.iter().any(|&(k, _)| key == k);
            }
            if let Body::Array(items) = &node.body
                && let Some(i) = array_index(key, &store)
            {
                return i < items.len();
            }
            let name = self.describe(key);
            if store.field(id, &name).is_some()
                || self.library.read(node.scope(), &name).is_some()
                || self.library.write(node.scope(), &name).is_some()
            {
                return true;
            }
        }
        self.keyed(target, key).is_ok_and(|v| v != Undefined)
    }

    pub(in crate::ui) fn delete(&self, target: V, key: V) -> Reply {
        let id = target.id().ok_or(Fault::Target)?;
        let name = self.describe(key);
        let mut store = self.store.borrow_mut();
        let i = array_index(key, &store);
        let text = store.symbol(&name);
        let node = store.node_mut(id);
        match &mut node.body {
            Body::Dictionary(entries) => entries.retain(|(k, _)| *k != key),
            Body::Array(items) if let Some(i) = i => {
                if let Some(item) = items.get_mut(i) {
                    *item = Undefined;
                }
            }
            _ => {
                if let Some(text) = text {
                    node.fields.shift_remove(&text);
                }
            }
        }
        Ok(Flag(true))
    }
}

fn array_index(index: V, store: &Store) -> Option<usize> {
    match index {
        Number(n) if (0.0..f64::from(u32::MAX)).contains(&n) && n.trunc() == n => Some(n as usize),
        V::Text(text) => {
            let s = store.text(text);
            if s == "0" || (!s.starts_with('0') && s.as_bytes().first()?.is_ascii_digit()) {
                s.parse::<u32>()
                    .ok()
                    .filter(|&n| n < u32::MAX)
                    .map(|n| n as usize)
            } else {
                None
            }
        }
        _ => None,
    }
}
