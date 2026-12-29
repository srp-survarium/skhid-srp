//! What a native screen may do to the picture. A handle names a node the
//! screen made or found by its authored name; its kind is fixed when the
//! handle is made, so no operation is looked up or refused at run time.
//! A screen keeps handles only to nodes still in the tree.
use super::*;
use crate::ui::text::{Edited, Face, Height, Lines, Selection};
use swf::{DropShadowFilterFlags, Fixed8, Fixed16, GlowFilterFlags};

mod art_space;
mod game;
mod input;
mod layout;
mod order;
mod text;
mod timeline;
pub(crate) use input::Point;
pub(in crate::ui) use timeline::{FrameClock, Playing};
pub(crate) use timeline::{Moment, Section, Then, TweenStart};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Item(Id);

/// A sprite of the movie with its own frames.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Clip(Item);

/// A text field of the movie.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Label(Item);

/// A shape the screen draws itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Canvas(Item);

/// An exported symbol of the movie, resolved once by its linkage name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Symbol(u16);

macro_rules! items {
    ($($kind:ident)*) => {$(
        impl From<$kind> for Item {
            fn from(value: $kind) -> Self {
                value.0
            }
        }
    )*};
}
items!(Clip Label Canvas);

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A node's own colour: the art's, or one colour over every pixel of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tint {
    Authored,
    Solid(u32),
}

impl From<Tint> for ColorTransform {
    fn from(tint: Tint) -> Self {
        match tint {
            Tint::Authored => Self::IDENTITY,
            Tint::Solid(rgb) => {
                let [_, r, g, b] = rgb.to_be_bytes();
                Self {
                    r_multiply: Fixed8::ZERO,
                    g_multiply: Fixed8::ZERO,
                    b_multiply: Fixed8::ZERO,
                    a_multiply: Fixed8::ONE,
                    r_add: r.into(),
                    g_add: g.into(),
                    b_add: b.into(),
                    a_add: 0,
                }
            }
        }
    }
}

/// The drawing of one canvas, in its own pixels.
pub(crate) struct Pen<'a>(&'a mut graphics::Drawing);

impl Pen<'_> {
    pub fn fill(&mut self, rgb: u32, alpha: f64) {
        self.0.begin_fill(rgb, alpha);
    }

    pub fn end_fill(&mut self) {
        self.0.end_fill();
    }

    pub fn stroke(&mut self, width: f64, rgb: u32, alpha: f64) {
        self.0.stroke(width, rgb, alpha);
    }

    pub fn no_stroke(&mut self) {
        self.0.stroke(f64::NAN, 0, 1.);
    }

    pub fn move_to(&mut self, x: f64, y: f64) {
        self.0.move_to(x, y);
    }

    pub fn line_to(&mut self, x: f64, y: f64) {
        self.0.line_to(x, y);
    }

    pub fn curve_to(&mut self, cx: f64, cy: f64, x: f64, y: f64) {
        self.0.curve_to(cx, cy, x, y);
    }

    pub fn circle(&mut self, x: f64, y: f64, radius: f64) {
        self.0.circle(x, y, radius);
    }

    pub fn polygon(&mut self, points: &[[f64; 2]]) {
        if let Some((&[x, y], rest)) = points.split_first() {
            self.move_to(x, y);
            for &[x, y] in rest {
                self.line_to(x, y);
            }
        }
    }
}

/// What a test or a trace may read of a node.
#[derive(Clone, PartialEq, Debug)]
pub struct NodeView {
    pub visible: bool,
    pub x: f64,
    pub y: f64,
    /// What it covers in its parent, hidden parts included.
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    pub alpha: f64,
    /// A clip's frame, from 0.
    pub frame: Option<usize>,
    pub text: Option<String>,
    pub text_color: Option<u32>,
    pub children: usize,
    /// The middle of its box, in the window's pixels.
    pub centre: (f64, f64),
}

pub(crate) struct Scene<'a>(pub(in crate::ui) &'a View);

impl Scene<'_> {
    pub fn root(&self) -> Item {
        Item(self.0.root)
    }

    /// The view's clock: it moves only as the game advances the movie.
    pub fn now(&self) -> Duration {
        self.0.elapsed()
    }

    pub fn symbol(&self, linkage: &str) -> Reply<Symbol> {
        self.0
            .art
            .symbols
            .get(linkage)
            .copied()
            .map(Symbol)
            .ok_or(Fault::Artwork)
    }

    fn adopt(&self, parent: Item, child: V, name: &str) -> Reply<Item> {
        let child = child.id().ok_or(Fault::Target)?;
        self.0.update(child, |d| d.name = name.to_owned())?;
        self.0
            .attach(parent.0, child, self.0.children(parent.0).len())?;
        Ok(Item(child))
    }

    /// An empty node above the parent's other children.
    pub fn group(&self, parent: Item, name: &str) -> Reply<Item> {
        self.adopt(parent, self.0.new_visual("Sprite", &[])?, name)
    }

    pub fn canvas(&self, parent: Item, name: &str) -> Reply<Canvas> {
        self.adopt(parent, self.0.new_visual("Shape", &[])?, name)
            .map(Canvas)
    }

    /// An instance of a sprite symbol, playing its frames as authored.
    pub fn spawn(&self, parent: Item, symbol: Symbol, name: &str) -> Reply<Clip> {
        self.0.art.sprite(symbol.0).map_err(|_| Fault::Artwork)?;
        let child = self.0.instance_of(symbol.0)?;
        self.adopt(parent, Object(child), name).map(Clip)
    }

    /// A bitmap symbol, smoothed when scaled.
    pub fn picture(&self, parent: Item, symbol: Symbol, name: &str) -> Reply<Item> {
        let image = self.0.linked_image(symbol.0)?;
        let bitmap = self
            .0
            .new_visual("Bitmap", &[image, self.0.text("auto"), Flag(true)])?;
        self.adopt(parent, bitmap, name)
    }

    /// Whether a picture's pixels are blended when it is scaled.
    pub fn smooth(&self, picture: Item, smooth: bool) -> Reply<()> {
        self.0
            .write_field(Object(picture.0), "smoothing", Flag(smooth))?;
        self.0.update(picture.0, |_| ())
    }

    pub fn remove(&self, node: impl Into<Item>) -> Reply<()> {
        let node = node.into();
        let parent = self.0.parent(node.0).ok_or(Fault::Target)?;
        self.0.detach(parent, node.0)?;
        Ok(())
    }

    fn named(&self, parent: Item, name: &str) -> impl Iterator<Item = Id> {
        self.0
            .children(parent.0)
            .into_iter()
            .filter(move |&child| self.0.visual(child, |d| d.name == name) == Some(true))
    }

    fn child(&self, parent: Item, name: &str, kind: fn(&Visual) -> bool) -> Option<Item> {
        self.named(parent, name)
            .find(|&id| self.0.visual(id, |d| kind(&d.visual)) == Some(true))
            .map(Item)
    }

    /// A clip the art places under this name on the parent's frame.
    pub fn clip(&self, parent: impl Into<Item>, name: &str) -> Option<Clip> {
        self.child(parent.into(), name, |v| matches!(v, Visual::Clip(_)))
            .map(Clip)
    }

    pub fn label(&self, parent: impl Into<Item>, name: &str) -> Option<Label> {
        self.child(parent.into(), name, |v| matches!(v, Visual::Text(_)))
            .map(Label)
    }

    /// Every child of this name on the clip's current frame.
    pub fn parts(&self, clip: Clip, name: &str) -> Vec<Item> {
        self.named(clip.0, name).map(Item).collect()
    }

    pub fn place(&self, node: impl Into<Item>, x: f64, y: f64) -> Reply<()> {
        let fonts = &self.0.art.fonts;
        self.0.update(node.into().0, |d| {
            d.set_x(x, fonts);
            d.set_y(y, fonts);
        })
    }

    pub fn scale(&self, node: impl Into<Item>, scale: f64) -> Reply<()> {
        self.0.update(node.into().0, |d| {
            d.pose.rescale(false, scale);
            d.pose.rescale(true, scale);
        })
    }

    /// The same place, scale and turn as another node under the same parent.
    pub fn pose_like(&self, node: impl Into<Item>, other: impl Into<Item>) -> Reply<()> {
        let matrix = self
            .0
            .visual(other.into().0, |d| d.pose.matrix())
            .ok_or(Fault::Target)?;
        self.0.update(node.into().0, |d| d.pose = matrix.into())
    }

    pub fn fade(&self, node: impl Into<Item>, alpha: f64) -> Reply<()> {
        self.0.update(node.into().0, |d| d.set_alpha(alpha))
    }

    /// The alpha as drawn, in the picture's 1/256 steps.
    pub fn alpha(&self, node: impl Into<Item>) -> Reply<f64> {
        self.0
            .visual(node.into().0, |d| d.color.a_multiply.to_f64())
            .ok_or(Fault::Target)
    }

    pub fn show(&self, node: impl Into<Item>, visible: bool) -> Reply<()> {
        self.0.update(node.into().0, |d| d.visible = visible)
    }

    pub fn tint(&self, node: impl Into<Item>, tint: Tint) -> Reply<()> {
        self.0.update(node.into().0, |d| d.color = tint.into())
    }

    /// A soft light of one colour around the node.
    pub fn glow(&self, node: impl Into<Item>, rgb: u32, alpha: f64, blur: f64) -> Reply<()> {
        let blur = Fixed16::from_f64(blur);
        let glow = swf::GlowFilter {
            color: swf::Color::from_rgb(rgb, (alpha * 255.) as u8),
            blur_x: blur,
            blur_y: blur,
            strength: Fixed8::from_f64(2.),
            flags: GlowFilterFlags::from_passes(1) | GlowFilterFlags::COMPOSITE_SOURCE,
        };
        self.0.update(node.into().0, |d| {
            d.filters = vec![Filter::GlowFilter(Box::new(glow))];
        })
    }

    /// A black shadow straight below the node.
    pub fn shadow(&self, node: impl Into<Item>, distance: f64, blur: f64) -> Reply<()> {
        let blur = Fixed16::from_f64(blur);
        let shadow = swf::DropShadowFilter {
            color: swf::Color::BLACK,
            blur_x: blur,
            blur_y: blur,
            angle: Fixed16::from_f64(90f64.to_radians()),
            distance: Fixed16::from_f64(distance),
            strength: Fixed8::ONE,
            flags: DropShadowFilterFlags::from_passes(1) | DropShadowFilterFlags::COMPOSITE_SOURCE,
        };
        self.0.update(node.into().0, |d| {
            d.filters = vec![Filter::DropShadowFilter(Box::new(shadow))];
        })
    }

    /// The node's box in another node's space, hidden or not.
    pub fn area_in(&self, node: impl Into<Item>, space: impl Into<Item>) -> Area {
        let r = self.0.control_bounds(node.into().0, Some(space.into().0));
        Area {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        }
    }

    pub fn stop(&self, clip: Clip) -> Reply<()> {
        let (_, frame, _) = self.0.clip(clip.0.0).ok_or(Fault::Target)?;
        self.0.set_frame(clip.0.0, frame, Motion::Stop)
    }

    /// Frames count from 0; past the last one is the last.
    pub fn stop_at(&self, clip: Clip, frame: usize) -> Reply<()> {
        let (symbol, ..) = self.0.clip(clip.0.0).ok_or(Fault::Target)?;
        let last = symbol
            .and_then(|symbol| self.0.art.sprite(symbol).ok())
            .map_or(0, |sprite| sprite.frames().saturating_sub(1));
        self.0.set_frame(clip.0.0, frame.min(last), Motion::Stop)
    }

    pub fn set_text(&self, label: Label, text: &str) -> Reply<()> {
        self.0.set_plain_text(label.0.0, text.into())
    }

    pub fn text_color(&self, label: Label) -> Reply<u32> {
        self.0.text_color(label.0.0)
    }

    pub fn set_text_color(&self, label: Label, rgb: u32) -> Reply<()> {
        self.0.set_text_color(label.0.0, rgb)
    }

    pub fn center_text(&self, label: Label) -> Reply<()> {
        self.0.center_text(label.0.0)
    }

    /// Replaces the canvas's drawing.
    pub fn draw(&self, canvas: Canvas, draw: impl FnOnce(&mut Pen<'_>)) -> Reply<()> {
        self.0.update(canvas.0.0, |d| {
            let mut drawing = Box::default();
            draw(&mut Pen(&mut drawing));
            d.drawing = Some(drawing);
        })
    }
}

impl View {
    /// A node by the names from the root down, for tests and traces.
    pub(crate) fn node_view(&self, path: &str) -> Option<NodeView> {
        let scene = Scene(self);
        let mut node = scene.root();
        for name in path.split('.').filter(|name| !name.is_empty()) {
            node = Item(scene.named(node, name).next()?);
        }
        let id = node.0;
        let fonts = &self.art.fonts;
        let (width, height) = scene.size(node);
        let window = self.control_bounds(id, Some(self.stage));
        self.visual(id, |d| {
            let (x, y) = d.position(fonts);
            NodeView {
                visible: d.visible,
                x,
                y,
                width,
                height,
                scale: d.pose.scale().0,
                alpha: d.color.a_multiply.to_f64(),
                frame: match &d.visual {
                    Visual::Clip(clip) => Some(clip.frame),
                    _ => None,
                },
                text: d.field().map(|f| f.shown_text().to_owned()),
                text_color: d.field().map(crate::ui::text::Field::color),
                children: d.children.len(),
                centre: (window.x + window.width / 2., window.y + window.height / 2.),
            }
        })
    }
}
