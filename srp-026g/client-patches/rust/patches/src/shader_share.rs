//! Patch 419: a vertex or pixel shader asked for under one name, whose DXBC
//! a live shader of the same family was made from under another, is that
//! shader (`renderer-026g.md` section 12, "What a session creates").
//!
//! The game keeps one hardware shader (res_xs_hw: the device's object and
//! what the DXBC's reflection binds, 5D1Ch bytes of the render arena) for
//! each family name and masked configuration, which is one for each file of
//! `shaders/sm_4_0`. Two thirds of those files hold the DXBC of another file
//! of their family (macros in the family's mask that change nothing in it:
//! `LOD_INDEX` and `WIND_MOTION` of `gbuffer_pass.ps`), so names that differ
//! in those alone made a shader each from one program.
//!
//! After it is made a hardware shader is written in one place only: the samplers'
//! registration (register_samplers 0x157730, on to 0x3BBA10 and 0x3DB470) stores
//! in each of its sampler slots the registered sampler of the slot's own name
//! (0x3DB4A9), which is the same for every name that shares the program. A pass
//! copies what it binds out of the shader (effect_compiler::begin_pass
//! 0x3DA1EE..0x3DA2B0), and the game itself gives one to every pass that names it.
//! So [`Table`] keeps each live shader with the [`Program`] it was made from:
//!
//! - create_xs_hw_impl about to make one (`on_*_request`): a kept shader of
//!   the same program is returned as a registered one is. Its name's own
//!   place in the registry stays empty, so the next request for the name
//!   comes here again;
//! - once it made one (`on_*_created`): kept;
//! - its destructor (`on_*_destroyed`): no longer kept.
//!
//! The shader's references are the game's own count (the passes that hold
//! it, whatever name each asked for): its destructor runs when the last one
//! lets go, and only release_impl calls it. The registry and the counts are
//! the render's with no lock of their own; the table is a [`Lock`] all the
//! same.
//! Drawn the same: a shared shader is the device's object for the same
//! bytes, with the same reflection, under the same family name.

#![forbid(unsafe_code)]

use crate::vostok::collection::BoundedVec;
use crate::vostok::shaders::{created, destroyed, Program, Request, Shader, Stage};
use crate::vostok::{Context, Flow, Lock, NoExit, ShaderShareOnPixelRequestExit, ShaderShareOnVertexRequestExit, Thread};

/// Shaders kept at most; past it a new one is not shared (counted). A match
/// held about 1,300 shaders, every name its own, on 2026-12-01.
const TRACKED: usize = 2048;

static TABLE: Lock<Table> = Lock::new(Table::new());

struct Kept {
    program: Program,
    shader: Shader,
}

/// A stage's shaders, for the memory profile (patch 127).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shared {
    /// Shaders kept now.
    pub kept: u32,
    /// Requests since the start that a kept shader answered: each a shader
    /// the game would have made.
    pub requests: u32,
}

/// What the table holds and did, for the memory profile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sharing {
    pub vertex: Shared,
    pub pixel: Shared,
    /// New shaders not kept, the table full.
    pub refused: u32,
}

impl Sharing {
    fn of(&mut self, stage: Stage) -> &mut Shared {
        match stage {
            Stage::Vertex => &mut self.vertex,
            Stage::Pixel => &mut self.pixel,
        }
    }
}

struct Table {
    kept: BoundedVec<Kept, TRACKED>,
    sharing: Sharing,
}

impl Table {
    const fn new() -> Table {
        let none = Shared { kept: 0, requests: 0 };
        Table { kept: BoundedVec::new(), sharing: Sharing { vertex: none, pixel: none, refused: 0 } }
    }

    /// The live shader made from `program`, for a request it answers.
    fn share(&mut self, program: Program) -> Option<Shader> {
        let shader = self.kept.iter().find(|kept| kept.program == program)?.shader;
        self.sharing.of(program.stage()).requests += 1;
        Some(shader)
    }

    /// The game made `shader` from `program`: no kept shader had it.
    fn keep(&mut self, program: Program, shader: Shader) {
        if self.kept.iter().any(|kept| kept.program == program) {
            return;
        }
        match self.kept.push(Kept { program, shader }) {
            Ok(_) => self.sharing.of(program.stage()).kept += 1,
            Err(_) => self.sharing.refused += 1,
        }
    }

    /// `shader`'s destructor runs.
    fn forget(&mut self, shader: Shader) {
        let Some(at) = self.kept.iter().position(|kept| kept.shader == shader) else { return };
        if let Some(kept) = self.kept.swap_remove(at) {
            self.sharing.of(kept.program.stage()).kept -= 1;
        }
    }
}

/// The table as it is now.
pub fn sharing(thread: &Thread) -> Sharing {
    TABLE.with(thread, |table| table.sharing)
}

/// Whether the request is answered with a kept shader.
fn request(ctx: &mut Context<'_>, stage: Stage) -> bool {
    let Some(request) = Request::at(ctx, stage) else { return false };
    let program = request.program();
    let Some(shader) = TABLE.with(ctx.thread(), |table| table.share(program)) else { return false };
    request.answer(ctx, shader);
    true
}

fn keep(ctx: &Context<'_>, stage: Stage) -> Flow<NoExit> {
    if let Some((shader, program)) = created(ctx, stage) {
        TABLE.with(ctx.thread(), |table| table.keep(program, shader));
    }
    Flow::Continue
}

fn forget(ctx: &Context<'_>, stage: Stage) -> Flow<NoExit> {
    if let Some(shader) = destroyed(ctx, stage) {
        TABLE.with(ctx.thread(), |table| table.forget(shader));
    }
    Flow::Continue
}

pub fn on_vertex_request(ctx: &mut Context<'_>) -> Flow<ShaderShareOnVertexRequestExit> {
    if request(ctx, Stage::Vertex) { Flow::Exit(ShaderShareOnVertexRequestExit::Shared) } else { Flow::Continue }
}

pub fn on_pixel_request(ctx: &mut Context<'_>) -> Flow<ShaderShareOnPixelRequestExit> {
    if request(ctx, Stage::Pixel) { Flow::Exit(ShaderShareOnPixelRequestExit::Shared) } else { Flow::Continue }
}

pub fn on_vertex_created(ctx: &mut Context<'_>) -> Flow<NoExit> {
    keep(ctx, Stage::Vertex)
}

pub fn on_pixel_created(ctx: &mut Context<'_>) -> Flow<NoExit> {
    keep(ctx, Stage::Pixel)
}

pub fn on_vertex_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    forget(ctx, Stage::Vertex)
}

pub fn on_pixel_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    forget(ctx, Stage::Pixel)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(code: u32) -> Program {
        Program::made_up(Stage::Pixel, 1, code)
    }

    #[test]
    fn a_program_gets_its_live_shader_until_that_ones_destructor() {
        let mut table = Box::new(Table::new());
        let (first, second) = (Shader::made_up(0x1000), Shader::made_up(0x2000));
        assert_eq!(table.share(program(7)), None);
        table.keep(program(7), first);
        assert_eq!(table.share(program(7)), Some(first));
        assert_eq!(table.share(program(7)), Some(first));
        assert_eq!(table.sharing.pixel, Shared { kept: 1, requests: 2 });
        table.forget(first);
        assert_eq!(table.share(program(7)), None);
        // made again, at another place: that one is the program's shader now
        table.keep(program(7), second);
        assert_eq!(table.share(program(7)), Some(second));
        assert_eq!(table.sharing, Sharing { vertex: Shared::default(), pixel: Shared { kept: 1, requests: 3 }, refused: 0 });
    }

    #[test]
    fn another_stage_family_or_code_is_another_program() {
        let mut table = Box::new(Table::new());
        table.keep(program(7), Shader::made_up(0x1000));
        assert_eq!(table.share(program(8)), None);
        assert_eq!(table.share(Program::made_up(Stage::Pixel, 2, 7)), None);
        assert_eq!(table.share(Program::made_up(Stage::Vertex, 1, 7)), None);
        table.keep(Program::made_up(Stage::Vertex, 1, 7), Shader::made_up(0x2000));
        assert_eq!(table.share(Program::made_up(Stage::Vertex, 1, 7)), Some(Shader::made_up(0x2000)));
        assert_eq!(table.sharing.vertex, Shared { kept: 1, requests: 1 });
        assert_eq!(table.sharing.pixel, Shared { kept: 1, requests: 0 });
    }

    #[test]
    fn a_second_creation_neither_replaces_the_first_shader_nor_outlives_it_in_the_table() {
        let mut table = Box::new(Table::new());
        let first = Shader::made_up(0x1000);
        let other = Shader::made_up(0x2000);
        for (dying, remaining) in [(other, first), (first, other)] {
            table.keep(program(7), first);
            table.keep(program(7), other);
            assert_eq!(table.sharing.pixel.kept, 1);
            assert_eq!(table.share(program(7)), Some(first));
            table.forget(dying);
            assert_eq!(table.share(program(7)), (remaining == first).then_some(first));
            table.forget(remaining);
            assert_eq!(table.share(program(7)), None);
            assert_eq!(table.sharing.pixel.kept, 0);
        }
        assert_eq!(table.sharing.pixel.requests, 3);
    }

    #[test]
    fn a_full_table_shares_what_it_has_and_counts_the_rest() {
        let mut table = Box::new(Table::new());
        for at in 0..TRACKED as u32 {
            table.keep(program(at), Shader::made_up(0x1000 + at));
        }
        let late = Shader::made_up(0xF000_0000);
        // A duplicate is ignored even when the table is full.
        table.keep(program(5), late);
        assert_eq!(table.sharing.refused, 0);
        table.forget(late);
        table.keep(program(u32::MAX), late);
        assert_eq!(table.sharing.refused, 1);
        assert_eq!(table.share(program(u32::MAX)), None);
        assert_eq!(table.share(program(5)), Some(Shader::made_up(0x1005)));
        // a shader not kept dies: nothing of the table's
        table.forget(late);
        assert_eq!(table.sharing.pixel.kept, TRACKED as u32);
        // a geometry shader's destructor is the pixel shaders': not kept either
        table.forget(Shader::made_up(0xE000_0000));
        assert_eq!(table.sharing.pixel.kept, TRACKED as u32);
        // A destructor frees one slot. The next shader may use the
        // same address for another stage, and the moved entry stays live.
        let reused = Shader::made_up(0x1005);
        let vertex = Program::made_up(Stage::Vertex, 1, 5);
        table.forget(reused);
        table.keep(vertex, reused);
        assert_eq!(table.share(program(5)), None);
        assert_eq!(table.share(vertex), Some(reused));
        let end = TRACKED as u32 - 1;
        assert_eq!(table.share(program(end)), Some(Shader::made_up(0x1000 + end)));
        assert_eq!(table.sharing.vertex, Shared { kept: 1, requests: 1 });
        assert_eq!(table.sharing.pixel, Shared { kept: end, requests: 2 });
        assert_eq!(table.sharing.refused, 1);
    }

    /// The render's side of a shader: its references (the passes that hold
    /// it), counted as the game counts them.
    struct Live {
        shader: Shader,
        program: Program,
        references: u32,
    }

    #[test]
    fn a_shared_shader_is_alive_made_from_the_program_and_dies_with_its_last_holder() {
        let mut table = Box::new(Table::new());
        let (mut live, mut freed): (Vec<Live>, Vec<Shader>) = (Vec::new(), Vec::new());
        let mut seed = 0x2545_F491u32;
        let mut random = move |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize % below
        };
        let (mut made, mut shared) = (0u32, 0u32);
        for _ in 0..40_000 {
            if live.is_empty() || random(5) < 3 {
                // a pass asks for one of 3000 programs under a name of its
                // own (never registered: every request comes to the table);
                // more programs than the table keeps, so it is full a while
                let which = random(3000) as u32;
                let stage = if which.is_multiple_of(4) { Stage::Vertex } else { Stage::Pixel };
                let program = Program::made_up(stage, which % 7, which);
                match table.share(program) {
                    Some(shader) => {
                        let held = live.iter_mut().find(|held| held.shader == shader).expect("a shared shader is alive");
                        assert_eq!(held.program, program);
                        held.references += 1;
                        shared += 1;
                    }
                    None => {
                        // an address no live shader has: a freed one's comes back first
                        let shader = freed.pop().unwrap_or_else(|| Shader::made_up((made + 1) * 0x5D20));
                        table.keep(program, shader);
                        live.push(Live { shader, program, references: 1 });
                        made += 1;
                    }
                }
            } else {
                // a pass lets go of its shader; the last one's destroys it
                let at = random(live.len());
                live[at].references -= 1;
                if live[at].references == 0 {
                    let shader = live.swap_remove(at).shader;
                    table.forget(shader);
                    freed.push(shader);
                }
            }
        }
        let kept = table.sharing.vertex.kept + table.sharing.pixel.kept;
        assert_eq!(kept as usize, table.kept.len());
        assert!(table.kept.iter().all(|kept| live.iter().any(|held| held.shader == kept.shader && held.program == kept.program)));
        assert_eq!(table.sharing.vertex.requests + table.sharing.pixel.requests, shared);
        assert!(shared > 0 && made > 0 && table.sharing.refused > 0, "shared, made and full a while");
    }
}
