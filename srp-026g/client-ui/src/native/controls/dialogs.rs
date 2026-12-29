//! The dialogs over a movie: one at a time in the middle of the window
//! over a dark backdrop, the others waiting their turn. A closed one
//! shrinks and fades before it is gone.
use crate::native::motion::{Ease, Span, Step, Tween};
use crate::ui::{Clip, Item, Point, Scene, Symbol};
use std::collections::VecDeque;
use ui_model::Reply;

/// How long a closed dialog takes to go, and how small it gets.
const CLOSING: f64 = 0.1;
const SHRUNK: f64 = 0.9;

pub(crate) trait Body {
    fn node(&self) -> Item;
    /// Lays out its words. It is placed by the size it had before, which
    /// the art gave it, and in the middle again when the window changes.
    fn fill(&mut self, scene: &Scene<'_>) -> Reply<()>;
}

/// Tells a dialog from one closed before it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct DialogId(u32);

struct Closing<B> {
    id: DialogId,
    body: B,
    /// Its scale, alpha and place.
    leave: Tween<[f64; 4]>,
}

pub(crate) struct Dialogs<B> {
    layer: Item,
    backdrop: Clip,
    /// The window the backdrop was last fitted to.
    fitted: Option<(u32, u32)>,
    scale: f64,
    open: Option<(DialogId, B)>,
    waiting: VecDeque<(DialogId, B)>,
    closing: Vec<Closing<B>>,
    made: u32,
}

impl<B: Body> Dialogs<B> {
    /// Over everything in the movie, by the window's pixels.
    pub fn new(scene: &Scene<'_>, backdrop: Symbol) -> Reply<Self> {
        let layer = scene.group(scene.window(), "dialogs")?;
        let backdrop = scene.spawn(layer, backdrop, "backdrop")?;
        scene.show(backdrop, false)?;
        Ok(Self {
            layer,
            backdrop,
            fitted: None,
            scale: 1.,
            open: None,
            waiting: VecDeque::new(),
            closing: Vec::new(),
            made: 0,
        })
    }

    /// Where a new dialog's nodes go.
    pub fn layer(&self) -> Item {
        self.layer
    }

    pub fn backdrop(&self) -> Option<Item> {
        self.open.is_some().then_some(self.backdrop.into())
    }

    /// The one that takes the keys.
    pub fn open(&self) -> Option<&B> {
        self.open.as_ref().map(|(_, body)| body)
    }

    /// Any dialog still in the picture, one going away included.
    pub fn get_mut(&mut self, id: DialogId) -> Option<&mut B> {
        self.open
            .iter_mut()
            .map(|(id, body)| (*id, body))
            .chain(self.closing.iter_mut().map(|c| (c.id, &mut c.body)))
            .find(|&(other, _)| other == id)
            .map(|(_, body)| body)
    }

    pub fn open_mut(&mut self) -> Option<&mut B> {
        self.open.as_mut().map(|(_, body)| body)
    }

    pub fn is_open(&self, id: DialogId) -> bool {
        self.open.as_ref().is_some_and(|(open, _)| *open == id)
    }

    /// Every dialog in the picture.
    pub fn shown(&self) -> impl Iterator<Item = (DialogId, &B)> {
        self.open
            .iter()
            .map(|(id, body)| (*id, body))
            .chain(self.closing.iter().map(|c| (c.id, &c.body)))
    }

    /// Shows a dialog made in this layer, after the ones before it.
    pub fn ask(&mut self, scene: &Scene<'_>, body: B) -> Reply<()> {
        self.made += 1;
        let next = (DialogId(self.made), body);
        if self.open.is_some() {
            scene.show(next.1.node(), false)?;
            self.waiting.push_back(next);
            return Ok(());
        }
        scene.show(self.backdrop, true)?;
        scene.raise(self.backdrop)?;
        self.present(scene, next)
    }

    fn present(&mut self, scene: &Scene<'_>, (id, mut body): (DialogId, B)) -> Reply<()> {
        let node = body.node();
        scene.show(node, true)?;
        scene.raise(node)?;
        scene.scale(node, self.scale)?;
        let middle = self.middle(scene, node);
        scene.place(node, middle.x.trunc(), middle.y.trunc())?;
        if self.fitted != Some(scene.window_size()) {
            self.fit(scene, node)?;
        }
        body.fill(scene)?;
        self.open = Some((id, body));
        Ok(())
    }

    /// The top left that puts a dialog in the middle of the window.
    fn middle(&self, scene: &Scene<'_>, node: Item) -> Point {
        let (width, height) = scene.window_size();
        let area = scene.area_in(node, scene.window());
        Point {
            x: f64::from(width) / 2. - area.width / 2.,
            y: f64::from(height) / 2. - area.height / 2.,
        }
    }

    /// The backdrop over the whole window, and a dialog in its middle.
    fn fit(&mut self, scene: &Scene<'_>, node: Item) -> Reply<()> {
        let size = scene.window_size();
        self.fitted = Some(size);
        scene.widen(self.backdrop, size.0.into())?;
        scene.heighten(self.backdrop, size.1.into())?;
        let middle = self.middle(scene, node);
        scene.place(node, middle.x, middle.y)
    }

    /// The window has another size, and the movie another scale.
    pub fn resize(&mut self, scene: &Scene<'_>, scale: f64) -> Reply<()> {
        self.scale = scale;
        let Some(node) = self.open().map(Body::node) else {
            // Fitted when the next one opens.
            self.fitted = None;
            return Ok(());
        };
        scene.scale(node, scale)?;
        self.fit(scene, node)
    }

    /// Closes the open one and shows the next.
    pub fn close(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let Some((id, body)) = self.open.take() else {
            return Ok(());
        };
        let node = body.node();
        let from = scene.position(node)?;
        let area = scene.area_in(node, scene.window());
        let shrink = (1. - SHRUNK) / 2.;
        let leave = Tween::new(
            Span::seconds(scene.tween_start(), CLOSING),
            Ease::OutSquare,
            [self.scale, 1., from.x, from.y],
            [
                self.scale * SHRUNK,
                0.,
                from.x + area.width * shrink,
                from.y + area.height * shrink,
            ],
        );
        self.closing.push(Closing { id, body, leave });
        match self.waiting.pop_front() {
            Some(next) => self.present(scene, next),
            None => scene.show(self.backdrop, false),
        }
    }

    /// Moves the ones going away, and gives back those that are gone.
    pub fn frame(&mut self, scene: &Scene<'_>) -> Reply<Vec<B>> {
        let mut gone = Vec::new();
        for closing in std::mem::take(&mut self.closing) {
            let node = closing.body.node();
            match closing.leave.at(scene.moment()) {
                Step::Waiting => {}
                Step::Running([scale, alpha, x, y]) => {
                    scene.scale(node, scale)?;
                    scene.fade(node, alpha)?;
                    scene.place(node, x, y)?;
                }
                Step::Finished(_) => {
                    scene.remove(node)?;
                    gone.push(closing.body);
                    continue;
                }
            }
            self.closing.push(closing);
        }
        Ok(gone)
    }
}
