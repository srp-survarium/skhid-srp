//! Most frames of a menu share the entire display list or a background
//! followed by a moving indicator. Reuse an exact prefix ending outside
//! all masks. A texture can change without its display handle changing.
#![forbid(unsafe_code)]

mod damage;
mod filtered;
pub(crate) use filtered::FilterCache;

use super::{
    Canvas, Plane, Region, Texture,
    grid::Units,
    shape::{self, Fill, Shape},
    stencil::Stencil,
    surface, verify,
};
use damage::Damage;
use ruffle_render::{
    commands::{Command, CommandList, RenderBlendMode},
    error::Error,
    transform::Transform,
};
use std::{
    any::Any,
    sync::{Arc, Weak},
};
use swf::Color;
use tiny_skia::Pixmap;

struct Dependency {
    index: usize,
    texture: Texture,
    pixels: Weak<Pixmap>,
}

impl Dependency {
    fn record(out: &mut Vec<Self>, index: usize, cmd: &Command) {
        let remember = |texture: &Texture| Self {
            index,
            texture: texture.clone(),
            pixels: Arc::downgrade(&texture.snapshot()),
        };
        use Command::*;
        match cmd {
            RenderBitmap { bitmap, .. } => {
                if let Some(texture) = Texture::from(bitmap) {
                    out.push(remember(texture));
                }
            }
            RenderShape { shape, .. } => {
                if let Some(shape) = (shape.0.as_ref() as &dyn Any).downcast_ref::<Shape>() {
                    for part in &shape.parts {
                        if let Fill::Bitmap { image, .. } = &part.fill {
                            out.push(remember(image));
                        }
                    }
                }
            }
            Blend(commands, _) => {
                for command in &commands.commands {
                    Self::record(out, index, command);
                }
            }
            RenderAlphaMask {
                maskee_commands,
                mask_commands,
            } => {
                for command in maskee_commands
                    .commands
                    .iter()
                    .chain(&mask_commands.commands)
                {
                    Self::record(out, index, command);
                }
            }
            _ => (),
        }
    }

    fn changed(&self) -> bool {
        !self
            .pixels
            .ptr_eq(&Arc::downgrade(&self.texture.snapshot()))
    }
}

fn transform(a: &Transform, b: &Transform) -> bool {
    a.matrix == b.matrix
        && a.color_transform == b.color_transform
        && a.perspective_projection.is_none()
        && b.perspective_projection.is_none()
}

fn identical(a: &CommandList, b: &CommandList) -> bool {
    a.commands.len() == b.commands.len()
        && a.commands.iter().zip(&b.commands).all(|(a, b)| same(a, b))
}

fn same(a: &Command, b: &Command) -> bool {
    use Command::*;
    match (a, b) {
        (
            RenderShape {
                shape: s,
                transform: x,
            },
            RenderShape {
                shape: t,
                transform: y,
            },
        ) => Arc::ptr_eq(&s.0, &t.0) && transform(x, y),
        (
            RenderBitmap {
                bitmap: s,
                transform: x,
                smoothing: p,
                pixel_snapping: u,
            },
            RenderBitmap {
                bitmap: t,
                transform: y,
                smoothing: q,
                pixel_snapping: v,
            },
        ) => s == t && p == q && u == v && transform(x, y),
        (
            DrawRect {
                color: c,
                matrix: m,
            },
            DrawRect {
                color: d,
                matrix: n,
            },
        )
        | (
            DrawLine {
                color: c,
                matrix: m,
            },
            DrawLine {
                color: d,
                matrix: n,
            },
        )
        | (
            DrawLineRect {
                color: c,
                matrix: m,
            },
            DrawLineRect {
                color: d,
                matrix: n,
            },
        ) => c == d && m == n,
        (PushMask, PushMask)
        | (ActivateMask, ActivateMask)
        | (DeactivateMask, DeactivateMask)
        | (PopMask, PopMask) => true,
        (Blend(x, RenderBlendMode::Builtin(p)), Blend(y, RenderBlendMode::Builtin(q))) => {
            p == q && identical(x, y)
        }
        (
            RenderAlphaMask {
                maskee_commands: x,
                mask_commands: mx,
            },
            RenderAlphaMask {
                maskee_commands: y,
                mask_commands: my,
            },
        ) => identical(x, y) && identical(mx, my),
        _ => false,
    }
}

struct Backdrop {
    count: usize,
    frame: Plane,
}

// The larger lobby surface is a candidate for recycling on the next
// frame. Keep the 32-bit in-process arena bounded at every resolution.
pub(super) enum Storage {
    Game,
    Lobby,
}

impl Storage {
    fn spare_pixels(&self) -> u32 {
        match self {
            Self::Game => 2560 * 1440,
            Self::Lobby => 3840 * 2160,
        }
    }
}

pub(super) struct Retained {
    clear: Color,
    commands: CommandList,
    dependencies: Vec<Dependency>,
    last_common: usize,
    backdrop: Option<Backdrop>,
    frame: Plane,
    // The presenter may still have the latest frame. Recycle the one
    // before that only if nobody observes it. Static views release it.
    spare: Option<Plane>,
    stencils: Vec<Stencil>,
}

impl Retained {
    fn common(&self, next: &CommandList) -> usize {
        let limit = self
            .dependencies
            .iter()
            .find(|d| d.changed())
            .map_or(usize::MAX, |d| d.index);
        let mut depth = 0usize;
        let mut count = 0;
        for (i, (old, new)) in self
            .commands
            .commands
            .iter()
            .zip(&next.commands)
            .take(limit)
            .enumerate()
        {
            if !same(old, new) {
                break;
            }
            match new {
                Command::PushMask => depth += 1,
                Command::PopMask => depth = depth.saturating_sub(1),
                _ => (),
            }
            if depth == 0 {
                count = i + 1;
            }
        }
        count
    }

    pub fn draw(
        previous: &mut Option<Self>,
        size: (u32, u32),
        clear: Color,
        mut commands: CommandList,
        units: Units,
        storage: Storage,
    ) -> Result<Plane, Error> {
        let reference = verify().then(|| commands.clone());
        super::visibility::retain(&mut commands);
        let mut backdrop = None;
        let mut count = 0;
        let mut stable = 0;
        let mut partial = None;
        let mut reusable = None;
        let mut spare = None;
        let mut stencils = Vec::new();
        if let Some(old) = previous.as_mut()
            && old.frame.dimensions() == size
            && old.clear == clear
        {
            count = old.common(&commands);
            stable = count.min(old.last_common);
            if count == commands.commands.len() && count == old.commands.commands.len() {
                old.spare = None;
                old.stencils.clear();
                return Ok(old.frame.clone());
            }
            stencils = std::mem::take(&mut old.stencils);
            if size.0 * size.1 <= storage.spare_pixels() {
                reusable = old.spare.take().and_then(|frame| {
                    let stale = old
                        .frame
                        .changes_since(&frame.identity())
                        .unwrap_or_default();
                    Some((Arc::try_unwrap(frame.pixels).ok()?, stale))
                });
                spare = Some(old.frame.clone());
            }
            backdrop = old.backdrop.take().filter(|cache| cache.count <= count);
            if count == old.commands.commands.len() && count != 0 {
                backdrop = Some(Backdrop {
                    count,
                    frame: old.frame.clone(),
                });
            }
            // A whole PlayerIcons frame can be just a few draws. Each
            // still changes the same full-screen texture, even when the
            // only difference is an appended or removed marker.
            if let Some(damage) = Damage::between(old, &commands, count) {
                partial = Some((damage, old.frame.clone()));
            }
        }
        // Drop the previous display list and release any removed shapes
        // before allocating a resized surface. A presenter can retain its
        // own copy of the last frame independently.
        *previous = None;
        let mut start = backdrop.as_ref().map_or(0, |cache| cache.count);
        // After a window opens or a tab stops animating, what was once
        // an early change can become thousands of stable operations. Let
        // a small cached prefix grow after two matches. Both boundaries
        // are outside masks, so extending it is the same draw in order.
        let mut frame = if let Some((damage, prior)) = &partial
            && !damage.any()
        {
            spare = None;
            prior.clone()
        } else {
            let end = if backdrop.is_some() { stable } else { count };
            let extend =
                end > start && end < commands.commands.len() && size.0 * size.1 <= 3840 * 2160;
            // Stencils and filter inputs have separate storage. Paint
            // reads the destination only at the pixel it is blending.
            // Clean pixels will be restored before this image escapes.
            // A new backdrop, however, must be complete on its own.
            let mut stale = Region::screen(size);
            let mut image = if let Some((damage, _)) = &partial
                && !extend
            {
                let mut image = match reusable {
                    Some((image, changed)) => {
                        stale = changed;
                        image
                    }
                    None => surface(size.0, size.1)?,
                };
                damage.reset(
                    &mut image,
                    backdrop.as_ref().map(|b| b.frame.pixels.as_ref()),
                    clear,
                );
                image
            } else {
                match (&backdrop, reusable.map(|(pixels, _)| pixels)) {
                    (Some(cache), Some(mut image)) => {
                        image.data_mut().copy_from_slice(cache.frame.rgba());
                        image
                    }
                    (Some(cache), None) => super::duplicate(&cache.frame.pixels)?,
                    (None, Some(mut image)) => {
                        if clear.a == 0 {
                            image.data_mut().fill(0);
                        } else {
                            image.fill(shape::color(clear));
                        }
                        image
                    }
                    (None, None) => blank(size, clear)?,
                }
            };
            if extend {
                drop(backdrop.take());
                Canvas::paint(
                    &mut image,
                    segment(&commands.commands[start..end]),
                    &mut stencils,
                    units,
                    None,
                )?;
                backdrop = Some(Backdrop {
                    count: end,
                    frame: Plane::new(Arc::new(super::duplicate(&image)?)),
                });
                start = end;
            }
            if let Some((damage, prior)) = &mut partial {
                #[cfg(windows)]
                let _time = crate::trace::Work::Partial.begin();
                Canvas::paint(
                    &mut image,
                    damage.intersecting(&commands, start, stale),
                    &mut stencils,
                    units,
                    Some(damage.region(size)),
                )?;
                damage.restore(&mut image, &prior.pixels);
            } else {
                #[cfg(windows)]
                let _time = crate::trace::Work::Full.begin();
                Canvas::paint(
                    &mut image,
                    segment(&commands.commands[start..]),
                    &mut stencils,
                    units,
                    None,
                )?;
            }
            let mut plane = Plane::new(Arc::new(image));
            if let Some((damage, prior)) = &partial {
                plane.changed_from(prior, damage.region(size));
            }
            plane
        };
        if partial.is_some()
            && let Some(reference) = reference
        {
            let mut fresh = blank(size, clear)?;
            Canvas::paint(&mut fresh, reference, &mut Vec::new(), units, None)?;
            let matches = fresh.data() == frame.rgba();
            debug_assert!(matches, "partial redraw differs from full draw");
            if matches {
                #[cfg(windows)]
                crate::trace::REDRAWS.record();
            } else {
                #[cfg(windows)]
                crate::trace::REPAINT_MISMATCH.record();
                frame = Plane::new(Arc::new(fresh));
                backdrop = None;
            }
        }
        let mut dependencies = Vec::new();
        for (index, cmd) in commands.commands.iter().enumerate() {
            Dependency::record(&mut dependencies, index, cmd);
        }
        // Reuse buffers only on a viewport of the same dimensions.
        // Bound retained mask storage independently of nesting depth.
        stencils.truncate((8 * 1024 * 1024 / (size.0 * size.1)) as usize);
        *previous = Some(Self {
            clear,
            commands,
            dependencies,
            last_common: count,
            backdrop,
            frame: frame.clone(),
            spare,
            stencils,
        });
        Ok(frame)
    }
}

fn blank((w, h): (u32, u32), clear: Color) -> Result<Pixmap, Error> {
    let mut image = surface(w, h)?;
    if clear.a != 0 {
        image.fill(shape::color(clear));
    }
    Ok(image)
}

fn segment(commands: &[Command]) -> CommandList {
    let mut list = CommandList::new();
    list.commands.extend_from_slice(commands);
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruffle_render::{bitmap::PixelSnapping, commands::CommandHandler, matrix::Matrix};

    #[test]
    fn recycling_uses_only_unobserved_frames_and_drops_the_spare_at_rest() {
        let clear = Color::from_rgba(0);
        let mut cache = None;
        let draw = |cache: &mut Option<Retained>, width: f32| {
            let mut commands = CommandList::new();
            commands.draw_rect(Color::from_rgba(0xaabbccff), Matrix::scale(width, 32.));
            Retained::draw(
                cache,
                (64, 32),
                clear,
                commands,
                Units::PIXELS,
                Storage::Game,
            )
            .unwrap()
        };
        let still_displayed = draw(&mut cache, 64.);
        let snapshot = still_displayed.rgba().to_vec();
        let second = draw(&mut cache, 32.);
        let allocation = second.rgba().as_ptr();
        let identity = second.identity();
        drop(second);
        draw(&mut cache, 24.);
        let fourth = draw(&mut cache, 16.);
        assert_eq!(fourth.rgba().as_ptr(), allocation);
        assert!(identity.upgrade().is_none());
        assert_eq!(
            fourth.changes_since(&identity),
            Some(super::super::Region::screen((64, 32)))
        );
        assert_eq!(still_displayed.rgba(), snapshot);
        assert_eq!(&fourth.rgba()[63 * 4..64 * 4], &[0; 4]);
        assert!(cache.as_ref().unwrap().spare.is_some());
        draw(&mut cache, 16.);
        assert!(cache.unwrap().spare.is_none());
    }

    #[test]
    fn exact_reuse_and_changing_texture_behind_the_same_handle() {
        let handle = Texture::register(surface(4, 4).unwrap());
        let mut commands = CommandList::new();
        commands.render_bitmap(
            handle.clone(),
            Transform::default(),
            false,
            PixelSnapping::Never,
        );
        let mut cache = None;
        let clear = Color::from_rgba(0);
        let mut draw = |commands: &CommandList| {
            Retained::draw(
                &mut cache,
                (8, 8),
                clear,
                commands.clone(),
                Units::PIXELS,
                Storage::Game,
            )
            .unwrap()
        };
        let initial = draw(&commands);
        assert!(draw(&commands).changes_since(&initial.identity()).is_none());
        let mut changed = surface(4, 4).unwrap();
        changed.fill(tiny_skia::Color::WHITE);
        Texture::from(&handle).unwrap().publish(changed);
        let next = draw(&commands);
        assert!(initial.rgba() != next.rgba());
        assert_eq!(&initial.rgba()[..4], &[0; 4]);
        assert_eq!(&next.rgba()[..4], &[255; 4]);
        let mut equal = surface(4, 4).unwrap();
        equal.fill(tiny_skia::Color::WHITE);
        Texture::from(&handle).unwrap().publish(equal);
        assert!(draw(&commands).changes_since(&next.identity()).is_none());
    }

    #[test]
    fn a_settled_window_can_join_the_backdrop_and_leave_it_again() {
        let mut cache = None;
        let clear = Color::from_rgba(0);
        for (panel, indicator, expected) in [
            (0, 1, None),
            (1, 2, Some(1)),
            (1, 3, Some(1)),
            (1, 4, Some(3)),
            (0, 5, Some(1)),
        ] {
            let mut list = CommandList::new();
            list.draw_rect(Color::from_rgb(0x003366, 255), Matrix::scale(8., 8.));
            list.draw_rect(
                Color::from_rgb(0xffffff, 40 + panel * 160),
                Matrix::scale(6., 6.),
            );
            list.draw_rect(Color::from_rgb(0x009900, 0x70), Matrix::scale(4., 4.));
            list.draw_rect(
                Color::from_rgb(0xff0000, indicator * 40),
                Matrix::scale(2., 2.),
            );
            let reference = Retained::draw(
                &mut None,
                (8, 8),
                clear,
                list.clone(),
                Units::PIXELS,
                Storage::Game,
            )
            .unwrap();
            let got = Retained::draw(
                &mut cache,
                (8, 8),
                clear,
                list,
                Units::PIXELS,
                Storage::Game,
            )
            .unwrap();
            assert_eq!(got.rgba(), reference.rgba());
            let prefix = cache.as_ref().and_then(|item| item.backdrop.as_ref());
            assert_eq!(prefix.map(|b| b.count), expected);
        }
    }

    #[test]
    fn changed_mask_content_restarts_the_whole_mask() {
        let mut cache = None;
        let clear = Color::from_rgba(0);
        for alpha in [0x30, 0x70, 0xff] {
            let mut list = CommandList::new();
            list.draw_rect(Color::from_rgb(0x0000ff, 255), Matrix::scale(8., 8.));
            list.push_mask();
            list.draw_rect(Color::from_rgba(0xffffffff), Matrix::scale(4., 4.));
            list.activate_mask();
            list.draw_rect(Color::from_rgb(0xff0000, alpha), Matrix::scale(8., 8.));
            list.deactivate_mask();
            list.pop_mask();
            let reference = Retained::draw(
                &mut None,
                (8, 8),
                clear,
                list.clone(),
                Units::PIXELS,
                Storage::Game,
            )
            .unwrap();
            let got = Retained::draw(
                &mut cache,
                (8, 8),
                clear,
                list,
                Units::PIXELS,
                Storage::Game,
            )
            .unwrap();
            assert!(reference.rgba() == got.rgba());
        }
        assert_eq!(cache.unwrap().backdrop.unwrap().count, 1);
    }
}
