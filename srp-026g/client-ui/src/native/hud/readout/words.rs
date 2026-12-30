//! The readout's text: a second in words, then the worst of the minute.
#![forbid(unsafe_code)]
use super::WHITE;
use crate::native::hud::frame::Texts;
use crate::ui::{Label, Scene};
use std::borrow::Cow;
use ui_model::Reply;
use ui_model::performance::{Chart, Limit, SECONDS};

/// What limits the frame rate now, so that it is read first.
const CAUSE: u32 = 0xFFD24D;
/// The worst second.
const WORST: u32 = 0xFFB070;

fn cause(texts: &Texts, limit: Limit) -> Cow<'_, str> {
    texts.get(match limit {
        Limit::FrameCap => "st_srp_hud_perf_limit_cap",
        Limit::VideoMemory => "st_srp_hud_perf_limit_memory",
        Limit::Gpu => "st_srp_hud_perf_limit_gpu",
        Limit::GpuOrVsync => "st_srp_hud_perf_limit_gpu_vsync",
        Limit::GameThread => "st_srp_hud_perf_limit_game",
        Limit::RenderThread => "st_srp_hud_perf_limit_render",
        Limit::Unknown => "st_srp_hud_perf_limit_none",
        Limit::Vsync => "st_srp_hud_perf_limit_vsync",
        Limit::Outside => "st_srp_hud_perf_limit_outside",
    })
}

fn tenths(n: u64) -> String {
    format!("{}.{}", n / 10, n % 10)
}

/// Half a tenth rounds up.
fn gigabytes(mib: u32) -> String {
    tenths((u64::from(mib) * 10 + 512) / 1024)
}

pub(super) fn write(scene: &Scene<'_>, label: Label, texts: &Texts, chart: &Chart) -> Reply<()> {
    let Chart { live, worst, .. } = chart;
    let line = |key: &str, values: &[String]| {
        let values: Vec<_> = values.iter().map(String::as_str).collect();
        texts.format(key, &values)
    };
    let n = |n: u32| n.to_string();
    let mut now = [
        line(
            "st_srp_hud_perf_frame",
            &[
                n(live.sample.fps),
                tenths(live.frame_tenths.into()),
                n(live.sample.worst_ms),
            ],
        ),
        line("st_srp_hud_perf_cpu", &[n(live.render), n(live.game)]),
        line("st_srp_hud_perf_gpu", &[n(live.gpu_wait), n(live.present)]),
    ]
    .join("\n");
    if let Some(memory) = live.memory {
        now.push('\n');
        now.push_str(&line(
            "st_srp_hud_perf_memory",
            &[
                gigabytes(memory.used_mib),
                gigabytes(memory.budget_mib.get()),
            ],
        ));
    }
    let minute = line(
        "st_srp_hud_perf_worst",
        &[n(worst.fps), n(worst.worst_ms), SECONDS.to_string()],
    );
    scene.write_runs(
        label,
        &[
            (&now, WHITE),
            ("\n", WHITE),
            (&cause(texts, live.sample.limit), CAUSE),
            ("\n", WHITE),
            (&minute, WORST),
            ("\n", WORST),
            (&cause(texts, worst.limit), WORST),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_keeps_one_decimal_and_rounds_ties_up() {
        for (mib, expected) in [(0, "0.0"), (1280, "1.3"), (2970, "2.9"), (4096, "4.0")] {
            assert_eq!(gigabytes(mib), expected);
        }
    }
}
