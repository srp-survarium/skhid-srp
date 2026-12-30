//! One row of the feed, drawn once when it comes: a name, what killed and
//! how, and the victim's name, from left to right.
#![forbid(unsafe_code)]
use super::{Battery, Death, Message, Name, Side, Whose, sponge};
use crate::ui::{Clip, Cutout, Grain, Item, Label, Scene, Symbol};
use std::collections::BTreeMap;
use ui_model::{Fault, Reply};

impl Whose {
    fn colour(self) -> u32 {
        match self {
            Self::Own => 0xF1E545,
            Self::Other(Side::Ally) => 0xFFFFFF,
            Self::Other(Side::Enemy) => 0xCF4242,
        }
    }
}

impl Message {
    /// The art's name of the frame that has this row's pieces.
    fn label(&self) -> &'static str {
        match self {
            Self::Kill { .. } => "kill",
            Self::Suicide { .. } => "suicide",
            Self::Battery { what, .. } => match what {
                Battery::Found => "found",
                Battery::Lost => "lost",
                Battery::Brought => "bring",
            },
        }
    }
}

/// A row of every kind, with every mark.
pub(super) fn samples() -> [Message; 5] {
    let nobody = || Name {
        name: String::new(),
        whose: Whose::Own,
    };
    let death = Death {
        weapon: 0,
        cause: 1,
        through_wall: true,
        ricochet: true,
        pain: true,
    };
    let battery = |what| Message::Battery {
        who: nobody(),
        what,
    };
    [
        Message::Kill {
            killer: nobody(),
            victim: nobody(),
            death,
        },
        Message::Suicide {
            who: nobody(),
            death,
        },
        battery(Battery::Found),
        battery(Battery::Lost),
        battery(Battery::Brought),
    ]
}

/// Where the next piece of a row goes, in whole units.
struct Line(f64);

impl Line {
    const GAP: f64 = 5.;

    fn after(scene: &Scene<'_>, piece: impl Into<Item>) -> Reply<Self> {
        let piece = piece.into();
        let x = scene.position(piece)?.x;
        Ok(Self((x + scene.size(piece).0 + Self::GAP).trunc()))
    }

    fn put(&mut self, scene: &Scene<'_>, piece: impl Into<Item>) -> Reply<()> {
        let piece = piece.into();
        scene.place_x(piece, self.0)?;
        self.0 = (self.0 + scene.size(piece).0 + Self::GAP).trunc();
        Ok(())
    }
}

pub(super) struct Art {
    row: Symbol,
    /// The weapons past the art's own icons, by their number.
    weapons: BTreeMap<u32, Symbol>,
    sponge: Cutout,
    wall: Symbol,
    ricochet: Symbol,
    pain: Symbol,
}

impl Art {
    /// Where a row ends, in the list.
    const RIGHT: f64 = 190.;
    /// The number our patches give a battery's strike, past every weapon's.
    const BATTERY: u32 = 200;
    /// The art's frame of this one is empty.
    const SPONGE: u32 = 17;
    /// The art centres its icons in so much.
    const ICON_HEIGHT: f64 = 25.;

    pub fn new(scene: &Scene<'_>) -> Reply<Self> {
        let mut weapons = scene.series("CombatLogWeapon");
        weapons.insert(Self::BATTERY, scene.symbol("CombatLogBatteryIcon")?);
        Ok(Self {
            row: scene.symbol("SrvCombatLogRenderer")?,
            weapons,
            sponge: scene.paint(&sponge::pixels())?,
            wall: scene.symbol("CombatLogWallIcon")?,
            ricochet: scene.symbol("CombatLogRicochetIcon")?,
            pain: scene.symbol("CombatLogPainIcon")?,
        })
    }

    /// The row's clip, playing.
    pub fn draw(&self, scene: &Scene<'_>, list: Clip, message: &Message) -> Reply<Clip> {
        let row = scene.spawn(list.into(), self.row, "row")?;
        let item = scene.clip(row, "logItem").ok_or(Fault::Artwork)?;
        let frame = scene.frame_named(item, message.label());
        scene.stop_at(item, frame.ok_or(Fault::Artwork)?)?;
        match message {
            Message::Kill {
                killer,
                victim,
                death,
            } => {
                let mut line = Line::after(scene, write(scene, item, "who_name", killer)?)?;
                let weapon = self.weapon(scene, item, &mut line, death.weapon)?;
                self.death(scene, item, &mut line, Some(weapon), death)?;
                line.put(scene, write(scene, item, "victim_name", victim)?)?;
            }
            Message::Suicide { who, death } => {
                let mut line = Line::after(scene, write(scene, item, "who_name", who)?)?;
                self.death(scene, item, &mut line, None, death)?;
            }
            Message::Battery { who, .. } => {
                let mut line = Line::after(scene, write(scene, item, "who_name", who)?)?;
                line.put(scene, part(scene, item, "object_icon")?)?;
            }
        }
        scene.place_x(item, Self::RIGHT - scene.size(item).0)?;
        Ok(row)
    }

    /// What shows the weapon.
    fn weapon(&self, scene: &Scene<'_>, item: Clip, line: &mut Line, number: u32) -> Reply<Item> {
        let icons = part(scene, item, "object_icon")?;
        // A number past the art's icons is its last one.
        scene.stop_at(icons, number as usize)?;
        let Some(&picture) = self.weapons.get(&number) else {
            if number == Self::SPONGE {
                let sponge = scene.lay(icons, &self.sponge, Grain::Hard, "sponge")?;
                scene.place_y(sponge, 2.)?;
            }
            line.put(scene, icons)?;
            return Ok(icons.into());
        };
        // Hidden behind its picture, the last icon still counts in the
        // row's width.
        scene.show(icons, false)?;
        scene.place_x(icons, line.0)?;
        let picture = scene.snapped_picture(item, picture, "weapon")?;
        let above = ((Self::ICON_HEIGHT - scene.size(picture).1) / 2.)
            .trunc()
            .max(0.);
        scene.place_y(picture, scene.position(icons)?.y + above)?;
        line.put(scene, picture)?;
        Ok(picture)
    }

    /// How the shot got there, then the cause. The first stand in the middle
    /// of the weapon, but not above the row, and in that of the cause
    /// where the row has no weapon.
    fn death(
        &self,
        scene: &Scene<'_>,
        item: Clip,
        line: &mut Line,
        weapon: Option<Item>,
        death: &Death,
    ) -> Reply<()> {
        let cause = part(scene, item, "extra_icon")?;
        scene.stop_at(cause, death.cause as usize)?;
        let beside = weapon.unwrap_or(cause.into());
        for (told, picture) in [
            (death.through_wall, self.wall),
            (death.ricochet, self.ricochet),
            (death.pain, self.pain),
        ] {
            if told {
                let mark = scene.snapped_picture(item, picture, "mark")?;
                let spare = scene.size(beside).1 - scene.size(mark).1;
                let middle = scene.position(beside)?.y + spare / 2.;
                scene.place_y(mark, middle.trunc().max(0.))?;
                line.put(scene, mark)?;
            }
        }
        if death.cause != 0 {
            line.put(scene, cause)?;
        }
        // The game has a mark of mastery in the art and never sends one.
        scene.stop_at(part(scene, item, "mastery_icon")?, 0)
    }
}

fn part(scene: &Scene<'_>, item: Clip, name: &str) -> Reply<Clip> {
    scene.clip(item, name).ok_or(Fault::Artwork)
}

fn write(scene: &Scene<'_>, item: Clip, field: &str, name: &Name) -> Reply<Label> {
    let label = scene.label(item, field).ok_or(Fault::Artwork)?;
    scene.fit_from_left(label)?;
    scene.set_text(label, &name.name)?;
    scene.set_text_color(label, name.whose.colour())?;
    Ok(label)
}
