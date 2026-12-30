//! The corner map and the map of the Tab list: one map, twice.
#![forbid(unsafe_code)]

mod crowd;
mod ground;
mod map;
mod marks;
mod player;

use super::frame::{Align, Frame, Hang, Options, Slot};
use super::ids::{Place, Team};
use super::modes::{self, Mode, Modes};
use super::read::{Row, exactly, flag, list, number, text, uint};
use super::tab_list;
use crate::Value;
use crate::ui::{Clip, Scene, Symbol};
use crowd::{Body, Crowd};
use ground::{Atlas, Ground, Pixel, Sheet};
use map::{Map, Stand};
use marks::Sign;
use player::{Dot, Dots, Icon, Look};
use std::collections::BTreeMap;
use ui_model::{Fault, Reply};

/// Where the corner map is, a setting.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Corner {
    Top,
    Bottom,
    Hidden,
}

/// Somewhere on the map's ground, in metres.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Spot {
    pub x: f64,
    pub y: f64,
}

impl Spot {
    pub fn parse(x: &Value, y: &Value) -> Reply<Self> {
        Ok(Self {
            x: number(x)?,
            y: number(y)?,
        })
    }
}

/// The player whose view it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Own {
    pub at: Spot,
    /// Radians. The marks of hits turn with it too.
    pub turn: f64,
    pub team: Option<Team>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Player {
    pub place: Place,
    pub team: Option<Team>,
    pub at: Spot,
    pub turn: f64,
    pub own: bool,
    pub carrying: bool,
    pub squad: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mark {
    Base,
    /// The own base while the player carries what belongs there.
    BaseHighlighted,
    EnemyBase,
    Artefact,
    BatterySpawn,
    Resupply,
}

impl Mark {
    const ALL: [Self; 6] = [
        Self::Base,
        Self::BaseHighlighted,
        Self::EnemyBase,
        Self::Artefact,
        Self::BatterySpawn,
        Self::Resupply,
    ];

    fn picture(self) -> &'static str {
        match self {
            Self::Base => "Base",
            Self::BaseHighlighted => "BaseHighlighted",
            Self::EnemyBase => "BaseEnemy",
            Self::Artefact => "ArtifactArrow",
            Self::BatterySpawn => "SpawnIcon",
            Self::Resupply => "ResupplyIcon",
        }
    }

    fn parse(value: &Value) -> Reply<Self> {
        match text(value)?.as_str() {
            "base" => Ok(Self::Base),
            "base_highlighted" => Ok(Self::BaseHighlighted),
            "base_enemy" => Ok(Self::EnemyBase),
            "artifact" => Ok(Self::Artefact),
            "battery_spawn" => Ok(Self::BatterySpawn),
            "resupply" => Ok(Self::Resupply),
            _ => Err(Fault::Argument),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Object {
    pub id: u32,
    pub mark: Mark,
    pub at: Spot,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Message {
    Corner(Corner),
    /// A match's map by its project's name.
    Map(String),
    /// Whether the corner map turns with the player.
    Turns(bool),
    Own(Own),
    /// All the players to show. Who is not listed goes.
    Players(Vec<Player>),
    Objects(Vec<Object>),
    /// Alt held or let go: names on the Tab map.
    Alt(bool),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_minimap_position" => {
                let [corner] = exactly(args)?;
                Ok(Self::Corner(match uint(corner)? {
                    0 => Corner::Top,
                    2 => Corner::Hidden,
                    // The setting is a number in the player's file.
                    _ => Corner::Bottom,
                }))
            }
            "set_minimap_props" => {
                let [row] = exactly(args)?;
                text(Row::of(row)?.get("map")?).map(Self::Map)
            }
            "set_rotable" => {
                let [turns] = exactly(args)?;
                flag(turns).map(Self::Turns)
            }
            "update_local_player" => {
                let [x, y, turn, team] = exactly(args)?;
                Ok(Self::Own(Own {
                    at: Spot::parse(x, y)?,
                    turn: number(turn)?,
                    team: Team::parse(team)?,
                }))
            }
            "update_players" => {
                let [players] = exactly(args)?;
                list(players, |row| {
                    let row = Row::of(row)?;
                    Ok(Player {
                        place: Place::parse(row.get("player_id")?)?,
                        team: Team::parse(row.get("team")?)?,
                        at: Spot::parse(row.get("player_pos_x")?, row.get("player_pos_y")?)?,
                        turn: number(row.get("player_rotation_in_rad")?)?,
                        own: flag(row.get("is_local_player")?)?,
                        carrying: flag(row.get("is_carrying_item")?)?,
                        squad: flag(row.get("is_squad_player")?)?,
                    })
                })
                .map(Self::Players)
            }
            "update_objects" => {
                let [objects] = exactly(args)?;
                list(objects, |row| {
                    let row = Row::of(row)?;
                    Ok(Object {
                        id: uint(row.get("id")?)?,
                        mark: Mark::parse(row.get("type")?)?,
                        at: Spot::parse(row.get("pos_x")?, row.get("pos_y")?)?,
                    })
                })
                .map(Self::Objects)
            }
            "show_map_names" => {
                let [held] = exactly(args)?;
                flag(held).map(Self::Alt)
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}

/// What both maps draw with, found in the art once.
struct Art {
    dots: Dots,
    marks: [Symbol; Mark::ALL.len()],
}

/// What the game said last of the players. Both maps draw it.
#[derive(Default)]
struct Seen {
    own: Option<Own>,
    players: Vec<Player>,
    names: BTreeMap<Place, String>,
}

impl Seen {
    fn ally(&self, player: &Player) -> bool {
        // A match joined late lists the allies before the own player is in
        // the world and has said their team. The second is taken for it.
        player.team == self.own.map_or(Some(Team::Second), |own| own.team)
    }

    /// Everyone with a dot of their own, and as what. Nothing else says who
    /// is on the maps.
    fn dots(&self, modes: &Modes) -> impl Iterator<Item = (Place, Look, Spot)> {
        let (mode, no_allies) = (modes.mode(), modes.forced().hides_allies());
        self.players.iter().filter_map(move |player| {
            let ally = self.ally(player);
            // Until the own team is known anyone may be an ally.
            if no_allies && (ally || self.own.is_none_or(|own| own.team.is_none())) {
                return None;
            }
            let look = Look {
                dot: Dot::of(player, ally)?,
                sign: Sign::of(mode, player.place, ally),
            };
            Some((player.place, look, player.at))
        })
    }

    /// Whether the player whose view it is has an artefact.
    fn own_carries(&self, mode: Option<&Mode>) -> bool {
        match mode {
            Some(Mode::ArtifactHunt(Some(hunt))) => hunt.viewer_carries(),
            // The game says places alone, and the own one in its list.
            Some(Mode::CatchTheArtifact {
                field: Some(field), ..
            }) => {
                let own = self.players.iter().find(|player| player.own);
                own.is_some_and(|own| field.carriers().has(own.place))
            }
            _ => false,
        }
    }
}

/// Which map writes the players' names.
#[derive(Clone, Copy, Default)]
struct Naming {
    corner: bool,
    tab: bool,
    /// Held, it turns the Tab map's setting round.
    alt: bool,
}

pub(super) struct Maps {
    art: Art,
    atlas: Atlas,
    seen: Seen,
    naming: Naming,
    setting: Corner,
    /// The size of the corner map's round frame. What it draws is larger.
    round: (f64, f64),
    corner: Map,
    tab: Map,
}

impl Maps {
    /// The corner map lies in a black next to nothing, this wide and high.
    const DUSK: f64 = 1725.;

    /// `tab` is the Tab map's art, in the Tab list's.
    pub fn new(scene: &Scene<'_>, frame: &mut Frame, tab: Clip) -> Reply<Self> {
        let room = frame.slot(Slot::Map);
        let corner = scene.spawn(room, scene.symbol("SrvMinimap")?, "art")?;
        let part = |name| scene.clip(corner, name).ok_or(Fault::Artwork);
        let dusk = part("sizeBitmap")?;
        let (width, height) = scene.size(dusk);
        scene.stretch(dusk, (Self::DUSK / width, Self::DUSK / height))?;
        let mut marks = Vec::with_capacity(Mark::ALL.len());
        for mark in Mark::ALL {
            marks.push(scene.symbol(mark.picture())?);
        }
        let maps = Self {
            art: Art {
                dots: Dots::new(scene, room)?,
                marks: marks.try_into().map_err(|_| Fault::Limit)?,
            },
            atlas: Atlas::new(scene)?,
            seen: Seen::default(),
            naming: Naming::default(),
            setting: Corner::Bottom,
            round: scene.size(part("compass")?),
            corner: Map::new(scene, corner, Stand::Centred(Pixel::default()))?,
            tab: Map::new(scene, tab, Stand::Still)?,
        };
        maps.hang(scene, frame)?;
        Ok(maps)
    }

    pub fn handle(
        &mut self,
        scene: &Scene<'_>,
        frame: &mut Frame,
        modes: &Modes,
        message: Message,
    ) -> Reply<()> {
        match message {
            Message::Corner(setting) => {
                self.setting = setting;
                self.hang(scene, frame)?;
                self.show(scene, modes)
            }
            Message::Map(project) => {
                let sheet = self.atlas.sheet(&project);
                self.corner.lay(scene, &sheet)?;
                self.tab.lay(scene, &sheet)?;
                self.hang(scene, frame)?;
                self.centre_tab(scene, &sheet)?;
                self.show(scene, modes)
            }
            Message::Turns(turns) => self.corner.turn_with_player(scene, turns),
            Message::Own(own) => {
                let before = self.seen.own.replace(own);
                // The next list comes after this. Who is an ally by now is
                // not seen until then.
                if modes.forced().hides_allies() && before.map(|own| own.team) != Some(own.team) {
                    self.each(|map, art, seen| map.players(scene, art, seen, modes))?;
                }
                self.each(|map, _, _| map.own(scene, own))
            }
            Message::Players(players) => {
                self.seen.players = players;
                self.each(|map, art, seen| map.players(scene, art, seen, modes))
            }
            Message::Objects(objects) => self.each(|map, art, _| map.objects(scene, art, &objects)),
            Message::Alt(held) => {
                self.naming.alt = held;
                self.name(scene)
            }
        }
    }

    fn each(&mut self, mut act: impl FnMut(&mut Map, &Art, &Seen) -> Reply<()>) -> Reply<()> {
        act(&mut self.corner, &self.art, &self.seen)?;
        act(&mut self.tab, &self.art, &self.seen)
    }

    /// Where the setting has the corner map. Hidden, it keeps its place.
    fn hang(&self, scene: &Scene<'_>, frame: &mut Frame) -> Reply<()> {
        let down = match self.setting {
            Corner::Top => Align::Start(36.),
            Corner::Bottom => Align::End(-36.),
            Corner::Hidden => return Ok(()),
        };
        let hang = Hang::Sized {
            across: Align::Start(78.),
            down,
            size: self.round,
        };
        frame.hang(scene, Slot::Map, hang)?;
        frame.reflow(scene)
    }

    fn show(&mut self, scene: &Scene<'_>, modes: &Modes) -> Reply<()> {
        let shown = self.setting != Corner::Hidden;
        self.tab.show(scene, true)?;
        self.corner.show(scene, shown)?;
        self.corner
            .follow(scene, &self.art, &self.seen, modes, shown)
    }

    /// The Tab map's ground, without the black around it, in the middle of
    /// its square between the two teams.
    fn centre_tab(&self, scene: &Scene<'_>, sheet: &Sheet) -> Reply<()> {
        const SQUARE: (f64, f64) = (440., 245.);
        const SIDE: f64 = 460.;
        let lit = scene.lit_area(sheet.picture)?;
        self.tab.place(
            scene,
            SQUARE.0 - lit.x + (SIDE - lit.width) / 2.,
            SQUARE.1 - lit.y + (SIDE - lit.height) / 2.,
        )
    }

    /// Tab went down or up. The frame shows and hides the list with its map.
    pub fn open(&mut self, scene: &Scene<'_>, modes: &Modes, open: bool) -> Reply<()> {
        self.tab.follow(scene, &self.art, &self.seen, modes, open)
    }

    /// The mode marks something else, or someone else.
    pub fn mark(&mut self, scene: &Scene<'_>, modes: &Modes) -> Reply<()> {
        self.each(|map, art, seen| map.mark(scene, art, seen, modes))
    }

    /// The match's players by their places.
    pub fn players(&mut self, scene: &Scene<'_>, players: &[tab_list::Player]) -> Reply<()> {
        self.seen.names = players
            .iter()
            .filter(|player| !player.name.is_empty())
            .map(|player| (player.place, player.name.clone()))
            .collect();
        self.each(|map, art, seen| map.write_names(scene, art, seen))
    }

    pub fn options(&mut self, scene: &Scene<'_>, options: &Options) -> Reply<()> {
        self.naming.corner = options.minimap_names;
        self.naming.tab = options.map_names;
        self.name(scene)
    }

    fn name(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let Naming { corner, tab, alt } = self.naming;
        let Self { art, seen, .. } = self;
        self.corner.name(scene, art, seen, corner)?;
        self.tab.name(scene, art, seen, tab != alt)
    }

    /// The names stay: the game sends the next match's before anyone is on
    /// the maps.
    pub fn new_match(&mut self, scene: &Scene<'_>, modes: &Modes) -> Reply<()> {
        self.seen.own = None;
        self.seen.players.clear();
        self.each(|map, _, _| map.clear(scene))?;
        self.open(scene, modes, false)
    }
}

#[cfg(test)]
mod tests {
    use super::super::frame::Forced;
    use super::marks::tests::{CATCH, carried, hunt, modes as told};
    use super::*;
    use crate::ui::Moment;

    fn player(place: u32, team: Team, own: bool) -> Player {
        Player {
            place: Place::new(place).unwrap(),
            team: Some(team),
            at: Spot { x: 0., y: 0. },
            turn: 0.,
            own,
            carrying: false,
            squad: false,
        }
    }

    #[test]
    fn faction_wars_lists_enemies_alone_and_nobody_until_it_knows_them() {
        let mut modes = Modes::new();
        let mut seen = Seen {
            players: vec![
                player(1, Team::First, false),
                player(5, Team::First, true),
                player(11, Team::Second, false),
            ],
            ..Seen::default()
        };
        let places = |seen: &Seen, modes: &Modes| -> Vec<_> {
            seen.dots(modes).map(|(place, ..)| place.get()).collect()
        };
        assert_eq!(places(&seen, &modes), [1, 11]);
        let war = modes::Message::Force(Some(Forced::FactionWars));
        modes
            .step(modes::Event::Told(war), Moment::default())
            .unwrap();
        assert!(places(&seen, &modes).is_empty());
        for (team, others) in [(Team::First, 11), (Team::Second, 1)] {
            seen.own = Some(Own {
                at: Spot { x: 0., y: 0. },
                turn: 0.,
                team: Some(team),
            });
            assert_eq!(places(&seen, &modes), [others]);
        }
    }

    #[test]
    fn the_own_arrow_is_ringed_while_its_player_has_an_artefact() {
        let mut seen = Seen::default();
        let carries = |seen: &Seen, modes: &Modes| seen.own_carries(modes.mode());
        // The hunt says itself that it is the viewed player.
        assert!(carries(&seen, &hunt(0., &carried(5., 1.))));
        assert!(!carries(&seen, &hunt(0., &carried(5., 0.))));
        // Catch the Artifact says places: here 11 has one.
        let caught = told(19., "catch_battery_update", &CATCH);
        assert!(!carries(&seen, &caught));
        seen.players = vec![
            player(11, Team::Second, false),
            player(5, Team::First, true),
        ];
        assert!(!carries(&seen, &caught));
        seen.players = vec![player(11, Team::Second, true)];
        assert!(carries(&seen, &caught));
        // They have no dot of their own to ring.
        assert_eq!(seen.dots(&caught).count(), 0);
    }
}
