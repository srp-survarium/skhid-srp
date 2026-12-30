//! Text uses the same laid-out lines for measurement, paint, selection
//! and links. Offset arithmetic is in UTF-16 at the control boundary.
use super::*;
use geometry::{Rect, translate};
use ruffle_render::{
    commands::{CommandHandler, CommandList},
    matrix::Matrix,
    transform::Transform,
};
use std::{cell::OnceCell, ops::Range};
use swf::{Color, TextAlign};

mod captions;
mod columns;
mod editing;
mod fields;
mod fonts;
mod layout;
mod lines;
mod markup;
mod paint;
mod typed;

pub(crate) use captions::Letters;
pub(crate) use editing::Edited;
pub(super) use fonts::Fonts;
use layout::Layout;
use markup::Content;
pub(super) use paint::Caret;
pub(crate) use typed::{Face, Height, Lines};

pub(super) struct Paint<'a> {
    pub raster: &'a mut Raster,
    pub list: &'a mut CommandList,
    pub transform: Transform,
}

#[derive(Clone, Debug, PartialEq)]
struct Style {
    id: Option<u16>,
    family: Option<Rc<str>>,
    bold: Option<bool>,
    italic: Option<bool>,
    size: f64,
    color: Color,
    underline: bool,
    align: TextAlign,
    leading: f64,
    indent: f64,
    left: f64,
    right: f64,
    spacing: f64,
    kerning: bool,
    href: Option<Rc<str>>,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            id: None,
            family: None,
            bold: None,
            italic: None,
            size: 12.,
            color: Color::BLACK,
            underline: false,
            align: TextAlign::Left,
            leading: 0.,
            indent: 0.,
            left: 0.,
            right: 0.,
            spacing: 0.,
            kerning: false,
            href: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Alignment {
    Fixed,
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Vertical {
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct Selection {
    pub anchor: usize,
    pub caret: usize,
}

impl Selection {
    pub fn range(self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    fn clamp(&mut self, len: usize) {
        self.anchor = self.anchor.min(len);
        self.caret = self.caret.min(len);
    }
}

#[derive(Clone)]
pub(super) struct Field {
    area: Rect,
    style: Style,
    content: Content,
    layout: OnceCell<Layout>,
    horizontal: Alignment,
    vertical: Vertical,
    multiline: bool,
    wrap: bool,
    masked: bool,
    editable: bool,
    selectable: bool,
    max: Option<usize>,
    restrict: Option<Rc<str>>,
    selection: Selection,
    first: usize,
    scroll_x: f64,
    background: Option<Color>,
    border: Option<Color>,
    embed: bool,
}

impl Default for Field {
    fn default() -> Self {
        Self {
            area: Rect::size(100., 100.),
            style: Style::default(),
            content: Content::default(),
            layout: OnceCell::new(),
            horizontal: Alignment::Fixed,
            vertical: Vertical::Top,
            multiline: false,
            wrap: false,
            masked: false,
            editable: false,
            selectable: true,
            max: None,
            restrict: None,
            selection: Selection::default(),
            first: 0,
            scroll_x: 0.,
            background: None,
            border: None,
            embed: false,
        }
    }
}

impl Field {
    pub(in crate::ui) fn authored(edit: &swf::EditText<'_>) -> Self {
        let mut style = Style {
            id: edit.font_id(),
            family: edit
                .font_class()
                .map(|name| String::from_utf8_lossy(name.as_bytes()).into()),
            size: edit.height().map_or(12., |n| n.to_pixels()),
            // TextFormat carries RGB. The field and its parent clips
            // supply opacity independently of the authored tint.
            color: Color {
                a: 255,
                ..edit.color().unwrap_or(Color::BLACK)
            },
            ..Style::default()
        };
        if let Some(layout) = edit.layout() {
            style.align = layout.align;
            style.leading = layout.leading.to_pixels();
            style.indent = layout.indent.to_pixels();
            style.left = layout.left_margin.to_pixels();
            style.right = layout.right_margin.to_pixels();
        }
        let initial = edit.initial_text().map_or_else(String::new, |s| {
            String::from_utf8_lossy(s.as_bytes()).into_owned()
        });
        let content = if edit.is_html() {
            Content::html(initial.into(), &style, |_, _| {})
        } else {
            Content::plain(initial.into(), &style)
        };
        Self {
            area: Rect::from_swf(edit.bounds()),
            style,
            content,
            horizontal: if edit.is_auto_size() {
                Alignment::Left
            } else {
                Alignment::Fixed
            },
            multiline: edit.is_multiline(),
            wrap: edit.is_word_wrap(),
            masked: edit.is_password(),
            editable: !edit.is_read_only(),
            selectable: edit.is_selectable(),
            max: edit.max_length().filter(|&n| n > 0).map(usize::from),
            background: edit.has_border().then_some(Color::WHITE),
            border: edit.has_border().then_some(Color::BLACK),
            embed: edit.use_outlines(),
            ..Self::default()
        }
    }

    fn lines(&self, fonts: &Fonts) -> &Layout {
        self.layout.get_or_init(|| Layout::measure(self, fonts))
    }

    pub(in crate::ui) fn bounds(&self, fonts: &Fonts) -> Rect {
        if self.horizontal == Alignment::Fixed {
            self.area
        } else {
            self.lines(fonts).area
        }
    }

    pub(in crate::ui) fn shown_text(&self) -> &str {
        &self.content.text
    }

    pub(in crate::ui) fn color(&self) -> u32 {
        self.style.color.to_rgb()
    }

    fn set_content(&mut self, content: Content) {
        self.selection.clamp(content.len);
        self.content = content;
        self.layout.take();
    }

    pub(in crate::ui) fn accepts_input(&self) -> bool {
        self.editable
    }
    pub(in crate::ui) fn can_copy(&self) -> bool {
        !self.masked && !self.selection.range().is_empty()
    }

    pub(in crate::ui) fn selectable(&self) -> bool {
        self.selectable || self.editable
    }

    pub(in crate::ui) fn char_at(&self, fonts: &Fonts, x: f64, y: f64) -> usize {
        self.lines(fonts).cursor_at(self, x, y)
    }

    pub(in crate::ui) fn link(&self, fonts: &Fonts, x: f64, y: f64) -> Option<Rc<str>> {
        let layout = self.lines(fonts);
        let hit = layout.hit(self, x, y)?;
        let style = &self.content.spans[hit.span].style;
        style.href.as_deref()?.strip_prefix("event:").map(Rc::from)
    }
}

impl Display {
    pub(super) fn field(&self) -> Option<&Field> {
        if let display::Visual::Text(field) = &self.visual {
            Some(field)
        } else {
            None
        }
    }

    fn field_mut(&mut self) -> Option<&mut Field> {
        if let display::Visual::Text(field) = &mut self.visual {
            Some(field)
        } else {
            None
        }
    }
}

impl View {
    pub(in crate::ui) fn with_field<T>(&self, id: Id, read: impl FnOnce(&Field) -> T) -> Option<T> {
        self.visual(id, |display| display.field().map(read))
            .flatten()
    }

    fn edit_field<T>(&self, id: Id, edit: impl FnOnce(&mut Field) -> T) -> Reply<T> {
        self.update(id, |d| d.field_mut().map(edit))?
            .ok_or(Fault::Argument)
    }
}
