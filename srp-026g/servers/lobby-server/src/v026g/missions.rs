//! The missions that the rooms offer: what a mission's card says, and the bodies of its matches, each with the side it
//! is on first, the name it goes by and the outfits of the men who have it one after another. They are dealt as the
//! match server deals them ([`mission::bodies`]), so it finds each man's in its place.
//!
//! A look names clothes by the game's own names. They are looked up once, when the server starts.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use mission::bodies::{Dressed, NoBody};
use mission::shared::{Gear, Look};
use mission::words::{Armour, Artefact, BarePart, Role};
use mission::{ForMatch, Humans, Language, Mission, Name, Text};
use artefact_carry::keeper::Kind;
use mission_rule::Side;
use session::v026g::match_kind::MissionLevel;
use srp_modifier_kinds::tough_line;
use survarium::v026g::clothes::{self, Clothes, OwnPiece, Vest};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::faces::{Face, Faces};
use survarium::v026g::loadouts::{BotRole, BotTier, RusherKits};
use survarium::v026g::lobby::missions::MissionCard;
use survarium::v026g::lobby::rooms::{LEVELS_MOST, RoomCode};
use survarium::v026g::maps::MapId;
use survarium::v026g::match_msgs::static_info::MatchProfile;
use survarium::v026g::outfit::{self, GearTier, Outfit, OwnGun};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Body {
    /// Over its head and in the kill list.
    name: String,
    /// The same in each other language in which the mission has it.
    called: BTreeMap<Language, String>,
    side: Side,
    outfits: Vec<Outfit>,
    /// Its own face; None: drawn for each match.
    face: Option<Face>,
}

/// A mission that the rooms offer: what its card says, and who its matches are made with. It has other people with
/// two players than with one, and other numbers of foes at each difficulty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    humans: Humans,
    minutes: u16,
    /// The names of its difficulties: a [`MissionLevel`] counts them.
    levels: Vec<String>,
    title: Words,
    about: Words,
    rosters: BTreeMap<(MissionLevel, u8), Roster>,
}

/// A line of a mission's card, in English and in the languages that have it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Words {
    english: String,
    others: BTreeMap<Language, String>,
}

impl Words {
    fn of(mission: &Mission, line: &Text) -> Words {
        // A card's lines count nothing.
        let others = mission.translations.iter().filter_map(|(&language, lines)| {
            let translated = lines.get(line.written())?;
            Some((language, translated.forms(|_| String::new()).concat()))
        });
        Words {
            english: line.forms(|_| String::new()).concat(),
            others: others.collect(),
        }
    }

    fn in_language(&self, language: Option<Language>) -> &str {
        language.and_then(|language| self.others.get(&language)).unwrap_or(&self.english)
    }
}

/// Who a room's match of a mission is made with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roster {
    level: MissionLevel,
    /// In the order of the match's bodies.
    bodies: Arc<[Body]>,
    /// What its rushers wear in a match, and so what their own guns were looked up for.
    rushers: RusherKits,
}

impl Offered {
    /// `rushers`: the lobby's own setting for all bots ([`super::pvb::Config::rusher_kits`]).
    pub fn of(mission: &Mission, rushers: RusherKits) -> Result<Offered, NoRoster> {
        let humans = mission.head.humans;
        let levels: Vec<&Name> = mission.head.difficulties.iter().take(LEVELS_MOST.into()).collect();
        let mut rosters = BTreeMap::new();
        for (level, name) in levels.iter().enumerate() {
            let level = MissionLevel(level as u8);
            for players in (humans.least..=humans.most).filter_map(|players| u8::try_from(players).ok()) {
                let of_match = mission.clone().for_match(name, players).expect("a level that it offers");
                rosters.insert((level, players), Roster::of(&of_match, level, rushers)?);
            }
        }
        Ok(Offered {
            humans,
            minutes: (mission.head.time_limit.0 / 60.0).ceil() as u16,
            levels: levels.iter().map(|name| name.to_string()).collect(),
            title: Words::of(mission, &mission.head.title),
            about: Words::of(mission, &mission.head.about),
            rosters,
        })
    }

    /// The most players it takes: the size of its room.
    pub(super) fn most(&self) -> u8 {
        u8::try_from(self.humans.most).unwrap_or(u8::MAX)
    }

    pub(super) fn offers(&self, level: MissionLevel) -> bool {
        usize::from(level.0) < self.levels.len()
    }

    /// Its card for a movie in `language` (`None`: English).
    pub(super) fn card(&self, map: MapId, language: Option<Language>) -> MissionCard<'_> {
        MissionCard {
            map,
            least: u8::try_from(self.humans.least).unwrap_or(u8::MAX),
            most: self.most(),
            minutes: self.minutes,
            levels: &self.levels,
            title: self.title.in_language(language),
            about: self.about.in_language(language),
        }
    }

    /// The roster of a match of so many players at `level`; if they may not play it, what their room is told.
    pub(super) fn with(&self, level: MissionLevel, ready: u32) -> Result<&Roster, RoomCode> {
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
            let players = u8::try_from(ready).ok();
            let roster = players.and_then(|players| self.rosters.get(&(level, players)));
            roster.ok_or(RoomCode::NotMade)
        }
    }
}

impl Roster {
    fn of(mission: &ForMatch, level: MissionLevel, rushers: RusherKits) -> Result<Roster, NoRoster> {
        let of_this = |why| NoRoster { mission: mission.head.name.clone(), why };
        let wardrobe = mission.wardrobe().map_err(|why| of_this(Why::NoBody(Box::new(why))))?;
        let bodies = wardrobe.bodies().iter().map(|body| Body::of(mission, body, rushers).map_err(of_this));
        Ok(Roster { level, bodies: bodies.collect::<Result<_, _>>()?, rushers })
    }

    /// The difficulty that its match is played at.
    pub(super) fn level(&self) -> MissionLevel {
        self.level
    }

    /// How many of its bodies are with the players, and how many are of all the other sides together.
    pub(super) fn beside_and_against(&self) -> [usize; 2] {
        let beside = self.bodies.iter().filter(|body| body.side == Side::PLAYERS).count();
        [beside, self.bodies.len() - beside]
    }

    /// Each of its bodies' profile in a match of this tier.
    pub(super) fn profiles(&self, tier: BotTier) -> Vec<MatchProfile> {
        let profile = |Body { name, side, outfits, called: _, face: _ }: &Body| outfit::profile(name, side.team(), outfits, tier, self.rushers);
        self.bodies.iter().map(profile).collect()
    }

    /// The face that each of them has in every match, in the order of [`Self::profiles`]; None: drawn for the match.
    pub(super) fn faces(&self) -> impl Iterator<Item = Option<Face>> {
        self.bodies.iter().map(|body| body.face)
    }

    /// What each of them is called in the other languages, in the order of [`Self::profiles`].
    pub(super) fn called(&self) -> impl Iterator<Item = &BTreeMap<Language, String>> {
        self.bodies.iter().map(|body| &body.called)
    }
}

impl Body {
    /// The face of a man with a name of his own, the same in every match. None: whoever has no name, whose face is
    /// drawn for each match.
    fn face_of(mission: &Mission, dressed: &Dressed) -> Result<Option<Face>, Why> {
        let Some(character) = &dressed.character else { return Ok(None) };
        let faces = Faces::shared();
        match dressed.face {
            Some(face) => faces.face(face.into()).map(Some).ok_or_else(|| Why::NoFace { character: character.clone(), face }),
            None => Ok(Some(faces.named_face(&format!("{}/{character}", mission.head.name)))),
        }
    }

    fn of(mission: &Mission, dressed: &Dressed, rushers: RusherKits) -> Result<Body, Why> {
        let outfits = dressed.looks.iter().map(|look| {
            let worn = outfit(mission, &mission.shared.looks[look], rushers);
            worn.map_err(|(kind, name)| Why::NotInGame { look: look.clone(), kind, name: name.to_owned() })
        });
        let shown = &mission.shared.shown_names[&dressed.shown_name].shown;
        // Nothing is counted yet when it gets its name, and no name has a number.
        let called = mission.translations.iter().filter_map(|(&language, lines)| {
            let name = lines.get(shown.written())?.forms(|_| String::new()).concat();
            Some((language, name))
        });
        Ok(Body {
            name: shown.forms(|_| String::new()).concat(),
            called: called.collect(),
            side: Side::new(dressed.side).expect("a mission has no more sides than its rule"),
            outfits: outfits.collect::<Result<_, _>>()?,
            face: Body::face_of(mission, dressed)?,
        })
    }
}

/// The outfit of a look, or what it names that the game cannot give its men.
fn outfit<'a>(mission: &'a Mission, look: &'a Look, rushers: RusherKits) -> Result<Outfit, (Clothing, &'a str)> {
    let faction = match &mission.shared.factions[&look.faction].dress {
        Some(word) => {
            let faction = Dictionary::shared().faction_named(word);
            Some(faction.ok_or((Clothing::Dress, word.as_str()))?)
        }
        None => None,
    };
    let own = look.wears.iter().map(|name| {
        let piece = OwnPiece::named(name);
        piece.ok_or((Clothing::Piece, name.as_str()))
    });
    let gun = look.gun.as_deref().map(|name| OwnGun::named(name).ok_or((Clothing::Gun, name)));
    let outfit = Outfit {
        role: match look.role {
            Role::Rusher => BotRole::Rusher,
            Role::Support => BotRole::Support,
            Role::Camper => BotRole::Camper,
            Role::Flanker => BotRole::Flanker,
        },
        tier: match look.gear {
            Gear::OfPlayers { tiers_up } => GearTier::Above(tiers_up),
            Gear::OfLevel(level) => {
                let level = u8::try_from(level).expect("a level of gear, 0 to 15");
                GearTier::Always(BotTier::of_gear(level))
            }
        },
        gun: gun.transpose()?,
        clothes: Clothes {
            faction,
            vest: look.armour.map(|armour| match armour {
                Armour::Light => Vest::Light,
                Armour::Medium => Vest::Medium,
                Armour::Heavy => Vest::Heavy,
            }),
            mask: look.mask,
            own: own.collect::<Result<_, _>>()?,
            bare: look.without.iter().map(|&part| bare(part)).collect(),
        },
        grenades: look.grenades,
        smoke: look.smoke,
        // So near 1 that it cuts nothing: nothing.
        tough: look.tough.and_then(|tough| tough_line(tough.times())),
        artefact: look.artefact.map(|carried| match carried.kind {
            Artefact::Onyx => Kind::Onyx,
            Artefact::Spring => Kind::Spring,
            Artefact::Larkspur => Kind::Larkspur,
        }),
    };
    if !outfit.has_room_to_be_tough(rushers) {
        return Err((Clothing::Tough, ""));
    }
    if let Some(gun) = outfit.guns_without_a_hold(rushers).next() {
        return Err((Clothing::Hold, gun));
    }
    match &look.gun {
        Some(name)
            if !Dictionary::shared()
                .item_named(name)
                .is_some_and(|item| survarium::v026g::prices::DOG_ONLY_ITEMS.contains(&item.dict_id))
                && !outfit.can_load_its_gun(rushers) =>
        {
            Err((Clothing::Rounds, name))
        }
        _ => Ok(outfit),
    }
}

fn bare(part: BarePart) -> clothes::BarePart {
    match part {
        BarePart::Helmet => clothes::BarePart::Helmet,
        BarePart::Back => clothes::BarePart::Back,
        BarePart::Gloves => clothes::BarePart::Gloves,
    }
}

/// The matches of a mission cannot be made with its people.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoRoster {
    mission: Name,
    why: Why,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Why {
    /// A look asks for what the game cannot give its men.
    NotInGame { look: Name, kind: Clothing, name: String },
    NoBody(Box<NoBody>),
    /// A character asks for a face that the game's list does not have.
    NoFace { character: Name, face: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clothing {
    Dress,
    Piece,
    Gun,
    /// For a calm man's hands on this gun: his own, or that of his role in a match of some tier.
    Hold,
    /// Of this gun: the look's kit has others.
    Rounds,
    /// The set that the look wears whole leaves no place for its toughness.
    Tough,
}

impl std::error::Error for NoRoster {}

impl fmt::Display for NoRoster {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mission = &self.mission;
        let (look, kind, name) = match &self.why {
            Why::NotInGame { look, kind, name } => (look, kind, name),
            Why::NoBody(why) => return write!(f, "the mission '{mission}': {why}"),
            Why::NoFace { character, face } => {
                return write!(f, "the mission '{mission}': its character '{character}' asks for face={face}, which the game does not have");
            }
        };
        let unknown = "which the game does not have";
        let (kind, why) = match kind {
            Clothing::Tough => {
                return write!(
                    f,
                    "the mission '{mission}': its look '{look}' wears a whole armour set whose bonus leaves no place for \
                     tough=: name a piece of another set with wears="
                );
            }
            Clothing::Dress => ("the dress", unknown),
            Clothing::Piece => ("the piece of clothing", unknown),
            Clothing::Gun => ("the gun", unknown),
            Clothing::Hold => (
                "the gun",
                "on which a calm man's hands have no place (crates/calm-hold): name another one with `gun=`, or a level \
                 without it with `gear=`",
            ),
            Clothing::Rounds => (
                "the gun",
                "which the rounds of its role's kit do not fit at every level that its men can have: name a level that they \
                 fit with `gear=`, or another gun",
            ),
        };
        write!(f, "the mission '{mission}': its look '{look}' asks for {kind} '{name}', {why}")
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::collections::BTreeSet;

    use mission::Text;
    use mission::cast::{Character, Group, People, Person as Role};
    use mission::shared::{Faction, ShownName};

    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    /// For one to three players: a friend of theirs, a camp of two guards and their lookout, and a guard
    /// of each of two more sides, in place of the kept mission's people. It has no story: that one is of the others, and the
    /// lobby asks nothing of it.
    pub(crate) fn a_mission() -> Mission {
        let mut mission = mission::kept_mission();
        mission.head.humans = Humans { least: 1, most: 3 };
        mission.head.stages.clear();
        mission.stages.clear();
        mission.talks.clear();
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
            gun: None,
            armour: None,
            mask,
            wears: Vec::new(),
            without: Default::default(),
            grenades: None,
            smoke: None,
            tough: None,
            artefact: None,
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
                face: None,
            })
        };
        let group = |side: &str, people| Group {
            side: name(side),
            people,
            mix: Vec::new(),
            life: None,
            missing: None,
            helps: Vec::new(),
            returns: Vec::new(),
            night_vision: false,
            stays_home: None,
        };
        let guards = |count| People::Unnamed {
            count,
            per_player: None,
            person: person("guard"),
        };
        mission.cast.sides = ["locals", "millers", "herders", "weavers"].map(name).into();
        mission.cast.groups = [
            (
                name("camp"),
                group("millers", vec![guards(2), character("lookout")]),
            ),
            (name("herd"), group("herders", vec![guards(1)])),
            (name("looms"), group("weavers", vec![guards(1)])),
            (name("scout"), group("locals", vec![character("wren")])),
        ]
        .into();
        mission
    }

    /// Why no server starts with this mission.
    fn refused(change: impl FnOnce(&mut Mission)) -> String {
        let mut mission = a_mission();
        change(&mut mission);
        Offered::of(&mission, RusherKits::owners())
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

    fn give(mission: &mut Mission, gun: &str) {
        mission.shared.looks.get_mut(&name("guard")).unwrap().gun = Some(gun.to_owned());
    }

    /// The guards' rifle has other rounds at some of the players' levels.
    #[test]
    fn a_gun_that_the_game_does_not_have_or_that_the_kit_cannot_load_is_refused() {
        let with = |gun: &str| refused(|mission| give(mission, gun));
        assert_eq!(with("bm_back_1"), "the mission 'first': its look 'guard' asks for the gun 'bm_back_1', which the game does not have");
        assert_eq!(
            with("ak_74n"),
            "the mission 'first': its look 'guard' asks for the gun 'ak_74n', which the rounds of its role's kit do not fit at \
             every level that its men can have: name a level that they fit with `gear=`, or another gun"
        );
        // Every pistol has a hold, the short rifle has none.
        assert!(with("sr3m").starts_with("the mission 'first': its look 'guard' asks for the gun 'sr3m', on which a calm man's hands have no place"));
    }

    /// The bots' rushers of this level have a submachine gun by the lobby's setting, and had a shotgun before.
    #[test]
    fn a_rushers_gun_is_looked_up_for_the_kit_that_the_lobby_gives_rushers() {
        let with = |gun: &str, rushers| {
            let mut mission = a_mission();
            give(&mut mission, gun);
            let guard = mission.shared.looks.get_mut(&name("guard")).unwrap();
            (guard.role, guard.gear) = (super::Role::Rusher, Gear::OfLevel(9));
            Offered::of(&mission, rushers).is_ok()
        };
        for (rushers, fits) in [(RusherKits::owners(), [true, false]), (RusherKits::default(), [false, true])] {
            assert_eq!(["ump45", "spas_12"].map(|gun| with(gun, rushers)), fits);
        }
    }

    /// A man with a name has one face in every match and after a restart, which the mission may choose; whoever has
    /// no name gets his from the match.
    #[test]
    fn a_man_with_a_name_has_one_face_and_the_mission_may_choose_it() {
        let faces = |mission: &Mission| roster(mission).faces().collect::<Vec<_>>();
        let mut mission = a_mission();
        let given = faces(&mission);
        // two guards of the camp, one of each of two more sides, and the lookout and wren, who have names
        assert_eq!(given.iter().filter(|face| face.is_some()).count(), 2, "{given:?}");
        assert_eq!(faces(&mission), given);
        let wren = mission.cast.groups.get_mut(&name("scout")).expect("scout");
        let People::Character(wren) = &mut wren.people[0] else { panic!("{wren:?}") };
        wren.face = Some(2);
        let chosen = Faces::shared().face(2);
        assert!(faces(&mission).contains(&chosen), "{chosen:?}");
        let many = refused(|mission| {
            let scout = mission.cast.groups.get_mut(&name("scout")).expect("scout");
            let People::Character(wren) = &mut scout.people[0] else { panic!("{scout:?}") };
            wren.face = Some(89);
        });
        assert_eq!(many, "the mission 'first': its character 'wren' asks for face=89, which the game does not have");
    }

    /// Who the mission's match of one player is made with: a body for each of its people.
    fn roster(mission: &Mission) -> Roster {
        let of_match = mission.clone().for_match(&name("normal"), 1).expect("a level that it offers");
        Roster::of(&of_match, MissionLevel(0), RusherKits::owners()).expect("the game has its clothes")
    }

    /// The camp has more guards than a match has bodies left for, once the lookouts of a wave come too.
    #[test]
    fn a_body_that_two_men_have_one_after_the_other_has_the_kit_of_each() {
        let mut mission = a_mission();
        let camp = mission.cast.groups.get_mut(&name("camp")).expect("a camp");
        let [People::Unnamed { person: guard, .. }, _] = &camp.people[..] else { panic!("{:?}", camp.people) };
        let come_later = Role { look: name("lookout"), ..guard.clone() };
        camp.people = vec![People::Unnamed { count: 16, per_player: None, person: guard.clone() }];
        camp.people.push(People::Wave { wave: 0, count: 2, person: come_later });
        let roster = roster(&mission);
        assert_eq!(roster.beside_and_against(), [1, 18]);
        let kits: Vec<usize> = roster.profiles(BotTier::Low).iter().map(|profile| profile.kits.len()).collect();
        assert_eq!(kits.iter().filter(|&&kits| kits == 2).count(), 2, "{kits:?}");
        assert_eq!(kits.iter().sum::<usize>(), 19 + 2);
        let soldiers = |mission: &mut Mission| mission.shared.shown_names.insert(name("soldier"), mission.shared.shown_names[&name("lookout")].clone());
        soldiers(&mut mission);
        let camp = mission.cast.groups.get_mut(&name("camp")).expect("a camp");
        let Some(People::Wave { person, .. }) = camp.people.last_mut() else { panic!("the wave is the last") };
        person.shown_name = name("soldier");
        // A body is lent to a man of another name, but never to one of the players' own side.
        let lent = self::roster(&mission).profiles(BotTier::Low).iter().map(|profile| profile.kits.len()).sum::<usize>();
        assert_eq!(lent, 19 + 2);
        let camp = mission.cast.groups.get_mut(&name("camp")).expect("a camp");
        let wave = camp.people.pop().expect("the wave");
        mission.cast.groups.get_mut(&name("scout")).expect("a scout").people.push(wave);
        let why = Offered::of(&mission, RusherKits::owners()).expect_err("no body for one of the players' side").to_string();
        assert!(why.starts_with("the mission 'first': a man of 'scout' in the wave 0 never gets a body"), "{why}");
    }

    /// The looks of the mission's people that at some tier wear a piece which another look names as its own.
    fn wear_the_piece_of_another(mission: &Mission) -> BTreeSet<Name> {
        let roster = roster(mission);
        let looks = &mission.shared.looks;
        let mut found = BTreeSet::new();
        for tier in BotTier::ALL {
            let profiles = roster.profiles(tier);
            for (man, profile) in mission.cast.men().iter().zip(profiles) {
                let own = &man.person.look;
                let items = profile.items.iter();
                let worn = items.filter_map(|item| Dictionary::shared().item(item.dict_id));
                let worn: Vec<&String> = worn.map(|item| &item.name).collect();
                let mut others = looks.iter().filter(|(look, _)| *look != own);
                if others.any(|(_, look)| look.wears.iter().any(|piece| worn.contains(&piece))) {
                    found.insert(own.clone());
                }
            }
        }
        found
    }

    #[test]
    fn a_look_of_one_level_without_a_helmet_and_a_pack_is_dressed_so_for_every_squad() {
        let mut mission = a_mission();
        let lookout = mission.shared.looks.get_mut(&name("lookout")).unwrap();
        lookout.gear = Gear::OfLevel(6);
        lookout.without = [BarePart::Helmet, BarePart::Back].into();
        let roster = roster(&mission);
        let lookout_at = |tier| {
            let profiles = roster.profiles(tier);
            let men = mission.cast.men();
            let mut pairs = men.iter().zip(profiles);
            let found = pairs.find(|(man, _)| man.person.look == name("lookout"));
            found.expect("the lookout").1
        };
        let low = lookout_at(BotTier::Low);
        for tier in BotTier::ALL {
            assert_eq!(lookout_at(tier), low, "{tier}");
        }
        assert_eq!([0, 3].map(|slot| low.kits[0].slots[slot]), [None, None]);
    }

    #[test]
    fn a_piece_that_a_look_names_is_worn_by_nobody_else_at_any_tier() {
        let mut mission = a_mission();
        let mut lookout_wears = |piece: &str| {
            let lookout = mission.shared.looks.get_mut(&name("lookout")).unwrap();
            lookout.wears = vec![piece.to_owned()];
            wear_the_piece_of_another(&mission)
        };
        assert_eq!(lookout_wears("ren_helmet_6"), [].into());
        // The pack of their dress marks nobody: the guard has it too.
        assert_eq!(lookout_wears("bm_back_1"), [name("guard")].into());
    }
}
