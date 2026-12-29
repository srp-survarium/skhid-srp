//! GFx resolves a font name against the movie's embedded fonts whatever
//! a field's `embedFonts` says. The pinned player looks at them only for
//! a field that asks for embedded fonts, and draws every other field
//! with its own Noto Sans: the text of each confirmation, the buy
//! dialog and the login hint, which scripts make with "Calibri" and no
//! `embedFonts`. Offer the movie's own faces to those fields. A face
//! stays in the movie's bytes until a field asks for its family.
#![forbid(unsafe_code)]

use super::{Tag, tags};
use crate::Result;
use ruffle_core::backend::ui::FontDefinition;
use ruffle_core::swf::{FontFlag, TagCode, read::Reader};
use ruffle_core::tag_utils::SwfMovie;
use std::ops::Range;

struct Face {
    family: String,
    bold: bool,
    italic: bool,
    glyphs: usize,
    define: u8,
    body: Range<usize>,
}

/// Where the faces with glyphs are in the movie's tag stream.
#[derive(Default)]
pub(crate) struct Fonts(Vec<Face>);

pub(super) fn read(stream: &[u8], version: u8) -> Result<Fonts> {
    let mut faces = Vec::new();
    tags(stream, version, |tag: Tag<'_>| {
        let define = match tag.kind {
            Some(TagCode::DefineFont2) => 2,
            Some(TagCode::DefineFont3) => 3,
            _ => return Ok(()),
        };
        let font = Reader::new(tag.body, version).read_define_font_2(define)?;
        if font.glyphs.is_empty() {
            return Ok(());
        }
        let start = tag.body.as_ptr() as usize - stream.as_ptr() as usize;
        faces.push(Face {
            family: String::from_utf8_lossy(font.name.as_bytes())
                .trim_end_matches('\0')
                .to_lowercase(),
            bold: font.flags.contains(FontFlag::IS_BOLD),
            italic: font.flags.contains(FontFlag::IS_ITALIC),
            glyphs: font.glyphs.len(),
            define,
            body: start..start + tag.body.len(),
        });
        Ok(())
    })?;
    Ok(Fonts(faces))
}

impl Fonts {
    /// The family's face of the asked style, or each of its styles for
    /// the player to choose from. Of two faces of one style, the one
    /// with more glyphs.
    pub fn offer(
        &self,
        movie: &SwfMovie,
        family: &str,
        bold: bool,
        italic: bool,
        register: &mut dyn FnMut(FontDefinition),
    ) {
        let mut styles: Vec<&Face> = Vec::new();
        for face in self.0.iter().filter(|face| face.family == family) {
            match styles
                .iter_mut()
                .find(|kept| (kept.bold, kept.italic) == (face.bold, face.italic))
            {
                Some(kept) if kept.glyphs < face.glyphs => *kept = face,
                Some(_) => (),
                None => styles.push(face),
            }
        }
        if let Some(exact) = styles
            .iter()
            .position(|face| (face.bold, face.italic) == (bold, italic))
        {
            styles = vec![styles[exact]];
        }
        for face in styles {
            if let Some(body) = movie.data().get(face.body.clone())
                && let Ok(font) = Reader::new(body, movie.version()).read_define_font_2(face.define)
            {
                register(FontDefinition::SwfTag(font, movie.encoding()));
            }
        }
    }
}
