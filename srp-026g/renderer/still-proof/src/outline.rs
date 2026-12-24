// SPDX-License-Identifier: GPL-3.0-or-later
//! A triangle in the picture, and what a card's 24 bits make of the depth on it.

#[derive(Clone, Copy, Default)]
pub struct Corner {
    /// In pixels, from the left and from the top.
    pub place: [f64; 2],
    /// 1 / the depth ahead. Over a triangle in the picture it is a plane.
    pub nearness: f64,
}

/// Its corners: four where the near plane cuts one off, and one more for each border of the picture.
#[derive(Default)]
pub struct Outline {
    corners: [Corner; 8],
    count: usize,
}

/// What rounding to 24 bits can change of a number.
const ROUNDING: f64 = 1.0 / (1u32 << 24) as f64;

/// So many roundings lie between a corner in view space and its place in the picture.
const STEPS: f64 = 4.0;

impl Outline {
    pub fn push(&mut self, corner: Corner) {
        self.corners[self.count] = corner;
        self.count += 1;
    }

    pub fn corners(&self) -> &[Corner] {
        &self.corners[..self.count]
    }

    /// What of it lies in a picture of this size.
    pub fn within(&self, size: [f64; 2]) -> Self {
        self.cut(|[x, _]| x)
            .cut(|[x, _]| size[0] - x)
            .cut(|[_, y]| y)
            .cut(|[_, y]| size[1] - y)
    }

    /// What lies where `inner` is not below 0.
    fn cut(&self, inner: impl Fn([f64; 2]) -> f64) -> Self {
        let mut left = Self::default();
        let corners = self.corners();
        for (i, here) in corners.iter().enumerate() {
            let next = corners[(i + 1) % corners.len()];
            let (a, b) = (inner(here.place), inner(next.place));
            if a >= 0.0 {
                left.push(*here);
            }
            if (a >= 0.0) != (b >= 0.0) {
                let share = a / (a - b);
                let between = |a: f64, b: f64| a + (b - a) * share;
                left.push(Corner {
                    place: std::array::from_fn(|i| between(here.place[i], next.place[i])),
                    nearness: between(here.nearness, next.nearness),
                });
            }
        }
        left
    }

    /// By how much the nearness at a pixel may be off because a card works out the plane of a triangle in 32 bits.
    ///
    /// Lavapipe cuts a triangle at the picture's borders into pieces with corners of its outline, and works out each
    /// piece's plane for itself (`lp_state_setup.c`). Of a piece 600 pixels long and a fifth of one wide it keeps 12
    /// bits. Which pieces it makes is not looked at here: the worst of all that hold the pixel counts.
    pub fn rounded(&self, at: [f64; 2]) -> f64 {
        let corners = self.corners();
        let mut worst = 0.0_f64;
        for (i, a) in corners.iter().enumerate() {
            for (j, b) in corners.iter().enumerate().skip(i + 1) {
                for c in &corners[j + 1..] {
                    worst = worst.max(piece([a, b, c], at));
                }
            }
        }
        worst
    }

    /// The distance of `at` to the nearest edge, below 0 if `at` is outside. `None` without an outline.
    pub fn inside(&self, at: [f64; 2]) -> Option<f64> {
        let corners = self.corners();
        let mut nearest = f64::INFINITY;
        let (mut left, mut right) = (false, false);
        for (i, Corner { place: from, .. }) in corners.iter().enumerate() {
            let to = corners[(i + 1) % corners.len()].place;
            let along = [to[0] - from[0], to[1] - from[1]];
            let here = [at[0] - from[0], at[1] - from[1]];
            let turn = along[0] * here[1] - along[1] * here[0];
            left |= turn < 0.0;
            right |= turn > 0.0;
            let long = along[0] * along[0] + along[1] * along[1];
            let share = if long > 0.0 {
                ((along[0] * here[0] + along[1] * here[1]) / long).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let away = [here[0] - along[0] * share, here[1] - along[1] * share];
            nearest = nearest.min(away[0].hypot(away[1]));
        }
        nearest
            .is_finite()
            .then_some(if left && right { -nearest } else { nearest })
    }
}

/// [`Outline::rounded`] of one piece, 0 if the pixel is not on it: how the errors of the corners and of each product
/// come through the two gradients, to the first order.
fn piece(corners: [&Corner; 3], at: [f64; 2]) -> f64 {
    let to = |from: &Corner, place: [f64; 2]| [place[0] - from.place[0], place[1] - from.place[1]];
    let cross = |a: [f64; 2], b: [f64; 2]| a[0] * b[1] - a[1] * b[0];
    let [a, b, c] = corners;
    let (ab, ac, here) = (to(a, b.place), to(a, c.place), to(a, at));
    let area = cross(ab, ac);
    let shares = [cross(here, ac) / area, cross(ab, here) / area];
    let on_it = shares[0] >= 0.0 && shares[1] >= 0.0 && shares[0] + shares[1] <= 1.0;
    if !on_it {
        return 0.0;
    }
    let rises = [b.nearness - a.nearness, c.nearness - a.nearness];

    let largest = |of: fn(&Corner) -> f64| corners.into_iter().map(of).fold(0.0, f64::max);
    let coordinate = largest(|corner| corner.place[0].max(corner.place[1]));
    let nearness = largest(|corner| corner.nearness);
    let place_off = 2.0 * STEPS * ROUNDING * coordinate;
    let rise_off = 2.0 * STEPS * ROUNDING * nearness;
    let area_off = place_off * (ab[0].abs() + ab[1].abs() + ac[0].abs() + ac[1].abs())
        + 2.0 * ROUNDING * ((ab[0] * ac[1]).abs() + (ab[1] * ac[0]).abs());

    let mut off = rise_off;
    for (along, across) in [(0, 1), (1, 0)] {
        let products = [rises[0] * ac[across], rises[1] * ab[across]];
        let gradient = (products[0] - products[1]).abs() / area.abs();
        let products_off = rise_off * (ab[across].abs() + ac[across].abs())
            + place_off * (rises[0].abs() + rises[1].abs())
            + 3.0 * ROUNDING * (products[0].abs() + products[1].abs());
        let gradient_off = (products_off + gradient * area_off) / area.abs();
        let away = corners.map(|corner| (at[along] - corner.place[along]).abs());
        off += gradient_off * away.into_iter().fold(0.0, f64::max)
            + 3.0 * ROUNDING * gradient * coordinate;
    }
    // Where nothing is left of the 24 bits, it is still a depth that the piece has.
    let least = corners
        .into_iter()
        .map(|corner| corner.nearness)
        .fold(f64::INFINITY, f64::min);
    off.min(nearness - least + rise_off)
}
