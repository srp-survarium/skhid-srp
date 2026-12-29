//! The mounted artwork. Decompression and tag parsing happen once per
//! view. Shape registration, outline tessellation and bitmap decoding
//! happen on first use. Multiple placements then share their handles.
#![forbid(unsafe_code)]

use ruffle_render::{
    backend::{RenderBackend, ShapeHandle},
    bitmap::{BitmapHandle, BitmapSize, BitmapSource},
    commands::{CommandHandler, CommandList},
    matrix::Matrix,
    shape_utils::DistilledShape,
    transform::Transform,
    utils,
};
use std::{
    cell::{OnceCell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};
use swf::{
    CharacterId, ColorTransform, Depth, PlaceObject, PlaceObjectAction, TagCode, read::Reader,
};

use super::{
    geometry::Rect,
    text::{Field, Fonts},
};
use crate::{
    Error, Result,
    movie::{Artwork, Encoded, Guides},
};

mod morph;

/// A move preserves a child's identity and its event listeners. Removing
/// and placing the same symbol at the same depth creates a new child.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Placement {
    pub depth: Depth,
    pub since: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Placed {
    pub(super) key: Placement,
    pub character: CharacterId,
    pub matrix: Matrix,
    pub color: ColorTransform,
    pub name: Option<String>,
    pub visible: bool,
    pub ratio: u16,
    pub clip_depth: Option<Depth>,
    pub filters: Vec<swf::Filter>,
    pub blend: swf::BlendMode,
}

#[derive(Default)]
pub(crate) struct Sprite {
    frames: Vec<Vec<Rc<Placed>>>,
    pub labels: Vec<(usize, String)>,
}

impl Sprite {
    pub fn frames(&self) -> usize {
        self.frames.len()
    }

    pub fn frame(&self, frame: usize) -> Option<&[Rc<Placed>]> {
        self.frames.get(frame).map(Vec::as_slice)
    }

    pub fn named(&self, frame: usize, name: &str) -> Option<&Placed> {
        self.frame(frame)?
            .iter()
            .map(Rc::as_ref)
            .find(|placed| placed.name.as_deref() == Some(name))
    }
}

fn timeline(stream: &[u8], version: u8) -> Result<Sprite> {
    let mut list = BTreeMap::<Depth, Rc<Placed>>::new();
    let mut sprite = Sprite::default();
    let mut count: usize = 0;
    crate::movie::tags(stream, version, |tag| {
        let mut reader = Reader::new(tag.body, version);
        let place = match tag.kind {
            Some(TagCode::ShowFrame) => {
                count = count.checked_add(list.len()).ok_or(Error::Memory)?;
                if count > 1_000_000 {
                    return Err(Error::Movie("oversized display list"));
                }
                sprite.frames.push(list.values().cloned().collect());
                return Ok(());
            }
            Some(TagCode::FrameLabel) => {
                let name = reader.read_frame_label()?.label;
                sprite.labels.push((
                    sprite.frames.len(),
                    String::from_utf8_lossy(name.as_bytes()).into_owned(),
                ));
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
        apply(&mut list, place, sprite.frames.len())
    })?;
    Ok(sprite)
}

fn apply(
    list: &mut BTreeMap<Depth, Rc<Placed>>,
    place: PlaceObject<'_>,
    frame: usize,
) -> Result<()> {
    let depth = place.depth;
    let previous = list.get(&depth);
    let new = Placement {
        depth,
        since: frame,
    };
    let (key, character, kept) = match place.action {
        PlaceObjectAction::Place(id) => (new, id, None),
        PlaceObjectAction::Replace(id) => (new, id, previous),
        PlaceObjectAction::Modify => {
            let item = previous.ok_or(Error::Movie("a move of an empty depth"))?;
            (item.key, item.character, previous)
        }
    };
    let placed = Placed {
        key,
        character,
        matrix: place
            .matrix
            .map(Into::into)
            .or_else(|| kept.map(|p| p.matrix))
            .unwrap_or_default(),
        color: place
            .color_transform
            .or_else(|| kept.map(|p| p.color))
            .unwrap_or_default(),
        name: place
            .name
            .map(|n| String::from_utf8_lossy(n.as_bytes()).into_owned())
            .or_else(|| kept.and_then(|p| p.name.clone())),
        visible: place
            .is_visible
            .or_else(|| kept.map(|p| p.visible))
            .unwrap_or(true),
        clip_depth: place.clip_depth.or_else(|| kept.and_then(|p| p.clip_depth)),
        ratio: place
            .ratio
            .or_else(|| kept.map(|p| p.ratio))
            .unwrap_or_default(),
        filters: place
            .filters
            .or_else(|| kept.map(|p| p.filters.clone()))
            .unwrap_or_default(),
        blend: place
            .blend_mode
            .or_else(|| kept.map(|p| p.blend))
            .unwrap_or_default(),
    };
    list.insert(depth, Rc::new(placed));
    Ok(())
}

pub(super) enum Character {
    Shape(swf::Shape, OnceCell<ShapeHandle>),
    Morph(swf::DefineMorphShape, RefCell<BTreeMap<u16, ShapeHandle>>),
    Sprite(Sprite),
    Edit(Field),
    Static(swf::Text),
    Bitmap,
}

enum PictureData {
    Encoded(Encoded),
    Ready(BitmapHandle),
}

struct Picture {
    size: BitmapSize,
    data: RefCell<PictureData>,
}

#[derive(Default)]
struct Bitmaps(BTreeMap<CharacterId, Picture>);

impl Bitmaps {
    fn insert(&mut self, id: u16, encoded: Encoded) -> Result<()> {
        let (width, height) = match &encoded {
            Encoded::Lossless(bits) => (bits.width.into(), bits.height.into()),
            Encoded::Jpeg(data, _) => utils::decode_define_bits_jpeg_dimensions(data)?,
        };
        if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 8192 * 4320 {
            return Err(Error::Movie("invalid bitmap size"));
        }
        let size = BitmapSize { width, height };
        self.0.insert(
            id,
            Picture {
                size,
                data: RefCell::new(PictureData::Encoded(encoded)),
            },
        );
        Ok(())
    }

    fn image(&self, id: u16, renderer: &mut dyn RenderBackend) -> Result<BitmapHandle> {
        let picture = self.0.get(&id).ok_or(Error::Movie("no such bitmap"))?;
        let mut data = picture.data.borrow_mut();
        let bitmap = match &*data {
            PictureData::Ready(handle) => return Ok(handle.clone()),
            PictureData::Encoded(Encoded::Lossless(bits)) => {
                utils::decode_define_bits_lossless(bits)?
            }
            PictureData::Encoded(Encoded::Jpeg(data, alpha)) => {
                utils::decode_define_bits_jpeg(data, alpha.as_deref())?
            }
        };
        let handle = renderer.register_bitmap(bitmap)?;
        // The CPU texture is the device-independent source from now on.
        // On failure keep the original encoding available for a retry.
        *data = PictureData::Ready(handle.clone());
        Ok(handle)
    }

    fn size(&self, id: u16) -> Option<BitmapSize> {
        self.0.get(&id).map(|p| p.size)
    }

    fn register(
        &self,
        shape: DistilledShape<'_>,
        renderer: &mut dyn RenderBackend,
    ) -> Result<ShapeHandle> {
        let source = Fills {
            bitmaps: self,
            failure: OnceCell::new(),
        };
        let handle = renderer.register_shape(shape, &source);
        match source.failure.into_inner() {
            Some(error) => Err(error),
            None => Ok(handle),
        }
    }
}

// BitmapSource has only an Option for a missing texture. Keep the
// underlying failure with this registration so a partial shape cannot
// enter either cache or make a failed first paint look successful.
struct Fills<'a> {
    bitmaps: &'a Bitmaps,
    failure: OnceCell<Error>,
}

impl BitmapSource for Fills<'_> {
    fn bitmap_size(&self, id: u16) -> Option<BitmapSize> {
        self.bitmaps.size(id)
    }

    fn bitmap_handle(&self, id: u16, renderer: &mut dyn RenderBackend) -> Option<BitmapHandle> {
        if self.failure.get().is_some() {
            return None;
        }
        match self.bitmaps.image(id, renderer) {
            Ok(handle) => Some(handle),
            Err(error) => {
                let _ = self.failure.set(error);
                None
            }
        }
    }
}

pub(crate) struct Art {
    pub(super) characters: BTreeMap<CharacterId, Character>,
    pub(super) symbols: BTreeMap<String, CharacterId>,
    pub(super) links: BTreeMap<CharacterId, String>,
    bitmaps: Bitmaps,
    pub(super) fonts: Fonts,
    pub(super) rate: f64,
}

impl Art {
    pub fn load(artwork: Artwork) -> Result<(Self, Guides)> {
        let Artwork {
            kind: _,
            version,
            stream,
            rate,
            guides,
            symbols,
            pictures,
        } = artwork;
        let mut characters = BTreeMap::new();
        let mut fonts = Fonts::default();
        let mut bitmaps = Bitmaps::default();
        for (id, bits) in pictures {
            bitmaps.insert(id, bits)?;
            characters.insert(id, Character::Bitmap);
        }
        crate::movie::tags(&stream, version, |tag| {
            let Some(code) = tag.kind else {
                return Ok(());
            };
            let mut reader = Reader::new(tag.body, version);
            let (id, character) = match code {
                TagCode::DefineShape
                | TagCode::DefineShape2
                | TagCode::DefineShape3
                | TagCode::DefineShape4 => {
                    let s = reader.read_define_shape(match code {
                        TagCode::DefineShape => 1,
                        TagCode::DefineShape2 => 2,
                        TagCode::DefineShape3 => 3,
                        _ => 4,
                    })?;
                    (s.id, Character::Shape(s, OnceCell::new()))
                }
                TagCode::DefineMorphShape | TagCode::DefineMorphShape2 => {
                    let m =
                        reader.read_define_morph_shape(if code == TagCode::DefineMorphShape {
                            1
                        } else {
                            2
                        })?;
                    (m.id, Character::Morph(m, RefCell::default()))
                }
                TagCode::DefineSprite => {
                    let id = reader.read_character_id()?;
                    let children = tag.body.get(4..).ok_or(Error::Movie("short sprite"))?;
                    (id, Character::Sprite(timeline(children, version)?))
                }
                TagCode::DefineEditText => {
                    let edit = reader.read_define_edit_text()?;
                    (edit.id(), Character::Edit(Field::authored(&edit)))
                }
                TagCode::DefineText | TagCode::DefineText2 => {
                    let text =
                        reader.read_define_text(if code == TagCode::DefineText { 1 } else { 2 })?;
                    (text.id, Character::Static(text))
                }
                TagCode::DefineFont2 | TagCode::DefineFont3 => {
                    fonts.add(reader.read_define_font_2(if code == TagCode::DefineFont2 {
                        2
                    } else {
                        3
                    })?);
                    return Ok(());
                }
                _ => return Ok(()),
            };
            characters.insert(id, character);
            Ok(())
        })?;
        let root = timeline(&stream, version)?;
        characters.insert(0, Character::Sprite(root));
        let links = symbols
            .iter()
            .map(|(name, &id)| (id, name.clone()))
            .collect();
        Ok((
            Self {
                characters,
                symbols,
                links,
                bitmaps,
                fonts,
                rate,
            },
            guides,
        ))
    }

    pub fn root(&self) -> &Sprite {
        self.sprite(0).expect("document timeline")
    }

    pub fn sprite(&self, id: CharacterId) -> Result<&Sprite> {
        match self.characters.get(&id) {
            Some(Character::Sprite(sprite)) => Ok(sprite),
            _ => Err(Error::Movie("not a sprite of the movie")),
        }
    }

    pub fn bitmap(&self, id: u16, renderer: &mut dyn RenderBackend) -> Result<BitmapHandle> {
        self.bitmaps.image(id, renderer)
    }

    pub(super) fn bounds(&self, id: CharacterId, ratio: u16) -> Option<Rect> {
        match self.characters.get(&id)? {
            Character::Shape(s, _) => Some(Rect::from_swf(&s.shape_bounds)),
            Character::Bitmap => self
                .bitmaps
                .size(id)
                .map(|size| Rect::size(size.width.into(), size.height.into())),
            Character::Morph(m, _) => Some(morph::bounds(m, ratio)),
            Character::Static(text) => Some(Rect::from_swf(&text.bounds)),
            Character::Edit(_) | Character::Sprite(_) => None,
        }
    }

    pub(super) fn hit(&self, id: CharacterId, ratio: u16, x: f64, y: f64, matrix: Matrix) -> bool {
        let point = swf::Point::from_pixels(x, y);
        let hit = |s| ruffle_render::shape_utils::shape_hit_test(s, point, &matrix);
        match self.characters.get(&id) {
            Some(Character::Shape(shape, _)) => hit(shape),
            Some(Character::Morph(m, _)) => hit(&morph::at(m, ratio)),
            _ => self.bounds(id, ratio).is_some_and(|r| r.contains(x, y)),
        }
    }

    pub fn shape(
        &self,
        id: CharacterId,
        ratio: u16,
        renderer: &mut dyn RenderBackend,
    ) -> Result<ShapeHandle> {
        match self.characters.get(&id) {
            Some(Character::Shape(shape, cell)) => {
                if let Some(handle) = cell.get() {
                    return Ok(handle.clone());
                }
                let handle = self.bitmaps.register(shape.into(), renderer)?;
                let _ = cell.set(handle.clone());
                Ok(handle)
            }
            Some(Character::Morph(m, cache)) => {
                if let Some(shape) = cache.borrow().get(&ratio) {
                    return Ok(shape.clone());
                }
                let s = morph::at(m, ratio);
                let handle = self.bitmaps.register((&s).into(), renderer)?;
                cache.borrow_mut().insert(ratio, handle.clone());
                Ok(handle)
            }
            _ => Err(Error::Movie("not a shape")),
        }
    }

    /// The cursor's tile atlas has no independently animated descendants.
    pub fn draw(
        &self,
        renderer: &mut dyn RenderBackend,
        commands: &mut CommandList,
        id: CharacterId,
        frame: usize,
        transform: &Transform,
    ) -> Result<()> {
        let list = self
            .sprite(id)?
            .frame(frame)
            .ok_or(Error::Movie("cursor frame"))?;
        for placed in list.iter().filter(|p| p.visible) {
            let inner = Transform {
                matrix: transform.matrix * placed.matrix,
                color_transform: transform.color_transform * placed.color,
                perspective_projection: transform.perspective_projection,
            };
            commands.render_shape(self.shape(placed.character, placed.ratio, renderer)?, inner);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Movie, Viewport,
        render::{Output, Raster},
    };
    use ruffle_render::shape_utils::{DrawCommand, DrawPath, FillRule};
    use swf::Point;

    #[test]
    fn missing_fill_rejects_the_whole_shape() {
        let mut raster = Raster::new(
            Viewport::new(32, 32).unwrap(),
            Output::Stage(Movie::LobbyMenu),
            Guides::default(),
        );
        let style = swf::FillStyle::Bitmap {
            id: 19,
            matrix: swf::Matrix::IDENTITY,
            is_smoothed: false,
            is_repeating: false,
        };
        let path = DrawPath::Fill {
            style: &style,
            winding_rule: FillRule::EvenOdd,
            commands: vec![
                DrawCommand::MoveTo(Point::from_pixels(0., 0.)),
                DrawCommand::LineTo(Point::from_pixels(8., 0.)),
                DrawCommand::LineTo(Point::from_pixels(8., 8.)),
            ],
        };
        let shape = DistilledShape {
            paths: vec![path],
            shape_bounds: Default::default(),
            edge_bounds: Default::default(),
            id: 12,
        };
        assert!(matches!(
            Bitmaps::default().register(shape, &mut raster),
            Err(Error::Movie("no such bitmap"))
        ));
    }
}
