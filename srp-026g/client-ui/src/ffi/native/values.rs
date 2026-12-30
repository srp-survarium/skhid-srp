//! The game's 24-byte values. A managed game value holds one reference
//! to its interface and to its payload. The last copy releases both,
//! including when an output overwrites a previous value.
use super::{Arc, CStr, Event, LAYERS, Root, ViewId, c_void, catch_unwind, lookup, trace};
use crate::{
    Connection, Movie, Update, Value, Write,
    arguments::Id,
    game::{Parameter, Row},
};
use std::{
    collections::{HashMap, hash_map::Entry},
    ffi::CString,
    num::NonZeroU32,
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering},
    },
};
use ui_abi::{Access, Argument, Text};

unsafe extern "C" {
    static ui_value_methods: [u32; 0x40 / 4];
}

const MANAGED: u32 = 0x40;

#[repr(C)]
pub(super) struct Interface {
    methods: &'static [u32; 0x40 / 4],
    movie: u32,
    next: AtomicU32,
    items: Mutex<HashMap<Id, Item>>,
}

struct Item {
    owners: NonZeroU32,
    payload: Resource,
}

// A managed string's low word points to a stable node whose first
// word points to the NUL-terminated UTF-8 bytes (0x2085A8).
#[repr(C)]
struct Node {
    address: u32,
    _storage: CString,
}

enum Resource {
    Object,
    Array,
    Display(Connection),
    Function(usize),
    Chat(CString),
    Rows(Vec<Row>),
    Row(Row),
    Text(Box<Node>),
}

impl Resource {
    fn tag(&self) -> u32 {
        match self {
            Self::Object | Self::Chat(_) | Self::Row(_) => 8,
            Self::Array | Self::Rows(_) => 9,
            Self::Display(_) => 10,
            Self::Function(_) => 11,
            Self::Text(_) => 6,
        }
    }
}

impl Interface {
    pub(super) fn new(movie: u32) -> Arc<Self> {
        Arc::new(Self {
            // SAFETY: this read-only table is emitted through PushBack.
            methods: unsafe { &ui_value_methods },
            movie,
            next: AtomicU32::new(1),
            items: Mutex::default(),
        })
    }

    fn allocate(self: &Arc<Self>, payload: Resource) -> Option<Slot> {
        let data = match &payload {
            Resource::Text(node) => std::ptr::from_ref(&**node) as u32,
            _ => self
                .next
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
                .ok()?,
        };
        let tag = MANAGED | payload.tag();
        let mut items = self.items.lock().ok()?;
        if items.len() >= 131_072 {
            return None;
        }
        let Entry::Vacant(slot) = items.entry(Id::new(data)?) else {
            return None;
        };
        slot.insert(Item {
            owners: NonZeroU32::MIN,
            payload,
        });
        Some(Slot([
            Arc::into_raw(self.clone()) as u32,
            tag,
            data,
            0,
            0,
            0,
        ]))
    }

    fn copy(&self, data: u32) {
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(key) = Id::new(data)
            && let Some(item) = items.get_mut(&key)
        {
            // The caller must own 24 distinct addressable bytes per
            // copy. Even all of the x86 address space fits in u32.
            item.owners = item.owners.checked_add(1).expect("live value count");
        }
    }

    fn release(&self, data: u32) {
        let Some(key) = Id::new(data) else { return };
        let removed = {
            let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
            let Some(item) = items.get_mut(&key) else {
                return;
            };
            if let Some(n) = NonZeroU32::new(item.owners.get() - 1) {
                item.owners = n;
                return;
            }
            items.remove(&key)
        };
        if let Some(Item {
            payload: Resource::Object | Resource::Array,
            ..
        }) = removed
            && let Some(id) = ViewId::new(self.movie)
            && let Some(owner) = lookup(self.movie)
            && std::ptr::eq(Arc::as_ptr(&owner.root.values), self)
        {
            LAYERS.update(id, Update::Write(Write::Release(key)));
        }
    }

    fn member(&self, id: u32, key: &str) -> Option<Parameter> {
        match &self.items.lock().ok()?.get(&Id::new(id)?)?.payload {
            Resource::Chat(text) if key == "text" => Some(Parameter::Text(text.clone())),
            Resource::Row(row) => Some(Parameter::Uint(row.member(key)?)),
            _ => None,
        }
    }

    fn rows<T>(&self, id: u32, read: impl FnOnce(&[Row]) -> Option<T>) -> Option<T> {
        match &self.items.lock().ok()?.get(&Id::new(id)?)?.payload {
            Resource::Rows(rows) => read(rows),
            _ => None,
        }
    }

    pub(super) fn chat(self: &Arc<Self>, text: CString) -> Option<Slot> {
        self.allocate(Resource::Chat(text))
    }

    fn function(&self, id: u32) -> Option<usize> {
        match self.items.lock().ok()?.get(&Id::new(id)?)?.payload {
            Resource::Function(index) => Some(index),
            _ => None,
        }
    }

    fn display(&self, id: u32) -> Option<Connection> {
        match self.items.lock().ok()?.get(&Id::new(id)?)?.payload {
            Resource::Display(connection) => Some(connection),
            _ => None,
        }
    }

    pub(super) fn parameter(self: &Arc<Self>, value: Parameter) -> Option<Slot> {
        match value {
            Parameter::Uint(n) => Some(Slot::uint(n)),
            Parameter::Text(text) => self.value(Value::String(text.into_string().ok()?)),
            Parameter::Flag(v) => self.value(Value::Bool(v)),
            Parameter::Rows(rows) => self.allocate(Resource::Rows(rows)),
        }
    }

    pub(super) fn value(self: &Arc<Self>, value: Value) -> Option<Slot> {
        Some(match value {
            Value::Undefined => Slot::undefined(),
            Value::Null => Slot::word(1, 0),
            Value::Bool(v) => Slot::word(2, u32::from(v)),
            Value::Number(v) => {
                let bits = v.to_bits();
                Slot([0, 5, bits as u32, (bits >> 32) as u32, 0, 0])
            }
            Value::String(s) => {
                let text = CString::new(s).ok()?;
                self.allocate(Resource::Text(Box::new(Node {
                    address: text.as_ptr() as u32,
                    _storage: text,
                })))?
            }
            Value::Object(_) | Value::List(_) => return None,
        })
    }
}

/// A fully initialized value owned by Rust until transferred to the game.
#[repr(transparent)]
pub(super) struct Slot([u32; 6]);

impl Slot {
    pub(super) fn undefined() -> Self {
        Self::word(0, 0)
    }

    fn word(tag: u32, word: u32) -> Self {
        Self([0, tag, word, 0, 0, 0])
    }

    pub(super) fn uint(n: u32) -> Self {
        Self::word(4, n)
    }

    pub(super) fn scalar(&self) -> Option<Value> {
        let [_, tag, low, high, ..] = self.0;
        Some(match tag {
            0 => Value::Undefined,
            1 => Value::Null,
            2 => Value::Bool(low as u8 != 0),
            3 => Value::Number(f64::from(low as i32)),
            4 => Value::Number(f64::from(low)),
            5 => Value::Number(f64::from_bits(u64::from(low) | u64::from(high) << 32)),
            _ => return None,
        })
    }

    /// # Safety
    /// The output points to a writable Value with initialized type.
    /// A managed value must own a live reference to its interface.
    pub(super) unsafe fn write(self, interface: &Interface, out: *mut u32) -> Option<()> {
        if out.is_null() {
            return None;
        }
        // SAFETY: the tag is initialized even for a fresh Undefined.
        if unsafe { out.add(1).read() } & MANAGED != 0 {
            // SAFETY: every managed value has an initialized interface.
            let old = unsafe { out.read() } as *const Interface;
            if !std::ptr::eq(old, interface) {
                return None;
            }
            // SAFETY: a managed value always initializes its data word.
            let data = unsafe { out.add(2).read() };
            // SAFETY: consume the value's reference before overwriting it.
            unsafe { ui_host_release(old, out, data) };
        }
        // SAFETY: transfer all initialized words including the unused tail.
        unsafe { out.cast::<[u32; 6]>().write(self.0) };
        std::mem::forget(self);
        Some(())
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        if self.0[1] & MANAGED != 0 {
            // SAFETY: only Interface::allocate creates managed Slots.
            // Their single reference belongs here until write transfers it.
            unsafe { ui_host_release(self.0[0] as *const Interface, self.0.as_ptr(), self.0[2]) };
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_retain(interface: *const Interface, _: *const u32, data: u32) {
    // SAFETY: a copy of a managed value. The source holds one strong
    // reference, acquired by allocate or an earlier copy.
    unsafe { Arc::increment_strong_count(interface) };
    // SAFETY: the new strong reference pins the interface.
    unsafe { &*interface }.copy(data);
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_release(interface: *const Interface, _: *const u32, data: u32) {
    // SAFETY: the owner releases the reference of this managed value
    // exactly once when replacing or destroying it.
    let interface = unsafe { Arc::from_raw(interface) };
    interface.release(data);
}

/// # Safety
/// The root and writable game value are live for the constructor call.
unsafe fn construct(root: *const Root, value: *mut u32, kind: Resource) {
    let _ = catch_unwind(|| {
        // SAFETY: the caller holds the movie and its root.
        let root = unsafe { root.as_ref() }?;
        let slot = root.values.allocate(kind)?;
        let id = slot.0[2];
        let message = match slot.0[1] & !MANAGED {
            8 => Event::NewObject { object: id },
            9 => Event::NewArray { array: id },
            _ => return None,
        };
        // SAFETY: the constructor initialized the output value's tag.
        unsafe { slot.write(&root.values, value) }?;
        // SAFETY: the event carries only an opaque scalar.
        unsafe { super::super::event(root.movie, &message) };
        Some(())
    });
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_function(root: *const Root, value: *mut u32, handler: u32, user: u32) {
    let created = catch_unwind(|| {
        if user != 0 {
            return None;
        }
        // SAFETY: the constructor pins its movie root.
        let root = unsafe { root.as_ref() }?;
        let owner = lookup(root.movie)?;
        // SAFETY: CreateFunction holds the handler through registration.
        let key = unsafe { owner.state.register(NonZeroU32::new(handler)?) }?;
        let slot = root.values.allocate(Resource::Function(key))?;
        // SAFETY: the caller initialized the output value's tag.
        unsafe { slot.write(&root.values, value) }
    });
    if !matches!(created, Ok(Some(()))) {
        trace::SETUP.record();
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_object(
    root: *const Root,
    value: *mut u32,
    class: *const u8,
    _: *const u32,
    count: u32,
) {
    if class.is_null() && count == 0 {
        // SAFETY: a plain object, as at the login call at 0x28D9E3.
        unsafe { construct(root, value, Resource::Object) };
    } else {
        trace::SETUP.record();
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_array(root: *const Root, value: *mut u32) {
    // SAFETY: the constructor receives the root and a writable value.
    unsafe { construct(root, value, Resource::Array) };
}

/// # Safety
/// The native value and any referenced string stay live until the
/// event containing this argument has been delivered synchronously.
unsafe fn argument(value: *const u32) -> Option<Argument> {
    if value.is_null() {
        return None;
    }
    // SAFETY: initialized common type before touching any union member.
    let tag = unsafe { value.add(1).read() };
    if tag & !0x7f != 0 {
        return None;
    }
    // SAFETY: every game value includes sixteen bytes after the header.
    let data = unsafe { value.add(2) };
    // SAFETY: used only on variants with a fully initialized low word.
    let word = || unsafe { data.read() };
    Some(match tag & !MANAGED {
        0 => Argument::Undefined,
        1 => Argument::Null,
        // SAFETY: a boolean only initializes the first byte.
        2 => Argument::Bool(unsafe { data.cast::<u8>().read() } != 0),
        3 => Argument::Int(word() as i32),
        4 => Argument::Uint(word()),
        // SAFETY: a Number initializes all eight bytes of the double.
        5 => Argument::Number(unsafe { data.cast::<[u8; 8]>().read() }),
        6 => {
            let mut address = word();
            if tag & MANAGED != 0 && address != 0 {
                // SAFETY: the game keeps the managed string's node live.
                address = unsafe { (address as *const u32).read() };
            }
            if address == 0 {
                return None;
            }
            // SAFETY: the string is NUL terminated and pinned by the value.
            let text = unsafe { CStr::from_ptr(address as *const _) };
            Argument::String(Text::from_bytes(text.to_bytes())?)
        }
        8 => Argument::Object(word()),
        9 => Argument::Array(word()),
        _ => return None,
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_member(
    interface: *const Interface,
    object: u32,
    name: *const u8,
    value: *const u32,
    display: u32,
) -> u32 {
    catch_unwind(|| {
        if name.is_null() || value.is_null() {
            return None;
        }
        // SAFETY: a member write pins the C key through the call.
        let key = unsafe { CStr::from_ptr(name.cast()) };
        // SAFETY: the target has a strong reference to its own interface.
        let interface = unsafe { &*interface };
        let movie = interface.movie;
        // SAFETY: every value has an initialized tag.
        if unsafe { value.add(1).read() } == MANAGED | 11 {
            // SAFETY: a managed value initializes both its interface and data.
            if !std::ptr::eq(unsafe { value.read() } as *const Interface, interface) {
                return None;
            }
            // SAFETY: CreateFunction supplies the live function index.
            let function = interface.function(unsafe { value.add(2).read() })?;
            let owner = lookup(movie)?;
            if owner.kind == Movie::MainMenu && key == c"setter" && display as u8 == 0 {
                // Only the view-local function index travels in the row.
                // The view binds it to a callback before set_settings.
                LAYERS.update(
                    ViewId::new(movie)?,
                    Update::Write(Write::Member(
                        Id::new(object)?,
                        "setter".into(),
                        crate::Argument::Number(function as f64),
                    )),
                )?;
                trace::BOUND.record();
                return Some(1);
            }
            let target = interface.display(object)?;
            match (owner.kind, target, key.to_bytes()) {
                (Movie::Hud | Movie::LobbyMenu, Connection::Chat, b"send_function")
                | (Movie::LobbyMenu, Connection::Relocate, b"_relocateFunction") => (),
                _ => return None,
            }
            owner.state.connect(function, target)?;
            LAYERS.update(ViewId::new(movie)?, Update::Connect(target))?;
            trace::BOUND.record();
            return Some(1);
        }
        if display as u8 != 0 {
            return None;
        }
        let name = Text::from_bytes(key.to_bytes())?;
        // SAFETY: the source is pinned through event below.
        let value = unsafe { argument(value) }?;
        let event = Event::Member {
            object,
            name,
            value,
            source: None,
        };
        // SAFETY: event and all borrowed data are pinned until return.
        Some(u32::from(
            unsafe { super::super::event(movie, &event) } != 2,
        ))
    })
    .ok()
    .flatten()
    .unwrap_or(0)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_get_member(
    interface: *const Interface,
    object: u32,
    name: *const u8,
    out: *mut u32,
    _: u32,
) -> u32 {
    catch_unwind(|| {
        if name.is_null() {
            return None;
        }
        // SAFETY: a getter pins its key.
        let key = unsafe { CStr::from_ptr(name.cast()) }.to_str().ok()?;
        // SAFETY: the managed value keeps the instance's interface live.
        let interface = unsafe { &*interface };
        let owner = lookup(interface.movie)?;
        if !std::ptr::eq(Arc::as_ptr(&owner.root.values), interface) {
            return None;
        }
        let slot = owner
            .root
            .values
            .parameter(interface.member(object, key)?)?;
        // SAFETY: GetMember supplies a writable, initialized value.
        unsafe { slot.write(interface, out) }?;
        Some(1)
    })
    .ok()
    .flatten()
    .unwrap_or(0)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_count(interface: *const Interface, object: u32) -> u32 {
    // SAFETY: a managed array holds a reference to its interface.
    unsafe { &*interface }
        .rows(object, |items| Some(items.len() as u32))
        .unwrap_or(0)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_get_element(
    interface: *const Interface,
    array: u32,
    index: u32,
    out: *mut u32,
) -> u32 {
    catch_unwind(|| {
        // SAFETY: the managed array holds a reference to the interface.
        let interface = unsafe { &*interface };
        let owner = lookup(interface.movie)?;
        if !std::ptr::eq(Arc::as_ptr(&owner.root.values), interface) {
            return None;
        }
        let row = interface.rows(array, |items| items.get(index as usize).copied())?;
        let slot = owner.root.values.allocate(Resource::Row(row))?;
        // SAFETY: GetElement supplies a writable, initialized value.
        unsafe { slot.write(interface, out) }?;
        Some(1)
    })
    .ok()
    .flatten()
    .unwrap_or(0)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_element(
    interface: *const Interface,
    array: u32,
    index: u32,
    value: *const u32,
) -> u32 {
    // SAFETY: SetElement pins the value until return.
    let Some(value) = (unsafe { argument(value) }) else {
        return 0;
    };
    // SAFETY: the managed array holds a reference to the interface.
    let movie = unsafe { (*interface).movie };
    // SAFETY: the array and borrowed value are both live through delivery.
    u32::from(
        unsafe {
            super::super::event(
                movie,
                &Event::Element {
                    array,
                    index,
                    value,
                },
            )
        } != 2,
    )
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_append(
    interface: *const Interface,
    array: u32,
    value: *const u32,
) -> u32 {
    // SAFETY: PushBack pins the value until return.
    let Some(value) = (unsafe { argument(value) }) else {
        return 0;
    };
    // SAFETY: the managed array holds a reference to the interface.
    let movie = unsafe { (*interface).movie };
    // SAFETY: the array and borrowed value are both live through delivery.
    u32::from(unsafe { super::super::event(movie, &Event::Append { array, value }) } != 2)
}

#[unsafe(no_mangle)]
extern "C" fn ui_host_set(_: u32, _: u32, _: u32, _: u32) -> u32 {
    // Movie::SetVariable delivers the update at its entry in the arena.
    // The following get waits behind that exact update.
    1
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_get(root: *const Root, value: *mut u32, path: *const u8) -> u32 {
    catch_unwind(|| {
        if path.is_null() {
            return None;
        }
        // SAFETY: Movie::GetVariable passes the caller's live path.
        let path = unsafe { CStr::from_ptr(path.cast()) }.to_bytes();
        // SAFETY: ECX points to the movie's root through this call.
        let root = unsafe { root.as_ref() }?;
        let owner = lookup(root.movie)?;
        let result = match (owner.kind, path) {
            (Movie::LoginMenu, b"root.save_checkbox.selected") => {
                let selected = LAYERS.save_selected(ViewId::new(root.movie)?)?;
                Slot::word(2, u32::from(selected))
            }
            (Movie::Hud | Movie::LobbyMenu, b"root.chat") => {
                root.values.allocate(Resource::Display(Connection::Chat))?
            }
            (Movie::LobbyMenu, b"_root.player_profile") => root
                .values
                .allocate(Resource::Display(Connection::Relocate))?,
            _ => return None,
        };
        // SAFETY: the owner initialized its result before GetVariable.
        unsafe { result.write(&root.values, value) }?;
        trace::QUERY.record();
        Some(1)
    })
    .ok()
    .flatten()
    .unwrap_or(0)
}

/// # Safety
/// The arena owns this live value, its C key and, where required, a
/// second value for reading or writing until the operation returns.
/// Release transfers ownership of exactly one managed reference.
pub(in crate::ffi) unsafe extern "C" fn access(
    op: Access,
    value: *mut c_void,
    name: *const u8,
    index: u32,
    other: *mut c_void,
) -> u32 {
    let value = value.cast::<u32>();
    if value.is_null() {
        return 0;
    }
    // SAFETY: each game value has a tag before its optional data.
    let tag = unsafe { value.add(1).read() };
    if tag & MANAGED == 0 {
        return 0;
    }
    // SAFETY: a managed value owns its interface through this call.
    let interface = unsafe { value.read() } as *const Interface;
    // SAFETY: check the first word before treating a possibly foreign
    // vtable as the generated array of all of our native methods.
    if interface.is_null()
        || unsafe { interface.cast::<u32>().read() } != std::ptr::addr_of!(ui_value_methods) as u32
    {
        return 0;
    }
    // SAFETY: all our managed values initialize the data word.
    let data = unsafe { value.add(2).read() };
    let other = other.cast::<u32>();
    let display = u32::from(tag & !MANAGED == 10);
    match op {
        Access::Recognize => 1,
        Access::Release => {
            // SAFETY: consume the caller's reference once.
            unsafe { ui_host_release(interface, value, data) };
            1
        }
        // SAFETY: GetMember pins the key and supplies a writable slot.
        Access::GetMember => unsafe { ui_host_get_member(interface, data, name, other, display) },
        // SAFETY: SetMember pins both input values and the key.
        Access::SetMember => unsafe { ui_host_member(interface, data, name, other, display) },
        // SAFETY: GetElement supplies a writable slot.
        Access::GetElement => unsafe { ui_host_get_element(interface, data, index, other) },
        // SAFETY: both input values stay live through this call.
        Access::SetElement => unsafe { ui_host_element(interface, data, index, other) },
    }
}
