//! Where an archive's file table lives (patch 379; README "The archives'
//! file tables are in the multithreaded arena").
//!
//! Every mounted archive (resources.db and each resources.db.patch_<n>)
//! keeps its whole file table for the run, its nodes used in place.
//! mount_archive_to_parent (0x43100) asks the mount's allocator, the
//! resources (unmanaged) arena's, for the table's bytes + 1 (0x431B2), then
//! reads the table and its signature into that block (0x432C2): the
//! signature's bytes past the block's end.
//!
//! [`ask`] has the mounter ask the multithreaded allocator instead, for all
//! the bytes it reads; its region's pages are reserved and committed from
//! the start, and the game leaves hundreds of MiB of them untaken. Nothing
//! else of the mount moves: its other blocks are still the mount's
//! allocator's. free_node_impl (0x4AEE0) frees a mount root's table with the
//! allocator it is given (the unmount's); [`free`] gives a table that lies
//! in the multithreaded region back to that arena, and leaves any other
//! (a sub-fat's, which mount_sub_fat 0x46D30 still takes from the mount's
//! allocator) to the allocator given.

use super::world::read;
use super::{Context, Reg};
use crate::raw;

/// The multithreaded arena's region: every block of its allocator lies in
/// it (ptmalloc3 takes its pages there alone, 0x10F8C0), no other arena's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Region {
    start: u32,
    bytes: u32,
}

impl Region {
    fn of_game() -> Region {
        let region = raw::image::mt_region();
        // SAFETY: the region's two words in the image's data, written once
        // when the arena is made (0xEB43D, 0xEB447), before any mount.
        unsafe { Region { start: read(region.start()), bytes: read(region.size()) } }
    }

    fn holds(self, block: u32) -> bool {
        block.checked_sub(self.start).is_some_and(|at| at < self.bytes)
    }
}

/// The bytes the mounter writes into its block: the table and its
/// signature (0x432C2), and never fewer than the table's + 1 it asked for.
fn read_into_block(table: u32, signature: u32) -> u32 {
    table.saturating_add(signature.max(1))
}

/// At `archive_mount.table_asked`: the table's block is asked of the
/// multithreaded allocator (ECX; the replayed `mov edx,[ecx]` takes its
/// vtable), for the bytes the mounter reads into it (EAX, one less: the
/// game's `inc eax` follows).
pub fn ask(ctx: &mut Context<'_>) {
    let table = ctx.reg(Reg::Eax);
    // SAFETY: the mounter's own question (0x432A7 asks it again before the
    // read): the function the engine installed at its start, no arguments.
    let signature = unsafe { raw::engine_archive_sign_size() };
    ctx.set_reg(Reg::Eax, read_into_block(table, signature) - 1);
    ctx.set_reg(Reg::Ecx, raw::image::mt_allocator().address());
}

/// At `free_node.table_freed`: a table (EAX) in the multithreaded region
/// goes back to that arena's allocator (EBX, which the function's shared
/// free calls); any other to the allocator the function was given.
pub fn free(ctx: &mut Context<'_>) {
    if Region::of_game().holds(ctx.reg(Reg::Eax)) {
        ctx.set_reg(Reg::Ebx, raw::image::mt_allocator().address());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_block_holds_the_table_and_its_signature() {
        assert_eq!(read_into_block(10_344_280, 0x100), 10_344_536);
        assert_eq!(read_into_block(0, 0), 1);
        assert_eq!(read_into_block(u32::MAX, 0x100), u32::MAX);
    }

    #[test]
    fn a_block_is_the_regions_from_its_start_to_its_end() {
        let region = Region { start: 0x0B90_0000, bytes: 1 << 30 };
        assert!(region.holds(0x0B90_0000) && region.holds(0x4B8F_FFFF));
        assert!(!region.holds(0x0B8F_FFFF) && !region.holds(0x4B90_0000) && !region.holds(0));
        assert!(!Region { start: 0, bytes: 0 }.holds(0));
    }
}
