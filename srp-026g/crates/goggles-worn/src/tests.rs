use super::*;

/// Dictionary ids of the game's data: a helmet with a mount, a soft hat and a balaclava.
const HELMET: u16 = 114;
const SOFT_HAT: u16 = 1821;
const MASK: u16 = 350;

fn on(helmet: Option<u16>, mask: Option<u16>) -> Headwear {
    Headwear { helmet, mask }
}

#[test]
fn the_table_is_in_order_and_every_face_has_a_bare_head() {
    let keys = table::FITS.map(|(face, item, _)| (face, item));
    assert!(keys.windows(2).all(|pair| pair[0] < pair[1]));
    for face in 0..table::FACES {
        assert!(row(face, 0).is_some_and(|fit| !fit.mount && fit.up.is_some()));
    }
}

#[test]
fn every_seat_is_a_turn_near_the_head_bone() {
    for (_, _, fit) in &table::FITS {
        for seat in core::iter::once(fit.down).chain(fit.up) {
            let length: f32 = seat.turn.iter().map(|part| part * part).sum();
            assert!((length - 1.0).abs() < 1e-3, "{seat:?}");
            assert!(seat.at.iter().all(|way| way.abs() < 0.35), "{seat:?}");
        }
    }
}

#[test]
fn a_mount_holds_them_and_else_they_lie_over_what_stands_out_farthest() {
    let bare = fit(0, on(None, None)).unwrap();
    assert!(fit(0, on(Some(HELMET), Some(MASK))).unwrap().mount);
    let hat = fit(0, on(Some(SOFT_HAT), None)).unwrap();
    let masked = fit(0, on(Some(SOFT_HAT), Some(MASK))).unwrap();
    assert!(!hat.mount && !masked.mount);
    assert!(masked.shift >= hat.shift.max(bare.shift));
}

#[test]
fn a_face_or_a_thing_never_measured_counts_as_the_first_face_and_a_bare_head() {
    assert_eq!(fit(200, on(None, None)), fit(0, on(None, None)));
    assert_eq!(fit(3, on(Some(60_000), None)), fit(3, on(None, None)));
}

#[test]
fn every_seat_names_a_harness_of_its_own_model() {
    for (_, _, fit) in &table::FITS {
        for seat in core::iter::once(fit.down).chain(fit.up) {
            assert!(usize::from(seat.harness()) < table::HARNESSES.len());
            assert!(seat.harness_path().to_bytes().starts_with(b"props/mission/nvg_worn_"));
        }
    }
}

#[test]
fn a_mount_goes_with_its_helmet_and_straps_stay_on_the_head() {
    let helmet = on(Some(HELMET), None);
    let mounted = worn(0, helmet, true, true).unwrap();
    assert!(mounted.on_fallen_headwear);
    assert_eq!(mounted.seat, fit(0, helmet).unwrap().down);
    let strapped = worn(0, on(Some(SOFT_HAT), None), true, true).unwrap();
    assert!(!strapped.on_fallen_headwear);
    assert_eq!(strapped.seat, fit(0, on(None, None)).unwrap().down);
}

#[test]
fn only_a_camera_at_his_head_is_his_own_eyes() {
    let head = [10.0, 1.6, -3.0];
    assert!(is_own_view(Some([10.1, 1.65, -3.1]), head));
    assert!(!is_own_view(Some([10.0, 2.4, -5.0]), head), "an orbit of a man who lies");
    assert!(!is_own_view(None, head), "the camera is on another");
}
