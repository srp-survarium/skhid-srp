//! Exclusive ownership across callbacks that can synchronously reset/destroy
//! their world. Invalidation takes effect immediately, including during an
//! operation. Owned resources are released after the active callback returns.
//!
//! This owner is deliberately not `Sync`: the platform adapter must establish
//! game-thread ownership before exposing it. `T` must own its resources; borrowed
//! world pointers belong to the adapter's epoch-checked effects, not `T::drop`.
//! Dropping `T` must not dereference a world that invalidation already destroyed.

use core::cell::{Cell, RefCell};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Epoch(u64);

#[derive(Clone, Copy)]
enum NextEpoch {
    Available(Epoch),
    Exhausted,
}

enum Slot<T> {
    Empty,
    Ready {
        epoch: Epoch,
        resource: T,
    },
    Executing {
        epoch: Epoch,
    },
    Revoked {
        epoch: Epoch,
        pending: Option<Attachment<T>>,
    },
}

struct Attachment<T> {
    epoch: Epoch,
    resource: T,
}

enum Event<T> {
    Attach { epoch: Epoch, resource: T },
    Replace { epoch: Epoch, resource: T },
    Enter(Epoch),
    Invalidate(Epoch),
    Return { epoch: Epoch, resource: T },
    Abandon(Epoch),
}

enum Action<T> {
    Attached,
    Replaced(T),
    Acquired(T),
    Retire(T),
    Unchanged,
    Denied(AccessError),
    Occupied(T),
}

impl<T> Slot<T> {
    /// All lifecycle mutations pass here. Actions carrying resources are
    /// executed only after releasing the owner's RefCell borrow.
    fn transition(&mut self, event: Event<T>) -> Action<T> {
        match event {
            Event::Replace { epoch, resource } => {
                let next = Attachment { epoch, resource };
                let old = core::mem::replace(self, Self::Empty);
                match old {
                    Self::Empty => {
                        *self = Self::Ready {
                            epoch: next.epoch,
                            resource: next.resource,
                        };
                        Action::Attached
                    }
                    Self::Ready { resource, .. } => {
                        *self = Self::Ready {
                            epoch: next.epoch,
                            resource: next.resource,
                        };
                        Action::Replaced(resource)
                    }
                    Self::Executing { epoch } => {
                        *self = Self::Revoked {
                            epoch,
                            pending: Some(next),
                        };
                        Action::Attached
                    }
                    Self::Revoked { epoch, pending } => {
                        *self = Self::Revoked {
                            epoch,
                            pending: Some(next),
                        };
                        pending.map_or(Action::Attached, |old| Action::Replaced(old.resource))
                    }
                }
            }
            Event::Attach { epoch, resource } => match self {
                Self::Empty => {
                    *self = Self::Ready { epoch, resource };
                    Action::Attached
                }
                _ => Action::Occupied(resource),
            },
            Event::Enter(expected) => match self {
                Self::Ready { epoch, .. } if *epoch == expected => {
                    let old = core::mem::replace(self, Self::Executing { epoch: expected });
                    let Self::Ready { resource, .. } = old else {
                        unreachable!()
                    };
                    Action::Acquired(resource)
                }
                Self::Executing { epoch } if *epoch == expected => {
                    Action::Denied(AccessError::Reentrant)
                }
                Self::Revoked {
                    pending: Some(next),
                    ..
                } if next.epoch == expected => Action::Denied(AccessError::Reentrant),
                _ => Action::Denied(AccessError::Stale),
            },
            Event::Invalidate(expected) => match self {
                Self::Ready { epoch, .. } if *epoch == expected => {
                    let old = core::mem::replace(self, Self::Empty);
                    let Self::Ready { resource, .. } = old else {
                        unreachable!()
                    };
                    Action::Retire(resource)
                }
                Self::Executing { epoch } if *epoch == expected => {
                    *self = Self::Revoked {
                        epoch: expected,
                        pending: None,
                    };
                    Action::Unchanged
                }
                Self::Revoked { pending, .. }
                    if pending.as_ref().is_some_and(|next| next.epoch == expected) =>
                {
                    Action::Retire(pending.take().unwrap().resource)
                }
                _ => Action::Unchanged,
            },
            Event::Return {
                epoch: expected,
                resource,
            } => match self {
                Self::Executing { epoch } if *epoch == expected => {
                    *self = Self::Ready {
                        epoch: expected,
                        resource,
                    };
                    Action::Attached
                }
                Self::Revoked { epoch, pending } if *epoch == expected => {
                    *self = pending.take().map_or(Self::Empty, |next| Self::Ready {
                        epoch: next.epoch,
                        resource: next.resource,
                    });
                    Action::Retire(resource)
                }
                _ => Action::Retire(resource),
            },
            Event::Abandon(expected) => {
                match self {
                    Self::Executing { epoch } if *epoch == expected => *self = Self::Empty,
                    Self::Revoked { epoch, pending } if *epoch == expected => {
                        *self = pending.take().map_or(Self::Empty, |next| Self::Ready {
                            epoch: next.epoch,
                            resource: next.resource,
                        });
                    }
                    _ => (),
                }
                Action::Unchanged
            }
        }
    }
}

/// Owns one connection/world's Rust resources on one thread. This is not a
/// native memory handle. Every attach has a fresh identity even at the same
/// engine address or game timestamp.
///
/// It cannot be shared directly between native callback threads:
/// ```compile_fail
/// use client_runtime::owner::Owner;
/// fn require_sync<T: Sync>() {}
/// require_sync::<Owner<()>>();
/// ```
pub struct Owner<T> {
    slot: RefCell<Slot<T>>,
    next: Cell<NextEpoch>,
}

/// Why a new resource could not be installed. Ownership is returned to caller.
pub enum AttachError<T> {
    Occupied(T),
    Exhausted(T),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessError {
    /// A reset, destruction or replacement invalidated this handle.
    Stale,
    /// A callback tried to mutate the same owner recursively.
    Reentrant,
}

/// Bound to this owner as well as its epoch; a token from another owner cannot
/// accidentally authorize access, even if both have allocated epoch zero.
pub struct Handle<'a, T> {
    owner: &'a Owner<T>,
    epoch: Epoch,
}

/// Access to effects during a callback. It contains no mutable resource borrow,
/// so native calls can synchronously invalidate the owner without aliasing it.
pub struct Effects<'a, T> {
    owner: &'a Owner<T>,
    epoch: Epoch,
}

impl<T> Owner<T> {
    pub const fn new() -> Self {
        Self {
            slot: RefCell::new(Slot::Empty),
            next: Cell::new(NextEpoch::Available(Epoch(0))),
        }
    }

    pub fn attach(&self, resource: T) -> Result<Handle<'_, T>, AttachError<T>> {
        self.install(resource, false)
    }

    /// Revoke the current epoch and replace it. During a callback, keep one
    /// pending replacement; a newer replacement retires that pending resource.
    /// The pending handle cannot run until the old callback returns/unwinds.
    pub fn replace(&self, resource: T) -> Result<Handle<'_, T>, AttachError<T>> {
        self.install(resource, true)
    }

    fn install(&self, resource: T, replace: bool) -> Result<Handle<'_, T>, AttachError<T>> {
        let NextEpoch::Available(epoch) = self.next.get() else {
            return Err(AttachError::Exhausted(resource));
        };
        let action = self.slot.borrow_mut().transition(if replace {
            Event::Replace { epoch, resource }
        } else {
            Event::Attach { epoch, resource }
        });
        let retired = match action {
            Action::Attached => None,
            Action::Replaced(resource) => Some(resource),
            Action::Occupied(resource) => return Err(AttachError::Occupied(resource)),
            _ => unreachable!(),
        };
        self.next.set(match epoch.0.checked_add(1) {
            Some(next) => NextEpoch::Available(Epoch(next)),
            None => NextEpoch::Exhausted,
        });
        // Publish the next epoch before a retired resource's destructor can
        // reenter and allocate another one. No borrow spans that destructor.
        drop(retired);
        Ok(Handle { owner: self, epoch })
    }

    /// Capture the current attachment for a new synchronous entry. Delayed work
    /// must retain its original Handle instead: looking up the current one would
    /// authorize a replacement rather than the attachment that scheduled it.
    /// During revocation this identifies the pending replacement, if any, or
    /// the revoked attachment. Neither may run until the old callback returns;
    /// a pending replacement may still be invalidated before publication.
    pub fn current(&self) -> Option<Handle<'_, T>> {
        let epoch = match &*self.slot.borrow() {
            Slot::Empty => return None,
            Slot::Revoked { epoch, pending } => pending.as_ref().map_or(*epoch, |next| next.epoch),
            Slot::Ready { epoch, .. } | Slot::Executing { epoch } => *epoch,
        };
        Some(Handle { owner: self, epoch })
    }

    fn invalidate(&self, expected: Epoch) {
        let retired = self
            .slot
            .borrow_mut()
            .transition(Event::Invalidate(expected));
        // Destructors may call back into this owner. Never hold a RefCell borrow
        // across either resource cleanup or an external effect.
        drop(retired);
    }
}

impl<T> Default for Owner<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Handle<'_, T> {
    /// Opaque attachment identity for a checked native boundary. Compare it
    /// with a freshly captured handle; a number alone never grants access.
    pub fn token(&self) -> u64 {
        self.epoch.0
    }
    /// Whether this attachment is still authorized, including a queued
    /// replacement. This does not grant a resource loan: pending or executing
    /// attachments still refuse `run`. A revoked active lease is not current,
    /// even though `Owner::current` can identify it for lifecycle bookkeeping.
    pub fn is_current(&self) -> bool {
        match &*self.owner.slot.borrow() {
            Slot::Ready { epoch, .. } | Slot::Executing { epoch } => *epoch == self.epoch,
            Slot::Revoked {
                pending: Some(next),
                ..
            } => next.epoch == self.epoch,
            Slot::Empty | Slot::Revoked { pending: None, .. } => false,
        }
    }
    /// Called before native reset/destruction releases this world. A delayed
    /// callback for an old epoch cannot revoke a replacement's resources.
    pub fn invalidate(&self) {
        self.owner.invalidate(self.epoch);
    }

    /// Exclusive resource access cannot escape the callback:
    /// ```compile_fail
    /// use client_runtime::owner::Owner;
    /// let owner = Owner::new();
    /// let handle = owner.attach(7).ok().unwrap();
    /// let escaped = handle.run(|value, _| value);
    /// ```
    pub fn run<R>(
        &self,
        callback: impl FnOnce(&mut T, &Effects<'_, T>) -> R,
    ) -> Result<R, AccessError> {
        let action = self
            .owner
            .slot
            .borrow_mut()
            .transition(Event::Enter(self.epoch));
        let resource = match action {
            Action::Acquired(resource) => resource,
            Action::Denied(error) => return Err(error),
            _ => unreachable!(),
        };
        let mut lease = Lease {
            owner: self.owner,
            epoch: self.epoch,
            resource: Some(resource),
        };
        let effects = Effects {
            owner: self.owner,
            epoch: self.epoch,
        };
        let result = callback(lease.resource.as_mut().unwrap(), &effects);
        let resource = lease.resource.take().unwrap();
        let action = self.owner.slot.borrow_mut().transition(Event::Return {
            epoch: self.epoch,
            resource,
        });
        match action {
            Action::Attached => Ok(result),
            Action::Retire(resource) => {
                drop(resource);
                // Result may describe a destroyed world: do not publish it.
                Err(AccessError::Stale)
            }
            _ => unreachable!(),
        }
    }
}

impl<T> Effects<'_, T> {
    pub fn is_current(&self) -> bool {
        matches!(*self.owner.slot.borrow(), Slot::Executing { epoch } if epoch == self.epoch)
    }

    /// Execute one adapter effect only while the epoch is current. If a native
    /// callback invalidates it, discard the result and do not run more effects.
    /// The adapter must independently prove that the native call itself tolerates
    /// its reentrant callbacks; these checks cannot repair unsafe native code.
    pub fn run<R>(&self, effect: impl FnOnce() -> R) -> Result<R, AccessError> {
        if !self.is_current() {
            return Err(AccessError::Stale);
        }
        let result = effect();
        if self.is_current() {
            Ok(result)
        } else {
            Err(AccessError::Stale)
        }
    }
}

/// The resource is absent only after successfully returning ownership to Ready.
/// On unwind or invalidation, retire the slot and drop it outside any borrow.
struct Lease<'a, T> {
    owner: &'a Owner<T>,
    epoch: Epoch,
    resource: Option<T>,
}

impl<T> Drop for Lease<'_, T> {
    fn drop(&mut self) {
        if let Some(resource) = self.resource.take() {
            self.owner
                .slot
                .borrow_mut()
                .transition(Event::Abandon(self.epoch));
            drop(resource);
        }
    }
}

#[cfg(test)]
mod tests;
