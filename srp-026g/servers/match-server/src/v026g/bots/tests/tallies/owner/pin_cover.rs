//! The owner counts of the pin from cover (kept as zero-valued schema after `threat.pin_from_cover` removal).

use super::*;

#[derive(Default)]
pub(super) struct PinCoverCounts;

impl Topic for PinCoverCounts {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn read(&mut self, _place: Place, _bot: Option<&Bot>, _tick: u32) {}

    fn end(&mut self, _run: &Run, _game: &mut Game, _sight: &mapdata::RayTree, _rays: &mut u64) {}

    fn parts(&mut self, _run: &Run, _game: &Game, _scale: &Scale, _shared: &Shared) -> Vec<(&'static str, Part)> {
        vec![("pin_cover", self.part())]
    }
}

impl PinCoverCounts {
    fn part(&self) -> Part {
        let need = WalkNeed::default();
        let json = serde_json::json!({
            "pin_cover": {
                "searched": 0_u64,
                "found": 0_u64,
                "started": 0_u64,
                "arrived": 0_u64,
                "past_reach": 0_u64,
                "start_m": 0.0,
                "walks_arrived_dropped": [0_u64, 0_u64],
                "walk_s_arrived_dropped": [0.0, 0.0],
                "walks_need": need,
                "peek_s": 0.0,
                "peeks": 0_u64,
                "kills_up_hidden": [0_u64, 0_u64],
                "deaths_up_hidden": [0_u64, 0_u64],
            },
        });
        Part::new(
            json,
            format!(
                "owner-test pin from cover: walk need: {}; 0 peek-spot searches, 0 found one, 0 pins from cover (0.0 m away), 0 arrived, 0 polls past the walk cap; walks 0 arrived (0.0 s) 0 dropped (0.0 s); 0 s at a peek spot, 0 peeks (0.0 a minute); kills up 0 hidden 0, deaths up 0 hidden 0",
                need.text(),
            ),
        )
    }
}

#[derive(serde::Serialize, Default)]
struct WalkNeed {
    walks: usize,
    dropped_moving: usize,
    dropped_short_of_time: usize,
    job_age_s: f32,
    start_m: f32,
    need_s: f32,
    need_over_job: usize,
}

impl WalkNeed {
    fn text(&self) -> String {
        format!(
            "{} walks, need median {:.1} s ({} over the 6.9 s job), {:.1} m, job {:.1} s old; dropped moving {} of which {} short of time",
            self.walks, self.need_s, self.need_over_job, self.start_m, self.job_age_s, self.dropped_moving, self.dropped_short_of_time
        )
    }
}
