//! Device text such as the network diagnostics has no outlines in the
//! archive. Use the same portable Noto subset on every platform. The
//! immutable face is shared, but each renderer owns its own shape handles.
use super::*;
use ruffle_render::shape_utils::{DistilledShape, DrawCommand, DrawPath, FillRule};
use std::io::Read;
use std::sync::LazyLock;
use swf::{Point, Rectangle};
use ttf_parser::{Face, GlyphId, OutlineBuilder};

static DATA: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let source = include_bytes!("../../../../assets/notosans.subset.ttf.deflate");
    let mut font = Vec::new();
    flate2::read::DeflateDecoder::new(&source[..])
        .read_to_end(&mut font)
        .expect("bundled Noto Sans font");
    font
});

static FONT: LazyLock<Face<'static>> =
    LazyLock::new(|| Face::parse(&DATA, 0).expect("bundled Noto Sans face"));

#[derive(Default)]
pub(super) struct Fallback(RefCell<FxHashMap<GlyphId, Option<ShapeHandle>>>);

pub(super) fn em() -> f64 {
    f64::from(FONT.units_per_em())
}

pub(super) fn metrics() -> (f64, f64, f64) {
    (
        f64::from(FONT.ascender()) / em(),
        -f64::from(FONT.descender()) / em(),
        f64::from(FONT.line_gap()) / em(),
    )
}

pub(super) fn lookup(c: char, next: Option<char>) -> Option<(GlyphId, f64)> {
    let glyph = FONT.glyph_index(c)?;
    let advance = FONT.glyph_hor_advance(glyph)?;
    let kern = next
        .and_then(|n| {
            let other = FONT.glyph_index(n)?;
            FONT.tables()
                .kern?
                .subtables
                .into_iter()
                .filter(|s| s.horizontal && !s.has_state_machine)
                .find_map(|s| s.glyphs_kerning(glyph, other))
        })
        .unwrap_or(0);
    Some((glyph, f64::from(advance) + f64::from(kern)))
}

#[derive(Default)]
struct Path(Vec<DrawCommand>);

fn point(x: f32, y: f32) -> Point<Twips> {
    Point::new(Twips::new(x as i32), Twips::new(-y as i32))
}

impl OutlineBuilder for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(DrawCommand::MoveTo(point(x, y)));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(DrawCommand::LineTo(point(x, y)));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.0.push(DrawCommand::QuadraticCurveTo {
            control: point(cx, cy),
            anchor: point(x, y),
        });
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.0.push(DrawCommand::CubicCurveTo {
            control_a: point(ax, ay),
            control_b: point(bx, by),
            anchor: point(x, y),
        });
    }
    // A filled path closes each contour at the next move or at its end.
    fn close(&mut self) {}
}

impl Fallback {
    pub(super) fn shape(&self, id: GlyphId, raster: &mut dyn RenderBackend) -> Option<ShapeHandle> {
        self.0
            .borrow_mut()
            .entry(id)
            .or_insert_with(|| {
                let mut path = Path::default();
                let rect = FONT.outline_glyph(id, &mut path)?;
                let bounds = Rectangle {
                    x_min: Twips::new(i32::from(rect.x_min)),
                    x_max: Twips::new(i32::from(rect.x_max)),
                    y_min: Twips::new(-i32::from(rect.y_max)),
                    y_max: Twips::new(-i32::from(rect.y_min)),
                };
                let ink = swf::FillStyle::Color(Color::WHITE);
                Some(raster.register_shape(
                    DistilledShape {
                        id: 0,
                        paths: vec![DrawPath::Fill {
                            style: &ink,
                            commands: path.0,
                            winding_rule: FillRule::NonZero,
                        }],
                        shape_bounds: bounds,
                        edge_bounds: bounds,
                    },
                    &Outlines,
                ))
            })
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fallback_has_outlines_for_diagnostics_and_localized_text() {
        for c in "Ping0123ЖЄїґąź".chars() {
            let (id, advance) = lookup(c, None).unwrap();
            let mut outline = Path::default();
            assert!(advance > 0.);
            assert!(FONT.outline_glyph(id, &mut outline).is_some());
            assert!(!outline.0.is_empty());
        }
    }
}
