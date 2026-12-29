//! Retained display tree. A clip owns its playhead and the exact instance
//! placed at each depth. Painting, measurement and hit testing use the
//! same transforms, child order and clipping rectangles.
use super::*;
use art::{Character, Placed};
use geometry::{Rect, project};
use ruffle_render::{
    backend::{RenderBackend, ViewportDimensions},
    matrix::Matrix,
};
use std::collections::BTreeMap;
use std::time::Duration;
use swf::{BlendMode, ColorTransform, Filter, Twips};

mod hit;
mod lifecycle;
mod paint;
mod pose;
mod properties;
pub(in crate::ui) mod scene;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Motion {
    // An authored timeline advances on its own. isPlaying reports only
    // a play request made by a control.
    Authored,
    Play,
    Stop,
    // A screen's clip plays these frames and knows its own end.
    Section(scene::Playing),
}

#[derive(Default)]
enum FrameCallback {
    #[default]
    Idle,
    Running {
        seek: Option<usize>,
    },
}

pub(super) struct Clip {
    symbol: Option<u16>,
    frame: usize,
    motion: Motion,
    callbacks: BTreeMap<usize, V>,
    callback: FrameCallback,
}

pub(super) enum Visual {
    Group,
    Clip(Clip),
    Art { symbol: u16, ratio: u16 },
    Text(Box<text::Field>),
    Bitmap,
}

pub(super) struct Display {
    name: String,
    parent: Option<Id>,
    children: Vec<Id>,
    placed: Option<Rc<Placed>>,
    pub(super) visual: Visual,
    pub(super) drawing: Option<Box<graphics::Drawing>>,
    pose: pose::Pose,
    color: ColorTransform,
    visible: bool,
    mask: Option<Id>,
    masked: Option<Id>,
    filtered: RefCell<Option<Box<crate::render::FilterCache>>>,
    scroll: Option<Rect>,
    filters: Vec<Filter>,
    blend: BlendMode,
    // Empty and not measured are separate states. A measured empty
    // container should stay cheap during a full screen hit test.
    bounds: Cell<Measure>,
}

type Bounds = swf::Rectangle<Twips>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Extent {
    Layout,
    FilterSource,
    FilterChild,
}

#[derive(Default, Clone, Copy)]
enum Measure {
    #[default]
    Dirty,
    Measured(Option<Bounds>),
}

impl Display {
    fn new(visual: Visual, name: String) -> Self {
        Self {
            name,
            parent: None,
            children: Vec::new(),
            placed: None,
            visual,
            drawing: None,
            pose: Matrix::IDENTITY.into(),
            color: ColorTransform::IDENTITY,
            visible: true,
            mask: None,
            masked: None,
            filtered: RefCell::default(),
            scroll: None,
            filters: Vec::new(),
            blend: BlendMode::Normal,
            bounds: Cell::default(),
        }
    }

    fn clip(symbol: Option<u16>) -> Visual {
        Visual::Clip(Clip {
            symbol,
            frame: 0,
            motion: Motion::Authored,
            callbacks: BTreeMap::new(),
            callback: FrameCallback::Idle,
        })
    }

    pub(in crate::ui) fn trace(&self, pending: &mut Vec<V>) {
        pending.extend(self.parent.map(Object));
        pending.extend(self.children.iter().copied().map(Object));
        pending.extend(self.mask.map(Object));
        pending.extend(self.masked.map(Object));
        if let Visual::Clip(clip) = &self.visual {
            pending.extend(clip.callbacks.values());
        }
    }

    fn local(&self) -> Matrix {
        if let Some(scroll) = self.scroll {
            self.pose.matrix() * geometry::translate(-scroll.x, -scroll.y)
        } else {
            self.pose.matrix()
        }
    }
}

#[derive(Default)]
pub(super) struct Timeline {
    serial: Cell<u32>,
    clock: Cell<scene::FrameClock>,
    // Only multi-frame clips participate in advancement. These are weak
    // handles. Detached, referenced clips can be added back later.
    clips: RefCell<Vec<Id>>,
    staged: RefCell<Vec<Id>>,
    pending: RefCell<indexmap::IndexSet<Id, rustc_hash::FxBuildHasher>>,
}

impl Timeline {
    pub(in crate::ui) fn trace(&self, pending: &mut Vec<V>) {
        pending.extend(self.pending.borrow().iter().copied().map(Object));
    }
    // A clip constructed between ticks has to display its first frame
    // and run that frame's callback before it may advance. The callback
    // often stops the clip (for instance the battery marker).
    fn constructed(&self) {
        self.clips
            .borrow_mut()
            .append(&mut self.staged.borrow_mut());
    }

    pub(in crate::ui) fn retain(&self, live: impl Fn(Id) -> bool) {
        self.clips.borrow_mut().retain(|&id| live(id));
        self.staged.borrow_mut().retain(|&id| live(id));
    }
}

impl Store {
    pub(super) fn visual(&self, id: Id) -> Option<&Display> {
        if let Body::Display(node) = &self.node(id).body {
            Some(node)
        } else {
            None
        }
    }

    fn visual_mut(&mut self, id: Id) -> Reply<&mut Display> {
        if let Body::Display(node) = &mut self.node_mut(id).body {
            Ok(node)
        } else {
            Err(Fault::Target)
        }
    }

    fn invalidate_bounds(&self, id: Id) {
        let mut next = Some(id);
        while let Some(node) = next.and_then(|id| self.visual(id)) {
            node.bounds.set(Measure::Dirty);
            next = node.parent;
        }
    }
}

impl View {
    pub fn open(
        artwork: crate::movie::Artwork,
        viewport: Viewport,
        callbacks: Driver,
        run: native::Run,
    ) -> crate::Result<Self> {
        let movie = artwork.kind;
        if movie == Movie::LobbyMenu && !HAS_GAME_DATA {
            return Err(crate::Error::Movie("lobby game data unavailable"));
        }
        let (art, guides) = art::Art::load(artwork)?;
        let mut store = Store::default();
        let stage_node = Display::new(Visual::Group, "stage".into());
        let stage = store
            .add(Node::new("Stage", Body::Display(Box::new(stage_node))))
            .id()
            .unwrap();
        let chosen = native::program(movie)
            .choose(run)
            .ok_or(crate::Error::Movie("no screen in work"))?;
        let (class, panels): (_, &[Panel]) = match chosen {
            native::Chosen::Panels(panels) => (movie.identity().1, panels),
            native::Chosen::Screen(_) => ("MovieClip", &[]),
        };
        let mut root_node = Display::new(Display::clip(Some(0)), "root1".into());
        root_node.parent = Some(stage);
        let root = store
            .add(Node::new(class, Body::Display(Box::new(root_node))))
            .id()
            .unwrap();
        store.visual_mut(stage)?.children.push(root);
        let mut view = Self {
            movie,
            library: Library::of(panels),
            lobby: (movie == Movie::LobbyMenu).then(ui_model::Lobby::default),
            screen: RefCell::default(),
            store: RefCell::new(store),
            art,
            renderer: RefCell::new(Raster::new(
                viewport,
                crate::render::Output::Stage(movie),
                guides,
            )),
            viewport: Cell::new(viewport),
            stage,
            root,
            art_space: Cell::new(root),
            callbacks,
            timers: RefCell::default(),
            broadcasts: Default::default(),
            input: Default::default(),
            timeline: Default::default(),
            invalidation: Cell::default(),
            depth: Cell::default(),
            left: Cell::new(MAX_CALLS),
            random: Cell::new(0x2744_1075),
            diagnostics: std::env::var_os("SKHID_UI_DIAGNOSTICS").is_some(),
        };
        view.class(class)?;
        view.populate(root, Some(0), 0)?;
        if let native::Chosen::Screen(open) = chosen {
            let screen = open(&Scene(&view))?;
            view.timeline.constructed();
            view.screen = RefCell::new(Some(screen));
            view.read_scale()?;
            view.collect(store::Pass::Full);
            return Ok(view);
        }
        view.create(Object(root), class, &[])?;
        view.notify(root, "added", true)?;
        view.notify(root, "addedToStage", false)?;
        view.timeline.constructed();
        view.broadcast("frameConstructed")?;
        view.flush_frames()?;
        view.broadcast("exitFrame")?;
        for name in ["scaleform.gfx.FocusManager", "scaleform.gfx.Extensions"] {
            if view.library.write(Scope::Shared(name), "host").is_some() {
                view.set(view.class(name)?, "host", Object(stage))?;
            }
        }
        // The bottom bar installs its resize handler during configuration.
        // A global validation here would select the first trader before
        // inventory data arrives.
        let bar = view.get(Object(root), "bottom_panel")?;
        if !bar.missing() {
            view.send(bar, "validateNow", &[])?;
        }
        view.notify(stage, "resize", false)?;
        view.layout()?;
        view.read_scale()?;
        view.collect(store::Pass::Full);
        Ok(view)
    }

    pub fn rate(&self) -> f64 {
        self.art.rate
    }

    pub fn resize(&self, viewport: Viewport) -> crate::Result<()> {
        if viewport != self.viewport.replace(viewport) {
            let (width, height) = viewport.dimensions();
            self.renderer
                .borrow_mut()
                .set_viewport_dimensions(ViewportDimensions {
                    width,
                    height,
                    scale_factor: 1.,
                });
            match self.screen(|screen, scene| screen.resize(scene)) {
                Some(resized) => resized?,
                None => self.notify(self.stage, "resize", false)?,
            }
            self.read_scale()?;
        }
        Ok(())
    }

    fn read_scale(&self) -> crate::Result<()> {
        let scale = self.number(self.get(Object(self.art_space.get()), "scaleX")?);
        Raster::set_scale(&mut *self.renderer.borrow_mut(), scale)
    }

    pub fn advance(&self, elapsed: Duration, due: bool) -> Reply<()> {
        if due {
            let clock = &self.timeline.clock;
            clock.set(clock.get().frame(self.elapsed().into()));
            match self.screen(|screen, scene| screen.frame(scene)) {
                Some(frame) => frame?,
                None => self.broadcast("enterFrame")?,
            }
            self.next_frames()?;
            self.timeline.constructed();
            self.broadcast("frameConstructed")?;
            self.flush_frames()?;
            self.broadcast("exitFrame")?;
        }
        self.tick_timers(elapsed)?;
        if let Some(tick) = self.screen(|screen, scene| screen.tick(scene)) {
            tick?;
        }
        if due {
            match self.screen(|screen, scene| screen.settle(scene)) {
                Some(settled) => settled?,
                None => self.retarget()?,
            }
        }
        Ok(())
    }

    pub(in crate::ui) fn visual<T>(&self, id: Id, f: impl FnOnce(&Display) -> T) -> Option<T> {
        self.store.borrow().visual(id).map(f)
    }

    pub(super) fn update<T>(&self, id: Id, f: impl FnOnce(&mut Display) -> T) -> Reply<T> {
        let mut store = self.store.borrow_mut();
        let value = f(store.visual_mut(id)?);
        store.invalidate_bounds(id);
        Ok(value)
    }

    pub(in crate::ui) fn parent(&self, id: Id) -> Option<Id> {
        self.visual(id, |d| d.parent).flatten()
    }

    pub(in crate::ui) fn ancestors(&self, id: Id) -> Vec<Id> {
        let mut result = Vec::new();
        let store = self.store.borrow();
        let mut next = store.visual(id).and_then(|d| d.parent);
        while let Some(parent) = next {
            result.push(parent);
            next = store.visual(parent).and_then(|d| d.parent);
        }
        result
    }

    pub(in crate::ui) fn attached(&self, id: Id) -> bool {
        let store = self.store.borrow();
        let mut next = Some(id);
        while let Some(node) = next {
            if node == self.stage {
                return true;
            }
            next = store.visual(node).and_then(|d| d.parent);
        }
        false
    }

    pub(in crate::ui) fn children(&self, id: Id) -> Vec<Id> {
        self.visual(id, |d| d.children.clone()).unwrap_or_default()
    }

    pub(in crate::ui) fn world(&self, id: Id) -> Matrix {
        let store = self.store.borrow();
        let mut m = Matrix::IDENTITY;
        let mut next = Some(id);
        while let Some(node) = next.and_then(|id| store.visual(id)) {
            m = node.local() * m;
            next = node.parent;
        }
        m
    }

    pub(in crate::ui) fn local_point(&self, id: Id, x: f64, y: f64) -> (f64, f64) {
        self.world(id)
            .inverse()
            .map_or((0., 0.), |m| project(m, x, y))
    }

    pub(in crate::ui) fn bounds(&self, id: Id) -> Option<Rect> {
        self.measure(&self.store.borrow(), id)
    }

    fn measure(&self, store: &Store, id: Id) -> Option<Rect> {
        self.extent(store, id, Matrix::IDENTITY, Extent::Layout)
            .as_ref()
            .map(Rect::from_swf)
    }

    // Combine transforms before projecting the corners. A rotated
    // container's axis-aligned box otherwise includes empty space, and
    // scaling a rounded child box introduces an extra twip of error.
    fn extent(&self, store: &Store, id: Id, transform: Matrix, mode: Extent) -> Option<Bounds> {
        let node = store.visual(id)?;
        if mode == Extent::Layout
            && let Some(viewport) = node.scroll
        {
            return Some(transform * Rect::size(viewport.width, viewport.height).twips());
        }
        let cached = mode == Extent::Layout
            && transform.a == 1.
            && transform.d == 1.
            && transform.b == 0.
            && transform.c == 0.;
        if cached && let Measure::Measured(measured) = node.bounds.get() {
            return measured.map(|r| transform * r);
        }
        let m = if cached { Matrix::IDENTITY } else { transform };
        let local = match &node.visual {
            Visual::Art { symbol, ratio } => self.art.bounds(*symbol, *ratio),
            Visual::Text(field) => Some(field.bounds(&self.art.fonts)),
            Visual::Bitmap => self.bitmap_rect(store, id),
            _ => None,
        };
        let mut bounds = local.map(|r| m * r.twips());
        let mut merge = |r| bounds = Some(bounds.map_or(r, |prev| prev.union(&r)));
        if let Some(r) = node.drawing.as_ref().and_then(|drawing| drawing.bounds()) {
            merge(m * r.twips());
        }
        let child_mode = match mode {
            Extent::Layout => mode,
            _ => Extent::FilterChild,
        };
        for &child in &node.children {
            if let Some(d) = store.visual(child)
                && let Some(r) = self.extent(store, child, m * d.pose.matrix(), child_mode)
            {
                merge(r);
            }
        }
        if cached {
            node.bounds.set(Measure::Measured(bounds));
            bounds.map(|r| transform * r)
        } else if mode == Extent::FilterChild {
            bounds.map(|rect| {
                node.filters.iter().fold(rect, |r, f| {
                    ruffle_render::filters::Filter::from(f).calculate_dest_rect(r)
                })
            })
        } else {
            bounds
        }
    }

    // getBounds first measures in the control's own space, then moves
    // that box through stage coordinates, even for the immediate parent.
    // Width and height instead project the individual leaves. At a scaled
    // viewport this distinction can change the center of the Rooms icon.
    fn control_bounds(&self, id: Id, space: Option<Id>) -> Rect {
        let Some(local) = self.bounds(id) else {
            return Rect::default();
        };
        let Some(target) = space.filter(|&target| target != id) else {
            return local;
        };
        let to_target = self.world(target).inverse().unwrap_or_default() * self.world(id);
        Rect::from_swf(&(to_target * local.twips()))
    }

    pub(in crate::ui) fn in_space(&self, id: Id, space: Option<Id>) -> Rect {
        let transform = if space == Some(id) {
            Matrix::IDENTITY
        } else if space == self.parent(id) {
            self.visual(id, |d| d.pose.matrix()).unwrap_or_default()
        } else {
            space
                .and_then(|other| self.world(other).inverse())
                .unwrap_or_default()
                * self.world(id)
        };
        self.extent(&self.store.borrow(), id, transform, Extent::Layout)
            .as_ref()
            .map(Rect::from_swf)
            .unwrap_or_default()
    }
}
