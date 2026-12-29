use super::*;

pub(in crate::ui) enum Caret {
    Unfocused,
    Hidden,
    Visible,
}

impl Field {
    pub fn draw(&self, fonts: &Fonts, mut paint: Paint<'_>, caret: Caret) {
        let layout = self.lines(fonts);
        let area = layout.area;
        if area.width <= 0. || area.height <= 0. {
            return;
        }
        let transform = paint.transform.matrix;
        let tint = paint.transform.color_transform;
        let rect = |r: Rect| {
            transform * translate(r.x, r.y) * Matrix::scale(r.width as f32, r.height as f32)
        };
        if let Some(color) = self.background {
            paint.list.draw_rect(&tint * color, rect(area));
        }
        if let Some(color) = self.border {
            paint.list.draw_line_rect(&tint * color, rect(area));
        }
        let show_caret =
            matches!(caret, Caret::Visible) && self.editable && self.selection.range().is_empty();
        if self.content.len == 0 && !show_caret {
            return;
        }
        // Skip a stencil for labels that fit, including a subpixel
        // margin for the glyph overhang. Clipping is essential for edits.
        let clip = layout.width > area.width - 2. || layout.height > area.height - 2.;
        if clip {
            paint.list.push_mask();
            paint.list.draw_rect(Color::WHITE, rect(area));
            paint.list.activate_mask();
        }
        let sx = layout.scroll_x(self);
        let sy = layout.scroll_y(self);
        let selection = if matches!(caret, Caret::Unfocused) {
            0..0
        } else {
            self.selection.range()
        };
        for line in &layout.lines[layout.first(self)..] {
            let top = line.y - sy;
            if top >= area.bottom() {
                break;
            }
            let baseline = top + line.metrics.ascent;
            for g in &layout.letters[line.letters.clone()] {
                let x = line.x + g.x - sx;
                if x + g.advance < area.x || x > area.right() {
                    continue;
                }
                let style = &self.content.spans[g.span].style;
                if selection.contains(&g.offset) {
                    let r = Rect {
                        x,
                        y: top,
                        width: g.advance,
                        height: line.metrics.height(),
                    };
                    paint
                        .list
                        .draw_rect(&tint * Color::from_rgb(0x356fa5, 224), rect(r));
                }
                if let Some(glyph) = g.glyph {
                    fonts.draw(glyph, style, (x, baseline), &mut paint);
                }
                if style.underline {
                    paint.list.draw_rect(
                        &tint * style.color,
                        rect(Rect {
                            x,
                            y: baseline + 1.,
                            width: g.advance,
                            height: 1.,
                        }),
                    );
                }
            }
        }
        if show_caret {
            let mut r = layout.char_bounds(self, self.selection.caret);
            r.width = 1.;
            if let Some(r) = area.intersection(r) {
                paint.list.draw_rect(&tint * self.style.color, rect(r));
            }
        }
        if clip {
            paint.list.deactivate_mask();
            paint.list.draw_rect(Color::WHITE, rect(area));
            paint.list.pop_mask();
        }
    }
}
