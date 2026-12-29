//! Build commands directly from the native tree. The same painter handles
//! the screen, filtered subtrees and offscreen BitmapData draws. No
//! handlers run while the tree and renderer are borrowed for a frame.
use super::*;
use crate::{Error, Result, render::Frame};
use ruffle_render::{
    bitmap::PixelSnapping,
    commands::{CommandHandler, CommandList, RenderBlendMode},
    filters::Filter as Effect,
    transform::Transform,
};
use swf::{Color, Depth, Twips};

struct Painter<'a> {
    view: &'a View,
    store: &'a Store,
    raster: &'a mut Raster,
}

#[derive(Clone, Copy)]
enum Pass {
    Image(Rect),
    Stencil,
}

fn transformed(parent: &Transform, display: &Display) -> Transform {
    Transform {
        matrix: parent.matrix * display.local(),
        color_transform: parent.color_transform * display.color,
        ..Default::default()
    }
}

fn enter_mask(list: &mut CommandList, mask: &CommandList) {
    list.push_mask();
    list.commands.extend_from_slice(&mask.commands);
    list.activate_mask();
}

fn leave_mask(list: &mut CommandList, mask: CommandList) {
    list.deactivate_mask();
    list.commands.extend(mask.commands);
    list.pop_mask();
}

fn rectangle(r: Rect) -> Matrix {
    geometry::translate(r.x, r.y) * Matrix::scale(r.width as f32, r.height as f32)
}

fn filter_area(mut rect: Rect, filters: &[Effect]) -> Rect {
    for filter in filters {
        let r = swf::Rectangle {
            x_min: Twips::from_pixels(rect.x),
            y_min: Twips::from_pixels(rect.y),
            x_max: Twips::from_pixels(rect.right()),
            y_max: Twips::from_pixels(rect.bottom()),
        };
        rect = Rect::from_swf(&filter.calculate_dest_rect(r));
    }
    let (x, y) = (rect.x.floor(), rect.y.floor());
    Rect {
        x,
        y,
        width: rect.right().ceil() - x,
        height: rect.bottom().ceil() - y,
    }
}

impl Painter<'_> {
    fn display(&self, id: Id) -> Result<&Display> {
        self.store
            .visual(id)
            .ok_or(Error::Movie("invalid display list"))
    }

    fn node(
        &mut self,
        id: Id,
        transform: Transform,
        list: &mut CommandList,
        pass: Pass,
    ) -> Result<()> {
        let node = self
            .store
            .visual(id)
            .ok_or(Error::Movie("missing display node"))?;
        let Pass::Image(visible) = pass else {
            return self.body(id, transform, list, pass);
        };
        if !node.visible
            || node.masked.is_some()
            || (transform.color_transform.a_multiply == swf::Fixed8::ZERO
                && transform.color_transform.a_add == 0)
        {
            return Ok(());
        }
        let Some(bounds) = self.view.measure(self.store, id) else {
            return Ok(());
        };
        let rect = bounds.transformed(transform.matrix);
        let mut group;
        let output = if node.blend == BlendMode::Normal {
            &mut *list
        } else {
            group = CommandList::new();
            &mut group
        };
        if node.filters.is_empty() {
            if rect.expand(1., 1.).intersection(visible).is_none() {
                return Ok(());
            }
            node.filtered.take();
            self.body(id, transform, output, pass)?;
        } else {
            let filters = node
                .filters
                .iter()
                .map(Effect::from)
                .filter(|f| !f.impotent())
                .collect::<Vec<_>>();
            if filters.iter().any(|f| !self.raster.is_filter_supported(f)) {
                return Err(Error::Movie("unsupported display filter"));
            }
            let expanded = filter_area(rect, &filters);
            let Some(area) = expanded.intersection(visible.expand(128., 128.)) else {
                return Ok(());
            };
            let size = (area.width.ceil() as u32, area.height.ceil() as u32);
            if filters.is_empty() {
                node.filtered.take();
                self.body(id, transform, output, pass)?;
            } else if Viewport::new(size.0, size.1).is_none() {
                return Err(Error::Movie("invalid filter surface"));
            } else {
                let mut commands = CommandList::new();
                let inner = Transform {
                    matrix: geometry::translate(-area.x, -area.y) * transform.matrix,
                    ..Default::default()
                };
                self.body(
                    id,
                    inner,
                    &mut commands,
                    Pass::Image(Rect::size(area.width, area.height)),
                )?;
                let bitmap = self.raster.filtered(
                    &mut node.filtered.borrow_mut(),
                    size,
                    commands,
                    filters,
                )?;
                let position = Transform {
                    matrix: geometry::translate(area.x, area.y),
                    color_transform: transform.color_transform,
                    ..Default::default()
                };
                output.render_bitmap(bitmap, position, true, PixelSnapping::Always);
            }
        }
        if node.blend != BlendMode::Normal {
            let group = std::mem::take(output);
            if !group.is_empty() {
                list.blend(group, RenderBlendMode::Builtin(node.blend));
            }
        }
        Ok(())
    }

    fn body(
        &mut self,
        id: Id,
        transform: Transform,
        list: &mut CommandList,
        pass: Pass,
    ) -> Result<()> {
        let view = self.view;
        let node = self
            .store
            .visual(id)
            .ok_or(Error::Movie("missing display node"))?;
        let scroll = node.scroll.map(|r| transform.matrix * rectangle(r));
        let mask = if let (Some(mask), Pass::Image(_)) = (node.mask, pass) {
            let mut contents = CommandList::new();
            if let Some(inverse) = view.world(id).inverse() {
                let m = transform.matrix * inverse * view.world(mask);
                self.node(
                    mask,
                    Transform {
                        matrix: m,
                        ..Default::default()
                    },
                    &mut contents,
                    Pass::Stencil,
                )?;
            }
            enter_mask(list, &contents);
            Some(contents)
        } else {
            None
        };
        if let Some(m) = scroll {
            list.push_mask();
            list.draw_rect(Color::WHITE, m);
            list.activate_mask();
        }
        let fonts = &view.art.fonts;
        match &node.visual {
            Visual::Art { symbol, ratio } => {
                if let Some(Character::Static(label)) = view.art.characters.get(symbol) {
                    fonts.static_text(
                        label,
                        text::Paint {
                            raster: self.raster,
                            list,
                            transform: transform.clone(),
                        },
                    );
                } else {
                    list.render_shape(
                        view.art.shape(*symbol, *ratio, self.raster)?,
                        transform.clone(),
                    );
                }
            }
            Visual::Text(field) => {
                let caret = if view.focus() != Some(id) {
                    text::Caret::Unfocused
                } else if view.elapsed().as_millis() % 1000 < 500 {
                    text::Caret::Visible
                } else {
                    text::Caret::Hidden
                };
                field.draw(
                    fonts,
                    text::Paint {
                        raster: self.raster,
                        list,
                        transform: transform.clone(),
                    },
                    caret,
                );
            }
            Visual::Bitmap => {
                if let Some(image) = self.store.pixels(id)
                    && let Some(bitmap) = image.handle(&view.art, self.raster)?
                {
                    let smooth = self
                        .store
                        .field(id, "smoothing")
                        .is_some_and(|v| view.truth(v));
                    let snap = match self.store.field(id, "pixelSnapping") {
                        Some(V::Text(name)) => match self.store.text(name) {
                            "always" => PixelSnapping::Always,
                            "never" => PixelSnapping::Never,
                            _ => PixelSnapping::Auto,
                        },
                        _ => PixelSnapping::Auto,
                    };
                    list.render_bitmap(bitmap, transform.clone(), smooth, snap);
                }
            }
            _ => {}
        }
        if let Some(drawing) = &node.drawing {
            drawing.draw(self.raster, list, &transform);
        }
        let mut active = Vec::<(Depth, CommandList)>::new();
        for &child in &node.children {
            let child_node = self.display(child)?;
            let depth = child_node.placed.as_ref().map(|p| p.key.depth);
            let clip = child_node.placed.as_ref().and_then(|p| p.clip_depth);
            let child_transform = transformed(&transform, child_node);
            while active
                .last()
                .is_some_and(|(end, _)| depth.is_none_or(|d| d > *end))
            {
                leave_mask(list, active.pop().unwrap().1);
            }
            if let Some(last) = clip {
                if matches!(pass, Pass::Image(_)) {
                    let mut contents = CommandList::new();
                    self.node(child, child_transform, &mut contents, Pass::Stencil)?;
                    enter_mask(list, &contents);
                    active.push((last, contents));
                }
            } else {
                self.node(child, child_transform, list, pass)?;
            }
        }
        for (_, clip) in active.into_iter().rev() {
            leave_mask(list, clip);
        }
        if let Some(m) = scroll {
            list.deactivate_mask();
            list.draw_rect(Color::WHITE, m);
            list.pop_mask();
        }
        if let Some(mask) = mask {
            leave_mask(list, mask);
        }
        Ok(())
    }
}

impl View {
    pub fn paint(&self) -> Result<Frame> {
        self.layout()?;
        self.read_scale()?;
        let mut list = CommandList::new();
        let mut raster = self.renderer.borrow_mut();
        let (width, height) = self.viewport.get().dimensions();
        Painter {
            view: self,
            store: &self.store.borrow(),
            raster: &mut raster,
        }
        .node(
            self.stage,
            Transform::default(),
            &mut list,
            Pass::Image(Rect::size(width.into(), height.into())),
        )?;
        raster.submit_frame(Color::TRANSPARENT, list, Vec::new());
        Raster::take(&mut *raster)
    }

    pub(in crate::ui) fn draw_into(
        &self,
        id: Id,
        transform: Transform,
        list: &mut CommandList,
    ) -> Result<()> {
        let area = self
            .bounds(id)
            .unwrap_or_default()
            .transformed(transform.matrix);
        Painter {
            view: self,
            store: &self.store.borrow(),
            raster: &mut self.renderer.borrow_mut(),
        }
        .body(id, transform, list, Pass::Image(area))
    }
}
