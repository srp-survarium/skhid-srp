//! The artefacts that lie in Catch the Artifact, side by side, each with
//! the time until it returns elsewhere. The maps show who has the others.
#![forbid(unsafe_code)]
use super::line::Line;
use super::{Art, ORB, RADIUS, RING, across, circle};
use crate::native::glyphs;
use crate::native::hud::ids::Team;
use crate::native::hud::modes::solo::{Field, Lying};
use crate::native::hud::modes::values::{Moment, Span};
use crate::ui::{Canvas, Item, Scene};
use ui_model::Reply;

struct Marker {
    circle: Canvas,
    /// The ring it was last drawn with.
    ring: Option<f64>,
    left: Line,
    foot: f64,
}

impl Marker {
    fn new(scene: &Scene<'_>, row: Item, art: &Art, at: usize) -> Reply<Self> {
        Ok(Self {
            circle: scene.canvas(row, &format!("circle{at}"))?,
            ring: None,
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
        scene.remove(self.circle)?;
        self.left.remove(scene)
    }

    fn draw(&mut self, scene: &Scene<'_>, lying: Lying, x: f64) -> Reply<()> {
        if scene.position(self.circle)?.0 != x {
            scene.place_x(self.circle, x)?;
        }
        let ring = lying.returns.map_or(0., Span::part_left);
        if self.ring.replace(ring) != Some(ring) {
            scene.draw(self.circle, |pen| {
                circle(pen, glyphs::colour::<Team>(None, None), 0.9, ring);
                glyphs::orb(pen, ORB);
            })?;
        }
        let left = lying.returns.map(|left| left.left().seconds_up().short());
        let edge = RADIUS + RING;
        let line = self
            .left
            .say(scene, &left.unwrap_or_default(), (x, edge + 2.))?;
        self.foot = line.map_or(edge, |foot| foot.max(edge));
        Ok(())
    }
}

pub(super) struct FieldRow {
    node: Item,
    markers: Vec<Marker>,
}

impl FieldRow {
    pub fn new(node: Item) -> Self {
        Self {
            node,
            markers: Vec::new(),
        }
    }

    pub fn draw(
        &mut self,
        scene: &Scene<'_>,
        art: &Art,
        told: Option<&Field>,
        now: Moment,
    ) -> Reply<()> {
        let lying: Vec<Lying> = told
            .into_iter()
            .flat_map(|field| field.lying(now))
            .collect();
        while self.markers.len() > lying.len() {
            if let Some(marker) = self.markers.pop() {
                marker.remove(scene)?;
            }
        }
        for at in self.markers.len()..lying.len() {
            self.markers.push(Marker::new(scene, self.node, art, at)?);
        }
        let count = lying.len();
        for (at, (marker, lying)) in self.markers.iter_mut().zip(lying).enumerate() {
            marker.draw(scene, lying, across(at, count))?;
        }
        Ok(())
    }

    pub fn foot(&self) -> f64 {
        self.markers
            .iter()
            .fold(0., |foot, marker| marker.foot.max(foot))
    }
}
