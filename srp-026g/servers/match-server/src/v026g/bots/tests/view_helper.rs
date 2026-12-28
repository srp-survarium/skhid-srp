//! [S19] The tests' one [`MatchView`]: a test builds its view as `MatchView { field: x, ..MatchView::for_test(clock, places) }`,
//! naming only what it sets, so a new field of the view is filled here and nowhere else in the tests. The same for one place of it
//! ([`PlaceView::for_test`]).

use mapdata::Vec3;

use crate::v026g::bots::body::Carried;
use crate::v026g::bots::objective::{Mode, TeamMode};
use crate::v026g::bots::side::Side;
use crate::v026g::bots::view::{MatchTime, MatchView, Place, PlaceView, Recent, Sounds, Standing};

impl MatchView {
    /// A Team Deathmatch view at `clock` of `places` and nothing else: 600 s of 900 left, no points, no batteries, marks,
    /// containers, sounds, deaths, grenades or smoke, the newest world at 0, both teams may respawn, no timed battery.
    pub(crate) fn for_test(clock: u32, places: Vec<PlaceView>) -> Self {
        MatchView {
            clock,
            mode: Mode::Teams(TeamMode::TeamDeathmatch),
            time: MatchTime::before_the_end(600.0, 900.0),
            standing: Standing::Teams { points: [0, 0], can_respawn: [true, true] },
            places,
            lying: Vec::new(),
            batteries: Vec::new(),
            marks: Vec::new(),
            containers: Vec::new(),
            sounds: Sounds::default(),
            quiet_shots: Recent::default(),
            blasts: Default::default(),
            spared_things: Vec::new(),
            thing_strikes: Recent::default(),
            deaths: Vec::new(),
            world_time: 0,
            battery_clock: None,
            research: None,
            relations: Default::default(),
            hunt: None,
            stations_in_play: None,
            grenades: Vec::new(),
            smoke: Default::default(),
        }
    }
}

impl PlaceView {
    /// A living player of `side` at `place`, standing still and whole at `feet` with nothing in his hands but his gun, no kill yet.
    pub(crate) fn for_test(place: Place, side: Side, feet: Vec3) -> Self {
        PlaceView {
            place,
            side,
            part: crate::v026g::bots::side::Part::Whole,
            bot: false,
            present: true,
            alive: true,
            feet,
            yaw: 0.0,
            pitch: 0.0,
            velocity: [0.0, 0.0],
            keys: 0,
            health: 1.0,
            spawned: 0,
            kills: 0,
            deaths: 0,
            streak: 0,
            carried: Carried::Nothing,
            seen_at: 0,
            late_ms: 0,
            known_at: 0,
            quiet_steps: 0.0,
            capsule_crouched: false,
            seat_height_m: None,
            fix_feet: None,
            colliding_with_player: false,
            by_night: Default::default(),
        }
    }
}
