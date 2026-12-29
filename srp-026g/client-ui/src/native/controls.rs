//! Controls as plain structs. Each owns the handles of its skin, a clip of
//! the movie's art, and its state. The screen tells it what happened and
//! is told what that means. None of them knows the others, the focus or
//! the game.
#![forbid(unsafe_code)]

mod button;
mod check_box;
mod confirm;
mod dialogs;
mod repeat;
mod scroll_text;
mod skin;
mod text_input;

pub(super) use button::{Button, Event, Happened};
pub(super) use check_box::CheckBox;
pub(super) use confirm::{Confirm, ConfirmArt, ConfirmWords};
pub(super) use dialogs::{Body, DialogId, Dialogs};
pub(super) use scroll_text::{Grip, ScrollText};
pub(super) use skin::{Keep, Skin};
pub(super) use text_input::{Heard, TextInput, Typing};
