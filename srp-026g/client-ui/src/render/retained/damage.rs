//! Conservative damage for a changing display list. A tile is clean only
//! if its ordered sequence of drawing operations, including mask geometry
//! and texture versions, is identical. Never change raster coordinates:
//! redraw intersecting operations on the ordinary full-sized surface,
//! then restore any clean tiles that could differ from the last frame.
#![forbid(unsafe_code)]

use super::{Retained, Shape, Texture, same};
use crate::render::{
    Region,
    shape::{self, Geometry},
};
use ruffle_render::commands::{Command, CommandList};
use std::any::Any;
use tiny_skia as sk;

const SIDE: usize = 32;
// A pathological display list should just get the regular full draw.
// Bound the two temporary bounds tables and the old command indices.
const MAX_COMMANDS: usize = 32_768;
// At 4K a full-screen layer touches four times as many tiles as at
// 1080p. Allow the same depth of overlapping layers up through 4K.
const MAX_TOUCHES: usize = 1_048_576;

type Tiles = crate::render::bounds::Bounds<SIDE>;

impl Tiles {
    fn covering(area: Region) -> Self {
        Self {
            left: area.left / SIDE,
            top: area.top / SIDE,
            right: area.right.div_ceil(SIDE),
            bottom: area.bottom.div_ceil(SIDE),
        }
    }

    fn indices(self, stride: usize) -> impl Iterator<Item = usize> {
        (self.top..self.bottom)
            .flat_map(move |y| (self.left..self.right).map(move |x| y * stride + x))
    }

    fn coverage(self, cmd: &Command) -> Option<Self> {
        use Command::*;
        Some(match cmd {
            DrawRect { matrix, .. } => {
                self.rect(shape::matrix(*matrix), sk::Rect::from_xywh(0., 0., 1., 1.)?)
            }
            RenderShape { shape, transform } => {
                let shape = (shape.0.as_ref() as &dyn Any).downcast_ref::<Shape>()?;
                let mut covered = Self::default();
                for part in &shape.parts {
                    let Geometry::Area(_) = part.geometry else {
                        // A miter or square cap can extend beyond the path.
                        // Preserve the entire current clip for strokes.
                        return Some(self);
                    };
                    covered = covered
                        .union(self.rect(shape::matrix(transform.matrix), part.path.bounds()));
                }
                covered
            }
            RenderBitmap {
                bitmap,
                transform,
                pixel_snapping,
                ..
            } => {
                let image = Texture::from(bitmap)?.snapshot();
                let mut matrix = transform.matrix;
                pixel_snapping.apply(&mut matrix);
                self.rect(
                    shape::matrix(matrix),
                    sk::Rect::from_xywh(0., 0., image.width() as f32, image.height() as f32)?,
                )
            }
            // Some blend modes (e.g. destination-in) change pixels even
            // outside the source. Keep each group whole and in order.
            Blend(..) | RenderAlphaMask { .. } | DrawLine { .. } | DrawLineRect { .. } => self,
            RenderStage3D { .. } | PushMask | ActivateMask | DeactivateMask | PopMask => {
                return None;
            }
        })
    }

    /// The geometry between Push and Activate makes a single stencil.
    /// Keep both transitions, the whole stencil and the matching clear
    /// together in every tile it can affect. Child clips can nest.
    fn spans(self, commands: &[Command]) -> Option<Vec<Self>> {
        let mut spans = Vec::with_capacity(commands.len());
        let mut parents = Vec::new();
        let mut clip = self;
        while let Some(cmd) = commands.get(spans.len()) {
            match cmd {
                Command::PushMask => {
                    let mut area = Self::default();
                    let mut end = spans.len() + 1;
                    while !matches!(commands.get(end)?, Command::ActivateMask) {
                        area = area.union(clip.coverage(&commands[end])?);
                        end += 1;
                    }
                    parents.push(clip);
                    clip = area;
                    spans.resize(end + 1, clip);
                }
                Command::DeactivateMask => {
                    let mut end = spans.len() + 1;
                    while !matches!(commands.get(end)?, Command::PopMask) {
                        clip.coverage(&commands[end])?;
                        end += 1;
                    }
                    spans.resize(end + 1, clip);
                    clip = parents.pop()?;
                }
                _ => spans.push(clip.coverage(cmd)?),
            }
        }
        parents.is_empty().then_some(spans)
    }
}

// A 4K screen has over 8,000 tiles. Keep their command sequences
// side by side in one bounded allocation. The range of indices is
// checked before indexing either list.
struct History {
    starts: Vec<usize>,
    commands: Vec<u16>,
}

impl History {
    fn new(prior: &[Tiles], common: usize, screen: Tiles, budget: &mut usize) -> Option<Self> {
        let stride = screen.right;
        let mut starts = vec![0; stride * screen.bottom + 1];
        for rect in prior {
            for tile in rect.indices(stride) {
                *budget = budget.checked_sub(1)?;
                starts[tile] += 1;
            }
        }
        // Prefix sums first give each tile's end. Writing backwards
        // leaves its start and puts every slice in display order.
        let mut total = 0;
        for end in &mut starts {
            total += *end;
            *end = total;
        }
        let mut commands = vec![0; total];
        for (index, rect) in prior.iter().enumerate().rev() {
            let index = u16::try_from(common + index).ok()?;
            for tile in rect.indices(stride) {
                starts[tile] -= 1;
                commands[starts[tile]] = index;
            }
        }
        Some(Self { starts, commands })
    }

    fn tiles(&self) -> Vec<Tile<'_>> {
        self.starts
            .windows(2)
            .map(|pair| Tile::Matching(&self.commands[pair[0]..pair[1]]))
            .collect()
    }
}

enum Tile<'a> {
    Matching(&'a [u16]),
    Dirty,
}

impl Tile<'_> {
    fn compare(
        tiles: &mut [Self],
        indices: impl Iterator<Item = usize>,
        cmd: &Command,
        old: &[Command],
        budget: &mut usize,
    ) -> Option<()> {
        // Adjacent tiles often compare the exact same pair of commands,
        // particularly for large textured panels. Reuse an equality
        // result only within this one new command's coverage.
        let mut matched = None;
        for i in indices {
            *budget = budget.checked_sub(1)?;
            tiles[i] = if let Self::Matching([index, rest @ ..]) = tiles[i]
                && (matched == Some(*index) || same(cmd, &old[usize::from(*index)]))
            {
                matched = Some(*index);
                Self::Matching(rest)
            } else {
                Self::Dirty
            };
        }
        Some(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    Repaint,
    Restore,
    Unchanged,
}

pub(super) struct Damage {
    stride: usize,
    tiles: Vec<Pass>,
    coverage: Vec<Tiles>,
}

impl Damage {
    pub(super) fn between(previous: &Retained, next: &CommandList, common: usize) -> Option<Self> {
        #[cfg(windows)]
        let _time = crate::trace::Work::Damage.begin();
        let old = &previous.commands.commands;
        let new = &next.commands;
        let screen = Tiles::screen(previous.frame.dimensions());
        let stride = screen.right;
        let count = stride * screen.bottom;
        if count < 4 || old.len().max(new.len()) > MAX_COMMANDS {
            return None;
        }
        let mut budget = (count * 128).clamp(262_144, MAX_TOUCHES);
        // The common prefix ends outside masks. A texture can have a
        // new version even when its command and handle compare equal.
        let prior = screen.spans(&old[common..])?;
        let history = History::new(&prior, common, screen, &mut budget)?;
        let mut tiles = history.tiles();
        for dependency in &previous.dependencies {
            if dependency.index >= common && dependency.changed() {
                for i in prior[dependency.index - common].indices(stride) {
                    tiles[i] = Tile::Dirty;
                }
            }
        }
        let coverage = screen.spans(new)?;
        for (cmd, rect) in new[common..].iter().zip(&coverage[common..]) {
            Tile::compare(&mut tiles, rect.indices(stride), cmd, old, &mut budget)?;
        }
        // Unconsumed operations are removals and need repainting too.
        let tiles: Vec<_> = tiles
            .into_iter()
            .map(|t| match t {
                Tile::Matching([]) => Pass::Unchanged,
                _ => Pass::Repaint,
            })
            .collect();
        if tiles.iter().filter(|p| **p == Pass::Repaint).count() * 2 > count {
            return None;
        }
        Some(Self {
            stride,
            tiles,
            coverage,
        })
    }

    pub(super) fn any(&self) -> bool {
        self.tiles.contains(&Pass::Repaint)
    }

    pub(super) fn region(&self, size: (u32, u32)) -> Region {
        let mut region = Region::default();
        for (y, band) in self.tiles.chunks_exact(self.stride).enumerate() {
            if let Some(left) = band.iter().position(|&p| p == Pass::Repaint)
                && let Some(right) = band.iter().rposition(|&p| p == Pass::Repaint)
            {
                region = region.union(Region {
                    left: left * SIDE,
                    right: (right + 1) * SIDE,
                    top: y * SIDE,
                    bottom: (y + 1) * SIDE,
                });
            }
        }
        region.within(Region::screen(size))
    }

    /// A recycled image can lag one frame behind. Its clean tiles are
    /// already correct unless they intersect that frame's changes or a
    /// draw made here. A fresh surface must restore every clean tile.
    pub(super) fn intersecting(
        &mut self,
        commands: &CommandList,
        from: usize,
        stale: Region,
    ) -> CommandList {
        let restore = |tiles: &mut [Pass], area: Tiles| {
            for i in area.indices(self.stride) {
                if tiles[i] == Pass::Unchanged {
                    tiles[i] = Pass::Restore;
                }
            }
        };
        restore(&mut self.tiles, Tiles::covering(stale));
        let mut stencils = crate::render::visibility::Stencils::default();
        let mut list = CommandList::new();
        for (cmd, rect) in commands.commands[from..].iter().zip(&self.coverage[from..]) {
            let paints = stencils.paints(cmd);
            if rect
                .indices(self.stride)
                .any(|i| self.tiles[i] == Pass::Repaint)
            {
                if paints {
                    restore(&mut self.tiles, *rect);
                }
                list.commands.push(cmd.clone());
            }
        }
        list
    }

    pub(super) fn reset(
        &self,
        image: &mut sk::Pixmap,
        base: Option<&sk::Pixmap>,
        clear: ruffle_core::Color,
    ) {
        #[cfg(windows)]
        let _time = crate::trace::Work::Reset.begin();
        let color = shape::color(clear).premultiply().to_color_u8();
        let size = (image.width(), image.height());
        let pixels = image.pixels_mut();
        self.runs(size, Pass::Repaint, |span| match base {
            Some(base) => pixels[span.clone()].copy_from_slice(&base.pixels()[span]),
            None => pixels[span].fill(color),
        });
    }

    pub(super) fn restore(&self, image: &mut sk::Pixmap, old: &sk::Pixmap) {
        #[cfg(windows)]
        let _time = crate::trace::Work::Restore.begin();
        let size = (image.width(), image.height());
        let pixels = image.pixels_mut();
        self.runs(size, Pass::Restore, |span| {
            pixels[span.clone()].copy_from_slice(&old.pixels()[span]);
        });
    }

    // Visit each pixel at most once across the two passes. Whole bands
    // are contiguous even on an odd-sized viewport.
    fn runs(&self, (w, h): (u32, u32), pass: Pass, mut visit: impl FnMut(std::ops::Range<usize>)) {
        let row = w as usize;
        let mut offset = 0;
        for band in self.tiles.chunks_exact(self.stride) {
            let last = (offset + row * SIDE).min(row * h as usize);
            let mut x = 0;
            while x < self.stride {
                if band[x] != pass {
                    x += 1;
                    continue;
                }
                let start = x * SIDE;
                while x < self.stride && band[x] == pass {
                    x += 1;
                }
                let end = (x * SIDE).min(row);
                if start == 0 && end == row {
                    visit(offset..last);
                } else {
                    for y in (offset..last).step_by(row) {
                        visit(y + start..y + end);
                    }
                }
            }
            offset = last;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{Canvas, surface};
    use ruffle_core::{Color, swf::Twips};
    use ruffle_render::matrix::Matrix;
    use ruffle_render::{
        bitmap::{BitmapHandle, PixelSnapping},
        commands::CommandHandler,
        transform::Transform,
    };

    const SIZE: (u32, u32) = (447, 251);

    #[test]
    fn shared_history_preserves_order_gaps_and_the_work_limit() {
        let screen = Tiles::screen((96, 64));
        let left = Tiles {
            right: 2,
            bottom: 1,
            ..Tiles::default()
        };
        let middle = Tiles {
            left: 1,
            right: 2,
            ..screen
        };
        let rects = [left, middle, Tiles::default(), left];
        let mut budget = 6;
        let history = History::new(&rects, 31, screen, &mut budget).unwrap();
        assert_eq!(budget, 0);
        assert_eq!(history.starts, [0, 2, 5, 5, 5, 6, 6]);
        assert_eq!(history.commands, [31, 34, 31, 32, 34, 32]);
        assert!(History::new(&rects, 31, screen, &mut 5).is_none());
    }
    fn at(x: i32, y: i32) -> Matrix {
        Matrix::translate(Twips::from_pixels_i32(x), Twips::from_pixels_i32(y))
    }

    fn panel(bitmap: &BitmapHandle, x: i32, mask: i32, extra: bool) -> CommandList {
        let mut list = CommandList::new();
        let white = Color::from_rgba(0xffffffff);
        let stencil = at(mask, 15) * Matrix::rotate(0.13) * Matrix::scale(87., 77.);
        list.draw_rect(Color::from_rgba(0x88115580), Matrix::scale(447., 251.));
        list.push_mask();
        list.draw_rect(white, stencil);
        list.activate_mask();
        list.push_mask();
        list.draw_rect(white, at(33, 8) * Matrix::scale(130., 116.));
        list.activate_mask();
        list.render_bitmap(
            bitmap.clone(),
            Transform {
                matrix: at(x, 24),
                ..Default::default()
            },
            true,
            PixelSnapping::Always,
        );
        if extra {
            list.draw_rect(white, at(75, 58) * Matrix::scale(17., 8.));
        }
        list.deactivate_mask();
        list.draw_rect(white, at(33, 8) * Matrix::scale(130., 116.));
        list.pop_mask();
        list.deactivate_mask();
        list.draw_rect(white, stencil);
        list.pop_mask();
        for n in 0..15 {
            list.draw_rect(
                Color::from_rgba(0x11558899),
                at(n * 32, 216) * Matrix::rotate(0.2) * Matrix::scale(40., 40.),
            );
        }
        list
    }

    #[test]
    fn nested_masks_mutations_and_reordering_match_fresh_frames_to_the_last_pixel() {
        let bitmap = Texture::register(surface(57, 62).unwrap());
        let clear = Color::from_rgba(0x17223340);
        let mut cache: Option<Retained> = None;
        for (x, mask, extra, color) in [
            (22, 20, true, Some(sk::Color::WHITE)),
            (22, 20, true, Some(sk::Color::BLACK)),
            (25, 20, true, None),
            (25, 20, false, None),
            (25, 38, true, None),
            (75, 38, true, None),
            (79, 52, false, None),
        ] {
            if let Some(color) = color {
                let mut pixels = surface(57, 62).unwrap();
                pixels.fill(color);
                Texture::from(&bitmap).unwrap().publish(pixels);
            }
            let commands = panel(&bitmap, x, mask, extra);
            if let Some(old) = &cache {
                let mut plan = Damage::between(old, &commands, old.common(&commands)).unwrap();
                assert!(plan.any());
                assert!(
                    plan.intersecting(&commands, 0, Region::screen(SIZE))
                        .commands
                        .len()
                        < commands.commands.len()
                );
            }
            let frame = Retained::draw(
                &mut cache,
                SIZE,
                clear,
                commands.clone(),
                crate::render::grid::Units::PIXELS,
                super::super::Storage::Lobby,
            )
            .unwrap();
            let mut reference = super::super::blank(SIZE, clear).unwrap();
            Canvas::draw(&mut reference, commands).unwrap();
            assert!(reference.data() == frame.rgba());
        }
    }

    #[test]
    fn appending_moving_and_removing_a_single_icon_damages_only_its_tiles() {
        let mut cache = None;
        let mut draw = |xs: &[i32]| {
            let mut list = CommandList::new();
            for x in xs {
                list.draw_rect(
                    Color::from_rgb(0x33aaff, 220),
                    at(*x, 36) * Matrix::scale(10., 10.),
                );
            }
            Retained::draw(
                &mut cache,
                SIZE,
                Color::from_rgba(0),
                list,
                crate::render::grid::Units::PIXELS,
                super::super::Storage::Game,
            )
            .unwrap()
        };
        let initial = draw(&[]);
        let tile = |x| Region {
            left: x,
            right: x + 32,
            top: 32,
            bottom: 64,
        };
        let first = draw(&[8]);
        assert_eq!(first.changes_since(&initial.identity()), Some(tile(0)));
        let second = draw(&[8, 297]);
        assert_eq!(second.changes_since(&first.identity()), Some(tile(288)));
        let moved = draw(&[8, 334]);
        assert_eq!(
            moved.changes_since(&second.identity()),
            Some(tile(288).union(tile(320)))
        );
        let last = draw(&[8]);
        assert_eq!(last.changes_since(&moved.identity()), Some(tile(320)));
        assert!(last.rgba() == first.rgba());
        let empty = draw(&[]);
        assert_eq!(empty.changes_since(&last.identity()), Some(tile(0)));
        assert!(empty.rgba() == initial.rgba());
    }

    #[test]
    fn clean_tiles_only_need_repair_for_prior_changes_and_overlapping_paint() {
        let size = (196, 60);
        let screen = Tiles::screen(size);
        let white = Color::from_rgb(0xffffff, 255);
        let mut list = CommandList::new();
        let mask = Matrix::scale(196., 60.);
        list.push_mask();
        list.draw_rect(white, mask);
        list.activate_mask();
        list.draw_rect(white, at(20, 10) * Matrix::scale(64., 10.));
        list.deactivate_mask();
        list.draw_rect(white, mask);
        list.pop_mask();
        let mut damage = Damage {
            stride: screen.right,
            tiles: vec![Pass::Unchanged; screen.right * screen.bottom],
            coverage: screen.spans(&list.commands).unwrap(),
        };
        damage.tiles[1] = Pass::Repaint;
        let stale = Region {
            left: 190,
            top: 35,
            right: 193,
            bottom: 60,
        };
        let paint = damage.intersecting(&list, 0, stale);
        assert_eq!(paint.commands.len(), list.commands.len());
        let mut repaired = Vec::new();
        damage.runs(size, Pass::Restore, |span| repaired.push(span));
        assert_eq!(repaired[0], 0..32);
        assert_eq!(repaired[32], 64..96);
        assert_eq!(repaired[64], 32 * 196 + 160..33 * 196);
        assert_eq!(repaired.len(), 32 * 2 + 28);
    }

    #[test]
    fn distant_changes_survive_recycling_a_frame_or_holding_it_across_a_resize() {
        let mut cache = None;
        let mut draw = |size: (u32, u32), left, right| {
            let mut list = CommandList::new();
            list.draw_rect(Color::from_rgb(0x001122, 80), Matrix::scale(447., 251.));
            list.draw_rect(
                Color::from_rgb(0xff0000, left),
                at(8, 8) * Matrix::scale(12., 12.),
            );
            list.draw_rect(
                Color::from_rgb(0x0000ff, right),
                at(395, 166) * Matrix::scale(20., 12.),
            );
            for n in 0..15 {
                list.draw_rect(
                    Color::from_rgb(0x00ff00, 50),
                    at(17, 15 + n * 13) * Matrix::scale(96., 16.),
                );
            }
            let mut expected = surface(size.0, size.1).unwrap();
            Canvas::draw(&mut expected, list.clone()).unwrap();
            let frame = Retained::draw(
                &mut cache,
                size,
                Color::from_rgba(0),
                list,
                crate::render::grid::Units::PIXELS,
                super::super::Storage::Game,
            )
            .unwrap();
            assert!(frame.rgba() == expected.data());
            frame
        };
        let first = draw(SIZE, 100, 200);
        let alloc = first.rgba().as_ptr();
        drop(first);
        let held = draw(SIZE, 130, 200);
        let snapshot = held.rgba().to_vec();
        let changed = draw(SIZE, 130, 220);
        assert_eq!(changed.rgba().as_ptr(), alloc);
        assert!(changed.changes_since(&held.identity()).unwrap().left >= 384);
        drop(changed);
        draw(SIZE, 90, 220);
        draw(SIZE, 90, 110);
        draw((423, 191), 95, 220);
        assert!(held.rgba() == snapshot);
    }

    #[test]
    fn restoring_the_last_partial_band_leaves_only_dirty_pixels() {
        let screen = Tiles::screen(SIZE);
        let mut tiles = vec![Pass::Restore; screen.right * screen.bottom];
        *tiles.last_mut().unwrap() = Pass::Repaint;
        tiles[1] = Pass::Repaint;
        let repaint = Damage {
            stride: screen.right,
            tiles,
            coverage: vec![],
        };
        assert_eq!(
            repaint.region(SIZE),
            Region {
                left: SIDE,
                ..Region::screen(SIZE)
            }
        );
        let mut image = surface(SIZE.0, SIZE.1).unwrap();
        image.fill(sk::Color::BLACK);
        let mut old = image.clone();
        old.fill(sk::Color::WHITE);
        repaint.reset(&mut image, Some(&old), Color::from_rgba(0));
        assert_eq!(
            image.pixels()[SIDE],
            sk::Color::WHITE.premultiply().to_color_u8()
        );
        assert_eq!(
            image.pixels()[0],
            sk::Color::BLACK.premultiply().to_color_u8()
        );
        repaint.reset(&mut image, None, Color::from_rgba(0));
        assert_eq!(
            image.pixels()[0],
            sk::Color::BLACK.premultiply().to_color_u8()
        );
        repaint.restore(&mut image, &old);
        for (i, pixel) in image.data().as_chunks::<4>().0.iter().enumerate() {
            let x = i % SIZE.0 as usize;
            let y = i / SIZE.0 as usize;
            let changed = (y < SIDE && (SIDE..SIDE * 2).contains(&x))
                || (y >= (screen.bottom - 1) * SIDE && x >= (screen.right - 1) * SIDE);
            assert_eq!(pixel, if changed { &[0; 4] } else { &[255; 4] });
        }
    }
}
