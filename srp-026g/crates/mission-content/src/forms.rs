//! What the forms of the lists do: an enum for each group of forms that something is done with, a variant for
//! each form that is built. Whoever does something with a group matches its enum without a catch-all arm, so
//! a form that is new has to be answered everywhere.
//!
//! The words that a mission's values are made of are in [`mission::words`]. A test holds both against the lists.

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
            pub(crate) enum $name { $($variant),* }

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
        Seen = "seen", Loses = "loses", Does = "does", NoProgress = "no-progress", Use = "use", Killed = "killed", Missing = "missing",
        BodyFound = "body-found", Arrived = "arrived", Taken = "taken", Dropped = "dropped",
        Delivered = "delivered", Found = "found", Tripped = "tripped", Disarmed = "disarmed",
        Opened = "opened", Sprung = "sprung", Done = "done", Timer = "timer", When = "when",
        Entered = "entered", Left = "left", Human = "human", Spent = "spent", Damaged = "damaged",
        Destroyed = "destroyed", Mended = "mended", Thrown = "thrown", Shout = "shout", Hurt = "hurt", Aimed = "aimed",
    }

    /// What a condition asks.
    ReadingKind in Readings {
        Alive = "alive", Counted = "counted", Killed = "killed", Humans = "humans", HumansStanding = "humans-standing",
        HumansDown = "humans-down", HumansIn = "humans-in", Alert = "alert", WasAlarmed = "was-alarmed",
        Health = "health", Near = "near", Carried = "carried", Waiting = "waiting", HeldBy = "held-by",
        Relation = "relation", Delivered = "delivered", Found = "found", Armed = "armed", Open = "open",
        Done = "done", Asked = "asked", Answer = "answer", Radio = "radio", Variant = "variant",
        RestartsUsed = "restarts-used", Difficulty = "difficulty", Left = "left", FoesIn = "foes-in",
        Failed = "failed", Lives = "lives", Thrown = "thrown", Stashes = "stashes", There = "there",
        Sees = "sees",
    }

    /// What a rule, a sequence, a scene or a talk does.
    StepKind in Block("steps") {
        Goto = "goto", Set = "set", Add = "add", Timer = "timer", Cancel = "cancel",
        Checkpoint = "checkpoint", Win = "win", Fail = "fail", EndFight = "end-fight", Track = "track",
        Do = "do", If = "if", Else = "else", Objective = "objective", Hint = "hint", Marker = "marker",
        Unmark = "unmark", Reveal = "reveal", Sound = "sound", SoundOff = "sound-off", Blast = "blast", Switch = "switch",
        Bring = "bring", Teleport = "teleport", Wave = "wave", Dismiss = "dismiss", Kill = "kill", Spring = "spring",
        CutRadio = "cut-radio", Order = "order", Release = "release", Pastime = "pastime",
        PastimeFree = "pastime-free", Encounter = "encounter", Alarm = "alarm", Relation = "relation", Play = "play",
        Talk = "talk", Show = "show", Pose = "pose", Gesture = "gesture", Act = "act", Pair = "pair",
        Open = "open", Shut = "shut", Lock = "lock", Unlock = "unlock", Music = "music",
        MusicOff = "music-off", Light = "light", NightVision = "night-vision", Wear = "wear", Face = "face", Wait = "wait", Until = "until", Go = "go", Say = "say",
        Ask = "ask", Ready = "ready", Together = "together", OnTimeout = "on-timeout", Pressure = "pressure",
        Treat = "treat",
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
        Fall = "fall", Help = "help", Tell = "tell", Skip = "skip", Ready = "ready",
    }

    /// What a test does to the world at its start.
    TestActKind in Block("test-acts") {
        Kill = "kill", KillHumans = "kill-humans", Hurt = "hurt", Disconnect = "disconnect",
    }

    /// What a translation is worth.
    TextState in Words("text-state") {
        New = "new", Machine = "machine", Reviewed = "reviewed", Changed = "changed",
    }

    /// The grey word before a row of a brief.
    BriefWord in Words("brief-word") {
        Where = "where", Who = "who", Time = "time", Pay = "pay",
    }

    /// How easily a group gives ground.
    NerveWord in Words("nerve") {
        Quick = "quick", Steady = "steady", Stubborn = "stubborn",
    }

    /// How a group comes to the help of another.
    HelpWayWord in Words("help-way") {
        Flank = "flank", Watch = "watch",
    }

    /// What a site does about a noise from outside its ground.
    NoiseAnswerWord in Words("noise-answer") {
        Walk = "walk", Wary = "wary",
    }

    /// How a camp's order back was given.
    OrderWayWord in Words("order-way") {
        Radio = "radio", Shout = "shout",
    }

    /// Who decides when a wave comes.
    WaveTiming in Words("wave-timing") {
        Paced = "paced", Now = "now",
    }

    /// How a door stands as the mission begins.
    DoorStarts in Words("door-state") {
        Open = "open", Shut = "shut",
    }

    /// What takes a target's lives.
    HurtBy in Words("hurt-by") {
        Work = "work", Fire = "fire", Both = "both",
    }

    /// What an area looks like from above.
    Shape in Words("shape") {
        Circle = "circle", Polygon = "polygon",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use mission::words::LISTS;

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
                .map(|event| (event.line.word, event.line.state))
                .collect(),
            Group::Readings => lists()
                .readings()
                .map(|(name, reading)| (name, reading.state))
                .collect(),
        }
    }

    /// Every enum that stands for a group of the lists, with its words.
    fn groups() -> impl Iterator<Item = (Group, &'static [&'static str])> {
        let words = LISTS.iter();
        let words = words.map(|(list, words)| (Group::Words(list), *words));
        GROUPS.iter().copied().chain(words)
    }

    #[test]
    fn every_built_form_has_its_variant_and_every_variant_its_form() {
        for (group, variants) in groups() {
            let listed = listed(group);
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
}
