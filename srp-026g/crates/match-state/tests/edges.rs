//! The edges: a table at its bound, an empty world, a ring past its rooms, and every row's size
//! and alignment.

use std::mem::MaybeUninit;

use engine_math::GameTime;
use match_state::bounds::KEPT;
use match_state::bullets::{Bullet, Bullets, MAX_BULLETS};
use match_state::column::{Full, Heat, Keep, Row};
use match_state::ring::{Kept, NotKept, Ring};
use match_state::World;

fn boxed_world() -> Box<World> {
    let mut room = Box::<World>::new_uninit();
    World::place(&mut room);
    // SAFETY: `World::place` wrote it.
    unsafe { room.assume_init() }
}

fn a_bullet(id: u32) -> Bullet {
    let mut bullet = Bullet { flight: Row::EMPTY, power: Row::EMPTY, origin: Row::EMPTY };
    bullet.origin.id = id;
    bullet
}

#[test]
fn a_full_table_says_so_and_keeps_what_it_has() {
    let mut world = boxed_world();
    let bullets: &mut Bullets = &mut world.bullets.bullets;
    for id in 0..MAX_BULLETS {
        bullets.push(a_bullet(id as u32)).expect("room below the bound");
    }
    assert_eq!(bullets.push(a_bullet(0)), Err(Full { table: "Bullets", capacity: MAX_BULLETS }));
    assert_eq!(bullets.len(), MAX_BULLETS);
    // An ordered remove: those after it move down, the last row's room is free again.
    let third = bullets.id(2).expect("a live row");
    bullets.remove(third);
    assert_eq!(bullets.len(), MAX_BULLETS - 1);
    assert_eq!(bullets.origin[third].id, 3);
    assert!(bullets.push(a_bullet(7)).is_ok());
}

#[test]
fn an_empty_world_is_written_and_walks_as_a_world_of_no_player() {
    let world = boxed_world();
    let mut bytes = vec![0u8; world_frame::MAX_BODY];
    let len = match_state::encode(&world, &mut bytes).expect("an empty world has bytes");
    let frame = world_frame::Frame::parse(&bytes[..len], world_frame::Places::ALL).expect("its frame walks");
    assert_eq!(frame.slots().mask(), 0);
    assert!(frame.section(world_frame::Section::Physics).bytes.is_empty());
    let mut other = boxed_world();
    other.keep_from(&world);
    assert!(*other == *world);
}

#[test]
fn the_ring_keeps_a_second_of_worlds_and_forgets_the_oldest() {
    let mut rooms: Box<[MaybeUninit<Kept>]> = Box::new_uninit_slice(KEPT);
    assert!(Ring::place(&mut rooms[..KEPT - 1]).is_err());
    let mut ring = Ring::place(&mut rooms).expect("a room for each kept world");
    let mut world = boxed_world();
    let mut other = boxed_world();
    for tick in 0..=KEPT as u32 {
        world.time.set(GameTime(50 * tick));
        world.bullets.head.get_mut().next_id = tick;
        assert!(world.changed());
        ring.keep(&mut world);
        assert!(!world.changed());
    }
    // 22 keeps into 21 rooms: the first is gone, the others are there.
    assert_eq!(ring.restore(GameTime(0), &mut other), Err(NotKept { time: GameTime(0) }));
    assert_eq!(ring.times().count(), KEPT);
    ring.restore(GameTime(50 * 7), &mut other).expect("a kept tick");
    assert_eq!(other.bullets.head.get().next_id, 7);
    // A tick played again replaces its world.
    other.bullets.head.get_mut().next_id = 700;
    ring.keep(&mut other);
    ring.restore(GameTime(50 * 7), &mut world).expect("a kept tick");
    assert_eq!(world.bullets.head.get().next_id, 700);
    assert_eq!(ring.times().count(), KEPT);
    // A load of an older world makes the later ones stale.
    ring.forget_after(GameTime(50 * 7));
    assert_eq!(ring.times().count(), 7);
}

/// Every column's row: plain data that is the same on the 32-bit game and a 64-bit host (no
/// alignment over 4: no `u64`, no `usize`, no pointer). Each row's own size and alignment are
/// asserted where it is declared (`row!`, `state_row!`); here is the table of them all, which
/// `--nocapture` prints: the inventory of the crate's docs.
#[test]
fn every_row_is_plain_and_the_same_on_both_hosts() {
    let mut hot = 0;
    let mut cold = 0;
    World::columns(&mut |column| {
        assert!(column.row_align <= 4, "{}.{} aligns to {}", column.table, column.column, column.row_align);
        assert!(column.row_size % column.row_align == 0);
        let bytes = column.row_size * column.capacity;
        match column.heat {
            Heat::Hot => hot += bytes,
            Heat::Cold => cold += bytes,
        }
        eprintln!(
            "{:<22} {:<26} {:>4} B  align {}  x {:>5} = {:>7} B  {:?}",
            column.table, column.column, column.row_size, column.row_align, column.capacity, bytes, column.heat
        );
    });
    eprintln!("rows at their bounds: hot {hot} B, cold {cold} B; a world's room {} B; the ring's {} B", World::BYTES, Ring::BYTES);
    assert!(hot + cold <= World::BYTES);
}
