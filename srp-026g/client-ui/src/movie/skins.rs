//! A direct Bitmap on the timeline is decoded into a new BitmapData for
//! each instance. At draw time it no longer has a character id. Express
//! anonymous, untransformed image layers of scale9 sprites as rectangular
//! bitmap fills. Each gets its own id, even when two skins share the art.
//! Keep the bitmap definition, its linkage and any named children intact.
#![forbid(unsafe_code)]

use super::{Tag, tags};
use crate::{Error, Result};
use ruffle_core::swf::{
    self, FillStyle, Fixed16, Header, Matrix, PointDelta, Rectangle, Shape, ShapeFlag, ShapeRecord,
    ShapeStyles, StyleChangeData, TagCode, Twips, read::Reader,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Skins {
    occupied: BTreeSet<u16>,
    grids: BTreeSet<u16>,
    sizes: BTreeMap<u16, (u16, u16)>,
}

impl Skins {
    pub fn index(&mut self, tag: &Tag<'_>, version: u8) -> Result<()> {
        // Character definitions begin with their id. Reserve even the
        // first word of unrelated tags. Imports have their own id list.
        let mut reader = Reader::new(tag.body, version);
        if tag.body.len() >= 2 {
            self.occupied
                .insert(Reader::new(tag.body, version).read_character_id()?);
        }
        match tag.kind {
            Some(TagCode::ImportAssets | TagCode::ImportAssets2) => {
                let (_, entries) = if tag.kind == Some(TagCode::ImportAssets) {
                    reader.read_import_assets()?
                } else {
                    reader.read_import_assets_2()?
                };
                self.occupied.extend(entries.into_iter().map(|e| e.id));
            }
            Some(TagCode::DefineScalingGrid) => {
                self.grids.insert(reader.read_character_id()?);
            }
            Some(TagCode::DefineBitsLossless | TagCode::DefineBitsLossless2) => {
                let kind = if tag.kind == Some(TagCode::DefineBitsLossless) {
                    1
                } else {
                    2
                };
                let image = reader.read_define_bits_lossless(kind)?;
                // A straight SWF edge has at most 17 signed bits in twips.
                let fits = |n: u16| n > 0 && i32::from(n) * Twips::TWIPS_PER_PIXEL <= 65535;
                if fits(image.width) && fits(image.height) {
                    self.sizes.insert(image.id, (image.width, image.height));
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub fn place(
        &mut self,
        sprite: u16,
        tag: &Tag<'_>,
        version: u8,
        definitions: &mut Vec<u8>,
    ) -> Result<Option<Vec<u8>>> {
        // A new child with just HasCharacter, HasMatrix and HasImage.
        // Leave named instances, replacements and scripted events alone.
        if tag.kind != Some(TagCode::PlaceObject3)
            || !self.grids.contains(&sprite)
            || !tag.body.starts_with(&[0x06, 0x10])
        {
            return Ok(None);
        }
        let mut place = tag.body.to_vec();
        place[1] = 0; // GFx omits the class string for a direct image.
        let child = Reader::new(&place, version).read_place_object_2_or_3(3)?;
        let swf::PlaceObjectAction::Place(image) = child.action else {
            return Ok(None);
        };
        let Some(&(w, h)) = self.sizes.get(&image) else {
            return Ok(None);
        };
        if child.matrix != Some(Matrix::IDENTITY) {
            return Ok(None);
        }
        let Some(id) = (1..u16::MAX).rev().find(|id| self.occupied.insert(*id)) else {
            return Ok(None);
        };
        let rect = rectangle(id, image, w, h);
        let mut encoded = Vec::new();
        swf::write_swf(
            &Header::default_with_swf_version(version),
            &[swf::Tag::DefineShape(Box::new(rect))],
            &mut encoded,
        )?;
        let mut reader = Reader::new(&encoded[8..], version);
        reader.read_rectangle()?;
        // Skip frame rate and frame count, copy just the definition.
        tags(&reader.get_ref()[4..], version, |item| {
            match item.kind {
                Some(TagCode::DefineShape3) => definitions.extend_from_slice(item.raw),
                Some(TagCode::End) => {}
                _ => return Err(Error::Movie("unexpected bitmap skin tag")),
            }
            Ok(())
        })?;
        place[4..6].copy_from_slice(&id.to_le_bytes());
        Ok(Some(place))
    }
}

fn rectangle(id: u16, image: u16, w: u16, h: u16) -> Shape {
    let x = Twips::from_pixels_i32(i32::from(w));
    let y = Twips::from_pixels_i32(i32::from(h));
    let z = Twips::ZERO;
    let bounds = Rectangle {
        x_min: z,
        x_max: x,
        y_min: z,
        y_max: y,
    };
    let unit = Fixed16::from(Twips::TWIPS_PER_PIXEL as i16);
    let edge = |dx, dy| ShapeRecord::StraightEdge {
        delta: PointDelta::new(dx, dy),
    };
    Shape {
        version: 3,
        id,
        shape_bounds: bounds,
        edge_bounds: bounds,
        flags: ShapeFlag::HAS_NON_SCALING_STROKES,
        styles: ShapeStyles {
            fill_styles: vec![FillStyle::Bitmap {
                id: image,
                matrix: Matrix::scale(unit, unit),
                is_smoothed: true,
                is_repeating: false,
            }],
            line_styles: vec![],
        },
        shape: vec![
            ShapeRecord::StyleChange(Box::new(StyleChangeData {
                move_to: None,
                fill_style_0: None,
                fill_style_1: Some(1),
                line_style: None,
                new_styles: None,
            })),
            edge(x, z),
            edge(z, y),
            edge(-x, z),
            edge(z, -y),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movie::emit;

    fn tag(kind: TagCode, body: &[u8]) -> Tag<'_> {
        Tag {
            kind: Some(kind),
            body,
            raw: &[],
        }
    }

    #[test]
    fn anonymous_bitmap_gets_a_private_rectangle_for_each_parent_only() {
        let mut skins = Skins::default();
        for grid in [3u16, 4] {
            skins
                .index(&tag(TagCode::DefineScalingGrid, &grid.to_le_bytes()), 11)
                .unwrap();
        }
        skins
            .index(
                &tag(
                    TagCode::DefineBitsLossless2,
                    b"\x07\x00\x05\x3c\x00\x20\x00",
                ),
                11,
            )
            .unwrap();
        skins
            .index(&tag(TagCode::DefineShape, b"\xfe\xff"), 11)
            .unwrap();
        let image = tag(TagCode::PlaceObject3, b"\x06\x10\x02\x00\x07\x00\x02\x00");
        let named = tag(
            TagCode::PlaceObject3,
            b"\x26\x10\x02\x00\x07\x00\x02\x00child\0",
        );
        let shifted = tag(TagCode::PlaceObject3, b"\x06\x10\x02\x00\x07\x00\x04\x80");
        let mut definitions = vec![];
        assert!(
            skins
                .place(1, &image, 11, &mut definitions)
                .unwrap()
                .is_none()
        );
        for child in [&named, &shifted] {
            assert!(
                skins
                    .place(3, child, 11, &mut definitions)
                    .unwrap()
                    .is_none()
            );
        }
        assert!(definitions.is_empty());
        let mut ids = BTreeSet::new();
        for parent in [3, 4] {
            let placed = skins
                .place(parent, &image, 11, &mut definitions)
                .unwrap()
                .unwrap();
            let id = Reader::new(&placed, 11)
                .read_place_object_2_or_3(3)
                .unwrap();
            let swf::PlaceObjectAction::Place(id) = id.action else {
                panic!("missing shape")
            };
            assert!(ids.insert(id));
            assert_ne!(id, 65534);
        }
        emit(&mut definitions, TagCode::End, &[]);
        tags(&definitions, 11, |tag| {
            if tag.kind != Some(TagCode::End) {
                assert_eq!(tag.kind, Some(TagCode::DefineShape3));
                let shape = Reader::new(tag.body, 11).read_define_shape(3)?;
                assert!(ids.remove(&shape.id));
                assert_eq!(shape, rectangle(shape.id, 7, 60, 32));
            }
            Ok(())
        })
        .unwrap();
        assert!(ids.is_empty());
    }
}
