// SPDX-License-Identifier: GPL-3.0-or-later
//! The way of the finished picture into a window, whose format is the window's.

use crate::bind::{Group, Reads};
use crate::library;
use crate::target::Target;

pub const VERTEX: &str = "whole";
pub const PIXEL: &str = "present";

pub fn group() -> Group {
    Group {
        index: 0,
        bindings: vec![Reads::Own(Target::Picture).binding()],
    }
}

pub fn source() -> String {
    let mut text = String::new();
    group().declare(&mut text);
    text + &library() + include_str!("../wgsl/present.wgsl")
}
