//! Research's units where they are on the screen: the unit's letter in a
//! circle of its owner's colour, a ring as far round as the running
//! capture, corner brackets while the game's own player stands inside,
//! and one pulsing alert: crossed swords while both teams are inside, a
//! warning while the enemy alone advances. One size at any distance.
#![forbid(unsafe_code)]
use super::message::{Research, Team, Unit};
use crate::ui::{Canvas, Item, Pen, Scene, Symbol};
use std::f64::consts::PI;
use ui_model::Reply;

const OWN: u32 = 0x3D9AE8;
const ENEMY: u32 = 0xE8443D;
const NOBODY: u32 = 0x8A8A8A;
const WHITE: u32 = 0xFFFFFF;

/// Translucent, so players and scenery stay readable through a unit.
const ALPHA: f64 = 0.55;
const FILL_ALPHA: f64 = 0.12;
/// Pixels across: plain, and while the game's own player is inside.
const SIZE: f64 = 24.;
const SIZE_INSIDE: f64 = 34.;
/// Pixels above the unit's point on the screen.
const LIFT: f64 = 5.;

// The drawing's own units.
const RADIUS: f64 = 12.;
const RING: f64 = 3.;
/// The alert's 54 x 53 art over a 46 px circle.
const ALERT_SCALE: f64 = 1.016 * (RADIUS + RING) / 23.;
const PULSE_MS: u32 = 2000;

fn colour(team: Option<Team>, own: Option<Team>) -> u32 {
    match team {
        None => NOBODY,
        Some(_) if team == own => OWN,
        Some(_) => ENEMY,
    }
}

/// What the circle, ring and letter were last drawn from.
#[derive(Clone, Copy, PartialEq)]
struct Look {
    point: u32,
    owner: Option<Team>,
    capturing: Option<Team>,
    progress: f64,
    own: Option<Team>,
}

impl Look {
    fn draw(self, pen: &mut Pen<'_>) {
        let owner = colour(self.owner, self.own);
        pen.stroke(1.5, owner, 1.);
        pen.fill(owner, FILL_ALPHA);
        pen.circle(0., 0., RADIUS);
        pen.end_fill();
        pen.no_stroke();
        if self.capturing.is_some()
            && self.progress > 0.
            && !(self.owner == self.capturing && self.progress >= 100.)
        {
            ring(pen, self.progress / 100., colour(self.capturing, self.own));
        }
        letter(pen, self.point);
    }
}

/// An arc from the top, clockwise, `part` of the way round.
fn ring(pen: &mut Pen<'_>, part: f64, colour: u32) {
    let steps = (part * 48.).ceil().max(1.) as u32;
    let at = |i: u32, radius: f64| {
        let angle = -PI / 2. + 2. * PI * part * f64::from(i) / f64::from(steps);
        (angle.cos() * radius, angle.sin() * radius)
    };
    pen.fill(colour, 1.);
    let (x, y) = at(0, RADIUS + RING);
    pen.move_to(x, y);
    for i in 1..=steps {
        let (x, y) = at(i, RADIUS + RING);
        pen.line_to(x, y);
    }
    for i in (0..=steps).rev() {
        let (x, y) = at(i, RADIUS);
        pen.line_to(x, y);
    }
    pen.end_fill();
}

/// A, B, then C for every later point.
fn letter(pen: &mut Pen<'_>, point: u32) {
    let h = RADIUS;
    let w = RADIUS * 0.7;
    pen.stroke(2., WHITE, 1.);
    match point {
        0 => {
            pen.move_to(-w / 2., h / 2.);
            pen.line_to(0., -h / 2.);
            pen.line_to(w / 2., h / 2.);
            pen.move_to(-w / 4., h / 8.);
            pen.line_to(w / 4., h / 8.);
        }
        1 => {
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
        _ => {
            pen.move_to(w / 2., -h / 3.);
            pen.curve_to(w / 3., -h / 2., 0., -h / 2.);
            pen.curve_to(-w / 2., -h / 2., -w / 2., 0.);
            pen.curve_to(-w / 2., h / 2., 0., h / 2.);
            pen.curve_to(w / 3., h / 2., w / 2., h / 3.);
        }
    }
    pen.no_stroke();
}

/// Four white corners around the circle.
fn brackets(pen: &mut Pen<'_>) {
    let half = RADIUS + RING + 3.;
    let arm = half * 0.35;
    pen.stroke(2., WHITE, 1.);
    for sx in [-1., 1.] {
        for sy in [-1., 1.] {
            pen.move_to(sx * half, sy * (half - arm));
            pen.line_to(sx * half, sy * half);
            pen.line_to(sx * (half - arm), sy * half);
        }
    }
    pen.no_stroke();
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Activity {
    Contested,
    EnemyCapture,
}

impl Activity {
    fn of(unit: &Unit, own: Option<Team>) -> Option<Self> {
        if unit.contested {
            Some(Self::Contested)
        } else if own.is_some()
            && unit.advancing.is_some()
            && unit.advancing != own
            && unit.left > 0.
        {
            Some(Self::EnemyCapture)
        } else {
            None
        }
    }
}

/// The alert shown, and the view's millisecond it began to pulse at.
type Alert = Option<(Activity, u32)>;

struct Marker {
    node: Item,
    icon: Canvas,
    brackets: Canvas,
    alert: Item,
    swords: Item,
    warning: Item,
    look: Option<Look>,
    inside: bool,
    place: Option<(f64, f64)>,
    shown: bool,
    pulsing: Alert,
}

impl Marker {
    fn new(scene: &Scene<'_>, layer: Item, art: &Art, index: usize) -> Reply<Self> {
        let node = scene.group(layer, &format!("unit{index}"))?;
        scene.fade(node, ALPHA)?;
        scene.scale(node, Self::scale(false))?;
        scene.show(node, false)?;
        let icon = scene.canvas(node, "icon")?;
        let corners = scene.canvas(node, "brackets")?;
        scene.draw(corners, brackets)?;
        scene.show(corners, false)?;
        let alert = scene.group(node, "alert")?;
        scene.scale(alert, ALERT_SCALE)?;
        scene.place(alert, -27. * ALERT_SCALE, -26. * ALERT_SCALE)?;
        scene.show(alert, false)?;
        Ok(Self {
            node,
            icon,
            brackets: corners,
            alert,
            swords: scene.picture(alert, art.swords, "swords")?,
            warning: scene.picture(alert, art.warning, "warning")?,
            look: None,
            inside: false,
            place: None,
            shown: false,
            pulsing: None,
        })
    }

    fn scale(inside: bool) -> f64 {
        (if inside { SIZE_INSIDE } else { SIZE }) / (2. * (RADIUS + RING))
    }

    fn alert(&mut self, scene: &Scene<'_>, activity: Option<Activity>, now: u32) -> Reply<()> {
        if activity == self.pulsing.map(|(activity, _)| activity) {
            return Ok(());
        }
        self.pulsing = activity.map(|activity| (activity, now));
        scene.show(self.alert, activity.is_some())?;
        scene.fade(self.alert, 1.)?;
        if let Some(activity) = activity {
            scene.show(self.swords, activity == Activity::Contested)?;
            scene.show(self.warning, activity == Activity::EnemyCapture)?;
        }
        Ok(())
    }

    fn update(&mut self, scene: &Scene<'_>, unit: &Unit, own: Option<Team>, now: u32) -> Reply<()> {
        let look = Look {
            point: unit.point,
            owner: unit.owner,
            capturing: unit.capturing,
            progress: unit.progress,
            own,
        };
        // A redraw tessellates the icon anew: only when its look changes.
        if self.look != Some(look) {
            scene.draw(self.icon, |pen| look.draw(pen))?;
            self.look = Some(look);
        }
        if unit.inside != self.inside {
            scene.scale(self.node, Self::scale(unit.inside))?;
            scene.show(self.brackets, unit.inside)?;
            self.inside = unit.inside;
        }
        self.alert(scene, Activity::of(unit, own), now)?;
        let place = (unit.x, unit.y - LIFT);
        if self.place != Some(place) {
            scene.place(self.node, place.0, place.1)?;
            self.place = Some(place);
        }
        if !self.shown {
            scene.show(self.node, true)?;
            self.shown = true;
        }
        Ok(())
    }

    fn hide(&mut self, scene: &Scene<'_>, now: u32) -> Reply<()> {
        if self.shown {
            scene.show(self.node, false)?;
            self.shown = false;
        }
        self.alert(scene, None, now)
    }

    fn pulse(&self, scene: &Scene<'_>, now: u32) -> Reply<()> {
        if let Some((_, since)) = self.pulsing {
            let phase = f64::from(now.wrapping_sub(since) % PULSE_MS) / f64::from(PULSE_MS);
            scene.fade(self.alert, (1. - phase * 2.).abs())?;
        }
        Ok(())
    }
}

/// The units fade out while the viewed player aims down sights.
#[derive(Clone, Copy, PartialEq)]
struct Fade {
    from: f64,
    to: f64,
    started: u32,
    duration: u32,
}

struct Art {
    swords: Symbol,
    warning: Symbol,
}

pub(super) struct Layer {
    node: Item,
    art: Art,
    markers: Vec<Marker>,
    aiming: bool,
    fade: Option<Fade>,
}

fn millis(scene: &Scene<'_>) -> u32 {
    scene.now().as_millis() as u32
}

impl Layer {
    pub fn new(scene: &Scene<'_>) -> Reply<Self> {
        Ok(Self {
            node: scene.group(scene.root(), "research")?,
            art: Art {
                swords: scene.symbol("ResearchSwords")?,
                warning: scene.symbol("ResearchWarning")?,
            },
            markers: Vec::new(),
            aiming: false,
            fade: None,
        })
    }

    /// With the match's objects: hidden while a mode takes the interface.
    pub fn show(&self, scene: &Scene<'_>, visible: bool) -> Reply<()> {
        scene.show(self.node, visible)
    }

    pub fn report(&mut self, scene: &Scene<'_>, report: &Research) -> Reply<()> {
        let now = millis(scene);
        if report.aiming != self.aiming {
            // The running fade ends where it is now: a quick reversal never pops.
            self.fade(scene, now)?;
            self.aiming = report.aiming;
            self.fade = Some(Fade {
                from: scene.alpha(self.node)?,
                to: if report.aiming { 0. } else { 1. },
                started: now,
                duration: if report.aiming { 200 } else { 300 },
            });
        }
        while self.markers.len() < report.units.len() {
            let marker = Marker::new(scene, self.node, &self.art, self.markers.len())?;
            self.markers.push(marker);
        }
        for (i, marker) in self.markers.iter_mut().enumerate() {
            match report.units.get(i) {
                Some(Some(unit)) => marker.update(scene, unit, report.own, now)?,
                _ => marker.hide(scene, now)?,
            }
        }
        Ok(())
    }

    fn fade(&mut self, scene: &Scene<'_>, now: u32) -> Reply<()> {
        let Some(fade) = self.fade else {
            return Ok(());
        };
        let t = (f64::from(now.wrapping_sub(fade.started)) / f64::from(fade.duration)).min(1.);
        let eased = t * t * (3. - 2. * t);
        scene.fade(self.node, fade.from + (fade.to - fade.from) * eased)?;
        if t == 1. {
            self.fade = None;
        }
        Ok(())
    }

    /// A frame of the movie: the layer's fade and the alerts' pulses.
    pub fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let now = millis(scene);
        self.fade(scene, now)?;
        self.markers
            .iter()
            .try_for_each(|marker| marker.pulse(scene, now))
    }
}
