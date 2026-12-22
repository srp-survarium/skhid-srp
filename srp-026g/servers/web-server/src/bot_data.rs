//! `GET /bot-data` and `GET /bot-data/<path>`: the bots' data files of the
//! maps this server offers against bots, which the players' updater fetches
//! for `srp_offline` (`docs/notes/offline-mode.md`, "The bots' data"):
//!
//! ```text
//! /bot-data         one line a file: <path> <sha256> <size>\n
//!                   (<path> under the mapdata folder, `/` between its parts)
//! /bot-data/<path>  the file, whole or from a `Range`
//! ```
//!
//! The files are named by `srp` at its start ([`BotData::new`]) and hashed
//! once, ahead ([`BotData::hash_ahead`]). Only a path of the list is handed
//! out; anything else is 404, as the list is when there are no files.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, OnceLock};

use sha2::{Digest, Sha256};

use crate::{ContentType, MAX_DOWNLOADS, MAX_EVERY_MAP_DOWNLOADS, Response};

pub(crate) const LIST: &str = "/bot-data";
const PREFIX: &str = "/bot-data/";

/// The bots' data files the server offers.
#[derive(Default)]
pub struct BotData {
    /// Each file's path in the list and where it is here.
    files: Vec<(String, PathBuf)>,
    /// The paths of those that every map needs.
    every_map: Vec<String>,
    listed: OnceLock<Listed>,
    /// Downloads now of the files every map needs, and of the others.
    every_map_slots: AtomicU32,
    slots: AtomicU32,
}

/// The files as they were hashed.
struct Listed {
    text: String,
    paths: HashMap<String, PathBuf>,
}

impl BotData {
    /// `files`: each file's path in the list (relative, `/` between its
    /// parts, each part of letters, digits, `.`, `_` and `-`, never `.` or
    /// `..`) and where it is here. One of another path is left out, logged.
    /// `every_map`: the paths of those every map needs, handed out in places
    /// of their own ([`MAX_EVERY_MAP_DOWNLOADS`]).
    pub fn new(files: Vec<(String, PathBuf)>, every_map: &[&str]) -> Self {
        let files = files
            .into_iter()
            .filter(|(path, _)| {
                let fine = listable(path);
                if !fine {
                    log::error!("Bot data: {path:?} is not a path the list may hold; left out");
                }
                fine
            })
            .collect();
        Self {
            files,
            every_map: every_map.iter().map(|&path| path.to_owned()).collect(),
            ..Self::default()
        }
    }

    /// The files hashed now, on a thread of their own, so the first ask does
    /// not wait for them.
    pub fn hash_ahead(self: &Arc<Self>) {
        if self.files.is_empty() {
            return;
        }
        let this = self.clone();
        let _ = std::thread::Builder::new()
            .name("bot-data".into())
            .spawn(move || {
                this.listed();
            });
    }

    fn listed(&self) -> &Listed {
        self.listed.get_or_init(|| {
            let started = std::time::Instant::now();
            let (mut text, mut paths, mut bytes) = (String::new(), HashMap::new(), 0);
            for (path, file) in &self.files {
                match sha256_of(file) {
                    Ok((sha256, size)) => {
                        text += &format!("{path} {sha256} {size}\n");
                        paths.insert(path.clone(), file.clone());
                        bytes += size;
                    }
                    Err(error) => {
                        log::error!("Bot data: {} is not offered: {error}", file.display());
                    }
                }
            }
            log::info!(
                "Bot data: {} files ({bytes} bytes) at {LIST}, hashed in {:.1} s",
                paths.len(),
                started.elapsed().as_secs_f32()
            );
            Listed { text, paths }
        })
    }

    /// `GET /bot-data`.
    pub(crate) fn list_response(&self) -> Response {
        let listed = self.listed();
        if listed.paths.is_empty() {
            return Response {
                status: "404 Not Found",
                content_type: ContentType::Text,
                body: "no bot data here\n".into(),
            };
        }
        Response {
            status: "200 OK",
            content_type: ContentType::Text,
            body: listed.text.clone(),
        }
    }

    /// The file of `/bot-data/<path>`, if the list holds that path, with the
    /// downloads it is one of and the most of them at once.
    pub(crate) fn file(&self, request_path: &str) -> Option<(&Path, (&AtomicU32, u32))> {
        let path = request_path.strip_prefix(PREFIX)?;
        let file = self.listed().paths.get(path)?;
        let places = if self.every_map.iter().any(|every| every == path) {
            (&self.every_map_slots, MAX_EVERY_MAP_DOWNLOADS)
        } else {
            (&self.slots, MAX_DOWNLOADS)
        };
        Some((file, places))
    }
}

fn listable(path: &str) -> bool {
    !path.is_empty()
        && path.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
        })
}

/// The SHA-256 (lowercase hex) and the size of the file at `path`.
fn sha256_of(path: &Path) -> io::Result<(String, u64)> {
    let mut file = File::open(path)?;
    let (mut hash, mut size) = (Sha256::new(), 0_u64);
    let mut buffer = vec![0_u8; 1 << 20];
    loop {
        match file.read(&mut buffer)? {
            0 => break,
            read => {
                hash.update(&buffer[..read]);
                size += read as u64;
            }
        }
    }
    let sha256 = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok((sha256, size))
}
