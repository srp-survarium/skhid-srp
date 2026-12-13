//! Patch 390: everything the game kept in `<Documents>\survarium` is in
//! `<game>\user` (vostok::user_folder): the engine's one function that names
//! its user folder answers that, and the process that makes the folder moves
//! the settings of Documents into it.

#![forbid(unsafe_code)]

use crate::vostok::log::{self, Piece};
use crate::vostok::user_folder::{self, Decided};
use crate::vostok::{Context, Flow, NoExit, UserFolderOnGetExit};

pub fn on_process_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Decided::Made { moved } = user_folder::decide(ctx.thread()) {
        log::line(&[Piece::Text("user_folder: game\\user made, settings moved from Documents: "),
                    Piece::Dec(moved)]);
    }
    Flow::Continue
}

pub fn on_get(ctx: &mut Context<'_>) -> Flow<UserFolderOnGetExit> {
    user_folder::answer(ctx);
    Flow::Exit(UserFolderOnGetExit::Done)
}
