//! A player's dot on a map, what the mode marks it with, and the name over
//! it.
#![forbid(unsafe_code)]
use super::marks::{self, Sign};
use super::{Body, Player};
use crate::native::glyphs::FROZEN;
use crate::ui::{Canvas, Clip, Glow, Item, Label, Letters, Scene, Symbol, Tint};
use ui_model::{Fault, Reply};

/// What a player is to the one whose view it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Dot {
    Ally,
    Carrier,
    Squad,
    SquadCarrier,
    /// Listed while spotted. The art has no picture for one: only a name
    /// shows, and what the mode marks them with.
    Enemy,
}

impl Dot {
    const ALL: [Self; 5] = [
        Self::Ally,
        Self::Carrier,
        Self::Squad,
        Self::SquadCarrier,
        Self::Enemy,
    ];

    /// `None` for the own player, who is the map's arrow.
    pub fn of(player: &Player, ally: bool) -> Option<Self> {
        Some(match (ally, player.squad, player.carrying) {
            _ if player.own => return None,
            (true, true, true) => Self::SquadCarrier,
            (true, false, true) => Self::Carrier,
            (_, true, _) => Self::Squad,
            (true, false, false) => Self::Ally,
            (false, false, _) => Self::Enemy,
        })
    }

    fn picture(self) -> &'static str {
        match self {
            Self::Ally => "PlayerBlue",
            Self::Carrier => "PlayerCarry",
            Self::Squad => "PlayerSquad",
            Self::SquadCarrier => "PlayerSquadCarry",
            Self::Enemy => "PlayerRed",
        }
    }
}

/// A dot as it is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Look {
    pub dot: Dot,
    pub sign: Option<Sign>,
}

impl Look {
    /// An enemy's name has the red the game writes it in over their head.
    fn name_colour(self) -> u32 {
        match (self.sign, self.dot) {
            (Some(Sign::Frozen), _) => FROZEN,
            (_, Dot::Enemy) => 0xFF0000,
            (_, Dot::Ally | Dot::Carrier | Dot::Squad | Dot::SquadCarrier) => 0xFFFFFF,
        }
    }
}

/// The art of the dots and the names.
pub(super) struct Dots {
    pictures: [Symbol; Dot::ALL.len()],
    letters: Letters,
}

impl Dots {
    const NAME_SIZE: f64 = 13.;

    /// `room` is any group: the art's name label is looked at there once.
    pub fn new(scene: &Scene<'_>, room: Item) -> Reply<Self> {
        let sample = scene.spawn(room, scene.symbol("FixedTextPlayerName")?, "sample")?;
        let label = scene.label(sample, "textField").ok_or(Fault::Artwork)?;
        let letters = scene.letters(label)?.sized(Self::NAME_SIZE);
        scene.remove(sample)?;
        let mut pictures = Vec::with_capacity(Dot::ALL.len());
        for dot in Dot::ALL {
            pictures.push(scene.symbol(dot.picture())?);
        }
        Ok(Self {
            pictures: pictures.try_into().map_err(|_| Fault::Limit)?,
            letters,
        })
    }
}

/// What a sign has changed on a dot.
#[derive(Clone, Copy)]
enum Worn {
    Ring(Canvas),
    /// This part of the art is ice blue.
    Ice(Item),
    Red(Canvas),
}

#[derive(Clone, Copy)]
pub(super) struct Icon {
    node: Clip,
    worn: Option<Worn>,
    /// Made with the first name it shows, and kept.
    name: Option<Label>,
}

impl From<Icon> for Item {
    fn from(icon: Icon) -> Self {
        icon.node.into()
    }
}

impl Body<Look> for Icon {
    /// Another sign goes on the same dot.
    fn redraw(&mut self, scene: &Scene<'_>, before: &Look, now: &Look) -> Reply<bool> {
        if before.dot != now.dot {
            return Ok(false);
        }
        self.wear(scene, now.sign)?;
        if let Some(name) = self.name {
            scene.set_text_color(name, now.name_colour())?;
            // Red makes the dot larger. A ring goes round it and leaves the
            // name where it is.
            if [before.sign, now.sign].contains(&Some(Sign::Revealed)) {
                Self::lift(scene, name)?;
            }
        }
        Ok(true)
    }
}

impl Icon {
    /// A name is read over any ground.
    const DARK_EDGE: Glow = Glow {
        rgb: 0,
        alpha: 0.9,
        blur: 3.,
        strength: 4.,
    };

    pub fn new(scene: &Scene<'_>, room: Clip, dots: &Dots, look: Look, name: &str) -> Reply<Self> {
        let node = scene.spawn(room.into(), dots.pictures[look.dot as usize], name)?;
        // The art's other frames are for classes of players the game no
        // longer tells apart.
        scene.stop(node)?;
        let mut icon = Self {
            node,
            worn: None,
            name: None,
        };
        icon.wear(scene, look.sign)?;
        Ok(icon)
    }

    /// In place of the sign it had.
    fn wear(&mut self, scene: &Scene<'_>, sign: Option<Sign>) -> Reply<()> {
        match self.worn.take() {
            None => {}
            Some(Worn::Ring(mark) | Worn::Red(mark)) => scene.remove(mark)?,
            Some(Worn::Ice(arrow)) => scene.untint(arrow)?,
        }
        self.worn = match sign {
            None => None,
            Some(Sign::Carrier) => Some(Worn::Ring(marks::ring(scene, self.node)?)),
            Some(Sign::Revealed) => Some(Worn::Red(marks::red(scene, self.node)?)),
            Some(Sign::Frozen) => {
                // The arrow lies over its shadow, a part of the same name.
                let parts = scene.parts(self.node, "renderer");
                let &arrow = parts.last().ok_or(Fault::Artwork)?;
                scene.tint(arrow, Tint::Solid(FROZEN))?;
                Some(Worn::Ice(arrow))
            }
        };
        Ok(())
    }

    /// The name over the dot, or none.
    pub fn name(
        &mut self,
        scene: &Scene<'_>,
        dots: &Dots,
        look: Look,
        name: Option<&str>,
    ) -> Reply<()> {
        let Some(name) = name else {
            return self.name.map_or(Ok(()), |label| scene.show(label, false));
        };
        let label = match self.name {
            Some(label) => label,
            None => {
                let letters = dots.letters.clone().coloured(look.name_colour());
                let label = scene.caption(self.node, &letters, "name")?;
                scene.surround(label, Self::DARK_EDGE)?;
                *self.name.insert(label)
            }
        };
        if scene.rewrite(label, name)? {
            Self::lift(scene, label)?;
            scene.raise(label)?;
        }
        scene.show(label, true)
    }

    /// Puts the name over all that is on the dot now.
    fn lift(scene: &Scene<'_>, name: Label) -> Reply<()> {
        let (width, height) = scene.size(name);
        let dot = scene.area_beside(name)?;
        scene.place(name, -width / 2., dot.y - height + 2.)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Place, Spot, Team};
    use super::*;
    use crate::Value;

    #[test]
    fn a_dot_says_what_the_player_is_to_the_viewer() {
        let player = |own, squad, carrying| Player {
            place: Place::parse(&Value::from(3u32)).unwrap(),
            team: Some(Team::First),
            at: Spot { x: 0., y: 0. },
            turn: 0.,
            own,
            carrying,
            squad,
        };
        for (own, squad, carrying, ally, enemy) in [
            (false, false, false, Some(Dot::Ally), Some(Dot::Enemy)),
            (false, false, true, Some(Dot::Carrier), Some(Dot::Enemy)),
            (false, true, false, Some(Dot::Squad), Some(Dot::Squad)),
            (false, true, true, Some(Dot::SquadCarrier), Some(Dot::Squad)),
            (true, true, true, None, None),
        ] {
            let player = player(own, squad, carrying);
            assert_eq!(Dot::of(&player, true), ally, "{player:?}");
            assert_eq!(Dot::of(&player, false), enemy, "{player:?}");
        }
    }
}
