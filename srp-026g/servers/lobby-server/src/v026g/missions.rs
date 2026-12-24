//! The people of the missions that rooms play: each with the team he is on, the name he goes by and the
//! outfit he comes in. They stand in the order of their match's bodies ([`mission::Cast::men`]), so the
//! match server finds each man in his place.
//!
//! A look names clothes by the game's own names. They are looked up once, when the server starts.

use std::fmt;
use std::sync::Arc;

use mission::cast::Man;
use mission::shared::{Gear, Look};
use mission::words::{Armour, Role, Word};
use mission::{Humans, Mission, Name};
use survarium::v026g::clothes::{Clothes, OwnPiece, Vest};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::loadouts::{BotRole, BotTier, RusherKits};
use survarium::v026g::lobby::rooms::RoomCode;
use survarium::v026g::match_msgs::static_info::MatchProfile;
use survarium::v026g::outfit::Outfit;

/// The players' own side.
const PLAYERS: u8 = 0;
const OTHERS: u8 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Person {
    /// Over his head and in the kill list.
    name: String,
    team: u8,
    outfit: Outfit,
}

/// Who a room's match of a mission is made with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roster {
    humans: Humans,
    /// In the order of the match's bodies.
    people: Arc<[Person]>,
}

impl Roster {
    pub fn of(mission: &Mission) -> Result<Roster, NotInGame> {
        let men = mission.cast.men().into_iter();
        let people = men.map(|man| Person::of(mission, man));
        Ok(Roster {
            humans: mission.head.humans,
            people: people.collect::<Result<_, _>>()?,
        })
    }

    /// Whether so many players may play it; if not, what their room is told.
    pub(super) fn takes(&self, ready: u32) -> Result<(), RoomCode> {
        let Humans { least, most } = self.humans;
        let told = |players: i64| u32::try_from(players).unwrap_or(u32::MAX);
        if i64::from(ready) < least {
            Err(RoomCode::TooFew {
                ready,
                needed: told(least),
            })
        } else if i64::from(ready) > most {
            Err(RoomCode::TooManyForMission {
                ready,
                most: told(most),
            })
        } else {
            Ok(())
        }
    }

    /// How many of its people are on each team.
    pub(super) fn on_teams(&self) -> [usize; 2] {
        let teams = self.people.iter().map(|person| person.team);
        [PLAYERS, OTHERS].map(|team| teams.clone().filter(|&on| on == team).count())
    }

    /// Each of its people's profile in a match of this tier.
    pub(super) fn profiles(&self, tier: BotTier, rushers: RusherKits) -> Vec<MatchProfile> {
        let people = self.people.iter();
        let profiles =
            people.map(|Person { name, team, outfit }| outfit.profile(name, *team, tier, rushers));
        profiles.collect()
    }
}

impl Person {
    fn of(mission: &Mission, man: Man) -> Result<Person, NotInGame> {
        let look = &mission.shared.looks[&man.person.look];
        let outfit = outfit(mission, look).map_err(|(kind, name)| NotInGame {
            mission: mission.head.name.clone(),
            look: man.person.look.clone(),
            kind,
            name,
        })?;
        let shown = &mission.shared.shown_names[&man.person.shown_name].shown;
        Ok(Person {
            // Nothing is counted yet when he gets his name, and no name has a number.
            name: shown.forms(|_| String::new()).concat(),
            team: if man.with_players { PLAYERS } else { OTHERS },
            outfit,
        })
    }
}

/// The outfit of a look, or what it asks for that no man can be dressed in.
fn outfit(mission: &Mission, look: &Look) -> Result<Outfit, (Clothing, String)> {
    let faction = match &mission.shared.factions[&look.faction].dress {
        Some(word) => {
            let faction = Dictionary::shared().faction_named(word);
            Some(faction.ok_or_else(|| (Clothing::Dress, word.clone()))?)
        }
        None => None,
    };
    let own = look.wears.iter().map(|name| {
        let piece = OwnPiece::named(name);
        piece.ok_or_else(|| (Clothing::Piece, name.clone()))
    });
    let tiers_up = match look.gear {
        Gear::OfPlayers { tiers_up } => tiers_up,
        Gear::OfLevel(level) => return Err((Clothing::Level, level.to_string())),
    };
    if let Some(part) = look.without.first() {
        return Err((Clothing::Bare, part.written().to_owned()));
    }
    Ok(Outfit {
        role: match look.role {
            Role::Rusher => BotRole::Rusher,
            Role::Support => BotRole::Support,
            Role::Camper => BotRole::Camper,
            Role::Flanker => BotRole::Flanker,
        },
        tiers_up,
        clothes: Clothes {
            faction,
            vest: look.armour.map(|armour| match armour {
                Armour::Light => Vest::Light,
                Armour::Medium => Vest::Medium,
                Armour::Heavy => Vest::Heavy,
            }),
            mask: look.mask,
            own: own.collect::<Result<_, _>>()?,
        },
        grenades: look.grenades,
    })
}

/// A look asks for clothes that no man can be dressed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotInGame {
    mission: Name,
    look: Name,
    kind: Clothing,
    name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clothing {
    Dress,
    Piece,
    /// An outfit of one level whatever the players' is, and a part of the body that stays bare: the game's outfits
    /// have no such form yet.
    Level,
    Bare,
}

impl std::error::Error for NotInGame {}

impl fmt::Display for NotInGame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let NotInGame {
            mission,
            look,
            kind,
            name,
        } = self;
        let (kind, why) = match kind {
            Clothing::Dress => ("the dress", "the game does not have"),
            Clothing::Piece => ("the piece of clothing", "the game does not have"),
            Clothing::Level => ("the outfit of level", "no man can be dressed in yet"),
            Clothing::Bare => ("a bare part", "no man can be dressed in yet"),
        };
        write!(
            f,
            "the mission '{mission}': its look '{look}' asks for {kind} '{name}', which {why}"
        )
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::collections::BTreeSet;

    use mission::Text;
    use mission::cast::{Character, Group, People, Person as Role};
    use mission::shared::{Faction, ShownName};
    use mission::words::BarePart;

    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    /// For one to three players: a friend of theirs, two guards and their lookout, in place of the kept mission's people.
    pub(crate) fn a_mission() -> Mission {
        let mut mission = mission_content::kept_mission();
        mission.head.humans = Humans { least: 1, most: 3 };
        let shared = &mut mission.shared;
        let faction = |dress: &str| Faction {
            emblem: None,
            dress: Some(dress.to_owned()),
            voice: None,
        };
        shared.factions = [
            (name("settlers"), faction("scavengers")),
            (name("smugglers"), faction("black_market")),
        ]
        .into();
        let shown = |shown: &str, faction: &str| ShownName {
            shown: Text::read(shown).expect("a line"),
            faction: name(faction),
        };
        shared.shown_names = [
            (name("wren"), shown("Wren", "settlers")),
            // The mark behind it is for its translators.
            (name("guard"), shown("Guard{#of_a_camp}", "smugglers")),
            (name("lookout"), shown("Lookout", "smugglers")),
        ]
        .into();
        let look = |faction: &str, role, mask| Look {
            faction: name(faction),
            role,
            gear: Gear::OfPlayers { tiers_up: 0 },
            armour: None,
            mask,
            wears: Vec::new(),
            without: BTreeSet::new(),
            grenades: None,
        };
        shared.looks = [
            (
                name("wren"),
                look("settlers", super::Role::Flanker, Some(false)),
            ),
            (name("guard"), look("smugglers", super::Role::Support, None)),
            (
                name("lookout"),
                look("smugglers", super::Role::Camper, Some(true)),
            ),
        ]
        .into();
        let person = |word: &str| Role {
            shown_name: name(word),
            look: name(word),
            profile: name("man"),
        };
        let character = |word: &str| {
            People::Character(Character {
                name: name(word),
                person: person(word),
                prefers: None,
                starts: None,
                needed: None,
            })
        };
        let group = |side: &str, people| Group {
            side: name(side),
            people,
            mix: Vec::new(),
            life: None,
        };
        let guards = People::Unnamed {
            count: 2,
            per_player: None,
            person: person("guard"),
        };
        mission.cast.groups = [
            (
                name("camp"),
                group("millers", vec![guards, character("lookout")]),
            ),
            (name("scout"), group("locals", vec![character("wren")])),
        ]
        .into();
        mission
    }

    /// Why no server starts with this mission.
    fn refused(change: impl FnOnce(&mut Mission)) -> String {
        let mut mission = a_mission();
        change(&mut mission);
        Roster::of(&mission)
            .expect_err("a look the game cannot dress")
            .to_string()
    }

    #[test]
    fn clothes_that_the_game_does_not_have_are_refused_with_the_look_that_asks_for_them() {
        let dress = refused(|mission| {
            let smugglers = mission.shared.factions.get_mut(&name("smugglers")).unwrap();
            smugglers.dress = Some("smuggler".to_owned());
        });
        assert_eq!(
            dress,
            "the mission 'first': its look 'guard' asks for the dress 'smuggler', which the game does not have"
        );
        let piece = refused(|mission| {
            let lookout = mission.shared.looks.get_mut(&name("lookout")).unwrap();
            lookout.wears = vec!["bm_back_1".to_owned(), "ak_74u".to_owned()];
        });
        assert_eq!(
            piece,
            "the mission 'first': its look 'lookout' asks for the piece of clothing 'ak_74u', which the game does not have"
        );
    }

    #[test]
    fn what_no_man_can_be_dressed_in_yet_is_refused_too() {
        let change = |change: fn(&mut Look)| {
            refused(|mission| change(mission.shared.looks.get_mut(&name("wren")).unwrap()))
        };
        let start = "the mission 'first': its look 'wren' asks for";
        let end = "which no man can be dressed in yet";
        let of_level = change(|look| look.gear = Gear::OfLevel(3));
        assert_eq!(of_level, format!("{start} the outfit of level '3', {end}"));
        let bare = change(|look| look.without = [BarePart::Back].into());
        assert_eq!(bare, format!("{start} a bare part 'back', {end}"));
    }
}
