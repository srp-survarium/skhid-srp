//! The motions of a mission's men as rows of its match's table ([`mission_rule::Motion`]), and the clips that the game has
//! for them.
//!
//! The rows are the mission's shared poses, gestures, small acts, works and door openings, each kind in the order of its names,
//! and behind them each pose that the story has a man hold with a thing in his hand, with that thing. Last, where two men
//! can make a pair sitting, each crouched pose again without its way in, for who sits on after it. One whose clip the game
//! has not in its list ([`CLIPS`]) has no row: nobody can be told it, and a mission that asks for it is refused
//! ([`super::unmet`], [`unlisted`]).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU16;
use std::sync::LazyLock;
use std::time::Duration;

use mission::map::Seat;
use mission::motions::{Act, HandPlace, Motions, Opening, Pair, Pose};
use mission::shared::{Prop, Shared};
use mission::words::{Base, Gun, PropKind, Way};
use mission::{Mission, Name, NameKind, Seconds};
use mission_rule::{
    CLIPS as MOST_CLIPS, ClipSlot, During, Grip, HAND_EASE_MS, HandThing, HandTimes, InHand, LeftHand, Motion, MotionRow, Part, Played, RowGun,
};

use mission_run::handover::{Clip, Waiting};

use super::pairs::PairAct;
use crate::v026g::bots::HandMove;

/// The models of a mission's shared table, by their names.
type Props = BTreeMap<Name, Prop>;

/// The game's list of these clips, which the content is built from too.
const CLIPS: &str = include_str!("../../../../../scripts/motions/clips.tsv");

/// The clips of one stance that the game's list has room for: two tables of 54, for a man who aims and for one who does not.
const OF_A_STANCE: usize = MOST_CLIPS as usize / 2;

/// A clip of the list.
struct Listed {
    base: Base,
    name: &'static str,
    part: Part,
    left: LeftHand,
    /// Of a free hand: when it leaves the weapon, if a motion begins with this clip, and when it is back, if it ends
    /// with it.
    times: HandTimes,
    gun: RowGun,
    thing: Option<InHand>,
}

static LIST: LazyLock<Vec<Listed>> = LazyLock::new(|| read(CLIPS).unwrap_or_else(|why| panic!("scripts/motions/clips.tsv: {why}")));

fn read(list: &'static str) -> Result<Vec<Listed>, String> {
    let mut read: Vec<Listed> = Vec::new();
    for line in list.lines().filter(|line| !line.starts_with('#')) {
        let no_row = || format!("'{line}' is no stance, clip, length, left hand, gun and thing, with or without the hand's two times");
        let (stance, name, ms, left, gun, thing, times) = match line.split('\t').collect::<Vec<_>>()[..] {
            [stance, name, ms, left, gun, thing] => (stance, name, ms, left, gun, thing, None),
            [stance, name, ms, left, gun, thing, leaves, back] => (stance, name, ms, left, gun, thing, Some((leaves, back))),
            _ => return Err(no_row()),
        };
        let base = mission::words::Word::of(stance).ok_or_else(no_row)?;
        let before = read.iter().filter(|listed| listed.base == base).count();
        if before == OF_A_STANCE {
            return Err(format!(
                "more than {OF_A_STANCE} clips for the stance '{stance}', and the game's list has no room for another: let two \
                 motions share a clip, or give the men a second list (a patch of the game)"
            ));
        }
        let first = match base {
            Base::Stand => 0,
            Base::Crouch => OF_A_STANCE,
        };
        let clip = u8::try_from(first + before).ok().and_then(ClipSlot::new).ok_or_else(no_row)?;
        let part = Part { clip, ms: ms.parse().map_err(|_| no_row())? };
        let left = match left {
            "weapon" => LeftHand::OnTheWeapon,
            "free" => LeftHand::Free,
            _ => return Err(no_row()),
        };
        let gun = match gun {
            "held" => RowGun::Held,
            "away" => RowGun::Away,
            "off-hands" => RowGun::OffHands,
            _ => return Err(no_row()),
        };
        let thing = match thing {
            "-" => None,
            says => Some(in_hand(says).ok_or_else(no_row)?),
        };
        if thing.is_some() && gun == RowGun::Held {
            return Err(format!("'{line}': his right hand has his gun, and cannot have a thing too"));
        }
        if gun == RowGun::Away && left != LeftHand::Free {
            return Err(format!("'{line}': a gun that is away has no hand on it"));
        }
        let times = match times {
            None => HandTimes::default(),
            Some(_) if left == LeftHand::OnTheWeapon => return Err(format!("'{line}': a hand on the weapon has no times")),
            Some(_) if gun == RowGun::Away => return Err(format!("'{line}': a gun that is away is never reached for, so its hand has no times")),
            Some((leaves, back)) => hand_times(leaves, back, part.ms).map_err(|why| format!("'{line}': {why}"))?,
        };
        read.push(Listed { base, name, part, left, times, gun, thing });
    }
    Ok(read)
}

/// A free hand's times in a clip of `ms`, each a number of ms or `-` for none. It is called back an ease before it is to
/// be on the weapon, and that has to come after it was told to leave.
fn hand_times(leaves: &str, back: &str, ms: u16) -> Result<HandTimes, String> {
    let time = |word: &str| match word {
        "-" => Ok(None),
        _ => match word.parse::<u16>() {
            Ok(time) if time <= ms => Ok(Some(time)),
            _ => Err(format!("'{word}' is no time in a clip of {ms} ms")),
        },
    };
    let (leaves, back) = (time(leaves)?.unwrap_or(0), time(back)?);
    if u32::from(leaves) + HAND_EASE_MS >= u32::from(back.unwrap_or(ms)) {
        return Err(format!("the hand has to leave more than {HAND_EASE_MS} ms before it is to be back"));
    }
    // a time of 0 ms for `back` is refused above
    Ok(HandTimes { leaves, back: back.and_then(NonZeroU16::new) })
}

/// "map" all the time, or "map@9-39": from 0.9 to 3.9 seconds after the clip begins. ":under" after either: his palm
/// is down on it, as when he takes it from above (only of a clip that is played once).
fn in_hand(says: &str) -> Option<InHand> {
    let (says, grip) = match says.strip_suffix(":under") {
        Some(says) => (says, Grip::UnderPalm),
        None => (says, Grip::OnPalm),
    };
    let (word, between) = match says.split_once('@') {
        Some((word, span)) => {
            let (from, until) = span.split_once('-')?;
            let (from, until) = (from.parse().ok()?, until.parse().ok()?);
            (word, Some((from < until).then_some((from, until))?))
        }
        None => (says, None),
    };
    let thing = HandThing::ALL.into_iter().find(|thing| thing.word() == word)?;
    Some(InHand { thing, grip, between })
}

fn listed(base: Base, name: Option<&String>) -> Option<&'static Listed> {
    LIST.iter().find(|listed| listed.base == base && Some(listed.name) == name.map(String::as_str))
}

/// Which of the shared motions a row is of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Pose,
    Gesture,
    Act,
    Work,
    Opening,
    /// The first man's part of a motion of two, and the second's.
    Pair(usize),
    /// A clip by which the first or the second man of a pair waits for a player.
    Waits(usize, Stage),
}

/// The clips by which a man of a pair waits, in the order in which he may play them.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Reaches,
    Holds,
    HandsOver,
    PutsAway,
}

impl Stage {
    const ALL: [Stage; 4] = [Stage::Reaches, Stage::Holds, Stage::HandsOver, Stage::PutsAway];

    /// What his clip of the pair has behind its name for this one.
    const fn suffix(self) -> &'static str {
        match self {
            Stage::Reaches => "_in",
            Stage::Holds => "_hold",
            Stage::HandsOver => "_out",
            Stage::PutsAway => "_away",
        }
    }
}

/// The rows of a mission's motions, in their order, each with what it is called.
fn named_rows(motions: &Motions) -> impl Iterator<Item = (Kind, &Name, Motion)> {
    let poses = motions.poses.iter().map(|(name, pose)| (Kind::Pose, name, holds(motions, pose)));
    let gestures = motions.gestures.iter().map(|(name, gesture)| (Kind::Gesture, name, once(gesture.clip.as_ref())));
    let acts = motions.acts.iter().map(|(name, act)| (Kind::Act, name, once(act.clip.as_ref())));
    let works = motions.works.iter().map(|(name, work)| (Kind::Work, name, round(work.base, &work.clip)));
    let openings = motions.openings.iter().map(|(name, opening)| (Kind::Opening, name, once(opening.clip.as_ref())));
    let pairs = motions.pairs.iter().flat_map(|(name, pair)| {
        pair.clips.iter().enumerate().map(move |(part, clip)| (Kind::Pair(part), name, pair_part(pair, clip)))
    });
    let waiting = motions.pairs.iter().filter(|(_, pair)| pair.wait_mark.is_some()).flat_map(|(name, pair)| {
        let halves = pair.clips.iter().enumerate();
        halves.flat_map(move |(part, clip)| Stage::ALL.map(|stage| (Kind::Waits(part, stage), name, waits(clip, stage))))
    });
    let rows = poses.chain(gestures).chain(acts).chain(works).chain(openings).chain(pairs).chain(waiting);
    rows.filter_map(|(kind, name, row)| Some((kind, name, row?)))
}

/// A clip that goes round until another is told.
fn round(base: Base, clip: &String) -> Option<Motion> {
    let held = listed(base, Some(clip))?;
    Some(row(held, held.times, Played::Held { into: None, held: held.part.clip, out: None }))
}

/// The row of one of the clips by which the man with `clip` of a pair waits.
fn waits(clip: &str, stage: Stage) -> Option<Motion> {
    let clip = format!("{clip}{}", stage.suffix());
    match stage {
        Stage::Holds => round(Base::Stand, &clip),
        Stage::Reaches | Stage::HandsOver | Stage::PutsAway => once(Some(&clip)),
    }
}

/// The stance in which both men of a pair make it: they stand where the game has both clips for that, else they are both
/// down. None: the game has them for no stance that the two share. A clip that it has for both stances takes the one of
/// its partner's.
fn pair_stance(pair: &Pair) -> Option<Base> {
    [Base::Stand, Base::Crouch].into_iter().find(|&base| pair.clips.iter().all(|clip| listed(base, Some(clip)).is_some()))
}

/// The clip of one man of this pair; of a pair whose men share no stance, whichever the game has.
fn pair_clip(pair: &Pair, name: &str) -> Option<&'static Listed> {
    let name = name.to_owned();
    pair_stance(pair).map_or_else(|| of_any_stance(Some(&name)), |base| listed(base, Some(&name)))
}

/// The clip for a man who stands, else the one for a man who is down.
fn of_any_stance(name: Option<&String>) -> Option<&'static Listed> {
    listed(Base::Stand, name).or_else(|| listed(Base::Crouch, name))
}

fn pair_part(pair: &Pair, name: &str) -> Option<Motion> {
    let clip = pair_clip(pair, name)?;
    Some(row(clip, clip.times, Played::Once(clip.part)))
}

/// The rows of a mission's table of motions, in their order.
pub(super) fn rows_of(mission: &Mission) -> Vec<Motion> {
    let mut rows = entered_rows(mission);
    let stays: Vec<Motion> = stays(&mission.shared.motions, &rows).map(|(_, row)| row).collect();
    rows.extend(stays);
    rows
}

/// The shared motions and the poses with things: all rows but those of who sits on.
fn entered_rows(mission: &Mission) -> Vec<Motion> {
    let mut rows = shared_rows(&mission.shared.motions);
    rows.extend(held_rows(mission).map(|(_, row)| row));
    rows
}

/// Where the table has a pair of seated men: each crouched pose of `rows` that has a way in, with its place in `rows`,
/// held as before and without that way. A man who sat through a motion is told this one: he does not sit down again.
fn stays<'a>(motions: &'a Motions, rows: &'a [Motion]) -> impl Iterator<Item = (usize, Motion)> + 'a {
    let has_seated_pair = motions.pairs.values().any(|pair| pair_stance(pair) == Some(Base::Crouch));
    let rows = if has_seated_pair { rows } else { &[] };
    rows.iter().enumerate().filter_map(|(at, motion)| match motion.played {
        Played::Held { into: Some(_), held, out } if motion.during == During::Crouches => {
            let times = HandTimes { leaves: 0, ..motion.times };
            Some((at, Motion { times, played: Played::Held { into: None, held, out }, ..*motion }))
        }
        _ => None,
    })
}

/// The row that holds what `row` holds, without its way in. None: `row` has none, or the mission needs no such row.
pub(crate) fn stays_row(mission: &Mission, row: MotionRow) -> Option<MotionRow> {
    let rows = entered_rows(mission);
    let at = stays(&mission.shared.motions, &rows).position(|(of, _)| of == usize::from(row.get()))?;
    MotionRow::new(u8::try_from(rows.len() + at).ok()?)
}

/// The rows of the shared motions, in their order.
fn shared_rows(motions: &Motions) -> Vec<Motion> {
    named_rows(motions).map(|(_, _, row)| row).collect()
}

fn row_named(motions: &Motions, kind: Kind, name: &str) -> Option<(MotionRow, Motion)> {
    let (at, (_, _, row)) = named_rows(motions).enumerate().find(|(_, (of, called, _))| *of == kind && called.as_str() == name)?;
    Some((MotionRow::new(u8::try_from(at).ok()?)?, row))
}

/// The row of a motion that is made once, and how long it plays.
fn made_once(motions: &Motions, kind: Kind, name: &str) -> Option<(MotionRow, Duration)> {
    let (row, motion) = row_named(motions, kind, name)?;
    let Played::Once(part) = motion.played else {
        return None;
    };
    Some((row, Duration::from_millis(part.ms.into())))
}

/// How a man opens or shuts a door.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ByHand {
    /// The row of the motion and how long it plays; none: the game has no clip for it, and he is shown standing.
    pub motion: Option<(MotionRow, Duration)>,
    /// So long after he begins the leaf moves.
    pub mark: Duration,
    /// Where he stands for it.
    pub stand: HandPlace,
}

/// The opening for a leaf that turns `way` against him: for a man who `fights` the shortest of those that leave the gun
/// in his hands, else the usual one; another serves where there is none of those. None: the motions' table has no
/// opening for that way with a place to stand at.
pub(crate) fn by_hand(motions: &Motions, way: Way, fights: bool) -> Option<ByHand> {
    let (name, opening, stand) = opening_for(motions, way, fights)?;
    let motion = made_once(motions, Kind::Opening, name.as_str());
    Some(ByHand { motion, mark: opening.mark.duration(), stand })
}

fn opening_for(motions: &Motions, way: Way, fights: bool) -> Option<(&Name, &Opening, HandPlace)> {
    let of_way = motions.openings.iter().filter(|(_, opening)| opening.way == way);
    let with_a_place = of_way.filter_map(|(name, opening)| Some((name, opening, opening.stand?)));
    with_a_place.min_by(|(_, one, _), (_, other, _)| {
        let worse = |opening: &Opening| if fights { opening.gun != Some(Gun::Down) } else { !opening.usual };
        let long = |opening: &Opening| if fights { opening.length.0 } else { 0.0 };
        worse(one).cmp(&worse(other)).then_with(|| long(one).total_cmp(&long(other)))
    })
}

/// The clips that the game's list lacks and a man of this mission would need, each with the motion that names it: those of the
/// motions that the mission asks for, with the ways into its poses and out of them, and of the openings that its doors take. What
/// the shared table has beside them nobody is told.
pub(super) fn unlisted(mission: &Mission) -> BTreeSet<(String, String)> {
    let motions = &mission.shared.motions;
    let mut lacks = BTreeSet::new();
    let mut needs = |what: &str, name: &Name, clip: &str, is_listed: bool| {
        if !is_listed {
            lacks.insert((format!("{what} '{name}'"), clip.to_owned()));
        }
    };
    for (kind, name) in mission.motions_asked() {
        let what = kind.to_string();
        let is_listed = |clip: &String| of_any_stance(Some(clip)).is_some();
        match kind {
            NameKind::Pose => {
                let Some(pose) = motions.poses.get(&name) else { continue };
                // Without a clip of its own it is the game's stance, and has no ways.
                let Some(clip) = &pose.clip else { continue };
                needs(&what, &name, clip, listed(pose.base, Some(clip)).is_some());
                for way in [&pose.into, &pose.out].into_iter().flatten() {
                    if let Some(clip) = motions.acts.get(way).and_then(|act| act.clip.as_ref()) {
                        needs("act", way, clip, listed(pose.base, Some(clip)).is_some());
                    }
                }
            }
            NameKind::Gesture => {
                let clip = motions.gestures.get(&name).and_then(|gesture| gesture.clip.as_ref());
                clip.into_iter().for_each(|clip| needs(&what, &name, clip, is_listed(clip)));
            }
            NameKind::Act => {
                let clip = motions.acts.get(&name).and_then(|act| act.clip.as_ref());
                clip.into_iter().for_each(|clip| needs(&what, &name, clip, is_listed(clip)));
            }
            NameKind::Work => {
                let work = motions.works.get(&name);
                work.into_iter().for_each(|work| needs(&what, &name, &work.clip, round(work.base, &work.clip).is_some()));
            }
            NameKind::Pair => {
                let Some(pair) = motions.pairs.get(&name) else { continue };
                for clip in &pair.clips {
                    needs(&what, &name, clip, is_listed(clip));
                    for stage in Stage::ALL.into_iter().filter(|_| pair.wait_mark.is_some()) {
                        needs(&what, &name, &format!("{clip}{}", stage.suffix()), waits(clip, stage).is_some());
                    }
                }
            }
            _ => {}
        }
    }
    if !mission.map.leaves.is_empty() {
        for way in motions.openings.values().map(|opening| opening.way) {
            for (name, opening, _) in [false, true].into_iter().filter_map(|fights| opening_for(motions, way, fights)) {
                opening.clip.iter().for_each(|clip| needs("opening", name, clip, of_any_stance(Some(clip)).is_some()));
            }
        }
    }
    lacks
}

/// The row of the pose of this name. None: the game has no clip for it, and whoever is in it only stands or crouches.
pub(crate) fn pose_row(motions: &Motions, name: &str) -> Option<MotionRow> {
    row_named(motions, Kind::Pose, name).map(|(row, _)| row)
}

/// The row of this pose with this thing in the hand, if the story has a man hold it so. None: the game cannot show it.
pub(crate) fn held_row(mission: &Mission, pose: &Name, thing: &Name) -> Option<MotionRow> {
    let at = held_rows(mission).position(|((of, holding), _)| of == *pose && holding == *thing)?;
    MotionRow::new(u8::try_from(named_rows(&mission.shared.motions).count() + at).ok()?)
}

/// The poses with a thing in the hand that the mission's story asks for and the game can show, each with its row.
fn held_rows(mission: &Mission) -> impl Iterator<Item = ((Name, Name), Motion)> {
    let held = mission.poses_with_things().into_iter();
    held.filter_map(|(pose, thing)| {
        let row = holds_a_thing(&mission.shared.motions, &mission.shared.props, &pose, &thing)?;
        Some(((pose, thing), row))
    })
}

/// The pose's motion with the thing in his right hand: his gun is out of the picture meanwhile, for the thing has its place.
fn holds_a_thing(motions: &Motions, props: &Props, pose: &Name, thing: &Name) -> Option<Motion> {
    let row = holds(motions, motions.poses.get(pose)?)?;
    let thing = hand_thing(props, thing)?;
    Some(Motion { gun: RowGun::Away, left: LeftHand::Free, thing: Some(InHand { thing, grip: Grip::OnPalm, between: None }), times: HandTimes::default(), ..row })
}

/// The thing of the game that this prop is, by its name: the game has a model for a few things in the hand.
fn hand_thing(props: &Props, name: &Name) -> Option<HandThing> {
    props.get(name).filter(|prop| prop.kind == PropKind::Hand)?;
    HandThing::ALL.into_iter().find(|thing| thing.word() == name.as_str())
}

/// Why the games cannot show a man held so, in the words of the mission's language. None: they can, or nothing of it is asked.
pub(super) fn why_unshown(shared: &Shared, pose: Option<&Name>, gun: Option<Gun>, holding: Option<&Name>) -> Option<&'static str> {
    unshown(&shared.motions, &shared.props, pose, gun, holding)
}

fn unshown(motions: &Motions, props: &Props, pose: Option<&Name>, gun: Option<Gun>, holding: Option<&Name>) -> Option<&'static str> {
    if gun == Some(Gun::Up) {
        return Some("gun=up");
    }
    let pose = pose?;
    let has_clip = motions.poses.get(pose)?.clip.is_some();
    let has_row = pose_row(motions, pose.as_str()).is_some();
    // A pose without a clip is the game's own stance, and needs no row.
    if has_clip && !has_row {
        return Some("pose <one whose clip the game has not>");
    }
    // A man with his gun at the ready is not calm, and the games play a pose for a calm man only.
    if has_row && gun == Some(Gun::Ready) {
        return Some("gun=ready <in a pose with a clip>");
    }
    let thing = holding?;
    if !has_row {
        return Some("holding=<a thing in a pose without a clip>");
    }
    hand_thing(props, thing).is_none().then_some("holding=<a thing the game has no model of>")
}

/// The row for one who sits, as the pose `pose` has it, on a seat or counter this high, and how long he takes to get up from it. None:
/// the game has no clip for such a rest.
pub(crate) fn seat_row(motions: &Motions, pose: &str, seat: Seat) -> Option<(MotionRow, Duration)> {
    // A row that puts the weapon out of sight is none of the game's: it cannot.
    let fits = |name: &Name, of: &Pose, direct: bool| {
        let is_high = of.height.is_some_and(|span| span.low <= seat.height.0 && seat.height.0 <= span.high);
        let is_his = if direct {
            name.as_str() == pose && of.stands_for.is_none()
        } else {
            of.stands_for.as_ref().is_some_and(|stands| stands.as_str() == pose)
        };
        is_his && of.on == Some(seat.kind) && of.gun != Some(Gun::Hidden) && is_high
    };
    let (name, of) = motions
        .poses
        .iter()
        .find(|(name, of)| fits(name, of, false) && holds(motions, of).is_some())
        .or_else(|| motions.poses.iter().find(|(name, of)| fits(name, of, true) && holds(motions, of).is_some()))?;
    let Played::Held { out, .. } = holds(motions, of)?.played else {
        return None;
    };
    Some((pose_row(motions, name.as_str())?, Duration::from_millis(out.map_or(0, |out| out.ms.into()))))
}

/// The row of the gesture of this name, and how long it plays. None: the game has no clip for it, and nobody can be told it.
pub(crate) fn gesture_row(motions: &Motions, name: &str) -> Option<(MotionRow, Duration)> {
    made_once(motions, Kind::Gesture, name)
}

/// The same of the act of this name.
pub(crate) fn act_row(motions: &Motions, name: &str) -> Option<(MotionRow, Duration)> {
    made_once(motions, Kind::Act, name)
}

/// The motion of two that a `pair` step makes: the pair of the table that it names, else the one whose clips show its
/// thing, else the usual one. None: the game has no clips for it, or they do not show the thing.
pub(crate) fn pair_act(motions: &Motions, motion: Option<&Name>, thing: Option<&Name>) -> Option<PairAct> {
    let shows = |pair: &Pair| {
        let held = |clip: &String| pair_clip(pair, clip)?.thing;
        thing.is_none_or(|thing| pair.clips.iter().any(|clip| held(clip).is_some_and(|held| held.thing.word() == thing.as_str())))
    };
    let mut named = motions.pairs.iter().filter(|&(name, pair)| {
        motion.map_or(thing.is_some() || pair.usual, |motion| motion == name) && shows(pair)
    });
    // of several that show the thing, the usual one
    let first = named.next()?;
    let (name, pair) = if first.1.usual { first } else { named.find(|(_, pair)| pair.usual).unwrap_or(first) };
    // one who sits and one who stands make no motion together
    let base = pair_stance(pair)?;
    let [one, other] = [0, 1].map(|part| row_named(motions, Kind::Pair(part), name.as_str()));
    let waiting = match pair.wait_mark {
        None => None,
        Some(mark) => {
            let [one, other] = [0, 1].map(|part| waiting(motions, name, pair, part, mark));
            Some([one?, other?])
        }
    };
    Some(PairAct {
        rows: [one?.0, other?.0],
        lasts: pair.length.duration(),
        mark: pair.mark.duration(),
        apart_m: pair.apart.0 as f32,
        aside_m: pair.aside.0 as f32,
        seated: base == Base::Crouch,
        waiting,
    })
}

/// The clips by which the first or the second man (`part`) of this pair waits, whose hand-over has changed hands at
/// `mark`. None: the game lacks one of them, or the mark is beyond the clip of the hand-over.
fn waiting(motions: &Motions, name: &Name, pair: &Pair, part: usize, mark: Seconds) -> Option<Waiting> {
    let kind = |stage| Kind::Waits(part, stage);
    let clip = |stage| made_once(motions, kind(stage), name.as_str()).map(|(row, lasts)| Clip { row, lasts });
    let hand_over = clip(Stage::HandsOver)?;
    let mark = Some(mark.duration()).filter(|&mark| mark <= hand_over.lasts)?;
    Some(Waiting {
        reach: clip(Stage::Reaches)?,
        // the clip that reaches out is the pair's as far as its mark
        reached: pair.mark.duration(),
        hold: row_named(motions, kind(Stage::Holds), name.as_str())?.0,
        hand_over,
        mark,
        put_away: clip(Stage::PutsAway)?,
    })
}

/// The row of the work of this name, which is held while it lasts. None: the game has no clip for it.
pub(crate) fn work_row(motions: &Motions, name: &str) -> Option<MotionRow> {
    row_named(motions, Kind::Work, name).map(|(row, _)| row)
}

/// The motion by which a man handles a thing: the act of this name, if the game has its clip.
pub(crate) fn hand_move(motions: &Motions, name: &str) -> Option<HandMove> {
    let (row, lasts) = act_row(motions, name)?;
    let lasts_s = lasts.as_secs_f32();
    let mark = motions.acts.iter().find(|(called, _)| called.as_str() == name)?.1.mark;
    let grip_s = mark.map_or(lasts_s, |mark| mark.duration().as_secs_f32().min(lasts_s));
    Some(HandMove { row, grip_s, lasts_s })
}

/// `clip` is the row's own, beside its ways in and out: his left hand is where it has it all the time. `times` are those
/// of the motion's first clip and of its last.
fn row(clip: &Listed, times: HandTimes, played: Played) -> Motion {
    let during = match clip.base {
        Base::Stand => During::Stands,
        Base::Crouch => During::Crouches,
    };
    Motion { during, left: clip.left, gun: clip.gun, thing: clip.thing, times, played }
}

/// A gesture and a small act are for a man who stands. One whose clip is for a man who is down alone is his: a man who sits
/// listens, one who kneels lifts his head.
fn once(name: Option<&String>) -> Option<Motion> {
    let clip = of_any_stance(name)?;
    Some(row(clip, clip.times, Played::Once(clip.part)))
}

/// None too if one of its ways has a clip that the list lacks: he would be in the pose, or out of it, with a jerk.
fn holds(motions: &Motions, pose: &Pose) -> Option<Motion> {
    let held = listed(pose.base, pose.clip.as_ref())?;
    let way = |act: Option<&mission::Name>| match act.and_then(|act| motions.acts.get(act)) {
        Some(Act { clip: Some(name), .. }) => listed(pose.base, Some(name)).map(Some),
        Some(Act { clip: None, .. }) | None => Some(None),
    };
    let (into, out) = (way(pose.into.as_ref())?, way(pose.out.as_ref())?);
    let row = holding(held, into, out);
    // A pose may put the gun away whatever its clip would do with it.
    Some(if pose.gun == Some(Gun::Hidden) { Motion { gun: RowGun::Away, left: LeftHand::Free, times: HandTimes::default(), ..row } } else { row })
}

/// The row of a held clip and its ways: the hand leaves at the time of the first that he plays, and is back at the time
/// of the way out.
fn holding(held: &Listed, into: Option<&Listed>, out: Option<&Listed>) -> Motion {
    let leaves = into.unwrap_or(held).times.leaves;
    let back = out.and_then(|out| out.times.back);
    let [into, out] = [into, out].map(|way| way.map(|clip| clip.part));
    row(held, HandTimes { leaves, back }, Played::Held { into, held: held.part.clip, out })
}

#[cfg(test)]
mod tests {
    use mission::motions::Gesture;
    use mission::words::{BodyPart, Rest};
    use mission::{Metres, Seconds};

    use super::*;

    fn name(word: &str) -> Name {
        Name::new(word).expect("a name")
    }

    fn none() -> Motions {
        let (poses, gestures, acts) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        Motions { poses, gestures, acts, works: BTreeMap::new(), pairs: BTreeMap::new(), openings: BTreeMap::new() }
    }

    fn gesture(clip: Option<&str>) -> Gesture {
        Gesture { clip: clip.map(str::to_owned), length: Seconds(2.0), body: BodyPart::Arms }
    }

    /// A recording has the slots, so the first rows of the list stay what they are.
    #[test]
    fn halt_and_come_have_their_rows_and_what_the_game_has_no_clip_for_has_none() {
        let gestures = [
            ("halt", Some("man_free_gesture_stand_halt")),
            ("come", Some("man_freegun_gesture_stand_comehere_0")),
            ("nod", None),
            ("dance", Some("man_dances")),
        ];
        let gestures = gestures.map(|(says, clip)| (name(says), gesture(clip)));
        let once = |clip, ms| Motion {
            during: During::Stands,
            left: LeftHand::Free,
            times: HandTimes::default(),
            gun: RowGun::Held,
            thing: None,
            played: Played::Once(Part { clip: ClipSlot::new(clip).unwrap(), ms }),
        };
        let motions = Motions { gestures: gestures.into(), ..none() };
        assert_eq!(shared_rows(&motions), [once(1, 3_000), once(0, 2_800)], "come, then halt");
        let row = |name| gesture_row(&motions, name).map(|(row, lasts)| (row.get(), lasts.as_millis()));
        assert_eq!((row("come"), row("halt")), (Some((0, 3_000)), Some((1, 2_800))));
        assert_eq!((row("nod"), row("dance")), (None, None));
    }

    #[test]
    fn an_act_has_its_row_behind_the_gestures() {
        let act = |clip: Option<&str>| Act { clip: clip.map(str::to_owned), length: None, mark: None, from: None, to: None, gun: None };
        let gestures = [(name("halt"), gesture(Some("man_free_gesture_stand_halt")))];
        let acts = [("reload", None), ("yes", Some("srp_nod"))].map(|(says, clip)| (name(says), act(clip)));
        let motions = Motions { gestures: gestures.into(), acts: acts.into(), ..none() };
        let row = |name| act_row(&motions, name).map(|(row, _)| row.get());
        assert_eq!([row("yes"), row("reload"), row("halt")], [Some(1), None, None]);
    }

    /// A man who sits listens to the radio: the clip is for a man who is down, and the row says so.
    #[test]
    fn an_act_whose_clip_is_for_a_man_who_is_down_is_his() {
        let act = |clip: &str| Act { clip: Some(clip.to_owned()), length: None, mark: None, from: None, to: None, gun: None };
        let acts = [("hears", "radio_hears"), ("yes", "srp_nod")].map(|(says, clip)| (name(says), act(clip)));
        let during = shared_rows(&Motions { acts: acts.into(), ..none() }).iter().map(|row| row.during).collect::<Vec<_>>();
        assert_eq!(during, [During::Crouches, During::Stands]);
    }

    /// The game has a clip for the second and the third of these poses only; a recording's clip serves as one that is held.
    #[test]
    fn a_pose_has_its_row_among_the_poses_that_the_game_has_a_clip_for() {
        let pose = |clip: Option<&str>| Pose {
            clip: clip.map(str::to_owned),
            base: Base::Stand,
            stands_for: None,
            on: None,
            gun: None,
            height: None,
            room: None,
            into: None,
            out: None,
            alarm: None,
        };
        let poses = [("lean", None), ("wait", Some("srp_talk_long")), ("watch", Some("srp_gun_look"))];
        let poses = poses.map(|(says, clip)| (name(says), pose(clip)));
        let motions = Motions { poses: poses.into(), ..none() };
        let row = |name| pose_row(&motions, name).map(MotionRow::get);
        assert_eq!([row("lean"), row("wait"), row("watch"), row("sit")], [None, Some(0), Some(1), None]);
        assert_eq!(shared_rows(&motions).len(), 2);
    }

    /// A shared table with one pose that the game has a clip for, one that it has not, one of its own stance, and three props.
    fn shared() -> (Motions, Props) {
        let pose = |clip: Option<&str>| Pose {
            clip: clip.map(str::to_owned),
            base: Base::Stand,
            stands_for: None,
            on: None,
            gun: None,
            height: None,
            room: None,
            into: None,
            out: None,
            alarm: None,
        };
        let poses = [("wait", Some("srp_talk_long")), ("kneel", Some("man_kneels")), ("stand", None)];
        let prop = |kind| Prop { kind, model: "model".to_owned(), lies: None };
        let props = [("rope", PropKind::Hand), ("mug", PropKind::Hand), ("case", PropKind::Carried)];
        let motions = Motions { poses: poses.map(|(says, clip)| (name(says), pose(clip))).into(), ..none() };
        (motions, props.map(|(says, kind)| (name(says), prop(kind))).into())
    }

    #[test]
    fn a_thing_in_the_hand_takes_the_place_of_the_gun() {
        let (motions, props) = shared();
        let row = holds_a_thing(&motions, &props, &name("wait"), &name("rope")).expect("a row");
        let want = (RowGun::Away, LeftHand::Free, Some(InHand { thing: HandThing::Rope, grip: Grip::OnPalm, between: None }));
        assert_eq!((row.gun, row.left, row.thing), want);
        for (pose, thing) in [("kneel", "rope"), ("stand", "rope"), ("wait", "mug"), ("wait", "case")] {
            assert_eq!(holds_a_thing(&motions, &props, &name(pose), &name(thing)), None, "{pose} {thing}");
        }
    }

    #[test]
    fn what_the_games_cannot_show_is_told() {
        let (motions, props) = shared();
        let why = |pose: &str, gun, holding: Option<&str>| unshown(&motions, &props, Some(&name(pose)), gun, holding.map(name).as_ref());
        assert_eq!(why("wait", Some(Gun::Hidden), Some("rope")), None);
        assert_eq!(why("stand", Some(Gun::Ready), None), None);
        assert_eq!(why("kneel", None, None), Some("pose <one whose clip the game has not>"));
        assert_eq!(why("stand", None, Some("rope")), Some("holding=<a thing in a pose without a clip>"));
        assert_eq!(why("wait", None, Some("mug")), Some("holding=<a thing the game has no model of>"));
        assert_eq!(why("wait", Some(Gun::Ready), None), Some("gun=ready <in a pose with a clip>"));
        assert_eq!(unshown(&motions, &props, None, Some(Gun::Up), None), Some("gun=up"));
    }

    #[test]
    fn a_free_hands_times_are_those_of_the_motions_first_clip_and_of_its_last() {
        let list = read(
            "crouch\tdown\t2000\tfree\theld\t-\t600\t-\ncrouch\tsits\t9000\tfree\theld\t-\ncrouch\tup\t3000\tfree\theld\t-\t-\t2200\n",
        )
        .expect("a list");
        let [down, sits, up] = &list[..] else { panic!("three clips") };
        let squat = holding(sits, Some(down), Some(up));
        assert_eq!((squat.times.leaves, squat.times.back), (600, NonZeroU16::new(2_200)));
        assert_eq!(holding(sits, None, None).times, HandTimes::default());
    }

    #[test]
    fn times_out_of_order_or_outside_the_clip_are_refused() {
        let of = |left: &str, leaves: &str, back: &str| {
            let list = format!("stand\tclip\t2000\t{left}\theld\t-\t{leaves}\t{back}");
            read(list.leak()).map(|list| list[0].times)
        };
        for (leaves, back) in [("-", "-"), ("0", "2000"), ("1699", "-"), ("100", "401"), ("-", "301")] {
            assert!(of("free", leaves, back).is_ok(), "{leaves} {back}");
        }
        for (leaves, back) in [("1700", "-"), ("100", "400"), ("900", "800"), ("-", "300"), ("-", "2001"), ("2001", "-")] {
            assert!(of("free", leaves, back).is_err(), "{leaves} {back}");
        }
        assert!(of("free", "soon", "-").is_err());
        assert!(of("weapon", "-", "-").is_err(), "a hand on the weapon has no times");
        assert!(read("stand\tclip\t2000\tfree\theld\t-\t100").is_err(), "one time alone");
        assert!(read("stand\tclip\t2000\tfree\taway\t-\t100\t-").is_err(), "a gun that is away has no times");
    }

    #[test]
    fn a_seat_has_the_row_whose_heights_hold_it_and_a_row_with_the_gun_out_of_sight_is_none() {
        let sit = |heights: [f64; 2], gun| Pose {
            clip: Some("srp_talk_long".to_owned()),
            base: Base::Stand,
            stands_for: Some(name("sit")),
            on: Some(Rest::Seat),
            gun: Some(gun),
            height: Some(mission::Span { low: heights[0], high: heights[1] }),
            room: None,
            into: None,
            out: None,
            alarm: None,
        };
        let poses = [("a_hidden", sit([0.3, 0.6], Gun::Hidden)), ("low", sit([0.3, 0.45], Gun::Down)), ("tall", sit([0.46, 0.56], Gun::Down))];
        let motions = Motions { poses: poses.map(|(says, pose)| (name(says), pose)).into(), ..none() };
        let row = |height| seat_row(&motions, "sit", Seat { height: mission::Metres(height), kind: Rest::Seat }).map(|(row, rises)| (row.get(), rises.as_millis()));
        assert_eq!([row(0.4), row(0.5), row(0.6)], [Some((1, 0)), Some((2, 0)), None]);
        assert_eq!(seat_row(&motions, "squat", Seat { height: mission::Metres(0.4), kind: Rest::Seat }), None);
    }

    #[test]
    fn a_counter_has_the_row_whose_heights_hold_it() {
        let counter = Pose {
            clip: Some("srp_talk_long".to_owned()),
            base: Base::Stand,
            stands_for: Some(name("stand")),
            on: Some(Rest::Counter),
            gun: None,
            height: Some(mission::Span { low: 0.78, high: 1.10 }),
            room: None,
            into: None,
            out: None,
            alarm: None,
        };
        let motions = Motions { poses: [(name("at_counter"), counter)].into(), ..none() };
        assert!(seat_row(&motions, "stand", Seat { height: mission::Metres(0.80), kind: Rest::Counter }).is_some());
        assert_eq!(seat_row(&motions, "stand", Seat { height: mission::Metres(0.80), kind: Rest::Seat }), None);
    }

    #[test]
    fn a_full_list_says_what_to_do() {
        let of = |stance: &str, count: usize| {
            let rows: String = (0..count).map(|n| format!("{stance}\tclip_{n}\t100\tfree\theld\t-\n")).collect();
            read(rows.leak())
        };
        let slot = |stance| of(stance, OF_A_STANCE).ok()?.last().map(|listed| listed.part.clip.get());
        assert_eq!((slot("stand"), slot("crouch")), (Some(107), Some(215)));
        let why = of("stand", OF_A_STANCE + 1).err().expect("no room");
        assert!(why.contains("more than 108 clips for the stance 'stand'") && why.contains("share a clip"), "{why}");
        for wrong in [
            "sit\tclip\t100\tfree\theld\t-",
            "stand\tclip\t100\tfree",
            "stand\tclip\t70000\tfree\theld\t-",
            "stand\tclip\t100\tboth\theld\t-",
            "stand\tclip\t100\tfree\tdropped\t-",
            "stand\tclip\t100\tfree\taway\tmug",
            "stand\tclip\t100\tfree\theld\tbottle",
            "stand\tclip\t100\tweapon\taway\t-",
            "stand\tclip\t100\tfree\taway\tbottle@30-20",
        ] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }

    /// A shared table with a pose that is sat in, its acts, and a pair of these two clips.
    fn sitting(clips: [&str; 2]) -> Motions {
        let act = |clip: &str| Act { clip: Some(clip.to_owned()), length: None, mark: None, from: None, to: None, gun: None };
        let sit = Pose {
            clip: Some("srp_fire_hold".to_owned()),
            base: Base::Crouch,
            stands_for: None,
            on: None,
            gun: None,
            height: None,
            room: None,
            into: Some(name("down")),
            out: Some(name("up")),
            alarm: None,
        };
        let pair = Pair {
            clips: clips.map(str::to_owned),
            length: Seconds(7.8),
            mark: Seconds(3.8),
            apart: Metres(0.0),
            aside: Metres(1.0),
            usual: true,
            wait_mark: None,
        };
        let acts = [(name("down"), act("srp_fire_in")), (name("up"), act("srp_fire_out"))];
        Motions { poses: [(name("sit"), sit)].into(), acts: acts.into(), pairs: [(name("share"), pair)].into(), ..none() }
    }

    #[test]
    fn a_pair_of_seated_men_gives_the_sat_pose_a_second_row_without_its_way_in() {
        let motions = sitting(["06_bridge_prisoner_free_1", "06_bridge_prisoner_release_knee"]);
        assert!(pair_act(&motions, None, None).expect("a pair").seated);
        let rows = shared_rows(&motions);
        let stays: Vec<(usize, Motion)> = stays(&motions, &rows).collect();
        let [(of, row)] = stays[..] else { panic!("{stays:?}") };
        assert_eq!(Some(of), pose_row(&motions, "sit").map(|row| usize::from(row.get())));
        let (Played::Held { into: Some(_), held, out }, Played::Held { into: None, held: on, out: then }) = (rows[of].played, row.played)
        else {
            panic!("{:?} {row:?}", rows[of])
        };
        assert_eq!((on, then, row.times.leaves), (held, out, 0));
    }

    #[test]
    fn a_pair_of_standing_men_adds_no_row_and_one_who_sits_makes_none_with_one_who_stands() {
        let standing = sitting(["srp_give_flat", "srp_take_flat"]);
        assert!(!pair_act(&standing, None, None).expect("a pair").seated);
        assert_eq!(stays(&standing, &shared_rows(&standing)).count(), 0);
        let mixed = sitting(["06_bridge_prisoner_release_knee", "srp_take_flat"]);
        assert!(pair_act(&mixed, None, None).is_none());
        assert_eq!(stays(&mixed, &shared_rows(&mixed)).count(), 0);
    }
}
