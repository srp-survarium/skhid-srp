//! The minimap's moving anchor is a transparent SWF shape. It still
//! affects layout and hit testing. It can also be used as a stencil,
//! which uses the shape's geometry regardless of the fill alpha.
#![forbid(unsafe_code)]

use super::shape::{Fill, Shape};
use ruffle_render::commands::{Command, CommandList};
use std::any::Any;

#[derive(Default)]
pub(super) struct Stencils(usize);

impl Stencils {
    /// Structural commands and the geometry used to create or remove a
    /// clip do not paint colour. Masked children between them do.
    pub fn paints(&mut self, command: &Command) -> bool {
        match command {
            Command::PushMask | Command::DeactivateMask => self.0 += 1,
            Command::ActivateMask | Command::PopMask => self.0 = self.0.saturating_sub(1),
            _ => return self.0 == 0,
        }
        false
    }
}

fn transparent(command: &Command) -> bool {
    match command {
        Command::DrawRect { color, .. } => color.a == 0,
        Command::RenderShape { shape, transform } => {
            let Some(shape) = (shape.0.as_ref() as &dyn Any).downcast_ref::<Shape>() else {
                return false;
            };
            shape.parts.iter().all(|part| {
                matches!(&part.fill, Fill::Solid(color) if (&transform.color_transform * *color).a == 0)
            })
        }
        _ => false,
    }
}

/// Only ordinary source-over draws on this surface. A transparent
/// source can affect a destination in an isolated blend group.
pub(super) fn retain(list: &mut CommandList) {
    let mut stencils = Stencils::default();
    list.commands
        .retain(|cmd| !stencils.paints(cmd) || !transparent(cmd));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{
        Canvas,
        grid::Units,
        retained::{Retained, Storage},
        shape::{Geometry, Part},
        surface,
    };
    use ruffle_core::{Color, swf::Twips};
    use ruffle_render::{
        backend::ShapeHandle, commands::CommandHandler, matrix::Matrix, transform::Transform,
    };
    use std::sync::Arc;
    use tiny_skia as sk;

    fn anchor(alpha: u8) -> ShapeHandle {
        let bounds = sk::Rect::from_xywh(0., 0., 48., 48.).unwrap();
        ShapeHandle(Arc::new(Shape {
            parts: vec![Part {
                path: sk::PathBuilder::from_rect(bounds),
                geometry: Geometry::Area(sk::FillRule::Winding),
                fill: Fill::Solid(Color::from_rgb(0xff0000, alpha)),
            }],
            grid: None,
            glyph: false,
        }))
    }

    #[test]
    fn only_a_transparent_draw_can_move_without_changing_the_image() {
        let shape = anchor(128);
        let mut previous = None;
        let mut draw = |x: i32, add: i16| {
            let mut list = CommandList::new();
            list.draw_rect(Color::from_rgb(0x508090, 255), Matrix::scale(64., 64.));
            let mut t = Transform::default();
            t.matrix.tx = Twips::new(x * 20);
            t.color_transform.a_add = add;
            list.render_shape(shape.clone(), t);
            let mut reference = surface(64, 64).unwrap();
            Canvas::draw(&mut reference, list.clone()).unwrap();
            let result = Retained::draw(
                &mut previous,
                (64, 64),
                Color::from_rgba(0),
                list,
                Units::PIXELS,
                Storage::Game,
            )
            .unwrap();
            assert!(reference.data() == result.rgba());
            result
        };
        let first = draw(0, -128);
        let moved = draw(16, -128);
        assert!(first.identity().ptr_eq(&moved.identity()));
        let visible = draw(16, 0);
        assert!(visible.rgba() != first.rgba());
        assert!(draw(0, 0).rgba() != visible.rgba());
        assert!(draw(0, -128).rgba() == first.rgba());
    }

    #[test]
    fn invisible_stencils_still_bound_the_visible_children() {
        let shape = anchor(0);
        let mut list = CommandList::new();
        list.push_mask();
        list.render_shape(shape.clone(), Transform::default());
        list.activate_mask();
        list.push_mask();
        list.draw_rect(Color::from_rgba(0), Matrix::scale(32., 64.));
        list.activate_mask();
        list.render_shape(shape.clone(), Transform::default());
        list.draw_rect(Color::WHITE, Matrix::scale(64., 64.));
        list.deactivate_mask();
        list.draw_rect(Color::from_rgba(0), Matrix::scale(32., 64.));
        list.pop_mask();
        list.deactivate_mask();
        list.render_shape(shape, Transform::default());
        list.pop_mask();
        let mut untrimmed = surface(64, 64).unwrap();
        Canvas::draw(&mut untrimmed, list.clone()).unwrap();
        let count = list.commands.len();
        retain(&mut list);
        assert_eq!(list.commands.len() + 1, count);
        let mut output = surface(64, 64).unwrap();
        Canvas::draw(&mut output, list).unwrap();
        assert!(untrimmed.data() == output.data());
        assert_eq!(
            output.pixels().iter().filter(|p| p.alpha() > 0).count(),
            32 * 48
        );
    }
}
