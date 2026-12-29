//! Measure once after a change to the text, typography or available
//! space. Scroll, selection and focus only change the visible slice.
use super::*;
use fonts::{Glyph, Metrics};

pub(super) const GUTTER: f64 = 2.;

#[derive(Clone)]
pub(super) struct Letter {
    pub offset: usize,
    pub span: usize,
    pub x: f64,
    pub advance: f64,
    pub glyph: Option<Glyph>,
    pub ch: char,
}

#[derive(Clone)]
pub(super) struct Line {
    pub units: Range<usize>,
    pub letters: Range<usize>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub metrics: Metrics,
}

#[derive(Clone)]
pub(super) struct Layout {
    pub lines: Vec<Line>,
    pub letters: Vec<Letter>,
    pub width: f64,
    pub height: f64,
    pub area: Rect,
    pub max_first: usize,
    pub max_x: f64,
}

impl Layout {
    pub fn measure(field: &Field, fonts: &Fonts) -> Self {
        let content = &field.content;
        let mut letters = Vec::with_capacity(content.len);
        let mut chars = content.text.chars().peekable();
        let mut offset = 0;
        let mut metrics = Vec::new();
        for (span_index, span) in content.spans.iter().enumerate() {
            let face = fonts.choose(&span.style);
            metrics.push(fonts.metrics(face, &span.style));
            while offset < span.range.end {
                let Some(c) = chars.next() else {
                    break;
                };
                let mask = |c| if field.masked && c != '\r' { '*' } else { c };
                let (glyph, advance) =
                    fonts.glyph(face, &span.style, mask(c), chars.peek().copied().map(mask));
                letters.push(Letter {
                    offset,
                    span: span_index,
                    x: 0.,
                    advance,
                    glyph,
                    ch: c,
                });
                offset += c.len_utf16();
            }
        }
        let mut lines = Vec::new();
        let mut start = 0;
        let mut width = 0_f64;
        let mut y = 0.;
        let inner = (field.area.width - GUTTER * 2.).max(0.);
        loop {
            let span = letters.get(start).map(|g| g.span);
            let style = span.map_or(&field.style, |i| &content.spans[i].style);
            let mut line_metrics =
                span.map_or_else(|| fonts.metrics(fonts.choose(style), style), |i| metrics[i]);
            let first = start == 0 || letters[start - 1].ch == '\r';
            let left = style.left + if first { style.indent } else { 0. };
            let mut end = start;
            let mut last_break = None;
            let mut x = 0.;
            while let Some(letter) = letters.get(end) {
                if letter.ch == '\r' {
                    end += 1;
                    break;
                }
                if field.wrap
                    && x + letter.advance + left + style.right > inner
                    && end > start
                    && letter.ch != ' '
                {
                    end = last_break.unwrap_or(end);
                    break;
                }
                end += 1;
                x += letter.advance;
                if matches!(letter.ch, ' ' | '\t' | '-') {
                    last_break = Some(end);
                }
            }
            x = 0.;
            for g in &mut letters[start..end] {
                g.x = x;
                x += g.advance;
                let other = metrics[g.span];
                line_metrics.ascent = line_metrics.ascent.max(other.ascent);
                line_metrics.descent = line_metrics.descent.max(other.descent);
                line_metrics.leading = line_metrics.leading.max(other.leading);
            }
            let units = letters.get(start).map_or(content.len, |g| g.offset)
                ..letters.get(end).map_or(content.len, |g| g.offset);
            width = width.max(x + left + style.right);
            lines.push(Line {
                units,
                letters: start..end,
                x: left,
                y,
                width: x,
                metrics: line_metrics,
            });
            y += line_metrics.step();
            if end == letters.len() && (start == end || letters[end - 1].ch != '\r') {
                break;
            }
            start = end;
        }
        // A single line includes its paragraph leading. Following lines
        // already include it in their y origin. A trailing empty line is
        // clickable in an editable field but adds no ink to a label.
        let height = lines.iter().enumerate().fold(0_f64, |height, (i, line)| {
            if !field.editable && line.letters.is_empty() && i + 1 == lines.len() {
                height
            } else {
                let extra = if i == 0 { line.metrics.leading } else { 0. };
                height.max(line.y + line.metrics.height() + extra)
            }
        });
        let mut area = field.area;
        if field.horizontal != Alignment::Fixed {
            if !field.wrap {
                area.width = width + 2. * GUTTER;
                let spare = field.area.width - area.width;
                area.x += match field.horizontal {
                    Alignment::Center => spare / 2.,
                    Alignment::Right => spare,
                    _ => 0.,
                };
            }
            area.height = height + 2. * GUTTER;
        }
        let visible = (area.height - 2. * GUTTER).max(0.);
        let max_first = lines
            .iter()
            .position(|line| height - line.y <= visible + 0.01)
            .unwrap_or(lines.len() - 1);
        let max_x = if field.wrap {
            0.
        } else {
            (width - area.width + 2. * GUTTER).max(0.)
        };
        let space = (visible - height).max(0.);
        let offset_y = GUTTER
            + area.y
            + match field.vertical {
                Vertical::Top => 0.,
                Vertical::Center => swf::Twips::from_pixels(space / 2.).to_pixels(),
                Vertical::Bottom => space,
            };
        for line in &mut lines {
            let style = letters
                .get(line.letters.start)
                .map_or(&field.style, |g| &content.spans[g.span].style);
            let free = (area.width - 2. * GUTTER - line.width - line.x - style.right).max(0.);
            line.x += area.x
                + GUTTER
                + match style.align {
                    TextAlign::Right => free,
                    TextAlign::Center => (geometry::grid(free) / 2).to_pixels(),
                    _ => 0.,
                };
            line.y += offset_y;
        }
        Self {
            lines,
            letters,
            width,
            height,
            area,
            max_first,
            max_x,
        }
    }

    pub fn first(&self, field: &Field) -> usize {
        field.first.min(self.max_first)
    }
    pub fn scroll_x(&self, field: &Field) -> f64 {
        field.scroll_x.clamp(0., self.max_x)
    }
    pub fn scroll_y(&self, field: &Field) -> f64 {
        self.lines[self.first(field)].y - self.lines[0].y
    }
    pub fn bottom(&self, field: &Field) -> usize {
        let max_y = self.area.bottom() - GUTTER + self.scroll_y(field);
        self.lines
            .partition_point(|line| line.y + line.metrics.height() <= max_y + 0.01)
            .saturating_sub(1)
            .max(self.first(field))
    }
    pub fn line_at(&self, field: &Field, y: f64) -> usize {
        let y = y + self.scroll_y(field);
        self.lines
            .partition_point(|line| line.y <= y)
            .saturating_sub(1)
    }
    pub fn line_for(&self, offset: usize) -> usize {
        self.lines
            .partition_point(|line| line.units.start <= offset)
            .saturating_sub(1)
    }
    pub fn char_bounds(&self, field: &Field, offset: usize) -> Rect {
        let line = &self.lines[self.line_for(offset)];
        let cell = self.letters[line.letters.clone()]
            .iter()
            .find(|g| g.offset + g.ch.len_utf16() > offset);
        Rect {
            x: line.x - self.scroll_x(field) + cell.map_or(line.width, |g| g.x),
            y: line.y - self.scroll_y(field),
            width: cell.map_or(1., |g| g.advance),
            height: line.metrics.height(),
        }
    }
    pub fn hit(&self, field: &Field, x: f64, y: f64) -> Option<&Letter> {
        if !self.area.contains(x, y) {
            return None;
        }
        let line = &self.lines[self.line_at(field, y)];
        let top = line.y - self.scroll_y(field);
        if y < top || y > top + line.metrics.step() {
            return None;
        }
        let x = x + self.scroll_x(field) - line.x;
        self.letters[line.letters.clone()]
            .iter()
            .find(|g| x >= g.x && x < g.x + g.advance)
    }
    pub fn cursor_at(&self, field: &Field, x: f64, y: f64) -> usize {
        let line = &self.lines[self.line_at(field, y)];
        let x = x + self.scroll_x(field) - line.x;
        for g in &self.letters[line.letters.clone()] {
            if x < g.x + 0.5 * g.advance || g.ch == '\r' {
                return g.offset;
            }
        }
        line.units.end
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_and_line_measurements_share_wrapping_and_offsets() {
        let fonts = Fonts::default();
        let field = Field {
            wrap: true,
            multiline: true,
            area: Rect::size(22., 16.),
            content: Content::plain("ab c🌐\r".into(), &Style::default()),
            ..Field::default()
        };
        let lines = field.lines(&fonts);
        assert_eq!(lines.lines.len(), 3);
        assert_eq!(lines.lines[1].units, 3..7);
        let r = lines.char_bounds(&field, 4);
        assert_eq!(lines.cursor_at(&field, r.x + 1., r.y + 1.), 4);
        assert_eq!(lines.cursor_at(&field, r.right() - 1., r.y + 1.), 6);
        assert_eq!(lines.max_first, 2);
        assert_eq!(lines.bottom(&field), 0);
    }

    #[test]
    fn centered_labels_keep_spaces_and_use_only_paragraph_leading() {
        let fonts = Fonts::default();
        let style = Style {
            leading: -2.,
            ..Style::default()
        };
        let layout = |label: &str| {
            let field = Field {
                area: Rect::size(242.9, 41.),
                multiline: true,
                vertical: Vertical::Center,
                style: style.clone(),
                content: Content::plain(label.into(), &style),
                ..Field::default()
            };
            Layout::measure(&field, &fonts)
        };
        let one = layout("Map");
        let spaces = layout("Names on map");
        let two = layout("Names\ron map");
        let first = &one.lines[0];
        assert_eq!(first.y, spaces.lines[0].y);
        assert!(first.y > GUTTER);
        assert_eq!(first.metrics.leading, -2.);
        assert_eq!(one.height, first.metrics.height() - 2.);
        assert_eq!(
            geometry::grid(two.lines[1].y - two.lines[0].y),
            geometry::grid(one.height)
        );
        assert!(first.y > two.lines[0].y);
        assert_eq!(one.height, layout("Map\r").height);
    }
}
