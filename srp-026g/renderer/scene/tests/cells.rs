// SPDX-License-Identifier: GPL-3.0-or-later
//! The cells of a map, held to a look at every one of its lights.

use proptest::prelude::*;
use scene::cells::{Cells, Volume};
use scene::space::WorldBox;
use shaders::cells::GridRow;

proptest! {
    // Each has some hundred thousand cells.
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn a_cell_lists_all_that_reach_a_place_in_the_order_they_came(
        lights in [prop::collection::vec(volume(), 0..20), prop::collection::vec(volume(), 0..20)],
        drawn in prop::option::of((place(), prop::array::uniform3(0.5_f32..150.0))),
        places in prop::collection::vec(place(), 100),
    ) {
        let drawn = drawn.map(|(middle, half)| WorldBox { middle, half });
        let numbered = lights.each_ref().map(|lights| (0..).zip(lights.iter().copied()).collect());
        let cells = Cells::new(drawn, &numbered).expect("few lights");
        prop_assert_eq!(cells.rows.len(), cells.grid.outside as usize + 1);
        // And on the borders of cells, where a volume may just begin.
        let borders = places.iter().map(|place| place.map(|at| (at / 4.0).round() * 4.0));
        for place in places.iter().copied().chain(borders) {
            for (listed, lights) in listed(&cells, place).iter().zip(&lights) {
                prop_assert!(listed.is_sorted_by(|one, next| one < next), "{:?}", listed);
                for (light, volume) in (0..).zip(lights) {
                    let is_there = !reaches(volume, place) || listed.contains(&light);
                    prop_assert!(is_there, "{:?} is not listed at {:?}", volume, place);
                }
            }
        }
    }
}

fn place() -> impl Strategy<Value = [f32; 3]> {
    prop::array::uniform3(-200.0_f32..200.0)
}

fn volume() -> impl Strategy<Value = Volume> {
    let ball = (place(), 0.1_f32..60.0);
    let turns = prop::array::uniform3(-3.0_f64..3.0);
    let boxed = (place(), turns, prop::array::uniform3(0.05_f32..60.0));
    prop_oneof![
        ball.prop_map(|(middle, radius)| Volume::Ball { middle, radius }),
        boxed.prop_map(|(middle, turns, half)| Volume::Box {
            middle,
            axes: axes(turns),
            half,
        }),
    ]
}

/// The map's axes, turned about z, then y, then x.
fn axes([x, y, z]: [f64; 3]) -> [[f32; 3]; 3] {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|[a, b, c]: [f64; 3]| {
        let (a, b) = (a * z.cos() - b * z.sin(), a * z.sin() + b * z.cos());
        let (a, c) = (a * y.cos() + c * y.sin(), c * y.cos() - a * y.sin());
        let (b, c) = (b * x.cos() - c * x.sin(), b * x.sin() + c * x.cos());
        [a, b, c].map(|part| part as f32)
    })
}

fn reaches(volume: &Volume, place: [f32; 3]) -> bool {
    let away = |middle: &[f32; 3]| -> [f64; 3] {
        std::array::from_fn(|axis| f64::from(place[axis]) - f64::from(middle[axis]))
    };
    let along = |way: [f64; 3], of: [f32; 3]| -> f64 {
        way.iter()
            .zip(of)
            .map(|(part, of)| part * f64::from(of))
            .sum()
    };
    match volume {
        Volume::Ball { middle, radius } => {
            let square: f64 = away(middle).iter().map(|part| part * part).sum();
            square.sqrt() <= f64::from(*radius)
        }
        Volume::Box { middle, axes, half } => {
            let away = away(middle);
            (axes.iter().zip(half)).all(|(axis, half)| along(away, *axis).abs() <= f64::from(*half))
        }
    }
}

/// The lights of a place by their kind, found as `cells.wgsl` finds them.
fn listed(cells: &Cells, place: [f32; 3]) -> [Vec<u32>; 2] {
    let GridRow {
        least,
        cells_per_metre,
        count,
        outside,
    } = cells.grid;
    let at: [f32; 3] =
        std::array::from_fn(|axis| ((place[axis] - least[axis]) * cells_per_metre).floor());
    let inside = at
        .iter()
        .zip(count)
        .all(|(at, count)| (0.0..count as f32).contains(at));
    let [x, y, z] = at.map(|at| at as u32);
    let number = if inside {
        (z * count[1] + y) * count[0] + x
    } else {
        outside
    };
    let cell = cells.rows[number as usize];
    let [probes, lights, ..] = cell.counts.to_le_bytes().map(usize::from);
    let entries = &cells.entries[cell.first as usize..][..probes + lights];
    let (probes, lights) = entries.split_at(probes);
    [probes.to_vec(), lights.to_vec()]
}
