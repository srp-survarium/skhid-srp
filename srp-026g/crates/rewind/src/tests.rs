use super::*;

fn t(ms: u32) -> Time {
    Time(ms)
}

fn age(ms: u32) -> Age {
    Age::new(ms).unwrap()
}

fn level(ms: u32) -> Level {
    Level::of_ms(ms).unwrap()
}

fn close(a: Vec3, b: Vec3) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
}

/// A runner along +x at 5 m/s from x = 0 at 1000 ms: his roots at 1000..=1150.
fn runner() -> Ring {
    let mut ring = Ring::EMPTY;
    for n in 0..4 {
        ring.record(t(1000 + 50 * n), [0.25 * n as f32, 0.0, 0.0]);
    }
    ring
}

#[test]
fn the_ring_keeps_the_last_four_grid_points() {
    let mut ring = runner();
    assert_eq!(ring.roots().count(), 4);
    // the fifth overwrites the first's slot
    ring.record(t(1200), [1.0, 0.0, 0.0]);
    let mut times: [u32; 4] = [0; 4];
    for (n, root) in ring.roots().enumerate() {
        times[n] = root.at.0;
    }
    times.sort();
    assert_eq!(times, [1050, 1100, 1150, 1200]);
    // off the grid: nothing
    ring.record(t(1210), [9.0, 9.0, 9.0]);
    assert!(ring.roots().all(|r| r.feet != [9.0; 3]));
    // no place: nothing, the slot keeps its root
    let before = ring;
    ring.record(t(1200), [f32::NAN, 0.0, 0.0]);
    ring.record(t(1200), [0.0, f32::INFINITY, 0.0]);
    assert_eq!(ring.roots().count(), before.roots().count());
    assert!(ring.roots().any(|r| r.at == t(1200) && r.feet == [1.0, 0.0, 0.0]));
    // a step taken again (a rollback) writes its own slot again
    ring.record(t(1200), [1.5, 0.0, 0.0]);
    assert!(ring.roots().any(|r| r.at == t(1200) && r.feet == [1.5, 0.0, 0.0]));
    assert_eq!(ring.roots().count(), 4);
}

#[test]
fn a_frame_lerps_between_the_roots() {
    // a frame at 1170, the runner at x = 0.85 (he goes on at 5 m/s)
    let path = Path::new(&runner(), t(1170), [0.85, 0.0, 0.0], Knot::NOW, t(0));
    assert_eq!(path.reach(), 170);
    assert!(close(path.back_at(0.0), [0.0; 3]));
    // 10 ms back, between now and the root at 1150 (20 ms back): half of 0.1
    assert!(close(path.back_at(10.0), [0.05, 0.0, 0.0]));
    // 45 ms back: at 1125, between 1150 (x 0.75) and 1100 (x 0.5), x 0.625
    assert!(close(path.back_at(45.0), [0.85 - 0.625, 0.0, 0.0]), "{:?}", path.back_at(45.0));
    // exactly a root: its place
    assert!(close(path.back_at(120.0), [0.85 - 0.25, 0.0, 0.0]));
    // beyond the oldest root (1000, 170 ms back): there, no further
    assert!(close(path.back_at(250.0), [0.85, 0.0, 0.0]));
    // no number of ms: where he is
    assert!(close(path.back_at(f32::NAN), [0.0; 3]));
}

#[test]
fn a_bullets_step_starts_at_its_move() {
    // the step 1150 -> 1200, its move 0.25 (the controller's): the ring's
    // roots before the step's start, the start's own root left to the move
    let mut ring = runner();
    ring.record(t(1200), [1.0, 0.0, 0.0]); // a root of the step itself: not before its start
    let first = Knot { ms: 50, back: [0.25, 0.0, 0.0] };
    let path = Path::new(&ring, t(1200), [1.0, 0.0, 0.0], first, t(0));
    assert_eq!(path.knots[..path.len].iter().map(|k| k.ms).collect::<std::vec::Vec<_>>(), [50, 100, 150]);
    assert!(close(path.back_at(50.0), [0.25, 0.0, 0.0]));
    assert!(close(path.back_at(75.0), [0.375, 0.0, 0.0]));
    assert!(close(path.back_at(100.0), [0.5, 0.0, 0.0]));
    assert!(close(path.back_at(150.0), [0.75, 0.0, 0.0]));
    assert!(close(path.back_at(200.0), [0.75, 0.0, 0.0]), "the ring's end (1000's slot is 1200's now): no further");
}

#[test]
fn a_life_starts_the_path() {
    // spawned at 1050: the roots of 1000 and 1050 may be his last life's
    let path = Path::new(&runner(), t(1170), [0.85, 0.0, 0.0], Knot::NOW, t(1050));
    assert_eq!(path.reach(), 70, "only the roots after his spawn");
    assert!(close(path.back_at(150.0), [0.85 - 0.5, 0.0, 0.0]), "held at the first root of his life");
    // spawned now: no root, where he is
    let path = Path::new(&runner(), t(1170), [0.85, 0.0, 0.0], Knot::NOW, t(1170));
    assert!(close(path.back_at(100.0), [0.0; 3]));
}

#[test]
fn the_clock_wraps() {
    // grid times across the wrap: 2^32 is no multiple of 50, slots may
    // clash, each root keeps its time
    let base = u32::MAX - (u32::MAX % 50) - 100; // a grid time 100+ ms before the wrap
    let mut ring = Ring::EMPTY;
    let mut at = base;
    let mut times = std::vec::Vec::new();
    for _ in 0..4 {
        ring.record(t(at), [times.len() as f32, 0.0, 0.0]);
        times.push(at);
        at = at.wrapping_add(50);
    }
    let now = t(times[3].wrapping_add(20));
    let path = Path::new(&ring, now, [3.0, 0.0, 0.0], Knot::NOW, t(base.wrapping_sub(1000)));
    // every root read back by its time through the wrap, those kept
    for (n, &time) in times.iter().enumerate() {
        let ms = now.since(t(time)).unwrap();
        if ring.roots().any(|r| r.at.0 == time) {
            assert!(close(path.back_at(ms as f32), [3.0 - n as f32, 0.0, 0.0]), "{n}");
        }
    }
    // the time difference itself
    assert_eq!(t(10).since(t(u32::MAX - 9)), Some(20));
    assert_eq!(t(u32::MAX - 9).since(t(10)), None, "set back");
    assert!(t(10).after(t(u32::MAX - 9)) && !t(10).after(t(10)));
    // a root from a clock set back (after now) is none
    let mut ring = Ring::EMPTY;
    ring.record(t(2000), [5.0, 0.0, 0.0]);
    let path = Path::new(&ring, t(1170), [0.0; 3], Knot::NOW, t(0));
    assert_eq!(path.reach(), 0);
    // nor one further than the reach
    let path = Path::new(&runner(), t(1500), [0.0; 3], Knot::NOW, t(0));
    assert_eq!(path.reach(), 0);
}

#[test]
fn ages_levels_and_the_cap() {
    assert_eq!(Age::new(150), Some(Age::MAX));
    assert_eq!(Age::new(151), None);
    assert_eq!(Cap::new(0), None, "no cap of nothing: such a match has no entry");
    assert_eq!(Cap::new(150), Some(Cap::MAX));
    assert_eq!(Cap::new(151), None, "past the ring");
    assert_eq!(Level::at_least(age(0)).age(), age(0));
    assert_eq!(Level::at_least(age(1)).age(), age(15));
    assert_eq!(Level::at_least(age(30)).age(), age(30));
    assert_eq!(Level::at_least(age(149)).age(), age(150));
    assert_eq!(Level::at_least(age(30)).younger(2), Some(Level::ZERO));
    assert_eq!(Level::at_least(age(15)).younger(2), None);
    for ms in 0..=200 {
        let level = Level::of_ms(ms);
        assert_eq!(level.is_some(), ms % 15 == 0 && ms <= 150, "{ms}");
        if let Some(level) = level {
            assert_eq!(level.age().ms(), ms);
        }
    }
}

#[test]
fn a_match_without_the_entry_is_todays() {
    // no entry: nothing is rewound, whatever a game declared
    assert_eq!(View::from_entry(None), Some(View::Present));
    assert_eq!(View::default(), View::Present);
    assert_eq!(View::Present.entry(), None);
    assert_eq!(View::Present.age(age(150)), Age::ZERO);
    // the entry's two bytes: the cap 1..=150, the forward share 0..=100
    let view = View::from_entry(Some(&[100, 40])).unwrap();
    assert_eq!(view, View::Confirmed(Rule { cap: Cap::new(100).unwrap(), forward: Forward::new(40).unwrap() }));
    assert_eq!(view.entry(), Some([100, 40]));
    assert_eq!(view.age(age(140)), age(100));
    assert_eq!(view.age(age(60)), age(60));
    assert_eq!(view.age(Age::ZERO), Age::ZERO, "nothing declared: today's test");
    // every pair a server writes reads back; no other is a view
    for cap in 0..=255u8 {
        for forward in 0..=255u8 {
            let read = View::from_entry(Some(&[cap, forward]));
            assert_eq!(read.is_some(), (1..=150).contains(&cap) && forward <= 100, "{cap} {forward}");
            if let Some(read) = read {
                assert_eq!(read.entry(), Some([cap, forward]));
            }
        }
    }
    assert_eq!(View::from_entry(Some(&[])), None);
    assert_eq!(View::from_entry(Some(&[100])), None);
    assert_eq!(View::from_entry(Some(&[100, 0, 0])), None);
}

#[test]
fn a_target_is_shown_forward_of_his_confirmed_place() {
    // the runner at 5 m/s, a frame at 1170: 0.1 m back at 1150, 0.35 at 1100
    let path = Path::new(&runner(), t(1170), [0.85, 0.0, 0.0], Knot::NOW, t(0));
    // moved on by nothing: the past place, bit for bit
    for ms in [0.0, 10.0, 45.0, 120.0, 250.0, f32::NAN] {
        for on in [0.0, -1.0, f32::NAN] {
            assert_eq!(path.shown_back(ms, on).map(f32::to_bits), path.back_at(ms).map(f32::to_bits));
        }
    }
    // the draw: 45 ms old, moved on by all 45 at his speed then: where he is
    assert!(close(path.shown_back(45.0, 45.0), [0.0; 3]), "{:?}", path.shown_back(45.0, 45.0));
    assert!(close(path.shown_back(120.0, 120.0), [0.0; 3]));
    // half of the age: half way
    assert!(close(path.shown_back(100.0, 50.0), [0.25, 0.0, 0.0]));
    // the hit test: an age of 90 and a crossing 30 ms before the step's end are
    // 120 ms back, moved on by the age alone: where he stood at the crossing
    assert!(close(path.shown_back(120.0, 90.0), [0.15, 0.0, 0.0]));
    // the share of an age
    assert_eq!(Forward::WHOLE.of(age(90)), 90.0);
    assert_eq!(Forward::new(50).unwrap().of(age(90)), 45.0);
    assert_eq!(Forward::NONE.of(age(90)), 0.0);
    assert_eq!(Forward::new(101), None);
    // he stood until 1100 and ran from there: 75 ms old he is shown from the
    // step he ran in, 125 ms old from the one he stood in
    let mut ring = Ring::EMPTY;
    for (at, x) in [(1000, 0.0), (1050, 0.0), (1100, 0.0), (1150, 0.25)] {
        ring.record(t(at), [x, 0.0, 0.0]);
    }
    let path = Path::new(&ring, t(1200), [0.5, 0.0, 0.0], Knot::NOW, t(0));
    assert!(close(path.shown_back(75.0, 75.0), [0.0; 3]));
    assert!(close(path.shown_back(125.0, 125.0), [0.5, 0.0, 0.0]), "he stood: shown where he stood");
    // beyond the ring, or nearer than its first knot: no speed known, the place itself
    assert_eq!(path.shown_back(400.0, 150.0), path.back_at(400.0));
    assert_eq!(path.shown_back(0.0, 150.0), [0.0; 3]);
}

#[test]
fn a_kit_choices_byte_is_a_kit_an_age_or_not_ours() {
    for value in 0..=255u8 {
        match Choice::parse(value) {
            Choice::Kit(kit) => assert!(value < 3 && kit.get() == value),
            Choice::Age(level) => {
                assert!((3..=13).contains(&value));
                assert_eq!(Choice::age_byte(level), value);
                assert_eq!(level.age().ms(), u32::from(value - 3) * 15);
            }
            Choice::Other => assert!(value >= 14, "{value}"),
        }
    }
    // another patch's byte is not an age
    assert_eq!(Choice::parse(0x80), Choice::Other);
}

#[test]
fn a_declaration_is_in_force_after_its_tick() {
    let at = t(5000);
    let v60 = Choice::age_byte(level(60));
    let declared = Declared::Never.step(Some((at, v60)));
    let p = Place::new(3).unwrap();
    assert_eq!(declared.age_for(t(4990), p), Age::ZERO, "fired before it: the age before");
    assert_eq!(declared.age_for(at, p), Age::ZERO, "at its tick: before");
    assert_eq!(declared.age_for(t(5001), p), age(60));
    // found again at the next steps: nothing changes
    assert_eq!(declared.step(Some((at, v60))), declared);
    // a kit choice newer than it, or nothing: as it was
    assert_eq!(declared.step(Some((t(5100), 1))), declared);
    assert_eq!(declared.step(None), declared);
    // a byte that is not ours, or an age at a time off the grid: as it was
    assert_eq!(declared.step(Some((t(5100), 0x80))), declared);
    assert_eq!(declared.step(Some((t(5100), 200))), declared);
    assert_eq!(declared.step(Some((t(5110), v60 + 1))), declared);
    // a newer one: the old for shots before it
    let v120 = Choice::age_byte(level(120));
    let next = declared.step(Some((t(6000), v120)));
    assert_eq!(next, Declared::Since { before: level(60), now: level(120), at: t(6000) });
    assert_eq!(next.age_for(t(5999), p), age(60));
    assert_eq!(next.age_for(t(6020), p), age(120));
    // across the wrap
    let before_wrap = u32::MAX - u32::MAX % 50;
    let wrapped = Declared::Never.step(Some((t(before_wrap), v60)));
    assert_eq!(wrapped.age_for(t(10), p), age(60));
    assert_eq!(wrapped.age_for(t(before_wrap - 20), p), Age::ZERO);
}

#[test]
fn records_round_trip_and_refuse_what_they_never_write() {
    let now = t(4200);
    let record = Record {
        ring: runner(),
        declared: Declared::Since { before: level(30), now: level(90), at: t(4000) },
    };
    let bytes = record.encode();
    assert_eq!(bytes.len(), 73);
    assert_eq!(Record::decode(&bytes, now), Ok(record));
    assert_eq!(Record::decode(&Record::EMPTY.encode(), now), Ok(Record::EMPTY));
    assert_eq!(Record::EMPTY.encode(), {
        let mut empty = [0; Record::SIZE];
        empty[0] = 1;
        empty
    });
    // floats bit for bit
    let mut ring = Ring::EMPTY;
    ring.record(t(50), [f32::MIN_POSITIVE / 2.0, -0.0, 1.5]);
    let odd = Record { ring, declared: Declared::Never };
    let back = Record::decode(&odd.encode(), now).unwrap();
    assert_eq!(
        back.ring.roots().next().unwrap().feet.map(f32::to_bits),
        [(f32::MIN_POSITIVE / 2.0).to_bits(), 0x8000_0000, 1.5f32.to_bits()]
    );
    let wrong = |at: usize, value: u8| {
        let mut b = bytes;
        b[at] = value;
        Record::decode(&b, now)
    };
    assert_eq!(wrong(0, 2), Err(Fault::Version(2)));
    assert_eq!(wrong(1, 0x1F), Err(Fault::Mask(0x1F)), "a fifth slot");
    assert_eq!(wrong(2, 0x01), Err(Fault::RootTime { slot: 0 }), "a root off the grid");
    assert_eq!(wrong(66, 2), Err(Fault::Declared(2)));
    assert_eq!(wrong(67, 31), Err(Fault::Age { ms: 31 }), "an age that is no level");
    assert_eq!(wrong(68, 165), Err(Fault::Age { ms: 165 }), "an age past the most");
    let mut empty = Record::EMPTY.encode();
    empty[10] = 1;
    assert_eq!(Record::decode(&empty, now), Err(Fault::EmptySlot { slot: 0 }), "an empty slot's bytes are zeros");
    let mut never = Record::EMPTY.encode();
    never[70] = 1;
    assert_eq!(Record::decode(&never, now), Err(Fault::Declared(0)), "nothing after never");
    // a root in another slot than its time's
    let mut moved = bytes;
    moved[2..6].copy_from_slice(&1050u32.to_le_bytes());
    assert_eq!(Record::decode(&moved, now), Err(Fault::RootTime { slot: 0 }));
    // a coordinate that is no number: slot 1 holds 1050's root, its y at 2 + 16 + 8
    let mut nowhere = bytes;
    nowhere[26..30].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
    assert_eq!(Record::decode(&nowhere, now), Err(Fault::RootPlace { slot: 1 }));
    // a world older than what it holds: a root of 1150, a declaration of 4000
    assert_eq!(Record::decode(&bytes, t(1100)), Err(Fault::RootTime { slot: 3 }));
    assert_eq!(Record::decode(&bytes, t(3999)), Err(Fault::DeclaredTime));
    let mut off_grid = bytes;
    off_grid[69..73].copy_from_slice(&4010u32.to_le_bytes());
    assert_eq!(Record::decode(&off_grid, now), Err(Fault::DeclaredTime), "declared at a grid time");
    assert_eq!(Record::decode(&bytes, t(4000)), Ok(record), "at its own time");
    // a game's own load has no world time to hold them against; the rest as ever
    assert_eq!(Record::decode_checked(&bytes), Ok(record));
    assert_eq!(Record::decode_checked(&off_grid), Err(Fault::DeclaredTime));
    assert_eq!(Record::decode_checked(&nowhere), Err(Fault::RootPlace { slot: 1 }));
}
