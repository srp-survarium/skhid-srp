//! Patch 631. Opt in at startup only. A preview keeps the game's movie
//! live for fallback. Independent players own their view from creation.
#![forbid(unsafe_code)]

use crate::vostok::{
    Context, Flow, NoExit, RustUiOnCreateExit, RustUiOnInputExit, RustUiOnPresentExit,
    RustUiOnRetireExternalExit, RustUiOnRetireFunctionExit, RustUiOnSystemExit, RustUiOnFactoryExit,
    RustUiOnTextureManagerExit, RustUiOnRendererExit, RustUiOnBindOutputExit, RustUiOnUnbindOutputExit,
    RustUiOnChatStorageExit, RustUiOnMoveStorageExit, RustUiOnSettingStorageExit, RustUiOnExternalStorageExit,
    rust_ui::{self as movies, exclusive::{self, Storage}},
};

pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::start(ctx);
    Flow::Continue
}

pub fn on_open(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::open(ctx);
    Flow::Continue
}

pub fn on_login_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::login_tick(ctx);
    Flow::Continue
}

pub fn on_create(ctx: &mut Context<'_>) -> Flow<RustUiOnCreateExit> {
    match movies::create(ctx) {
        Some(movies::Created) => Flow::Exit(RustUiOnCreateExit::Created),
        None => Flow::Continue,
    }
}

pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::close(ctx);
    Flow::Continue
}

pub fn on_retire_external(ctx: &mut Context<'_>) -> Flow<RustUiOnRetireExternalExit> {
    match movies::retire(ctx, movies::Callback::External) {
        Some(movies::Destroyed) => Flow::Exit(RustUiOnRetireExternalExit::Destroyed),
        None => Flow::Continue,
    }
}

pub fn on_retire_function(ctx: &mut Context<'_>) -> Flow<RustUiOnRetireFunctionExit> {
    match movies::retire(ctx, movies::Callback::Function) {
        Some(movies::Destroyed) => Flow::Exit(RustUiOnRetireFunctionExit::Destroyed),
        None => Flow::Continue,
    }
}

pub fn on_move(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::moved(ctx);
    Flow::Continue
}

pub fn on_login_cursor(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::select(ctx, movies::Menu::Login);
    Flow::Continue
}

pub fn on_lobby_cursor(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::select(ctx, movies::Menu::Lobby);
    Flow::Continue
}

pub fn on_present(ctx: &mut Context<'_>) -> Flow<RustUiOnPresentExit> {
    match movies::present(ctx) {
        Some(movies::Drawn) => Flow::Exit(RustUiOnPresentExit::Drawn),
        None => Flow::Continue,
    }
}

pub fn on_viewport(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::viewport(ctx);
    Flow::Continue
}

pub fn on_advance(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::advance(ctx);
    Flow::Continue
}

pub fn on_input(ctx: &mut Context<'_>) -> Flow<RustUiOnInputExit> {
    match movies::input(ctx) {
        Some(movies::Handled) => Flow::Exit(RustUiOnInputExit::Handled),
        None => Flow::Continue,
    }
}

pub fn on_restart(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::restart(ctx);
    Flow::Continue
}

pub fn on_invoke(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::invoke(ctx);
    Flow::Continue
}

pub fn on_set(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::set(ctx);
    Flow::Continue
}

pub fn on_created(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::created(ctx);
    Flow::Continue
}

pub fn on_member(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::member(ctx);
    Flow::Continue
}

pub fn on_element(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::element(ctx);
    Flow::Continue
}

pub fn on_append(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::append(ctx);
    Flow::Continue
}

pub fn on_after(ctx: &mut Context<'_>) -> Flow<NoExit> {
    movies::after(ctx);
    Flow::Continue
}

// These sites are present only after an exclusive startup. Viewport
// dimensions and the game's normal draw order still come from the game.
pub fn on_system(_: &mut Context<'_>) -> Flow<RustUiOnSystemExit> {
    Flow::Exit(RustUiOnSystemExit::Done)
}

pub fn on_factory(ctx: &mut Context<'_>) -> Flow<RustUiOnFactoryExit> {
    exclusive::factory(ctx);
    Flow::Exit(RustUiOnFactoryExit::Done)
}

pub fn on_texture_manager(_: &mut Context<'_>) -> Flow<RustUiOnTextureManagerExit> {
    Flow::Exit(RustUiOnTextureManagerExit::Ready)
}

pub fn on_renderer(ctx: &mut Context<'_>) -> Flow<RustUiOnRendererExit> {
    exclusive::renderer(ctx);
    Flow::Exit(RustUiOnRendererExit::Done)
}

pub fn on_bind_output(_: &mut Context<'_>) -> Flow<RustUiOnBindOutputExit> {
    Flow::Exit(RustUiOnBindOutputExit::Done)
}

pub fn on_unbind_output(_: &mut Context<'_>) -> Flow<RustUiOnUnbindOutputExit> {
    Flow::Exit(RustUiOnUnbindOutputExit::Done)
}

pub fn on_chat_storage(ctx: &mut Context<'_>) -> Flow<RustUiOnChatStorageExit> {
    exclusive::allocate(ctx, Storage::Chat);
    Flow::Exit(RustUiOnChatStorageExit::Allocated)
}

pub fn on_move_storage(ctx: &mut Context<'_>) -> Flow<RustUiOnMoveStorageExit> {
    exclusive::allocate(ctx, Storage::Move);
    Flow::Exit(RustUiOnMoveStorageExit::Allocated)
}

pub fn on_setting_storage(ctx: &mut Context<'_>) -> Flow<RustUiOnSettingStorageExit> {
    exclusive::allocate(ctx, Storage::Setting);
    Flow::Exit(RustUiOnSettingStorageExit::Allocated)
}

pub fn on_external_storage(ctx: &mut Context<'_>) -> Flow<RustUiOnExternalStorageExit> {
    exclusive::allocate(ctx, Storage::External);
    Flow::Exit(RustUiOnExternalStorageExit::Allocated)
}
