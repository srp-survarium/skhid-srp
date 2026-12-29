//! Skhid's movie host for the 0.26g client.
//!
//! Each movie view gets an independent stage, input focus, clock and AVM2
//! domain, even when two views load the same cursor. The only application
//! services exposed to the movie are its ExternalInterface callbacks.

mod arguments;
mod callbacks;
#[cfg(windows)]
mod clipboard;
mod cursor;
#[cfg(windows)]
mod d3d11;
mod desktop;
#[cfg(any(test, windows))]
mod difference;
mod embedded;
#[cfg(windows)]
mod ffi;
pub mod game;
mod input;
mod layers;
mod login;
mod movie;
#[cfg(any(test, windows))]
mod port;
mod render;
mod replay;
mod screen;
mod stage;
#[cfg(windows)]
mod trace;
mod ui;

pub use arguments::{Argument, Write};
pub use cursor::CursorAtlas;
pub use input::Input;
pub use layers::{Layer, Layers, ViewId};
pub use movie::Movie;
pub use render::{Effect, Frame, SceneBlend};
pub use replay::Request as ReplayRequest;
pub use ruffle_core::{events, external::Value};
pub use screen::lobby::run_worker;
pub use screen::{Answer, Delivery, Query, Reply, Update};
pub use stage::{Callbacks, Connection, Control, ControlPoint, ElementTarget, Stage, Viewport};
pub use ui_abi::ElementAction;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("bad game movie: {0}")]
    Movie(&'static str),
    #[error("drawing the movie: {0}")]
    Render(#[from] ruffle_render::error::Error),
    #[error("invalid SWF: {0}")]
    Swf(#[from] ruffle_core::swf::error::Error),
    #[error("writing the AVM2 interface: {0}")]
    Write(#[from] std::io::Error),
    #[error("movie failed to initialize its game interface")]
    Startup,
    #[error("movie unavailable during a nested call or after failure")]
    Unavailable,
    #[error("invalid movie path")]
    Path,
    #[error("invalid script object or reference")]
    UnknownObject,
    #[error("invalid array argument")]
    UnknownArray,
    #[error("member write without a known object")]
    UnknownMemberTarget,
    #[error("named member on an array")]
    ArrayMember,
    #[error("array write without a known array")]
    UnknownArrayTarget,
    #[error("cyclic or deeply nested arguments")]
    Nesting,
    #[error("the movie rejected this operation")]
    Rejected,
    #[error("insufficient memory for the movie")]
    Memory,
}

pub type Result<T> = std::result::Result<T, Error>;
