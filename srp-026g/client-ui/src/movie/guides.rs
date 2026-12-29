//! Scale9Grid belongs to a sprite. At registration the renderer sees
//! individual shapes. Associate a guide only with shapes used directly
//! by one skin, without a transform relative to the skin. A shared
//! shape with incompatible placements keeps its ordinary geometry.
#![forbid(unsafe_code)]

use super::{Tag, tags};
use crate::Result;
use ruffle_core::swf::{Matrix, PlaceObjectAction, TagCode, read::Reader};
use std::collections::BTreeMap;

pub(crate) type Guides = BTreeMap<u16, tiny_skia::Rect>;

#[derive(Default)]
struct Index {
    grids: Guides,
    parents: BTreeMap<u16, Option<u16>>,
}

impl Index {
    fn visit(&mut self, tag: Tag<'_>, version: u8, parent: Option<u16>) -> Result<()> {
        let mut reader = Reader::new(tag.body, version);
        let placement = match tag.kind {
            Some(TagCode::DefineScalingGrid) => {
                let key = reader.read_character_id()?;
                let r = reader.read_rectangle()?;
                if let Some(grid) = tiny_skia::Rect::from_ltrb(
                    r.x_min.to_pixels() as f32,
                    r.y_min.to_pixels() as f32,
                    r.x_max.to_pixels() as f32,
                    r.y_max.to_pixels() as f32,
                ) {
                    self.grids.insert(key, grid);
                }
                return Ok(());
            }
            Some(TagCode::DefineSprite) if parent.is_none() => {
                let id = reader.read_character_id()?;
                let Some(children) = tag.body.get(4..) else {
                    return Ok(());
                };
                return tags(children, version, |child| {
                    self.visit(child, version, Some(id))
                });
            }
            Some(TagCode::PlaceObject) => reader.read_place_object()?,
            Some(TagCode::PlaceObject2) => reader.read_place_object_2_or_3(2)?,
            Some(TagCode::PlaceObject3) => reader.read_place_object_2_or_3(3)?,
            Some(TagCode::PlaceObject4) => reader.read_place_object_2_or_3(4)?,
            _ => return Ok(()),
        };
        let id = match placement.action {
            PlaceObjectAction::Modify => return Ok(()),
            PlaceObjectAction::Place(id) | PlaceObjectAction::Replace(id) => id,
        };
        let owner = parent.filter(|_| placement.matrix.is_none_or(|m| m == Matrix::IDENTITY));
        self.parents
            .entry(id)
            .and_modify(|previous| {
                if *previous != owner {
                    *previous = None
                }
            })
            .or_insert(owner);
        Ok(())
    }
}

pub(super) fn read(stream: &[u8], version: u8) -> Result<Guides> {
    let mut index = Index::default();
    tags(stream, version, |tag| index.visit(tag, version, None))?;
    Ok(index
        .parents
        .into_iter()
        .filter_map(|(id, parent)| Some((id, *index.grids.get(&parent?)?)))
        .collect())
}
