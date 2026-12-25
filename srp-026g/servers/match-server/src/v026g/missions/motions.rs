//! The motions of a mission's men as rows of its match's table ([`mission_rule::Motion`]), and the clips that the game has
//! for them.
//!
//! The rows are the mission's shared poses, gestures, small acts and works, each kind in the order of its names. One whose
//! clip the game has not in its list ([`CLIPS`]) has no row: nobody can be told it.

#![forbid(unsafe_code)]

use std::sync::LazyLock;
use std::time::Duration;

use mission::Name;
use mission::motions::{Act, Motions, Pose};
use mission::words::{Base, Gun};
use crate::v026g::bots::HandMove;
use mission_rule::{CLIPS as MOST_CLIPS, ClipSlot, During, Grip, HandThing, InHand, LeftHand, Motion, MotionRow, Part, Played, RowGun};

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
    gun: RowGun,
    thing: Option<InHand>,
}

static LIST: LazyLock<Vec<Listed>> = LazyLock::new(|| read(CLIPS).unwrap_or_else(|why| panic!("scripts/motions/clips.tsv: {why}")));

fn read(list: &'static str) -> Result<Vec<Listed>, String> {
    let mut read: Vec<Listed> = Vec::new();
    for line in list.lines().filter(|line| !line.starts_with('#')) {
        let no_row = || format!("'{line}' is no stance, clip, length, left hand, gun and thing");
        let [stance, name, ms, left, gun, thing] = line.split('\t').collect::<Vec<_>>()[..] else { return Err(no_row()) };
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
        read.push(Listed { base, name, part, left, gun, thing });
    }
    Ok(read)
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
}

/// The rows of a mission's motions, in their order, each with what it is called.
fn named_rows(motions: &Motions) -> impl Iterator<Item = (Kind, &Name, Motion)> {
    let poses = motions.poses.iter().map(|(name, pose)| (Kind::Pose, name, holds(motions, pose)));
    let gestures = motions.gestures.iter().map(|(name, gesture)| (Kind::Gesture, name, once(gesture.clip.as_ref())));
    let acts = motions.acts.iter().map(|(name, act)| (Kind::Act, name, once(act.clip.as_ref())));
    let works = motions.works.iter().map(|(name, work)| {
        let held = listed(work.base, Some(&work.clip));
        let row = held.map(|held| row(held, Played::Held { into: None, held: held.part.clip, out: None }));
        (Kind::Work, name, row)
    });
    poses.chain(gestures).chain(acts).chain(works).filter_map(|(kind, name, row)| Some((kind, name, row?)))
}

/// The rows of a mission's motions, in their order.
pub(super) fn rows_of(motions: &Motions) -> Vec<Motion> {
    named_rows(motions).map(|(_, _, row)| row).collect()
}

fn row_named(motions: &Motions, kind: Kind, name: &str) -> Option<(MotionRow, Motion)> {
    let (at, (_, _, row)) = named_rows(motions).enumerate().find(|(_, (of, called, _))| *of == kind && called.as_str() == name)?;
    Some((MotionRow::new(u8::try_from(at).ok()?)?, row))
}

/// The row of the gesture of this name, and how long it plays. None: the game has no clip for it, and nobody can be told it.
pub(crate) fn gesture_row(motions: &Motions, name: &str) -> Option<(MotionRow, Duration)> {
    let (row, motion) = row_named(motions, Kind::Gesture, name)?;
    let Played::Once(part) = motion.played else {
        return None;
    };
    Some((row, Duration::from_millis(part.ms.into())))
}

/// The row of the work of this name, which is held while it lasts. None: the game has no clip for it.
pub(crate) fn work_row(motions: &Motions, name: &str) -> Option<MotionRow> {
    row_named(motions, Kind::Work, name).map(|(row, _)| row)
}

/// The motion by which a man handles a thing: the act of this name, if the game has its clip.
pub(crate) fn hand_move(motions: &Motions, name: &str) -> Option<HandMove> {
    let (row, motion) = row_named(motions, Kind::Act, name)?;
    let Played::Once(part) = motion.played else {
        return None;
    };
    let lasts_s = f32::from(part.ms) / 1000.0;
    let mark = motions.acts.iter().find(|(called, _)| called.as_str() == name)?.1.mark;
    let grip_s = mark.map_or(lasts_s, |mark| mark.duration().as_secs_f32().min(lasts_s));
    Some(HandMove { row, grip_s, lasts_s })
}

/// `clip` is the row's own, beside its ways in and out: his left hand is where it has it all the time.
fn row(clip: &Listed, played: Played) -> Motion {
    let during = match clip.base {
        Base::Stand => During::Stands,
        Base::Crouch => During::Crouches,
    };
    Motion { during, left: clip.left, gun: clip.gun, thing: clip.thing, played }
}

/// A gesture and a small act are for a man who stands.
fn once(name: Option<&String>) -> Option<Motion> {
    let clip = listed(Base::Stand, name)?;
    Some(row(clip, Played::Once(clip.part)))
}

/// None too if one of its ways has a clip that the list lacks: he would be in the pose, or out of it, with a jerk.
fn holds(motions: &Motions, pose: &Pose) -> Option<Motion> {
    let held = listed(pose.base, pose.clip.as_ref())?;
    let way = |act: Option<&mission::Name>| match act.and_then(|act| motions.acts.get(act)) {
        Some(Act { clip: Some(name), .. }) => listed(pose.base, Some(name)).map(|clip| Some(clip.part)),
        Some(Act { clip: None, .. }) | None => Some(None),
    };
    let (into, out) = (way(pose.into.as_ref())?, way(pose.out.as_ref())?);
    let row = row(held, Played::Held { into, held: held.part.clip, out });
    // A pose may put the gun away whatever its clip would do with it.
    Some(if pose.gun == Some(Gun::Hidden) { Motion { gun: RowGun::Away, left: LeftHand::Free, ..row } } else { row })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use mission::motions::Gesture;
    use mission::words::BodyPart;
    use mission::Seconds;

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
            gun: RowGun::Held,
            thing: None,
            played: Played::Once(Part { clip: ClipSlot::new(clip).unwrap(), ms }),
        };
        let motions = Motions { gestures: gestures.into(), ..none() };
        assert_eq!(rows_of(&motions), [once(1, 3_000), once(0, 2_800)], "come, then halt");
        let row = |name| gesture_row(&motions, name).map(|(row, lasts)| (row.get(), lasts.as_millis()));
        assert_eq!((row("come"), row("halt")), (Some((0, 3_000)), Some((1, 2_800))));
        assert_eq!((row("nod"), row("dance")), (None, None));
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
}
