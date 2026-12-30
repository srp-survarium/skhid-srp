//! Pictures a screen makes and keeps: a cell of a sheet, a grey copy, one
//! whose pixels are in the code because the art has none of it.
use super::*;
use graphics::Image;
use ruffle_render::bitmap::BitmapSize;

/// Pixels of the screen's own. Laid any number of times, it stays one copy.
#[derive(Clone)]
pub(crate) struct Cutout(Image);

/// How a cutout's pixels fall on the screen's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Grain {
    /// Smoothed when scaled, its corner on a whole pixel of the screen.
    Smooth,
    /// Its own pixels, with hard edges.
    Hard,
}

impl Scene<'_> {
    /// A whole bitmap symbol.
    pub fn whole(&self, symbol: Symbol) -> Reply<Cutout> {
        self.0.whole_image(symbol.0).map(Cutout)
    }

    /// So many pixels of a bitmap from its column and row `at` on. What
    /// lies outside of it is clear.
    pub fn cut(&self, sheet: Symbol, at: (u32, u32), (width, height): (u32, u32)) -> Reply<Cutout> {
        let sheet = self.0.whole_image(sheet.0)?;
        self.0
            .cut_image(&sheet, at, BitmapSize { width, height })
            .map(Cutout)
    }

    /// Rows of pixels from the top, each alpha, red, green and blue.
    pub fn paint<const W: usize, const H: usize>(&self, rows: &[[u32; W]; H]) -> Reply<Cutout> {
        self.0
            .painted_image((W as u32, H as u32), rows.as_flattened())
            .map(Cutout)
    }

    /// Clear pixels, which take up their room all the same.
    pub fn clear(&self, (width, height): (u32, u32)) -> Reply<Cutout> {
        self.0.clear_image(BitmapSize { width, height }).map(Cutout)
    }

    /// The same without its colours, each a third of the light.
    pub fn grey(&self, picture: &Cutout) -> Reply<Cutout> {
        const T: f32 = 1. / 3.;
        let light = [T, T, T, 0., 0.];
        let alpha = [0., 0., 0., 1., 0.];
        let mut matrix = [0.; 20];
        for (row, of) in matrix
            .as_chunks_mut::<5>()
            .0
            .iter_mut()
            .zip([light, light, light, alpha])
        {
            *row = of;
        }
        self.0.mixed_image(&picture.0, matrix).map(Cutout)
    }

    pub fn lay(
        &self,
        parent: impl Into<Item>,
        picture: &Cutout,
        grain: Grain,
        name: &str,
    ) -> Reply<Item> {
        let (snapping, smooth) = match grain {
            Grain::Smooth => ("always", true),
            Grain::Hard => ("auto", false),
        };
        let image = self.0.image_node(picture.0.clone());
        self.adopt_image(parent.into(), image, name, snapping, smooth)
    }
}
