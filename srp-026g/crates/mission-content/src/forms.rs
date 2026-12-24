//! What the forms of the lists do: an enum for each group of forms that something is done with, a variant for
//! each form that is built. Whoever does something with a group matches its enum without a catch-all arm, so
//! a form that is new has to be answered everywhere.
//!
//! The words are those of the lists; a test holds the two against each other.

/// Where the lists have a group of forms.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    Words(&'static str),
    Block(&'static str),
    Events,
    Readings,
}

macro_rules! forms {
    ($($(#[$doc:meta])* $name:ident in $group:ident$(($list:literal))? { $($variant:ident = $word:literal),* $(,)? })*) => {
        $(
            $(#[$doc])*
            #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub enum $name { $($variant),* }

            impl $name {
                pub fn of(word: &str) -> Option<$name> {
                    match word {
                        $($word => Some($name::$variant),)*
                        _ => None,
                    }
                }
            }
        )*

        /// Every group with the words of its variants.
        #[cfg(test)]
        pub(crate) const GROUPS: &[(Group, &[&str])] = &[$((Group::$group$(($list))?, &[$($word),*])),*];
    };
}

forms! {
    /// Which forms a file may use: the built ones, or those that are only proposed, too.
    Format in Words("format") {
        One = "1", Proposed = "proposed",
    }

    /// What a rule waits for.
    EventKind in Events {
        Enter = "enter", Leave = "leave", Stay = "stay", Shot = "shot", Grenade = "grenade", Look = "look",
        Seen = "seen", NoProgress = "no-progress", Use = "use", Killed = "killed", Missing = "missing",
        BodyFound = "body-found", Arrived = "arrived", Taken = "taken", Dropped = "dropped",
        Delivered = "delivered", Found = "found", Tripped = "tripped", Disarmed = "disarmed",
        Opened = "opened", Sprung = "sprung", Done = "done", Timer = "timer", When = "when",
        Entered = "entered", Left = "left", Human = "human", Spent = "spent", Damaged = "damaged",
        Destroyed = "destroyed", Mended = "mended", Thrown = "thrown",
    }

    /// What a condition asks.
    ReadingKind in Readings {
        Alive = "alive", Killed = "killed", Humans = "humans", HumansStanding = "humans-standing",
        HumansDown = "humans-down", HumansIn = "humans-in", Alert = "alert", WasAlarmed = "was-alarmed",
        Health = "health", Near = "near", Carried = "carried", Waiting = "waiting", HeldBy = "held-by",
        Relation = "relation", Delivered = "delivered", Found = "found", Armed = "armed", Open = "open",
        Done = "done", Asked = "asked", Answer = "answer", Radio = "radio", Variant = "variant",
        RestartsUsed = "restarts-used", Difficulty = "difficulty", Left = "left", FoesIn = "foes-in",
        Failed = "failed", Lives = "lives", Thrown = "thrown",
    }

    /// What a rule, a sequence, a scene or a talk does.
    StepKind in Block("steps") {
        Goto = "goto", Set = "set", Add = "add", Timer = "timer", Cancel = "cancel",
        Checkpoint = "checkpoint", Win = "win", Fail = "fail", EndFight = "end-fight", Track = "track",
        Do = "do", If = "if", Else = "else", Objective = "objective", Hint = "hint", Marker = "marker",
        Unmark = "unmark", Reveal = "reveal", Sound = "sound", Blast = "blast", Switch = "switch",
        Bring = "bring", Wave = "wave", Dismiss = "dismiss", Kill = "kill", Spring = "spring",
        CutRadio = "cut-radio", Order = "order", Release = "release", Pastime = "pastime",
        PastimeFree = "pastime-free", Encounter = "encounter", Relation = "relation", Play = "play",
        Talk = "talk", Show = "show", Pose = "pose", Gesture = "gesture", Act = "act", Pair = "pair",
        Open = "open", Shut = "shut", Lock = "lock", Unlock = "unlock", Music = "music",
        MusicOff = "music-off", Face = "face", Wait = "wait", Until = "until", Go = "go", Say = "say",
        Ask = "ask", Together = "together", OnTimeout = "on-timeout", Pressure = "pressure",
    }

    /// What a group or a character does instead of its daily life.
    OrderKind in Block("order") {
        Stay = "stay", Hold = "hold", Attack = "attack", Hunt = "hunt", Follow = "follow", Walk = "walk",
        Ambush = "ambush", Carry = "carry", Man = "man", CallHelp = "call-help",
        LookForMissing = "look-for-missing", Wreck = "wreck",
    }

    /// What a test player does in a stage.
    HintKind in Block("hints") {
        Walk = "walk", Sneak = "sneak", Answer = "answer", Start = "start", Back = "back", Clear = "clear",
        Use = "use", Search = "search", KeepNear = "keep-near", Defend = "defend", Idle = "idle",
        Fall = "fall", Help = "help", Tell = "tell", Skip = "skip",
    }

    /// What a test does to the world at its start.
    TestActKind in Block("test-acts") {
        Kill = "kill", KillHumans = "kill-humans", Hurt = "hurt", Disconnect = "disconnect",
    }

    /// What a man fights as.
    Role in Words("role") {
        Rusher = "rusher", Support = "support", Camper = "camper", Flanker = "flanker",
    }

    /// How much armour a look has.
    Armour in Words("armour") {
        Light = "light", Medium = "medium", Heavy = "heavy",
    }

    /// How well a man fights, roughly.
    Bracket in Words("bracket") {
        Low = "low", Mid = "mid", High = "high",
    }

    /// Who sets the skill inside its bracket.
    SkillFrom in Words("skill-from") {
        Dial = "dial", Profile = "profile",
    }

    /// How sure a group is of somebody, its most aware man counted. The lowest first.
    Alert in Words("alert") {
        Calm = "calm", Wary = "wary", Suspicious = "suspicious", Looking = "looking",
        Searching = "searching", Fighting = "fighting",
    }

    /// What a group has been told. The lowest first.
    Alarm in Words("alarm") {
        Calm = "calm", Wary = "wary", Fighting = "fighting",
    }

    /// When a man opens fire.
    OpensFire in Words("fire") {
        Free = "free", WithHumans = "with-humans",
    }

    /// How a man who knows the way walks it with the players.
    WalksHow in Words("how") {
        Cover = "cover", Quiet = "quiet",
    }

    /// What a man who goes with the players does once enemies are alarmed.
    AtEnemies in Words("enemies") {
        Avoid = "avoid",
    }

    /// What a player tells a friend.
    PlayersWord in Words("word") {
        Wait = "wait", Follow = "follow",
    }

    /// Where a man has his gun.
    Gun in Words("gun") {
        Down = "down", Ready = "ready", Up = "up", Hidden = "hidden",
    }

    /// The stance under a pose.
    Base in Words("base") {
        Stand = "stand", Crouch = "crouch",
    }

    /// Where a pose is held.
    Rest in Words("rest") {
        Ground = "ground", Seat = "seat", Table = "table", Counter = "counter",
    }

    /// What a gesture moves.
    BodyPart in Words("body-part") {
        Arms = "arms", Whole = "whole",
    }

    /// A kind of short line.
    Bark in Words("bark") {
        Chat = "chat", Suspicious = "suspicious", SawYou = "saw-you", LostSight = "lost-sight",
        CalmAgain = "calm-again", Reloading = "reloading", Grenade = "grenade", ManDown = "man-down",
        Shout = "shout", WaitUp = "wait-up", Hazard = "hazard", RollCall = "roll-call",
        RollAnswer = "roll-answer", Missing = "missing", FoundBody = "found-body", Relief = "relief",
        Stranger = "stranger", GuideWait = "guide-wait", GuideNow = "guide-now", GuideEarly = "guide-early",
        GuideNoGap = "guide-no-gap", WayClear = "way-clear", MenAhead = "men-ahead",
        StaysDown = "stays-down", WaitsHere = "waits-here", ComesAlong = "comes-along",
        StillHere = "still-here",
    }

    /// The caption that says what an enemy does.
    CaptionKind in Words("caption-kind") {
        Alarm = "alarm", Grenade = "grenade", Noticed = "noticed", Searching = "searching",
        Calmed = "calmed", Reloading = "reloading", None = "none",
    }

    /// What an area looks like from above.
    Shape in Words("shape") {
        Circle = "circle", Polygon = "polygon",
    }

    /// What a man does at his post.
    PostKind in Words("post-kind") {
        Guard = "guard", Lookout = "lookout", Sit = "sit", Stand = "stand", Squat = "squat", Walk = "walk",
        Inside = "inside", Work = "work",
    }

    /// How two sides stand to each other.
    Relation in Words("relation") {
        Hostile = "hostile", Neutral = "neutral", Allied = "allied",
    }

    /// How a patrol walks.
    Formation in Words("formation") {
        Single = "single", PairSide = "pair-side", PairLead = "pair-lead",
    }

    /// What can be done with a thing at a place.
    ThingKind in Words("thing-kind") {
        Carried = "carried", Document = "document", Key = "key", Stash = "stash", Levers = "levers",
    }

    /// How a thing is carried.
    Hands in Words("hands") {
        Full = "full",
    }

    /// How a door stands.
    DoorState in Words("door-state") {
        Open = "open", Shut = "shut",
    }

    /// Where the camera keeps by the man it goes with.
    CameraSide in Words("cam-side") {
        Behind = "behind", Before = "before", Beside = "beside",
    }

    /// What a shot is reached through.
    Cut in Words("cut") {
        Black = "black",
    }

    /// How a thing is shown to the players.
    ShownHow in Words("shown-how") {
        Exact = "exact", Area = "area", Hidden = "hidden",
    }

    /// What a hidden thing becomes when it is revealed.
    RevealHow in Words("reveal-how") {
        Area = "area", Exact = "exact",
    }

    /// What a step can switch on and off.
    EffectKind in Words("effect-kind") {
        Lamp = "lamp", Fire = "fire", Smoke = "smoke",
    }

    /// What a model is for.
    PropKind in Words("prop-kind") {
        Carried = "carried", Hand = "hand", Find = "find",
    }

    /// What a scene does when nobody can play a part.
    IfNobody in Words("if-nobody") {
        Skip = "skip",
    }

    /// A switch.
    OnOff in Words("on-off") {
        On = "on", Off = "off",
    }

    /// What happens to a task.
    TaskVerb in Words("objective-verb") {
        Show = "show", Done = "done", Failed = "failed",
    }

    /// Who picks the moment of a wave.
    WaveTiming in Words("wave-timing") {
        Paced = "paced", Now = "now",
    }

    /// How a man walks to a place.
    Pace in Words("pace") {
        Calm = "calm", Run = "run",
    }

    /// Who reads a line.
    Audience in Words("audience") {
        Near = "near", All = "all",
    }

    /// What a fight does to a talk or a scene.
    OnFight in Words("on-fight") {
        Pause = "pause", Stop = "stop", Ignore = "ignore",
    }

    /// What the death of an actor does.
    OnDead in Words("on-dead") {
        Stop = "stop",
    }

    /// What happens to a player.
    HumanEvent in Words("human-event") {
        Died = "died", Down = "down", Helped = "helped",
    }

    /// How a test must end.
    TestResult in Words("result") {
        Won = "won", Lost = "lost",
    }

    /// What must not happen in a test.
    Never in Words("never") {
        ShortageOfBodies = "shortage-of-bodies", Stuck = "stuck", CommandLost = "command-lost",
        OverBudget = "over-budget",
    }

    /// What a translation is worth.
    TextState in Words("text-state") {
        New = "new", Machine = "machine", Reviewed = "reviewed", Changed = "changed",
    }

    /// What a win does to an optional task that is still open.
    AtWin in Words("at-win") {
        Done = "done",
    }

    /// What takes a target's lives.
    HurtBy in Words("hurt-by") {
        Work = "work",
    }

    /// What a clock does while its condition does not hold.
    Paused in Words("paused") {
        Stands = "stands", Back = "back", Zero = "zero",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{GROUPS, Group};
    use crate::lists::{State, lists};

    /// The words of a group in the lists, and whether each is built.
    fn listed(group: Group) -> Vec<(&'static str, State)> {
        match group {
            Group::Words(list) => lists()
                .words(list)
                .iter()
                .map(|word| (word.word, word.state))
                .collect(),
            Group::Block(block) => lists()
                .block(block)
                .iter()
                .map(|line| (line.word, line.state))
                .collect(),
            Group::Events => lists()
                .events()
                .map(|(name, event)| (name, event.state))
                .collect(),
            Group::Readings => lists()
                .readings()
                .map(|(name, reading)| (name, reading.state))
                .collect(),
        }
    }

    #[test]
    fn every_built_form_has_its_variant_and_every_variant_its_form() {
        for (group, variants) in GROUPS {
            let listed = listed(*group);
            let known: BTreeSet<&str> = listed.iter().map(|(word, _)| *word).collect();
            let built: BTreeSet<&str> = listed
                .iter()
                .filter(|(_, state)| *state == State::Built)
                .map(|(word, _)| *word)
                .collect();
            let variants: BTreeSet<&str> = variants.iter().copied().collect();
            assert_eq!(
                built.difference(&variants).collect::<Vec<_>>(),
                [&""; 0],
                "built, no variant: {group:?}"
            );
            assert_eq!(
                variants.difference(&known).collect::<Vec<_>>(),
                [&""; 0],
                "a variant, no form: {group:?}"
            );
        }
    }

    #[test]
    fn every_list_with_a_built_word_has_its_enum() {
        for (list, words) in lists().word_lists() {
            let built = words.iter().any(|word| word.state == State::Built);
            let has_enum = GROUPS.iter().any(|(group, _)| *group == Group::Words(list));
            assert_eq!(built, has_enum, "{list}");
        }
    }
}
