// SPDX-License-Identifier: GPL-3.0-or-later
//! The passes, as data. A pass says what it reads and what it writes, and nothing else of the frame knows about it:
//! [`Plan`](crate::Plan) works out the rest, and the pass's WGSL has a binding for what it reads and for no more.

use shaders::bind::Reads;
use shaders::target::Target;
use shaders::{ambient, decal, finish, present, show, sky, surface};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PassId {
    /// The still models in view: the depth, and what each pixel shows.
    Thin,
    /// Their materials, where the thin pass found them.
    Materials,
    /// What the map paints over those.
    Decals,
    /// The light that comes to them from all sides, over what they send out themselves.
    Ambient,
    /// The sky where nothing is, and the fog over the rest.
    Sky,
    /// Light into colours for a screen.
    Finish,
    /// One of the targets in place of that, for a shot that asks for one.
    Show,
    /// Stripes over what the picture lacks.
    Lacking,
    /// The picture as a host without a window gets it. A window has the same program in its own format.
    Present,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pass {
    pub id: PassId,
    pub reads: Vec<Read>,
    pub writes: Vec<Write>,
}

/// Of what the last pass that writes the target has left in it, but for [`Self::Before`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Read {
    /// By the pass's program, at the pixel's own place and nowhere else.
    Own(Target),
    /// By the pass's program, at any place.
    Whole(Target),
    /// At the pixel's own place, in a copy: what the pass that this one writes over has left there. No program can read a
    /// target while it is drawn into.
    Before(Target),
    /// By the depth test: a pixel is drawn where its depth is that of [`Target::Depth`].
    SameDepth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Write {
    /// The first to write it: the target is cleared before.
    New(Target),
    /// On top of what this pass has left there.
    Over(Target, PassId),
}

impl Read {
    pub fn target(self) -> Target {
        match self {
            Self::Own(target) | Self::Whole(target) | Self::Before(target) => target,
            Self::SameDepth => Target::Depth,
        }
    }

    /// How the pass's program has it. `None`: it does not.
    fn by_program(self) -> Option<Reads> {
        match self {
            Self::Own(target) | Self::Before(target) => Some(Reads::Own(target)),
            Self::Whole(target) => Some(Reads::Whole(target)),
            Self::SameDepth => None,
        }
    }
}

impl Write {
    pub fn target(self) -> Target {
        match self {
            Self::New(target) | Self::Over(target, _) => target,
        }
    }
}

pub(crate) fn by_program(reads: &[Read]) -> Vec<Reads> {
    reads.iter().filter_map(|read| read.by_program()).collect()
}

/// All passes that there are so far, in no order that matters.
pub fn passes() -> Vec<Pass> {
    let new = |pass: surface::Pass| pass.targets().iter().copied().map(Write::New);
    vec![
        Pass {
            id: PassId::Thin,
            reads: vec![],
            writes: new(surface::Pass::Thin)
                .chain([Write::New(Target::Depth)])
                .collect(),
        },
        Pass {
            id: PassId::Materials,
            reads: vec![Read::SameDepth],
            writes: new(surface::Pass::Materials).collect(),
        },
        Pass {
            id: PassId::Decals,
            reads: vec![
                Read::Whole(Target::Depth),
                Read::Own(Target::Surface),
                Read::Before(Target::Normal),
            ],
            writes: (decal::TARGETS.iter())
                .map(|target| Write::Over(*target, PassId::Materials))
                .collect(),
        },
        Pass {
            id: PassId::Ambient,
            reads: [
                Target::Depth,
                Target::Albedo,
                Target::Normal,
                Target::ParamsA,
                Target::ParamsB,
            ]
            .map(Read::Own)
            .to_vec(),
            writes: vec![Write::Over(ambient::TARGET, PassId::Materials)],
        },
        Pass {
            id: PassId::Sky,
            reads: vec![Read::Own(Target::Depth)],
            writes: vec![Write::Over(sky::TARGET, PassId::Ambient)],
        },
        Pass {
            id: PassId::Finish,
            reads: vec![Read::Own(Target::Light)],
            writes: vec![Write::New(finish::TARGET)],
        },
        Pass {
            id: PassId::Show,
            reads: [
                Target::Depth,
                Target::Surface,
                Target::Light,
                Target::Albedo,
                Target::Normal,
                Target::ParamsA,
                Target::ParamsB,
            ]
            .map(Read::Own)
            .to_vec(),
            writes: vec![Write::Over(show::TARGET, PassId::Finish)],
        },
        Pass {
            id: PassId::Lacking,
            reads: vec![Read::SameDepth],
            writes: (surface::Pass::Lacking.targets().iter())
                .map(|target| Write::Over(*target, PassId::Show))
                .collect(),
        },
        Pass {
            id: PassId::Present,
            reads: vec![Read::Whole(Target::Picture)],
            writes: vec![Write::New(present::TARGET)],
        },
    ]
}

#[cfg(test)]
mod tests {
    use naga::front::wgsl;
    use naga::valid::{Capabilities, ValidationFlags, Validator};
    use shaders::bind::Reads;
    use shaders::{ambient, decal, finish, present, show, sky};

    use super::{PassId, by_program, passes};

    #[test]
    fn a_program_has_what_its_pass_reads_and_no_more() {
        type Source = fn(&[Reads]) -> String;
        let programs: [(PassId, Source); 6] = [
            (PassId::Decals, decal::source),
            (PassId::Ambient, ambient::source),
            (PassId::Sky, sky::source),
            (PassId::Finish, finish::source),
            (PassId::Present, present::source),
            (PassId::Show, show::source),
        ];
        for (pass, source) in programs {
            let pass = (passes().into_iter()).find(|of| of.id == pass);
            let reads = by_program(&pass.expect("there is one").reads);
            let whole = source(&reads);
            let module =
                wgsl::parse_str(&whole).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&whole)));
            Validator::new(ValidationFlags::all(), Capabilities::CUBE_ARRAY_TEXTURES)
                .validate(&module)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&whole)));

            for left_out in &reads {
                let others: Vec<_> = (reads.iter().copied())
                    .filter(|read| read != left_out)
                    .collect();
                let why = wgsl::parse_str(&source(&others)).expect_err("a program reads it");
                let (Reads::Own(target) | Reads::Whole(target)) = left_out;
                assert!(why.message().contains(target.name()), "{}", why.message());
            }
        }
    }
}
