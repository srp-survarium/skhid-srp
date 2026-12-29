//! Resolve a family or an authored face once per run. Outlines stay in
//! font units until a glyph is first painted. Static labels use indices
//! into that exact face, editable labels use its Unicode character map.
use super::*;
use ruffle_render::{
    backend::{RenderBackend, ShapeHandle},
    bitmap::{BitmapHandle, BitmapSize, BitmapSource},
    shape_utils::swf_glyph_to_shape,
};
use swf::{FontFlag, Twips};

mod fallback;

struct Outlines;

impl BitmapSource for Outlines {
    fn bitmap_size(&self, _: u16) -> Option<BitmapSize> {
        None
    }
    fn bitmap_handle(&self, _: u16, _: &mut dyn RenderBackend) -> Option<BitmapHandle> {
        None
    }
}

#[derive(Default)]
pub(in crate::ui) struct Fonts {
    faces: Vec<Face>,
    fallback: fallback::Fallback,
}

struct Outline {
    source: swf::Glyph,
    handle: OnceCell<ShapeHandle>,
}

pub(super) struct Face {
    id: u16,
    family: Rc<str>,
    bold: bool,
    italic: bool,
    em: f64,
    ascent: f64,
    descent: f64,
    glyphs: Vec<Outline>,
    codes: FxHashMap<u16, usize>,
    kern: FxHashMap<(u16, u16), f64>,
}

#[derive(Clone, Copy)]
pub(super) struct Metrics {
    pub ascent: f64,
    pub descent: f64,
    pub leading: f64,
}

impl Metrics {
    pub(in crate::ui) fn height(self) -> f64 {
        self.ascent + self.descent
    }
    pub(in crate::ui) fn step(self) -> f64 {
        (self.height() + self.leading).max(1.)
    }
}

#[derive(Clone, Copy)]
pub(super) enum Glyph {
    Embedded { face: usize, index: usize },
    Device(ttf_parser::GlyphId),
}

// Use integer twentieths of a pixel at the font boundary. Even a small
// fractional advance on each glyph changes line breaks in long labels.
fn scaled(units: f64, em: f64, size: f64) -> f64 {
    let factor = Twips::from_pixels(size).get() as f32 / em as f32;
    Twips::new((units as f32 * factor) as i32).to_pixels()
}

impl Fonts {
    pub(in crate::ui) fn add(&mut self, font: swf::Font<'_>) {
        if font.glyphs.is_empty() {
            return;
        }
        let family = String::from_utf8_lossy(font.name.as_bytes())
            .trim_end_matches('\0')
            .into();
        let em = if font.version == 3 { 20480. } else { 1024. };
        let (ascent, descent) = font.layout.as_ref().map_or((0.8, 0.2), |layout| {
            (
                f64::from(layout.ascent) / em,
                f64::from(layout.descent) / em,
            )
        });
        let kern = font
            .layout
            .into_iter()
            .flat_map(|l| l.kerning)
            .map(|k| {
                (
                    (k.left_code, k.right_code),
                    f64::from(k.adjustment.get()) / em,
                )
            })
            .collect();
        let codes = font
            .glyphs
            .iter()
            .enumerate()
            .map(|(i, g)| (g.code, i))
            .collect();
        let glyphs = font
            .glyphs
            .into_iter()
            .map(|source| Outline {
                source,
                handle: OnceCell::new(),
            })
            .collect();
        self.faces.push(Face {
            id: font.id,
            family,
            bold: font.flags.contains(FontFlag::IS_BOLD),
            italic: font.flags.contains(FontFlag::IS_ITALIC),
            em,
            ascent,
            descent,
            glyphs,
            codes,
            kern,
        });
    }

    pub(super) fn family(&self, style: &Style) -> (Rc<str>, bool, bool) {
        let face = style
            .id
            .and_then(|id| self.faces.iter().find(|f| f.id == id));
        let family = style
            .family
            .clone()
            .or_else(|| face.map(|f| f.family.clone()))
            .unwrap_or_else(|| "Calibri".into());
        (
            family,
            style.bold.unwrap_or_else(|| face.is_some_and(|f| f.bold)),
            style
                .italic
                .unwrap_or_else(|| face.is_some_and(|f| f.italic)),
        )
    }

    pub(super) fn choose(&self, style: &Style) -> Option<usize> {
        let (family, bold, italic) = self.family(style);
        self.faces
            .iter()
            .enumerate()
            .filter(|(_, f)| f.family.eq_ignore_ascii_case(&family))
            .max_by_key(|(_, f)| {
                (
                    f.bold == bold,
                    f.italic == italic,
                    Some(f.id) == style.id,
                    f.glyphs.len(),
                )
            })
            .map(|(i, _)| i)
    }

    pub(super) fn metrics(&self, face: Option<usize>, style: &Style) -> Metrics {
        let size = style.size;
        let (ascent, descent) = face.map_or_else(fallback::metrics, |i| {
            let f = &self.faces[i];
            (f.ascent, f.descent)
        });
        Metrics {
            ascent: scaled(ascent, 1., size),
            descent: scaled(descent, 1., size),
            // Timeline text uses the paragraph's line spacing directly.
            // Adding the font line gap here expands multiline labels.
            leading: style.leading,
        }
    }

    pub(super) fn glyph(
        &self,
        face: Option<usize>,
        style: &Style,
        c: char,
        next: Option<char>,
    ) -> (Option<Glyph>, f64) {
        if matches!(c, '\r' | '\n') {
            return (None, 0.);
        }
        if c == '\t' {
            return (None, style.size * 2.);
        }
        let code = if c == '\u{a0}' {
            32
        } else {
            u16::try_from(c).unwrap_or(0xfffd)
        };
        let lookup = |i: usize| self.faces[i].codes.get(&code).map(|&index| (i, index));
        let found = face.and_then(lookup);
        if let Some((face, index)) = found {
            let f = &self.faces[face];
            let kerning = next
                .filter(|_| style.kerning)
                .and_then(|n| f.kern.get(&(code, n as u16)))
                .copied()
                .unwrap_or_default();
            let units = f64::from(f.glyphs[index].source.advance) + kerning * f.em;
            let advance = scaled(units, f.em, style.size) + style.spacing;
            return (Some(Glyph::Embedded { face, index }), advance);
        }
        let Some((glyph, units)) = fallback::lookup(c, next) else {
            // Reserve a caret cell for unmapped Unicode scalars, including
            // two-unit UTF-16 input, without painting invisible controls.
            return (None, if c.is_control() { 0. } else { style.size * 0.5 });
        };
        let width = scaled(units, fallback::em(), style.size).round();
        let spaced = width + style.spacing.round_ties_even();
        (
            Some(Glyph::Device(glyph)),
            if spaced > 0. { spaced } else { width },
        )
    }

    pub(super) fn draw(
        &self,
        glyph: Glyph,
        style: &Style,
        origin: (f64, f64),
        paint: &mut Paint<'_>,
    ) {
        let (handle, em) = match glyph {
            Glyph::Embedded { face, index } => {
                let face = &self.faces[face];
                let Some(outline) = face.glyphs.get(index) else {
                    return;
                };
                // Empty embedded glyphs carry placement information. For
                // example, the leading space in the Friends count keeps
                // that filtered texture pixel-aligned at 1920x1080.
                // The visibility pass discards the empty ink after layout.
                let handle = outline.handle.get_or_init(|| {
                    let shape = swf_glyph_to_shape(outline.source.clone());
                    paint.raster.register_shape((&shape).into(), &Outlines)
                });
                (handle.clone(), face.em)
            }
            Glyph::Device(glyph) => {
                let Some(handle) = self.fallback.shape(glyph, paint.raster) else {
                    return;
                };
                (handle, fallback::em())
            }
        };
        let scale = Twips::from_pixels(style.size).get() as f32 / em as f32;
        paint.list.render_shape(
            handle,
            Transform {
                matrix: paint.transform.matrix
                    * Matrix::create_box(
                        scale,
                        scale,
                        geometry::grid(origin.0),
                        geometry::grid(origin.1),
                    ),
                color_transform: paint.transform.color_transform
                    * swf::ColorTransform::multiply_from(style.color),
                ..Default::default()
            },
        );
    }

    pub(in crate::ui) fn static_text(&self, source: &swf::Text, mut paint: Paint<'_>) {
        paint.transform.matrix *= source.matrix.into();
        let mut style = Style::default();
        let mut face = None;
        let (mut x, mut y) = (0., 0.);
        for row in &source.records {
            if let Some(id) = row.font_id {
                face = self.faces.iter().position(|f| f.id == id);
            }
            if let Some(color) = row.color {
                style.color = color;
            }
            if let Some(size) = row.height {
                style.size = size.to_pixels();
            }
            if let Some(start) = row.x_offset {
                x = start.to_pixels();
            }
            if let Some(start) = row.y_offset {
                y = start.to_pixels();
            }
            for entry in &row.glyphs {
                if let Some(face) = face {
                    self.draw(
                        Glyph::Embedded {
                            face,
                            index: entry.index as usize,
                        },
                        &style,
                        (x, y),
                        &mut paint,
                    );
                }
                x += Twips::new(entry.advance).to_pixels();
            }
        }
    }
}

impl View {
    pub(in crate::ui) fn fonts(&self) -> V {
        self.array(
            self.art
                .fonts
                .faces
                .iter()
                .map(|face| {
                    let style = match (face.bold, face.italic) {
                        (true, true) => "boldItalic",
                        (true, false) => "bold",
                        (false, true) => "italic",
                        _ => "regular",
                    };
                    self.row(
                        "Font",
                        &[
                            ("fontName", self.text(&face.family)),
                            ("fontStyle", self.text(style)),
                            ("fontType", self.text("embedded")),
                        ],
                    )
                })
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::Output;

    #[test]
    fn embedded_space_reaches_filter_placement() {
        let mut fonts = Fonts::default();
        fonts.add(swf::Font {
            version: 2,
            id: 21,
            name: swf::SwfStr::from_utf8_str("Label"),
            language: swf::Language::Latin,
            flags: FontFlag::empty(),
            layout: None,
            glyphs: vec![swf::Glyph {
                code: 32,
                advance: 256,
                bounds: None,
                shape_records: vec![],
            }],
        });
        let style = Style::default();
        let (space, width) = fonts.glyph(Some(0), &style, ' ', Some('0'));
        assert_eq!(width, 3.);
        let mut raster = Raster::new(
            Viewport::new(32, 32).unwrap(),
            Output::Stage(Movie::LobbyMenu),
            Default::default(),
        );
        let mut list = CommandList::new();
        fonts.draw(
            space.unwrap(),
            &style,
            (0., 0.),
            &mut Paint {
                list: &mut list,
                raster: &mut raster,
                transform: Default::default(),
            },
        );
        assert_eq!(list.commands.len(), 1);
    }
}
