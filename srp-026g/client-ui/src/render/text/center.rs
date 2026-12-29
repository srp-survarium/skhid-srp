//! Center the contents of the fields that call TextFieldEx. The pinned
//! player's EditText emits its rectangular mask immediately around the
//! selection and glyphs, then the caret outside it. Leave that mask and
//! the original display objects in place, including the input hit area.
#![forbid(unsafe_code)]

use crate::{Error, Result, Value};
use ruffle_core::{Color, swf::Twips};
use ruffle_render::{
    backend::BitmapCacheEntry,
    bitmap::{BitmapHandle, PixelSnapping},
    commands::{Command, CommandList},
    matrix::Matrix,
};

#[derive(Default)]
pub(in crate::render) struct Fields(Vec<Field>);

struct Field {
    left: Twips,
    top: Twips,
    width: Twips,
    height: Twips,
    shift: Twips,
}

#[derive(Default, Clone, Copy)]
struct Origin(Twips, Twips);

impl Field {
    fn parse(value: Value) -> Result<Option<Self>> {
        let Value::List(row) = value else {
            return Err(Error::Rejected);
        };
        let [
            Value::Number(x),
            Value::Number(y),
            Value::Number(w),
            Value::Number(h),
            Value::Number(sx),
            Value::Number(sy),
            Value::Number(lines),
        ] = row.as_slice()
        else {
            return Err(Error::Rejected);
        };
        // Dynamic fields can briefly have a degenerate transform while
        // changing timeline frames. Ignore just that field for this draw.
        if ![x, y, w, h, sx, sy, lines].iter().all(|n| n.is_finite())
            || *sx <= 0.
            || *sy <= 0.
            || *lines <= 0.
        {
            return Ok(None);
        }
        // EditText::GUTTER is two local pixels on each side.
        // Its mask insets x only. Text already starts below the top gutter.
        let shift = Twips::from_pixels((h - sy * (lines + 4.)) / 2.);
        if shift <= Twips::ZERO || *w <= 4. * sx {
            return Ok(None);
        }
        Ok(Some(Self {
            left: Twips::from_pixels(x + 2. * sx),
            top: Twips::from_pixels(*y),
            width: Twips::from_pixels(w - 4. * sx),
            height: Twips::from_pixels(*h),
            shift,
        }))
    }

    fn matches(&self, m: Matrix, origin: Origin) -> bool {
        // Transforming opposite rectangle corners can round one twip
        // differently from scaling the extents of the mask.
        let near = |a: Twips, b: Twips| a.get().abs_diff(b.get()) <= 1;
        near(self.left, m.tx + origin.0)
            && near(self.top, m.ty + origin.1)
            && near(self.width, Twips::from_pixels(f64::from(m.a)))
            && near(self.height, Twips::from_pixels(f64::from(m.d)))
    }
}

impl Fields {
    pub(in crate::render) fn parse(value: Value) -> Result<Self> {
        let Value::List(rows) = value else {
            return Err(Error::Rejected);
        };
        let mut fields = Vec::new();
        for row in rows {
            if let Some(field) = Field::parse(row)? {
                fields.push(field);
            }
        }
        Ok(Self(fields))
    }

    pub(in crate::render) fn apply(&self, list: &mut CommandList, caches: &mut [BitmapCacheEntry]) {
        if self.0.is_empty() {
            return;
        }
        #[cfg(windows)]
        crate::trace::ALIGNMENT.record();
        // Ruffle bakes all but the translation into a cached object.
        // Resolve its origin from the parent before any pixel snapping.
        let mut placements = Vec::new();
        self.visit(list, Origin::default(), &mut placements);
        for entry in caches.iter_mut().rev() {
            if let Some((_, origin)) = placements
                .iter()
                .find(|(handle, _)| handle == &entry.handle)
            {
                self.visit(&mut entry.commands, *origin, &mut placements);
            }
        }
    }

    fn visit(
        &self,
        list: &mut CommandList,
        origin: Origin,
        placements: &mut Vec<(BitmapHandle, Origin)>,
    ) {
        use Command::*;
        let commands = &mut list.commands;
        for i in 0..commands.len() {
            match &mut commands[i] {
                PushMask => self.text(&mut commands[i..], origin),
                RenderBitmap {
                    bitmap,
                    transform,
                    pixel_snapping: PixelSnapping::Always,
                    ..
                } => {
                    let m = transform.matrix;
                    placements.push((bitmap.clone(), Origin(origin.0 + m.tx, origin.1 + m.ty)));
                }
                Blend(group, _) => self.visit(group, origin, placements),
                RenderAlphaMask {
                    maskee_commands,
                    mask_commands,
                } => {
                    self.visit(maskee_commands, origin, placements);
                    self.visit(mask_commands, origin, placements);
                }
                _ => (),
            }
        }
    }

    fn text(&self, commands: &mut [Command], origin: Origin) {
        use Command::*;
        let [
            PushMask,
            DrawRect { color, matrix },
            ActivateMask,
            body @ ..,
        ] = commands
        else {
            return;
        };
        let clip = *matrix;
        if *color != Color::WHITE || clip.b != 0. || clip.c != 0. {
            return;
        }
        let mut candidates = self.0.iter().filter(|field| field.matches(clip, origin));
        let Some(field) = candidates.next() else {
            return;
        };
        if candidates.any(|other| other.shift != field.shift) {
            return;
        }

        let n = body
            .iter()
            .take_while(|command| match command {
                RenderShape { shape, .. } => (shape.0.as_ref() as &dyn std::any::Any)
                    .downcast_ref::<super::Shape>()
                    .is_some_and(|s| s.glyph),
                DrawRect { .. } | DrawLine { .. } => true,
                _ => false,
            })
            .count();
        let (content, end) = body.split_at_mut(n);
        let [
            DeactivateMask,
            DrawRect { color, matrix },
            PopMask,
            rest @ ..,
        ] = end
        else {
            return;
        };
        if *color != Color::WHITE || *matrix != clip {
            return;
        }
        for item in content {
            match item {
                RenderShape { transform, .. } => transform.matrix.ty += field.shift,
                DrawRect { matrix, .. } | DrawLine { matrix, .. } => matrix.ty += field.shift,
                _ => unreachable!(),
            }
        }
        // EditText renders its one-pixel vertical caret just after PopMask.
        if let Some(DrawLine { matrix, .. }) = rest.first_mut()
            && matrix.a.abs() < 0.001
            && matrix.b > 0.
            && matrix.tx >= clip.tx
            && matrix.tx <= clip.tx + field.width
            && matrix.ty >= clip.ty
            && matrix.ty < clip.ty + field.height
        {
            matrix.ty += field.shift;
        }
        #[cfg(windows)]
        crate::trace::CENTERED.record();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{Texture, shape::Shape, surface};
    use ruffle_render::{backend::ShapeHandle, commands::CommandHandler, transform::Transform};
    use std::sync::Arc;

    fn field(x: f64, y: f64, text: f64) -> Value {
        Value::List(
            [x, y, 56., 48., 1.5, 2., text]
                .into_iter()
                .map(Value::Number)
                .collect(),
        )
    }

    fn edit(glyph: bool) -> CommandList {
        let mut list = CommandList::new();
        let mut clip = Matrix::scale(50., 48.);
        clip.tx = Twips::new(60);
        list.push_mask();
        list.draw_rect(Color::WHITE, clip);
        list.activate_mask();
        let mut selection = Matrix::scale(1., 24.);
        selection.tx = Twips::new(100);
        selection.ty = Twips::new(80);
        list.draw_rect(Color::BLACK, selection);
        list.render_shape(
            ShapeHandle(Arc::new(Shape {
                parts: Vec::new(),
                grid: None,
                glyph,
            })),
            Transform::default(),
        );
        list.draw_line(Color::WHITE, selection);
        list.deactivate_mask();
        list.draw_rect(Color::WHITE, clip);
        list.pop_mask();
        let mut caret = selection;
        caret.a = 0.;
        caret.b = 24.;
        list.draw_line(Color::WHITE, caret);
        list.draw_line(Color::WHITE, caret);
        list
    }

    fn verify(list: &CommandList, shift: i32) {
        let y: Vec<_> = list
            .commands
            .iter()
            .filter_map(|command| match command {
                Command::DrawRect { matrix, .. } | Command::DrawLine { matrix, .. } => {
                    Some(matrix.ty.get())
                }
                Command::RenderShape { transform, .. } => Some(transform.matrix.ty.get()),
                _ => None,
            })
            .collect();
        // Masks and subsequent drawing stay fixed. Only the selection,
        // glyph, underline and immediate caret follow the text.
        assert_eq!(y, [0, 80 + shift, shift, 80 + shift, 0, 80 + shift, 80]);
    }

    #[test]
    fn only_a_matching_text_field_moves() {
        let draw = |fields: Vec<Value>, glyph, shift| {
            let mut list = edit(glyph);
            Fields::parse(Value::List(fields))
                .unwrap()
                .apply(&mut list, &mut []);
            verify(&list, shift);
        };
        // (48 - 2 * (12 + 4)) / 2 = 8 pixels.
        draw(
            vec![field(0., 0., 12.), field(f64::NAN, 0., 10.)],
            true,
            160,
        );
        draw(vec![field(0., 0., 12.)], false, 0);
        draw(vec![field(0., 1., 12.)], true, 0);
        draw(vec![field(0., 0., 26.)], true, 0);
        draw(vec![field(0., 0., 10.), field(0., 0., 12.)], true, 0);
        assert!(Fields::parse(Value::List(vec![Value::List(vec![])])).is_err());
    }

    #[test]
    fn nested_filter_caches_restore_the_origin_before_pixel_snapping() {
        let cache = |commands| BitmapCacheEntry {
            handle: Texture::register(surface(96, 80).unwrap()),
            commands,
            clear: Color::BLACK,
            filters: Vec::new(),
        };
        let place = |child: &BitmapCacheEntry, x, y| {
            let mut list = CommandList::new();
            let mut at = Transform::default();
            at.matrix.tx = Twips::new(x);
            at.matrix.ty = Twips::new(y);
            list.render_bitmap(child.handle.clone(), at, true, PixelSnapping::Always);
            list
        };
        let inner = cache(edit(true));
        let outer = cache(place(&inner, 83, 91));
        let mut scene = place(&outer, 130, 180);
        let mut caches = [inner, outer];
        Fields::parse(Value::List(vec![field(10.65, 13.55, 12.)]))
            .unwrap()
            .apply(&mut scene, &mut caches);
        verify(&caches[0].commands, 160);
    }
}
