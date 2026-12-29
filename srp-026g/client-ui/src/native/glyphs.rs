//! What the markers in the world and the HUD draw alike: the letter and the
//! ring of a research unit, the artefact's orb, and the colours of both.
#![forbid(unsafe_code)]
use crate::ui::Pen;
use std::f64::consts::PI;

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

/// The artefact: a core in its halo of this radius.
pub(super) fn orb(pen: &mut Pen<'_>, radius: f64) {
    pen.stroke((radius * 0.16).max(1.), ARTEFACT, 0.85);
    pen.circle(0., 0., radius);
    pen.no_stroke();
    pen.fill(ARTEFACT, 1.);
    pen.circle(0., 0., radius * 0.56);
    pen.end_fill();
    pen.fill(WHITE, 0.9);
    pen.circle(-radius * 0.18, -radius * 0.18, radius * 0.2);
    pen.end_fill();
}
