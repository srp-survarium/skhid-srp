//! The picture of one cell.
#![forbid(unsafe_code)]
use super::icons::{Icons, Look};
use super::line::{Line, Side};
use super::list::List;
use super::state::{Face, Mood};
use super::{Icon, Kind, Seconds, Share};
use crate::ui::{Area, Canvas, Clip, Glow, Item, Label, Scene, Section, Shadows, Symbol};
use std::f64::consts::PI;
use ui_model::{Fault, Reply};

/// The countdown while Oxygen Rush runs: light blue, in a glow of the HUD's
/// own blue.
const BOOSTED: u32 = 0x9CD8EE;
const BOOSTED_GLOW: Glow = Glow {
    rgb: 0x079DD5,
    alpha: 0.6,
    blur: 6.,
    strength: 1.5,
};

/// What every cell is made with, read off the art once.
pub(super) struct Art {
    symbol: Symbol,
    icons: Icons,
    /// The scale of an icon in the cell.
    zoom: f64,
    /// The frame of the cell that has a place for the cooldown.
    cooldown: usize,
    /// The icon's light for a changed count, and for a changed second.
    count: Section,
    second: Section,
    digits: u32,
    shadow: Shadows,
    boosted: Shadows,
}

/// The parts of a cell by the art's names.
struct Parts {
    background: Clip,
    /// The ground of an artefact's cell.
    plate: Clip,
    /// The icon's place, which lights up.
    lamp: Clip,
    bed: Clip,
    key: Label,
    badge: Label,
    seconds: Label,
    cooldown: Clip,
}

impl Parts {
    fn find(scene: &Scene<'_>, cell: Clip) -> Reply<Self> {
        let clip = |parent, name| scene.clip(parent, name).ok_or(Fault::Artwork);
        let label = |name| scene.label(cell, name).ok_or(Fault::Artwork);
        let lamp = clip(cell, "contentCanvas")?;
        let parts = Self {
            background: clip(cell, "background")?,
            plate: clip(cell, "artifact_background")?,
            lamp,
            bed: clip(lamp, "container")?,
            key: label("keyBind")?,
            badge: label("count")?,
            seconds: label("count_timer")?,
            cooldown: clip(cell, "overCooldown")?,
        };
        // A light round the cell the game has never asked for.
        let unused = clip(cell, "glow")?;
        for still in [parts.background, lamp, parts.cooldown, unused] {
            scene.stop_at(still, 0)?;
        }
        Ok(parts)
    }
}

impl Art {
    /// An icon's longer side in a cell as the art drew it. Its column is
    /// wider, and the movie took that off the icon.
    const ICON: f64 = 110.;

    /// `room` is any group: a cell is looked at there once.
    pub fn new(scene: &Scene<'_>, room: Item) -> Reply<Self> {
        let symbol = scene.symbol("SrvQuickItemRenderer")?;
        let sample = scene.spawn(room, symbol, "sample")?;
        let section = |clip, label| scene.section(clip, label).ok_or(Fault::Artwork);
        let drawn = scene.size(sample).0;
        let cooldown = section(sample, "cooldown")?.first;
        scene.stop_at(sample, cooldown)?;
        let parts = Parts::find(scene, sample)?;
        let (width, height) = Icons::SIZE;
        let fit = (Self::ICON / f64::from(width)).min(Self::ICON / f64::from(height));
        let shadow = scene.shadows(parts.seconds)?;
        let art = Self {
            symbol,
            icons: Icons::new(scene)?,
            zoom: fit / (List::STEP / drawn),
            cooldown,
            count: section(parts.lamp, "glow")?,
            second: section(parts.lamp, "glow_container")?,
            digits: scene.text_color(parts.seconds)?,
            boosted: shadow.and_glow(BOOSTED_GLOW),
            shadow,
        };
        scene.remove(sample)?;
        Ok(art)
    }
}

/// Which of an item's numbers changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Light {
    Count,
    Second,
}

/// What the cell's icon was last lit for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Seen {
    icon: Icon,
    count: u32,
    /// An artefact's.
    second: Option<Seconds>,
}

/// The second an artefact works or cools down to, which lights its icon.
fn second(face: &Face) -> Option<Seconds> {
    face.seconds.filter(|_| face.kind == Kind::Container)
}

impl Seen {
    fn of(face: &Face) -> Self {
        Self {
            icon: face.icon,
            count: face.count,
            second: second(face),
        }
    }

    /// Another number of the item it knows lights the icon. An item is
    /// known by the first of its numbers that differs from the last one's.
    /// A light for a second runs to its end first, and the seconds under it
    /// are seen after it.
    fn look(&mut self, face: &Face, busy: bool) -> Option<Light> {
        let mut light = None;
        if self.count != face.count {
            light = (self.icon == face.icon).then_some(Light::Count);
            self.count = face.count;
            self.icon = face.icon;
        }
        if let Some(second) = second(face)
            && (light.is_some() || !busy)
            && self.second != Some(second)
        {
            if self.second.is_some() && self.icon == face.icon {
                light = Some(Light::Second);
            }
            self.second = Some(second);
            self.icon = face.icon;
        }
        light
    }
}

pub(super) struct Picture {
    clip: Clip,
    background: Clip,
    plate: Clip,
    lamp: Clip,
    bed: Clip,
    key: Line,
    badge: Line,
    seconds: Label,
    pie: Canvas,
    look: Look,
    icon: Item,
    seen: Seen,
    drawn: Face,
}

impl Picture {
    pub fn new(scene: &Scene<'_>, seat: Item, art: &Art, face: Face) -> Reply<Self> {
        let clip = scene.spawn(seat, art.symbol, "cell")?;
        scene.stop_at(clip, art.cooldown)?;
        let parts = Parts::find(scene, clip)?;
        scene.scale(parts.lamp, art.zoom)?;
        scene.place(parts.lamp, -11., 9.)?;
        scene.fade(parts.cooldown, 0.3)?;
        scene.turn(parts.cooldown, -90.)?;
        scene.keep_look(parts.seconds)?;
        let look = art.icons.look(&face);
        let picture = Self {
            clip,
            background: parts.background,
            plate: parts.plate,
            lamp: parts.lamp,
            bed: parts.bed,
            key: Line::new(scene, parts.key, Side::Left)?,
            badge: Line::new(scene, parts.badge, Side::Right)?,
            seconds: parts.seconds,
            pie: scene.canvas(parts.cooldown.into(), "pie")?,
            look,
            icon: art.icons.lay(scene, parts.bed, look)?,
            seen: Seen::of(&face),
            drawn: face,
        };
        picture.paint(scene, art)?;
        Ok(picture)
    }

    pub fn remove(self, scene: &Scene<'_>) -> Reply<()> {
        scene.remove(self.clip)
    }

    /// The cell's own square in another node's units.
    pub fn area_in(&self, scene: &Scene<'_>, space: Item) -> Area {
        scene.area_in(self.background, space)
    }

    pub fn draw(&mut self, scene: &Scene<'_>, art: &Art, face: Face) -> Reply<()> {
        self.light(scene, art, &face)?;
        if face == self.drawn {
            return Ok(());
        }
        let look = art.icons.look(&face);
        if look != self.look {
            scene.remove(self.icon)?;
            self.icon = art.icons.lay(scene, self.bed, look)?;
            self.look = look;
        }
        self.drawn = face;
        self.paint(scene, art)
    }

    fn light(&mut self, scene: &Scene<'_>, art: &Art, face: &Face) -> Reply<()> {
        let at = scene.frame(self.lamp)?;
        let busy = (art.second.first..art.second.last).contains(&at);
        match self.seen.look(face, busy) {
            Some(Light::Count) => scene.play_from(self.lamp, art.count.first),
            Some(Light::Second) => scene.play_from(self.lamp, art.second.first),
            // Without a second there is nothing its light is for.
            None if face.seconds.is_none() && at >= art.second.first => scene.stop_at(self.lamp, 0),
            None => Ok(()),
        }
    }

    /// Everything but the light is a picture of the face alone.
    fn paint(&self, scene: &Scene<'_>, art: &Art) -> Reply<()> {
        let face = &self.drawn;
        scene.show(self.plate, face.kind == Kind::Container)?;
        self.key.write(scene, &face.key)?;
        self.badge.write(scene, &face.badge)?;
        scene.shade(
            self.icon,
            match face.mood {
                // Most medicines are white already: grey alone would not show.
                Mood::Waiting => [0.5; 3],
                Mood::Interrupted => [1., 0.3, 0.3],
                Mood::Plain | Mood::Boosted | Mood::Disabled => [1.; 3],
            },
        )?;
        let (digits, shadows) = match face.mood {
            Mood::Boosted => (BOOSTED, &art.boosted),
            _ => (art.digits, &art.shadow),
        };
        let seconds = face.seconds.map(|Seconds(left)| format!("{left:02}"));
        scene.set_text(self.seconds, &seconds.unwrap_or_default())?;
        scene.set_text_color(self.seconds, digits)?;
        scene.set_shadows(self.seconds, shadows)?;
        self.sweep(scene, face.cooldown)
    }

    /// The rest of the cooldown, a piece of a pie from the top round.
    fn sweep(&self, scene: &Scene<'_>, cooldown: Option<Share>) -> Reply<()> {
        /// In the art's place for it, which lies on its side.
        const MIDDLE: (f64, f64) = (6., -11.);
        const RADIUS: f64 = 34.;
        const DEGREE: f64 = PI / 180.;
        const STEP: f64 = 10. * DEGREE;
        scene.draw(self.pie, |pen| {
            let Some(Share(left)) = cooldown else {
                return;
            };
            let end = f64::from(left.get()) / 100. * 360. * DEGREE;
            let (x, y) = MIDDLE;
            pen.move_to(x, y);
            pen.fill(0xFFFFFF, 1.);
            let mut angle = DEGREE;
            while angle < end {
                pen.line_to(x + RADIUS * angle.cos(), y + RADIUS * angle.sin());
                angle += STEP.min(end - angle);
            }
            pen.line_to(x + RADIUS * end.cos(), y + RADIUS * end.sin());
            pen.line_to(x, y);
        })
    }

    /// A light plays once.
    pub fn frame(&self, scene: &Scene<'_>, art: &Art) -> Reply<()> {
        let at = scene.frame(self.lamp)?;
        if at == art.count.last || at == art.second.last {
            scene.stop(self.lamp)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(kind: Kind, row: u32, count: u32, seconds: u32) -> Face {
        Face {
            icon: Icon { row, column: 1 },
            kind,
            mood: Mood::Plain,
            count,
            key: String::new(),
            badge: String::new(),
            cooldown: None,
            seconds: Seconds::new(seconds),
        }
    }

    #[test]
    fn an_icon_lights_for_its_own_items_numbers() {
        let artefact = |count, seconds| face(Kind::Container, 18, count, seconds);
        let mut seen = Seen::of(&artefact(1, 0));
        assert_eq!(seen.look(&artefact(1, 12), false), None, "it starts");
        assert_eq!(seen.look(&artefact(1, 12), false), None);
        assert_eq!(seen.look(&artefact(1, 11), false), Some(Light::Second));
        // The light runs: the second is seen when it is over.
        assert_eq!(seen.look(&artefact(1, 10), true), None);
        assert_eq!(seen.look(&artefact(1, 10), false), Some(Light::Second));
        assert_eq!(seen.look(&artefact(2, 10), true), Some(Light::Count));
        assert_eq!(seen.look(&artefact(3, 9), true), Some(Light::Second));
        // Another item, as many of it.
        let other = face(Kind::Container, 19, 3, 7);
        assert_eq!(seen.look(&other, false), None);

        let medkit = |count, seconds| face(Kind::Stack, 15, count, seconds);
        let mut seen = Seen::of(&medkit(3, 0));
        assert_eq!(seen.look(&medkit(3, 7), false), None);
        assert_eq!(seen.look(&medkit(3, 6), false), None, "not an artefact");
        assert_eq!(seen.look(&medkit(2, 6), false), Some(Light::Count));
    }
}
