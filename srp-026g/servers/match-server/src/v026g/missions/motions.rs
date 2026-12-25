//! The motions of a mission's men as rows of its match's table ([`mission_rule::Motion`]), and the clips that the game has
//! for them.
//!
//! The rows are the mission's shared poses, gestures, small acts and works, each kind in the order of its names, and behind
//! them each pose that the story has a man hold with a thing in his hand, with that thing. One whose clip the game has not in
//! its list ([`CLIPS`]) has no row: nobody can be told it, and a mission that asks for it is refused ([`super::unmet`]).

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::LazyLock;
use std::time::Duration;

use mission::motions::{Act, Motions, Pose};
use mission::shared::{Prop, Shared};
use mission::words::{Base, Gun, PropKind};
use mission::{Mission, Name};
use mission_rule::{CLIPS as MOST_CLIPS, ClipSlot, During, HandThing, LeftHand, Motion, MotionRow, Part, Played, RowGun};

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
    gun: RowGun,
    thing: Option<HandThing>,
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
            _ => return Err(no_row()),
        };
        let thing = match thing {
            "-" => None,
            word => Some(HandThing::ALL.into_iter().find(|thing| thing.word() == word).ok_or_else(no_row)?),
        };
        if thing.is_some() && gun == RowGun::Held {
            return Err(format!("'{line}': his right hand has his gun, and cannot have a thing too"));
        }
        read.push(Listed { base, name, part, left, gun, thing });
    }
    Ok(read)
}

fn listed(base: Base, name: Option<&String>) -> Option<&'static Listed> {
    LIST.iter().find(|listed| listed.base == base && Some(listed.name) == name.map(String::as_str))
}

/// The rows of a mission's table of motions, in their order.
pub(super) fn rows_of(mission: &Mission) -> Vec<Motion> {
    let mut rows = shared_rows(&mission.shared.motions);
    rows.extend(held_rows(mission).map(|(_, row)| row));
    rows
}

/// The rows of the shared motions, in their order.
fn shared_rows(motions: &Motions) -> Vec<Motion> {
    let poses = motions.poses.values().map(|pose| holds(motions, pose));
    let gestures = motions.gestures.values().map(|gesture| once(gesture.clip.as_ref()));
    let acts = motions.acts.values().map(|act| once(act.clip.as_ref()));
    let works = motions.works.values().map(|work| {
        let held = listed(work.base, Some(&work.clip))?;
        Some(row(held, Played::Held { into: None, held: held.part.clip, out: None }))
    });
    poses.chain(gestures).chain(acts).chain(works).flatten().collect()
}

/// The row of the pose of this name. None: the game has no clip for it, and whoever is in it only stands or crouches.
pub(crate) fn pose_row(motions: &Motions, name: &str) -> Option<MotionRow> {
    let mut poses = motions.poses.iter().filter(|(_, pose)| holds(motions, pose).is_some());
    let row = poses.position(|(of, _)| of.as_str() == name)?;
    MotionRow::new(u8::try_from(row).ok()?)
}

/// The row of this pose with this thing in the hand, if the story has a man hold it so. None: the game cannot show it.
pub(crate) fn held_row(mission: &Mission, pose: &Name, thing: &Name) -> Option<MotionRow> {
    let at = held_rows(mission).position(|((of, holding), _)| of == *pose && holding == *thing)?;
    MotionRow::new(u8::try_from(shared_rows(&mission.shared.motions).len() + at).ok()?)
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
    Some(Motion { gun: RowGun::Away, left: LeftHand::Free, thing: Some(thing), ..row })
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
    Some(if pose.gun == Some(Gun::Hidden) { Motion { gun: RowGun::Away, ..row } } else { row })
}

#[cfg(test)]
mod tests {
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
        let want = (RowGun::Away, LeftHand::Free, Some(HandThing::Rope));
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
        ] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }
}
