//! Single-view CPU timings on the mounted art. Run one case per process
//! so every memory baseline starts before the first view opens. There is
//! no game simulation, worker queue, GPU submission or presentation here.
#![forbid(unsafe_code)]

#[path = "../tests/support/mod.rs"]
mod support;

use skhid_ui::{Callbacks, Movie, Stage, Value, Viewport, events::PlayerEvent};
use std::time::{Duration, Instant};

const USAGE: &str = "profile <movie> [pointer|hover|idle] [frames >= 100]";
const STEP: Duration = Duration::from_micros(16_667);
const WARM: usize = 120;

struct Host;
impl Callbacks for Host {
    fn call(&self, _: &str, _: &[Value]) -> Value {
        Value::Undefined
    }
}

enum Motion {
    Idle,
    Pointer,
    Hover,
}

impl Motion {
    fn input(&self, kind: Movie, frame: usize) -> Option<PlayerEvent> {
        // Fixed locations at 1280x720. Move across eight adjacent pixels
        // or enter/leave the same region every eight frames.
        let (x, y) = match kind {
            Movie::LoginMenu => (1112., 465.),
            Movie::LobbyMenu => (645., 41.),
            Movie::MainMenu => (630., 278.),
            Movie::ReplayPlayer => (640., 692.),
            _ => (435., 169.),
        };
        let x = match self {
            Self::Idle => return None,
            Self::Pointer => x + (frame % 8) as f64,
            Self::Hover if frame % 16 < 8 => x,
            Self::Hover => 0.,
        };
        Some(PlayerEvent::MouseMove { x, y })
    }
}

fn resident_kib() -> Option<i64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let value = status.lines().find_map(|s| s.strip_prefix("VmRSS:"))?;
    value.split_whitespace().next()?.parse().ok()
}

fn milliseconds(t: Duration) -> f64 {
    t.as_secs_f64() * 1000.
}

fn report(name: &str, mut samples: Vec<Duration>) {
    samples.sort_unstable();
    let at = |percent: usize| milliseconds(samples[(samples.len() * percent).div_ceil(100) - 1]);
    println!(
        "{name} ms  p50 {:.4}  p95 {:.4}  p99 {:.4}  max {:.4}",
        at(50),
        at(95),
        at(99),
        at(100)
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let name = args.next().ok_or(USAGE)?;
    let movie = Movie::ALL
        .into_iter()
        .find(|m| m.name() == name)
        .ok_or(USAGE)?;
    let mode = args.next().unwrap_or_else(|| "pointer".to_owned());
    let motion = match mode.as_str() {
        "pointer" => Motion::Pointer,
        "hover" => Motion::Hover,
        "idle" => Motion::Idle,
        _ => return Err(USAGE.into()),
    };
    let count = args
        .next()
        .map(|n| n.parse::<usize>())
        .transpose()?
        .unwrap_or(900);
    if args.next().is_some() || !(100..=1_000_000).contains(&count) {
        return Err(USAGE.into());
    }
    let bytes = support::live_movies(&[movie]).remove(&movie).unwrap();
    let viewport = Viewport::new(1280, 720).unwrap();
    let baseline = resident_kib();
    let start = Instant::now();
    let mut stage = Stage::open(movie, &bytes, viewport, Host)?;
    let opened = start.elapsed();
    let initial = Duration::from_millis(100);
    stage.advance(initial)?;
    let first = stage.render()?;
    let painted = start.elapsed();
    let first_rss = resident_kib();
    drop(first);
    println!("{name} 1280x720 {mode} {count} frames, {WARM} warmup");
    println!(
        "open {:.3} ms  including first paint {:.3} ms",
        milliseconds(opened),
        milliseconds(painted)
    );
    for _ in 0..10 {
        stage.advance(initial)?;
    }

    let mut input = Vec::with_capacity(count);
    let mut total = Vec::with_capacity(count);
    for frame in 0..WARM + count {
        let start = Instant::now();
        if let Some(event) = motion.input(movie, frame) {
            stage.input(event)?;
        }
        let handled = start.elapsed();
        stage.advance(STEP)?;
        std::hint::black_box(stage.render()?);
        let finished = start.elapsed();
        if frame >= WARM {
            input.push(handled);
            total.push(finished);
        }
    }
    let last = resident_kib();
    if let (Some(base), Some(first), Some(last)) = (baseline, first_rss, last) {
        println!(
            "resident change KiB  first {}  last {}",
            first - base,
            last - base
        );
    }
    if !matches!(motion, Motion::Idle) {
        report("input", input);
    }
    report("total", total);
    if skhid_ui::unhandled_errors() != 0 {
        return Err("unhandled UI event".into());
    }
    Ok(())
}
