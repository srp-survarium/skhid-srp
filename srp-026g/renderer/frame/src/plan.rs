// SPDX-License-Identifier: GPL-3.0-or-later
//! What follows from the passes' declarations: their order, which of them and which targets are needed, and from when to
//! when each target holds something.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use shaders::bind::Reads;
use shaders::target::Target;
use thiserror::Error;

use crate::camera::Size;
use crate::pass::{Pass, PassId, Read, Write, by_program};

/// A frame's passes in an order in which every read finds what it asks for.
///
/// - A pass is in it only if something it writes is needed: read by a pass that is in it, or wanted by the host.
/// - A target exists only if it is needed, or if it is the depth that a pass tests its own triangles by. What a program
///   gives besides is thrown away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    steps: Vec<Step>,
    lives: Vec<Life>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub pass: PassId,
    pub reads: Vec<Read>,
    pub writes: Vec<Written>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Written {
    pub target: Target,
    pub begins: Begins,
    pub ends: Ends,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Begins {
    Cleared,
    /// With what the step before left there.
    Kept,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    Needed,
    /// Nobody asks for it after this step.
    Dropped,
}

/// The steps from a target's first write to its last use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Life {
    pub target: Target,
    pub steps: RangeInclusive<usize>,
}

/// Who asks for a target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reader {
    Pass(PassId),
    Host,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum PlanError {
    #[error("{reader:?} reads `{}`, and no pass writes it", target.name())]
    NoWriter { reader: Reader, target: Target },
    #[error("{first:?} and {second:?} both write `{}`, and neither says that it is over the other", target.name())]
    TwoWriters {
        target: Target,
        first: PassId,
        second: PassId,
    },
    #[error("{pass:?} writes `{}` over {over:?}, which does not write it", target.name())]
    NotUnder {
        pass: PassId,
        over: PassId,
        target: Target,
    },
    #[error("{pass:?} reads `{}` as it was before, and does not write over it", target.name())]
    NothingBefore { pass: PassId, target: Target },
    #[error("there are two passes {0:?}")]
    Twice(PassId),
    /// Each needs what another of them writes.
    #[error("no order satisfies {0:?}")]
    Circle(Vec<PassId>),
}

impl Step {
    /// What its program reads, in the order of the bindings.
    pub fn by_program(&self) -> Vec<Reads> {
        by_program(&self.reads)
    }

    /// What has to be copied before it draws. Its program reads the copies.
    pub fn before(&self) -> impl Iterator<Item = Target> {
        self.reads.iter().filter_map(|read| match read {
            Read::Before(target) => Some(*target),
            Read::Own(_) | Read::Whole(_) | Read::SameDepth => None,
        })
    }
}

impl Plan {
    /// `wanted` is what the host reads after the last pass.
    pub fn of(passes: &[Pass], wanted: &[Target]) -> Result<Self, PlanError> {
        let writers = writers(passes)?;
        for target in wanted {
            last_writer(&writers, *target, Reader::Host)?;
        }
        let ordered = order(passes, &writers)?;

        // From the end to the beginning, with what is needed after each pass.
        let mut needed = wanted.to_vec();
        let mut steps = Vec::new();
        for pass in ordered.into_iter().rev() {
            let is_needed = |write: &Write| needed.contains(&write.target());
            if !pass.writes.iter().any(is_needed) {
                continue;
            }
            let writes = (pass.writes.iter())
                .filter(|write| is_needed(write) || write.target() == Target::Depth)
                .map(|write| Written {
                    target: write.target(),
                    begins: match write {
                        Write::New(_) => Begins::Cleared,
                        Write::Over(..) => Begins::Kept,
                    },
                    ends: if is_needed(write) {
                        Ends::Needed
                    } else {
                        Ends::Dropped
                    },
                })
                .collect();
            needed.extend(pass.reads.iter().map(|read| read.target()));
            steps.push(Step {
                pass: pass.id,
                reads: pass.reads.clone(),
                writes,
            });
        }
        steps.reverse();
        let lives = lives(&steps, wanted);
        Ok(Self { steps, lives })
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    pub fn step(&self, pass: PassId) -> Option<&Step> {
        self.steps.iter().find(|step| step.pass == pass)
    }

    /// Of every target that exists, by their first step.
    pub fn lives(&self) -> &[Life] {
        &self.lives
    }

    /// The targets that some step reads as they were [`before`](Step::before) it, each once. One copy is enough for all
    /// of its steps, as each writes the next one's original.
    pub fn copies(&self) -> Vec<Target> {
        let mut copies: Vec<_> = self.steps.iter().flat_map(Step::before).collect();
        copies.sort();
        copies.dedup();
        copies
    }

    /// Of all targets and copies, without what a card adds to a row or a texture.
    pub fn bytes(&self, size: Size) -> u64 {
        let targets = self.lives.iter().map(|life| life.target);
        let all = targets.chain(self.copies());
        all.map(|target| target.format().bytes() as u64 * size.pixels())
            .sum()
    }
}

/// The passes that write each target, each over the one before it. None is empty.
type Writers = BTreeMap<Target, Vec<PassId>>;

fn writers(passes: &[Pass]) -> Result<Writers, PlanError> {
    let mut writers = Writers::new();
    for (number, pass) in passes.iter().enumerate() {
        if passes[..number].iter().any(|other| other.id == pass.id) {
            return Err(PlanError::Twice(pass.id));
        }
        for write in &pass.writes {
            writers.entry(write.target()).or_default().push(pass.id);
        }
    }
    for (&target, all) in &mut writers {
        let mut chain = Vec::new();
        let mut under = None;
        loop {
            let mut next = passes.iter().filter(|pass| {
                (pass.writes.iter()).any(|write| match (*write, under) {
                    (Write::New(of), None) => of == target,
                    (Write::Over(of, over), Some(under)) => of == target && over == under,
                    _ => false,
                })
            });
            let Some(pass) = next.next() else {
                break;
            };
            if let Some(other) = next.next() {
                return Err(PlanError::TwoWriters {
                    target,
                    first: pass.id,
                    second: other.id,
                });
            }
            chain.push(pass.id);
            under = Some(pass.id);
        }
        // Those that are left name one that does not write it, or one another.
        let left: Vec<_> = (all.iter().copied())
            .filter(|pass| !chain.contains(pass))
            .collect();
        for pass in passes.iter().filter(|pass| left.contains(&pass.id)) {
            for write in &pass.writes {
                if let Write::Over(of, over) = *write
                    && of == target
                    && !all.contains(&over)
                {
                    let pass = pass.id;
                    return Err(PlanError::NotUnder { pass, over, target });
                }
            }
        }
        if !left.is_empty() {
            return Err(PlanError::Circle(left));
        }
        *all = chain;
    }
    Ok(writers)
}

fn last_writer(writers: &Writers, target: Target, reader: Reader) -> Result<PassId, PlanError> {
    (writers.get(&target).and_then(|chain| chain.last().copied()))
        .ok_or(PlanError::NoWriter { reader, target })
}

/// Each pass after those that it needs; of several that could be next, the first in the list.
fn order<'passes>(
    passes: &'passes [Pass],
    writers: &Writers,
) -> Result<Vec<&'passes Pass>, PlanError> {
    let mut left = Vec::new();
    for pass in passes {
        let mut after = Vec::new();
        for read in &pass.reads {
            let (target, reader) = (read.target(), Reader::Pass(pass.id));
            let last = last_writer(writers, target, reader)?;
            if let Read::Before(_) = read {
                let over = (pass.writes.iter())
                    .any(|write| matches!(write, Write::Over(of, _) if *of == target));
                if !over {
                    let pass = pass.id;
                    return Err(PlanError::NothingBefore { pass, target });
                }
            } else {
                after.push(last);
            }
        }
        after.extend(pass.writes.iter().filter_map(|write| match write {
            Write::New(_) => None,
            Write::Over(_, over) => Some(*over),
        }));
        left.push((pass, after));
    }
    let mut ordered: Vec<&Pass> = Vec::new();
    while !left.is_empty() {
        let next = left.iter().position(|(_, after)| {
            (after.iter()).all(|other| ordered.iter().any(|done| done.id == *other))
        });
        let Some(next) = next else {
            return Err(PlanError::Circle(
                left.iter().map(|(pass, _)| pass.id).collect(),
            ));
        };
        ordered.push(left.remove(next).0);
    }
    Ok(ordered)
}

fn lives(steps: &[Step], wanted: &[Target]) -> Vec<Life> {
    let mut lives = Vec::<Life>::new();
    for (number, step) in steps.iter().enumerate() {
        let used = (step.reads.iter().map(|read| read.target()))
            .chain(step.writes.iter().map(|written| written.target));
        for target in used {
            match lives.iter_mut().find(|life| life.target == target) {
                Some(life) => life.steps = *life.steps.start()..=number,
                None => lives.push(Life {
                    target,
                    steps: number..=number,
                }),
            }
        }
    }
    for life in &mut lives {
        if wanted.contains(&life.target) {
            life.steps = *life.steps.start()..=steps.len() - 1;
        }
    }
    lives
}

#[cfg(test)]
mod tests {
    use shaders::target::Target;

    use super::{Begins, Ends, Plan, PlanError, Reader};
    use crate::pass::{Pass, PassId, Read, Write, passes};

    fn order(plan: &Plan) -> Vec<PassId> {
        plan.steps().iter().map(|step| step.pass).collect()
    }

    #[test]
    fn the_order_is_of_what_is_read_and_not_of_the_list() {
        use PassId::{Decals, Finish, Lacking, Materials, Present, Show, Sky, Thin};
        // Decals change nothing that the sky reads, nor the other way round.
        let chains = [
            [Thin, Materials, Decals, Show, Lacking, Present].as_slice(),
            &[Materials, Sky, Finish, Show],
        ];
        let mut list = passes();
        for _ in 0..list.len() {
            list.rotate_left(1);
            let plan = Plan::of(&list, &[Target::Shown]).expect("nothing is missing");
            let order = order(&plan);
            assert_eq!(order.len(), list.len());
            for chain in chains {
                let places = (chain.iter())
                    .map(|pass| order.iter().position(|of| of == pass).expect("it is there"));
                assert!(places.is_sorted(), "{order:?}");
            }
        }
    }

    #[test]
    fn only_what_is_needed_exists() {
        let plan = Plan::of(&passes(), &[Target::Surface]).expect("nothing is missing");
        assert_eq!(order(&plan), [PassId::Thin]);
        let [step] = plan.steps() else { unreachable!() };
        let written: Vec<_> = step.writes.iter().map(|w| (w.target, w.ends)).collect();
        // The pass tests its own triangles by the depth.
        assert_eq!(
            written,
            [
                (Target::Surface, Ends::Needed),
                (Target::Depth, Ends::Dropped)
            ]
        );

        let plan = Plan::of(&passes(), &[Target::Picture]).expect("nothing is missing");
        for nobodys in [
            Target::Motion,
            Target::WasDepth,
            Target::SampleSurface,
            Target::Shown,
        ] {
            assert!(plan.lives().iter().all(|life| life.target != nobodys));
        }
        let life = |of| {
            let life = plan.lives().iter().find(|life| life.target == of);
            life.expect("it is read").steps.clone()
        };
        assert_eq!(life(Target::Depth), 0..=7);
        assert_eq!(life(Target::Albedo), 1..=6);
        assert_eq!(life(Target::Picture), 5..=7);
        let begins = plan.steps().iter().flat_map(|step| &step.writes);
        let kept: Vec<_> = (begins.filter(|w| w.begins == Begins::Kept))
            .map(|w| w.target)
            .collect();
        let of_decals = [Target::Albedo, Target::Normal, Target::ParamsA];
        // The ambient light over what the materials send, and the fog over both; what is shown and the stripes over the
        // picture.
        let others = [
            Target::Light,
            Target::Light,
            Target::Picture,
            Target::Picture,
        ];
        assert_eq!(kept, [&of_decals[..], &others].concat());
        assert_eq!(plan.copies(), [Target::Normal]);
    }

    fn pass(id: PassId, reads: &[Target], writes: &[Write]) -> Pass {
        Pass {
            id,
            reads: reads.iter().copied().map(Read::Own).collect(),
            writes: writes.to_vec(),
        }
    }

    #[test]
    fn a_list_that_is_no_frame_is_refused_by_name() {
        use PassId::{Lacking, Materials, Show, Thin};
        use Target::{Albedo, Light, Picture};
        let none = |id| pass(id, &[], &[]);
        for (list, why) in [
            (
                vec![pass(Show, &[Albedo], &[Write::New(Picture)])],
                PlanError::NoWriter {
                    reader: Reader::Pass(Show),
                    target: Albedo,
                },
            ),
            (
                vec![none(Show)],
                PlanError::NoWriter {
                    reader: Reader::Host,
                    target: Picture,
                },
            ),
            (
                vec![
                    pass(Show, &[], &[Write::New(Picture)]),
                    pass(Lacking, &[], &[Write::New(Picture)]),
                ],
                PlanError::TwoWriters {
                    target: Picture,
                    first: Show,
                    second: Lacking,
                },
            ),
            (
                vec![
                    pass(Show, &[], &[Write::New(Picture)]),
                    pass(Lacking, &[], &[Write::Over(Picture, Show)]),
                    pass(Thin, &[], &[Write::Over(Picture, Show)]),
                ],
                PlanError::TwoWriters {
                    target: Picture,
                    first: Lacking,
                    second: Thin,
                },
            ),
            (
                vec![
                    none(Thin),
                    pass(Show, &[], &[Write::New(Picture)]),
                    pass(Lacking, &[], &[Write::Over(Picture, Thin)]),
                ],
                PlanError::NotUnder {
                    pass: Lacking,
                    over: Thin,
                    target: Picture,
                },
            ),
            (
                vec![
                    pass(Thin, &[Albedo], &[Write::New(Light)]),
                    pass(Materials, &[Light], &[Write::New(Albedo)]),
                    pass(Show, &[], &[Write::New(Picture)]),
                ],
                PlanError::Circle(vec![Thin, Materials]),
            ),
            (
                vec![
                    pass(Thin, &[], &[Write::New(Light)]),
                    Pass {
                        id: Show,
                        reads: vec![Read::Before(Light)],
                        writes: vec![Write::New(Picture)],
                    },
                ],
                PlanError::NothingBefore {
                    pass: Show,
                    target: Light,
                },
            ),
            (vec![none(Show), none(Show)], PlanError::Twice(Show)),
        ] {
            assert_eq!(Plan::of(&list, &[Picture]), Err(why));
        }
    }

    /// Each target that a pass of the real list reads, without the pass that writes it.
    #[test]
    fn a_pass_left_out_is_named_by_what_it_wrote() {
        for left_out in [
            PassId::Thin,
            PassId::Materials,
            PassId::Finish,
            PassId::Show,
        ] {
            let list: Vec<_> = (passes().into_iter())
                .filter(|pass| pass.id != left_out)
                .collect();
            let why = Plan::of(&list, &[Target::Picture]).expect_err("something reads it");
            let wrote = |target| {
                (passes().iter()).any(|pass| {
                    pass.id == left_out && pass.writes.iter().any(|w| w.target() == target)
                })
            };
            match why {
                PlanError::NoWriter { target, .. } => assert!(wrote(target)),
                PlanError::NotUnder { over, .. } => assert_eq!(over, left_out),
                other => panic!("{other}"),
            }
        }
    }
}
