//! Research's units side by side: the letter on the owner's colour, the
//! capture round it, the time left of that under it and the alarm over it.
#![forbid(unsafe_code)]
use super::line::Line;
use super::{Art, LARGER, RADIUS, RING, across};
use crate::native::glyphs::{AlarmSign, Face, FaceSize};
use crate::native::hud::ids::Team;
use crate::native::hud::modes::research::{Alert, Research, Unit};
use crate::native::hud::modes::values::Moment;
use crate::ui::{Canvas, Item, Scene};
use ui_model::Reply;

const FACE: FaceSize = FaceSize {
    radius: RADIUS,
    ring: RING,
    letter: RADIUS,
    dark: 0.45,
    cover: 0.9,
};

struct Marker {
    unit: Item,
    circle: Canvas,
    /// What the circle was last drawn from.
    face: Option<Face>,
    sign: AlarmSign,
    alert: Option<Alert>,
    left: Line,
    foot: f64,
}

impl Marker {
    fn new(scene: &Scene<'_>, row: Item, art: &Art, at: usize) -> Reply<Self> {
        /// The art of an alarm covers the circle with its ring.
        const SIGN: f64 = 2. * (RADIUS + RING) / 54.;
        let unit = scene.group(row, &format!("unit{at}"))?;
        let corner = (-54. * SIGN / 2., -53. * SIGN / 2.);
        Ok(Self {
            unit,
            circle: scene.canvas(unit, "circle")?,
            face: None,
            sign: AlarmSign::new(scene, unit, art.alarms, SIGN, corner)?,
            alert: None,
            left: Line::new(
                scene,
                row,
                &art.time.clone().sized(16.),
                &format!("left{at}"),
            )?,
            foot: 0.,
        })
    }

    fn remove(self, scene: &Scene<'_>) -> Reply<()> {
        scene.remove(self.unit)?;
        self.left.remove(scene)
    }

    fn draw(
        &mut self,
        scene: &Scene<'_>,
        unit: &Unit,
        own: Team,
        alert: Option<Alert>,
        x: f64,
    ) -> Reply<()> {
        let size = if unit.here { LARGER } else { 1. };
        scene.place_x(self.unit, x)?;
        scene.scale(self.unit, size)?;
        let face = unit.face(own);
        if self.face.replace(face) != Some(face) {
            scene.draw(self.circle, |pen| face.draw(pen, &FACE))?;
        }
        // One that goes on pulses on, from frame to frame.
        if self.alert != alert {
            self.sign.show(scene, alert.map(|alert| alert.alarm))?;
            self.alert = alert;
        }
        let left = unit.left.map(|left| left.seconds_up().short());
        let circle = (RADIUS + RING) * size;
        let line = self
            .left
            .say(scene, &left.unwrap_or_default(), (x, circle))?;
        self.foot = line.map_or(circle, |foot| foot.max(circle));
        Ok(())
    }
}

pub(super) struct UnitRow {
    node: Item,
    markers: Vec<Marker>,
}

impl UnitRow {
    pub fn new(node: Item) -> Self {
        Self {
            node,
            markers: Vec::new(),
        }
    }

    pub fn draw(&mut self, scene: &Scene<'_>, art: &Art, told: Option<&Research>) -> Reply<()> {
        let count = told.map_or(0, |told| told.units().count());
        while self.markers.len() > count {
            if let Some(marker) = self.markers.pop() {
                marker.remove(scene)?;
            }
        }
        for at in self.markers.len()..count {
            self.markers.push(Marker::new(scene, self.node, art, at)?);
        }
        let Some(told) = told else {
            return Ok(());
        };
        for (at, (marker, (unit, alert))) in self.markers.iter_mut().zip(told.units()).enumerate() {
            marker.draw(scene, unit, told.own(), alert, across(at, count))?;
        }
        Ok(())
    }

    pub fn pulse(&self, scene: &Scene<'_>, told: Option<&Research>, now: Moment) -> Reply<()> {
        let alerts = told.into_iter().flat_map(Research::units);
        for (marker, (_, alert)) in self.markers.iter().zip(alerts) {
            if let Some(alert) = alert {
                marker.sign.fade(scene, alert.alpha(now))?;
            }
        }
        Ok(())
    }

    pub fn foot(&self) -> f64 {
        self.markers
            .iter()
            .fold(0., |foot, marker| marker.foot.max(foot))
    }
}
