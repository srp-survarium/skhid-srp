//! The motions of a mission's men as rows of its match's table ([`mission_rule::Motion`]), and the clips that the game has
//! for them.
//!
//! The rows are the mission's shared poses, gestures, small acts, works and door openings, each kind in the order of its names. One whose
//! clip the game has not in its list ([`CLIPS`]) has no row: nobody can be told it.

#![forbid(unsafe_code)]

use std::num::NonZeroU16;
use std::sync::LazyLock;
use std::time::Duration;

use mission::Name;
use mission::motions::{Act, Motions, Pose};
use mission::words::Base;
use mission_rule::{CLIPS as MOST_CLIPS, ClipSlot, During, HAND_EASE_MS, HandTimes, LeftHand, Motion, MotionRow, Part, Played};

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
}

static LIST: LazyLock<Vec<Listed>> = LazyLock::new(|| read(CLIPS).unwrap_or_else(|why| panic!("scripts/motions/clips.tsv: {why}")));

fn read(list: &'static str) -> Result<Vec<Listed>, String> {
    let mut read: Vec<Listed> = Vec::new();
    for line in list.lines().filter(|line| !line.starts_with('#')) {
        let no_row = || format!("'{line}' is no stance, clip, length and left hand, with or without the hand's two times");
        let (stance, name, ms, left, times) = match line.split('\t').collect::<Vec<_>>()[..] {
            [stance, name, ms, left] => (stance, name, ms, left, None),
            [stance, name, ms, left, leaves, back] => (stance, name, ms, left, Some((leaves, back))),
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
        let times = match times {
            None => HandTimes::default(),
            Some(_) if left == LeftHand::OnTheWeapon => return Err(format!("'{line}': a hand on the weapon has no times")),
            Some((leaves, back)) => hand_times(leaves, back, part.ms).map_err(|why| format!("'{line}': {why}"))?,
        };
        read.push(Listed { base, name, part, left, times });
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

fn listed(base: Base, name: Option<&String>) -> Option<&'static Listed> {
    LIST.iter().find(|listed| listed.base == base && Some(listed.name) == name.map(String::as_str))
}

/// The rows of a mission's motions, in their order.
pub(super) fn rows_of(motions: &Motions) -> Vec<Motion> {
    let poses = motions.poses.values().map(|pose| holds(motions, pose));
    let gestures = motions.gestures.values().map(|gesture| once(gesture.clip.as_ref()));
    let acts = motions.acts.values().map(|act| once(act.clip.as_ref()));
    let works = motions.works.values().map(|work| {
        let held = listed(work.base, Some(&work.clip))?;
        Some(row(held, held.times, Played::Held { into: None, held: held.part.clip, out: None }))
    });
    let openings = motions.openings.values().map(|opening| once(Some(&opening.clip)));
    poses.chain(gestures).chain(acts).chain(works).chain(openings).flatten().collect()
}

/// How a man opens or shuts a door.
pub(crate) struct ByHand {
    /// The row of the motion and how long it plays; none: the game has no clip for it, and he is shown standing.
    pub motion: Option<(MotionRow, Duration)>,
    /// So long after he begins the leaf moves.
    pub mark: Duration,
}

/// A hand's time at a handle where the motions' table has no opening.
const AT_A_HANDLE: Duration = Duration::from_secs(1);

/// The usual opening of the motions' table.
pub(crate) fn opening(motions: &Motions) -> ByHand {
    let openings = motions.openings.values();
    let shown = openings.clone().filter(|opening| once(Some(&opening.clip)).is_some()).count();
    let mut row = rows_of(motions).len() - shown;
    for opening in openings {
        let clip = once(Some(&opening.clip));
        if opening.usual {
            let motion = clip.and_then(|motion| {
                let Played::Once(part) = motion.played else { return None };
                Some((MotionRow::new(u8::try_from(row).ok()?)?, Duration::from_millis(part.ms.into())))
            });
            return ByHand { motion, mark: opening.mark.duration() };
        }
        row += usize::from(clip.is_some());
    }
    ByHand { motion: None, mark: AT_A_HANDLE }
}

/// The row of the pose of this name. None: the game has no clip for it, and whoever is in it only stands or crouches.
pub(crate) fn pose_row(motions: &Motions, name: &str) -> Option<MotionRow> {
    let mut poses = motions.poses.iter().filter(|(_, pose)| holds(motions, pose).is_some());
    let row = poses.position(|(of, _)| of.as_str() == name)?;
    MotionRow::new(u8::try_from(row).ok()?)
}

/// The row of the gesture of this name, and how long it plays. None: the game has no clip for it, and nobody can be told it.
pub(crate) fn gesture_row(motions: &Motions, name: &str) -> Option<(MotionRow, Duration)> {
    let gestures = motions.gestures.iter().map(|(name, gesture)| (name, gesture.clip.as_ref()));
    row_of_one(rows_of_poses(motions), gestures, name)
}

/// The same of the act of this name.
pub(crate) fn act_row(motions: &Motions, name: &str) -> Option<(MotionRow, Duration)> {
    let gestures = motions.gestures.values().filter_map(|gesture| once(gesture.clip.as_ref())).count();
    let acts = motions.acts.iter().map(|(name, act)| (name, act.clip.as_ref()));
    row_of_one(rows_of_poses(motions) + gestures, acts, name)
}

fn rows_of_poses(motions: &Motions) -> usize {
    motions.poses.values().filter_map(|pose| holds(motions, pose)).count()
}

/// The row of the motion of this name among these of one kind, which is made once and has `before` rows of other kinds before
/// its own, and how long it plays.
fn row_of_one<'a>(before: usize, kind: impl Iterator<Item = (&'a Name, Option<&'a String>)>, name: &str) -> Option<(MotionRow, Duration)> {
    let listed = kind.filter_map(|(of, clip)| Some((of, once(clip)?)));
    let (place, (_, motion)) = listed.enumerate().find(|(_, (of, _))| of.as_str() == name)?;
    let Played::Once(part) = motion.played else {
        return None;
    };
    let row = MotionRow::new(u8::try_from(before + place).ok()?)?;
    Some((row, Duration::from_millis(part.ms.into())))
}

/// `clip` is the row's own, beside its ways in and out: his left hand is where it has it all the time. `times` are those
/// of the motion's first clip and of its last.
fn row(clip: &Listed, times: HandTimes, played: Played) -> Motion {
    let during = match clip.base {
        Base::Stand => During::Stands,
        Base::Crouch => During::Crouches,
    };
    Motion { during, left: clip.left, times, played }
}

/// A gesture and a small act are for a man who stands.
fn once(name: Option<&String>) -> Option<Motion> {
    let clip = listed(Base::Stand, name)?;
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
    Some(holding(held, into, out))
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
            times: HandTimes::default(),
            played: Played::Once(Part { clip: ClipSlot::new(clip).unwrap(), ms }),
        };
        let motions = Motions { gestures: gestures.into(), ..none() };
        assert_eq!(rows_of(&motions), [once(1, 3_000), once(0, 2_800)], "come, then halt");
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
        assert_eq!(rows_of(&motions).len(), 2);
    }

    #[test]
    fn a_free_hands_times_are_those_of_the_motions_first_clip_and_of_its_last() {
        let list = read(
            "crouch\tdown\t2000\tfree\t600\t-\ncrouch\tsits\t9000\tfree\ncrouch\tup\t3000\tfree\t-\t2200\n",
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
            let list = format!("stand\tclip\t2000\t{left}\t{leaves}\t{back}");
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
        assert!(read("stand\tclip\t2000\tfree\t100").is_err(), "one time alone");
    }

    #[test]
    fn a_full_list_says_what_to_do() {
        let of = |stance: &str, count: usize| {
            let rows: String = (0..count).map(|n| format!("{stance}\tclip_{n}\t100\tfree\n")).collect();
            read(rows.leak())
        };
        let slot = |stance| of(stance, OF_A_STANCE).ok()?.last().map(|listed| listed.part.clip.get());
        assert_eq!((slot("stand"), slot("crouch")), (Some(107), Some(215)));
        let why = of("stand", OF_A_STANCE + 1).err().expect("no room");
        assert!(why.contains("more than 108 clips for the stance 'stand'") && why.contains("share a clip"), "{why}");
        for wrong in ["sit\tclip\t100\tfree", "stand\tclip\t100", "stand\tclip\t70000\tfree", "stand\tclip\t100\tboth"] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }
}
