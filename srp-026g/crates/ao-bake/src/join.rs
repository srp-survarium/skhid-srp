//! What a coarse texel holds of the map's own light: what the ambient light the game draws there is multiplied by, beside
//! the received share.
//!
//! The ambient lights that add are lamps of a kind: their authors put that light there, and a room may have no other. So
//! it stays where it is, with the share of it the near faces leave open; what those give back of it is in the traced light.
//!
//! A probe's picture already has all of the map's lights in it, at a level its authors chose, so the traced light is never
//! added to it. What a probe gives in all stays, and is split: the traced light is a part of it, as and where the rays bring
//! it, and what is missing to the authors' level comes from nowhere, over all the probe lights, with the shade the bake has
//! there without the map's own light. Where the rays bring more than the authors gave in all, each place first has the
//! smaller of the two, and what is over that is cut: a room gets no less for the sun in another room of its probe.
//! The ambient lights that tint change the probes' light alone, and go with it.

use std::collections::HashMap;

use crate::lights::{Lights, Part, PartAt, Surface};
use crate::look::{Point, View};
use crate::math::Vec3;
use crate::paint::brightness;
use crate::shine::MIRRORS;

/// What comes to a place, over the share it receives of an even light: the game multiplies that in for each pixel.
#[derive(Clone, Copy, Debug)]
pub struct Comes {
    /// The traced light, as the ambient light counts it: less what is mirrored.
    pub traced: Vec3,
    /// The share the faces near it leave open.
    pub open: f32,
    /// The tint of an even light there.
    pub tint: Vec3,
}

/// The colour of the share a place receives of an even light, at a brightness of 1; `None`: no light comes there.
pub fn tint(colour: Vec3) -> Option<Vec3> {
    let bright = brightness(colour.array());
    (bright > 0.0).then(|| colour * (1.0 / bright))
}

impl Comes {
    /// The least received share to divide by: under it the parts are a few rays each.
    const LEAST: f32 = 0.02;

    /// Of what a point sees: [`View::light`], [`View::colour`], [`View::open`] and [`View::shine`], or their means.
    pub fn over(received: f32, colour: Vec3, open: f32, shine: Vec3) -> Option<Self> {
        (received > Self::LEAST).then_some(())?;
        Some(Self {
            traced: shine * ((1.0 - MIRRORS) / received),
            open: open / received,
            tint: tint(colour)?,
        })
    }

    fn of(view: &View) -> Option<Self> {
        Self::over(view.light, view.colour, view.open, view.shine)
    }
}

/// How the map's own light is joined to the game's.
#[derive(Clone, Copy, Debug)]
pub enum Join<'a> {
    /// The probes' light split into what the rays bring and what comes from nowhere.
    Spread(&'a Means),
    /// The traced light in place of the probes'.
    Alone,
}

impl Join<'_> {
    /// What the texel at `at`, with this normal, holds of what comes there; `None`: the game draws no light there that could
    /// be multiplied to it.
    pub fn holds(&self, lights: &Lights, at: Vec3, normal: Vec3, comes: &Comes) -> Option<Vec3> {
        let ambient = lights.ambient(&surface(at, normal));
        let of_probes = match self {
            Self::Spread(means) => means.split(&ambient.parts, normal, comes),
            Self::Alone => comes.traced,
        };
        let all = (of_probes + Vec3::from_array(ambient.placed) * comes.open).array();
        let light = ambient.light;
        (light.iter().all(|&light| light > 0.0))
            .then(|| Vec3::from_array(std::array::from_fn(|i| all[i] / light[i])))
    }

    /// How many times as bright as with the tint of an even light the ambient light of a point is.
    pub fn changes(&self, lights: &Lights, point: &Point, view: &View) -> Option<f32> {
        let comes = Comes::of(view)?;
        let light = lights.ambient(&surface(point.at, point.normal)).light;
        let bright = |held: Vec3| brightness(Vec3::from_array(light).times(held).array());
        let held = self.holds(lights, point.at, point.normal, &comes)?;
        Some(bright(held) / bright(comes.tint))
    }
}

fn surface(point: Vec3, normal: Vec3) -> Surface {
    Surface {
        point,
        normal,
        f0: MIRRORS,
    }
}

/// The three of the six ways (+x, -x, +y, -y, +z, -z) a unit normal is made of, with its shares.
fn ways(normal: Vec3) -> [(usize, f32); 3] {
    let normal = normal.array();
    std::array::from_fn(|axis| {
        let part = normal[axis];
        (2 * axis + usize::from(part < 0.0), part * part)
    })
}

/// What each probe, and what is under them, gives in all, by the six ways a surface can face: a probe gives a floor
/// another light than a ceiling, and so does the traced light.
#[derive(Clone, Debug, Default)]
pub struct Means(HashMap<Part, [Given; 6]>);

/// Sums over the surfaces that a probe lights, of what they receive.
#[derive(Clone, Copy, Debug, Default)]
struct Given {
    /// The probe's light, with the shade.
    authored: Vec3,
    /// The traced light, by the probe's shares, up to that at each place ([`Own`]), and what is over it.
    within: Vec3,
    over: Vec3,
}

/// What a probe's light is made of.
#[derive(Clone, Copy, Debug, Default)]
struct Split {
    /// How much is taken of the traced light within the probe's own, and of what is over it.
    within: f32,
    over: f32,
    /// How much of the probe's own light is left, from nowhere.
    nowhere: Vec3,
}

/// One factor for the traced light, the most at which it brings no colour over the `light`; at most 1. A colour's own
/// measure would take the hue out of a coloured lamp's light.
fn within(light: Vec3, traced: Vec3) -> f32 {
    let (light, traced) = (light.array(), traced.array());
    let most = |i: usize| {
        if traced[i] > 0.0 {
            (light[i] / traced[i]).max(0.0)
        } else {
            1.0
        }
    };
    (0..3).map(most).fold(1.0, f32::min)
}

impl Given {
    /// The traced light as it is; where that is more than the authors gave in all, what is over their light at each place is
    /// cut. Each colour is then filled up to what they gave.
    fn split(&self) -> Split {
        if self.authored == Vec3::default() {
            // Nothing of the probe was counted: it stays as it is.
            return Split {
                within: 0.0,
                over: 0.0,
                nowhere: Vec3::new(1.0, 1.0, 1.0),
            };
        }
        let over = within(self.authored - self.within, self.over);
        let taken = (self.within + self.over * over).array();
        let authored = self.authored.array();
        let left = |i: usize| {
            if authored[i] > 0.0 {
                (1.0 - taken[i] / authored[i]).max(0.0)
            } else {
                1.0
            }
        };
        Split {
            within: 1.0,
            over,
            nowhere: Vec3::from_array(std::array::from_fn(left)),
        }
    }
}

/// What a probe gives one place, over the received share there.
struct Own {
    /// Its light, with the tint.
    light: Vec3,
    /// The traced light by its share: what is within its own, and what is over that.
    within: Vec3,
    over: Vec3,
}

impl Own {
    fn of(own: &PartAt, comes: &Comes) -> Self {
        let light = Vec3::from_array(own.light).times(comes.tint);
        let traced = comes.traced * own.share;
        let factor = within(light, traced);
        Self {
            light,
            within: traced * factor,
            over: traced * (1.0 - factor),
        }
    }
}

impl Means {
    /// Of what the points see.
    pub fn of(lights: &Lights, points: &[Point], views: &[View]) -> Self {
        let mut means = Self::default();
        for (point, view) in points.iter().zip(views) {
            if let Some(comes) = Comes::of(view) {
                let ambient = lights.ambient(&surface(point.at, point.normal));
                means.add(&ambient.parts, point.normal, view.light, &comes);
            }
        }
        means
    }

    /// Counts what comes to a point of a surface.
    fn add(&mut self, parts: &[PartAt], normal: Vec3, received: f32, comes: &Comes) {
        for part in parts {
            let own = Own::of(part, comes);
            let given = self.0.entry(part.part).or_default();
            for (way, share) in ways(normal) {
                let (given, much) = (&mut given[way], share * received);
                given.authored = given.authored + own.light * much;
                given.within = given.within + own.within * much;
                given.over = given.over + own.over * much;
            }
        }
    }

    /// The light in place of the probes', over the received share.
    fn split(&self, parts: &[PartAt], normal: Vec3, comes: &Comes) -> Vec3 {
        parts.iter().fold(Vec3::default(), |sum, part| {
            let given = self.0.get(&part.part).copied().unwrap_or_default();
            let mut split = Split::default();
            for (way, share) in ways(normal) {
                let one = given[way].split();
                split.within += one.within * share;
                split.over += one.over * share;
                split.nowhere = split.nowhere + one.nowhere * share;
            }
            let own = Own::of(part, comes);
            let traced = own.within * split.within + own.over * split.over;
            sum + traced + own.light.times(split.nowhere)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::{Kind, Rgb, Source};
    use crate::shine::Shine;
    use crate::shine::tests::{added, under};

    const UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    const DOWN: Vec3 = Vec3::new(0.0, -1.0, 0.0);
    const DIM: Part = Part::Probe(0);
    const BRIGHT: Part = Part::Probe(1);
    const WHITE: Rgb = [1.0; 3];

    fn comes(tint: Rgb, traced: Rgb) -> Comes {
        Comes {
            traced: Vec3::from_array(traced),
            open: 1.0,
            tint: Vec3::from_array(tint),
        }
    }

    fn own(part: Part, share: f32, light: Rgb) -> PartAt {
        PartAt {
            part,
            share,
            light: light.map(|light| light * share),
        }
    }

    fn sum(parts: &[PartAt]) -> Rgb {
        std::array::from_fn(|i| parts.iter().map(|own| own.light[i]).sum())
    }

    #[track_caller]
    fn near(a: Vec3, b: Rgb, by: f32) {
        let off = |i: usize| (a.array()[i] - b[i]).abs();
        assert!((0..3).all(|i| off(i) <= by * b[i].max(1e-3)), "{a:?} {b:?}");
    }

    /// A floor through two probes, one ten times as bright as the other, which go over into each other in its middle third.
    fn floor() -> impl Iterator<Item = (f32, Vec<PartAt>)> {
        (0..=300).map(|step| {
            let along = step as f32 / 300.0;
            let share = (along * 3.0 - 1.0).clamp(0.0, 1.0);
            let parts = vec![
                own(DIM, 1.0 - share, [0.1, 0.08, 0.06]),
                own(BRIGHT, share, [1.0, 1.0, 0.5]),
            ];
            (along, parts)
        })
    }

    #[test]
    fn a_floor_lit_evenly_keeps_the_games_light_where_two_probes_overlap() {
        // Under the authors' level, between that of the two, and over both; a ceiling's is another.
        for traced in [[0.05, 0.02, 0.01], [0.3, 0.4, 0.2], [3.0, 2.0, 1.0]] {
            let (on_floor, on_ceiling) = (comes(WHITE, traced), comes(WHITE, [0.2; 3]));
            let mut means = Means::default();
            for (along, parts) in floor() {
                // What stands near closes a part of the light, not of the same share of it everywhere.
                means.add(&parts, UP, 0.3 + 0.7 * along, &on_floor);
                means.add(&parts, DOWN, 1.0, &on_ceiling);
            }
            for (_, parts) in floor() {
                near(means.split(&parts, UP, &on_floor), sum(&parts), 1e-3);
                near(means.split(&parts, DOWN, &on_ceiling), sum(&parts), 1e-3);
            }
        }
    }

    #[test]
    fn each_probe_gives_as_much_as_before_and_nothing_jumps() {
        // The dim probe's mean is under that of the traced light, the bright one's over it.
        let at = |along: f32| comes([1.1, 1.0, 0.7], [0.1 + along * along, 0.2 + along, 0.1]);
        let mut means = Means::default();
        for (along, parts) in floor() {
            means.add(&parts, UP, 1.0, &at(along));
        }
        assert!(means.0[&DIM][2].split().over < 0.5);
        assert_eq!(means.0[&BRIGHT][2].split().over, 1.0);
        let (mut before, mut after) = (Vec3::default(), Vec3::default());
        let mut last: Option<Vec3> = None;
        for (along, parts) in floor() {
            let light = means.split(&parts, UP, &at(along));
            before = before + Vec3::from_array(sum(&parts)).times(at(along).tint);
            after = after + light;
            if let Some(last) = last {
                near(light, last.array(), 0.1);
            }
            last = Some(light);
        }
        near(after, before.array(), 1e-3);
    }

    /// Counts and splits a probe of white light over places that these traced lights come to.
    fn split_over(traced: &[Rgb]) -> Vec<Vec3> {
        let probe = [own(DIM, 1.0, WHITE)];
        let mut means = Means::default();
        for &traced in traced {
            means.add(&probe, UP, 1.0, &comes(WHITE, traced));
        }
        let split = |&traced: &Rgb| means.split(&probe, UP, &comes(WHITE, traced));
        traced.iter().map(split).collect()
    }

    #[test]
    fn a_room_gets_no_less_for_the_sun_in_another_of_its_probe() {
        // A room by a window, one that light comes to from there, and a dark one.
        let light = split_over(&[[9.0; 3], [1.2; 3], [0.4; 3]]);
        // Within the authors' light come 1, 1 and 0.4; of the 8.2 over it 0.6 are left to their sum.
        near(light[0], [1.0 + 8.0 * 0.6 / 8.2; 3], 1e-5);
        near(light[1], [1.0 + 0.2 * 0.6 / 8.2; 3], 1e-5);
        near(light[2], [0.4; 3], 1e-5);
    }

    #[test]
    fn at_the_authors_sum_and_under_it_the_traced_light_is_whole() {
        // Their sum is 2 for the two places: the traced light's is that, then a half of it.
        let at = split_over(&[[1.7, 1.8, 1.6], [0.3, 0.2, 0.4]]);
        near(at[0], [1.7, 1.8, 1.6], 1e-5);
        near(at[1], [0.3, 0.2, 0.4], 1e-5);
        let under = split_over(&[[0.9; 3], [0.1; 3]]);
        near(under[0], [0.9 + 0.5; 3], 1e-5);
        near(under[1], [0.1 + 0.5; 3], 1e-5);
        // A little over it is a little less.
        let over = split_over(&[[1.7; 3], [0.301; 3]]);
        near(over[0], [1.7; 3], 2e-3);
    }

    #[test]
    fn a_coloured_lamp_keeps_its_hue_and_the_probe_its_own() {
        const LAMP: Rgb = [8.0, 4.0, 2.0];
        let light = split_over(&[LAMP, [0.0; 3]]);
        // The lamp's light is cut as one: at the authors' red its green is a half and its blue a quarter, and what is over
        // that brings red to the sum of both places. Green and blue are filled up over both.
        near(light[0], [2.0, 1.0 + 0.5, 0.5 + 0.75], 1e-5);
        near(light[1], [0.0, 0.5, 0.75], 1e-5);
        // As strong everywhere, it brings its red alone, and the probe's light is as before.
        for light in split_over(&[LAMP, LAMP]) {
            near(light, WHITE, 1e-5);
        }
    }

    #[test]
    fn a_probe_nothing_was_counted_of_stays_as_it_is() {
        let mut means = Means::default();
        let lit = comes([1.2, 1.0, 0.8], [5.0; 3]);
        means.add(&[own(DIM, 1.0, WHITE)], UP, 1.0, &lit);
        for (part, normal) in [(DIM, DOWN), (BRIGHT, UP), (Part::Under, UP)] {
            let light = means.split(&[own(part, 1.0, WHITE)], normal, &lit);
            assert_eq!(light, lit.tint);
        }
    }

    fn lights(kinds: Vec<Kind>) -> Lights {
        let source = |kind| Source {
            name: String::new(),
            kind,
            fixture: None,
        };
        Lights {
            sources: kinds.into_iter().map(source).collect(),
            ..Shine::none().lights
        }
    }

    #[test]
    fn with_no_light_of_its_own_a_map_is_as_without_this() {
        let lights = lights(vec![under([0.3, 0.7, 0.2])]);
        let seen = |i: usize| {
            let part = i as f32 / 100.0;
            View {
                light: 0.03 + 0.9 * part,
                colour: Vec3::new(0.1 + part, 0.3, 0.2 + 0.5 * part),
                open: 0.02 + 0.5 * part,
                ..View::default()
            }
        };
        let views: Vec<View> = (0..100).map(seen).collect();
        let point = |i: usize| Point {
            at: Vec3::default(),
            skip: 0.0,
            normal: [UP, DOWN, Vec3::new(0.6, 0.0, -0.8)][i % 3],
            way: 0,
            face: UP,
            model: 0,
        };
        let points: Vec<Point> = (0..100).map(point).collect();
        let means = Means::of(&lights, &points, &views);
        for (point, view) in points.iter().zip(&views) {
            let comes = Comes::of(view).unwrap();
            let held = Join::Spread(&means).holds(&lights, point.at, point.normal, &comes);
            near(held.unwrap(), tint(view.colour).unwrap().array(), 2e-7);
        }
    }

    /// Of the received share a third is what near faces give back.
    #[test]
    fn an_ambient_light_stays_where_it_is_with_the_open_share() {
        let lights = lights(vec![added([0.2, 0.4, 0.8])]);
        let holds = |join: Join, traced: f32| {
            let colour = Vec3::new(0.6, 0.6, 0.6);
            let shine = Vec3::new(1.0, 2.0, 4.0) * (traced / (1.0 - MIRRORS));
            let comes = Comes::over(0.6, colour, 0.4, shine).unwrap();
            join.holds(&lights, Vec3::default(), UP, &comes).unwrap()
        };
        let means = Means::default();
        near(holds(Join::Spread(&means), 0.06), [2.0 / 3.0; 3], 1e-5);
        near(holds(Join::Alone, 0.0), [2.0 / 3.0; 3], 1e-5);
        // The traced light is beside it there.
        near(holds(Join::Alone, 0.06), [2.0 / 3.0 + 0.5; 3], 1e-5);
    }
}
