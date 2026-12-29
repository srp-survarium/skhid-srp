//! A movie's pictures without its scripts: shapes, bitmaps and the
//! display list of each sprite at each of its frames, read once from
//! the game's mounted bytes. A native screen says which symbol to draw,
//! at which frame and where. Nothing here runs ActionScript.
//!
//! The pictures go through the same renderer as the movies the bridge
//! still plays, so a symbol drawn here and by the player are the same
//! pixels. A character of a kind not read yet stops the draw: a screen
//! is native only when all it shows is.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use ruffle_core::swf::{
    self, CharacterId, ColorTransform, Depth, PlaceObject, PlaceObjectAction, TagCode, read::Reader,
};
use ruffle_render::{
    backend::{RenderBackend, ShapeHandle},
    bitmap::{BitmapHandle, BitmapSize, BitmapSource},
    commands::{CommandHandler, CommandList},
    matrix::Matrix,
    transform::Transform,
    utils,
};

use crate::{Error, Movie, Result};

/// One instance on a sprite's display list at a frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Placed {
    pub character: CharacterId,
    pub matrix: Matrix,
    pub color: ColorTransform,
    pub name: Option<String>,
    pub visible: bool,
}

/// A timeline's display list at each frame, back to front.
#[derive(Default)]
pub(crate) struct Sprite {
    frames: Vec<Vec<Placed>>,
}

impl Sprite {
    pub fn frames(&self) -> usize {
        self.frames.len()
    }

    /// The instance the movie's author named, at a frame from zero.
    pub fn named(&self, frame: usize, name: &str) -> Option<&Placed> {
        self.frames
            .get(frame)?
            .iter()
            .find(|placed| placed.name.as_deref() == Some(name))
    }
}

enum Character {
    Shape(ShapeHandle),
    Sprite(Sprite),
    /// In the movie, and not drawn by the native interface yet.
    Unread,
}

#[derive(Default)]
struct Bitmaps(BTreeMap<CharacterId, (BitmapHandle, BitmapSize)>);

impl BitmapSource for Bitmaps {
    fn bitmap_size(&self, id: u16) -> Option<BitmapSize> {
        self.0.get(&id).map(|(_, size)| *size)
    }
    fn bitmap_handle(&self, id: u16, _: &mut dyn RenderBackend) -> Option<BitmapHandle> {
        self.0.get(&id).map(|(handle, _)| handle.clone())
    }
}

pub(crate) struct Art {
    characters: BTreeMap<CharacterId, Character>,
    root: Sprite,
}

/// A depth's instance while a timeline is read. Masks and filters are
/// noted so a sprite that needs them is not drawn without them.
struct Slot {
    placed: Placed,
    plain: bool,
}

fn timeline(stream: &[u8], version: u8) -> Result<(Sprite, bool)> {
    let mut list: BTreeMap<Depth, Slot> = BTreeMap::new();
    let mut frames = Vec::new();
    let mut plain = true;
    crate::movie::tags(stream, version, |tag| {
        let mut reader = Reader::new(tag.body, version);
        let place = match tag.kind {
            Some(TagCode::ShowFrame) => {
                plain &= list.values().all(|slot| slot.plain);
                frames.push(list.values().map(|slot| slot.placed.clone()).collect());
                return Ok(());
            }
            Some(TagCode::RemoveObject) => {
                list.remove(&reader.read_remove_object_1()?.depth);
                return Ok(());
            }
            Some(TagCode::RemoveObject2) => {
                list.remove(&reader.read_remove_object_2()?.depth);
                return Ok(());
            }
            Some(TagCode::PlaceObject) => reader.read_place_object()?,
            Some(TagCode::PlaceObject2) => reader.read_place_object_2_or_3(2)?,
            Some(TagCode::PlaceObject3) => reader.read_place_object_2_or_3(3)?,
            Some(TagCode::PlaceObject4) => reader.read_place_object_2_or_3(4)?,
            _ => return Ok(()),
        };
        apply(&mut list, place)
    })?;
    Ok((Sprite { frames }, plain))
}

fn apply(list: &mut BTreeMap<Depth, Slot>, place: PlaceObject<'_>) -> Result<()> {
    let previous = list.get(&place.depth);
    let character = match place.action {
        PlaceObjectAction::Place(id) | PlaceObjectAction::Replace(id) => id,
        PlaceObjectAction::Modify => {
            previous
                .ok_or(Error::Movie("a move of an empty depth"))?
                .placed
                .character
        }
    };
    // A new instance starts from the tag alone. A move or a replacement
    // keeps what the tag leaves out.
    let kept = match place.action {
        PlaceObjectAction::Place(_) => None,
        _ => previous,
    };
    let placed = Placed {
        character,
        matrix: place
            .matrix
            .map(Into::into)
            .or(kept.map(|slot| slot.placed.matrix))
            .unwrap_or_default(),
        color: place
            .color_transform
            .or(kept.map(|slot| slot.placed.color))
            .unwrap_or_default(),
        name: place
            .name
            .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
            .or(kept.and_then(|slot| slot.placed.name.clone())),
        visible: place
            .is_visible
            .or(kept.map(|slot| slot.placed.visible))
            .unwrap_or(true),
    };
    let plain = place.clip_depth.is_none()
        && place.filters.as_ref().is_none_or(Vec::is_empty)
        && place
            .blend_mode
            .is_none_or(|mode| mode == swf::BlendMode::Normal)
        && place.ratio.is_none()
        && kept.is_none_or(|slot| slot.plain);
    list.insert(place.depth, Slot { placed, plain });
    Ok(())
}

impl Art {
    /// Read the movie's pictures and give the renderer its shapes.
    pub fn load(kind: Movie, bytes: &[u8], renderer: &mut dyn RenderBackend) -> Result<Self> {
        let (version, stream) = crate::movie::pictures(kind, bytes)?;
        let mut bitmaps = Bitmaps::default();
        let mut characters = BTreeMap::new();
        crate::movie::tags(&stream, version, |tag| {
            let Some(code) = tag.kind else {
                return Ok(());
            };
            let mut reader = Reader::new(tag.body, version);
            let bitmap = match code {
                TagCode::DefineBitsLossless | TagCode::DefineBitsLossless2 => {
                    let bits = reader.read_define_bits_lossless(match code {
                        TagCode::DefineBitsLossless => 1,
                        _ => 2,
                    })?;
                    Some((bits.id, utils::decode_define_bits_lossless(&bits)?))
                }
                TagCode::DefineBitsJpeg2 => {
                    let (id, data) = reader.read_define_bits_jpeg_2()?;
                    Some((id, utils::decode_define_bits_jpeg(data, None)?))
                }
                TagCode::DefineBitsJpeg3 | TagCode::DefineBitsJpeg4 => {
                    let bits = reader.read_define_bits_jpeg_3(match code {
                        TagCode::DefineBitsJpeg3 => 3,
                        _ => 4,
                    })?;
                    Some((
                        bits.id,
                        utils::decode_define_bits_jpeg(bits.data, Some(bits.alpha_data))?,
                    ))
                }
                _ => None,
            };
            if let Some((id, bitmap)) = bitmap {
                let size = BitmapSize {
                    width: bitmap.width(),
                    height: bitmap.height(),
                };
                bitmaps
                    .0
                    .insert(id, (renderer.register_bitmap(bitmap)?, size));
                return Ok(());
            }
            let (id, character) = match code {
                TagCode::DefineShape
                | TagCode::DefineShape2
                | TagCode::DefineShape3
                | TagCode::DefineShape4 => {
                    let shape = reader.read_define_shape(match code {
                        TagCode::DefineShape => 1,
                        TagCode::DefineShape2 => 2,
                        TagCode::DefineShape3 => 3,
                        _ => 4,
                    })?;
                    let handle = renderer.register_shape((&shape).into(), &bitmaps);
                    (shape.id, Character::Shape(handle))
                }
                TagCode::DefineSprite => {
                    let id = reader.read_character_id()?;
                    let children = tag.body.get(4..).ok_or(Error::Movie("short sprite"))?;
                    let (sprite, plain) = timeline(children, version)?;
                    let character = if plain {
                        Character::Sprite(sprite)
                    } else {
                        Character::Unread
                    };
                    (id, character)
                }
                TagCode::DefineMorphShape
                | TagCode::DefineMorphShape2
                | TagCode::DefineText
                | TagCode::DefineText2
                | TagCode::DefineEditText
                | TagCode::DefineButton
                | TagCode::DefineButton2
                | TagCode::DefineVideoStream => (reader.read_character_id()?, Character::Unread),
                _ => return Ok(()),
            };
            characters.insert(id, character);
            Ok(())
        })?;
        let (root, _) = timeline(&stream, version)?;
        Ok(Self { characters, root })
    }

    pub fn root(&self) -> &Sprite {
        &self.root
    }

    pub fn sprite(&self, id: CharacterId) -> Result<&Sprite> {
        match self.characters.get(&id) {
            Some(Character::Sprite(sprite)) => Ok(sprite),
            _ => Err(Error::Movie("not a sprite of the movie")),
        }
    }

    /// A character at a frame from zero, through `transform`, with its
    /// children at their own first frames.
    pub fn draw(
        &self,
        commands: &mut CommandList,
        id: CharacterId,
        frame: usize,
        transform: &Transform,
    ) -> Result<()> {
        match self.characters.get(&id) {
            Some(Character::Shape(shape)) => {
                commands.render_shape(shape.clone(), transform.clone());
                Ok(())
            }
            Some(Character::Sprite(sprite)) => {
                let list = sprite
                    .frames
                    .get(frame)
                    .ok_or(Error::Movie("no such frame"))?;
                for placed in list.iter().filter(|placed| placed.visible) {
                    let inner = Transform {
                        matrix: transform.matrix * placed.matrix,
                        color_transform: transform.color_transform * placed.color,
                        perspective_projection: transform.perspective_projection,
                    };
                    self.draw(commands, placed.character, 0, &inner)?;
                }
                Ok(())
            }
            Some(Character::Unread) => Err(Error::Movie("a picture the native UI cannot draw yet")),
            None => Err(Error::Movie("no such character")),
        }
    }
}
