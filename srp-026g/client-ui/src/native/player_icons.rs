//! The markers over players and the match's objects, and Research's units.
//!
//! The game places them: it makes an icon, names it, gives its type and
//! then sends each frame's changed rows. The movie's file supplies the
//! arrow, the name's field and font, the carry box and the grenade and
//! trap glyphs. Everything else is decided here.
#![forbid(unsafe_code)]

mod marks;
mod message;
mod research;

use super::motion::Deadline;
use crate::Value;
use crate::ui::{Canvas, Clip, Label, Scene, Screen, Symbol, Tint};
use message::{IconId, Kind, Message, Row};
use std::collections::BTreeMap;
use std::time::Duration;
use ui_model::{Fault, Reply};

/// A replay shows enemies, always in this red: white is the teammates' only.
const ENEMY: u32 = 0xFF0000;
/// Freeze Tag: a frozen player's name and arrow, the HUD's own ice blue.
const FROZEN: u32 = 0x66C2FF;

/// A name follows what the game asks half a second late, so a player
/// glimpsed through a gap is not named at once.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Name {
    Hidden,
    Appearing(Deadline),
    Shown,
    Disappearing(Deadline),
}

impl Name {
    const DELAY: Duration = Duration::from_millis(500);

    fn ask(self, shown: bool, now: Duration) -> Self {
        match (self, shown) {
            (Self::Hidden, true) => Self::Appearing(Deadline::after(now, Self::DELAY)),
            (Self::Disappearing(_), true) => Self::Shown,
            (Self::Shown, false) => Self::Disappearing(Deadline::after(now, Self::DELAY)),
            (Self::Appearing(_), false) => Self::Hidden,
            (state, _) => state,
        }
    }

    fn at(self, now: Duration) -> Self {
        match self {
            Self::Appearing(due) if due.passed(now) => Self::Shown,
            Self::Disappearing(due) if due.passed(now) => Self::Hidden,
            state => state,
        }
    }

    fn visible(self) -> bool {
        matches!(self, Self::Shown | Self::Disappearing(_))
    }
}

struct Nameplate {
    arrow: Clip,
    name: Label,
    shown: Name,
    /// The name's own colour, kept while it is drawn frozen.
    name_colour: u32,
    /// The arrow's colour from the game. Without one it is the art's.
    colour: Option<u32>,
    frozen: bool,
    carry_box: Clip,
    carrying: bool,
    /// The artefact's orb, made the first time it shows.
    orb: Option<Canvas>,
}

impl Nameplate {
    fn paint_name(&self, scene: &Scene<'_>) -> Reply<()> {
        let colour = if self.frozen {
            FROZEN
        } else {
            self.name_colour
        };
        scene.set_text_color(self.name, colour)
    }

    /// The arrow's two parts on its current frame.
    fn paint_arrow(&self, scene: &Scene<'_>) -> Reply<()> {
        let tint = if self.frozen {
            Tint::Solid(FROZEN)
        } else {
            self.colour.map_or(Tint::Authored, Tint::Solid)
        };
        scene
            .parts(self.arrow, "renderer")
            .into_iter()
            .try_for_each(|part| scene.tint(part, tint))
    }

    fn freeze(&mut self, scene: &Scene<'_>, frozen: bool) -> Reply<()> {
        if frozen != self.frozen {
            self.frozen = frozen;
            self.paint_name(scene)?;
            self.paint_arrow(scene)?;
        }
        Ok(())
    }

    fn set_colour(&mut self, scene: &Scene<'_>, rgb: u32) -> Reply<()> {
        self.colour = Some(rgb);
        self.name_colour = rgb;
        self.paint_arrow(scene)?;
        self.paint_name(scene)
    }

    /// The battery's box, or in Artifact Hunt the artefact's orb where
    /// the box is.
    fn carry(&mut self, scene: &Scene<'_>, marker: Clip, artefact: bool) -> Reply<()> {
        scene.show(self.carry_box, self.carrying && !artefact)?;
        let orb = match self.orb {
            Some(orb) => orb,
            None if artefact && self.carrying => {
                let area = scene.area_in(self.carry_box, marker);
                let orb = scene.canvas(marker.into(), "artefact")?;
                scene.draw(orb, |pen| {
                    marks::orb(pen, area.width.max(area.height) / 2.);
                })?;
                scene.glow(orb, marks::ARTEFACT, 0.9, 6.)?;
                scene.place(orb, area.x + area.width / 2., area.y + area.height / 2.)?;
                *self.orb.insert(orb)
            }
            None => return Ok(()),
        };
        scene.show(orb, artefact && self.carrying)
    }
}

struct Glyph {
    icon: Clip,
    /// A thrown smoke grenade's mark in place of the icon.
    smoke: Option<Canvas>,
}

impl Glyph {
    const SMOKE: u32 = 3;
    const TOXIC_SMOKE: u32 = 4;

    /// The game's marker type: the icon's frame (a grenade, a trap), or
    /// a smoke grenade, which the art has no frame for.
    fn set_type(&mut self, scene: &Scene<'_>, marker: Clip, kind: u32) -> Reply<()> {
        if let Some(smoke) = self.smoke.take() {
            scene.remove(smoke)?;
        }
        let smoke = matches!(kind, Self::SMOKE | Self::TOXIC_SMOKE);
        scene.show(self.icon, !smoke)?;
        if smoke {
            let mark = scene.canvas(marker.into(), "smoke")?;
            scene.draw(mark, |pen| marks::smoke(pen, kind == Self::TOXIC_SMOKE))?;
            scene.pose_like(mark, self.icon)?;
            self.smoke = Some(mark);
            Ok(())
        } else {
            scene.stop_at(self.icon, kind as usize)
        }
    }
}

enum Body {
    Nameplate(Nameplate),
    Glyph(Glyph),
}

struct Marker {
    node: Clip,
    base_scale: f64,
    body: Body,
}

/// Who holds the markers' visibility.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Interface {
    /// The player, with the key that hides the interface.
    Player { hidden: bool },
    /// A mode (Blackout): the key does nothing and the match's objects
    /// are not marked. Faction Wars hides the players' markers too.
    Mode { faction_wars: bool },
}

impl Interface {
    fn key(self, hidden: bool) -> Self {
        match self {
            Self::Player { .. } => Self::Player { hidden },
            Self::Mode { .. } => self,
        }
    }

    fn force(self, forced: bool, faction_wars: bool) -> Self {
        match (self, forced) {
            (_, true) => Self::Mode { faction_wars },
            // The mode's last word stands until the key is pressed again.
            (Self::Mode { .. }, false) => Self::Player {
                hidden: faction_wars,
            },
            (Self::Player { .. }, false) => self,
        }
    }

    fn visible(self) -> bool {
        match self {
            Self::Player { hidden } => !hidden,
            Self::Mode { faction_wars } => !faction_wars,
        }
    }

    fn marks_objects(self) -> bool {
        matches!(self, Self::Player { .. })
    }
}

struct Art {
    nameplate: Symbol,
    glyph: Symbol,
}

pub(crate) struct Icons {
    art: Art,
    research: research::Layer,
    markers: BTreeMap<IconId, Marker>,
    enemies: Vec<IconId>,
    /// A replay: the enemies' markers show too.
    enemies_shown: bool,
    /// Artifact Hunt: a carrier's mark is the artefact's.
    artefact: bool,
    /// Freeze Tag's frozen places, a bit each.
    frozen: u32,
    interface: Interface,
}

pub(crate) fn open(scene: &Scene<'_>) -> Reply<Box<dyn Screen>> {
    Ok(Box::new(Icons {
        art: Art {
            nameplate: scene.symbol("PlayerNameRenderer")?,
            glyph: scene.symbol("MarkerRenderer")?,
        },
        research: research::Layer::new(scene)?,
        markers: BTreeMap::new(),
        enemies: Vec::new(),
        enemies_shown: false,
        artefact: false,
        frozen: 0,
        interface: Interface::Player { hidden: false },
    }))
}

impl Icons {
    fn create(&mut self, scene: &Scene<'_>, id: IconId, kind: Kind, base_scale: f64) -> Reply<()> {
        if let Some(old) = self.markers.remove(&id) {
            scene.remove(old.node)?;
        }
        let name = format!("marker{}", id.get());
        let part = |node, name| scene.clip(node, name).ok_or(Fault::Artwork);
        let (node, body) = match kind {
            Kind::Nameplate => {
                let node = scene.spawn(scene.root(), self.art.nameplate, &name)?;
                let label = scene.label(node, "textField").ok_or(Fault::Artwork)?;
                let mut plate = Nameplate {
                    arrow: part(node, "icon")?,
                    name: label,
                    shown: Name::Hidden,
                    name_colour: scene.text_color(label)?,
                    colour: None,
                    frozen: false,
                    carry_box: part(node, "icon_box")?,
                    carrying: false,
                    orb: None,
                };
                scene.show(plate.carry_box, false)?;
                scene.center_text(label)?;
                scene.show(label, false)?;
                plate.freeze(scene, id.in_places(self.frozen))?;
                (node, Body::Nameplate(plate))
            }
            Kind::Glyph => {
                let node = scene.spawn(scene.root(), self.art.glyph, &name)?;
                let icon = part(node, "icon")?;
                // The art's glyphs are frames of one clip, not an animation.
                scene.stop(icon)?;
                (node, Body::Glyph(Glyph { icon, smoke: None }))
            }
        };
        scene.show(node, false)?;
        self.markers.insert(
            id,
            Marker {
                node,
                base_scale,
                body,
            },
        );
        Ok(())
    }

    fn row(&mut self, scene: &Scene<'_>, row: &Row) -> Reply<()> {
        let artefact = self.artefact;
        let enemy = self.enemies.contains(&row.id);
        // The game sends rows for icons it has not made here: not ours.
        let Some(marker) = self.markers.get_mut(&row.id) else {
            return Ok(());
        };
        // An enemy's nameplate never shows but in a replay, and the match's
        // objects are not marked while a mode holds the interface.
        let may_show = (self.interface.marks_objects() || !row.id.is_object())
            && (matches!(marker.body, Body::Glyph(_)) || self.enemies_shown || !enemy);
        let node = marker.node;
        // Sent only when it changes: taken even on a row that hides the
        // marker, or the mark would be stale when it shows again.
        if let (Some(carrying), Body::Nameplate(plate)) = (row.carrying, &mut marker.body) {
            plate.carrying = carrying;
            plate.carry(scene, node, artefact)?;
        }
        if row.visible == Some(false) || !may_show {
            return scene.show(node, false);
        }
        if row.visible.is_some() {
            scene.show(node, true)?;
        }
        if let Some(place) = row.place {
            scene.place(node, place.x, place.y)?;
            scene.scale(node, place.scale * marker.base_scale)?;
        }
        if let Body::Nameplate(plate) = &mut marker.body {
            if let Some(name) = &row.name {
                scene.set_text(plate.name, name)?;
            }
            if let Some(shown) = row.name_visible {
                plate.shown = plate.shown.ask(shown, scene.now());
            }
            if let Some(rgb) = if enemy { Some(ENEMY) } else { row.rgb } {
                plate.set_colour(scene, rgb)?;
            }
        }
        if let Some(alpha) = row.alpha {
            scene.fade(node, alpha / 255.)?;
        }
        Ok(())
    }

    fn handle(&mut self, scene: &Scene<'_>, message: Message) -> Reply<()> {
        match message {
            Message::Create {
                id,
                kind,
                base_scale,
            } => self.create(scene, id, kind, base_scale),
            Message::Name(id, name) => match &self.marker(id)?.body {
                Body::Nameplate(plate) => scene.set_text(plate.name, &name),
                Body::Glyph(_) => Err(Fault::Target),
            },
            Message::Type(id, kind) => {
                let marker = self.marker(id)?;
                let node = marker.node;
                match &mut marker.body {
                    Body::Nameplate(plate) => {
                        scene.stop_at(plate.arrow, kind as usize)?;
                        plate.paint_arrow(scene)
                    }
                    Body::Glyph(glyph) => glyph.set_type(scene, node, kind),
                }
            }
            Message::Enemies(ids) => {
                self.enemies = ids;
                Ok(())
            }
            Message::Rows(rows) => rows.iter().try_for_each(|row| self.row(scene, row)),
            Message::Research(report) => self.research.report(scene, &report),
            Message::Frozen(mask) => {
                self.frozen = mask;
                for (id, marker) in &mut self.markers {
                    if let Body::Nameplate(plate) = &mut marker.body {
                        plate.freeze(scene, id.in_places(mask))?;
                    }
                }
                Ok(())
            }
            Message::ShowEnemies(shown) => {
                self.enemies_shown = shown;
                Ok(())
            }
            Message::ShowCarriers(artefact) => {
                self.artefact = artefact;
                for marker in self.markers.values_mut() {
                    if let Body::Nameplate(plate) = &mut marker.body {
                        plate.carry(scene, marker.node, artefact)?;
                    }
                }
                Ok(())
            }
            Message::Force {
                forced,
                faction_wars,
            } => self.hold(scene, self.interface.force(forced, faction_wars)),
            Message::Hide(hidden) => self.hold(scene, self.interface.key(hidden)),
        }
    }

    fn marker(&mut self, id: IconId) -> Reply<&mut Marker> {
        self.markers.get_mut(&id).ok_or(Fault::Target)
    }

    fn hold(&mut self, scene: &Scene<'_>, next: Interface) -> Reply<()> {
        self.interface = next;
        scene.show(scene.root(), next.visible())?;
        self.research.show(scene, next.marks_objects())?;
        if !next.marks_objects() {
            for (_, marker) in self.markers.iter().filter(|(id, _)| id.is_object()) {
                scene.show(marker.node, false)?;
            }
        }
        Ok(())
    }
}

impl Screen for Icons {
    fn call(&mut self, scene: &Scene<'_>, path: &str, args: &[Value]) -> Reply<Value> {
        self.handle(scene, Message::parse(path, args)?)?;
        Ok(Value::Undefined)
    }

    fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.research.frame(scene)
    }

    fn tick(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let now = scene.now();
        for marker in self.markers.values_mut() {
            if let Body::Nameplate(plate) = &mut marker.body {
                let next = plate.shown.at(now);
                if next != plate.shown {
                    plate.shown = next;
                    scene.show(plate.name, next.visible())?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_waits_half_a_second_and_a_reversal_cancels_the_wait() {
        let ms = Duration::from_millis;
        let appearing = Name::Hidden.ask(true, ms(100));
        assert_eq!(appearing.ask(true, ms(300)), appearing);
        assert_eq!(appearing.at(ms(600)), appearing);
        assert_eq!(appearing.at(ms(601)), Name::Shown);
        assert_eq!(appearing.ask(false, ms(300)), Name::Hidden);
        let leaving = Name::Shown.ask(false, ms(1000));
        assert!(leaving.visible());
        assert_eq!(leaving.ask(true, ms(1100)), Name::Shown);
        assert_eq!(leaving.at(ms(1501)), Name::Hidden);
        assert_eq!(Name::Hidden.ask(false, ms(0)), Name::Hidden);
    }

    #[test]
    fn a_mode_takes_the_interface_from_the_key_and_hands_it_back() {
        let player = Interface::Player { hidden: false };
        assert_eq!(player.key(true), Interface::Player { hidden: true });
        assert_eq!(player.key(true).force(false, false), player.key(true));
        let blackout = player.key(true).force(true, false);
        assert!(blackout.visible() && !blackout.marks_objects());
        assert_eq!(blackout.key(true), blackout);
        assert!(!blackout.force(true, true).visible());
        assert_eq!(blackout.force(false, false), player);
        assert_eq!(blackout.force(false, true), player.key(true));
    }
}
