//! A grey picture of one layer of a grid, for looking at a bake without the game.

use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    let crc = crc32fast::hash(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// An 8-bit grey PNG of `rows` (each `width` wide), the first row on top.
pub fn png(width: u32, rows: &[&[u8]]) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&(rows.len() as u32).to_be_bytes());
    header.extend_from_slice(&[8, 0, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    let mut packed = ZlibEncoder::new(Vec::new(), Compression::default());
    for row in rows {
        assert_eq!(row.len(), width as usize);
        packed.write_all(&[0]).unwrap();
        packed.write_all(row).unwrap();
    }
    chunk(&mut out, b"IDAT", &packed.finish().unwrap());
    chunk(&mut out, b"IEND", &[]);
    out
}

/// The layer `y` of a grid (x across, z up the picture, so north is up as on the game's map), each cell `scale` pixels.
pub fn layer(cells: &[u8], [sx, sy, sz]: [u32; 3], y: u32, scale: u32) -> Vec<u8> {
    let mut rows: Vec<Vec<u8>> = Vec::new();
    for z in (0..sz).rev() {
        let row: Vec<u8> = (0..sx)
            .flat_map(|x| {
                let value = cells[((z * sy + y) * sx + x) as usize];
                std::iter::repeat_n(value, scale as usize)
            })
            .collect();
        for _ in 0..scale {
            rows.push(row.clone());
        }
    }
    let rows: Vec<&[u8]> = rows.iter().map(Vec::as_slice).collect();
    png(sx * scale, &rows)
}

/// The section at `z` of a grid (x across, y up), each cell `scale` pixels.
pub fn section(cells: &[u8], [sx, sy, _]: [u32; 3], z: u32, scale: u32) -> Vec<u8> {
    let mut rows: Vec<Vec<u8>> = Vec::new();
    for y in (0..sy).rev() {
        let row: Vec<u8> = (0..sx)
            .flat_map(|x| {
                let value = cells[((z * sy + y) * sx + x) as usize];
                std::iter::repeat_n(value, scale as usize)
            })
            .collect();
        for _ in 0..scale {
            rows.push(row.clone());
        }
    }
    let rows: Vec<&[u8]> = rows.iter().map(Vec::as_slice).collect();
    png(sx * scale, &rows)
}
