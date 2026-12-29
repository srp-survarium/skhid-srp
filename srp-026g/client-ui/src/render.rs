//! A movie draws on the update thread. Only immutable premultiplied RGBA
//! frames cross to the renderer. The VM, bitmap handles and command streams
//! never leave the stage that owns them.
#![forbid(unsafe_code)]

mod bitmap;
mod bounds;
mod canvas;
mod composite;
mod effects;
mod filters;
mod grid;
mod retained;
mod shape;
mod stencil;
mod target;
mod text;
mod visibility;

use std::any::Any;
use std::borrow::Cow;
use std::num::NonZeroU32;
use std::sync::{Arc, RwLock, Weak};

use ruffle_core::{Color, ViewportDimensions};
use ruffle_render::{
    backend::{
        BitmapCacheEntry, Context3D, Context3DProfile, PixelBenderOutput, PixelBenderTarget,
        RenderBackend, ShapeHandle,
    },
    bitmap::{
        Bitmap, BitmapHandle, BitmapHandleImpl, BitmapSource, PixelRegion, RgbaBufRead, SyncHandle,
    },
    commands::CommandList,
    error::Error,
    filters::Filter,
    pixel_bender::{PixelBenderShader, PixelBenderShaderHandle},
    pixel_bender_support::PixelBenderShaderArgument,
    quality::StageQuality,
    shape_utils::DistilledShape,
};
use tiny_skia::{IntSize, Pixmap};

use crate::Viewport;
use canvas::Canvas;
pub use effects::{Effect, SceneBlend};
use shape::Shape;

/// A complete, immutable movie layer. Clones share a frame, including
/// when the movie has subsequently been advanced, resized or closed.
#[derive(Clone, Debug)]
pub struct Frame {
    pub(crate) ui: Plane,
    effects: Vec<Effect>,
    #[cfg(windows)]
    pub(crate) inputs: crate::screen::response::Through,
}

pub(crate) type Region = bounds::Bounds<1>;

/// Debug builds cross-check incremental updates against complete
/// pixels. The Windows test client can opt in to the same checks.
pub(crate) fn verify() -> bool {
    #[cfg(windows)]
    if crate::trace::verify_draw() {
        return true;
    }
    cfg!(debug_assertions)
}

/// Keep the identity, not the pixels, of the frame this update applies
/// to. Each consumer may skip frames independently. A recycled buffer
/// is a new allocation of the Arc, even when its pixels reuse storage.
#[derive(Clone, Debug)]
struct Change {
    base: Weak<Pixmap>,
    region: Region,
}

#[derive(Clone, Debug)]
pub(crate) struct Plane {
    pixels: Arc<Pixmap>,
    change: Option<Change>,
}

impl Frame {
    #[cfg(windows)]
    pub(crate) fn with_inputs(mut self, inputs: crate::screen::response::Through) -> Self {
        self.inputs = inputs;
        self
    }

    pub(crate) fn shares_pixels(&self, other: &Frame) -> bool {
        self.effects.is_empty()
            && other.effects.is_empty()
            && Arc::ptr_eq(&self.ui.pixels, &other.ui.pixels)
    }

    // The lobby pipe carries final, premultiplied output. The renderer
    // never paints into a published frame, including after a resize.
    pub(crate) fn from_rgba(size: Viewport, bytes: Vec<u8>) -> crate::Result<Self> {
        let (w, h) = size.dimensions();
        let size = IntSize::from_wh(w, h).ok_or(crate::Error::Memory)?;
        let pixels = Pixmap::from_vec(bytes, size).ok_or(crate::Error::Memory)?;
        Ok(Self {
            ui: Plane::new(Arc::new(pixels)),
            effects: Vec::new(),
            #[cfg(windows)]
            inputs: Default::default(),
        })
    }

    pub fn dimensions(&self) -> (u32, u32) {
        self.ui.dimensions()
    }

    /// Apply these to the scene in order, then composite the UI over it.
    pub fn effects(&self) -> &[Effect] {
        &self.effects
    }

    /// Premultiplied RGBA8 of the UI, top left origin, rows packed without padding.
    pub fn rgba(&self) -> &[u8] {
        self.ui.rgba()
    }
}

impl Plane {
    /// Only storage with no remaining reader can return to a producer.
    /// Rebuilding the plane always creates a fresh identity for uploads.
    pub(crate) fn recycle(self) -> Option<Vec<u8>> {
        Arc::try_unwrap(self.pixels).ok().map(Pixmap::take)
    }

    fn new(pixels: Arc<Pixmap>) -> Self {
        Self {
            pixels,
            change: None,
        }
    }

    /// The caller copied all pixels outside this rectangle from base.
    pub(crate) fn changed_from(&mut self, base: &Self, region: Region) {
        let size = self.dimensions();
        let screen = Region::screen(size);
        self.change = (base.dimensions() == size
            && !region.empty()
            && region != screen
            && region.within(screen) == region)
            .then(|| Change {
                base: base.identity(),
                region,
            });
    }

    pub(crate) fn identity(&self) -> Weak<Pixmap> {
        Arc::downgrade(&self.pixels)
    }

    /// None means byte-identical. An absent, resized or stale baseline
    /// must receive the complete image, including newly clear pixels.
    pub(crate) fn changes_since(&self, previous: &Weak<Pixmap>) -> Option<Region> {
        if self.identity().ptr_eq(previous) {
            return None;
        }
        if let Some(change) = &self.change
            && change.base.ptr_eq(previous)
        {
            return Some(change.region);
        }
        Some(Region::screen(self.dimensions()))
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (self.pixels.width(), self.pixels.height())
    }

    pub fn rgba(&self) -> &[u8] {
        self.pixels.data()
    }
}

fn surface(width: u32, height: u32) -> Result<Pixmap, Error> {
    #[cfg(windows)]
    let _time = crate::trace::Work::Surface.begin();
    Viewport::new(width, height).ok_or(Error::TooLarge)?;
    let len = (width * height * 4) as usize;
    let mut buffer = Vec::new();
    buffer.try_reserve_exact(len).map_err(|_| Error::TooLarge)?;
    buffer.resize(len, 0);
    Pixmap::from_vec(
        buffer,
        IntSize::from_wh(width, height).ok_or(Error::TooLarge)?,
    )
    .ok_or(Error::TooLarge)
}

// Copy directly into the allocation, avoiding a second full pass to
// clear the surface. Report a failed reservation on the 32-bit client.
fn duplicate(source: &Pixmap) -> Result<Pixmap, Error> {
    let mut buffer = Vec::new();
    buffer
        .try_reserve_exact(source.data().len())
        .map_err(|_| Error::TooLarge)?;
    buffer.extend_from_slice(source.data());
    let size = IntSize::from_wh(source.width(), source.height()).ok_or(Error::TooLarge)?;
    Pixmap::from_vec(buffer, size).ok_or(Error::TooLarge)
}

// Read a snapshot before executing a BitmapData.draw. The command can draw
// its own target, and a pending readback must still see the previous image.
#[derive(Clone, Debug)]
struct Texture(Arc<RwLock<Surface>>);

#[derive(Debug)]
struct Surface {
    image: Arc<Pixmap>,
    content: text::Content,
}

impl BitmapHandleImpl for Texture {}

impl Texture {
    fn register(image: Pixmap) -> BitmapHandle {
        let surface = Surface {
            image: Arc::new(image),
            content: text::Content::Art,
        };
        BitmapHandle(Arc::new(Self(Arc::new(RwLock::new(surface)))))
    }

    fn from(handle: &BitmapHandle) -> Option<&Self> {
        (handle.0.as_ref() as &dyn Any).downcast_ref()
    }

    fn snapshot(&self) -> Arc<Pixmap> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .image
            .clone()
    }

    fn content(&self) -> text::Content {
        self.0.read().unwrap_or_else(|e| e.into_inner()).content
    }

    fn publish(&self, image: Pixmap) -> Arc<Pixmap> {
        self.publish_as(image, text::Content::Art)
    }

    fn publish_as(&self, image: Pixmap, content: text::Content) -> Arc<Pixmap> {
        let mut surface = self.0.write().unwrap_or_else(|e| e.into_inner());
        surface.content = content;
        let current = &mut surface.image;
        // A text field can be invalidated every tick even when glyphs,
        // filters and positioning reproduce exactly the same texture.
        // Keep its identity so clean tiles and backdrops stay valid.
        if current.width() == image.width() && current.data() == image.data() {
            return current.clone();
        }
        let image = Arc::new(image);
        *current = image.clone();
        image
    }

    fn update(&self, bitmap: Bitmap<'_>, mut region: PixelRegion) -> Result<(), Error> {
        let mut surface = self.0.write().unwrap_or_else(|e| e.into_inner());
        if (bitmap.width(), bitmap.height()) != (surface.image.width(), surface.image.height()) {
            return Err(Error::TooLarge);
        }
        surface.content = text::Content::Art;
        let current = &mut surface.image;
        region.clamp(current.width(), current.height());
        let image = Arc::make_mut(current);
        let bitmap = bitmap.to_rgba();
        for y in region.y_min..region.y_max {
            let at = (y * bitmap.width() + region.x_min) as usize * 4;
            let end = at + region.width() as usize * 4;
            image.data_mut()[at..end].copy_from_slice(&bitmap.data()[at..end]);
        }
        Ok(())
    }
}

#[derive(Debug)]
struct Readback {
    image: Arc<Pixmap>,
    region: PixelRegion,
}
impl SyncHandle for Readback {}

pub(crate) struct Raster {
    viewport: ViewportDimensions,
    guides: crate::movie::Guides,
    units: grid::Units,
    centers: text::center::Fields,
    output: Output,
    frame: Option<Result<Frame, Error>>,
    previous: Option<retained::Retained>,
    effect_cache: Option<retained::Retained>,
}

pub(crate) enum Output {
    Stage(crate::Movie),
    Tile(Viewport),
}

impl Raster {
    pub fn new(viewport: Viewport, output: Output, guides: crate::movie::Guides) -> Self {
        let (width, height) = viewport.dimensions();
        Self {
            viewport: ViewportDimensions {
                width,
                height,
                scale_factor: 1.0,
            },
            output,
            guides,
            units: grid::Units::PIXELS,
            centers: Default::default(),
            frame: None,
            previous: None,
            effect_cache: None,
        }
    }

    pub fn set_scale(renderer: &mut dyn RenderBackend, scale: f64) -> crate::Result<()> {
        let raster = (renderer as &mut dyn Any)
            .downcast_mut::<Self>()
            .ok_or(crate::Error::Unavailable)?;
        let units = grid::Units::from_root(scale);
        if units != raster.units {
            raster.units = units;
            raster.previous = None;
        }
        Ok(())
    }

    pub fn text_boxes(renderer: &mut dyn RenderBackend, boxes: crate::Value) -> crate::Result<()> {
        let raster = (renderer as &mut dyn Any)
            .downcast_mut::<Self>()
            .ok_or(crate::Error::Unavailable)?;
        raster.centers = text::center::Fields::parse(boxes)?;
        Ok(())
    }

    pub fn take(renderer: &mut dyn RenderBackend) -> crate::Result<Frame> {
        let raster = (renderer as &mut dyn Any)
            .downcast_mut::<Self>()
            .ok_or(crate::Error::Unavailable)?;
        Ok(raster.frame.take().ok_or(crate::Error::Unavailable)??)
    }

    fn draw(
        &mut self,
        clear: Color,
        mut commands: CommandList,
        mut caches: Vec<BitmapCacheEntry>,
    ) -> Result<Frame, Error> {
        self.centers.apply(&mut commands, &mut caches);
        // A child is cached before a parent that references it.
        for mut entry in caches {
            #[cfg(windows)]
            let _time = crate::trace::Work::Cache.begin();
            let target = Texture::from(&entry.handle).ok_or(Error::UnknownType)?;
            let previous = target.snapshot();
            let mut image = surface(previous.width(), previous.height())?;
            image.fill(shape::color(entry.clear));
            let content = text::prepare(&self.output, &mut entry.commands);
            Canvas::draw(&mut image, entry.commands)?;
            for filter in entry.filters {
                filters::apply(&mut image, &filter)?;
            }
            target.publish_as(image, content);
        }
        text::prepare(&self.output, &mut commands);
        let (width, height) = match self.output {
            Output::Stage(_) => (self.viewport.width, self.viewport.height),
            Output::Tile(tile) => tile.dimensions(),
        };
        let size = (width, height);
        let effects = if matches!(self.output, Output::Stage(crate::Movie::Hud)) && clear.a == 0 {
            effects::take(&mut commands, size, &mut self.effect_cache)?
        } else {
            Vec::new()
        };
        let storage = match self.output {
            Output::Stage(crate::Movie::LobbyMenu) => retained::Storage::Lobby,
            _ => retained::Storage::Game,
        };
        let ui = retained::Retained::draw(
            &mut self.previous,
            size,
            clear,
            commands,
            self.units,
            storage,
        )?;
        Ok(Frame {
            ui,
            effects,
            #[cfg(windows)]
            inputs: Default::default(),
        })
    }
}

impl RenderBackend for Raster {
    fn viewport_dimensions(&self) -> ViewportDimensions {
        self.viewport
    }
    fn set_viewport_dimensions(&mut self, dimensions: ViewportDimensions) {
        self.viewport = dimensions;
    }
    fn register_shape(
        &mut self,
        shape: DistilledShape<'_>,
        source: &dyn BitmapSource,
    ) -> ShapeHandle {
        let guides = self.guides.get(&shape.id).copied();
        ShapeHandle(Arc::new(Shape::new(shape, source, self, guides)))
    }
    fn submit_frame(
        &mut self,
        clear: Color,
        commands: CommandList,
        cache_entries: Vec<BitmapCacheEntry>,
    ) {
        self.frame = Some(self.draw(clear, commands, cache_entries));
    }
    fn create_empty_texture(
        &mut self,
        width: NonZeroU32,
        height: NonZeroU32,
    ) -> Result<BitmapHandle, Error> {
        Ok(Texture::register(surface(width.get(), height.get())?))
    }
    fn register_bitmap(&mut self, bitmap: Bitmap<'_>) -> Result<BitmapHandle, Error> {
        let mut image = surface(bitmap.width(), bitmap.height())?;
        image.data_mut().copy_from_slice(bitmap.to_rgba().data());
        Ok(Texture::register(image))
    }
    fn update_texture(
        &mut self,
        handle: &BitmapHandle,
        bitmap: Bitmap<'_>,
        region: PixelRegion,
    ) -> Result<(), Error> {
        Texture::from(handle)
            .ok_or(Error::UnknownType)?
            .update(bitmap, region)
    }
    fn is_offscreen_supported(&self) -> bool {
        true
    }
    fn is_filter_supported(&self, filter: &Filter) -> bool {
        filters::supported(filter)
    }
    fn render_offscreen(
        &mut self,
        handle: BitmapHandle,
        commands: CommandList,
        _: StageQuality,
        mut region: PixelRegion,
    ) -> Option<Box<dyn SyncHandle>> {
        let target = Texture::from(&handle)?;
        let mut image = duplicate(&target.snapshot()).ok()?;
        region.clamp(image.width(), image.height());
        Canvas::draw(&mut image, commands).ok()?;
        Some(Box::new(Readback {
            image: target.publish(image),
            region,
        }))
    }
    fn apply_filter(
        &mut self,
        source: BitmapHandle,
        source_point: (u32, u32),
        source_size: (u32, u32),
        destination: BitmapHandle,
        dest_point: (i32, i32),
        filter: Filter,
    ) -> Option<Box<dyn SyncHandle>> {
        let source = Texture::from(&source)?.snapshot();
        let target = Texture::from(&destination)?;
        let mut image = duplicate(&target.snapshot()).ok()?;
        let region = filters::copy(
            &source,
            source_point,
            source_size,
            &mut image,
            dest_point,
            &filter,
        )?;
        Some(Box::new(Readback {
            image: target.publish(image),
            region,
        }))
    }
    fn resolve_sync_handle(
        &mut self,
        handle: Box<dyn SyncHandle>,
        with_rgba: RgbaBufRead<'_>,
    ) -> Result<(), Error> {
        let saved = (handle.as_ref() as &dyn Any)
            .downcast_ref::<Readback>()
            .ok_or(Error::UnknownType)?;
        let region = saved.region;
        let width = saved.image.width();
        let start = (region.y_min * width + region.x_min) as usize * 4;
        with_rgba(
            saved.image.data().get(start..).unwrap_or_default(),
            width * 4,
        );
        Ok(())
    }
    fn name(&self) -> &'static str {
        "skhid"
    }
    fn debug_info(&self) -> Cow<'static, str> {
        "Skhid CPU movie rasterizer".into()
    }
    fn set_quality(&mut self, _: StageQuality) {}

    // None of the eight 0.26g UI documents use programmable 3D or Pixel Bender.
    fn create_context3d(&mut self, _: Context3DProfile) -> Result<Box<dyn Context3D>, Error> {
        Err(Error::Unimplemented("Stage3D".into()))
    }
    fn compile_pixelbender_shader(
        &mut self,
        _: PixelBenderShader,
    ) -> Result<PixelBenderShaderHandle, Error> {
        Err(Error::Unimplemented("Pixel Bender".into()))
    }
    fn run_pixelbender_shader(
        &mut self,
        _: PixelBenderShaderHandle,
        _: &[PixelBenderShaderArgument],
        _: &PixelBenderTarget,
    ) -> Result<PixelBenderOutput, Error> {
        Err(Error::Unimplemented("Pixel Bender".into()))
    }
}
