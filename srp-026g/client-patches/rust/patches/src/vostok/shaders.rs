//! Hardware shaders as resource_manager::create_xs_hw_impl makes them
//! (patch 419, `renderer-026g.md` section 12, "What a session creates"):
//! what one is made of ([`Program`]), the three places of its life
//! ([`Request`], [`created`], [`destroyed`]) and the shader itself as an id
//! ([`Shader`]). Every field is fields_026g.tsv's, every site
//! sites_026g.tsv's.

use core::num::NonZeroU32;

use super::memory::murmur3_x86_128;
use super::ui::c_string;
use super::world::read;
use super::{Context, Reg};
use crate::raw;

/// The stages whose shaders are shared: a session makes one geometry shader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Vertex,
    Pixel,
}

/// What a hardware shader is made from, as far as another can be told the
/// same: its stage, its family's name (64 bits of its hash) and its DXBC (128
/// bits of its hash, its length in them: the bytes are the file's, gone after
/// the creation). Everything the game keeps in the shader comes from these:
/// the device's object and the DXBC's reflection, bound by the names in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Program {
    stage: Stage,
    family: [u32; 2],
    code: [u32; 4],
}

/// A family's name at most (the binaries' key keeps it in 104h bytes, 0x3BB933).
const NAME_LIMIT: usize = 0x104;

impl Program {
    pub fn stage(&self) -> Stage {
        self.stage
    }

    #[cfg(test)]
    pub fn made_up(stage: Stage, family: u32, code: u32) -> Program {
        Program { stage, family: [family, 0], code: [code, 0, 0, 0] }
    }
}

/// A hardware shader of the game's (a res_xs_hw), as an id: compared, and
/// given to the game again, never read through. Made from a live one alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shader(NonZeroU32);

impl Shader {
    #[cfg(test)]
    pub fn made_up(id: u32) -> Shader {
        Shader(NonZeroU32::new(id).expect("an id"))
    }
}

/// # Safety
/// `source` is an effect's binary, alive (its file's bytes with it).
unsafe fn program(stage: Stage, source: raw::BinaryShaderSource) -> Option<Program> {
    unsafe {
        // the bytes create_xs_hw_impl copies into the blob (0x3C3586..0x3C3634)
        let code = match source.code() {
            code if code.is_null() => source.other_code(),
            code => code,
        };
        let bytes = read(source.code_bytes());
        if code.is_null() || bytes == 0 {
            return None;
        }
        let name = c_string(source.name()?.text(), NAME_LIMIT)?.to_bytes();
        let [family, more, ..] = murmur3_x86_128(name, 0);
        Some(Program { stage, family: [family, more], code: murmur3_x86_128(core::slice::from_raw_parts(code, bytes as usize), 0) })
    }
}

/// create_xs_hw_impl is about to make a shader (`shader_share.<stage>_request`):
/// none is registered under its name and configuration, and its binary is
/// found.
pub struct Request {
    program: Program,
}

impl Request {
    pub fn at(ctx: &Context<'_>, stage: Stage) -> Option<Request> {
        // SAFETY: the context is the stage's request site's: EDI the node of
        // the effect's binaries the function found, which its caller
        // (effect_cook::on_binary_shaders) holds for the call.
        unsafe {
            let node = match stage {
                Stage::Vertex => raw::site::shader_share_vertex_request::source(ctx),
                Stage::Pixel => raw::site::shader_share_pixel_request::source(ctx),
            }?;
            Some(Request { program: program(stage, node.source()?)? })
        }
    }

    pub fn program(&self) -> Program {
        self.program
    }

    /// Answers the request with `shader`, a live one made from the same
    /// program: the function returns it as it returns a registered one
    /// (its caller takes a reference). The handler then takes its `shared`
    /// exit.
    pub fn answer(&self, ctx: &mut Context<'_>, shader: Shader) {
        ctx.set_reg(Reg::Ebp, shader.0.get());
    }
}

/// The shader create_xs_hw_impl has just made, and what from
/// (`shader_share.<stage>_created`); none when the device made no shader.
pub fn created(ctx: &Context<'_>, stage: Stage) -> Option<(Shader, Program)> {
    // SAFETY: the context is the stage's created site's: EBP the new
    // res_xs_hw, ESP the function's frame with the node its binary came from,
    // both alive for the call.
    unsafe {
        let (address, device_shader, frame) = match stage {
            Stage::Vertex => {
                let shader = raw::site::shader_share_vertex_created::shader(ctx)?;
                (shader.address(), read(shader.shader()), raw::site::shader_share_vertex_created::frame(ctx)?)
            }
            Stage::Pixel => {
                let shader = raw::site::shader_share_pixel_created::shader(ctx)?;
                (shader.address(), read(shader.shader()), raw::site::shader_share_pixel_created::frame(ctx)?)
            }
        };
        if device_shader == 0 {
            return None;
        }
        Some((Shader(NonZeroU32::new(address)?), program(stage, frame.source()?.source()?)?))
    }
}

/// The pixel shader create_xs_hw_impl has just made (`shader_share.pixel_created`): `with` gets its family's name
/// and its program's bytes (the DXBC the device was given).
pub fn created_pixel_code<R>(ctx: &Context<'_>, with: impl FnOnce(&[u8], &[u8]) -> R) -> Option<R> {
    // SAFETY: as `created`: the function's frame holds the node its binary came from, alive for the call with its
    // file's bytes; the name is a shared string the binary holds.
    unsafe {
        let source = raw::site::shader_share_pixel_created::frame(ctx)?.source()?.source()?;
        let code = match source.code() {
            code if code.is_null() => source.other_code(),
            code => code,
        };
        let bytes = read(source.code_bytes());
        if code.is_null() || bytes == 0 {
            return None;
        }
        let name = c_string(source.name()?.text(), NAME_LIMIT)?.to_bytes();
        Some(with(name, core::slice::from_raw_parts(code, bytes as usize)))
    }
}

/// The shader whose destructor starts (`shader_share.<stage>_destroyed`;
/// the pixel stage's is the geometry shaders' too).
pub fn destroyed(ctx: &Context<'_>, stage: Stage) -> Option<Shader> {
    // SAFETY: the context is the stage's destroyed site's: EAX the res_xs_hw.
    let address = unsafe {
        match stage {
            Stage::Vertex => raw::site::shader_share_vertex_destroyed::shader(ctx)?.address(),
            Stage::Pixel => raw::site::shader_share_pixel_destroyed::shader(ctx)?.address(),
        }
    };
    NonZeroU32::new(address).map(Shader)
}

/// At shader_model.loaded the cook still holds the managed file. It has
/// skipped the include records and is about to store EAX and ECX together
/// in binary_shader_source. A selection borrows the same file and owns no
/// storage. A failed selection leaves both the registers and file alone.
pub fn select_on_level_eleven(ctx: &mut Context<'_>, select: fn(&[u8]) -> Option<core::ops::Range<usize>>) {
    // SAFETY: the render device slot is global. Its feature level is
    // immutable after creation. A cook without a device gets the base.
    let level = unsafe { raw::image::device_global().device().map(|d| read(d.feature_level())) };
    if !level.is_some_and(|level| level >= 0xb000) {
        return;
    }
    // SAFETY: at this site ESP holds the file view returned at 0x3DCA64.
    let Some(frame) = (unsafe { raw::site::shader_model_loaded::frame(ctx) }) else { return };
    // SAFETY: the view's two words are live throughout the callback.
    let file = unsafe { frame.file() };
    // SAFETY: the second word is the managed file's size.
    let size = unsafe { read(frame.size()) } as usize;
    let length = ctx.reg(Reg::Ecx) as usize;
    if file.is_null() || size > isize::MAX as usize || length > size {
        return;
    }
    let code = file.wrapping_add(size - length);
    if code as usize != ctx.reg(Reg::Eax) as usize {
        return;
    }
    // SAFETY: file is the managed byte allocation of size bytes pinned
    // by the cook. length <= size, so this is a suffix of that allocation.
    let bytes = unsafe { core::slice::from_raw_parts(code, length) };
    if let Some(program) = select(bytes).and_then(|which| bytes.get(which)).filter(|p| !p.is_empty()) {
        ctx.set_reg(Reg::Eax, program.as_ptr() as usize as u32);
        ctx.set_reg(Reg::Ecx, program.len() as u32);
    }
}
