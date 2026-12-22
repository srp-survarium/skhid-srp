//! [S19] The tests' one [`MatchView`]: a test builds its view as `MatchView { field: x, ..MatchView::for_test(clock, places) }`,
//! naming only what it sets, so a new field of the view is filled here and nowhere else in the tests.

use crate::v026g::bots::objective::{Mode, TeamMode};
use crate::v026g::bots::view::{MatchView, PlaceView, Standing};

impl MatchView {
    /// A Team Deathmatch view at `clock` of `places` and nothing else: 600 s of 900 left, no points, no batteries, marks,
    /// containers, sounds, deaths, grenades or smoke, the newest world at 0, both teams may respawn, no timed battery.
    pub(crate) fn for_test(clock: u32, places: Vec<PlaceView>) -> Self {
        MatchView {
            clock,
            mode: Mode::Teams(TeamMode::TeamDeathmatch),
            time_left_s: 600.0,
            total_s: 900.0,
            standing: Standing::Teams { points: [0, 0], can_respawn: [true, true] },
            places,
            batteries: Vec::new(),
            marks: Vec::new(),
            containers: Vec::new(),
            sounds: Vec::new(),
            deaths: Vec::new(),
            world_time: 0,
            battery_clock: None,
            research: None,
            stations_in_play: None,
            grenades: Vec::new(),
            smoke: Default::default(),
        }
    }
}
