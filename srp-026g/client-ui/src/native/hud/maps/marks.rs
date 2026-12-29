//! What the match's mode marks on the maps: places on the ground, and
//! players. Both maps draw it from the modes' state, which has it once.
#![forbid(unsafe_code)]
use super::{Art, Body, Mark, Place, Spot};
use crate::native::glyphs::{self, ARTEFACT, Letter};
use crate::native::hud::{
    ids::Team,
    modes::{Mode, research::Unit},
};
use crate::ui::{Canvas, Clip, Glow, Item, Pen, Scene};
use ui_model::Reply;

/// What a mode marks a player's dot with. No mode has two for one player:
/// Freeze Tag freezes allies and reveals enemies.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Sign {
    /// They have the artefact.
    Carrier,
    /// A frozen ally.
    Frozen,
    /// The enemy's last one who fights, shown to everyone.
    Revealed,
}

impl Sign {
    pub fn of(mode: Option<&Mode>, place: Place, ally: bool) -> Option<Self> {
        let (sign, has) = match mode? {
            Mode::ArtifactHunt(Some(hunt)) => (Self::Carrier, hunt.carrier() == Some(place)),
            Mode::CatchTheArtifact {
                field: Some(field), ..
            } => (Self::Carrier, field.carriers().has(place)),
            Mode::FreezeTag(freeze) if ally => (Self::Frozen, freeze.frozen().has(place)),
            Mode::FreezeTag(freeze) => (Self::Revealed, freeze.revealed().has(place)),
            _ => return None,
        };
        has.then_some(sign)
    }
}

/// The artefact's light round a player: in the middle of what the art draws
/// of them, whatever else is on the dot.
pub(super) fn ring(scene: &Scene<'_>, dot: Clip) -> Reply<Canvas> {
    let drawn = scene.pieces_area(dot);
    let ring = scene.canvas(dot.into(), "ring")?;
    scene.draw(ring, |pen| {
        pen.stroke(2., ARTEFACT, 1.);
        pen.circle(0., 0., 8.);
        pen.no_stroke();
    })?;
    scene.glow(ring, ARTEFACT, 0.9, 6.)?;
    let middle = (drawn.x + drawn.width / 2., drawn.y + drawn.height / 2.);
    scene.place(ring, middle.0, middle.1)?;
    Ok(ring)
}

/// A revealed enemy, whose own dot has no picture: red with a dark edge,
/// under all that is on the dot.
pub(super) fn red(scene: &Scene<'_>, dot: Clip) -> Reply<Canvas> {
    let red = scene.canvas(dot.into(), "revealed")?;
    scene.draw(red, |pen| {
        pen.stroke(1.5, 0x1A0000, 1.);
        pen.fill(0xFF0000, 1.);
        pen.circle(0., 0., 6.);
        pen.end_fill();
    })?;
    let dark_edge = Glow {
        rgb: 0,
        alpha: 0.8,
        blur: 4.,
        strength: 2.,
    };
    scene.surround(red, dark_edge)?;
    scene.lower(red)?;
    Ok(red)
}

/// A unit of Research: its letter on its owner's colour, and round it the
/// capture under way.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Face {
    letter: Letter,
    colour: u32,
    /// The part done, and the colour of who takes it.
    ring: Option<(f64, u32)>,
}

impl Face {
    fn new(unit: &Unit, own: Team) -> Self {
        let colour = |team| glyphs::colour(team, Some(own));
        Self {
            letter: unit.letter(),
            colour: colour(unit.owner),
            ring: unit
                .ring()
                .map(|capture| (capture.part, colour(Some(capture.team)))),
        }
    }

    fn draw(self, pen: &mut Pen<'_>) {
        dark_disc(pen);
        pen.fill(self.colour, 0.95);
        pen.circle(0., 0., RADIUS);
        pen.end_fill();
        if let Some((part, colour)) = self.ring {
            glyphs::ring(pen, RADIUS, 2., part, colour);
        }
        self.letter.draw(pen, RADIUS * 1.1);
    }
}

const RADIUS: f64 = 7.;

fn dark_disc(pen: &mut Pen<'_>) {
    pen.fill(0, 0.5);
    pen.circle(0., 0., RADIUS + 2.);
    pen.end_fill();
}

/// A place the match is about.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Goal {
    Unit(Face),
    Base,
    /// The own one while the viewed player carries what belongs there.
    BaseHighlighted,
    EnemyBase,
    /// An artefact on the ground.
    Artefact,
}

impl Goal {
    /// All of the mode's, the first under the others.
    pub fn of(mode: Option<&Mode>) -> Vec<(Self, Spot)> {
        match mode {
            Some(Mode::Research(Some(research))) => research
                .units()
                .map(|(unit, _)| (Self::Unit(Face::new(unit, research.own())), unit.at))
                .collect(),
            Some(Mode::ArtifactHunt(Some(hunt))) => {
                let own = if hunt.viewer_carries() {
                    Self::BaseHighlighted
                } else {
                    Self::Base
                };
                // A base keeps its place in the list when the view goes over
                // to the other team: the first team's comes first.
                let bases = [
                    (own, hunt.bases().own),
                    (Self::EnemyBase, hunt.bases().enemy),
                ];
                let lying = hunt.lying().map(|at| (Self::Artefact, at));
                hunt.own()
                    .first_of(bases)
                    .into_iter()
                    .chain(lying)
                    .collect()
            }
            Some(Mode::CatchTheArtifact {
                field: Some(field), ..
            }) => field.spots().map(|at| (Self::Artefact, at)).collect(),
            _ => Vec::new(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Figure {
    Unit(Canvas),
    Base(Clip),
    Artefact(Canvas),
}

impl From<Figure> for Item {
    fn from(figure: Figure) -> Self {
        match figure {
            Figure::Unit(canvas) | Figure::Artefact(canvas) => canvas.into(),
            Figure::Base(clip) => clip.into(),
        }
    }
}

impl Figure {
    pub fn new(scene: &Scene<'_>, room: Clip, art: &Art, goal: &Goal, name: &str) -> Reply<Self> {
        let base = |mark: Mark| {
            scene
                .spawn(room.into(), art.marks[mark as usize], name)
                .map(Self::Base)
        };
        match goal {
            Goal::Unit(face) => {
                let canvas = scene.canvas(room.into(), name)?;
                scene.draw(canvas, |pen| face.draw(pen))?;
                Ok(Self::Unit(canvas))
            }
            Goal::Base => base(Mark::Base),
            Goal::BaseHighlighted => base(Mark::BaseHighlighted),
            Goal::EnemyBase => base(Mark::EnemyBase),
            Goal::Artefact => {
                let canvas = scene.canvas(room.into(), name)?;
                scene.draw(canvas, |pen| {
                    dark_disc(pen);
                    glyphs::orb(pen, RADIUS);
                })?;
                let light = Glow {
                    rgb: ARTEFACT,
                    alpha: 0.9,
                    blur: 6.,
                    strength: 1.5,
                };
                scene.surround(canvas, light)?;
                Ok(Self::Artefact(canvas))
            }
        }
    }
}

impl Body<Goal> for Figure {
    /// A unit changes with every tick of a capture. A new one would lie over
    /// its neighbours, and stand as the ground is turned until the next tick.
    fn redraw(&mut self, scene: &Scene<'_>, _: &Goal, now: &Goal) -> Reply<bool> {
        let (Self::Unit(canvas), Goal::Unit(face)) = (self, now) else {
            return Ok(false);
        };
        scene.draw(*canvas, |pen| face.draw(pen)).map(|()| true)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::native::hud::{
        modes::{Event, Message, Modes},
        read::testing::numbers,
    };
    use std::time::Duration;

    /// The state of a match of this type after one more call of the game.
    pub fn modes(game_type: f64, path: &str, values: &[f64]) -> Modes {
        let mut modes = Modes::new();
        for (path, values) in [("set_game_type", &[game_type][..]), (path, values)] {
            let told = Message::parse(path, &numbers(values)).unwrap().unwrap();
            modes.step(Event::Told(told), Duration::ZERO).unwrap();
        }
        modes
    }

    /// Artifact Hunt for a viewer of this team. The first team's base is at
    /// (-60, 20), the other's at (80, -60).
    pub fn hunt(own: f64, changes: &[(usize, f64)]) -> Modes {
        let mut values = [
            own, 1., 2., 5., 2., 0., 0., 0., 0., 0., 0., 0., 5., 0., 4., 0., 0., 0., 255., 2., 0.,
            8600., 20_000., 2., 0., -60., 20., 1., 80., -60.,
        ];
        for &(at, value) in changes {
            values[at] = value;
        }
        modes(13., "artefact_hunt_update", &values)
    }

    pub fn carried(place: f64, viewed: f64) -> [(usize, f64); 5] {
        let team = if place < 10. { 0. } else { 1. };
        [(4, 4.), (15, 2.), (18, place), (19, team), (20, viewed)]
    }

    /// Two lie, and place 11 has the third artefact.
    pub const CATCH: [f64; 18] = [
        12., 40., 180., 2., 60_000., 20., 21., 45_500., 90., 99., 30_500., 0., 0., 0., 1., 11., 0.,
        0.,
    ];

    fn sign(modes: &Modes, place: u32, ally: bool) -> Option<Sign> {
        Sign::of(modes.mode(), Place::new(place).unwrap(), ally)
    }

    #[test]
    fn a_frozen_ally_and_a_revealed_enemy_are_marked_and_not_the_other_way_round() {
        let frozen = modes(12., "freeze_tag_rows", &[f64::from(1 << 1)]);
        assert_eq!(sign(&frozen, 1, true), Some(Sign::Frozen));
        assert_eq!(sign(&frozen, 1, false), None);
        assert_eq!(sign(&frozen, 2, true), None);
        let revealed = modes(12., "freeze_tag_revealed", &[f64::from(1 << 11)]);
        assert_eq!(sign(&revealed, 11, false), Some(Sign::Revealed));
        assert_eq!(sign(&revealed, 11, true), None);
        assert_eq!(sign(&revealed, 12, false), None);
    }

    #[test]
    fn who_has_an_artefact_is_marked_for_both_teams() {
        for modes in [
            hunt(0., &carried(11., 0.)),
            modes(19., "catch_battery_update", &CATCH),
        ] {
            for ally in [true, false] {
                assert_eq!(sign(&modes, 11, ally), Some(Sign::Carrier));
                assert_eq!(sign(&modes, 1, ally), None);
            }
        }
        assert_eq!(sign(&hunt(0., &[]), 11, false), None);
        let elsewhere = modes(4., "set_tickets_required", &[150.]);
        assert_eq!(sign(&elsewhere, 11, false), None);
        assert_eq!(Sign::of(None, Place::new(1).unwrap(), true), None);
    }

    fn at(x: f64, y: f64) -> Spot {
        Spot { x, y }
    }

    #[test]
    fn a_unit_has_its_owners_colour_and_the_ring_of_who_takes_it() {
        let blue = glyphs::colour(Some(0), Some(0));
        let red = glyphs::colour(Some(1), Some(0));
        let grey = glyphs::colour(None, Some(0));
        // Nobody's, taken by the first team; the second team's, whole.
        let units = [
            1., 0., 0., 100., 2., 0., 10., 20., 2., 0., 50., 1., 0., 0., 1., -30., 40., 1., 1.,
            100., 0., 0., 0., 5000., 0.,
        ];
        // The game's own player is of the second team.
        let goals = Goal::of(modes(5., "research_update", &units).mode());
        let first = Face {
            letter: Letter::A,
            colour: grey,
            ring: Some((0.5, red)),
        };
        let second = Face {
            letter: Letter::B,
            colour: blue,
            ring: None,
        };
        assert_eq!(
            goals,
            [
                (Goal::Unit(first), at(10., 20.)),
                (Goal::Unit(second), at(-30., 40.))
            ]
        );
    }

    #[test]
    fn the_hunts_bases_are_the_viewers_and_the_artefact_shows_while_it_lies() {
        let goals = |modes: Modes| Goal::of(modes.mode());
        let (first, second) = (at(-60., 20.), at(80., -60.));
        assert_eq!(
            goals(hunt(0., &[])),
            [(Goal::Base, first), (Goal::EnemyBase, second)]
        );
        // The first team's comes first for either viewer.
        assert_eq!(
            goals(hunt(1., &carried(11., 1.))),
            [(Goal::EnemyBase, first), (Goal::BaseHighlighted, second)]
        );
        assert_eq!(
            goals(hunt(0., &carried(2., 0.))),
            [(Goal::Base, first), (Goal::EnemyBase, second)]
        );
        let lying = [(4, 3.), (15, 1.), (16, 25.), (17, -5.)];
        assert_eq!(
            goals(hunt(0., &lying))[2..],
            [(Goal::Artefact, at(25., -5.))]
        );
        assert_eq!(
            goals(modes(19., "catch_battery_update", &CATCH)),
            [
                (Goal::Artefact, at(20., 21.)),
                (Goal::Artefact, at(90., 99.))
            ]
        );
        assert_eq!(goals(modes(12., "freeze_tag_rows", &[3.])), []);
    }
}
