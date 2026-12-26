extern crate std;

use super::*;
use std::vec::Vec;

const EYE: [f32; 3] = [1.0, 2.0, 3.0];

#[test]
fn every_ray_is_a_unit_way() {
    for ray in ROOF.iter().chain(&WALLS) {
        let length: f32 = ray.direction.iter().map(|d| d * d).sum();
        assert!((length - 1.0).abs() < 1e-5, "{ray:?}");
    }
}

#[test]
fn a_room_takes_a_roof_and_walls() {
    let roof = |ray: &Ray| ray.direction[1] > 0.5;
    assert_eq!(shut_in(|_| false), 0.0);
    assert_eq!(shut_in(|_| true), 1.0);
    assert_eq!(shut_in(roof), 0.0);
    assert_eq!(shut_in(|ray| !roof(ray)), 0.0);
}

/// The shares frame by frame, the eye walking 2 m/s, the rays turning from open to shut at once.
fn walk_in(frame_ms: u32) -> Vec<(u32, f32)> {
    let mut room = Room::default().step(EYE, 1000, || 0.0);
    (1..=60)
        .map(|frame| {
            let ms = frame * frame_ms;
            let eye = [EYE[0] + 0.002 * ms as f32, EYE[1], EYE[2]];
            room = room.step(eye, 1000 + ms, || 1.0);
            (ms, room.share())
        })
        .collect()
}

#[test]
fn the_change_is_even_and_takes_its_time_at_any_frame_rate() {
    for frame_ms in [25, 20] {
        let shares = walk_in(frame_ms);
        let mut before = 0.0;
        for &(ms, share) in &shares {
            assert!(
                share - before <= frame_ms as f32 / EASE_MS as f32 + 1e-5,
                "{frame_ms} ms: {ms} {share}"
            );
            assert!(share >= before);
            before = share;
        }
        let full = shares.iter().find(|&&(_, share)| share == 1.0).unwrap().0;
        assert!(
            (EASE_MS..=EASE_MS + LOOK_MS).contains(&full),
            "{frame_ms} ms: {full}"
        );
    }
}

#[test]
fn the_place_is_looked_at_now_and_then_not_each_frame() {
    let mut looks = 0;
    let mut room = Room::default();
    for frame in 0..50 {
        room = room.step(EYE, frame * 20, || {
            looks += 1;
            1.0
        });
    }
    assert_eq!((looks, room.share()), (10, 1.0));
}

#[test]
fn a_new_place_is_taken_as_it_is() {
    let room = Room::default().step(EYE, 100, || 1.0);
    assert_eq!(room.share(), 1.0);
    // another man, or a place to start from anew
    assert_eq!(room.step([100.0, 2.0, 3.0], 120, || 0.0).share(), 0.0);
    // the goggles were up for long
    assert_eq!(room.step(EYE, 100 + STALE_MS + 1, || 0.0).share(), 0.0);
    // the clock wraps
    let room = Room::default()
        .step(EYE, u32::MAX - 5, || 1.0)
        .step(EYE, 15, || 1.0);
    assert_eq!(room.share(), 1.0);
}

/// As `night_vision.ps` reads it, in the shader's own precision.
fn read(number: f32) -> (f32, bool, f32) {
    let step = (number - number.floor()) * 61.0;
    let seed = (step + 0.125).floor();
    (
        seed,
        number >= 1.0,
        ((step - seed - 0.25) * 2.0).clamp(0.0, 1.0),
    )
}

#[test]
fn the_shader_reads_back_seed_marks_and_room() {
    for frame in 0..130 {
        for marks in [false, true] {
            for room in [0.0, 0.01, 0.5, 0.99, 1.0] {
                let (seed, marked, share) = read(seed_marks_room(frame, marks, room));
                assert_eq!((seed, marked), ((frame % 61) as f32, marks));
                assert!((share - room).abs() < 1e-3, "{frame} {room}: {share}");
            }
            // a game that sends no share
            let (seed, _, share) = read((frame % 61) as f32 / 61.0 + if marks { 1.0 } else { 0.0 });
            assert_eq!(seed, (frame % 61) as f32);
            assert!(share < 1e-3, "{frame}: {share}");
        }
    }
}
