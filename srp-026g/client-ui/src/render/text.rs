//! Text placement is part of the movie's display list. Apply it before
//! the retained renderer compares commands or computes changed bounds.
#![forbid(unsafe_code)]

pub(super) mod center;

use super::{Output, Texture, shape::Shape};
use crate::Movie;
use ruffle_render::{
    bitmap::PixelSnapping,
    commands::{Command, CommandList},
};
use std::any::Any;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Content {
    Art,
    Text,
    Mixed,
}

impl Content {
    fn merge(self, next: Self) -> Self {
        if self == next { self } else { Self::Mixed }
    }
}

pub(super) fn prepare(output: &Output, list: &mut CommandList) -> Content {
    let Output::Stage(movie @ (Movie::MainMenu | Movie::ReplayPlayer | Movie::LobbyMenu)) = output
    else {
        return Content::Art;
    };
    let mut content: Option<Content> = None;
    // TextField draws a rectangle twice to define and clear its clip.
    // Only the operations between activation and deactivation paint.
    let mut stencils = super::visibility::Stencils::default();
    for command in &mut list.commands {
        let paints = stencils.paints(command);
        let item = match command {
            Command::RenderShape { shape, transform }
                if (shape.0.as_ref() as &dyn Any)
                    .downcast_ref::<Shape>()
                    .is_some_and(|s| s.glyph) =>
            {
                // The roster and its numbered buttons use pixel-aligned
                // glyph origins. Preserve advances and the glyph outline.
                let m = &mut transform.matrix;
                if *movie == Movie::ReplayPlayer && m.b == 0. && m.c == 0. && m.a > 0. && m.d > 0. {
                    PixelSnapping::Always.apply(m);
                }
                Content::Text
            }
            Command::RenderBitmap {
                bitmap,
                pixel_snapping,
                smoothing: true,
                ..
            } if *movie != Movie::ReplayPlayer && *pixel_snapping == PixelSnapping::Always => {
                let content = Texture::from(bitmap).map_or(Content::Art, Texture::content);
                // Keep filtered labels and their shadows together at the
                // original translation. A composite can also contain
                // panel artwork that is already aligned as one image.
                if content == Content::Text
                    || (content == Content::Mixed && *movie == Movie::MainMenu)
                {
                    *pixel_snapping = PixelSnapping::Never;
                }
                Content::Art
            }
            Command::Blend(group, _) => prepare(output, group),
            _ => Content::Art,
        };
        if paints {
            content = Some(content.map_or(item, |seen| seen.merge(item)));
        }
    }
    content.unwrap_or(Content::Art)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::surface;
    use ruffle_core::swf::Twips;
    use ruffle_render::{backend::ShapeHandle, commands::CommandHandler, transform::Transform};
    use std::sync::Arc;

    #[test]
    fn a_text_clip_is_not_a_visible_panel() {
        use ruffle_core::Color;
        use ruffle_render::matrix::Matrix;
        let output = Output::Stage(Movie::LobbyMenu);
        let mut list = CommandList::new();
        let clip = || Command::DrawRect {
            color: Color::WHITE,
            matrix: Matrix::scale(24., 12.),
        };
        list.push_mask();
        list.commands.push(clip());
        list.activate_mask();
        list.render_shape(
            ShapeHandle(Arc::new(Shape {
                parts: Vec::new(),
                grid: None,
                glyph: true,
            })),
            Transform::default(),
        );
        list.deactivate_mask();
        list.commands.push(clip());
        list.pop_mask();
        assert_eq!(prepare(&output, &mut list), Content::Text);
        list.commands.insert(0, clip());
        assert_eq!(prepare(&output, &mut list), Content::Mixed);
    }

    #[test]
    fn only_upright_roster_glyphs_snap() {
        let placed = |movie, glyph, skew| {
            let shape = ShapeHandle(Arc::new(Shape {
                parts: vec![],
                grid: None,
                glyph,
            }));
            let mut list = CommandList::new();
            let mut at = Transform::default();
            at.matrix.tx = Twips::new(49);
            at.matrix.ty = Twips::new(-34);
            at.matrix.c = skew;
            list.render_shape(shape, at);
            prepare(&Output::Stage(movie), &mut list);
            let Command::RenderShape { transform, .. } = &list.commands[0] else {
                unreachable!()
            };
            (transform.matrix.tx.get(), transform.matrix.ty.get())
        };
        assert_eq!(placed(Movie::ReplayPlayer, true, 0.), (40, -40));
        assert_eq!(placed(Movie::ReplayPlayer, true, 0.2), (49, -34));
        assert_eq!(placed(Movie::ReplayPlayer, false, 0.), (49, -34));
        assert_eq!(placed(Movie::Hud, true, 0.), (49, -34));
    }

    #[test]
    fn reusing_a_text_texture_for_art_restores_its_original_snapping() {
        use PixelSnapping::{Always, Never};
        let pixels = || surface(8, 8).unwrap();
        let handle = Texture::register(pixels());
        let sample = |movie| {
            let mut list = CommandList::new();
            list.render_bitmap(handle.clone(), Transform::default(), true, Always);
            prepare(&Output::Stage(movie), &mut list);
            let Command::RenderBitmap { pixel_snapping, .. } = &list.commands[0] else {
                unreachable!()
            };
            *pixel_snapping
        };
        let texture = Texture::from(&handle).unwrap();
        assert_eq!(sample(Movie::MainMenu), Always);
        let before = texture.publish_as(pixels(), Content::Text);
        assert_eq!(sample(Movie::MainMenu), Never);
        assert_eq!(sample(Movie::LobbyMenu), Never);
        for kind in [Movie::Hud, Movie::LoginMenu, Movie::ReplayPlayer] {
            assert_eq!(sample(kind), Always);
        }
        texture.publish_as(pixels(), Content::Mixed);
        assert_eq!(sample(Movie::MainMenu), Never);
        assert_eq!(sample(Movie::LobbyMenu), Always);
        let after = texture.publish(pixels());
        assert!(Arc::ptr_eq(&before, &after));
        assert_eq!(sample(Movie::MainMenu), Always);
    }
}
