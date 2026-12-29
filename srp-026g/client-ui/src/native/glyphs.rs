//! What the markers in the world and the HUD draw alike: the letter and the
//! ring of a research unit with the sign of its alarm, the artefact's orb,
//! and the colours of both.
#![forbid(unsafe_code)]
use crate::ui::{Item, Pen, Scene, Symbol};
use std::f64::consts::PI;
use ui_model::Reply;

const OWN: u32 = 0x3D9AE8;
const ENEMY: u32 = 0xE8443D;
const NOBODY: u32 = 0x8A8A8A;
const WHITE: u32 = 0xFFFFFF;
/// The artefact's light.
pub(super) const ARTEFACT: u32 = 0xF4E6A2;
/// Freeze Tag: a frozen player's name and arrow.
pub(super) const FROZEN: u32 = 0x66C2FF;

/// Whose a unit is, as the viewer sees it.
pub(super) fn colour<Team: PartialEq>(team: Option<Team>, own: Option<Team>) -> u32 {
    match team {
        None => NOBODY,
        Some(_) if team == own => OWN,
        Some(_) => ENEMY,
    }
}

/// A research unit's name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Letter {
    A,
    B,
    C,
}

impl Letter {
    /// By the unit's id in the match, C for every later one.
    pub fn of(unit: u32) -> Self {
        match unit {
            0 => Self::A,
            1 => Self::B,
            _ => Self::C,
        }
    }

    /// White, `h` high, around the middle.
    pub fn draw(self, pen: &mut Pen<'_>, h: f64) {
        let w = h * 0.7;
        pen.stroke(2., WHITE, 1.);
        match self {
            Self::A => {
                pen.move_to(-w / 2., h / 2.);
                pen.line_to(0., -h / 2.);
                pen.line_to(w / 2., h / 2.);
                pen.move_to(-w / 4., h / 8.);
                pen.line_to(w / 4., h / 8.);
            }
            Self::B => {
                pen.move_to(-w / 2., h / 2.);
                pen.line_to(-w / 2., -h / 2.);
                pen.line_to(w / 6., -h / 2.);
                pen.curve_to(w / 2., -h / 2., w / 2., -h / 4.);
                pen.curve_to(w / 2., 0., w / 6., 0.);
                pen.line_to(-w / 2., 0.);
                pen.move_to(w / 6., 0.);
                pen.curve_to(w / 2., 0., w / 2., h / 4.);
                pen.curve_to(w / 2., h / 2., w / 6., h / 2.);
                pen.line_to(-w / 2., h / 2.);
            }
            Self::C => {
                pen.move_to(w / 2., -h / 3.);
                pen.curve_to(w / 3., -h / 2., 0., -h / 2.);
                pen.curve_to(-w / 2., -h / 2., -w / 2., 0.);
                pen.curve_to(-w / 2., h / 2., 0., h / 2.);
                pen.curve_to(w / 3., h / 2., w / 2., h / 3.);
            }
        }
        pen.no_stroke();
    }
}

/// An arc from the top, clockwise, `part` of the way round. It lies on the
/// circle of this radius, `width` out from it.
pub(super) fn ring(pen: &mut Pen<'_>, radius: f64, width: f64, part: f64, colour: u32) {
    let steps = (part * 48.).ceil().max(1.) as u32;
    let at = |i: u32, radius: f64| {
        let angle = -PI / 2. + 2. * PI * part * f64::from(i) / f64::from(steps);
        (angle.cos() * radius, angle.sin() * radius)
    };
    pen.fill(colour, 1.);
    let (x, y) = at(0, radius + width);
    pen.move_to(x, y);
    for i in 1..=steps {
        let (x, y) = at(i, radius + width);
        pen.line_to(x, y);
    }
    for i in (0..=steps).rev() {
        let (x, y) = at(i, radius);
        pen.line_to(x, y);
    }
    pen.end_fill();
}

/// A research unit as the HUD draws it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Face {
    pub letter: Letter,
    /// Its owner's.
    pub colour: u32,
    /// The part done of the capture under way, and the colour of who takes
    /// it.
    pub ring: Option<(f64, u32)>,
}

/// The measures of a face: the maps have small ones, the row under the match
/// bar large ones.
pub(super) struct FaceSize {
    pub radius: f64,
    /// The width of the ring round it, dark where none runs.
    pub ring: f64,
    pub letter: f64,
    /// How much the dark and the colour cover.
    pub dark: f64,
    pub cover: f64,
}

impl Face {
    pub(super) fn draw(self, pen: &mut Pen<'_>, size: &FaceSize) {
        pen.fill(0, size.dark);
        pen.circle(0., 0., size.radius + size.ring);
        pen.end_fill();
        pen.fill(self.colour, size.cover);
        pen.circle(0., 0., size.radius);
        pen.end_fill();
        if let Some((part, colour)) = self.ring {
            ring(pen, size.radius, size.ring, part, colour);
        }
        self.letter.draw(pen, size.letter);
    }
}

/// What is wrong at a research unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Alarm {
    /// Both teams are inside.
    Contested,
    /// The enemy alone is inside and takes it, from us or from nobody.
    EnemyTakes,
}

impl Alarm {
    /// The alpha of its sign so many milliseconds after it began: 1, and 0
    /// half a pulse later.
    pub fn pulse(ms: u32) -> f64 {
        /// The sign fades out and in again once in this time.
        const PULSE: u32 = 2000;
        let phase = f64::from(ms % PULSE) / f64::from(PULSE);
        (1. - phase * 2.).abs()
    }
}

/// The art of the alarms.
#[derive(Clone, Copy)]
pub(super) struct AlarmArt {
    swords: Symbol,
    warning: Symbol,
}

impl AlarmArt {
    pub fn new(scene: &Scene<'_>) -> Reply<Self> {
        Ok(Self {
            swords: scene.symbol("ResearchSwords")?,
            warning: scene.symbol("ResearchWarning")?,
        })
    }
}

/// The sign over a unit: crossed swords while both teams are inside, a
/// warning while the enemy alone takes it.
pub(super) struct AlarmSign {
    node: Item,
    swords: Item,
    warning: Item,
}

impl AlarmSign {
    /// Hidden. `corner` is where its art begins, 54 x 53 at this scale.
    pub fn new(
        scene: &Scene<'_>,
        unit: Item,
        art: AlarmArt,
        scale: f64,
        corner: (f64, f64),
    ) -> Reply<Self> {
        let node = scene.group(unit, "alert")?;
        scene.scale(node, scale)?;
        scene.place(node, corner.0, corner.1)?;
        scene.show(node, false)?;
        Ok(Self {
            node,
            swords: scene.picture(node, art.swords, "swords")?,
            warning: scene.picture(node, art.warning, "warning")?,
        })
    }

    /// Another alarm, at its brightest, or none.
    pub fn show(&self, scene: &Scene<'_>, alarm: Option<Alarm>) -> Reply<()> {
        scene.show(self.node, alarm.is_some())?;
        scene.fade(self.node, 1.)?;
        if let Some(alarm) = alarm {
            scene.show(self.swords, alarm == Alarm::Contested)?;
            scene.show(self.warning, alarm == Alarm::EnemyTakes)?;
        }
        Ok(())
    }

    pub fn fade(&self, scene: &Scene<'_>, alpha: f64) -> Reply<()> {
        scene.fade(self.node, alpha)
    }
}

/// The artefact: a core in its halo of this radius.
pub(super) fn orb(pen: &mut Pen<'_>, radius: f64) {
    lit_orb(pen, radius, [0.85, 1., 0.9]);
}

/// The artefact while there is none in the world.
pub(super) fn dim_orb(pen: &mut Pen<'_>, radius: f64) {
    lit_orb(pen, radius, [0.35, 0.4, 0.3]);
}

/// The alphas are the halo's, the core's and its highlight's.
fn lit_orb(pen: &mut Pen<'_>, radius: f64, [halo, core, highlight]: [f64; 3]) {
    pen.stroke((radius * 0.16).max(1.), ARTEFACT, halo);
    pen.circle(0., 0., radius);
    pen.no_stroke();
    pen.fill(ARTEFACT, core);
    pen.circle(0., 0., radius * 0.56);
    pen.end_fill();
    pen.fill(WHITE, highlight);
    pen.circle(-radius * 0.18, -radius * 0.18, radius * 0.2);
    pen.end_fill();
}
