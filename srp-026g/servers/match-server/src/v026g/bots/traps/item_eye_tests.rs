use super::*;
use super::aim::{dir, item_ahead_m, item_eye};

/// [fix-team trap pose] The ray starts ahead of the feet as the posed clip has it: 0.159 m at the stop standing (the worlds
/// measure 0.135-0.17 m), less as the view rises, about none level; straight up by `view::eye_height`.
#[test]
fn the_trap_ray_starts_ahead_of_the_feet_by_the_view() {
    let stop = super::super::pitch::Pitch::new(-1.0).elevation();
    assert!((item_ahead_m(false, stop) - 0.159).abs() < 1e-3);
    assert!((item_ahead_m(true, stop) - 0.117).abs() < 1e-3);
    let mid = super::super::pitch::Pitch::new(-0.75).elevation();
    assert!((item_ahead_m(false, mid) - 0.137).abs() < 1e-3, "{}", item_ahead_m(false, mid));
    assert!(item_ahead_m(false, 0.3).abs() < 0.05);
    let feet = Vec3::new(1.0, 2.0, 3.0);
    let eye = item_eye(feet, 0.0, false, 0.0, stop);
    let d = dir(0.0);
    assert!((eye.x - feet.x - d[0] * 0.159).abs() < 1e-3 && (eye.z - feet.z - d[1] * 0.159).abs() < 1e-3);
    assert!((eye.y - feet.y - super::super::view::eye_height(false, 0.0, stop)).abs() < 1e-6);
}
