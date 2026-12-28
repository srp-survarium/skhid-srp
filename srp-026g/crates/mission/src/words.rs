//! The words of the mission language that a mission's values are made of: an enum for each list whose words
//! something holds. It comes with the first type that does.
//!
//! The lists themselves are the reader's; its tests hold the two against each other.

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

/// A word of one list.
pub trait Word: Copy + PartialEq + 'static {
    /// What the language calls the list.
    const LIST: &'static str;
    /// Every word of it, as the language writes it.
    const ALL: &'static [(&'static str, Self)];

    fn of(written: &str) -> Option<Self> {
        let mut all = Self::ALL.iter();
        all.find(|(word, _)| *word == written)
            .map(|(_, word)| *word)
    }

    /// As the language writes it.
    fn written(self) -> &'static str {
        let own = Self::ALL.iter().find(|(_, word)| *word == self);
        let (written, _) = own.unwrap_or_else(|| panic!("'{}' lacks a word", Self::LIST));
        written
    }
}

macro_rules! words {
    ($($(#[$doc:meta])* $name:ident in $list:literal { $($variant:ident = $word:literal),* $(,)? })*) => {
        $(
            $(#[$doc])*
            #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub enum $name { $($variant),* }

            impl Word for $name {
                const LIST: &'static str = $list;
                const ALL: &'static [(&'static str, $name)] = &[$(($word, $name::$variant)),*];
            }

            impl Serialize for $name {
                fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
                    to.serialize_str(self.written())
                }
            }

            impl<'a> Deserialize<'a> for $name {
                fn deserialize<D: Deserializer<'a>>(from: D) -> Result<$name, D::Error> {
                    let written = String::deserialize(from)?;
                    let none = || de::Error::custom(format!("'{written}' is none of {}", $list));
                    $name::of(&written).ok_or_else(none)
                }
            }
        )*

        /// Every list with its words, for who holds them against the language.
        pub const LISTS: &[(&str, &[&str])] = &[$(($list, &[$($word),*])),*];
    };
}

words! {
    /// What a man at ease is heard doing.
    Noise in "noise" {
        Cough = "cough", Pot = "pot", Bolt = "bolt", Paper = "paper", Cloth = "cloth", Bag = "bag",
    }

    /// What a man fights as.
    Role in "role" {
        Rusher = "rusher", Support = "support", Camper = "camper", Flanker = "flanker",
    }

    /// How much armour a look has.
    Armour in "armour" {
        Light = "light", Medium = "medium", Heavy = "heavy",
    }

    /// An artifact that a man of a mission can carry and fire.
    Artefact in "artefact" {
        Onyx = "onyx", Spring = "spring", Larkspur = "larkspur",
    }

    /// What makes a man with an artifact fire it, once he has been hit in a fight.
    ArtefactWhen in "artefact-when" {
        Hit = "hit", Hurt = "hurt",
    }

    /// How well a man fights, roughly.
    Bracket in "bracket" {
        Low = "low", Mid = "mid", High = "high",
    }

    /// Who sets the skill inside its bracket.
    SkillFrom in "skill-from" {
        Dial = "dial", Profile = "profile",
    }

    /// How sure a group is of somebody, its most aware man counted. The lowest first.
    Alert in "alert" {
        Calm = "calm", Wary = "wary", Suspicious = "suspicious", Looking = "looking",
        Searching = "searching", Fighting = "fighting",
    }

    /// What a group has been told. The lowest first.
    Alarm in "alarm" {
        Calm = "calm", Wary = "wary", Fighting = "fighting",
    }

    /// What a man who goes with the players does once enemies are alarmed. Left out: he fights at their side.
    Enemies in "enemies" {
        Avoid = "avoid",
    }

    /// When a man opens fire.
    OpensFire in "fire" {
        Free = "free", WithHumans = "with-humans",
    }

    /// Where a man has his gun.
    Gun in "gun" {
        Down = "down", Ready = "ready", Up = "up", Hidden = "hidden",
    }

    /// The stance under a pose.
    Base in "base" {
        Stand = "stand", Crouch = "crouch",
    }

    /// Where a pose is held.
    Rest in "rest" {
        Ground = "ground", Seat = "seat", Table = "table", Counter = "counter",
    }

    /// The model that the games draw a door's leaf with; a leaf is hinged left or right as seen from the side that it
    /// opens away from.
    LeafModel in "leaf-model" {
        Pale = "pale", OldLeft = "old-left", OldRight = "old-right",
    }

    /// How a leaf turns against the man who takes it: away from him, or towards him.
    Way in "way" {
        Push = "push", PullLeft = "pull-left", PullRight = "pull-right",
    }

    /// What a gesture moves.
    BodyPart in "body-part" {
        Arms = "arms", Whole = "whole",
    }

    /// A part of the body on which a man wears nothing.
    BarePart in "bare-part" {
        Helmet = "helmet", Back = "back", Gloves = "gloves",
    }

    /// A kind of short line.
    Bark in "bark" {
        Chat = "chat", Suspicious = "suspicious", SawYou = "saw-you", LostSight = "lost-sight",
        CalmAgain = "calm-again", Reloading = "reloading", Grenade = "grenade", ManDown = "man-down",
        Shout = "shout", WaitUp = "wait-up", Hazard = "hazard", RollCall = "roll-call",
        RollAnswer = "roll-answer", Missing = "missing", FoundBody = "found-body", Relief = "relief",
        Stranger = "stranger", GuideWait = "guide-wait", GuideNow = "guide-now", GuideEarly = "guide-early",
        GuideNoGap = "guide-no-gap", WayClear = "way-clear", MenAhead = "men-ahead",
        StaysDown = "stays-down", WaitsHere = "waits-here", ComesAlong = "comes-along",
        TakesCover = "takes-cover", PinnedDown = "pinned-down",
        StillHere = "still-here", Bell = "bell", DigsIn = "digs-in", FallsBack = "falls-back",
        Pushes = "pushes", CallsHelp = "calls-help", FiresArtefact = "fires-artefact",
    }

    /// Which of the lines that say what an enemy does the players read.
    Caption in "caption-kind" {
        Alarm = "alarm", Grenade = "grenade", Noticed = "noticed", Searching = "searching",
        Calmed = "calmed", Holding = "holding", FallingBack = "falling-back", Attacking = "attacking",
        CallingHelp = "calling-help", Nothing = "none",
    }

    /// What a man does at his post.
    PostKind in "post-kind" {
        Guard = "guard", Lookout = "lookout", Sit = "sit", Stand = "stand", Squat = "squat", Walk = "walk",
        Inside = "inside", Work = "work",
    }

    /// How two sides stand to each other.
    Relation in "relation" {
        Hostile = "hostile", Neutral = "neutral", Allied = "allied",
    }

    /// How a patrol walks.
    Formation in "formation" {
        Single = "single", PairSide = "pair-side", PairLead = "pair-lead",
    }

    /// What can be done with a thing at a place.
    ThingKind in "thing-kind" {
        Carried = "carried", Document = "document", Key = "key", Stash = "stash", Levers = "levers",
    }

    /// How a thing is shown to the players.
    /// What a hidden thing becomes when a step reveals it.
    RevealHow in "reveal-how" {
        Area = "area", Exact = "exact",
    }

    ShownHow in "shown-how" {
        Exact = "exact", Area = "area", Hidden = "hidden",
    }

    /// What a model is for.
    PropKind in "prop-kind" {
        Carried = "carried", Hand = "hand", Find = "find", Target = "target",
    }

    /// What a man can wear on his back besides his gear.
    WornThing in "worn-thing" {
        GogglesBag = "goggles-bag",
    }

    /// What a step can switch.
    EffectKind in "effect-kind" {
        Lamp = "lamp", Fire = "fire", Smoke = "smoke", Goggles = "goggles", GogglesBag = "goggles-bag", GogglesFirst = "goggles-first",
        GogglesBagOpen = "goggles-bag-open",
    }

    /// Whether something is started or ended.
    OnOff in "on-off" {
        On = "on", Off = "off",
    }

    /// What happens to a task.
    TaskVerb in "objective-verb" {
        Show = "show", Done = "done", Failed = "failed",
    }

    /// What a fight does to a talk or a scene.
    OnFight in "on-fight" {
        Pause = "pause", Stop = "stop", Ignore = "ignore",
    }

    /// How a man goes where a step sends him.
    GoPace in "pace" {
        Calm = "calm", Run = "run",
    }

    /// Who reads the lines of a scene: the players near their speaker, or every player.
    Audience in "audience" {
        Near = "near", All = "all",
    }

    /// How a man who knows the way walks it with the players; none of these: plainly, at their pace.
    How in "how" {
        Cover = "cover", Quiet = "quiet",
    }

    /// What becomes of a player, as the story hears of it. `down`: he is hit dead, falls and can be helped. `helped`: a
    /// mate has got him up again. `died`: he is dead for good: his time was over, he gave up, he fell where nobody could
    /// help him, or he left while he was down.
    HumanEvent in "human-event" {
        Died = "died", Down = "down", Helped = "helped",
    }

    /// Where a shot's camera keeps by the man it goes with.
    CamSide in "cam-side" {
        Behind = "behind", Before = "before", Beside = "beside",
    }

    /// Where a camera's way is soft.
    ShotEase in "shot-ease" {
        Both = "both", In = "in", Out = "out", Running = "none",
    }

    /// Whether a camera breathes as one that a man holds. Said of none: near a man alone.
    Breathing in "breathing" {
        Still = "none", Held = "light",
    }

    /// How soft what is out of focus is.
    Softness in "softness" {
        Sharp = "none", Less = "less", More = "more",
    }

    /// The colour of a shot's lamp, by the source that it stands for.
    LampColour in "lamp-colour" {
        Fire = "fire", Lamp = "lamp", Moon = "moon", Cold = "cold", Goggles = "goggles",
    }

    /// How a shot says it is cut to, where it asks for more than a direct cut.
    Cut in "cut" {
        Black = "black", OwnEyes = "own-eyes",
    }

    /// What a scene does when nobody can play a part.
    IfNobody in "if-nobody" {
        Skip = "skip", Without = "without",
    }

    /// What the death of an actor does.
    OnDead in "on-dead" {
        Stop = "stop",
    }

    /// How a test must end.
    TestResult in "result" {
        Won = "won", Lost = "lost",
    }

    /// What must not happen in a test.
    Never in "never" {
        ShortageOfBodies = "shortage-of-bodies", Stuck = "stuck", CommandLost = "command-lost", OverBudget = "over-budget",
    }

    /// A player's word to a friend who goes with the squad.
    PlayerWord in "word" {
        Wait = "wait", Follow = "follow",
    }
}
