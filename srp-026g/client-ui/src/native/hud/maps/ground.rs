//! The match's ground in metres, a map's picture in pixels, and the one way
//! from the first to the second.
#![forbid(unsafe_code)]
use super::Spot;
use crate::ui::{Scene, Symbol};
use std::ops::Sub;
use ui_model::Reply;

/// A place on a map, in its picture's pixels. Both maps draw one as one HUD
/// unit.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub(super) struct Pixel {
    pub x: f64,
    pub y: f64,
}

impl Sub for Pixel {
    type Output = Self;

    fn sub(self, origin: Self) -> Self {
        Self {
            x: self.x - origin.x,
            y: self.y - origin.y,
        }
    }
}

impl Pixel {
    /// How far from its middle the corner map shows an object.
    const EDGE: f64 = 105.;

    /// Seen from the corner map's middle: what lies past its edge stands on
    /// the edge, in its direction.
    pub fn kept_inside(self) -> Self {
        // Judged from where the picture has it, on a twentieth of a unit.
        let drawn = |at: f64| (at * 20.).trunc() / 20.;
        let (x, y) = (drawn(self.x), drawn(self.y));
        if x * x + y * y <= Self::EDGE * Self::EDGE {
            return self;
        }
        let direction = y.atan2(-x);
        Self {
            x: -Self::EDGE * direction.cos(),
            y: Self::EDGE * direction.sin(),
        }
    }
}

/// A picture laid over the ground.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Ground {
    /// Pixels a metre, along x and y.
    scale: (f64, f64),
    /// The picture's top left corner.
    pub corner: Pixel,
}

impl Ground {
    fn new(chart: &Chart, (width, height): (f64, f64)) -> Self {
        let side = chart.half * 2.;
        let scale = (width / side, height / side);
        Self {
            scale,
            corner: Pixel {
                x: (chart.middle.x - chart.half) * scale.0,
                y: (chart.middle.y - chart.half) * scale.1,
            },
        }
    }

    /// Where a spot is, from the pixel of the ground's origin.
    pub fn pixel(&self, spot: Spot) -> Pixel {
        Pixel {
            x: spot.x * self.scale.0,
            y: spot.y * self.scale.1,
        }
    }
}

/// A square of ground from above.
struct Chart {
    /// The projects it shows, by the names the game gives them.
    projects: &'static [&'static str],
    /// The bitmap in the movie's art.
    picture: &'static str,
    /// Metres from its middle to each side.
    half: f64,
    middle: Spot,
}

const fn chart(
    projects: &'static [&'static str],
    picture: &'static str,
    half: f64,
    (x, y): (f64, f64),
) -> Chart {
    Chart {
        projects,
        picture,
        half,
        middle: Spot { x, y },
    }
}

/// London, and any map without a picture of its own.
const LONDON: Chart = chart(&["level_09", "v032a_level_09"], "Map_09", 140., (0., 5.));

/// Two charts can share a picture's square and not the picture: the game
/// redrew some maps in the frame they had.
const CHARTS: [Chart; 23] = [
    chart(&["level_01"], "minimap_rudnya", 130., (12.558, 25.774)),
    chart(&["level_02"], "minimap_school", 110., (21.079, -105.098)),
    chart(
        &["level_03", "level_03_rain", "level_03_evn"],
        "minimap_base",
        100.,
        (14., 42.196),
    ),
    chart(&["level_04"], "minimap_zavod", 115., (15., -43.)),
    chart(&["level_05"], "minimap_fort", 90., (-1.096, 14.211)),
    chart(&["level_06"], "Map_06", 100., (30., -109.)),
    chart(&["level_07"], "Map_07", 100., (0., 0.)),
    chart(&["level_08"], "Map_08", 92., (0., -35.)),
    // The 0.69 shooting range.
    chart(&["level_21"], "minimap_shooting_range", 100., (-38., -4.)),
    // Older and later builds' versions of the game's own maps.
    chart(&["v011e_level_03"], "minimap_bv11", 100., (14.23, 42.196)),
    chart(
        &["v011e_level_04"],
        "minimap_zv11e",
        140.,
        (23.302, -43.049),
    ),
    chart(
        &["v021d_level_03"],
        "minimap_v021d_level_03",
        100.,
        (14., 42.196),
    ),
    chart(
        &["v021d_level_05"],
        "minimap_v021d_level_05",
        90.,
        (-10., 14.211),
    ),
    chart(
        &["v021d_level_06"],
        "minimap_v021d_level_06",
        100.,
        (30., -109.),
    ),
    chart(
        &["v044a_level_09"],
        "minimap_v044a_level_09",
        140.,
        (0., 5.),
    ),
    // The STALKER maps.
    chart(
        &["cs_mp_bath"],
        "minimap_cs_mp_bath",
        73.143,
        (-7.02, -15.03),
    ),
    chart(
        &["cs_mp_military_1"],
        "minimap_cs_mp_military_1",
        141.527,
        (-5.845, -12.13),
    ),
    chart(
        &["cs_training_camp"],
        "minimap_cs_training_camp",
        79.709,
        (18.685, -6.53),
    ),
    chart(
        &["cs_mp_rembasa"],
        "minimap_cs_mp_rembasa",
        89.164,
        (2.285, 7.7),
    ),
    chart(
        &["soc_ug_station"],
        "minimap_soc_ug_station",
        139.055,
        (170.25, 53.8),
    ),
    chart(
        &["soc_ug_depository"],
        "minimap_soc_ug_depository",
        73.143,
        (30.285, -6.97),
    ),
    chart(
        &["cs_mp_firestation"],
        "minimap_cs_mp_firestation",
        73.143,
        (-8.48, -14.84),
    ),
    chart(
        &["cop_close_combat"],
        "minimap_cop_close_combat",
        73.143,
        (-418.415, 355.897),
    ),
];

/// A chart whose picture was found in the art.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sheet {
    projects: &'static [&'static str],
    pub picture: Symbol,
    pub ground: Ground,
}

impl Sheet {
    fn new(scene: &Scene<'_>, chart: &Chart) -> Reply<Self> {
        let picture = scene.symbol(chart.picture)?;
        Ok(Self {
            projects: chart.projects,
            picture,
            ground: Ground::new(chart, scene.picture_size(picture)?),
        })
    }
}

pub(super) struct Atlas {
    london: Sheet,
    others: Vec<Sheet>,
}

impl Atlas {
    pub fn new(scene: &Scene<'_>) -> Reply<Self> {
        Ok(Self {
            london: Sheet::new(scene, &LONDON)?,
            others: CHARTS
                .iter()
                .map(|chart| Sheet::new(scene, chart))
                .collect::<Reply<_>>()?,
        })
    }

    pub fn sheet(&self, project: &str) -> Sheet {
        self.others
            .iter()
            .find(|sheet| sheet.projects.contains(&project))
            .copied()
            .unwrap_or(self.london)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spot_keeps_its_place_on_the_picture_at_any_origin() {
        let square = chart(&[], "", 50., (10., -20.));
        let ground = Ground::new(&square, (200., 400.));
        let at = |x, y| ground.pixel(Spot { x, y }) - ground.corner;
        assert_eq!(at(-40., -70.), Pixel { x: 0., y: 0. });
        assert_eq!(at(10., -20.), Pixel { x: 100., y: 200. });
        assert_eq!(at(60., 30.), Pixel { x: 200., y: 400. });
    }

    #[test]
    fn an_object_past_the_edge_stands_on_it_in_its_direction() {
        let inside = Pixel { x: 63., y: -84. };
        assert_eq!(inside.kept_inside(), inside);
        // Past it by less than the picture can tell.
        let on = Pixel { x: 105.04, y: 0. };
        assert_eq!(on.kept_inside(), on);
        for (far, x, y) in [
            ((210., 0.), 105., 0.),
            ((0., -400.), 0., -105.),
            ((-300., 400.), -63., 84.),
        ] {
            let kept = Pixel { x: far.0, y: far.1 }.kept_inside();
            assert!((kept.x - x).abs() < 1e-9 && (kept.y - y).abs() < 1e-9);
        }
    }

    #[test]
    fn every_project_has_one_chart() {
        let mut names: Vec<_> = CHARTS
            .iter()
            .chain([&LONDON])
            .flat_map(|chart| chart.projects)
            .collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}
