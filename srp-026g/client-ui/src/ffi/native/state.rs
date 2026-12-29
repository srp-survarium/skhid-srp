//! StateBag and the game's three FunctionHandler uses. Each installed
//! callback owns one game reference. Hold a temporary strong reference
//! over a call, since the game can change its own handler during it.
use super::{Engine, Instance, Root, StateRef, c_void, lookup, offset_of, trace, values::Slot};
use crate::{
    Connection, Value,
    game::{Action, Channel, Function, TabId, registration::Registration},
};
use std::{
    num::NonZeroU32,
    sync::{Arc, Mutex},
    thread::{self, ThreadId},
};

struct Owned {
    id: NonZeroU32,
    registration: Arc<Registration>,
    thread: ThreadId,
    release: StateRef<*mut c_void>,
}

impl Owned {
    fn current(&self) -> bool {
        self.thread == thread::current().id() && self.registration.live()
    }

    fn handler(&self, vtable: u32) -> Option<*mut c_void> {
        if !self.current() {
            return None;
        }
        let object = self.id.get() as *mut u32;
        // SAFETY: this live registration runs on its game thread,
        // where direct deletion cannot interleave with this read.
        (unsafe { object.read() } == vtable).then_some(object.cast())
    }

    fn recipient(&self, engine: &Engine, kind: Handler) -> Option<u32> {
        let (table, offset) = match kind {
            Handler::External => (engine.external_vtable, 3),
            Handler::Function | Handler::PrivateChat(_) => (engine.function_vtable, 2),
        };
        let object = self.handler(table)?.cast::<u32>();
        // SAFETY: the checked game class stores its registered recipient
        // at +0Ch (0x2AF951) or +08h (0x2AFA4D). Called on its own thread.
        let receiver = unsafe { object.add(offset).read() } as *const u32;
        if receiver.is_null() {
            return None;
        }
        // SAFETY: the caller holds this game's live registration during
        // dispatch. Both receiver classes have a vtable as the first word.
        let class = unsafe { receiver.read() };
        if let Handler::PrivateChat(tab) = kind {
            if class != engine.recipients.chat {
                return None;
            }
            // SAFETY: this live receiver is the chat_handler+4 subobject
            // from 0x208112, on the game thread that owns the vector.
            unsafe { private_recipient(receiver, tab) }.then_some(())?;
        }
        Some(class)
    }
}

/// 0x208A39 uses the tab to select a live recipient. A tab may have
/// closed while its event was queued. Never dispatch that stale send.
///
/// # Safety
/// The caller pins a chat_handler's +4 receiver and its private tab
/// vector on the owner thread. Only the id at +40h is read in each row.
unsafe fn private_recipient(receiver: *const u32, tab: TabId) -> bool {
    // SAFETY: +1Ch and +20h in the full chat handler hold the live
    // range used at 0x208A3E. The receiver starts one word later.
    let [first, end] = unsafe { receiver.add(6).cast::<[u32; 2]>().read() };
    let Some(bytes) = end.checked_sub(first) else {
        return false;
    };
    if first == 0 || !bytes.is_multiple_of(0x44) {
        return false;
    }
    (0x40..bytes as usize).step_by(0x44).any(|offset| {
        // SAFETY: each complete row has an initialized, aligned last
        // word. No callback or mutation occurs while iterating the rows.
        let id = unsafe { (first as *const u8).add(offset).cast::<u32>().read() };
        id == tab.get()
    })
}

enum Handler {
    External,
    Function,
    PrivateChat(TabId),
}

impl Drop for Owned {
    fn drop(&mut self) {
        self.registration.while_live(|| {
            // SAFETY: this is the reference retained by own. Direct
            // destruction waits for this release. Destruction by the
            // final Release (0x505CD2) bypasses the retirement hook.
            unsafe { (self.release)(self.id.get() as *mut c_void) };
        });
    }
}

#[derive(Default)]
struct Slots {
    external: Option<Arc<Owned>>,
    functions: Vec<Arc<Owned>>,
    chat: Option<Arc<Owned>>,
    relocate: Option<Arc<Owned>>,
}

pub(super) struct Bag {
    engine: Engine,
    slots: Mutex<Slots>,
}

impl Bag {
    /// # Safety
    /// The game callbacks apply to the objects installed on this
    /// movie and outlive all uses of the bag.
    pub(super) unsafe fn new(engine: Engine) -> Self {
        Self {
            engine,
            slots: Mutex::default(),
        }
    }

    pub(super) fn clear(&self) {
        let retired = std::mem::take(&mut *self.slots.lock().unwrap_or_else(|e| e.into_inner()));
        drop(retired);
    }

    /// # Safety
    /// The caller pins a ref-counted game object through the increment.
    unsafe fn own(&self, id: NonZeroU32) -> Arc<Owned> {
        // SAFETY: the owner holds the incoming reference even during
        // self-assignment. RefCountImpl::AddRef can only increment it.
        unsafe { (self.engine.retain)(id.get() as *mut c_void) };
        Arc::new(Owned {
            id,
            registration: Registration::new(id),
            thread: thread::current().id(),
            release: self.engine.release,
        })
    }

    /// # Safety
    /// The game pins a nonzero state until this assignment returns.
    unsafe fn assign(&self, state: u32) {
        let next = NonZeroU32::new(state).map(|id| {
            // SAFETY: the game holds this reference until return.
            unsafe { self.own(id) }
        });
        let old = {
            let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::replace(&mut slots.external, next)
        };
        drop(old);
    }

    fn acquire(&self) -> Option<NonZeroU32> {
        let slots = self.slots.lock().ok()?;
        let state = slots.external.as_ref()?;
        state.registration.while_live(|| {
            // SAFETY: the slot and registration pin the object during
            // the increment. AddRef cannot call back into the game.
            unsafe { (self.engine.retain)(state.id.get() as *mut c_void) };
            state.id
        })
    }

    /// # Safety
    /// The game pins a live FunctionHandler through registration.
    pub(super) unsafe fn register(&self, handler: NonZeroU32) -> Option<usize> {
        let mut slots = self.slots.lock().ok()?;
        if let Some(index) = slots
            .functions
            .iter()
            .position(|f| f.id == handler && f.current())
        {
            return Some(index);
        }
        let index = slots.functions.len();
        if index >= 4096 {
            return None;
        }
        // SAFETY: the caller holds this FunctionHandler. Deduplicating
        // preserves a reference when set_settings rebuilds the same rows.
        slots.functions.push(unsafe { self.own(handler) });
        Some(index)
    }

    pub(super) fn connect(&self, index: usize, slot: Connection) -> Option<()> {
        let mut slots = self.slots.lock().ok()?;
        let target = slots.functions.get(index)?.clone();
        match slot {
            Connection::Chat => slots.chat = Some(target),
            Connection::Relocate => slots.relocate = Some(target),
        }
        Some(())
    }

    pub(super) fn can_dispatch(&self) -> bool {
        self.slots.lock().is_ok_and(|slots| {
            slots.external.as_ref().is_some_and(|s| s.current())
                || slots.functions.iter().any(|s| s.current())
        })
    }

    pub(super) fn dispatch(
        &self,
        kind: crate::Movie,
        root: &Root,
        action: Action,
    ) -> Option<Value> {
        use crate::game::Selection;
        let known = &self.engine.recipients;
        let movie = root.movie as *mut c_void;
        match action {
            Action::Notify(note) => {
                let owner = self.slots.lock().ok()?.external.clone()?;
                let expected = match kind {
                    crate::Movie::Hud => known.hud,
                    crate::Movie::MainMenu => known.options,
                    crate::Movie::LobbyMenu => known.lobby,
                    _ => return None,
                };
                if owner.recipient(&self.engine, Handler::External)? != expected {
                    return None;
                }
                let state = owner.handler(self.engine.external_vtable)?;
                let args = note
                    .args
                    .into_iter()
                    .map(|p| root.values.parameter(p))
                    .collect::<Option<Vec<Slot>>>()?;
                let values = if args.is_empty() {
                    std::ptr::null_mut()
                } else {
                    args.as_ptr().cast_mut().cast()
                };
                // SAFETY: the checked game interface owns its recipient
                // through the call. The typed protocol produced the
                // recipient's exact argument layout. No lock is held.
                unsafe {
                    (self.engine.external)(
                        state,
                        movie,
                        note.name.as_ptr().cast(),
                        values,
                        args.len() as u32,
                    )
                };
                trace::NATIVE_ACTION.record();
                Some(Value::Undefined)
            }
            Action::Invoke(function) => {
                let (owner, args) = match function {
                    Function::Chat { text, channel } => {
                        let owner = self.slots.lock().ok()?.chat.clone()?;
                        let handler = match channel {
                            Channel::Private(tab) => Handler::PrivateChat(tab),
                            _ => Handler::Function,
                        };
                        if owner.recipient(&self.engine, handler)? != known.chat {
                            return None;
                        }
                        (
                            owner,
                            vec![root.values.chat(text)?, Slot::uint(channel.code())],
                        )
                    }
                    Function::Relocate(moves) => {
                        let owner = self.slots.lock().ok()?.relocate.clone()?;
                        if kind != crate::Movie::LobbyMenu
                            || owner.recipient(&self.engine, Handler::Function)? != known.relocate
                        {
                            return None;
                        }
                        let rows = moves.into_iter().map(crate::game::Row::Move).collect();
                        (
                            owner,
                            vec![root.values.parameter(crate::game::Parameter::Rows(rows))?],
                        )
                    }
                    Function::Setting { index, selection } => {
                        let owner = self.slots.lock().ok()?.functions.get(index)?.clone();
                        // The float and index controls both supply Number.
                        // Resolve on the control's class, including for 0 and 1.
                        let target = owner.recipient(&self.engine, Handler::Function)?;
                        let slot = match selection {
                            Selection::Flag(v) if target == known.checkbox => {
                                root.values.value(Value::Bool(v))?
                            }
                            Selection::Number(n)
                                if known.slider.contains(&target) && (n as f32).is_finite() =>
                            {
                                root.values.value(Value::Number(n))?
                            }
                            Selection::Number(n)
                                if known.selector.contains(&target) && f64::from(n as u8) == n =>
                            {
                                Slot::uint(n as u32)
                            }
                            _ => return None,
                        };
                        (owner, vec![slot])
                    }
                };
                let handler = owner.handler(self.engine.function_vtable)?;
                let mut result = Slot::undefined();
                // 0x2AFA20 reads result, movie, args and count only.
                // All three game constructors pass null user data.
                let params = [
                    (&raw mut result) as u32,
                    root.movie,
                    0,
                    0,
                    args.as_ptr() as u32,
                    args.len() as u32,
                    0,
                ];
                // SAFETY: the retained handler and root, the result, the
                // argument array and all its fields are pinned until return.
                unsafe { (self.engine.function)(handler, params.as_ptr().cast()) };
                trace::NATIVE_CALL.record();
                result.scalar()
            }
        }
    }
}

pub(in crate::ffi) extern "C" fn retire(identity: u32) {
    if NonZeroU32::new(identity).is_some_and(Registration::retire) {
        trace::RETIRED.record();
    }
}

fn owner(bag: u32) -> Option<std::sync::Arc<Instance>> {
    lookup(bag.checked_sub(offset_of!(Instance, states) as u32)?)
}

#[unsafe(no_mangle)]
extern "C" fn ui_host_states(bag: u32) -> u32 {
    // The movie's own bag is also its implementation. 0x505620 then
    // calls +0Ch on this exact subobject.
    bag
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ui_host_assign(bag: u32, kind: u32, state: u32) {
    // Both 0x1FFF3F (main menu cursor) and 0x28D795 (login) install 6.
    if kind == 6
        && let Some(movie) = owner(bag)
    {
        // SAFETY: the caller holds its reference during SetState.
        unsafe { movie.state.assign(state) };
        trace::ASSIGN.record();
    }
}

#[unsafe(no_mangle)]
extern "C" fn ui_host_acquire(bag: u32, kind: u32) -> u32 {
    if kind != 6 {
        return 0;
    }
    owner(bag)
        .and_then(|movie| movie.state.acquire())
        .map_or(0, NonZeroU32::get)
}
