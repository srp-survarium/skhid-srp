//! Writable surfaces used by native controls. An edit takes a copy only
//! if the previous frame or a readback still owns a snapshot. In
//! particular, filling an atlas one pixel at a time stays linear.
use super::*;

/// Take ownership of a decoded premultiplied surface. No staging copy.
pub(crate) fn adopt(size: Viewport, data: Vec<u8>) -> Result<BitmapHandle, Error> {
    let (width, height) = size.dimensions();
    let size = IntSize::from_wh(width, height).ok_or(Error::TooLarge)?;
    let image = Pixmap::from_vec(data, size).ok_or(Error::TooLarge)?;
    Ok(Texture::register(image))
}

pub(crate) fn new(width: u32, height: u32, fill: tiny_skia::Color) -> Result<BitmapHandle, Error> {
    let mut image = surface(width, height)?;
    if fill.alpha() != 0. {
        image.fill(fill);
    }
    Ok(Texture::register(image))
}

pub(crate) fn read(handle: &BitmapHandle) -> Result<Arc<Pixmap>, Error> {
    Texture::from(handle)
        .map(Texture::snapshot)
        .ok_or(Error::UnknownType)
}

pub(crate) fn copy(handle: &BitmapHandle) -> Result<BitmapHandle, Error> {
    // Separate texture identities, one shared allocation until an edit.
    Ok(Texture::shared(read(handle)?, text::Content::Art))
}

pub(crate) fn edit(handle: &BitmapHandle, change: impl FnOnce(&mut Pixmap)) -> Result<(), Error> {
    let texture = Texture::from(handle).ok_or(Error::UnknownType)?;
    let mut surface = texture.0.write().unwrap_or_else(|e| e.into_inner());
    if Arc::get_mut(&mut surface.image).is_none() {
        surface.image = Arc::new(duplicate(&surface.image)?);
    }
    let pixels = Arc::get_mut(&mut surface.image).ok_or(Error::UnknownType)?;
    change(pixels);
    surface.content = text::Content::Art;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decoded_buffers_and_unmodified_copies_share_the_pixels() {
        let data = vec![3, 4, 5, 8];
        let address = data.as_ptr();
        let original = adopt(Viewport::new(1, 1).unwrap(), data).unwrap();
        let clone = copy(&original).unwrap();
        assert_eq!(read(&original).unwrap().data().as_ptr(), address);
        assert!(Arc::ptr_eq(
            &read(&original).unwrap(),
            &read(&clone).unwrap()
        ));
        edit(&clone, |p| p.fill(tiny_skia::Color::WHITE)).unwrap();
        assert_eq!(read(&original).unwrap().data(), [3, 4, 5, 8]);
        assert_eq!(read(&clone).unwrap().data(), [255; 4]);
        edit(&original, |p| p.fill(tiny_skia::Color::TRANSPARENT)).unwrap();
        assert_eq!(read(&clone).unwrap().data(), [255; 4]);
    }

    #[test]
    fn editing_preserves_previous_frames() {
        let handle = new(1, 1, tiny_skia::Color::TRANSPARENT).unwrap();
        let before = read(&handle).unwrap();
        edit(&handle, |p| p.fill(tiny_skia::Color::WHITE)).unwrap();
        assert_eq!(before.data(), [0; 4]);
        assert_eq!(read(&handle).unwrap().data(), [255; 4]);
    }
}
