// SPDX-License-Identifier: GPL-3.0-or-later
//! What each picture tells the card anew, and the way there.

use std::sync::mpsc::{Receiver, Sender, channel};

use frame::Frame;
use scene::Map;
use shaders::present::PresentRow;
use shaders::shared::Shared;
use shaders::view::{Moment, View};
use wgpu::{BufferUsages, MapMode, PollType};

use crate::Card;
use crate::budget::{Kind, Maker};

/// Six buffers that the programs read, and three that the processor writes in turn. All have room for the whole map, so
/// no picture makes one: a picture waits only if the card is three behind.
///
/// `Queue::write_buffer` would make a buffer for every call.
pub(crate) struct Uploads {
    pub moment: wgpu::Buffer,
    pub view: wgpu::Buffer,
    pub instances: wgpu::Buffer,
    pub colours: wgpu::Buffer,
    /// A bit for each light that is on.
    pub lit: wgpu::Buffer,
    /// The way to the screen.
    pub present: wgpu::Buffer,
    written: [wgpu::Buffer; 3],
    /// The numbers of those that the processor may write.
    free: Receiver<usize>,
    /// To [`Self::free`], from the card's answer.
    done: Sender<usize>,
}

impl Uploads {
    pub fn new(map: &Map, maker: &mut Maker<'_, '_>) -> Self {
        let mut make = |label, usage, size: usize| {
            let usage = usage | BufferUsages::COPY_DST;
            maker.buffer(Kind::Pictures, label, usage, (size as u64).max(16))
        };
        let moment = make("moment", BufferUsages::UNIFORM, size_of::<Moment>());
        let view = make("view", BufferUsages::UNIFORM, size_of::<View>());
        let present = make("present", BufferUsages::UNIFORM, size_of::<PresentRow>());
        let instances = make(
            "instances",
            BufferUsages::VERTEX,
            4 * map.draws().rows().len(),
        );
        let colours = make(
            "colours of stills",
            BufferUsages::STORAGE,
            4 * map.stills().models.rows().len(),
        );
        let objects = map.objects();
        let lights = [
            objects.probes.rows().len(),
            objects.ambient_lights.rows().len(),
        ];
        // Whole words of 64 bits of each kind, as `Bits` has them.
        let bytes = lights.map(|lights| lights.div_ceil(64) * 8).iter().sum();
        let lit = make("lit", BufferUsages::STORAGE, bytes);
        let all = [&moment, &view, &present, &instances, &colours, &lit];
        let size = all.iter().map(|buffer| buffer.size()).sum();
        let written = std::array::from_fn(|_| {
            let usage = BufferUsages::MAP_WRITE | BufferUsages::COPY_SRC;
            maker.buffer(Kind::Pictures, "written", usage, size)
        });
        let (done, free) = channel();
        let uploads = Self {
            moment,
            view,
            instances,
            colours,
            lit,
            present,
            written,
            free,
            done,
        };
        for number in 0..uploads.written.len() {
            uploads.give_back(number);
        }
        uploads
    }

    /// Writes `frame` and records its copy into the buffers of the programs. After the submission, the number that it
    /// returns has to be [given back](Self::give_back).
    pub fn write(&self, card: &Card, frame: &Frame, commands: &mut wgpu::CommandEncoder) -> usize {
        let number = self.next_free(card);
        let buffer = &self.written[number];
        let mut mapped = (buffer.get_mapped_range_mut(..)).expect("a free one is mapped");
        let mut moment = [0; size_of::<Moment>() / 4];
        frame.moment().put(&mut moment);
        let mut view = [0; size_of::<View>() / 4];
        frame.view().put(&mut view);
        let mut present = [0; size_of::<PresentRow>() / 4];
        frame.present().put(&mut present);
        let mut from = 0;
        for (to, words) in [
            (&self.moment, &moment[..]),
            (&self.view, &view),
            (&self.present, &present),
            (&self.instances, frame.instances()),
            (&self.colours, frame.colours()),
            (&self.lit, frame.lit()),
        ] {
            let bytes: &[u8] = bytemuck::cast_slice(words);
            let end = from + bytes.len();
            mapped.slice(from..end).copy_from_slice(bytes);
            commands.copy_buffer_to_buffer(buffer, from as u64, to, 0, bytes.len() as u64);
            from = end;
        }
        drop(mapped);
        buffer.unmap();
        number
    }

    fn next_free(&self, card: &Card) -> usize {
        loop {
            if let Ok(number) = self.free.try_recv() {
                return number;
            }
            // Its callbacks run in here.
            (card.device.poll(PollType::wait_indefinitely())).expect("the card answers");
        }
    }

    pub fn give_back(&self, number: usize) {
        let done = self.done.clone();
        self.written[number].map_async(MapMode::Write, .., move |mapped| {
            mapped.expect("the buffer was made to be written");
            // Nobody waits for it once the renderer is gone.
            _ = done.send(number);
        });
    }
}
