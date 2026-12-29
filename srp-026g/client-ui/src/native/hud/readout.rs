//! The performance readout under the fps line: this second in words, the
//! worst of the last sixty, and all of them as bars.
#![forbid(unsafe_code)]

mod words;

use super::frame::{Frame, Slot};
use super::read::uint;
use crate::Value;
use crate::ui::{Area, Canvas, Item, Label, Pen, Scene};
use ui_model::performance::{Chart, History, Limit, Reading, SECONDS};
use ui_model::{Fault, Reply};

/// A second's reading while the setting is on, `None` once it goes off.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Message(pub Option<Reading>);

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        if name != "srp_perf_readout" {
            return Err(Fault::UnknownMethod);
        }
        let words = args.iter().map(uint).collect::<Reply<Vec<_>>>()?;
        match words.len() {
            0 => Ok(Self(None)),
            // Without and with the video memory.
            8 | 10 => Reading::parse(&words)
                .map(|reading| Self(Some(reading)))
                .ok_or(Fault::Argument),
            _ => Err(Fault::Argument),
        }
    }
}

/// A height of the graph that has a line and its time beside it.
struct Mark {
    ms: f64,
    text: &'static str,
}

/// 60 and 30 frames a second.
const MARKS: [Mark; 2] = [
    Mark {
        ms: 1000. / 60.,
        text: "16.7",
    },
    Mark {
        ms: 1000. / 30.,
        text: "33.3",
    },
];

const WHITE: u32 = 0xFFFFFF;

fn bar_colour(limit: Limit) -> u32 {
    match limit {
        Limit::VideoMemory | Limit::Gpu | Limit::GpuOrVsync => 0x5AA9FF,
        Limit::GameThread | Limit::RenderThread => 0xFF7A45,
        Limit::FrameCap | Limit::Unknown | Limit::Vsync | Limit::Outside => 0x9A9A9A,
    }
}

fn fill(pen: &mut Pen<'_>, rgb: u32, alpha: f64, [x, y, width, height]: [f64; 4]) {
    pen.fill(rgb, alpha);
    pen.rect(Area {
        x,
        y,
        width,
        height,
    });
    pen.end_fill();
}

pub(super) struct Readout {
    /// Empty while the setting is off.
    seconds: History,
    /// All of it, hidden while the setting is off.
    board: Item,
    ground: Canvas,
    words: Label,
    graph: Item,
    bars: Canvas,
    marks: [Label; MARKS.len()],
}

/// In pixels of the screen, as the fps line.
impl Readout {
    const PADDING: f64 = 6.;
    const BAR: f64 = 4.;
    const WIDTH: f64 = Self::BAR * SECONDS as f64;
    /// A pixel a millisecond, and no more than these.
    const HEIGHT: f64 = 50.;

    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let board = scene.group(frame.slot(Slot::Readout), "board")?;
        let sample = scene.spawn(board, scene.symbol("DefaultLabel3")?, "sample")?;
        let letters = scene
            .letters(scene.label(sample, "textField").ok_or(Fault::Artwork)?)?
            .coloured(WHITE)
            .spaced(1.);
        scene.remove(sample)?;
        let ground = scene.canvas(board, "ground")?;
        let words = scene.caption(board, &letters.clone().sized(15.), "words")?;
        scene.place(words, Self::PADDING, Self::PADDING)?;
        let graph = scene.group(board, "graph")?;
        scene.place_x(graph, Self::PADDING)?;
        let bars = scene.canvas(graph, "bars")?;
        let letters = letters.sized(12.);
        let mark = || -> Reply<Label> {
            let label = scene.caption(graph, &letters, "mark")?;
            scene.place_x(label, Self::WIDTH + 3.)?;
            scene.fade(label, 0.7)?;
            Ok(label)
        };
        let readout = Self {
            seconds: History::default(),
            board,
            ground,
            words,
            graph,
            bars,
            marks: [mark()?, mark()?],
        };
        scene.show(board, false)?;
        Ok(readout)
    }

    pub fn handle(
        &mut self,
        scene: &Scene<'_>,
        frame: &Frame,
        Message(reading): Message,
    ) -> Reply<()> {
        let chart = self.seconds.update(reading);
        scene.show(self.board, chart.is_some())?;
        match chart {
            Some(chart) => self.draw(scene, frame, &chart),
            None => Ok(()),
        }
    }

    fn draw(&self, scene: &Scene<'_>, frame: &Frame, chart: &Chart) -> Reply<()> {
        let line = frame.slot(Slot::Status);
        // The arrows of a resync reach below the fps line as they turn.
        let over = scene.area_in(line, frame.slot(Slot::Readout));
        let (left, _) = scene.position(line)?;
        scene.place(self.board, left, over.y + over.height + 4.)?;

        words::write(scene, self.words, frame.texts(), chart)?;
        let (text_width, text_height) = scene.size(self.words);
        let top = Self::PADDING + text_height + 2.;
        scene.place_y(self.graph, top)?;
        for (label, mark) in self.marks.into_iter().zip(&MARKS) {
            let text = frame.texts().format("st_srp_hud_perf_ms", &[mark.text]);
            scene.set_text(label, &text)?;
            let middle = scene.size(label).1 / 2.;
            scene.place_y(label, Self::HEIGHT - mark.ms - middle)?;
        }
        scene.draw(self.bars, |pen| Self::bars(pen, chart))?;
        let width = text_width.max(scene.size(self.graph).0) + 2. * Self::PADDING;
        let height = top + Self::HEIGHT + Self::PADDING;
        scene.draw(self.ground, |pen| {
            fill(pen, 0, 0.5, [0., 0., width, height])
        })
    }

    /// A bar a second, the newest at the right.
    fn bars(pen: &mut Pen<'_>, chart: &Chart) {
        fill(pen, 0, 0.35, [0., 0., Self::WIDTH, Self::HEIGHT]);
        for (age, second) in chart.bars.iter().rev().enumerate() {
            let x = Self::WIDTH - (age + 1) as f64 * Self::BAR;
            let width = Self::BAR - 1.;
            let ms = f64::from(second.worst_ms);
            let height = ms.min(Self::HEIGHT);
            let bar = [x, Self::HEIGHT - height, width, height];
            fill(pen, bar_colour(second.limit), 1., bar);
            if ms > Self::HEIGHT {
                // Cut off, and says so.
                fill(pen, WHITE, 1., [x, 0., width, 2.]);
            }
        }
        for mark in &MARKS {
            let line = [0., Self::HEIGHT - mark.ms, Self::WIDTH, 1.];
            fill(pen, WHITE, 0.45, line);
        }
    }
}
