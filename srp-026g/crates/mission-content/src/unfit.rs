use std::fmt;

use mission::shared::SaidBy;
use mission::words::PostKind;
use mission::{Fact, Humans, Name};
use mission_rule::{Black, LEAST_PROBES, MOST_SHINE_BY_NIGHT};

/// What the lists allow and a mission cannot be.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Unfit {
    Humans(Humans),
    /// Fewer restarts than none, or more than a match counts.
    Restarts(i64),
    FactBounds(Fact),
    FactStart(Fact),
    /// The option does not give an alias that another option of its variant gives.
    LacksAlias {
        option: Name,
        alias: Name,
    },
    /// An alias that this option or another variant has given already, at the line `first`.
    AliasTwice {
        alias: Name,
        first: u32,
    },
    /// A profile that is copied, over its bases, from itself.
    BaseOfItself(Name),
    /// A light that is copied, over its bases, from itself.
    LightOfItself(Name),
    /// More lights than a match has rows for.
    Lights(u8),
    /// A light and a value of it that neither it nor its bases set.
    LightUnset {
        light: Name,
        value: &'static str,
    },
    /// A light whose values would leave dull things flat black, or glossy ones alone to be seen.
    LightBlack {
        light: Name,
        black: Black,
    },
    /// A kind of person whose group would be fighting from the beginning.
    StartsRaised,
    /// Something else than a circle round a point or a polygon of three corners or more.
    Ground,
    /// An area that no height is inside of.
    Heights {
        low: f64,
        high: f64,
    },
    /// This word of `walk` speaks of those whom he takes along, and it takes nobody.
    NobodyLed(&'static str),
    /// So many places are named for levers.
    LeverPlaces(usize),
    /// Levers without this word of theirs.
    LeversLack(&'static str),
    /// A follower keeps from `near` to `far`, each of the usual distance where it is left out.
    FollowSpan {
        near: f64,
        far: f64,
    },
    /// `either-way=` on a route that goes there and back.
    EitherWayBack,
    Fork {
        ways: usize,
    },
    /// A route that leads nowhere else than to its first stop.
    FewStops,
    /// A mark behind the end of its motion, or in one that does not say how long it is.
    Mark,
    /// Some of the three slots of a place that a man stands at, and not all.
    HandPlace,
    /// A post of this kind without the place it needs, or with another.
    PostPlace(PostKind),
    /// A site that says of this post who gathers there, relieves its man or stays, and it is not its own.
    PostOfAnotherSite(Name),
    /// A form of the language that a compiled mission has no place for yet, as the file writes it.
    NotYet(String),
    /// An order of so many lines, in place of one.
    Orders(usize),
    /// A shot whose camera is told no way, or two.
    ShotWay,
    /// A shot on camera points that says nothing to look at, or a close one that does.
    ShotLook,
    /// A shot says both `there=` and `missing=`.
    ShotForms,
    /// A part that may be missing is named by something that has not asked whether it is there.
    PartUnasked(Name),
    /// A shot's lamp says no place, two, or a man's measures at a point.
    ShotLamp,
    /// "at=" on a line that has no gesture to point with.
    PointsWithoutGesture,
    /// "each-once" on a remark that cannot come again, or has one line.
    EachOnceSaysOne,
    /// "in-sight=" on what begins no talk as a player walks in.
    SightWithoutTalk,
    /// "as=" on a line that is not the radio's.
    NameOffTheRadio,
    /// A low voice or a name on the radio in a talk, which shows neither.
    LowInTalk,
    /// A low voice over the radio.
    LowOnRadio,
    /// "put-on=" where the night vision is taken away.
    PutOnOfNothing,
    /// A named man's night vision that is not "on" with "put-on=#true".
    GogglesNotPutOn,
    /// "wear on" that names no thing.
    WornUnnamed,
    /// "wear off" that names a thing: he takes off what he wears.
    ThingTakenOff,
    /// Steps at a share of the time of a brief's line, which has none: its reader pages it.
    ShareInBrief,
    /// It names no area and nobody to attack.
    AttackOfNothing,
    /// A document with nothing to read.
    NoPage,
    /// A document or a key that players have no name for.
    NoTitle,
    /// `trail=` without `fallback=`, or the other way round.
    HalfTrail,
    /// `to=` and `put-down=` in one order.
    TwoEnds,
    /// A daily life that is neither one site nor one patrol.
    Life,
    /// The two sides of this relation have one already, at the line `first`.
    RelationTwice {
        first: u32,
    },
    RelationToItself,
    /// A `pair` step that names one man twice.
    PairWithOneself,
    /// A `pair` step that names a group or a side.
    PairOfCompany,
    /// A `pair` step that names players twice.
    PairOfPlayers,
    /// A group is asked by a man of its own.
    AsksItself,
    /// A 'retreat' names both an area and a site, or neither.
    RetreatToOnePlace,
    /// A test that says `expect` and not what.
    ExpectsNothing,
    /// `min-distance=` at a point where nobody appears.
    DistanceOfNoEntry,
    /// A row of a brief whose word says nothing by itself.
    RowWithoutText,
    /// A look that says the level of a squad and a number of tiers above the players'.
    TwoGears,
    /// A look that says when a man fires an artifact and gives him none.
    WhenWithoutArtefact,
    /// A rule for a short line that has a take and a text, or neither.
    TakeOrText,
    /// A rule with a take for people who have no voice.
    TakeWithoutVoice(SaidBy),
    /// The rule at the line `first` is for the same event and the same men, and one of the two is a take.
    BarkTwice {
        first: u32,
    },
    /// A text to choose from with the one at the line `first`, and not said in the same way.
    BarksDiffer {
        first: u32,
    },
}

impl fmt::Display for Unfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unfit::Humans(Humans { least, most }) => {
                write!(
                    f,
                    "humans {least} {most}: one to three players, the least first"
                )
            }
            Unfit::Restarts(restarts) => {
                write!(f, "restarts {restarts}: none to 255")
            }
            Unfit::FactBounds(Fact { name, min, max, .. }) => {
                write!(
                    f,
                    "the fact '{name}': its least ({min}) is above its most ({max})"
                )
            }
            Unfit::FactStart(Fact {
                name,
                start,
                min,
                max,
            }) => {
                write!(
                    f,
                    "the fact '{name}' starts at {start}, outside its range {min} to {max}"
                )
            }
            Unfit::LacksAlias { option, alias } => {
                write!(
                    f,
                    "the option '{option}' does not give the alias '{alias}', and another option of its variant does"
                )
            }
            Unfit::AliasTwice { alias, first } => {
                write!(
                    f,
                    "the alias '{alias}' is given twice (first at line {first}): once in each option of one variant"
                )
            }
            Unfit::BaseOfItself(name) => {
                write!(f, "the profile '{name}' is its own base")
            }
            Unfit::LightOfItself(name) => write!(f, "the light '{name}' is its own base"),
            Unfit::Lights(most) => write!(f, "a match has room for {most} lights"),
            Unfit::LightUnset { light, value } => {
                // A knob is named by its line and its value: "moon-sky" is `sky=` on the `moon` line.
                let (line, key) = value.split_once('-').unwrap_or(("", value));
                write!(
                    f,
                    "the light '{light}' has no '{key}=': write it on its '{line}' line (or on that of a light it is \
                     based on)"
                )
            }
            Unfit::LightBlack { light, black } => match black {
                Black::TooLittleAround => write!(
                    f,
                    "the light '{light}' has around-probes under {LEAST_PROBES}: cut wood and bare brick would be \
                     flat black in the open"
                ),
                Black::ShineAlone => write!(
                    f,
                    "the light '{light}' has by night around-shine over {MOST_SHINE_BY_NIGHT} of around-probes: \
                     glossy things would still be seen on matt ones that have gone black"
                ),
            },
            Unfit::StartsRaised => f.write_str("a group starts calm or wary, never fighting"),
            Unfit::Ground => f.write_str(
                "a circle has at= and r= and no corners; a polygon has three corners or more, and no at= and r=",
            ),
            Unfit::LeverPlaces(places) => write!(f, "levers are two or three places, at= names {places}"),
            Unfit::LeversLack(word) => write!(f, "levers need {word}="),
            Unfit::NobodyLed(word) => write!(f, "{word}= says something about those whom he takes along: it needs with="),
            Unfit::FollowSpan { near, far } => write!(
                f,
                "he follows from {near} m on, and no further than {far} m: near= is under far="
            ),
            Unfit::Heights { low, high } => write!(
                f,
                "nobody is ever inside: low={low} is not under high={high}"
            ),
            Unfit::EitherWayBack => f.write_str(
                "a there-and-back route (loop=#false) goes one way: either-way= is for one that goes round",
            ),
            Unfit::Fork { ways } => {
                write!(f, "a fork has two or three ways, this one has {ways}")
            }
            Unfit::FewStops => {
                f.write_str("a route has two stops or more, whichever ways its forks take")
            }
            Unfit::Mark => f.write_str(
                "the mark lies inside the motion: it needs length=, and is not after it",
            ),
            Unfit::HandPlace => f.write_str("face=, aside= and handle= go together"),
            Unfit::PostPlace(PostKind::Inside) => {
                f.write_str("the holder of an 'inside' post has no body: it has no at= and no route=")
            }
            Unfit::PostPlace(PostKind::Walk) => {
                f.write_str("a man walks a 'walk' post: it has route= and no at=")
            }
            Unfit::PostPlace(_) => f.write_str("a man stays at this post: it has at= and no route="),
            Unfit::PostOfAnotherSite(post) => write!(
                f,
                "the post '{post}' is another site's: the people of a site hold its own posts"
            ),
            Unfit::NotYet(form) => {
                write!(f, "'{form}' cannot be compiled yet: nothing plays it")
            }
            Unfit::ShotWay => f.write_str(
                "a shot's camera goes one way: from= (with or without to=), along=, with= or close=",
            ),
            Unfit::ShotLamp => f.write_str(
                "a shot's lamp stands at a point (at=) or by a man (by=, with ahead=, right= and up=)",
            ),
            Unfit::ShotForms => f.write_str("a shot says 'there=' or 'missing=', not both"),
            Unfit::PartUnasked(part) => write!(
                f,
                "the part '{part}' may be missing (if-nobody=without), and this short scene names it without asking: \
                 write there={part} on the shot, or put the step inside if \"there({part}) == 1\""
            ),
            Unfit::ShotLook => f.write_str(
                "a shot on camera points says look-at=, and a close shot looks at its man and says none",
            ),
            Unfit::Orders(orders) => write!(f, "an order is one line, this one has {orders}"),
            Unfit::EachOnceSaysOne => f.write_str("each-once says each line one time, as the remark comes again: it needs again= and two lines or more"),
            Unfit::SightWithoutTalk => f.write_str("in-sight= belongs to a rule that begins a talk as a player comes into an area"),
            Unfit::NameOffTheRadio => f.write_str("as= names the one who speaks on the radio: it goes with say radio"),
            Unfit::LowInTalk => f.write_str("a talk shows its words under its own speaker: low= and as= do nothing there"),
            Unfit::LowOnRadio => f.write_str("low= is the voice of a man who is near: the radio has no low voice"),
            Unfit::PointsWithoutGesture => write!(f, "at= (a remark: point-at=) names what a pointing arm points at: the line needs gesture="),
            Unfit::PutOnOfNothing => f.write_str("put-on= goes with 'on': what is taken away is not put on"),
            Unfit::GogglesNotPutOn => {
                f.write_str("a named man's goggles are put on him ('night-vision on who=... put-on=#true') or pushed up ('night-vision off who=...')")
            }
            Unfit::WornUnnamed => f.write_str("'wear on' names what he puts on: thing=..."),
            Unfit::ThingTakenOff => f.write_str("'wear off' takes off what he wears, so it names no thing="),
            Unfit::ShareInBrief => write!(f, "a brief's line waits for its reader: at-share belongs to a line that is timed"),
            Unfit::TwoEnds => f.write_str(
                "to= and put-down= do not stand together: to= puts it down for good, put-down= sets it where it is taken up again",
            ),
            Unfit::HalfTrail => f.write_str(
                "trail= and fallback= stand together: in a player's steps, and the way to take where those cannot be walked",
            ),
            Unfit::AttackOfNothing => f.write_str("an attack goes somewhere: area= or target="),
            Unfit::NoPage => f.write_str("a document is read: it needs a page"),
            Unfit::NoTitle => f.write_str("a document or a key needs title=, the name that players know it by"),
            Unfit::Life => f.write_str("people live at one site or walk one patrol"),
            Unfit::RelationTwice { first } => write!(
                f,
                "these two sides have a relation already (line {first}): one line says how the two stand to each other"
            ),
            Unfit::RelationToItself => f.write_str("a side has no relation to itself"),
            Unfit::PairWithOneself => f.write_str("a pair is two men, and this names one twice"),
            Unfit::PairOfCompany => f.write_str("a pair is two men of the cast, or one of them and humans, not a group or a side"),
            Unfit::PairOfPlayers => f.write_str("one of a pair may be a player, not both"),
            Unfit::RetreatToOnePlace => f.write_str("'retreat' goes to one place: to=<an area> or site=<a camp>"),
            Unfit::AsksItself => {
                f.write_str("a roll call asks other groups than the caller's own: he sees his own men")
            }
            Unfit::ExpectsNothing => {
                f.write_str("nothing is expected here: say how the mission ends, or what else must come out")
            }
            Unfit::DistanceOfNoEntry => {
                f.write_str("min-distance= is for a point where a body may appear: entry=#true")
            }
            Unfit::RowWithoutText => f.write_str(
                "this row needs a text: only 'time' and 'pay' have one of the mission's own",
            ),
            Unfit::TwoGears => f.write_str(
                "gear= is the level that a look is always dressed for, and tier-up= counts from the players' own: one of the two",
            ),
            Unfit::WhenWithoutArtefact => {
                f.write_str("artefact-when= says when a man fires his artifact: give him one with artefact=")
            }
            Unfit::TakeOrText => f.write_str(
                "a short line is a recorded take or a text: one of the cells 'voice' and 'line'",
            ),
            Unfit::TakeWithoutVoice(SaidBy::Faction(faction)) => write!(
                f,
                "the faction '{faction}' has no voice= for a recorded take: its short lines are texts, in the cell 'line'"
            ),
            Unfit::TakeWithoutVoice(SaidBy::Friend) => f.write_str(
                "a friend of the players may be of a faction without a voice: his short lines are texts, in the cell 'line'",
            ),
            Unfit::BarksDiffer { first } => write!(
                f,
                "a line to choose from with the one at line {first}: both have the same caption, cooldown and group"
            ),
            Unfit::BarkTwice { first } => write!(
                f,
                "this event has a rule for these men already (line {first}): only rows that all have a text are lines to choose from"
            ),
        }
    }
}
