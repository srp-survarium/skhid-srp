//! Patch 378: which of the movies' embedded bitmaps are decoded when they are
//! first drawn instead of when their movie loads.
//!
//! Scaleform decodes every bitmap of a movie at its load and holds the
//! pixels, 4 bytes each, until the bitmap's texture is made at its first
//! draw (`vostok::scaleform_image`): 233 MiB for the lobby's movie and 51 MiB
//! for the hud's at revision 93, most of it for pictures never shown. The
//! library's own other way keeps a bitmap's compressed bytes and decodes them
//! into the texture when it is made. The decoder and the pixels are the same;
//! the decode moves to the render thread's first draw of that bitmap.
//!
//! The owner's rule for that move: no picture may first be decoded on the
//! render thread while a match is played. So ([`decode`]):
//!
//! - the lobby's, the main menu's and the login screen's movies: every
//!   bitmap when first drawn (a menu, not play);
//! - the hud's movie: only its minimaps ([`is_minimap`]), whose texture the
//!   hud makes when the exe names the match's map, at its load (the Tab map
//!   reads the picture's bounds then, `Minimap.getVisibleRectangle`); every
//!   other bitmap of it (the full-screen hit, grenade and effect pictures,
//!   the icons) as the game does, decoded at the movie's load, since any of
//!   them may first be shown in a fight;
//! - anything else (the other movies, an image of a file): as the game does.
//!
//! Nothing a match computes: the interface's pictures only.

#![forbid(unsafe_code)]

use crate::vostok::scaleform_image::{MovieFile, NewImage, PictureSize};
use crate::vostok::{Context, FlashDecodeOnImageSourceExit, Flow};

/// When an embedded bitmap's pixels are decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decode {
    /// Whole, when the movie loads: the game's way.
    AtLoad,
    /// Into its texture, when it is first drawn.
    AtFirstDraw,
}

/// The smallest minimap's side in pixels (the 0.21 maps': 458 x 458).
const MINIMAP_SIDE: u32 = 458;

/// Whether a bitmap of the hud's movie is a map's minimap, by its shape: a
/// square of a minimap's size (458, 512 and 567 pixels at revision 93). The
/// hud's largest other square bitmap is 107 pixels; a bitmap is not known by
/// its class while its tag loads (the movie binds classes after its bitmaps).
fn is_minimap(size: PictureSize) -> bool {
    size.width == size.height && size.width >= MINIMAP_SIDE
}

fn decode(movie: Option<MovieFile>, size: PictureSize) -> Decode {
    match movie {
        Some(MovieFile::LobbyMenu | MovieFile::MainMenu | MovieFile::LoginMenu) => Decode::AtFirstDraw,
        Some(MovieFile::Hud) if is_minimap(size) => Decode::AtFirstDraw,
        Some(MovieFile::Hud) | None => Decode::AtLoad,
    }
}

/// `IsDecodeOnlyImageCompatible` with a texture manager (0x5225AB). The exit
/// is the function's own other answer: yes unless the image's use asks for a
/// map of its pixels.
pub fn on_image_source(ctx: &mut Context<'_>) -> Flow<FlashDecodeOnImageSourceExit> {
    let Some(image) = NewImage::at(ctx) else { return Flow::Continue };
    if image.texture_made_now() {
        return Flow::Continue;
    }
    match decode(image.movie(), image.size()) {
        Decode::AtLoad => Flow::Continue,
        Decode::AtFirstDraw => Flow::Exit(FlashDecodeOnImageSourceExit::DecodeOnly),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(width: u32, height: u32) -> PictureSize {
        PictureSize { width, height }
    }

    #[test]
    fn only_the_minimaps_of_the_hud_wait_for_their_first_draw() {
        assert_eq!(decode(Some(MovieFile::Hud), size(458, 458)), Decode::AtFirstDraw);
        assert_eq!(decode(Some(MovieFile::Hud), size(567, 567)), Decode::AtFirstDraw);
        // the full-screen hit and grenade pictures, the item sheet, an icon
        assert_eq!(decode(Some(MovieFile::Hud), size(1280, 720)), Decode::AtLoad);
        assert_eq!(decode(Some(MovieFile::Hud), size(342, 2048)), Decode::AtLoad);
        assert_eq!(decode(Some(MovieFile::Hud), size(107, 107)), Decode::AtLoad);
    }

    #[test]
    fn a_menu_waits_whole_and_anything_else_is_the_games() {
        assert_eq!(decode(Some(MovieFile::LobbyMenu), size(6860, 2100)), Decode::AtFirstDraw);
        assert_eq!(decode(Some(MovieFile::MainMenu), size(16, 16)), Decode::AtFirstDraw);
        assert_eq!(decode(None, size(512, 512)), Decode::AtLoad);
    }
}
