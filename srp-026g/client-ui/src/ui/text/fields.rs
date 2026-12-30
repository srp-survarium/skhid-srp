//! Public text field properties. Snapshot scalar values before allocating
//! a reply so no handler can borrow a field across a callback.
use super::*;

fn rgb(c: Color) -> V {
    Number(f64::from(u32::from_be_bytes([0, c.r, c.g, c.b])))
}

impl View {
    fn format_object(&self, s: &Style) -> V {
        let (family, bold, italic) = self.art.fonts.family(s);
        let align = match s.align {
            TextAlign::Center => "center",
            TextAlign::Right => "right",
            TextAlign::Justify => "justify",
            _ => "left",
        };
        self.row(
            "TextFormat",
            &[
                ("font", self.text(&family)),
                ("size", Number(s.size)),
                ("color", rgb(s.color)),
                ("bold", Flag(bold)),
                ("italic", Flag(italic)),
                ("underline", Flag(s.underline)),
                ("align", self.text(align)),
                ("leftMargin", Number(s.left)),
                ("rightMargin", Number(s.right)),
                ("indent", Number(s.indent)),
                ("leading", Number(s.leading)),
                ("kerning", Flag(s.kerning)),
                ("letterSpacing", Number(s.spacing)),
                ("url", self.text(s.href.as_deref().unwrap_or_default())),
                ("target", self.text("")),
            ],
        )
    }

    fn apply_format(&self, s: &mut Style, format: V) {
        let read = |key| self.field(format, key).filter(|v| !v.missing());
        let num = |key| read(key).map(|v| self.number(v)).filter(|n| n.is_finite());
        if let Some(v) = read("font").or_else(|| read("fontFamily")) {
            s.family = Some(self.describe(v));
            s.id = None;
        }
        if let Some(n) = num("size").or_else(|| num("fontSize")) {
            s.size = n.clamp(1., 1024.);
        }
        if let Some(v) = read("color") {
            if let V::Text(_) = v {
                if let Some(c) = markup::rgb(&self.describe(v)) {
                    s.color = c;
                }
            } else {
                s.color = Color::from_rgb(self.int(v) as u32, 255);
            }
        }
        if let Some(v) = read("bold") {
            s.bold = Some(self.truth(v));
        }
        if let Some(v) = read("italic") {
            s.italic = Some(self.truth(v));
        }
        if let Some(v) = read("fontWeight") {
            s.bold = Some(self.describe(v).as_ref() == "bold");
        }
        if let Some(v) = read("fontStyle") {
            s.italic = Some(self.describe(v).as_ref() == "italic");
        }
        if let Some(v) = read("textDecoration") {
            s.underline = self.describe(v).as_ref() == "underline";
        }
        if let Some(v) = read("underline") {
            s.underline = self.truth(v);
        }
        if let Some(v) = read("kerning") {
            s.kerning = self.truth(v);
        }
        if let Some(v) = read("align").or_else(|| read("textAlign")) {
            s.align = markup::alignment(&self.describe(v));
        }
        if let Some(v) = read("url") {
            s.href = Some(self.describe(v));
        }
        if let Some(n) = num("leading") {
            s.leading = n;
        }
        if let Some(n) = num("indent") {
            s.indent = n;
        }
        if let Some(n) = num("leftMargin") {
            s.left = n;
        }
        if let Some(n) = num("rightMargin") {
            s.right = n;
        }
        if let Some(n) = num("letterSpacing") {
            s.spacing = n;
        }
    }

    fn inspect<T>(&self, id: Id, read: impl FnOnce(&Field) -> T) -> Reply<T> {
        self.with_field(id, read).ok_or(Fault::Argument)
    }

    pub(in crate::ui) fn field_read(&self, id: Id, key: &str) -> Reply<Option<V>> {
        let value = match key {
            "text" | "htmlText" | "restrict" => {
                let text = self.inspect(id, |f| match key {
                    "restrict" => f.restrict.clone(),
                    "htmlText" => Some(
                        f.content
                            .raw
                            .clone()
                            .unwrap_or_else(|| f.content.text.clone()),
                    ),
                    _ => Some(f.content.text.clone()),
                })?;
                text.map_or(Null, |s| self.text(&s))
            }
            "defaultTextFormat" => self.format_object(&self.inspect(id, |f| f.style.clone())?),
            "type" | "autoSize" | "verticalAlign" => {
                self.text(self.inspect(id, |field| match key {
                    "type" => {
                        if field.editable {
                            "input"
                        } else {
                            "dynamic"
                        }
                    }
                    "verticalAlign" => match field.vertical {
                        Vertical::Center => "center",
                        Vertical::Bottom => "bottom",
                        Vertical::Top => "top",
                    },
                    _ => match field.horizontal {
                        Alignment::Center => "center",
                        Alignment::Left => "left",
                        Alignment::Right => "right",
                        Alignment::Fixed => "none",
                    },
                })?)
            }
            "styleSheet" => Null,
            "antiAliasType" => self.text("normal"),
            "mouseWheelEnabled" => Flag(true),
            _ => {
                return self.inspect(id, |field| {
                    let lines = || field.lines(&self.art.fonts);
                    Some(match key {
                        "length" => Number(field.content.len as f64),
                        "textColor" => rgb(field.style.color),
                        "selectionBeginIndex" => Number(field.selection.range().start as f64),
                        "selectionEndIndex" => Number(field.selection.range().end as f64),
                        "caretIndex" => Number(field.selection.caret as f64),
                        "numLines" => Number(lines().lines.len() as f64),
                        "scrollV" => Number((1 + lines().first(field)) as f64),
                        "maxScrollV" => Number((1 + lines().max_first) as f64),
                        "bottomScrollV" => Number((1 + lines().bottom(field)) as f64),
                        "scrollH" => Number(lines().scroll_x(field)),
                        "maxScrollH" => Number(lines().max_x.ceil()),
                        "maxChars" => Number(field.max.unwrap_or_default() as f64),
                        "displayAsPassword" => Flag(field.masked),
                        "selectable" => Flag(field.selectable),
                        "multiline" => Flag(field.multiline),
                        "wordWrap" => Flag(field.wrap),
                        "embedFonts" => Flag(field.embed),
                        "border" => Flag(field.border.is_some()),
                        "background" => Flag(field.background.is_some()),
                        "borderColor" => rgb(field.border.unwrap_or(Color::BLACK)),
                        "backgroundColor" => rgb(field.background.unwrap_or(Color::WHITE)),
                        "textWidth" => Number(lines().width),
                        "textHeight" => Number(lines().height),
                        _ => return None,
                    })
                });
            }
        };
        Ok(Some(value))
    }

    /// Plain text in the field's own style. The same text again keeps
    /// the formatting and the selection.
    pub(in crate::ui) fn set_plain_text(&self, id: Id, text: Rc<str>) -> Reply<()> {
        if text.len() > MAX_STRING {
            return Err(Fault::Limit);
        }
        if self.inspect(id, |f| f.content.text == text)? {
            return Ok(());
        }
        let style = self.inspect(id, |f| f.style.clone())?;
        self.edit_field(id, |field| field.set_content(Content::plain(text, &style)))
    }

    /// The style of the letter at this place, or the field's own.
    fn style_at(&self, id: Id, offset: usize) -> Reply<Style> {
        self.inspect(id, |f| {
            f.content
                .spans
                .iter()
                .find(|s| s.range.contains(&offset))
                .map_or_else(|| f.style.clone(), |s| s.style.clone())
        })
    }

    /// Text set from now on looks as the first letter does. The face is
    /// kept by its family: the art's own may hold only the authored text.
    pub(in crate::ui) fn keep_shown_style(&self, id: Id) -> Reply<()> {
        let shown = self.style_at(id, 0)?;
        let (family, bold, italic) = self.art.fonts.family(&shown);
        self.style_text(id, |style| {
            *style = Style {
                id: None,
                family: Some(family),
                bold: Some(bold),
                italic: Some(italic),
                ..shown
            };
        })
    }

    /// Texts one after the other as one, each in its own colour.
    pub(in crate::ui) fn set_runs(&self, id: Id, runs: &[(&str, u32)]) -> Reply<()> {
        let text: String = runs.iter().map(|&(text, _)| text).collect();
        self.set_plain_text(id, text.into())?;
        let mut from = 0;
        for &(text, rgb) in runs {
            let to = from + strings::len(text);
            let color = Color::from_rgb(rgb, 255);
            self.format_text(id, |_| from..to, |style| style.color = color)?;
            from = to;
        }
        Ok(())
    }

    /// Of the first line, which an empty text has too.
    pub(in crate::ui) fn ascent(&self, id: Id) -> Reply<f64> {
        self.inspect(id, |f| f.lines(&self.art.fonts).lines[0].metrics.ascent)
    }

    pub(in crate::ui) fn text_color(&self, id: Id) -> Reply<u32> {
        self.inspect(id, text::Field::color)
    }

    /// Colours the text already shown and what is typed or set later.
    pub(in crate::ui) fn set_text_color(&self, id: Id, rgb: u32) -> Reply<()> {
        let c = Color::from_rgb(rgb, 255);
        self.edit_field(id, |field| {
            field.style.color = c;
            for span in &mut field.content.spans {
                span.style.color = c;
            }
        })
    }

    /// The field takes the room of its text, from this side of its box, or
    /// keeps its own.
    fn fit_text(&self, id: Id, side: Alignment) -> Reply<()> {
        self.edit_field(id, |field| {
            field.horizontal = side;
            field.layout.take();
        })
    }

    /// The first line shown, counted from 0, and whether it changed.
    pub(in crate::ui) fn scroll_text(&self, id: Id, first: usize) -> Reply<bool> {
        self.edit_field(id, |f| {
            let layout = f.lines(&self.art.fonts);
            let next = first.min(layout.max_first);
            let old = layout.first(f);
            f.first = next;
            old != next
        })
    }

    /// The width or height a field has for its text.
    pub(in crate::ui) fn size_text(&self, id: Id, horizontal: bool, pixels: f64) -> Reply<()> {
        let n = swf::Twips::from_pixels(pixels.max(0.)).to_pixels();
        self.edit_field(id, |f| {
            if horizontal {
                f.area.width = n;
            } else {
                f.area.height = n;
            }
            f.layout.take();
        })
    }

    /// Stars in place of the letters, and nothing to copy.
    pub(in crate::ui) fn mask_text(&self, id: Id, masked: bool) -> Reply<()> {
        self.edit_field(id, |f| {
            f.masked = masked;
            f.layout.take();
        })
    }

    pub(in crate::ui) fn limit_text(&self, id: Id, max: Option<usize>) -> Reply<()> {
        self.edit_field(id, |f| f.max = max)
    }

    /// Changes the look of a part of the text already there.
    pub(super) fn format_text(
        &self,
        id: Id,
        range: impl FnOnce(usize) -> Range<usize>,
        apply: impl FnMut(&mut Style),
    ) -> Reply<()> {
        let mut content = self.inspect(id, |f| f.content.clone())?;
        content.format(range(content.len), apply);
        self.edit_field(id, |f| f.set_content(content))
    }

    /// The look of the text set or typed from now on.
    pub(super) fn style_text(&self, id: Id, apply: impl FnOnce(&mut Style)) -> Reply<()> {
        let mut style = self.inspect(id, |f| f.style.clone())?;
        apply(&mut style);
        self.edit_field(id, |f| {
            f.style = style;
            f.layout.take();
        })
    }

    /// The field grows from its centre to fit its text.
    pub(in crate::ui) fn center_text(&self, id: Id) -> Reply<()> {
        self.fit_text(id, Alignment::Center)
    }

    pub(in crate::ui) fn fit_text_from_left(&self, id: Id) -> Reply<()> {
        self.fit_text(id, Alignment::Left)
    }

    /// The width of a field that fits one line of this one's writing in
    /// another size.
    pub(in crate::ui) fn line_room(&self, id: Id, size: f64, text: &str) -> Reply<f64> {
        let style = Style {
            size,
            ..self.inspect(id, |f| f.style.clone())?
        };
        let line = Field {
            content: Content::plain(text.into(), &style),
            style,
            horizontal: Alignment::Left,
            ..Field::default()
        };
        Ok(line.bounds(&self.art.fonts).width)
    }

    pub(in crate::ui) fn field_write(&self, id: Id, key: &str, value: V) -> Reply<bool> {
        match key {
            "text" | "htmlText" => {
                let text = if value.missing() {
                    "".into()
                } else {
                    self.describe(value)
                };
                if text.len() > MAX_STRING {
                    return Err(Fault::Limit);
                }
                // Reassigning the displayed text preserves formatting and
                // selection. With a sheet, both entry points accept styled
                // labels. Ordinary text fields still treat '<' literally.
                let sheet = self.field(Object(id), "styleSheet").unwrap_or_default();
                if key == "text" && sheet.missing() {
                    self.set_plain_text(id, text)?;
                    return Ok(true);
                }
                if key == "text" && self.inspect(id, |f| f.content.text == text)? {
                    return Ok(true);
                }
                let style = self.inspect(id, |f| f.style.clone())?;
                let content = Content::html(text, &style, |style, tag| {
                    if let Some(format) = self.field(sheet, tag) {
                        self.apply_format(style, format);
                    }
                });
                self.edit_field(id, |field| field.set_content(content))?;
            }
            "scrollV" | "scrollH" => {
                let n = self.number(value);
                let changed = if key == "scrollV" {
                    self.scroll_text(id, (n as usize).saturating_sub(1))?
                } else {
                    self.edit_field(id, |f| {
                        let layout = f.lines(&self.art.fonts);
                        let next = n.max(0.).min(layout.max_x);
                        let old = layout.scroll_x(f);
                        f.scroll_x = next;
                        old != next
                    })?
                };
                if changed {
                    self.notify(id, "scroll", true)?;
                }
            }
            "width" | "height" => {
                self.size_text(id, key == "width", self.number(value))?;
            }
            "autoSize" => {
                let side = match self.describe(value).as_ref() {
                    "left" => Alignment::Left,
                    "right" => Alignment::Right,
                    "center" => Alignment::Center,
                    _ => Alignment::Fixed,
                };
                self.fit_text(id, side)?;
            }
            "type" | "verticalAlign" | "restrict" => {
                let s = self.describe(value);
                self.edit_field(id, |field| {
                    match key {
                        "type" => field.editable = s.as_ref() == "input",
                        "verticalAlign" => {
                            field.vertical = match s.as_ref() {
                                "center" => Vertical::Center,
                                "bottom" => Vertical::Bottom,
                                _ => Vertical::Top,
                            }
                        }
                        _ => field.restrict = (!value.missing()).then_some(s),
                    }
                    field.layout.take();
                })?;
            }
            "displayAsPassword" => self.mask_text(id, self.truth(value))?,
            "wordWrap" | "multiline" | "selectable" | "embedFonts" | "background" | "border" => {
                let flag = self.truth(value);
                let saved = match key {
                    "background" => "backgroundColor",
                    _ => "borderColor",
                };
                let color = self
                    .field(Object(id), saved)
                    .map(|v| Color::from_rgb(self.int(v) as u32, 255));
                self.edit_field(id, |f| {
                    match key {
                        "wordWrap" => f.wrap = flag,
                        "multiline" => f.multiline = flag,
                        "selectable" => f.selectable = flag,
                        "embedFonts" => f.embed = flag,
                        "background" => {
                            f.background = flag.then_some(color.unwrap_or(Color::WHITE))
                        }
                        _ => f.border = flag.then_some(color.unwrap_or(Color::BLACK)),
                    }
                    f.layout.take();
                })?;
            }
            "maxChars" => {
                let count = self.int(value);
                self.limit_text(id, (count > 0).then_some(count as usize))?;
            }
            "borderColor" | "backgroundColor" | "textColor" => {
                let c = Color::from_rgb(self.int(value) as u32, 255);
                self.edit_field(id, |field| match key {
                    "backgroundColor" => field.background = field.background.map(|_| c),
                    "borderColor" => field.border = field.border.map(|_| c),
                    _ => {
                        field.style.color = c;
                        for span in &mut field.content.spans {
                            span.style.color = c;
                        }
                    }
                })?;
                if key != "textColor" {
                    self.write_field(Object(id), key, rgb(c))?;
                }
            }
            "defaultTextFormat" => {
                self.style_text(id, |style| self.apply_format(style, value))?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub(in crate::ui) fn text_method(&self, id: Id, method: Name, args: &[V]) -> Reply {
        let first = arg(args, 0);
        let n = |i| self.int(arg(args, i)).max(0) as usize;
        let fonts = &self.art.fonts;
        match method {
            "setSelection" => self.select_text(
                id,
                Selection {
                    anchor: n(0),
                    caret: n(1),
                },
            )?,
            "appendText" | "replaceText" | "replaceSelectedText" => {
                let range = match method {
                    "appendText" => self.inspect(id, |f| f.content.len..f.content.len)?,
                    "replaceSelectedText" => self.inspect(id, |f| f.selection.range())?,
                    _ => n(0)..n(1),
                };
                let replacement = self.describe(if method == "replaceText" {
                    arg(args, 2)
                } else {
                    first
                });
                self.replace_text(id, range, &replacement)?;
            }
            "setTextFormat" => {
                let whole = args.len() < 3 || self.int(arg(args, 2)) < 0;
                self.format_text(
                    id,
                    |len| n(1)..if whole { len } else { n(2) },
                    |s| self.apply_format(s, first),
                )?;
            }
            "getTextFormat" => {
                return Ok(self.format_object(&self.style_at(id, n(0))?));
            }
            "getCharBoundaries" => {
                let i = n(0);
                let rect = self.inspect(id, |f| {
                    (i < f.content.len).then(|| f.lines(fonts).char_bounds(f, i))
                })?;
                return Ok(rect.map_or(Null, |r| self.rectangle(r)));
            }
            "getCharIndexAtPoint" | "getLineIndexAtPoint" => {
                let (x, y) = (self.number(first), self.number(arg(args, 1)));
                return self.inspect(id, |f| {
                    let layout = f.lines(fonts);
                    let pos = if method == "getCharIndexAtPoint" {
                        layout.hit(f, x, y).map(|letter| letter.offset)
                    } else {
                        layout.area.contains(x, y).then(|| layout.line_at(f, y))
                    };
                    Number(pos.map_or(-1., |i| i as f64))
                });
            }
            "getLineIndexOfChar" | "getParagraphLength" | "getFirstCharInParagraph" => {
                let i = n(0);
                return self.inspect(id, |f| {
                    if i > f.content.len {
                        return Number(-1.);
                    }
                    if method == "getLineIndexOfChar" {
                        return Number(f.lines(fonts).line_for(i) as f64);
                    }
                    let mut start = 0;
                    for p in f.content.text.split_inclusive('\r') {
                        let size = strings::len(p);
                        if start + size > i {
                            return Number(if method == "getParagraphLength" {
                                size
                            } else {
                                start
                            } as f64);
                        }
                        start += size;
                    }
                    Number(0.)
                });
            }
            _ => {
                let i = n(0);
                let line = self
                    .inspect(id, |f| f.lines(fonts).lines.get(i).cloned())?
                    .ok_or(Fault::Range)?;
                return Ok(match method {
                    "getLineLength" => Number(line.units.len() as f64),
                    "getLineOffset" => Number(line.units.start as f64),
                    "getLineText" => self.text(&self.inspect(id, |f| {
                        strings::range(&f.content.text, line.units.start, line.units.end)
                    })?),
                    "getLineMetrics" => self.row(
                        "TextLineMetrics",
                        &[
                            ("x", Number(line.x)),
                            ("width", Number(line.width)),
                            ("height", Number(line.metrics.step())),
                            ("ascent", Number(line.metrics.ascent)),
                            ("descent", Number(line.metrics.descent)),
                            ("leading", Number(line.metrics.leading)),
                        ],
                    ),
                    _ => return Err(Fault::UnknownMethod),
                });
            }
        }
        Ok(Undefined)
    }
}
