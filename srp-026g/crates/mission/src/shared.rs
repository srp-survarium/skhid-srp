//! What every mission can use: people, levels, pastimes, motions and short lines.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::names::{Asks, NameKind, all};
use crate::words::{
    Armour, Artefact, ArtefactWhen, BarePart, Bark, Bracket, Caption, Gun, Noise, OpensFire, PropKind, Role, SkillFrom,
};
use crate::{Metres, Motions, Name, Seconds, Span, Text};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shared {
    pub factions: BTreeMap<Name, Faction>,
    pub shown_names: BTreeMap<Name, ShownName>,
    pub looks: BTreeMap<Name, Look>,
    pub profiles: BTreeMap<Name, Profile>,
    pub difficulties: BTreeMap<Name, Difficulty>,
    pub pastimes: BTreeMap<Name, Pastime>,
    pub props: BTreeMap<Name, Prop>,
    pub motions: Motions,
    /// One at the most for an event and the same men.
    pub barks: Vec<BarkRule>,
    /// The lights that a mission's sky can have.
    pub lights: BTreeMap<Name, Light>,
}

/// A light as its file writes it: each value by its line and name ("moon-height"), in ten-thousandths.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Light(pub BTreeMap<String, i64>);

impl Light {
    pub const PER_ONE: i64 = 10_000;

    /// The values in the units the file writes them.
    pub fn values(&self) -> impl Iterator<Item = (&str, f64)> {
        self.0.iter().map(|(name, value)| (name.as_str(), *value as f64 / Self::PER_ONE as f64))
    }
}

/// Names of the game's own data.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Faction {
    /// Beside a speaker's name.
    pub emblem: Option<String>,
    /// Whose clothes its people wear.
    pub dress: Option<String>,
    /// Whose recorded lines they speak; None: their lines are text.
    pub voice: Option<String>,
}

/// A name over a head and in the kill list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShownName {
    pub shown: Text,
    pub faction: Name,
}

/// The outfit that bots of this role have, in the faction's clothes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    pub faction: Name,
    pub role: Role,
    pub gear: Gear,
    /// The gun in his hands, by the game's own name: it takes the rounds of the outfit's. None, here and below: as the outfit has it.
    pub gun: Option<String>,
    pub armour: Option<Armour>,
    pub mask: Option<bool>,
    /// Pieces of clothing, by the game's own names, each in place of the outfit's.
    pub wears: Vec<String>,
    /// These parts of the body are bare.
    pub without: BTreeSet<BarePart>,
    /// Whether he has hand grenades.
    pub grenades: Option<bool>,
    /// Whether he has a smoke grenade.
    pub smoke: Option<bool>,
    /// How many times the hits of a plain man he takes. None: one.
    pub tough: Option<Tough>,
    pub artefact: Option<WornArtefact>,
}

/// How tough a man is, in hundredths: 250 takes two and a half times the hits of a plain man.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tough(pub u16);

impl Tough {
    pub fn times(self) -> f32 {
        f32::from(self.0) / 100.0
    }
}

/// The artifact that a man carries, and what makes him fire it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WornArtefact {
    pub kind: Artefact,
    pub when: ArtefactWhen,
}

/// For which squad an outfit is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gear {
    /// The players' own, and then so many tiers up.
    OfPlayers { tiers_up: i64 },
    /// One of this level, whatever the players' own is.
    OfLevel(i64),
}

/// A kind of person. What is None is as it is for every man.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub skill: Option<Skill>,
    /// How far he sees straight ahead while he is not fighting.
    pub sight: Option<Metres>,
    /// A factor on every time he needs to be sure of somebody.
    pub notice: Option<f64>,
    /// His group is on guard from the beginning.
    pub starts_wary: bool,
    pub fight: Fight,
    pub follow: Follow,
    pub calm: Calm,
    pub heeds: Heeds,
}

/// What a friend of the players notices while he stands. Nothing of it where a profile says none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Heeds {
    /// He glances at a player who comes this close or tells him something.
    pub near: Option<Metres>,
    /// His head turns to a shot or a blast.
    pub noises: bool,
    /// He gets down where he is when a bullet strikes by him, although he can answer.
    pub ducks: bool,
    /// While he stands and waits for players who are behind, he looks back at the last of them now and then.
    pub last: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
    pub bracket: Bracket,
    pub from: Option<SkillFrom>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Fight {
    /// How far he leaves his post.
    pub leave_post: Option<Metres>,
    pub run_to_alarm: bool,
    pub fire: Option<OpensFire>,
    /// He stays behind those he goes with.
    pub keep_behind: bool,
    /// Enemies pick him last, while he carries nothing and no order names him.
    pub chosen_last: bool,
    /// He marks enemies for his mates.
    pub spots: bool,
    /// Enemies who are not alarmed neither see nor hear him.
    pub unnoticed: bool,
    /// At a foe behind cover he throws before he fires.
    pub grenade_first: bool,
}

/// How far a man keeps from those he goes with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Follow {
    pub near: Option<Metres>,
    pub far: Option<Metres>,
    /// A guide waits when they are further back.
    pub wait_beyond: Option<Metres>,
    /// A guide is never further before the nearest of them.
    pub ahead: Option<Metres>,
}

impl Follow {
    /// What `near` and `far` are where a profile leaves them out.
    pub const NEAR: Metres = Metres(4.0);
    pub const FAR: Metres = Metres(9.0);
}

/// How a man walks while nothing is wrong.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Calm {
    /// Seconds at a stop that names no time.
    pub stop: Option<Span>,
    /// Seconds to turn over.
    pub turn: Option<f64>,
}

/// One level.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Difficulty {
    pub skill: Bracket,
    /// A factor on every time an enemy needs to be sure.
    pub notice: f64,
    /// From the first thing an enemy has to tell to his first shot or shout: a player can still stop him.
    pub startle: Seconds,
    /// How long an enemy searches after he last knew of a foe.
    pub search: Seconds,
    /// A factor on every count of enemies.
    pub count: f64,
    /// Until a dead player comes back at the checkpoint.
    pub respawn: Seconds,
}

/// Something that calm men do together, until the first sign of trouble.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pastime {
    pub men: Span,
    /// In seconds.
    pub lasts: Span,
    pub each: Option<Bearing>,
    pub talk: Option<Chat>,
    pub acts: Vec<SmallAct>,
    pub noises: Vec<SmallNoise>,
    /// Which kind of short line they say.
    pub line: Option<Bark>,
}

/// How a man holds himself, where his gun is and what he has in his hand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bearing {
    pub pose: Name,
    pub gun: Option<Gun>,
    pub holding: Option<Name>,
}

/// One man after another says a line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chat {
    /// In seconds.
    pub every: Span,
    pub gesture: Option<Name>,
}

/// Now and then one of them does this.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmallAct {
    pub act: Name,
    /// In seconds.
    pub every: Span,
}

/// Now and then one of them is heard so.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmallNoise {
    pub noise: Noise,
    /// In seconds.
    pub every: Span,
}

/// What is said, and what the players read, as something happens to a man.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BarkRule {
    pub event: Bark,
    pub by: SaidBy,
    pub said: Said,
    pub caption: Caption,
    /// How long until the same man may say it again, or anybody of the same group where one says it for all.
    pub cooldown: Seconds,
    /// One of his group says it, not each of them.
    pub one_of_group: bool,
}

/// Whose short line it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SaidBy {
    Faction(Name),
    /// Anybody of the players' side.
    Friend,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Said {
    /// This kind of take, in the voice of his faction.
    Take(String),
    /// One of these.
    Texts(Vec<Text>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prop {
    pub kind: PropKind,
    /// By the game's own name.
    pub model: String,
    /// What is left lying where the man is, once the pose ends in which he held it.
    pub lies: Option<String>,
}

impl Asks for Shared {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Shared {
            factions: _,
            shown_names,
            looks,
            profiles: _,
            difficulties: _,
            pastimes,
            props: _,
            motions,
            barks,
            lights: _,
        } = self;
        shown_names.asks(each);
        looks.asks(each);
        pastimes.asks(each);
        motions.asks(each);
        barks.asks(each);
    }
}

impl Asks for BarkRule {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let BarkRule {
            event: _,
            by,
            said,
            caption: _,
            cooldown: _,
            one_of_group: _,
        } = self;
        match by {
            SaidBy::Faction(name) => each(NameKind::Faction, name),
            SaidBy::Friend => {}
        }
        match said {
            Said::Texts(texts) => texts.asks(each),
            Said::Take(_) => {}
        }
    }
}

impl Asks for ShownName {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let ShownName { shown, faction } = self;
        shown.asks(each);
        each(NameKind::Faction, faction);
    }
}

impl Asks for Look {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Look {
            faction,
            role: _,
            gear: _,
            gun: _,
            armour: _,
            mask: _,
            wears: _,
            without: _,
            grenades: _,
            smoke: _,
            tough: _,
            artefact: _,
        } = self;
        each(NameKind::Faction, faction);
    }
}

impl Asks for Pastime {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Pastime {
            men: _,
            lasts: _,
            each: bearing,
            talk,
            acts,
            noises: _,
            line: _,
        } = self;
        bearing.asks(each);
        talk.asks(each);
        acts.asks(each);
    }
}

impl Asks for Bearing {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Bearing {
            pose,
            gun: _,
            holding,
        } = self;
        each(NameKind::Pose, pose);
        all(NameKind::Prop, holding, each);
    }
}

impl Asks for Chat {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let Chat { every: _, gesture } = self;
        all(NameKind::Gesture, gesture, each);
    }
}

impl Asks for SmallAct {
    fn asks(&mut self, each: &mut dyn FnMut(NameKind, &mut Name)) {
        let SmallAct { act, every: _ } = self;
        each(NameKind::Act, act);
    }
}
