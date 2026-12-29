//! A player's dot on a map, and the name over it.
#![forbid(unsafe_code)]
use super::Player;
use crate::ui::{Clip, Glow, Item, Label, Letters, Scene, Symbol};
use ui_model::{Fault, Reply};

/// What a player is to the one whose view it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Dot {
    Ally,
    Carrier,
    Squad,
    SquadCarrier,
    /// Listed while spotted. The art has no picture for one: only a name
    /// shows.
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

    /// An enemy's name has the red the game writes it in over their head.
    fn name_colour(self) -> u32 {
        match self {
            Self::Enemy => 0xFF0000,
            Self::Ally | Self::Carrier | Self::Squad | Self::SquadCarrier => 0xFFFFFF,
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

#[derive(Clone, Copy)]
pub(super) struct Icon {
    node: Clip,
    /// Made with the first name it shows, and kept.
    name: Option<Label>,
}

impl From<Icon> for Item {
    fn from(icon: Icon) -> Self {
        icon.node.into()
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

    pub fn new(scene: &Scene<'_>, room: Clip, dots: &Dots, dot: Dot, name: &str) -> Reply<Self> {
        let node = scene.spawn(room.into(), dots.pictures[dot as usize], name)?;
        // The art's other frames are for classes of players the game no
        // longer tells apart.
        scene.stop(node)?;
        Ok(Self { node, name: None })
    }

    /// The name over the dot, or none.
    pub fn name(
        &mut self,
        scene: &Scene<'_>,
        dots: &Dots,
        dot: Dot,
        name: Option<&str>,
    ) -> Reply<()> {
        let Some(name) = name else {
            return self.name.map_or(Ok(()), |label| scene.show(label, false));
        };
        let label = match self.name {
            Some(label) => label,
            None => {
                let letters = dots.letters.clone().coloured(dot.name_colour());
                let label = scene.caption(self.node, &letters, "name")?;
                scene.surround(label, Self::DARK_EDGE)?;
                *self.name.insert(label)
            }
        };
        if scene.rewrite(label, name)? {
            let (width, height) = scene.size(label);
            let dot = scene.area_beside(label)?;
            scene.place(label, -width / 2., dot.y - height + 2.)?;
        }
        scene.show(label, true)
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
