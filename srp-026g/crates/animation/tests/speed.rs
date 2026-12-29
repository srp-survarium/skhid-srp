//! How long a pose takes, stage by stage, on clips of the game. Not a check: it prints timings.
//!
//!     ANIMATION_CLIPS=<a folder of clips' files, .b-spline> cargo test -p animation --release --test speed -- --ignored --nocapture
//!
//! `ANIMATION_ONLY=<a part of a line's name>` leaves the other poses out and asks these ten times as often, for a profiler.
//!
//! The clips are cooked here, their bones' rows in some order as their names give them in the game. The skeleton is a made-up
//! body of as many bones as the clips have, each bone a clip's own track.

use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

use animation::clip::Clip;
use animation::cook;
use animation::matrix::Matrix;
use animation::pose::{Playing, Pose, Room, Scales};
use animation::quaternion::Quaternion;
use animation::skeleton::{Bone, BoneSet, Readers, Skeleton};
use animation::spline::Spline;
use engine_math::Vec3;

/// A spine of five with four limbs of four, and the rest as fingers on the last bones: parents before children.
struct Body {
    bones: Vec<Bone>,
    parents: Vec<Option<usize>>,
}

impl Body {
    fn of(count: usize) -> Self {
        let mut parents = vec![None; count + 1];
        for bone in 1..=count {
            parents[bone] = Some(match bone {
                1 => 0,
                2..=5 => bone - 1,
                _ if (bone - 6) % 4 == 0 => 2 + (bone - 6) / 4 % 4,
                _ => bone - 1,
            });
        }
        // children side by side: bones are renumbered breadth first
        let mut order = vec![0];
        let mut at = 0;
        while at < order.len() {
            let parent = order[at];
            order.extend((1..=count).filter(|&bone| parents[bone] == Some(parent)));
            at += 1;
        }
        let number = |old: usize| order.iter().position(|&bone| bone == old).unwrap();
        let bones = order
            .iter()
            .map(|&old| {
                let children: Vec<usize> = (1..=count).filter(|&bone| parents[bone] == Some(old)).map(number).collect();
                Bone {
                    children: children.first().map_or(0..0, |&first| first..first + children.len()),
                    parts: if old > count / 2 { 2 } else { 1 },
                    track: old.saturating_sub(1) as u32,
                    // a bullet meets the spine and the first bone of each limb and finger: a third, with all they hang on
                    computed_for: Readers(if old <= 5 || (old - 6) % 4 == 0 { 3 } else { 1 }),
                }
            })
            .collect();
        Self { bones, parents: order.iter().map(|&old| parents[old].map(number)).collect() }
    }
}

impl Skeleton for Body {
    fn bone(&self, index: usize) -> Bone {
        self.bones[index].clone()
    }

    fn parent(&self, index: usize) -> Option<usize> {
        self.parents[index]
    }
}

/// What plays: of each clip its layer, the parts it plays on and its weight.
type Mix = Vec<(u32, u32, f32)>;

/// Clips of one layer, and what most players of recorded matches have: whole poses for the legs and for the rest, and four
/// clips laid over them.
fn mixes() -> Vec<(String, Mix)> {
    let mut all: Vec<_> =
        [1, 2, 3, 6].map(|count| (format!("{count} clips"), vec![(0, u32::MAX, 1.0 / count as f32); count])).into();
    let over = (1..5).map(|layer| (layer, u32::MAX, 1.0));
    all.push(("as recorded".into(), [(0, 2, 1.0), (0, !2, 1.0)].into_iter().chain(over).collect()));
    all
}

fn cooked(clip: Spline<'_>) -> Vec<u8> {
    let names: Vec<_> = (0..clip.bones).map(|bone| (u32::from(bone) * 0x9E37_79B1).to_le_bytes()).collect();
    let mut out = vec![0; cook::size(clip)];
    cook::cook(clip, names.iter().map(|name| &name[..]), |name| u32::from_be_bytes(name.try_into().unwrap()), &mut out);
    out
}

const PASSES: usize = 40;

/// Nanoseconds a round, each round's the fastest of many passes: another program's turn on the processor falls on few of them.
fn per_call(rounds: usize, mut work: impl FnMut(usize)) -> f64 {
    let mut fastest = vec![u128::MAX; rounds];
    for _ in 0..PASSES {
        for (round, fastest) in fastest.iter_mut().enumerate() {
            let from = Instant::now();
            work(round);
            *fastest = from.elapsed().as_nanos().min(*fastest);
        }
    }
    fastest.iter().sum::<u128>() as f64 / rounds as f64
}

#[test]
#[ignore = "prints timings; needs ANIMATION_CLIPS"]
fn stages() {
    let Some(folder) = std::env::var_os("ANIMATION_CLIPS").map(PathBuf::from) else { return };
    let mut files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()).collect();
    files.sort();
    let files: Vec<Vec<u8>> = files.into_iter().map(|path| std::fs::read(path).unwrap()).collect();
    let clips: Vec<_> = files.iter().map(|file| Spline::read(file).unwrap()).collect();
    // those of the most common skeleton, the body's
    let bones = clips.iter().map(|clip| clip.bones).max().unwrap();
    let clips: Vec<Vec<u8>> = clips.into_iter().filter(|clip| clip.bones == bones).take(64).map(cooked).collect();
    let bones = usize::from(bones);
    println!("{} clips of {bones} bones", clips.len());
    let body = Body::of(bones);
    let mut out = vec![Matrix::IDENTITY; bones];
    let mut room = Room::default();
    let only = std::env::var("ANIMATION_ONLY").ok();
    for (name, mix) in mixes() {
        // each with who asks: for a third of the bones a bullet does
        let questions = [
            ("exact", Scales::Left, 1),
            ("exact, scaled", Scales::Mixed, 1),
            ("exact, a third", Scales::Left, 2),
            ("shown", Scales::Left, 1),
            ("shown, warm", Scales::Left, 1),
            ("one bone", Scales::Left, 1),
        ];
        for (question, scales, readers) in questions {
            let readers = Readers(readers);
            if only.as_ref().is_some_and(|only| !format!("{name}, {question}:").contains(only)) {
                continue;
            }
            let ns = per_call(if only.is_some() { 4_000 } else { 400 }, |round| {
                // the same clips over and over are in the processor's memory: what is left is the work
                let round = if question == "shown, warm" { round % 2 } else { round };
                let playing = mix.iter().enumerate().map(|(n, &(layer, parts, weight))| {
                    let clip = Clip::new(&clips[(round + n * 7) % clips.len()]);
                    Playing { clip, seconds: (round % 29) as f32 * 0.031, weight, layer, parts }
                });
                let mut pose = Pose::new(playing, scales, &mut room);
                if question == "one bone" {
                    out[0] = pose.of_bone(&body, 9);
                } else if question.starts_with("shown") {
                    pose.for_each_shown(&body, readers, &BoneSet::NONE, |at, matrix| out[at] = matrix);
                } else {
                    pose.against_parents(&body, readers, &mut out);
                }
                drop(pose);
                black_box(&out);
            });
            println!("{name}, {question}: {ns:8.0} ns a pose");
        }
    }
    let angles: Vec<_> = (0..bones).map(|bone| Vec3::new(0.1 * bone as f32 - 3.0, 0.3, 1.1 - 0.02 * bone as f32)).collect();
    let ns = per_call(400, |_| {
        for &angles in &angles {
            black_box(Quaternion::from_angles(black_box(angles)));
        }
    });
    println!("a turn from its angles: {:6.1} ns", ns / bones as f64);
    let turns: Vec<_> = angles.iter().map(|&angles| Quaternion::from_angles(angles)).collect();
    let ns = per_call(400, |_| {
        for pair in turns.windows(2) {
            black_box(black_box(pair[0]).towards(black_box(pair[1]), 0.3));
        }
    });
    println!("one turn towards another: {:6.1} ns", ns / (bones - 1) as f64);
    let ns = per_call(400, |_| {
        for &turn in &turns {
            black_box(Matrix::turned(black_box(turn)).then(&Matrix::IDENTITY));
        }
    });
    println!("a matrix of a turn and a place: {:6.1} ns", ns / bones as f64);
}
