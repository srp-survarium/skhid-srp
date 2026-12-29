//! Research's units where they are on the screen: the unit's letter in a
//! circle of its owner's colour, a ring as far round as the running
//! capture, corner brackets while the game's own player stands inside,
//! and one pulsing alert: crossed swords while both teams are inside, a
//! warning while the enemy alone advances. One size at any distance.
#![forbid(unsafe_code)]
use super::message::{Research, Team, Unit};
use crate::native::glyphs::{Alarm, AlarmArt, AlarmSign, Letter, colour, ring};
use crate::ui::{Canvas, Item, Pen, Scene};
use ui_model::Reply;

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
            let taker = colour(self.capturing, self.own);
            ring(pen, RADIUS, RING, self.progress / 100., taker);
        }
        Letter::of(self.point).draw(pen, RADIUS);
    }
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

fn alarm(unit: &Unit, own: Option<Team>) -> Option<Alarm> {
    if unit.contested {
        Some(Alarm::Contested)
    } else if own.is_some() && unit.advancing.is_some() && unit.advancing != own && unit.left > 0. {
        Some(Alarm::EnemyTakes)
    } else {
        None
    }
}

/// The alarm shown, and the view's millisecond its sign began to pulse at.
type Alert = Option<(Alarm, u32)>;

struct Marker {
    node: Item,
    icon: Canvas,
    brackets: Canvas,
    sign: AlarmSign,
    look: Option<Look>,
    inside: bool,
    place: Option<(f64, f64)>,
    shown: bool,
    pulsing: Alert,
}

impl Marker {
    fn new(scene: &Scene<'_>, layer: Item, art: AlarmArt, index: usize) -> Reply<Self> {
        let node = scene.group(layer, &format!("unit{index}"))?;
        scene.fade(node, ALPHA)?;
        scene.scale(node, Self::scale(false))?;
        scene.show(node, false)?;
        let icon = scene.canvas(node, "icon")?;
        let corners = scene.canvas(node, "brackets")?;
        scene.draw(corners, brackets)?;
        scene.show(corners, false)?;
        let corner = (-27. * ALERT_SCALE, -26. * ALERT_SCALE);
        Ok(Self {
            node,
            icon,
            brackets: corners,
            sign: AlarmSign::new(scene, node, art, ALERT_SCALE, corner)?,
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

    fn alert(&mut self, scene: &Scene<'_>, alarm: Option<Alarm>, now: u32) -> Reply<()> {
        if alarm == self.pulsing.map(|(alarm, _)| alarm) {
            return Ok(());
        }
        self.pulsing = alarm.map(|alarm| (alarm, now));
        self.sign.show(scene, alarm)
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
        self.alert(scene, alarm(unit, own), now)?;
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
            self.sign
                .fade(scene, Alarm::pulse(now.wrapping_sub(since)))?;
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

pub(super) struct Layer {
    node: Item,
    art: AlarmArt,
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
            art: AlarmArt::new(scene)?,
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
            let marker = Marker::new(scene, self.node, self.art, self.markers.len())?;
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
