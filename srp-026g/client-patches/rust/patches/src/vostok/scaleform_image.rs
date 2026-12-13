//! A Scaleform image being made from its source (patch 378).
//!
//! A movie's bitmap tag gives the loader an image source (a
//! `GFx::ZlibImageSource` for DefineBitsLossless, the JPEG reader's wrapper
//! source over a `MemoryBufferJpegImageWithZlibAlphas` for DefineBitsJPEG3),
//! and `LoadProcess::AddImageResource` (0x56B4A0) has the game's image
//! creator make the image at once: the source's `CreateCompatibleImage`
//! first asks `ImageSource::IsDecodeOnlyImageCompatible` (0x5225A0).
//!
//! - Yes: the image keeps the tag's compressed bytes (its own copy, read from
//!   the movie's file while it loads: `MemoryBufferImage` 0x5606B0) and is
//!   decoded into its texture when the texture is made, which is when it is
//!   first drawn.
//! - No, the stock answer with the game's texture manager: the base
//!   `CreateCompatibleImage` (0x524E90) makes the texture now if this thread
//!   may, else a `RawImage` the source is decoded into whole. Movies load
//!   off the render thread, so every bitmap of a movie is decoded at its load
//!   and held, 4 bytes a pixel, until its first draw
//!   (`TextureManager::postCreateTexture` 0x522620 frees it then).
//!
//! Either way the pixels come from the same decoder: a JPEG3 bitmap's from
//! the same `Decode` (0x59C2B0) of the same image, a lossless one's from
//! `ZlibDecodeHelper` (0x59BED0) with the same format, size and colour table,
//! each row handed to the texture's scanline copy.

use core::marker::PhantomData;

use super::{Context, Thread};
use crate::raw;

/// A game movie by its file, as its data heap names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MovieFile {
    LobbyMenu,
    MainMenu,
    LoginMenu,
    Hud,
}

impl MovieFile {
    /// The movie whose data heap has this name. `MovieDataDef`'s constructor
    /// (0x55243C) names the heap `MovieData "<file>"`, the file's name without
    /// its folders; None for any other heap (another movie's, a view's, the
    /// global one).
    pub fn of_data_heap(name: &[u8]) -> Option<MovieFile> {
        let file = name.strip_prefix(b"MovieData \"")?.strip_suffix(b"\"")?;
        match file {
            b"lobby_menu.swf" => Some(MovieFile::LobbyMenu),
            b"main_menu.swf" => Some(MovieFile::MainMenu),
            b"login_menu.swf" => Some(MovieFile::LoginMenu),
            b"hud.swf" => Some(MovieFile::Hud),
            _ => None,
        }
    }
}

/// A picture's size in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PictureSize {
    pub width: u32,
    pub height: u32,
}

/// The longest heap name read: the longest movie's is 26 bytes.
const HEAP_NAME: usize = 48;

/// An image about to be made from its source, at
/// `scaleform.image_decode_only`: inside `IsDecodeOnlyImageCompatible`, the
/// arguments' texture manager present.
pub struct NewImage<'t> {
    source: raw::ImageSource,
    args: raw::ImageCreateArgs,
    _thread: PhantomData<&'t Thread>,
}

impl<'t> NewImage<'t> {
    pub fn at(ctx: &'t Context<'_>) -> Option<NewImage<'t>> {
        use raw::site::scaleform_image_decode_only as site;
        // SAFETY: the context is this site's: ECX the image source the
        // function was called on (not yet written), ESI its ImageCreateArgs.
        let (source, args) = unsafe { (site::source(ctx)?, site::args(ctx)?) };
        Some(NewImage { source, args, _thread: PhantomData })
    }

    /// The movie whose bitmap tag this is: the one whose data heap the image
    /// is made in. None for an image of anything else (a file's, another
    /// movie's).
    pub fn movie(&self) -> Option<MovieFile> {
        // SAFETY: the arguments are the caller's, alive through the call;
        // their heap is the one the image is about to be allocated in, kept
        // by its movie's data. Its name is a C string in the heap's own
        // block, written when the heap was made and never again.
        let heap = unsafe { self.args.heap() }?;
        let mut name = [0u8; HEAP_NAME];
        let mut length = 0;
        while length < HEAP_NAME {
            // SAFETY: as above; read up to its NUL (the heap keeps its name as
            // a C string in its own block, +11Ch: RootMH::CreateHeap 0x532521).
            let byte = unsafe { heap.name().add(length).read() };
            if byte == 0 {
                return MovieFile::of_data_heap(&name[..length]);
            }
            name[length] = byte;
            length += 1;
        }
        None
    }

    /// The picture's size, as its source says (GetSize, its vtable +14h).
    pub fn size(&self) -> PictureSize {
        let mut room = raw::ImageSizeStorage::zeroed();
        let size = room.handle();
        // SAFETY: the source is alive through the call it was passed to;
        // GetSize writes the 8 bytes of `room` and nothing else (a file
        // source's own fields 0x50C600, a wrapper's image's 0x50B670).
        unsafe {
            raw::engine_image_source_size(Some(self.source), Some(size));
            PictureSize { width: *size.width(), height: *size.height() }
        }
    }

    /// Whether this thread may make the image's texture
    /// (`CanCreateTextureCurrentThread`, the manager's vtable +1Ch: the render
    /// thread). The stock code then makes the texture now and keeps no pixels.
    pub fn texture_made_now(&self) -> bool {
        // SAFETY: the arguments' manager is the image creator's, which holds
        // a reference; the function reads its render thread id.
        match unsafe { self.args.manager() } {
            Some(manager) => unsafe { raw::engine_texture_made_on_this_thread(Some(manager)) != 0 },
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_movie_is_known_by_its_data_heap_alone() {
        assert_eq!(MovieFile::of_data_heap(b"MovieData \"hud.swf\""), Some(MovieFile::Hud));
        assert_eq!(MovieFile::of_data_heap(b"MovieData \"lobby_menu.swf\""), Some(MovieFile::LobbyMenu));
        assert_eq!(MovieFile::of_data_heap(b"MovieView \"hud.swf\""), None);
        assert_eq!(MovieFile::of_data_heap(b"MovieData \"cursor.swf\""), None);
        assert_eq!(MovieFile::of_data_heap(b"MovieData \"hud.swf"), None);
        assert_eq!(MovieFile::of_data_heap(b"Global"), None);
    }
}
