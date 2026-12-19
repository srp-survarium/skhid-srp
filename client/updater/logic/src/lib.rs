//! What the Skhid updater does that needs no Windows, so that it is tested
//! on any host: the checksum, the ZIP reader, the server's answer, the file
//! that remembers what is installed, and the launcher's pipe messages.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod args;
pub mod base;
pub mod bencode;
pub mod bot_data;
pub mod checked;
pub mod compact;
pub mod diagnosis;
pub mod disk;
pub mod download;
pub mod file_error;
pub mod game;
pub mod inflate;
pub mod leftover;
pub mod local_replay;
pub mod manifest;
pub mod newest;
pub mod offline;
pub mod network;
pub mod patches;
pub mod pipe;
pub mod problem;
pub mod progress;
pub mod range;
pub mod replay;
pub mod revision;
pub mod route;
pub mod run_log;
pub mod seed;
pub mod shared;
pub mod sha256;
pub mod signed;
pub mod torrent;
pub mod upload;
pub mod url;
pub mod user_cfg;
pub mod zip;
