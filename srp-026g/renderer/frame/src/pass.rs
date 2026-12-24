// SPDX-License-Identifier: GPL-3.0-or-later
//! The passes, as data. A pass says what it reads and what it writes, and nothing else of the frame knows about it:
//! [`Plan`](crate::Plan) works out the rest, and the pass's WGSL has a binding for what it reads and for no more.

use shaders::surface;
use shaders::target::Target;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PassId {
    /// The still models in view: the depth, and what each pixel shows.
    Thin,
    /// Their materials, where the thin pass found them.
    Materials,
    /// One of the targets as a picture.
    Show,
    /// Stripes over what the picture lacks.
    Lacking,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pass {
    pub id: PassId,
    pub reads: Vec<Read>,
    pub writes: Vec<Write>,
}

/// Of what the last pass that writes the target has left in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Read {
    /// By the pass's program, at the pixel's own place and nowhere else.
    Own(Target),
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
            Self::Own(target) => target,
            Self::SameDepth => Target::Depth,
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

impl Pass {
    /// The targets that its program reads, in the order of their bindings.
    pub fn own(&self) -> Vec<Target> {
        let own = self.reads.iter().filter_map(|read| match read {
            Read::Own(target) => Some(*target),
            Read::SameDepth => None,
        });
        own.collect()
    }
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
            writes: vec![Write::New(Target::Picture)],
        },
        Pass {
            id: PassId::Lacking,
            reads: vec![Read::SameDepth],
            writes: (surface::Pass::Lacking.targets().iter())
                .map(|target| Write::Over(*target, PassId::Show))
                .collect(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use naga::front::wgsl;
    use naga::valid::{Capabilities, ValidationFlags, Validator};
    use shaders::show;

    use super::{PassId, passes};

    #[test]
    fn a_program_has_what_its_pass_reads_and_no_more() {
        let reads = (passes().into_iter())
            .find(|pass| pass.id == PassId::Show)
            .expect("there is one")
            .own();
        let source = show::source(&reads);
        let module =
            wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        Validator::new(ValidationFlags::all(), Capabilities::empty())
            .validate(&module)
            .expect("WebGPU takes it");

        for left_out in &reads {
            let others: Vec<_> = (reads.iter().copied())
                .filter(|read| read != left_out)
                .collect();
            let why = wgsl::parse_str(&show::source(&others)).expect_err("a program reads it");
            let named = format!("own_{}", left_out.name());
            assert!(why.message().contains(&named), "{}", why.message());
        }
    }
}
