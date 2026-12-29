//! The only boundary between the live tree and game calls. A path is
//! resolved again on every call because changing frames can replace a
//! named child. Native replies are applied before the handler resumes.
use super::*;
use crate::{Value, arguments::Payload};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub(super) enum Binding {
    Observe,
    Send(Connection),
    PreviewSetting,
    Setting(u32),
}

#[derive(Clone, Copy)]
enum Encoding {
    Plain,
    NamedArrays,
}

/// A boundary name is a path into the current display tree, never a
/// handle into an earlier frame. Keep the validated tail borrowed.
#[derive(Clone, Copy)]
pub(crate) struct ControlPath<'a>(&'a str);

impl<'a> ControlPath<'a> {
    pub(crate) fn parse(path: &'a str) -> crate::Result<Self> {
        let path = path
            .strip_prefix("root.")
            .or_else(|| path.strip_prefix("_root."))
            .ok_or(crate::Error::Path)?;
        if path.len() > 512 || path.contains('\0') || path.split('.').any(str::is_empty) {
            return Err(crate::Error::Path);
        }
        Ok(Self(path))
    }

    fn resolve(self, view: &View) -> Reply<(V, &'a str)> {
        let mut names = self.0.split('.');
        let key = names.next_back().ok_or(Fault::Target)?;
        let mut receiver = Object(view.root);
        for name in names {
            receiver = view.read_key(receiver, name)?;
        }
        Ok((receiver, key))
    }
}

pub(crate) enum Element<'a> {
    Named(ControlPath<'a>, bool),
    Indexed(ControlPath<'a>, u32),
}

/// An icon the lobby's panels have.
#[derive(Clone, Debug)]
#[doc(hidden)]
pub enum PanelIcon {
    /// The one a control or a row keeps, by its path from the root.
    Kept(String),
    /// Of a sheet, by its name and the icon's number there.
    Sheet(&'static str, u32),
}

/// These requests are shared by immediate calls, queued game commands
/// and synchronous replies. No operation names travel inside the view.
pub(crate) enum Request<'a> {
    Get(ControlPath<'a>),
    Set(ControlPath<'a>, &'a Payload),
    Invoke(ControlPath<'a>, &'a Payload),
    Connect(Connection),
    Observe(Connection),
    Element(crate::ElementAction, Element<'a>),
    FinishInput,
    Controls,
    InventoryTab,
    CanCopy,
    CanPaste,
}

impl View {
    fn import(&self, value: &Value, encoding: Encoding, depth: u8) -> Reply {
        if depth > 64 {
            return Err(Fault::Limit);
        }
        match value {
            Value::Undefined => Ok(Undefined),
            Value::Null => Ok(Null),
            Value::Bool(v) => Ok(Flag(*v)),
            Value::Number(v) => Ok(Number(*v)),
            Value::String(s) => Ok(self.text(s)),
            Value::Object(props) => {
                let object = self.record(&[]);
                for (key, value) in props {
                    self.write_field(object, key, self.import(value, encoding, depth + 1)?)?;
                }
                Ok(object)
            }
            Value::List(items) => {
                let (items, fields) = match encoding {
                    Encoding::Plain => (items, None),
                    Encoding::NamedArrays => {
                        let [Value::List(items), Value::Object(fields)] = items.as_slice() else {
                            return Err(Fault::Argument);
                        };
                        (items, Some(fields))
                    }
                };
                if items.len() > MAX_LIST {
                    return Err(Fault::Limit);
                }
                let array = self.array(
                    items
                        .iter()
                        .map(|value| self.import(value, encoding, depth + 1))
                        .collect::<Reply<_>>()?,
                );
                if let Some(fields) = fields {
                    for (key, value) in fields {
                        self.write_field(array, key, self.import(value, encoding, depth + 1)?)?;
                    }
                }
                Ok(array)
            }
        }
    }

    fn export(&self, value: V, parents: &mut Vec<Id>) -> Reply<Value> {
        self.iteration()?;
        Ok(match value {
            Undefined => Value::Undefined,
            Null => Value::Null,
            Flag(flag) => Value::Bool(flag),
            Number(n) => Value::Number(n),
            V::Text(s) => Value::String(self.store.borrow().text(s).to_owned()),
            Object(id) => {
                if parents.contains(&id) || parents.len() >= 64 {
                    return Err(Fault::Argument);
                }
                let store = self.store.borrow();
                let node = store.node(id);
                parents.push(id);
                let result = match &node.body {
                    Body::Array(items) => Value::List(
                        items
                            .iter()
                            .map(|&item| self.export(item, parents))
                            .collect::<Reply<_>>()?,
                    ),
                    Body::Record => {
                        let mut fields = BTreeMap::new();
                        for (&key, &item) in &node.fields {
                            if self.library.read(node.scope(), store.text(key)).is_none() {
                                fields.insert(
                                    store.text(key).to_owned(),
                                    self.export(item, parents)?,
                                );
                            }
                        }
                        Value::Object(fields)
                    }
                    Body::Function(_) | Body::Class(_) => Value::Undefined,
                    _ => Value::Object(BTreeMap::new()),
                };
                parents.pop();
                result
            }
        })
    }

    pub(in crate::ui) fn external(&self, name: &str, args: &[V]) -> Reply {
        let values = args
            .iter()
            .map(|&v| self.export(v, &mut Vec::new()))
            .collect::<Reply<Vec<_>>>()?;
        let (result, replies) = self.callbacks.call(name, &values);
        for reply in replies {
            if let Err(error) = reply.request().and_then(|request| self.dispatch(request)) {
                self.callbacks.reply_failed();
                if let crate::Error::Control(fault) = error
                    && fault.fatal()
                {
                    return Err(fault);
                }
                return Ok(Undefined);
            }
        }
        self.import(&result, Encoding::Plain, 0)
    }

    pub(in crate::ui) fn game_call(&self, binding: Binding, args: &[V]) -> Reply {
        match binding {
            Binding::PreviewSetting => Ok(arg(args, 0)),
            Binding::Setting(index) => {
                self.external("skhidSetting", &[Number(index.into()), arg(args, 0)])
            }
            Binding::Observe => Ok(Flag(false)),
            Binding::Send(Connection::Relocate) => Ok(Flag(
                self.truth(self.external("skhidMove", &[arg(args, 0)])?),
            )),
            Binding::Send(Connection::Chat) => {
                let text = self.string(self.get(arg(args, 0), "text")?);
                let channel = self.int(arg(args, 1));
                let mut values = vec![text, Number(channel.into())];
                if channel == 4 {
                    values.push(self.send(Object(self.root), "active_tab_id", &[])?);
                }
                Ok(Flag(self.truth(self.external("skhidChat", &values)?)))
            }
        }
    }

    pub(crate) fn show_icons(&self, icons: &[(PanelIcon, [f64; 2])]) -> Reply<()> {
        let group = self.new_visual("Sprite", &[])?;
        for (icon, [x, y]) in icons {
            let icon = match icon {
                PanelIcon::Kept(path) => {
                    let path = ControlPath::parse(path).map_err(|_| Fault::Argument)?;
                    let (owner, key) = path.resolve(self)?;
                    self.read_key(owner, key)?
                }
                PanelIcon::Sheet(name, icon) => {
                    let sheets = self.class("survarium.data.IconContainer")?;
                    let sheet = self.send(sheets, "getInstance", &[self.text(name)])?;
                    self.send(sheet, "getIcon", &[Number(f64::from(*icon))])?
                }
            };
            self.set(icon, "x", Number(*x))?;
            self.set(icon, "y", Number(*y))?;
            self.send(group, "addChild", &[icon])?;
        }
        let root = Object(self.root);
        for side in ["scaleX", "scaleY"] {
            self.set(group, side, self.get(root, side)?)?;
        }
        self.set(root, "visible", Flag(false))?;
        let group = group.id().ok_or(Fault::Target)?;
        self.attach(self.stage, group, 1)?;
        Ok(())
    }

    fn binding(&self, binding: Binding) -> V {
        self.allocate("Function", Body::Function(Callback::Game(binding)))
    }

    fn register_settings(&self, rows: V) -> Reply<()> {
        if let Some(rows) = self.items(rows) {
            for row in rows.into_iter().filter(|row| !row.missing()) {
                let binding = match self.get(row, "setter")? {
                    Flag(true) => Binding::PreviewSetting,
                    Number(index) if index == f64::from(index as u32) => {
                        Binding::Setting(index as u32)
                    }
                    _ => continue,
                };
                self.set(row, "setter", self.binding(binding))?;
            }
        }
        Ok(())
    }

    fn arguments(&self, payload: &Payload) -> Reply<Vec<V>> {
        let encoding = match payload {
            Payload::Plain(_) => Encoding::Plain,
            Payload::WithMembers(_) => Encoding::NamedArrays,
        };
        payload
            .values()
            .iter()
            .map(|value| self.import(value, encoding, 0))
            .collect()
    }

    fn connect(&self, connection: Connection, binding: Binding) -> Reply {
        let (owner, key) = match connection {
            Connection::Chat => ("chat", "send_function"),
            Connection::Relocate => ("player_profile", "_relocateFunction"),
        };
        let target = self.get(Object(self.root), owner)?;
        self.write_key(target, key, self.binding(binding))?;
        Ok(Undefined)
    }

    fn operation(&self, request: Request<'_>) -> Reply {
        let root = Object(self.root);
        match request {
            Request::FinishInput => self.send(self.class("Inspection")?, "finishInput", &[root]),
            Request::Controls => self.send(self.class("Inspection")?, "controls", &[root]),
            Request::CanPaste | Request::CanCopy => {
                let Some(id) = self.focus().filter(|&id| self.attached(id)) else {
                    return Ok(Flag(false));
                };
                Ok(Flag(
                    self.with_field(id, |field| {
                        if matches!(request, Request::CanPaste) {
                            field.accepts_input()
                        } else {
                            field.can_copy()
                        }
                    })
                    .unwrap_or(false),
                ))
            }
            Request::InventoryTab => {
                let button = self.path(root, &["topMenu", "inventoryTab"])?;
                if button.missing() {
                    Ok(Null)
                } else {
                    self.get(button, "enabled")
                }
            }
            Request::Invoke(path, payload) => {
                let (receiver, key) = path.resolve(self)?;
                if matches!(path.0, "set_fps" | "set_viewport" | "add_chat_recent")
                    && !self.has(self.text(key), receiver)
                {
                    return Ok(Undefined);
                }
                let args = self.arguments(payload)?;
                if path.0 == "set_settings" {
                    self.register_settings(arg(&args, 1))?;
                }
                self.send_key(receiver, key, &args)
            }
            Request::Connect(connection) => self.connect(connection, Binding::Send(connection)),
            Request::Observe(connection) => self.connect(connection, Binding::Observe),
            Request::Element(action, element) => {
                let (target, enabled) = match element {
                    Element::Named(path, enabled) => {
                        let (owner, key) = path.resolve(self)?;
                        (self.read_key(owner, key)?, Flag(enabled))
                    }
                    Element::Indexed(method, index) => {
                        let (owner, key) = method.resolve(self)?;
                        (
                            self.send_key(owner, key, &[Number(index.into())])?,
                            Flag(true),
                        )
                    }
                };
                let method = match action {
                    crate::ElementAction::Enable => "enable_element",
                    crate::ElementAction::Highlight => "highlight_element",
                };
                self.send(root, method, &[target, enabled])?;
                Ok(Undefined)
            }
            Request::Get(path) => {
                let (receiver, key) = path.resolve(self)?;
                self.read_key(receiver, key)
            }
            Request::Set(path, payload) => {
                let (receiver, key) = path.resolve(self)?;
                let values = self.arguments(payload)?;
                let [value] = values.as_slice() else {
                    return Err(Fault::Argument);
                };
                self.write_key(receiver, key, *value)?;
                Ok(Undefined)
            }
        }
    }

    pub(crate) fn dispatch(&self, request: Request<'_>) -> crate::Result<Value> {
        use crate::Error;
        let screen = self.screen(|screen, scene| match &request {
            Request::Invoke(path, payload) => {
                let args = payload.records().ok_or(Fault::Argument)?;
                screen.call(scene, path.0, &args)
            }
            Request::Set(path, payload) => match &*payload.records().ok_or(Fault::Argument)? {
                [value] => screen.set(scene, path.0, value).map(|()| Value::Undefined),
                _ => Err(Fault::Argument),
            },
            _ => Err(Fault::Target),
        });
        screen
            .unwrap_or_else(|| {
                self.operation(request)
                    .and_then(|v| self.export(v, &mut Vec::new()))
            })
            .map_err(|fault| {
                if self.diagnostics {
                    eprintln!("ui {:?} rejected request {fault:?}", self.movie);
                }
                #[cfg(windows)]
                crate::trace::fault(self.movie, fault);
                if fault.fatal() {
                    Error::Control(fault)
                } else {
                    Error::Rejected
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_must_resolve_from_the_document_without_empty_segments() {
        for input in ["root.status.text", "_root.status.text"] {
            assert_eq!(ControlPath::parse(input).unwrap().0, "status.text");
        }
        for invalid in [
            "status",
            "root.",
            "root..a",
            "root.a.",
            "root.a\0b",
            "_rootX.a",
        ] {
            assert!(matches!(
                ControlPath::parse(invalid),
                Err(crate::Error::Path)
            ));
        }
        assert!(ControlPath::parse(&format!("root.{}", "x".repeat(513))).is_err());
    }
}
