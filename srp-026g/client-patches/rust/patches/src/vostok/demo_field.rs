//! The room field demo's file and its two volumes on the card (patch 900, demo_zone.rs; `ao_grid::field`,
//! docs/notes/room-field.md). The file's bytes are copied on the game's thread, the volumes made and filled on the
//! render thread, some layers a frame, as patch 446's grids are.

use core::ptr::NonNull;

use ao_grid::Layers;
use ao_grid::field::{Door, Field, Source};

use super::baked_ao::{Bytes, Refused, Texture, device, send_layers, texture};
use super::context::Context;
use super::demo_zone::View;

/// The bytes sent to the card in one frame.
const A_FRAME: usize = 4 << 20;

/// A field's file in memory of ours, parsed.
pub struct FieldFile {
    /// Over `bytes`, which never move and are freed after it (the fields drop in order).
    field: Field<'static>,
    bytes: Bytes,
}

impl FieldFile {
    /// A copy of the file `bytes` (the resources' own, pinned for the caller's call only), when it is a field.
    pub fn copy_of(bytes: &[u8]) -> Result<FieldFile, Refused> {
        let own = Bytes::copy_of(bytes).ok_or(Refused::Memory)?;
        // SAFETY: the slice is the allocation `own` holds, which does not move when `own` does and lives until
        // this FieldFile is dropped; `field` is never handed out with a lifetime longer than a borrow of this.
        let kept: &'static [u8] = unsafe { own.forever() };
        let field = Field::parse(kept).map_err(Refused::File)?;
        Ok(FieldFile { field, bytes: own })
    }

    pub fn source(&self) -> Source {
        self.field.source
    }
}

/// A field on the card: with its door open, and with it shut.
pub struct Rooms {
    volumes: [Texture; 2],
    pub source: Source,
    pub door: Door,
    /// The ID3D11Device that made them.
    device: NonNull<u8>,
}

impl Rooms {
    /// The lowest corner of the volumes' first cell, and the cells' side.
    pub fn place(&self) -> ([f32; 3], f32) {
        (self.volumes[0].layout.corner(), self.volumes[0].layout.cell())
    }

    pub fn views(&self) -> [View<'_>; 2] {
        // SAFETY: each volume's own view, which it holds.
        self.volumes.each_ref().map(|volume| unsafe { View::of(volume, volume.view.0.as_ptr()) })
    }
}

/// A field's volumes being filled from its file.
pub struct Filling {
    /// Over `file`'s bytes; dropped before it.
    layers: [Layers<'static>; 2],
    /// Room for one layer.
    layer: Bytes,
    rooms: Rooms,
    file: FieldFile,
}

/// A [`Filling`] after a frame's share.
pub enum Filled {
    Partly(Filling),
    Whole(Rooms),
}

impl Filling {
    /// Makes the volumes, empty; on the render thread.
    pub fn begin(_: &Context<'_>, file: FieldFile) -> Option<Filling> {
        let Field { source, door, open, shut } = file.field;
        let (device, _) = device()?;
        let volumes = [texture(device, &open).ok()?, texture(device, &shut).ok()?];
        let layer = Bytes::allocate(open.layer_bytes().max(shut.layer_bytes()))?;
        Some(Filling { layers: [open.layers(), shut.layers()], layer, rooms: Rooms { volumes, source, door, device }, file })
    }

    /// Sends a frame's share of the layers; on the render thread. `None` when the device is another one now.
    pub fn send(mut self, _: &Context<'_>) -> Option<Filled> {
        let (_, context) = device().filter(|(device, _)| *device == self.rooms.device)?;
        let mut sent = 0;
        for (layers, volume) in self.layers.iter_mut().zip(&self.rooms.volumes) {
            sent += send_layers(context, layers, volume, self.layer.get_mut(), A_FRAME.saturating_sub(sent));
        }
        let whole = self.layers.iter().all(|layers| layers.left() == 0);
        Some(if whole { Filled::Whole(self.rooms) } else { Filled::Partly(self) })
    }

    /// The bytes the file takes in the game's memory until it is on the card.
    pub fn held(&self) -> usize {
        self.file.bytes.get().len()
    }
}
