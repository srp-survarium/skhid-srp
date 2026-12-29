//! Decoded sheets belong to the artwork. A writable copy belongs to one
//! BitmapData instance. Disposing that instance cannot discard another
//! icon's source or an already submitted frame.
use super::*;
use crate::render::pixels;
use ruffle_render::{
    bitmap::{PixelRegion, PixelSnapping},
    quality::StageQuality,
    utils,
};
use tiny_skia as sk;

#[derive(Clone)]
pub(in crate::ui) enum Image {
    Shared {
        symbol: u16,
        size: BitmapSize,
    },
    Owned {
        handle: BitmapHandle,
        size: BitmapSize,
        transparent: bool,
    },
    Disposed,
}

impl Image {
    fn size(&self) -> Option<BitmapSize> {
        match self {
            Self::Shared { size, .. } | Self::Owned { size, .. } => Some(*size),
            Self::Disposed => None,
        }
    }

    fn rect(&self) -> Option<Rect> {
        let size = self.size()?;
        Some(Rect::size(size.width.into(), size.height.into()))
    }

    pub(in crate::ui) fn handle(&self, art: &art::Art) -> crate::Result<Option<BitmapHandle>> {
        match self {
            Self::Shared { symbol, .. } => art.bitmap(*symbol).map(Some),
            Self::Owned { handle, .. } => Ok(Some(handle.clone())),
            Self::Disposed => Ok(None),
        }
    }

    fn shared(art: &art::Art, symbol: u16) -> Reply<Self> {
        let bounds = art.bounds(symbol, 0).ok_or(Fault::Artwork)?;
        Ok(Self::Shared {
            symbol,
            size: BitmapSize {
                width: bounds.width as u32,
                height: bounds.height as u32,
            },
        })
    }
}

impl Store {
    pub(in crate::ui) fn pixels(&self, id: Id) -> Option<&Image> {
        match &self.node(id).body {
            Body::Pixels(image) => Some(image),
            Body::Display(_) => {
                let data = self.field(id, "bitmapData")?.id()?;
                if let Body::Pixels(image) = &self.node(data).body {
                    Some(image)
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}

fn unpack(argb: u32, transparent: bool) -> sk::ColorU8 {
    let [a, r, g, b] = argb.to_be_bytes();
    sk::ColorU8::from_rgba(r, g, b, if transparent { a } else { 255 })
}

fn packed(p: sk::PremultipliedColorU8) -> u32 {
    let p = p.demultiply();
    u32::from_be_bytes([p.alpha(), p.red(), p.green(), p.blue()])
}

fn mask(picture: &data::Picture, size: BitmapSize, handle: &BitmapHandle) -> Reply<()> {
    let Some(alpha) = picture.alpha else {
        return Ok(());
    };
    let mut decoder = png::Decoder::new(std::io::Cursor::new(alpha))
        .read_info()
        .map_err(|_| Fault::Artwork)?;
    let info = decoder.info();
    if (info.width, info.height) != (size.width, size.height)
        || info.bit_depth != png::BitDepth::Eight
    {
        return Err(Fault::Artwork);
    }
    let stride = info.color_type.samples();
    let mut buffer = vec![0; decoder.output_buffer_size().ok_or(Fault::Artwork)?];
    decoder
        .next_frame(&mut buffer)
        .map_err(|_| Fault::Artwork)?;
    pixels::edit(handle, |image| {
        for (pixel, mask) in image
            .pixels_mut()
            .iter_mut()
            .zip(buffer.chunks_exact(stride))
        {
            *pixel = sk::ColorU8::from_rgba(pixel.red(), pixel.green(), pixel.blue(), mask[0])
                .premultiply();
        }
    })
    .map_err(|_| Fault::Artwork)
}

impl View {
    pub(in crate::ui) fn show_picture(&self, picture: &data::Picture) -> Reply {
        let bitmap =
            utils::decode_define_bits_jpeg(picture.jpeg, None).map_err(|_| Fault::Artwork)?;
        let size = BitmapSize {
            width: bitmap.width(),
            height: bitmap.height(),
        };
        let handle = self
            .renderer
            .borrow_mut()
            .register_bitmap(bitmap)
            .map_err(|_| Fault::Artwork)?;
        mask(picture, size, &handle)?;
        let source = self.allocate(
            "BitmapData",
            Body::Pixels(Image::Owned {
                handle,
                size,
                transparent: picture.alpha.is_some(),
            }),
        );
        let content = self.new_visual("Bitmap", &[source, self.text("auto"), Flag(true)])?;
        let loader = self.new_visual("Loader", &[])?;
        self.send(loader, "addChild", &[content])?;
        Ok(loader)
    }

    pub(in crate::ui) fn linked_image(&self, symbol: u16) -> Reply {
        Ok(self.image_node(Image::shared(&self.art, symbol)?))
    }

    pub(in crate::ui) fn image_node(&self, image: Image) -> V {
        self.allocate("BitmapData", Body::Pixels(image))
    }

    /// One made of these pixels, row by row from the top.
    pub(in crate::ui) fn painted_image(
        &self,
        (width, height): (u32, u32),
        argb: &[u32],
    ) -> Reply<Image> {
        let handle =
            pixels::new(width, height, sk::Color::TRANSPARENT).map_err(|_| Fault::Range)?;
        pixels::edit(&handle, |image| {
            for (pixel, &argb) in image.pixels_mut().iter_mut().zip(argb) {
                *pixel = unpack(argb, true).premultiply();
            }
        })
        .map_err(|_| Fault::Limit)?;
        Ok(Image::Owned {
            handle,
            size: BitmapSize { width, height },
            transparent: true,
        })
    }

    /// All of a bitmap symbol. The artwork keeps the pixels.
    pub(in crate::ui) fn whole_image(&self, symbol: u16) -> Reply<Image> {
        Image::shared(&self.art, symbol)
    }

    /// One of its own with nothing on it.
    pub(in crate::ui) fn clear_image(&self, size: BitmapSize) -> Reply<Image> {
        let handle = pixels::new(size.width, size.height, sk::Color::TRANSPARENT)
            .map_err(|_| Fault::Range)?;
        Ok(Image::Owned {
            handle,
            size,
            transparent: true,
        })
    }

    /// The pixels from this one on, as many as `size` has.
    pub(in crate::ui) fn cut_image(
        &self,
        source: &Image,
        (x, y): (u32, u32),
        size: BitmapSize,
    ) -> Reply<Image> {
        let cut = self.clear_image(size)?;
        let handle = |image: &Image| self.pixels_of(image)?.ok_or(Fault::Argument);
        let transform = Transform {
            matrix: geometry::translate(-f64::from(x), -f64::from(y)),
            ..Default::default()
        };
        let mut commands = CommandList::new();
        commands.render_bitmap(handle(source)?, transform, false, PixelSnapping::Never);
        self.render_into(handle(&cut)?, size, commands)?;
        Ok(cut)
    }

    /// A copy with each colour made of the old ones, four rows of what it
    /// takes of red, green, blue, alpha and white.
    pub(in crate::ui) fn mixed_image(&self, source: &Image, matrix: [f32; 20]) -> Reply<Image> {
        let size = source.size().ok_or(Fault::Argument)?;
        let original = self.pixels_of(source)?.ok_or(Fault::Argument)?;
        let handle = pixels::copy(&original).map_err(|_| Fault::Limit)?;
        let mix = swf::Filter::ColorMatrixFilter(Box::new(swf::ColorMatrixFilter { matrix }));
        let whole = Rect::size(size.width.into(), size.height.into());
        self.filter_into(handle.clone(), whole, handle.clone(), (0, 0), (&mix).into())?;
        Ok(Image::Owned {
            handle,
            size,
            transparent: true,
        })
    }

    fn pixels_of(&self, image: &Image) -> Reply<Option<BitmapHandle>> {
        image.handle(&self.art).map_err(|_| Fault::Artwork)
    }

    fn render_into(
        &self,
        target: BitmapHandle,
        size: BitmapSize,
        commands: CommandList,
    ) -> Reply<()> {
        self.renderer
            .borrow_mut()
            .render_offscreen(
                target,
                commands,
                StageQuality::High,
                PixelRegion::for_whole_size(size.width, size.height),
            )
            .map(drop)
            .ok_or(Fault::Artwork)
    }

    fn filter_into(
        &self,
        source: BitmapHandle,
        area: Rect,
        target: BitmapHandle,
        at: (i32, i32),
        filter: ruffle_render::filters::Filter,
    ) -> Reply<()> {
        self.renderer
            .borrow_mut()
            .apply_filter(
                source,
                (area.x as u32, area.y as u32),
                (area.width as u32, area.height as u32),
                target,
                at,
                filter,
            )
            .map(drop)
            .ok_or(Fault::Artwork)
    }

    pub(in crate::ui) fn image(&self, name: Name, args: &[V]) -> Reply<Image> {
        if let Some(symbol) = self.symbol_for(name) {
            return Image::shared(&self.art, symbol);
        }
        let width = self.int(arg(args, 0)) as u32;
        let height = self.int(arg(args, 1)) as u32;
        let size = BitmapSize { width, height };
        let transparent = args.get(2).is_none_or(|&v| self.truth(v));
        let fill = unpack(
            args.get(3).map_or(0xffffffff, |&v| self.int(v) as u32),
            transparent,
        );
        let color = sk::Color::from_rgba8(fill.red(), fill.green(), fill.blue(), fill.alpha());
        let handle = pixels::new(width, height, color).map_err(|_| Fault::Range)?;
        Ok(Image::Owned {
            handle,
            size,
            transparent,
        })
    }

    pub(in crate::ui) fn bitmap_rect(&self, store: &Store, id: Id) -> Option<Rect> {
        store.pixels(id)?.rect()
    }

    pub(in crate::ui) fn read_image(&self, target: V, key: &str) -> Reply<Option<V>> {
        let image = self
            .store
            .borrow()
            .pixels(target.id().ok_or(Fault::Target)?)
            .cloned()
            .ok_or(Fault::Target)?;
        let rect = image.rect().unwrap_or_default();
        Ok(Some(match key {
            "width" => Number(rect.width),
            "height" => Number(rect.height),
            "rect" => self.rectangle(rect),
            "transparent" => Flag(!matches!(
                image,
                Image::Owned {
                    transparent: false,
                    ..
                }
            )),
            _ => return Ok(None),
        }))
    }

    /// The box of the pixels that have this colour under the mask, or of
    /// those that have not.
    pub(in crate::ui) fn color_area(
        &self,
        handle: &BitmapHandle,
        mask: u32,
        color: u32,
        find: bool,
    ) -> Reply<Rect> {
        let image = pixels::read(handle).map_err(|_| Fault::Artwork)?;
        Ok(color_bounds(&image, mask, color, find))
    }

    pub(super) fn resolve_image(&self, source: V) -> Reply<Option<(BitmapHandle, BitmapSize)>> {
        let store = self.store.borrow();
        let Some(image) = source.id().and_then(|id| store.pixels(id)) else {
            return Ok(None);
        };
        let Some(size) = image.size() else {
            return Ok(None);
        };
        Ok(self.pixels_of(image)?.map(|h| (h, size)))
    }

    fn editable(&self, id: Id) -> Reply<(BitmapHandle, BitmapSize, bool)> {
        let mut store = self.store.borrow_mut();
        let Body::Pixels(image) = &mut store.node_mut(id).body else {
            return Err(Fault::Target);
        };
        if let Image::Shared { symbol, size } = *image {
            let original = self.art.bitmap(symbol).map_err(|_| Fault::Artwork)?;
            let handle = pixels::copy(&original).map_err(|_| Fault::Limit)?;
            *image = Image::Owned {
                handle,
                size,
                transparent: true,
            };
        }
        let Image::Owned {
            handle,
            size,
            transparent,
        } = image
        else {
            return Err(Fault::Argument);
        };
        Ok((handle.clone(), *size, *transparent))
    }

    /// A picture of its own, cut from a bitmap symbol.
    pub(in crate::ui) fn cut_image(
        &self,
        symbol: u16,
        (x, y): (u32, u32),
        (width, height): (u32, u32),
    ) -> Reply {
        let sheet = self.art.bitmap(symbol).map_err(|_| Fault::Artwork)?;
        let handle =
            pixels::new(width, height, sk::Color::TRANSPARENT).map_err(|_| Fault::Range)?;
        let size = BitmapSize { width, height };
        let transform = Transform {
            matrix: geometry::translate(-f64::from(x), -f64::from(y)),
            ..Default::default()
        };
        let whole = Rect::size(width.into(), height.into());
        self.draw_onto(handle.clone(), size, whole, |commands| {
            commands.render_bitmap(sheet, transform, false, PixelSnapping::Never);
            Ok(())
        })?;
        Ok(self.allocate(
            "BitmapData",
            Body::Pixels(Image::Owned {
                handle,
                size,
                transparent: true,
            }),
        ))
    }

    fn draw_pixels(&self, target: BitmapHandle, size: BitmapSize, args: &[V]) -> Reply<()> {
        let source = arg(args, 0);
        let transform = Transform {
            matrix: self.matrix(arg(args, 1)),
            color_transform: self.color(arg(args, 2)),
            ..Default::default()
        };
        let smoothing = self.truth(arg(args, 5));
        let clip = arg(args, 4);
        let bounds = Rect::size(size.width.into(), size.height.into());
        let region = if clip.missing() {
            bounds
        } else {
            let Some(rect) = bounds.intersection(self.rect(clip)) else {
                return Ok(());
            };
            rect
        };
        self.draw_onto(target, size, region, |commands| {
            if let Some((handle, _)) = self.resolve_image(source)? {
                commands.render_bitmap(handle, transform, smoothing, PixelSnapping::Never);
                return Ok(());
            }
            self.draw_into(source.id().ok_or(Fault::Argument)?, transform, commands)
                .map_err(|_| Fault::Artwork)
        })
    }

    /// Draws over a picture's own pixels, within `region` of them.
    fn draw_onto(
        &self,
        target: BitmapHandle,
        size: BitmapSize,
        region: Rect,
        draw: impl FnOnce(&mut CommandList) -> Reply<()>,
    ) -> Reply<()> {
        let mut commands = CommandList::new();
        let bounds = Rect::size(size.width.into(), size.height.into());
        let mask = geometry::translate(region.x, region.y)
            * Matrix::scale(region.width as f32, region.height as f32);
        if region != bounds {
            commands.push_mask();
            commands.draw_rect(Color::WHITE, mask);
            commands.activate_mask();
        }
        draw(&mut commands)?;
        if region != bounds {
            commands.deactivate_mask();
            commands.draw_rect(Color::WHITE, mask);
            commands.pop_mask();
        }
        self.render_into(target, size, commands)
    }

    pub(in crate::ui) fn image_method(&self, object: V, method: Name, args: &[V]) -> Reply {
        let id = object.id().ok_or(Fault::Target)?;
        let first = arg(args, 0);
        let second = arg(args, 1);
        let x = self.int(first) as u32;
        let y = self.int(second) as u32;
        match method {
            "dispose" => {
                self.store.borrow_mut().node_mut(id).body = Body::Pixels(Image::Disposed);
            }
            "lock" | "unlock" => {} // Writes are synchronous on the view thread.
            "getColorBoundsRect" => {
                let (handle, _) = self.resolve_image(object)?.ok_or(Fault::Argument)?;
                let find = args.get(2).is_none_or(|&v| self.truth(v));
                return Ok(self.rectangle(self.color_area(&handle, x, y, find)?));
            }
            "clone" | "getPixel" | "getPixel32" => {
                let (handle, size) = self.resolve_image(object)?.ok_or(Fault::Argument)?;
                if method == "clone" {
                    let transparent = self.truth(self.get(object, "transparent")?);
                    let handle = pixels::copy(&handle).map_err(|_| Fault::Limit)?;
                    return Ok(self.allocate(
                        "BitmapData",
                        Body::Pixels(Image::Owned {
                            handle,
                            size,
                            transparent,
                        }),
                    ));
                }
                let image = pixels::read(&handle).map_err(|_| Fault::Artwork)?;
                let mask = if method == "getPixel" {
                    0xffffff
                } else {
                    0xffffffff
                };
                return Ok(Number(f64::from(
                    mask & image.pixel(x, y).map_or(0, packed),
                )));
            }
            "setPixel" | "setPixel32" | "fillRect" => {
                let (handle, size, transparent) = self.editable(id)?;
                let fill = method == "fillRect";
                let rect = if fill {
                    self.rect(first)
                } else {
                    Rect {
                        x: x.into(),
                        y: y.into(),
                        width: 1.,
                        height: 1.,
                    }
                };
                let argb = self.int(arg(args, if fill { 1 } else { 2 })) as u32;
                let argb = if method == "setPixel" && transparent {
                    let saved = pixels::read(&handle).map_err(|_| Fault::Artwork)?;
                    (argb & 0x00ffffff) | (saved.pixel(x, y).map_or(0, packed) & 0xff000000)
                } else {
                    argb
                };
                let value = unpack(argb, transparent).premultiply();
                let mut region = PixelRegion::for_region_i32(
                    rect.x as i32,
                    rect.y as i32,
                    rect.width as i32,
                    rect.height as i32,
                );
                region.clamp(size.width, size.height);
                pixels::edit(&handle, |p| {
                    for y in region.y_min..region.y_max {
                        let row = y * size.width;
                        p.pixels_mut()
                            [(row + region.x_min) as usize..(row + region.x_max) as usize]
                            .fill(value);
                    }
                })
                .map_err(|_| Fault::Limit)?;
            }
            "draw" => {
                let (target, size, _) = self.editable(id)?;
                self.draw_pixels(target, size, args)?;
            }
            "copyPixels" | "applyFilter" => {
                let (source, _) = self.resolve_image(first)?.ok_or(Fault::Argument)?;
                let (dest, _, _) = self.editable(id)?;
                let area = self.rect(second);
                let (dx, dy) = self.xy(arg(args, 2));
                let filter = if method == "copyPixels" {
                    ruffle_render::filters::Filter::ColorMatrixFilter(Default::default())
                } else {
                    (&self.filter(arg(args, 3)).ok_or(Fault::Argument)?).into()
                };
                self.filter_into(source, area, dest, (dx as i32, dy as i32), filter)?;
            }
            _ => return Err(Fault::UnknownMethod),
        }
        Ok(Undefined)
    }
}

fn color_bounds(image: &sk::Pixmap, mask: u32, color: u32, find: bool) -> Rect {
    let (mut left, mut top, mut right, mut bottom) = (image.width(), image.height(), 0, 0);
    for (i, pixel) in image.pixels().iter().enumerate() {
        if (packed(*pixel) & mask == color) == find {
            let (x, y) = (i as u32 % image.width(), i as u32 / image.width());
            left = left.min(x);
            top = top.min(y);
            right = right.max(x + 1);
            bottom = bottom.max(y + 1);
        }
    }
    Rect {
        x: if left < right { left.into() } else { 0. },
        y: if top < bottom { top.into() } else { 0. },
        width: right.saturating_sub(left).into(),
        height: bottom.saturating_sub(top).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minimap_bounds_ignore_empty_margins() {
        let mut image = sk::Pixmap::new(8, 4).unwrap();
        assert_eq!(color_bounds(&image, 0xffffff, 0, false), Rect::default());
        image.pixels_mut()[10] = sk::PremultipliedColorU8::from_rgba(80, 40, 0, 80).unwrap();
        image.pixels_mut()[22] = sk::PremultipliedColorU8::from_rgba(12, 2, 3, 200).unwrap();
        assert_eq!(
            color_bounds(&image, 0xffffff, 0, false),
            Rect {
                x: 2.,
                y: 1.,
                width: 5.,
                height: 2.
            }
        );
    }
}
