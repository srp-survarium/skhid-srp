use super::{Check, Deserialize, Serialize, check};

/// The game's hearing ranges (H1b, `sense.rs`): 3D distance, crouched movement heard within `crouch_step_m`,
/// and no range past the sound's cull in the data.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct HearingRanges {
    pub(crate) crouch_step_m: f32,
}

impl Default for HearingRanges {
    fn default() -> Self {
        Self { crouch_step_m: 4.5 }
    }
}

/// Shots heard by the shooter's weapon reach (`shot_reach.rs`: 240 m, or 80 m silenced),
/// falling back to `unknown_m` when the weapon is unknown.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ShotRanges {
    pub(crate) unknown_m: f32,
}

impl Default for ShotRanges {
    fn default() -> Self {
        Self { unknown_m: 150.0 }
    }
}

/// What of a man has to show for a bot to see him.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Parts {
    /// Any part of his body: a shin beside a crate gives him away.
    #[default]
    All,
    /// His chest or his head: he can judge for himself whether his cover hides them.
    ChestAndHead,
}

/// The most [`SenseTuning::leaves_s`] may be, seconds.
pub(super) const LEAVES_S_MOST: f32 = 4.0;

/// What a bot sees and hears (`player_bots_behaviour.md` §2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct SenseTuning {
    /// The view's full width, degrees.
    pub(crate) view_deg: f32,
    /// An enemy this near (metres, ground distance) with some part in a
    /// clear line is seen whichever way the bot faces, as a player feels a
    /// body he bumps and hears a man at arm's length (0: off). Match
    /// 0x6da44bbb at 662-677 s: two bots 0.8 m apart for 15 s, each mostly
    /// outside the other's 90 degrees, known to each other only as heard.
    /// GUESS: a long step past arm's length.
    pub(crate) touch_m: f32,
    /// Farther than this nothing is seen, metres.
    pub(crate) sight_m: f32,
    /// The same at the edge of the view; the range falls evenly from straight ahead to there. Equal to `sight_m`: as far to the sides
    /// as ahead.
    pub(crate) edge_m: f32,
    pub(crate) parts: Parts,
    /// The noticing delay, ms: near and far (it grows with distance up to
    /// `notice_far_m`), and the share of it left for an enemy who moves or
    /// fires.
    pub(crate) notice_near_ms: u32,
    pub(crate) notice_far_ms: u32,
    pub(crate) notice_far_m: f32,
    pub(crate) notice_moving: f32,
    /// How much longer a man takes to be noticed whom the map's leaves and grass hide half (`know::noticing`), seconds; nothing
    /// up to 30 % hidden, twice this at 70 %, four times at 85 % and six times for all of him. On top of the delay above, whatever
    /// the skill. 0: leaves hide nobody. In 480 live matches replayed, of the men who had just come into line and had not fired bots
    /// open fire within a second at 0.32, 0.17 and 0.15 of the rate at one in the open (50 to 70, 70 to 85, over 85 % hidden), people
    /// at 0.37, 0.20 and 0.09.
    pub(crate) leaves_s: f32,
    /// A shot heard from farther than this is a far one in the bench's counts, metres. No bot hears by it: a shot carries as far as
    /// its weapon does (`shots`).
    pub(crate) shot_m: f32,
    /// Hearing ranges, metres.
    pub(crate) sprint_m: f32,
    pub(crate) reload_m: f32,
    pub(crate) use_m: f32,
    /// Footsteps: an enemy walking upright (faster than `step_speed`, m/s,
    /// not crouched) is heard within this, metres (0: never; the view has
    /// no walking sound, only a sprint's). Audit issue 4: in match
    /// 0x4da3b51d a bot stood 1-4 m from an enemy for 8 s and knew him only
    /// by an old sound. GUESS: half the sprint's range; the client's
    /// footstep sound ranges are not read. Bench, tiers 9-10: enemies
    /// within reach engaged within 1 s rose 8.6 ± 2.5 points a seed.
    pub(crate) step_m: f32,
    pub(crate) step_speed: f32,
    /// Flat ranges or the game's ([`HearingRanges`], the default).
    pub(crate) ranges: HearingRanges,
    /// The length of the client's use ray the bots count with, metres: the
    /// container and zone stands, a take's reach, the belief about where a
    /// use's ray went. 2.0 is the client's compiled value; the
    /// client runs with 1.80 (the default; stock `startup.cfg` sets
    /// `usable_objects_detection_distance`, PROVEN: 0xAA2DF8 -> 0xA710D8, read
    /// by `base_player::detect_usable_object` 0x2D84C0). The bench's stand-in
    /// client uses the same value.
    pub(crate) use_ray_m: f32,
    /// How far a shot is heard whose weapon is not known.
    pub(crate) shots: ShotRanges,
    /// The sprint sound follows the body (H1a): only when the body moves at least this fast (m/s),
    /// so a body kept out of sprint by the client is heard as walking steps.
    pub(crate) sprint_body_mps: f32,
    /// A heard position's error per metre of distance.
    pub(crate) heard_error: f32,
    /// What one bot senses its teammates know this much later, ms.
    pub(crate) callout_ms: u32,
    /// An enemy not sensed for this long is a fading last known position.
    pub(crate) forget_ms: u32,
    /// A last known position is dropped after this, ms.
    pub(crate) drop_ms: u32,
    /// With the battery cheat off (`CheatTuning::batteries`): a battery,
    /// or a battery spawner's spot, is seen within this, metres, in the
    /// view and in a clear line; within `battery_near_m` (on the ground)
    /// at once. GUESS: a lying battery is small but lit.
    pub(crate) battery_sight_m: f32,
    pub(crate) battery_near_m: f32,
    /// Rays a think may cast at batteries and spawners (nearest first).
    pub(crate) battery_rays: u32,
    /// A battery the team knows is put right where it is seen lying
    /// farther than this from the spot known, metres (`sense_batteries`).
    pub(crate) battery_moved_m: f32,
    /// Timed batteries: a station's spawner seen this long ago is worth a
    /// look again, ms.
    pub(crate) spawner_recheck_ms: u32,
    /// A sight no look has tested goes on this long, ms on the information
    /// clock (`know::SIGHT_UNTESTED_MS`): the longest think gap and a tick.
    pub(crate) sight_untested_ms: u32,
    /// A sight whose look failed goes on this long, ms on the information
    /// clock, from that look (`know::SIGHT_GRACE_MS`): not below 150, the
    /// look gap and a tick. The human measurement, 250 (range 150 to
    /// 400); the bench runs 150, 250 and 400. It covers a late input's snap
    /// of a reckoned player (a lateness is about 0.45 of the ping; the
    /// relay discards one later than its reach, 225 to 425 ms). A flip from
    /// the model's error between world fixes (0.21 m median at 1 s, 0.55 m
    /// at 3 s, p99 2.5 to 4.6 m; a visible line read as blocked in 6 to 18 %
    /// of cases) is separate from lateness snaps, independent of ping, and
    /// belongs to grid's 17.4 reckoning: the grace does not cover it.
    pub(crate) sight_grace_ms: u32,
}

impl Default for SenseTuning {
    fn default() -> Self {
        let sight_m = 150.0;
        Self {
            view_deg: 90.0,
            touch_m: 2.0,
            sight_m,
            edge_m: sight_m,
            parts: Parts::default(),
            notice_near_ms: 200,
            notice_far_ms: 500,
            notice_far_m: 60.0,
            notice_moving: 0.7,
            leaves_s: 2.0,
            shot_m: 60.0,
            sprint_m: 15.0,
            reload_m: 10.0,
            use_m: 8.0,
            step_m: 8.0,
            step_speed: 1.5,
            ranges: HearingRanges::default(),
            use_ray_m: 1.8,
            shots: ShotRanges::default(),
            sprint_body_mps: 4.6,
            heard_error: 0.15,
            callout_ms: 1_000,
            forget_ms: 3_000,
            drop_ms: 20_000,
            battery_sight_m: 35.0,
            battery_near_m: 3.0,
            battery_rays: 3,
            battery_moved_m: 0.2,
            spawner_recheck_ms: 45_000,
            sight_untested_ms: crate::v026g::bots::know::SIGHT_UNTESTED_MS,
            sight_grace_ms: crate::v026g::bots::know::SIGHT_GRACE_MS,
        }
    }
}

/// The small cheats (`player_bots_behaviour.md` §2: "a bit, not too
/// much"). Never adaptive; never in the aim.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct CheatTuning {
    /// Every battery's state and place, not only the HUD's. Off by
    /// default (the owner's word, 2026-10-16: the all-knowing bots ran
    /// straight to the batteries): the fair battery knowledge instead
    /// (`player_bots_behaviour.md` §2.1).
    pub(crate) batteries: bool,
    /// A thief's place with this error, metres, this often, ms (0: off).
    pub(crate) thief_error_m: f32,
    pub(crate) thief_every_ms: u32,
    /// The nearest enemy with this error, this often, while none is
    /// sensed (0: off).
    pub(crate) radar_error_m: f32,
    pub(crate) radar_every_ms: u32,
    /// Hearing ranges times this.
    pub(crate) hearing: f32,
    /// The forgetting time instead of the sense's.
    pub(crate) forget_ms: u32,
    /// An enemy that is not the target and was seen at a test stays seen
    /// with no test, at the last tested place only (never his live one):
    /// what a player has of an enemy he saw a moment ago, in place of a
    /// look at every non-target at every tick. At most this long, ms on
    /// the information clock, and at most `SenseTuning::sight_untested_ms`
    /// (validated: not above 450); **450 by default**, `0` turns the hold off.
    /// It is the test that is the sampling interval, not a human's memory:
    /// a hold shorter than the longest think gap and a tick (450) blanks a
    /// visible enemy for the rest of the gap (250 did: the camper's
    /// visible-but-no-target time rose); the human release curve (250)
    /// belongs to the grace after a failed look. The target is always looked
    /// at, never held. The hold goes only until the bot's own next think and
    /// a tick, the test that comes next (`know::SightWindow::held_until`).
    pub(crate) sight_hold_ms: u32,
}

impl Default for CheatTuning {
    fn default() -> Self {
        Self {
            batteries: false,
            thief_error_m: 10.0,
            thief_every_ms: 3_000,
            radar_error_m: 15.0,
            radar_every_ms: 5_000,
            hearing: 1.25,
            forget_ms: 5_000,
            sight_hold_ms: 450,
        }
    }
}

impl Check for SenseTuning {
    /// The sense's ranges in order.
    fn check(&self) -> Result<(), String> {
        check(
            self.view_deg > 0.0 && self.view_deg <= 360.0,
            "sense.view_deg",
        )?;
        check(
            self.edge_m > 0.0 && self.edge_m <= self.sight_m,
            "sense.edge_m (at most sense.sight_m)",
        )?;
        check(
            self.notice_near_ms <= self.notice_far_ms,
            "sense.notice_*_ms",
        )?;
        check(
            (0.0..=LEAVES_S_MOST).contains(&self.leaves_s),
            "sense.leaves_s (0 to 4)",
        )?;
        check(self.sprint_body_mps > 0.0, "sense.sprint_body_mps")?;
        check(self.use_ray_m >= 0.1 && self.use_ray_m <= 5.0, "sense.use_ray_m")?;
        check(
            self.shots.unknown_m > 0.0,
            "sense.shots.unknown_m",
        )?;
        check(
            self.ranges.crouch_step_m > 0.0 && self.ranges.crouch_step_m <= self.step_m,
            "sense.ranges.crouch_step_m",
        )?;
        check(
            self.sight_grace_ms >= 150 && self.sight_untested_ms >= self.sight_grace_ms,
            "sense.sight_grace_ms (150 or more: the look gap and a tick) and sight_untested_ms",
        )?;
        Ok(())
    }
}

/// The sight windows against each other and the think cadence: nothing is
/// seen with no test longer than the longest think gap and a tick (450 ms
/// with the defaults, the approved cap), a grace is a human's (150 to 400
/// ms), and a hold is within the untested bound.
pub(super) fn validate_sight(
    sense: &SenseTuning,
    cheats: &CheatTuning,
    think: &super::ThinkTuning,
) -> Result<(), String> {
    check(
        sense.sight_untested_ms <= think.think_ms.1 + 50,
        "sense.sight_untested_ms: at most the longest think gap and a tick (450)",
    )?;
    check(
        sense.sight_grace_ms <= 400,
        "sense.sight_grace_ms: at most 400 (the humans' range)",
    )?;
    check(
        cheats.sight_hold_ms <= sense.sight_untested_ms,
        "cheats.sight_hold_ms: at most sense.sight_untested_ms",
    )?;
    Ok(())
}
