use mission_rule::{LightSource, MapLight};

use super::*;

/// The levels of the sky of the Courier's three lights (`lights.kdl`), by `mission_rule::sky_level`.
const START: f32 = 0.0308;
const CAMP: f32 = 0.0266;
const DEEP: f32 = 0.018;

const WAYS: [Way; 5] = [Way::Still, Way::CrouchedStill, Way::CrouchedWalk, Way::Walk, Way::Sprint];

const FIRE: MapLight = MapLight { at: [0.0, 1.0, 0.0], reach_m: 6.0, source: LightSource::Hearth(0) };

fn lit(level: f32, flash: Flash, fires: &[MapLight], feet: [f32; 3]) -> Lit {
    Lit::at(level, flash, fires.iter(), feet).expect("night")
}

/// How far somebody at `x` of the line through the fire is seen from 20 m before him.
fn seen(lit: Lit, eyes: Eyes, way: Way) -> Option<f32> {
    lit.seen_within_m(eyes, way, [0.0, 30.0], [0.0, 10.0]).map(f32::round)
}

#[test]
fn a_bare_eye_sees_by_the_hour_and_the_way_he_goes() {
    for (level, metres) in [
        (DEEP, [7.0, 5.0, 6.0, 9.0, 14.0]),
        (CAMP, [14.0, 10.0, 12.0, 19.0, 28.0]),
        (START, [16.0, 12.0, 14.0, 22.0, 32.0]),
    ] {
        assert_eq!(WAYS.map(|way| hour_m(level, way)), metres, "{level}");
    }
    // Darker than the darkest is no darker, and between two hours it goes on evenly.
    assert_eq!(hour_m(0.001, Way::Still), 7.0);
    let dusk = hour_m(0.1, Way::Still);
    assert!(30.0 < dusk && dusk < 45.0, "{dusk}");
}

#[test]
fn by_day_there_is_nothing_of_it() {
    assert_eq!(Lit::at(DAY_LEVEL, Flash::None, [].iter(), [0.0; 3]), None);
    assert_eq!(Lit::at(1.5, Flash::Loud, [FIRE].iter(), [0.0; 3]), None);
}

#[test]
fn by_a_fire_he_is_seen_almost_as_by_day_and_at_its_end_as_the_hour_has_it() {
    for (away_m, metres) in [(0.5, 40.0), (3.0, 40.0), (4.4, 25.0), (6.0, 7.0), (9.0, 7.0)] {
        let lit = lit(DEEP, Flash::None, &[FIRE], [away_m, 0.0, 0.0]);
        assert_eq!(lit.seen_within_m(Eyes::Bare, Way::Still, [away_m, 30.0], [away_m, 0.0]).map(f32::round), Some(metres), "{away_m}");
    }
}

#[test]
fn a_fire_behind_him_makes_a_shape_of_him() {
    let lit = lit(DEEP, Flash::None, &[FIRE], [0.0, 0.0, 10.0]);
    // He stands 10 m before the fire.
    assert_eq!(seen(lit, Eyes::Bare, Way::CrouchedStill), Some(30.0));
    // Looked at from beside, or with the fire at the looker's back, nothing stands behind him.
    for from in [[20.0, 10.0], [0.0, -10.0]] {
        assert_eq!(lit.seen_within_m(Eyes::Bare, Way::CrouchedStill, from, [0.0, 10.0]).map(f32::round), Some(5.0), "{from:?}");
    }
}

#[test]
fn a_shot_gives_him_away_and_a_silenced_one_only_so_far() {
    let shot = |flash| lit(DEEP, flash, &[], [0.0, 0.0, 10.0]);
    assert_eq!(seen(shot(Flash::Loud), Eyes::Bare, Way::Still), None);
    assert_eq!(seen(shot(Flash::Silenced), Eyes::Bare, Way::Still), Some(20.0));
    assert_eq!(seen(shot(Flash::Silenced), Eyes::NightGlass, Way::Still), Some(63.0));
}

#[test]
fn through_night_vision_nine_tenths_of_the_day_whatever_the_hour_and_the_way() {
    for level in [START, CAMP, DEEP] {
        for way in WAYS {
            assert_eq!(seen(lit(level, Flash::None, &[], [0.0; 3]), Eyes::NightGlass, way), Some(63.0));
        }
    }
}

#[test]
fn a_lamp_far_above_chest_height_does_not_silhouette_horizontally() {
    let high_lamp = MapLight { at: [0.0, 6.0, 0.0], reach_m: 6.0, source: LightSource::Lamp(0) };
    let l = lit(DEEP, Flash::None, &[high_lamp], [0.0, 0.0, 10.0]);
    assert_eq!(seen(l, Eyes::Bare, Way::CrouchedStill), Some(5.0));
}
