//! The cursor: a picture of the movie's `mouse_mc` per kind of pointer,
//! its origin on the hot spot, at the scale of the window. Native: the
//! pictures come from the movie's art and nothing of it is run. Each
//! frame is drawn once, kept as a small texture and moved with the mouse.
#![forbid(unsafe_code)]

use ruffle_render::{
    backend::RenderBackend, commands::CommandList, matrix::Matrix, transform::Transform,
};
use swf::{Color, Twips};

use crate::{
    Error, Frame, Movie, Result, Viewport,
    render::{Output, Raster},
    ui::art::Art,
};

pub struct CursorAtlas {
    frames: Vec<Frame>,
    anchor: i32,
}

/// The side of a frame's tile and the hot spot in it: a bound on the
/// art at the scale of this window.
fn tile(viewport: Viewport) -> Result<(Viewport, u32)> {
    let (width, height) = viewport.dimensions();
    let margin = 48 * width.div_ceil(1920).max(height.div_ceil(1080));
    let side = margin * 2;
    let tile = Viewport::new(side, side).ok_or(Error::Movie("cursor tile too large"))?;
    Ok((tile, margin))
}

/// The lobby and the HUD scale themselves from 1920 x 1080, by the
/// width up to an aspect of 1.85 and by the height above. The cursor
/// takes their scale, never below its own size.
fn scale(viewport: Viewport) -> f32 {
    let (width, height) = viewport.dimensions();
    let (width, height) = (width as f32, height as f32);
    let factor = if width / height < 1.85 {
        width / 1920.
    } else {
        height / 1080.
    };
    factor.max(1.)
}

impl CursorAtlas {
    /// Each frame of the movie's `mouse_mc`, its origin at the hot spot.
    pub fn bake(bytes: &[u8], viewport: Viewport) -> Result<Self> {
        let (tile, margin) = tile(viewport)?;
        let (art, guides) = Art::load(Movie::Cursor.load(bytes)?)?;
        let mut raster = Raster::new(viewport, Output::Tile(tile), guides);
        let pointer = art
            .root()
            .named(0, "mouse_mc")
            .ok_or(Error::Movie("cursor timeline missing"))?
            .character;
        let count = art.sprite(pointer)?.frames();
        if !(1..=32).contains(&count) {
            return Err(Error::Movie("bad cursor frame count"));
        }
        let factor = scale(viewport);
        let at = Twips::from_pixels(f64::from(margin));
        let transform = Transform {
            matrix: Matrix {
                a: factor,
                d: factor,
                tx: at,
                ty: at,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut frames = Vec::with_capacity(count);
        for number in 0..count {
            let mut commands = CommandList::new();
            art.draw(&mut raster, &mut commands, pointer, number, &transform)?;
            raster.submit_frame(Color::from_rgba(0), commands, Vec::new());
            let frame = Raster::take(&mut raster)?;
            if !clear_border(&frame) {
                return Err(Error::Movie("cursor extends outside its tile"));
            }
            frames.push(frame);
        }
        Ok(Self {
            frames,
            anchor: margin as i32,
        })
    }

    pub fn count(&self) -> usize {
        self.frames.len()
    }

    /// The movie's one-based frame number. Return None on an unknown
    /// selection so that the original renderer can draw that view.
    pub fn place(&self, number: u32, x: f32, y: f32) -> Option<(&Frame, (i32, i32))> {
        let frame = self.frames.get(number.checked_sub(1)? as usize)?;
        // Keep the viewport within the D3D11 coordinate range. Offscreen
        // motion is valid while dragging a menu past the edge of the game.
        let allowed = -16384.0..=16384.0;
        if !allowed.contains(&x) || !allowed.contains(&y) {
            return None;
        }
        let (x, y) = crate::ui::PointerPixel::at(x.into(), y.into()).coordinates();
        Some((frame, (x - self.anchor, y - self.anchor)))
    }
}

fn clear_border(frame: &Frame) -> bool {
    let (width, height) = frame.dimensions();
    let w = width as usize;
    frame
        .rgba()
        .as_chunks::<4>()
        .0
        .chunks_exact(w)
        .enumerate()
        .all(|(y, row)| {
            if y == 0 || y + 1 == height as usize {
                row.iter().all(|p| p[3] == 0)
            } else {
                row[0][3] == 0 && row[w - 1][3] == 0
            }
        })
}
