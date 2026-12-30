//! The actual movie data, in the order the base and patches are mounted.
#![forbid(unsafe_code)]
use resources_db::Archive;
use skhid_ui::Movie;
use std::{collections::HashMap, fs::File, path::PathBuf};

pub fn live_movies(kinds: &[Movie]) -> HashMap<Movie, Vec<u8>> {
    let dir = PathBuf::from(std::env::var_os("SKHID_PATCHES").expect("use tools/check rust-ui"));
    let base = include_str!("../../../../release/base.tsv")
        .lines()
        .find(|line| line.starts_with("resources.db.base_"))
        .expect("base archive");
    let patches = include_str!("../../../../release/patches.tsv")
        .lines()
        .filter(|line| line.starts_with("resources.db.patch_"));
    let mut movies = HashMap::new();
    for row in patches.rev().chain([base]) {
        let name = row.split('\t').next().unwrap();
        let file = File::open(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut archive = Archive::new(file).unwrap();
        for &kind in kinds {
            if let std::collections::hash_map::Entry::Vacant(slot) = movies.entry(kind)
                && let Some(data) = archive.read(&kind.path()).unwrap()
            {
                eprintln!("{kind:?} {} bytes from {name}", data.len());
                slot.insert(data);
            }
        }
        if movies.len() == kinds.len() {
            break;
        }
    }
    assert_eq!(movies.len(), kinds.len());
    movies
}

/// With `SKHID_UI_SHOTS=<folder>`, write the frame there as a PNG over a
/// grey ground, to look at a scene of a test. Nothing otherwise.
#[cfg(test)]
pub fn shot(name: &str, frame: &skhid_ui::Frame) {
    use std::io::Write;
    let Some(folder) = std::env::var_os("SKHID_UI_SHOTS") else {
        return;
    };
    let (width, height) = frame.dimensions();
    let mut rows = Vec::with_capacity((width as usize * 3 + 1) * height as usize);
    for row in frame.rgba().chunks_exact(width as usize * 4) {
        rows.push(0);
        for pixel in row.as_chunks::<4>().0 {
            // Premultiplied colour over (64, 64, 64).
            let rest = 255 - u32::from(pixel[3]);
            rows.extend(
                pixel[..3]
                    .iter()
                    .map(|&c| (u32::from(c) + 64 * rest / 255).min(255) as u8),
            );
        }
    }
    let mut data = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    data.write_all(&rows).unwrap();
    let mut header = Vec::new();
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, body) in [
        (b"IHDR", header),
        (b"IDAT", data.finish().unwrap()),
        (b"IEND", Vec::new()),
    ] {
        png.extend_from_slice(&(body.len() as u32).to_be_bytes());
        let mut crc = flate2::Crc::new();
        crc.update(kind);
        crc.update(&body);
        png.extend_from_slice(kind);
        png.extend_from_slice(&body);
        png.extend_from_slice(&crc.sum().to_be_bytes());
    }
    std::fs::write(PathBuf::from(folder).join(format!("{name}.png")), png).unwrap();
}
