use super::*;
use std::{
    boxed::Box,
    panic::{AssertUnwindSafe, catch_unwind},
    rc::Rc,
};

struct Resource(Rc<Cell<u32>>);
impl Drop for Resource {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

fn resource() -> (Resource, Rc<Cell<u32>>) {
    let drops = Rc::new(Cell::new(0));
    (Resource(drops.clone()), drops)
}

#[test]
fn non_copy_resources_are_reused_then_released_once() {
    let owner = Owner::new();
    let (resource, drops) = resource();
    let handle = owner.attach(resource).ok().unwrap();
    assert_eq!(handle.run(|_, fx| fx.run(|| 42)), Ok(Ok(42)));
    assert_eq!(handle.run(|_, _| 43), Ok(43));
    assert_eq!(drops.get(), 0);
    handle.invalidate();
    handle.invalidate();
    assert_eq!(drops.get(), 1);
    assert_eq!(
        handle.run(|_, _| panic!("stale callback ran")),
        Err(AccessError::Stale)
    );
}

#[test]
fn reset_inside_effect_revokes_immediately_but_defers_cleanup() {
    let owner = Owner::new();
    let (r, drops) = resource();
    let handle = owner.attach(r).ok().unwrap();
    let result = handle.run(|_, fx| {
        assert_eq!(
            fx.run(|| {
                handle.invalidate();
                assert_eq!(drops.get(), 0);
                assert!(!fx.is_current());
                handle.invalidate();
                assert!(matches!(
                    owner.attach(Resource(drops.clone())),
                    Err(AttachError::Occupied(_))
                ));
                99
            }),
            Err(AccessError::Stale)
        );
        assert_eq!(
            fx.run(|| panic!("effect ran after destruction")),
            Err(AccessError::Stale)
        );
        42
    });
    assert_eq!(result, Err(AccessError::Stale));
    // The refused new resource and the original are each dropped once.
    assert_eq!(drops.get(), 2);
    let new = owner.attach(Resource(drops.clone())).ok().unwrap();
    new.invalidate();
    assert_eq!(drops.get(), 3);
}

#[test]
fn recursive_mutation_is_rejected_without_losing_the_owner() {
    let owner = Owner::new();
    let h = owner.attach(7).ok().unwrap();
    assert_eq!(
        h.run(|n, _| {
            assert_eq!(
                h.run(|_, _| panic!("aliased mutation")),
                Err(AccessError::Reentrant)
            );
            *n += 1;
        }),
        Ok(())
    );
    assert_eq!(h.run(|n, _| *n), Ok(8));
}

#[test]
fn replacement_cannot_revalidate_old_handles() {
    let owner = Owner::new();
    let old = owner.attach(5).ok().unwrap();
    old.invalidate();
    let new = owner.attach(5).ok().unwrap();
    old.invalidate(); // A delayed destroy callback must leave the replacement live.
    assert_eq!(
        old.run(|_, _| panic!("old epoch revived")),
        Err(AccessError::Stale)
    );
    assert_eq!(new.run(|n, _| *n), Ok(5));
    let other = Owner::new();
    let other_handle = other.attach(9).ok().unwrap();
    new.invalidate();
    assert_eq!(other_handle.run(|n, _| *n), Ok(9));
}

#[test]
fn epoch_exhaustion_does_not_wrap() {
    let owner = Owner::new();
    owner.next.set(NextEpoch::Available(Epoch(u64::MAX)));
    let last = owner.attach(1).ok().unwrap();
    assert_eq!(last.run(|n, _| *n), Ok(1));
    last.invalidate();
    assert!(matches!(owner.attach(2), Err(AttachError::Exhausted(2))));
    assert_eq!(last.run(|_, _| ()), Err(AccessError::Stale));
}

#[test]
fn unwinding_a_callback_releases_resources_and_allows_fresh_attach() {
    let owner = Owner::new();
    let (r, drops) = resource();
    let h = owner.attach(r).ok().unwrap();
    assert!(catch_unwind(AssertUnwindSafe(|| h.run(|_, _| panic!("callback")))).is_err());
    assert_eq!(drops.get(), 1);
    assert_eq!(h.run(|_, _| ()), Err(AccessError::Stale));
    assert!(owner.attach(Resource(drops.clone())).is_ok());
}

#[test]
fn cleanup_can_reenter_without_borrowing_the_retired_slot() {
    struct Reenter<'a>(&'a Owner<Reenter<'a>>, &'a Cell<u32>);
    impl Drop for Reenter<'_> {
        fn drop(&mut self) {
            self.0.invalidate(Epoch(0));
            self.1.set(self.1.get() + 1);
        }
    }
    // The adapter's owner has a stable address for its process lifetime.
    let drops = Box::leak(Box::new(Cell::new(0)));
    let owner = Box::leak(Box::new(Owner::new()));
    let h = owner.attach(Reenter(owner, drops)).ok().unwrap();
    h.invalidate();
    assert_eq!(drops.get(), 1);
    assert_eq!(h.run(|_, _| ()), Err(AccessError::Stale));
}

#[test]
fn synchronous_entries_capture_the_current_epoch_without_reviving_revoked_work() {
    let owner = Owner::new();
    assert!(owner.current().is_none());
    let old = owner.attach(1).ok().unwrap();
    assert_eq!(owner.current().unwrap().run(|n, _| *n), Ok(1));
    assert_eq!(
        old.run(|_, _| {
            let reentered = owner.current().unwrap();
            assert_eq!(reentered.run(|_, _| ()), Err(AccessError::Reentrant));
            reentered.invalidate();
            assert_eq!(
                owner.current().unwrap().run(|_, _| ()),
                Err(AccessError::Stale)
            );
        }),
        Err(AccessError::Stale)
    );
    assert!(owner.current().is_none());
    let fresh = owner.attach(2).ok().unwrap();
    old.invalidate();
    assert_eq!(fresh.run(|n, _| *n), Ok(2));
}

#[test]
fn replacement_during_callback_is_bounded_and_old_work_cannot_revoke_it() {
    let owner = Owner::new();
    let old = owner.attach(1).ok().unwrap();
    let result = old.run(|_, effects| {
        let first = owner.replace(2).ok().unwrap();
        assert_eq!(first.run(|_, _| ()), Err(AccessError::Reentrant));
        let latest = owner.replace(3).ok().unwrap();
        assert_eq!(first.run(|_, _| ()), Err(AccessError::Stale));
        old.invalidate();
        first.invalidate();
        assert_eq!(owner.current().unwrap().token(), latest.token());
        assert!(!effects.is_current());
        latest.token()
    });
    assert_eq!(result, Err(AccessError::Stale));
    assert_eq!(owner.current().unwrap().run(|value, _| *value), Ok(3));
    assert_eq!(old.run(|_, _| ()), Err(AccessError::Stale));
}

#[test]
fn destruction_cancels_a_pending_replacement_and_unwind_publishes_one() {
    let owner = Owner::new();
    let old = owner.attach(1).ok().unwrap();
    assert_eq!(
        old.run(|_, _| {
            let pending = owner.replace(2).ok().unwrap();
            pending.invalidate();
        }),
        Err(AccessError::Stale)
    );
    assert!(owner.current().is_none());
    let old = owner.attach(3).ok().unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = old.run(|_, _| {
            owner.replace(4).ok().unwrap();
            panic!("replace then unwind");
        });
    }));
    assert!(result.is_err());
    assert_eq!(owner.current().unwrap().run(|value, _| *value), Ok(4));
}

#[test]
fn identity_query_distinguishes_revoked_lease_from_current_pending_attachment() {
    let owner = Owner::new();
    let old = owner.attach(1).ok().unwrap();
    assert!(old.is_current());
    assert_eq!(
        old.run(|_, _| {
            assert!(old.is_current());
            old.invalidate();
            assert_eq!(owner.current().unwrap().token(), old.token());
            assert!(!old.is_current());
            let pending = owner.replace(2).ok().unwrap();
            assert!(!old.is_current() && pending.is_current());
            assert_eq!(pending.run(|_, _| ()), Err(AccessError::Reentrant));
            pending.invalidate();
            assert!(!pending.is_current());
            assert!(!owner.current().unwrap().is_current());
        }),
        Err(AccessError::Stale)
    );
    assert!(owner.current().is_none() && !old.is_current());
    let next = owner.replace(3).ok().unwrap();
    assert!(next.is_current() && !old.is_current());
    next.invalidate();
    assert!(!next.is_current());
}
