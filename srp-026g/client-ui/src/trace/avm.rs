//! Ruffle reports errors thrown in an Event listener to tracing. They
//! never reach the bridge's catch block. Keep the subscriber local to
//! this worker and never forward a formatted exception to the log.
#![forbid(unsafe_code)]

use super::LOG;
use crate::Movie;
use std::io::Write;
use std::sync::atomic::{AtomicU32, Ordering};
use tracing_core::{Event, Level, Metadata, Subscriber, dispatcher, field, span};

struct Observer {
    kind: Movie,
    count: AtomicU32,
}

pub fn observe(kind: Movie) -> Option<dispatcher::DefaultGuard> {
    LOG.as_ref()?;
    Some(dispatcher::set_default(&dispatcher::Dispatch::new(
        Observer {
            kind,
            count: AtomicU32::new(0),
        },
    )))
}

#[derive(Default)]
struct Location {
    code: Option<u16>,
    frames: Vec<u32>,
}

impl field::Visit for Location {
    fn record_debug(&mut self, field: &field::Field, value: &dyn std::fmt::Debug) {
        if field.name() != "message" {
            return;
        }
        let message = format!("{value:?}");
        let mut lines = message.split("\n\tat ");
        self.code = lines.next().and_then(|line| {
            let code = line.split_once("Error #")?.1.get(..4)?;
            code.parse().ok()
        });
        // Use the same method-only markers as SkhidMoviePort. Exclude
        // arguments, the exception message and all dynamic values.
        self.frames.extend(lines.take(12).filter_map(|line| {
            let name = line.split_once('(')?.0.rsplit('/').next()?;
            Some(
                name.encode_utf16()
                    .fold(0u32, |v, c| v.wrapping_mul(31).wrapping_add(u32::from(c))),
            )
        }));
    }
}

impl Subscriber for Observer {
    fn enabled(&self, meta: &Metadata<'_>) -> bool {
        meta.is_event() && *meta.level() == Level::ERROR && meta.target() == "ruffle_core::avm2"
    }

    fn event(&self, event: &Event<'_>) {
        let n = self.count.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        if n <= 16 || n.is_power_of_two() {
            let mut location = Location::default();
            event.record(&mut location);
            if let Some(log) = LOG.as_ref()
                && let Ok(mut file) = log.lock()
            {
                let _ = writeln!(
                    file,
                    "Uncaught {:?} event {n}, AVM error {:?}, frames {:?}",
                    self.kind, location.code, location.frames
                );
            }
        }
    }

    // Only error events above are enabled. No spans are recorded.
    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }
    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
}
