//! Patch 277: a static vertex or index buffer's bytes go into the render's
//! geometry pool with one UpdateSubresource of the chunk's range
//! (`vostok::memory::upload_range`).
//!
//! The pool's chunks are D3D11 buffers of 4 MiB (vertices) and 1 MiB
//! (indices). To put a buffer's bytes in its range, the game copied the
//! whole chunk into the pool's staging buffer, mapped it for writing, which
//! waits until the GPU has done everything queued before, wrote the bytes
//! and copied the whole chunk back (hw_buffer_pool_chunk::allocate_range
//! 0x3D3D60). A model's surfaces make two or three such buffers each: in a
//! replay's match load 3 138 of them waited 878 ms, two thirds of
//! render_model_cook::finish_model_creation's time, and a player who joins
//! a match brings his whole kit's models. The chunk then holds the same
//! bytes; drawn the same.

#![forbid(unsafe_code)]

use crate::vostok::memory::upload_range;
use crate::vostok::{Context, Flow, PoolUploadOnCommitExit};

pub fn on_commit(ctx: &mut Context<'_>) -> Flow<PoolUploadOnCommitExit> {
    if upload_range(ctx) { Flow::Exit(PoolUploadOnCommitExit::Written) } else { Flow::Continue }
}
