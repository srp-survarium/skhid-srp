//! Compile only the three local entry points, at output creation.
//! The optional path fails closed when the system has no D3DCompiler.

use core::ffi::{CStr, c_void};
use core::ptr::{NonNull, null, null_mut};

use super::{Com, Device};
use crate::raw;

struct Library(NonNull<c_void>);

impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: the one reference obtained from LoadLibraryExW.
        unsafe { (raw::engine_free_library)(self.0.as_ptr()) };
    }
}

struct Compiler {
    _library: Library,
    compile: NonNull<c_void>,
}

impl Compiler {
    fn open() -> Option<Self> {
        // SAFETY: kernel32 is an import of the exe and alive for the process.
        let kernel = NonNull::new(unsafe { (raw::engine_get_module_handle_a)(c"kernel32.dll".as_ptr().cast()) })?;
        // SAFETY: this live module and a terminated export name.
        let load = NonNull::new(unsafe {
            (raw::engine_get_proc_address)(kernel.as_ptr(), c"LoadLibraryExW".as_ptr().cast())
        })?;
        // Only the system copy. Never search the working or game directory.
        let name = (*b"d3dcompiler_47.dll\0").map(u16::from);
        // SAFETY: kernel32's entry, terminated UTF-16, no file and LOAD_LIBRARY_SEARCH_SYSTEM32.
        let library = Library(NonNull::new(unsafe {
            raw::engine_load_library_ex_w(load, name.as_ptr(), null_mut(), 0x800)
        })?);
        // SAFETY: library stays loaded through the last compile and blob release.
        let compile = NonNull::new(unsafe {
            (raw::engine_get_proc_address)(library.0.as_ptr(), c"D3DCompile".as_ptr().cast())
        })?;
        Some(Self { _library: library, compile })
    }

    fn shader(&self, device: Device, entry: &CStr, profile: &CStr) -> Option<Com> {
        const SRC: &[u8] = include_bytes!("../hdr_output.hlsl");
        let mut data = null_mut();
        // SAFETY: D3DCompile on the live library. Counted source, NUL-terminated
        // entry and target, no defines, includes or error blob. /O3 and /Zpr.
        let result = unsafe {
            raw::engine_hdr_compile(self.compile, SRC.as_ptr().cast(), SRC.len() as u32, null(), null(), null_mut(),
                                    entry.as_ptr().cast(), profile.as_ptr().cast(), 0x8008, 0, &mut data, null_mut())
        };
        // SAFETY: the successful call above transfers exactly one reference.
        let blob = unsafe { Com::take(result, data) }?;
        // SAFETY: D3DCompile returned this ID3DBlob. Its storage is alive
        // until after CreateVertexShader or CreatePixelShader below.
        let code = unsafe { raw::engine_hdr_data(blob.ptr()) };
        // SAFETY: the length of the same blob.
        let bytes = unsafe { raw::engine_hdr_length(blob.ptr()) };
        if code.is_null() || bytes == 0 {
            return None;
        }
        let mut shader = null_mut();
        // SAFETY: device is the renderer's ID3D11Device. The compiled
        // program and size above match this stage. No class linkage.
        let made = unsafe {
            if profile == c"vs_4_0" {
                raw::engine_hdr_make_vs(device.ptr(), code, bytes, null_mut(), &mut shader)
            } else {
                raw::engine_hdr_make_ps(device.ptr(), code, bytes, null_mut(), &mut shader)
            }
        };
        // SAFETY: the successful call above transfers exactly one reference.
        unsafe { Com::take(made, shader) }
    }
}

/// No runtime compilation or allocation at a frame's draws.
pub(super) struct Programs {
    pub(super) vertex: Com,
    pub(super) scene: Com,
    pub(super) output: Com,
}

impl Programs {
    pub(super) fn build(device: Device) -> Option<Self> {
        let c = Compiler::open()?;
        Some(Self {
            vertex: c.shader(device, c"draw_screen", c"vs_4_0")?,
            scene: c.shader(device, c"scene", c"ps_4_0")?,
            output: c.shader(device, c"output_color", c"ps_4_0")?,
        })
    }
}
