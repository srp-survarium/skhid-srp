//! Skhid's movie host for the 0.26g client.
//!
//! Each view owns an independent tree, input focus, clock and class
//! storage. The UI can send only the published game callbacks.

// The mounted movies' reader is the integration tests', by this name.
#[cfg(test)]
extern crate self as skhid_ui;
#[cfg(test)]
#[path = "../tests/support/mod.rs"]
#[allow(dead_code, reason = "the movies only, no pictures of them")]
mod support;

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
pub mod events;
#[cfg(windows)]
mod ffi;
pub mod game;
mod input;
mod layers;
mod login;
mod movie;
mod native;
#[cfg(any(test, windows))]
mod port;
mod render;
mod replay;
mod screen;
mod stage;
#[cfg(windows)]
mod trace;
mod ui;
mod value;

pub use arguments::{Argument, Write};
pub use cursor::CursorAtlas;
pub use input::Input;
pub use layers::{Layer, Layers, ViewId};
pub use movie::Movie;
pub use render::{Effect, Frame, SceneBlend};
pub use replay::Request as ReplayRequest;
pub use screen::{Answer, Delivery, Query, Reply, Update};
pub use stage::{Callbacks, Connection, Control, ControlPoint, ElementTarget, Stage, Viewport};
pub use ui::{NodeView, PanelIcon, unhandled_errors};
pub use ui_abi::ElementAction;
pub use value::Value;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("native UI operation failed ({0:?})")]
    Control(ui_model::Fault),
    #[error("bad game movie: {0}")]
    Movie(&'static str),
    #[error("drawing the movie: {0}")]
    Render(#[from] ruffle_render::error::Error),
    #[error("invalid SWF: {0}")]
    Swf(#[from] swf::error::Error),
    #[error("reading the artwork: {0}")]
    Write(#[from] std::io::Error),
    #[error("movie failed to initialize its game interface")]
    Startup,
    #[error("movie unavailable during a nested call or after failure")]
    Unavailable,
    #[error("invalid movie path")]
    Path,
    #[error("invalid UI object or reference")]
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

impl From<ui_model::Fault> for Error {
    fn from(fault: ui_model::Fault) -> Self {
        Self::Control(fault)
    }
}
