//! A bundle's file made and read: its pieces (`ao_grid::packed`) packed and unpacked. The game unpacks them with its own
//! decoder.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use ao_grid::packed::{LC, LP, MOST_PACKED, PB, PIECE, Packed, crc32, head};
use ao_grid::surface::{BUNDLE_HEADER_LEN, BUNDLE_MAGIC, Id};
use lzma_rust2::{EncodeMode, Lzma2Options, Lzma2Reader, Lzma2Writer, LzmaOptions, MfType};

use crate::blocks::bundle_name;
use crate::threads::parallel;

/// One piece as a raw LZMA2 stream, as small as the encoder makes it.
fn pack_piece(piece: &[u8]) -> Vec<u8> {
    let options = Lzma2Options {
        lzma_options: LzmaOptions {
            dict_size: PIECE as u32,
            lc: LC,
            lp: LP,
            pb: PB,
            mode: EncodeMode::Normal,
            nice_len: LzmaOptions::NICE_LEN_MAX,
            mf: MfType::Bt4,
            depth_limit: 512,
            preset_dict: None,
        },
        chunk_size: None,
    };
    let mut writer = Lzma2Writer::new(Vec::with_capacity(piece.len() / 2), options);
    writer.write_all(piece).expect("memory takes it");
    let packed = writer.finish().expect("memory takes it");
    assert!(packed.len() <= MOST_PACKED, "a piece of {}", packed.len());
    packed
}

/// The file of a bundle's bytes.
pub fn pack(bundle: &[u8]) -> Vec<u8> {
    assert!(bundle.len() >= BUNDLE_HEADER_LEN);
    let pieces: Vec<&[u8]> = bundle.chunks(PIECE).collect();
    let threads = std::thread::available_parallelism().map_or(1, |count| count.get().min(8));
    let packed = parallel(threads, pieces.len(), |at| pack_piece(pieces[at]));
    let table = (packed.iter().zip(&pieces)).map(|(packed, piece)| (packed.len(), crc32(piece)));
    let mut file: Vec<u8> = head(bundle.len(), table)
        .expect("a bundle's length is a u32")
        .collect();
    packed
        .iter()
        .for_each(|packed| file.extend_from_slice(packed));
    file
}

/// The bundle in a file.
pub fn unpack(file: &[u8]) -> Result<Vec<u8>, ao_grid::Error> {
    let packed = Packed::parse(file)?;
    let mut bundle = Vec::new();
    for piece in (0..packed.pieces()).map_while(|at| packed.piece(at)) {
        let from = bundle.len();
        let mut reader = Lzma2Reader::new(piece.packed, PIECE as u32, None).take(PIECE as u64 + 1);
        (reader.read_to_end(&mut bundle)).map_err(|_| ao_grid::Error::Packing)?;
        let plain = &bundle[from..];
        if plain.len() != piece.len || crc32(plain) != piece.crc {
            return Err(ao_grid::Error::Packing);
        }
    }
    Ok(bundle)
}

/// Why a bundle of a folder is not read.
#[derive(Debug)]
pub enum Error {
    Io(PathBuf, std::io::Error),
    File(PathBuf, ao_grid::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(path, error) => write!(f, "{}: {error}", path.display()),
            Self::File(path, error) => write!(f, "{}: {error}", path.display()),
        }
    }
}

impl std::error::Error for Error {}

/// Bundle `id` of the bakes in `folder`, unpacked; one of a bake made before the bundles were packed as it is.
pub fn read(folder: &Path, id: &Id) -> Result<Vec<u8>, Error> {
    let path = folder.join("baked_ao/store").join(bundle_name(id));
    let file = std::fs::read(&path).map_err(|error| Error::Io(path.clone(), error))?;
    if file.starts_with(&BUNDLE_MAGIC) {
        return Ok(file);
    }
    unpack(&file).map_err(|error| Error::File(path, error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ao_grid::packed::HEADER_LEN;

    /// A bundle of over two pieces: one that packs well, one that does not at all, and a rest.
    fn bundle() -> Vec<u8> {
        let mut state = 1u64;
        let noise = std::iter::from_fn(|| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            Some((state >> 56) as u8)
        });
        let mut bundle: Vec<u8> = (0..PIECE).map(|at| (at / 5000) as u8).collect();
        bundle.extend(noise.take(PIECE));
        bundle.extend([3; 777]);
        bundle
    }

    #[test]
    fn a_bundle_comes_back_as_it_was() {
        let bundle = bundle();
        let file = pack(&bundle);
        assert!(file.len() < PIECE + PIECE / 50);
        assert_eq!(unpack(&file).unwrap(), bundle);
        assert_eq!(
            pack(&bundle),
            file,
            "the same bytes each time: a file is named by them"
        );
    }

    #[test]
    fn no_changed_byte_of_a_file_goes_unseen() {
        let bundle = bundle();
        let file = pack(&bundle);
        let ends = [HEADER_LEN, HEADER_LEN + 24, file.len()];
        let places = (0..60).chain((60..file.len()).step_by(file.len() / 40));
        for at in places.chain(ends.map(|end| end - 1)) {
            let mut other = file.clone();
            other[at] ^= 0x10;
            assert!(unpack(&other).is_err(), "byte {at}");
        }
        assert!(unpack(&file[..file.len() - 1]).is_err());
    }
}
