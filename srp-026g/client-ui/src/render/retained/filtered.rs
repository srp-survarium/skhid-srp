//! Filtered children are complete before a parent samples them. A saved
//! group is reusable only when every command, setting and source image
//! still agrees. A bitmap handle alone does not identify its pixels.
use super::{Dependency, identical};
use crate::render::{Canvas, Raster, Texture, filters, surface, text};
use ruffle_render::{bitmap::BitmapHandle, commands::CommandList, error::Error, filters::Filter};

pub(crate) struct FilterCache {
    handle: BitmapHandle,
    size: (u32, u32),
    commands: CommandList,
    dependencies: Vec<Dependency>,
    filters: Vec<Filter>,
}

impl Raster {
    pub(crate) fn filtered(
        &self,
        slot: &mut Option<Box<FilterCache>>,
        size: (u32, u32),
        mut commands: CommandList,
        filters: Vec<Filter>,
    ) -> Result<BitmapHandle, Error> {
        let content = text::prepare(&self.output, &mut commands);
        if let Some(saved) = slot.as_ref()
            && saved.size == size
            && saved.filters == filters
            && identical(&saved.commands, &commands)
            && !saved.dependencies.iter().any(Dependency::changed)
        {
            return Ok(saved.handle.clone());
        }
        #[cfg(windows)]
        let _time = crate::trace::Work::Cache.begin();
        let mut image = surface(size.0, size.1)?;
        Canvas::draw(&mut image, commands.clone())?;
        for filter in &filters {
            filters::apply(&mut image, filter)?;
        }
        let handle = if let Some(saved) = slot.as_ref()
            && saved.size == size
        {
            Texture::from(&saved.handle)
                .ok_or(Error::UnknownType)?
                .publish_as(image, content);
            saved.handle.clone()
        } else {
            Texture::register_as(image, content)
        };
        let mut dependencies = Vec::new();
        for (i, c) in commands.commands.iter().enumerate() {
            Dependency::record(&mut dependencies, i, c);
        }
        *slot = Some(Box::new(FilterCache {
            handle: handle.clone(),
            size,
            commands,
            dependencies,
            filters,
        }));
        Ok(handle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Movie, Viewport,
        render::{Output, pixels},
    };
    use ruffle_render::bitmap::PixelSnapping;
    use ruffle_render::commands::CommandHandler;

    #[test]
    fn filter_invalidates_on_a_write_through_the_same_bitmap_handle() {
        let raster = Raster::new(
            Viewport::new(8, 8).unwrap(),
            Output::Stage(Movie::MainMenu),
            Default::default(),
        );
        let source = pixels::new(8, 8, tiny_skia::Color::WHITE).unwrap();
        let mut list = CommandList::new();
        list.render_bitmap(
            source.clone(),
            Default::default(),
            false,
            PixelSnapping::Always,
        );
        let mut cache = None;
        let mut draw = || {
            let target = raster
                .filtered(
                    &mut cache,
                    (8, 8),
                    list.clone(),
                    vec![Filter::ColorMatrixFilter(Default::default())],
                )
                .unwrap();
            pixels::read(&target).unwrap()
        };
        let before = draw();
        assert_eq!(before.data()[3], 255);
        assert!(std::sync::Arc::ptr_eq(&before, &draw()));
        pixels::edit(&source, |pixmap| pixmap.fill(tiny_skia::Color::TRANSPARENT)).unwrap();
        let after = draw();
        assert_eq!(after.data()[3], 0);
        assert_eq!(before.data()[3], 255);
    }
}
