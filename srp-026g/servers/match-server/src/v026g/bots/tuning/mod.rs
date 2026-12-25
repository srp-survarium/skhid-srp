//! Every number the bots go by (`docs/notes/player_bots_research.md` B7):
//! typed structs, a default for each, and an optional JSON file
//! (`SRP_BOT_TUNING`) read when the server starts ([`LoadedTuning`]): a
//! file the server cannot use stops it at the start, with the reason, and
//! never falls back to the defaults. Before each match the file is read again,
//! with the admin page's changes over it ([`LiveTuning`]): one refused then keeps
//! the last good tuning. Unknown fields are
//! refused and the values checked ([`Tuning::validate`]); each trace line
//! names the tuning's hash ([`Tuning::hash`]), so a match can be replayed
//! with what it ran on.
//!
//! The defaults are the bots as the owner wants them played: every option that shipped is on in
//! `Tuning::default()` (the switch report names what is not, [`SwitchReport`]). The file is a JSON
//! merge patch (RFC 7386) over the defaults ([`Tuning::patched`]): it names only what it changes,
//! objects merge key by key, a list or a number replaces, so a play given with its numbers only keeps
//! its rank and considerations. A whole tuning dumped from the defaults is a patch that changes
//! nothing. `null` sets an optional field to none (the RFC would take the key out, which gives the
//! default back: not an off switch now that the defaults are on) and is refused for any other field.
//!
//! A feature owns its section: the struct, its `Default` and its limits are in its
//! area file, and `Tuning` only names it. Limits are parsed where a type can hold them
//! (`limits`: `Metres`, `Positive`, `Span`), so a bad file fails when it is read; the
//! older sections keep a [`Check`] each, listed in [`Tuning::validate`] (sorted).
//! The keys of a field that moved into a section are in `legacy`.

use std::collections::BTreeMap;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

use serde::Deserialize;
use serde::Serialize;

use super::curve::Consideration;
use super::kin::Kinematics;
use super::motor::Feel;
use super::objective::GapFull;
use super::objective::ModeRules;
use super::plays;
use super::plays::PlayKind;
use super::plays::Rank;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tuning {
    pub(super) kin: Kinematics,
    pub(super) feel: Feel,
    pub(super) sense: SenseTuning,
    pub(super) cheats: CheatTuning,
    pub(super) aim: AimTuning,
    pub(super) skill: SkillTuning,
    pub(super) mods: ModTuning,
    pub(super) think: ThinkTuning,
    pub(super) unstick: UnstickTuning,
    /// The bear-trap habit (`bots/traps.rs`).
    pub(super) traps: TrapTuning,
    pub(super) heal: HealTuning,
    pub(super) threat: ThreatTuning,
    pub(super) commit: CommitTuning,
    /// Stepping out of live grenades (`grenade_threat.rs`).
    pub(super) avoid: AvoidTuning,
    pub(super) perch: PerchTuning,
    /// Sprint on the calm stretches (`bots/pace.rs`).
    pub(super) pace: PaceTuning,
    pub grid: GridTuning,
    /// What counts as cover from a bullet (`mapdata`'s materials).
    pub(super) cover: CoverTuning,
    /// What gathers the team's bots (`plays/buddy.rs`, `plays/crossfire.rs`, the callouts).
    pub(super) spacing: SpacingTuning,
    pub(crate) hazard: HazardTuning,
    /// What smoke hides from the bots (`bots/smoke.rs`).
    pub(super) smoke: SmokeTuning,
    /// What the bots' kits are built with (`kit.rs`).
    pub kit: KitTuning,
    /// [A246, A266] The bench's calibration of each gun class's aim to a hit rate, which the admin page sets the skill-1
    /// factor by and shows the expected rates with ([`AimCalibration`]). Data only: nothing the bots do reads it.
    pub(super) calibration: AimCalibration,
    pub(super) personalities: Personalities,
    pub(super) plays: PlaysTuning,
    /// A281/A282: how a battery is taken from the floor (`take.rs`).
    pub(super) take: TakeTuning,
    /// A297: team tactics in Team Deathmatch (`tdm.rs`).
    pub(super) tdm: TdmTuning,
    /// Artifact Hunt's score and jobs (`hunt.rs`).
    pub(super) hunt: HuntTuning,
    /// How alarmed the men of a mission's group get, and by what (`alert.rs`).
    pub(super) alert: AlertTuning,
}

/// The bots' tier (`survarium::v026g::loadouts::BotTier`, from the
/// lobby's profiles: `loadouts::bot_of`).
pub(super) use survarium::v026g::loadouts::BotTier;

mod aim;
mod alert;
mod combat;
mod cover;
mod crews;
mod fire;
mod friendly_fire;
mod grid;
mod hazard;
mod heal;
mod hunt;
mod kit;
mod legacy;
mod limits;
mod live;
mod motion;
mod pace;
mod play;
mod report;
mod score;
mod sense;
mod smoke;
mod spacing;
mod take;
mod tdm;
mod team;
mod traps;
mod unstick;
mod worth;

use aim::AimCalibration;
pub(super) use aim::AimTuning;
#[cfg(test)]
pub(super) use aim::ClassAim;
use aim::ClassCalibration;
pub(super) use aim::SkillBracket;
pub(super) use aim::SkillTuning;
pub(super) use aim::Tactic;
pub(super) use aim::TacticRow;
#[cfg(test)]
pub(super) use aim::TierSkill;
use aim::TypeCalibration;
pub(in super::super) use alert::AlertTuning;
pub(super) use alert::BACK_WITHIN_S;
pub(super) use alert::BellTuning;
pub(super) use alert::EyesTuning;
pub(super) use alert::HearingTuning;
pub(in super::super) use alert::LevelTimes;
pub(super) use combat::CombatTuning;
pub(super) use cover::CoverRule;
pub(super) use cover::CoverTuning;
pub(super) use cover::Exposure;
use cover::Share;
#[cfg(test)]
pub(super) use cover::SpotCost;
pub(crate) use crews::CrewTunings;
#[cfg(test)]
pub(crate) use crews::FirstHas;
pub(super) use fire::FireTuning;
pub(super) use friendly_fire::FriendlyFireTuning;
#[cfg(test)]
use grid::GRID_FASTEST_LEVEL;
pub(super) use grid::GridTuning;
pub(super) use grid::PULL_HOLD_M;
pub use grid::fastest_level_warning;
pub(super) use hazard::HazardTuning;
pub(super) use heal::HealTuning;
pub(super) use heal::NeedWeights;
use hunt::HuntTuning;
pub(super) use hunt::Jobs;
pub(super) use hunt::JobsTable;
use kit::KitTuning;
pub(super) use limits::Metres;
pub(super) use limits::Positive;
pub(super) use limits::Span;
pub use live::LiveTuning;
pub(super) use pace::PaceTuning;
pub(super) use pace::Reserve;
pub(super) use play::PlayTuning;
use play::PlaysTuning;
pub(super) use sense::CheatTuning;
#[cfg(test)]
pub(super) use sense::HearingRanges;
pub(super) use sense::Parts;
pub(super) use sense::SenseTuning;
#[cfg(test)]
pub(super) use sense::ShotRanges;
pub(super) use smoke::AimPoint;
pub(super) use smoke::BestCover;
pub(super) use smoke::CloudWaiters;
pub(super) use smoke::MidLine;
pub(super) use smoke::NearShooter;
pub(super) use smoke::ShooterSpot;
pub(super) use smoke::SmokeTuning;
#[cfg(test)]
pub(super) use smoke::WaitForCloud;
pub(super) use spacing::LaneDrawTuning;
pub(super) use spacing::ObjectiveWayTuning;
use spacing::SpacingTuning;
pub(super) use take::Spend;
use take::TakeTuning;
pub(super) use take::TeamMemory;
pub(super) use take::ZoneErrand;
pub(super) use take::ZoneSpend;
pub(super) use take::ZoneTake;
pub(super) use tdm::GroupUp;
pub(super) use tdm::TdmStrikeTuning;
use tdm::TdmTuning;
pub(super) use team::AttackGate;
pub(super) use team::AvoidTuning;
pub(super) use team::Comeback;
use team::CommitTuning;
#[cfg(test)]
pub(super) use team::Concede;
pub(super) use team::GangRule;
pub(super) use team::ModTuning;
use team::PerchTuning;
pub(super) use team::Personalities;
pub(super) use team::Personality;
pub(super) use team::PushRule;
pub(super) use team::RaidApproach;
#[cfg(test)]
pub(super) use team::RaidRegroup;
#[cfg(test)]
pub(super) use team::RaidReplan;
pub(super) use team::SecondTaker;
#[cfg(test)]
pub(super) use team::SniperMemory;
use team::ThinkTuning;
pub(super) use team::ThreatTuning;
pub(super) use team::ThroughSmoke;
pub(super) use traps::CamperJob;
pub(super) use traps::KeepOff;
pub(super) use traps::LaneSource;
#[cfg(test)]
pub(super) use traps::PassTuning;
pub(super) use traps::PressClear;
pub(super) use traps::ReactTuning;
#[cfg(test)]
pub(super) use traps::SensedNear;
pub(super) use traps::TrapTuning;
pub(super) use unstick::DeadLinksTuning;
pub(super) use unstick::DropShut;
#[cfg(test)]
pub(super) use unstick::SUICIDE_AFTER_OWNER_MS;
pub(super) use unstick::UnstickTuning;
#[cfg(test)]
pub(super) use worth::WorthTuning;

/// `patch` merged into `target` as RFC 7386 merges, but for its `null`: an object merges key by key, a `null` is
/// put in as the key's value (the field's none), anything else replaces what is there. RFC 7386 takes a `null`'s
/// key out, and an absent key reads as the field's default: under a section that is none in the defaults, the
/// patch's object starts empty, so `{"threat":{"concede":{"lone_peek":null}}}` took `lone_peek` out and read its
/// default `Some` back (board 2026-11-01T04:15:20Z).
fn merge_patch(target: &mut serde_json::Value, patch: serde_json::Value) {
    let serde_json::Value::Object(patch) = patch else {
        *target = patch;
        return;
    };
    if !target.is_object() {
        *target = serde_json::Value::Object(serde_json::Map::new());
    }
    let target = target.as_object_mut().expect("made an object above");
    for (key, value) in patch {
        merge_patch(target.entry(key).or_insert(serde_json::Value::Null), value);
    }
}

/// `Ok` if `ok`, else the name of what is wrong.
fn check(ok: bool, what: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(what.to_owned()) }
}

/// A section's own limits, for what its types cannot hold: the first wrong value, by its name. A section
/// implements it in its area file and is listed once in [`Tuning::validate`].
pub(super) trait Check {
    fn check(&self) -> Result<(), String>;
}

impl Tuning {
    /// The body of the maps' grids ([`GridTuning::client_numbers`]).
    #[cfg(test)]
    pub(super) fn grid_body(&self) -> mapdata::Body {
        self.grid.body()
    }

    /// The tuning with every option that the defaults have on put back off (`all_off/`): the bots as they were
    /// before the owner's set shipped, except where the old value is wrong by the client or the game (the pitch unit, the
    /// use ray, the zones' pools: A223) or a cheat, information no player has (sight through smoke, the true health: A234),
    /// which keeps the default. The switch report is against it
    /// ([`Tuning::switch_report`]), the tests of what an option changes start from it, and its JSON is the bench's OFF arm.
    pub(super) fn all_off() -> Self {
        Self::parse(&all_off_patch()).expect("all_off/ is a valid patch")
    }

    /// The defaults with the changes of the patch in the file (see [`Tuning::patched`]).
    #[cfg(test)]
    pub(super) fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The defaults with the changes of the patch in `text` (see [`Tuning::patched`]).
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        let patch = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
        Self::patched(patch)
    }

    /// The defaults with the changes of a JSON merge patch (RFC 7386, [`Tuning::apply_patch`]), checked.
    pub(super) fn patched(patch: serde_json::Value) -> Result<Self, String> {
        let mut value = serde_json::to_value(Self::default()).map_err(|e| e.to_string())?;
        Self::apply_patch(&mut value, patch)?;
        Self::from_value(value)
    }

    /// `patch` merged into a tuning's JSON `value`: the old keys of a moved field read as their new ones, an object
    /// merges key by key, a list or a scalar replaces what is there, and a `null` sets the field to none, at any
    /// depth, under a section that is none in `value` too ([`merge_patch`]). The defaults are on, so a patch that
    /// switches an optional field off says `null`. A field that cannot be none, or a name the tuning does not
    /// have, refuses the `null` when the whole is read.
    pub(super) fn apply_patch(value: &mut serde_json::Value, mut patch: serde_json::Value) -> Result<(), String> {
        legacy::upgrade(&mut patch)?;
        merge_patch(value, patch);
        Ok(())
    }

    /// The tuning a file's JSON says (its old keys read as their new ones), checked.
    fn from_value(mut value: serde_json::Value) -> Result<Self, String> {
        legacy::upgrade(&mut value)?;
        let mut tuning: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        // A `plays` given names only the plays it changes.
        let mut plays = PlaysTuning::default();
        plays.extend(std::mem::take(&mut tuning.plays.0));
        tuning.plays = plays;
        tuning.validate()?;
        Ok(tuning)
    }

    /// The values' sanity, for what the types do not hold: the sections' [`Check`]s, sorted by section.
    pub(super) fn validate(&self) -> Result<(), String> {
        self.aim.check()?;
        self.alert.check()?;
        self.avoid.check()?;
        self.calibration.check()?;
        self.feel.check()?;
        self.grid.check()?;
        self.heal.check()?;
        self.hunt.check()?;
        self.personalities.check()?;
        self.plays.check()?;
        self.sense.check()?;
        self.skill.check()?;
        self.smoke.check()?;
        self.take.check()?;
        if let Some(draw) = self.spacing.lane_draw {
            draw.check()?;
        }
        self.spacing.objective_way.check()?;
        if let Some(regroup) = self.mods.raid_regroup {
            regroup.check()?;
        }
        if let Some(approach) = self.mods.raid_approach {
            approach.check()?;
        }
        if let Some(replan) = self.mods.raid_replan {
            replan.check()?;
        }
        if let Some(comeback) = self.mods.comeback {
            comeback.check()?;
        }
        if let Some(push) = self.mods.push {
            push.check()?;
        }
        self.tdm.check()?;
        self.think.check()?;
        self.traps.check()?;
        self.unstick.check()?;
        sense::validate_sight(&self.sense, &self.cheats, &self.think)?;
        Ok(())
    }

    /// Whether the maps' grids need their table of wall clearances (`mapdata::WalkGrid::wall_clearance`) for this tuning: the one
    /// place that says it, so a map loader derives it from the tuning in force and nothing can be set to disagree. The table costs
    /// 0.5-1.7 s of CPU a map, which a tuning without `think.wall_clear_corners` does not spend.
    /// [A333] The grid extras this tuning's worlds are finished with (`mapdata::GridExtras`): the tables it needs
    /// ([`Self::needs_wall_clearance`], [`Self::needs_open_sides`]) and the pull's hold when `grid.wall_clear_pull` is on.
    #[cfg(test)]
    pub(super) fn grid_extras(&self) -> mapdata::GridExtras {
        mapdata::GridExtras {
            wall_clearance: self.needs_wall_clearance(),
            open_sides: self.needs_open_sides(),
            pull_hold: None,
            pull_walk: true,
            walker_shapes: true,
        }
    }

    pub fn needs_wall_clearance(&self) -> bool {
        true
    }

    /// Always `None`: `Edge::ClientWalksOff` is removed and the kept controller handles edges.
    pub fn needs_open_sides(&self) -> Option<f32> {
        None
    }

    /// How far behind is fully behind in a match of `rules`, in the modes whose tuning says it.
    pub(super) fn gap_full(&self, rules: ModeRules) -> GapFull {
        GapFull {
            tickets: self.tdm.gap_full_tickets.map(Positive::get),
            rounds: rules.rounds_to_win().map(|to_win| self.hunt.gap_full_share.get() * f32::from(to_win)),
        }
    }

    /// The hash of the tuning as it runs (its JSON), for the traces.
    pub fn hash(&self) -> u32 {
        crc32fast::hash(serde_json::to_string(self).unwrap_or_default().as_bytes())
    }

    /// A play's number: the file's, else the play's default.
    pub(super) fn number(&self, number: plays::Num) -> f32 {
        self.plays.number(number)
    }
}

/// Where the server's tuning comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Source {
    /// `SRP_BOT_TUNING` is not set: [`Tuning::default`].
    Defaults,
    /// The patch file `SRP_BOT_TUNING` names, with the digest of the bytes that were read.
    File { path: PathBuf, sha: String },
}

/// The tuning a bot match runs on, and where it comes from. The server's is parsed when it starts: a file that is
/// there but cannot be used (unreadable, not JSON, a name or a value refused) is an error at the start, never the
/// defaults. Each match takes it from [`LiveTuning`], which reads the file again and adds the admin page's changes.
#[derive(Clone, Debug)]
pub struct LoadedTuning {
    source: Source,
    /// The digest of the admin page's changes over the source ([`LiveTuning`]), when there are any.
    changes: Option<String>,
    tuning: Arc<Tuning>,
}

impl Default for LoadedTuning {
    /// The defaults, as a server with no file runs.
    fn default() -> Self {
        Self { source: Source::Defaults, changes: None, tuning: Arc::new(Tuning::default()) }
    }
}

impl PartialEq for LoadedTuning {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source && self.changes == other.changes && self.tuning.hash() == other.tuning.hash()
    }
}

impl Eq for LoadedTuning {}

impl LoadedTuning {
    /// The file `SRP_BOT_TUNING` names (unset or empty: the defaults).
    pub fn from_env() -> Result<Self, String> {
        match std::env::var_os("SRP_BOT_TUNING").filter(|path| !path.is_empty()) {
            Some(path) => Self::from_file(path.as_ref()),
            None => Ok(Self::default()),
        }
    }

    /// The defaults with the changes of the patch file at `path`; the error says which file and what is wrong with it.
    pub(super) fn from_file(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("SRP_BOT_TUNING {}: {e}", path.display()))?;
        Self::from_bytes(path, &bytes)
    }

    /// The defaults with the changes of the patch `bytes`, read from the file at `path`.
    fn from_bytes(path: &Path, bytes: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(bytes).map_err(|e| format!("SRP_BOT_TUNING {}: not UTF-8: {e}", path.display()))?;
        let tuning = Tuning::parse(text).map_err(|e| format!("SRP_BOT_TUNING {}: {e}", path.display()))?;
        Ok(Self {
            source: Source::File { path: path.to_owned(), sha: super::switch_log::bytes_sha(bytes) },
            changes: None,
            tuning: Arc::new(tuning),
        })
    }

    pub fn tuning(&self) -> &Arc<Tuning> {
        &self.tuning
    }

    /// The file it was read from, and the digest of its bytes.
    fn file(&self) -> Option<(&Path, &str)> {
        match &self.source {
            Source::Defaults => None,
            Source::File { path, sha } => Some((path, sha)),
        }
    }

    /// The same source with the admin page's changes (their digest) made into `tuning`.
    fn changed(&self, changes: String, tuning: Tuning) -> Self {
        Self { source: self.source.clone(), changes: Some(changes), tuning: Arc::new(tuning) }
    }

    /// The tuning part of a match's data line: the file (with its digest) or `tuning=defaults`, and the digest of the
    /// admin page's changes when there are any.
    pub fn data_line(&self) -> String {
        let source = match &self.source {
            Source::Defaults => "tuning=defaults".to_owned(),
            Source::File { path, sha } => format!("tuning={} {sha}", path.display()),
        };
        match &self.changes {
            Some(sha) => format!("{source} admin={sha}"),
            None => source,
        }
    }
}

/// The all-off patch's sections, one file each (`all_off/<section>.json`), sorted: a PR that changes one section's OFF
/// values touches that section's file and its line here, and no other.
const ALL_OFF: &[(&str, &str)] = &[
    ("aim", include_str!("all_off/aim.json")),
    ("cheats", include_str!("all_off/cheats.json")),
    ("feel", include_str!("all_off/feel.json")),
    ("grid", include_str!("all_off/grid.json")),
    ("kit", include_str!("all_off/kit.json")),
    ("mods", include_str!("all_off/mods.json")),
    ("pace", include_str!("all_off/pace.json")),
    ("skill", include_str!("all_off/skill.json")),
    ("spacing", include_str!("all_off/spacing.json")),
    ("tdm", include_str!("all_off/tdm.json")),
    ("threat", include_str!("all_off/threat.json")),
    ("traps", include_str!("all_off/traps.json")),
    ("unstick", include_str!("all_off/unstick.json")),
];

/// The all-off patch (`all_off/`): one JSON object of its sections ([`Tuning::all_off`], the bench's OFF arm).
fn all_off_patch() -> String {
    let sections: Vec<String> = ALL_OFF.iter().map(|(name, json)| format!("\"{name}\": {json}")).collect();
    format!("{{{}}}", sections.join(","))
}

/// [A223] JSON pointers of the options the all-off patch never names (`all_off/`, its test).
/// Switches whose old value is wrong by the client or the game, read in the exe or the data or measured (A223, the
/// owner: "All that is wrong for sure shouldnt be returned even if we testing all-off"): the patch never names them, so
/// the all-off arm keeps the default. Each field's doc gives its proof. An old value that is only weaker (a habit, a
/// guard, less information) is no bug and stays in the patch. The switch report shows each with its value ([`Tuning::switch_report`]).
const KEPT_RIGHT: &[&str] = &[
    "/sense/use_ray_m",
];

/// [A234] JSON pointers the all-off patch never names either.
/// Switches whose old value is a cheat, information no player has (A234, the owner: "Yes, drop cheats"; the rule
/// "smarter, never cheaters"): the patch never names them either, so the all-off arm keeps the default.
const NO_CHEATS: &[&str] = &[
    "/sense/leaves_s",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The grids fly a fixed fastest bot level, the 1 % step revision 84's data gave (its fastest kit 1.1060, revision 83's
    /// 1.1047): the game data is in no key. A level outside the band is a WARNING, one inside is not.
    #[test]
    fn the_grids_fastest_level_is_a_constant_and_a_level_outside_its_band_warns() {
        let body = GridTuning::default().body();
        assert_eq!(body.fastest_walk_cap, mapdata::controller::jump::WALK_CAP_MS * 1.11);
        assert_eq!(GRID_FASTEST_LEVEL, 1.11);
        // The step's value as #3223 computed it from revision 84's level: the same f32.
        assert_eq!(((f64::from(1.106_f32) / 0.01 - 1e-4).ceil() * 0.01) as f32, GRID_FASTEST_LEVEL);
        for inside in [1.00, 1.1047, 1.1060, 1.11, 1.20] {
            let line = fastest_level_warning(inside).unwrap();
            assert!(line.starts_with(&format!("fastest bot movement level {inside:.4} ")) && !line.contains("WARNING"), "{line}");
        }
        for outside in [0.99, 1.21, 0.0] {
            let line = fastest_level_warning(outside).unwrap_err();
            assert!(line.starts_with("WARNING: ") && line.contains("OUTSIDE the band"), "{line}");
        }
    }

    #[test]
    fn the_defaults_are_valid_and_a_file_changes_only_what_it_names() {
        let defaults = Tuning::default();
        defaults.validate().unwrap();
        let dir = std::env::temp_dir().join(format!("srp-tuning-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bots.json");
        std::fs::write(&path, r#"{"sense":{"shot_m":70},"hazard":{"margin_m":1.5}}"#).unwrap();
        let tuning = Tuning::load(&path).unwrap();
        assert_eq!(tuning.sense.shot_m, 70.0);
        assert_eq!(tuning.sense.sprint_m, defaults.sense.sprint_m);
        assert_eq!(tuning.hazard.margin_m.get(), 1.5);
        assert_eq!(tuning.plays, defaults.plays);
        assert_ne!(tuning.hash(), defaults.hash());
        // The old key of a moved field still reads.
        std::fs::write(&path, r#"{"hazard_margin":1.5}"#).unwrap();
        assert_eq!(Tuning::load(&path).unwrap().hazard.margin_m.get(), 1.5);
        // Unknown fields and bad values are refused.
        std::fs::write(&path, r#"{"sense":{"shot_range":70}}"#).unwrap();
        assert!(Tuning::load(&path).is_err());
        std::fs::write(&path, r#"{"skill":{"kd_low":2,"kd_high":1}}"#).unwrap();
        assert!(Tuning::load(&path).is_err());
        std::fs::write(&path, r#"{"aim":{"wander_s":0}}"#).unwrap();
        assert!(Tuning::load(&path).is_err());
        std::fs::write(&path, r#"{"aim":{"combat":{"strafe_run_ms":[0,100]}}}"#).unwrap();
        assert!(Tuning::load(&path).is_err());
        // A value a type cannot hold is refused when it is read, whichever key names it.
        for bad in [
            r#"{"hazard":{"margin_m":-1}}"#,
            r#"{"hazard_margin":-1}"#,
            r#"{"feel":{"hop_every_s":0}}"#,
            r#"{"feel":{"hop_rise_m":[1,0.5]}}"#,
            r#"{"kit":{"frags":"sideways"}}"#,
        ] {
            std::fs::write(&path, bad).unwrap();
            assert!(Tuning::load(&path).is_err(), "{bad}");
        }
        // A section given in part keeps the rest of its defaults.
        std::fs::write(&path, r#"{"aim":{"combat":{"ads_near_m":12}}}"#).unwrap();
        let tuning = Tuning::load(&path).unwrap();
        assert_eq!(tuning.aim.combat.ads_near_m, 12.0);
        assert_eq!(
            tuning.aim.combat.strafe_run_ms,
            defaults.aim.combat.strafe_run_ms
        );
        assert_eq!(tuning.aim.burst_ms, defaults.aim.burst_ms);
    }

    /// A tuning file (the live server loads one) cannot make a sight outlast
    /// its test: nothing is seen with no test longer than the longest think
    /// gap and a tick (450 ms with the defaults), a hold is within that, and
    /// a grace is a human's (150 to 400 ms).
    #[test]
    fn the_sight_windows_are_capped_by_the_think_cadence() {
        let wrong = |change: fn(&mut Tuning)| {
            let mut tuning = Tuning::default();
            change(&mut tuning);
            tuning.validate()
        };
        // The defaults are at the caps, and a longer think gap moves them.
        let at_the_cap = Tuning::default();
        assert_eq!(at_the_cap.sense.sight_untested_ms, at_the_cap.think.think_ms.1 + 50);
        // The hold is on by default at the cap too (and so is the alias's).
        assert_eq!(at_the_cap.cheats.sight_hold_ms, at_the_cap.sense.sight_untested_ms);
        assert_eq!(crate::v026g::bots::know::SIGHT_HOLD_MS, at_the_cap.sense.sight_untested_ms);
        assert!(wrong(|t| t.sense.sight_untested_ms = 450).is_ok());
        assert!(wrong(|t| t.sense.sight_untested_ms = 451).is_err());
        assert!(
            wrong(|t| {
                t.think.think_ms = (200, 600);
                t.sense.sight_untested_ms = 650;
            })
            .is_ok()
        );
        let named = |why: Result<(), String>, name: &str| {
            assert!(why.unwrap_err().starts_with(name));
        };
        named(wrong(|t| t.sense.sight_untested_ms = 5_000), "sense.sight_untested_ms");
        named(wrong(|t| t.cheats.sight_hold_ms = 451), "cheats.sight_hold_ms");
        assert!(wrong(|t| t.cheats.sight_hold_ms = 0).is_ok());
        assert!(wrong(|t| t.cheats.sight_hold_ms = 450).is_ok());
        assert!(wrong(|t| t.sense.sight_grace_ms = 400).is_ok());
        named(wrong(|t| t.sense.sight_grace_ms = 401), "sense.sight_grace_ms");
        assert!(wrong(|t| t.sense.sight_grace_ms = 149).is_err());
        // From a file, as the live server loads it.
        let dir = std::env::temp_dir().join(format!("srp-sight-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bots.json");
        std::fs::write(&path, r#"{"sense":{"sight_untested_ms":5000}}"#).unwrap();
        assert!(Tuning::load(&path).is_err());
        std::fs::write(&path, r#"{"cheats":{"sight_hold_ms":600}}"#).unwrap();
        assert!(Tuning::load(&path).is_err());
        let fine = r#"{"sense":{"sight_grace_ms":150},"cheats":{"sight_hold_ms":250}}"#;
        std::fs::write(&path, fine).unwrap();
        assert!(Tuning::load(&path).is_ok());
    }

    /// RFC 7386's examples of the merge, but for a `null`: it stays as the key's value (the field's none), at any
    /// depth, where the RFC takes the key out.
    #[test]
    fn the_merge_is_rfc_7386_but_a_null_is_none() {
        let cases = [
            (r#"{"a":"b"}"#, r#"{"a":"c"}"#, r#"{"a":"c"}"#),
            (r#"{"a":"b"}"#, r#"{"b":"c"}"#, r#"{"a":"b","b":"c"}"#),
            (r#"{"a":"b"}"#, r#"{"a":null}"#, r#"{"a":null}"#),
            (r#"{"a":"b","b":"c"}"#, r#"{"a":null}"#, r#"{"a":null,"b":"c"}"#),
            (r#"{"a":["b"]}"#, r#"{"a":"c"}"#, r#"{"a":"c"}"#),
            (r#"{"a":"c"}"#, r#"{"a":["b"]}"#, r#"{"a":["b"]}"#),
            (r#"{"a":{"b":"c"}}"#, r#"{"a":{"b":"d","c":null}}"#, r#"{"a":{"b":"d","c":null}}"#),
            (r#"{"a":[{"b":"c"}]}"#, r#"{"a":[1]}"#, r#"{"a":[1]}"#),
            (r#"["a","b"]"#, r#"["c","d"]"#, r#"["c","d"]"#),
            (r#"{"a":"b"}"#, r#"["c"]"#, r#"["c"]"#),
            (r#"{"a":"foo"}"#, "null", "null"),
            (r#"{"a":"foo"}"#, r#""bar""#, r#""bar""#),
            (r#"{"e":null}"#, r#"{"a":1}"#, r#"{"e":null,"a":1}"#),
            (r#"[1,2]"#, r#"{"a":"b","c":null}"#, r#"{"a":"b","c":null}"#),
            ("{}", r#"{"a":{"bb":{"ccc":null}}}"#, r#"{"a":{"bb":{"ccc":null}}}"#),
            (r#"{"a":null}"#, r#"{"a":{"b":null,"c":1}}"#, r#"{"a":{"b":null,"c":1}}"#),
        ];
        for (target, patch, want) in cases {
            let mut value: serde_json::Value = serde_json::from_str(target).unwrap();
            merge_patch(&mut value, serde_json::from_str(patch).unwrap());
            assert_eq!(value, serde_json::from_str::<serde_json::Value>(want).unwrap(), "{target} + {patch}");
        }
    }

    /// The owner's options are the defaults: a server with no file runs on the all-ON set, and the
    /// numbers a play names are the ones its table says.
    #[test]
    fn the_defaults_are_the_options_the_owner_turned_on() {
        let on = Tuning::default();
        assert_eq!((on.traps.per_life, on.traps.cap_crew), (1, 4));
        assert_eq!(on.cheats.sight_hold_ms, 450);
        assert_eq!(on.unstick.progress_ms, Some(6_000));
        assert_eq!(on.unstick.suicide_after_ms, Some(SUICIDE_AFTER_OWNER_MS));
        // The switches that stay off, each for its recorded reason.
        assert!(!on.cheats.batteries);
        // A number a default tuning names is the table's own.
        for kind in PlayKind::ALL.iter() {
            for (name, value) in &on.plays[kind].numbers {
                let table = plays::num::named(*kind, name);
                assert_eq!(table.map(plays::Num::default_value), Some(*value), "{kind:?}.{name}");
            }
        }
    }

    /// The file is a merge patch: a play given with its numbers only keeps its rank and considerations, a whole
    /// tuning dumped from the defaults changes nothing, and `null` switches an optional field off.
    #[test]
    fn the_file_is_a_merge_patch_over_the_defaults() {
        let defaults = Tuning::default();
        let kept = Tuning::parse(r#"{"plays":{"roam":{"numbers":{"look_min_s":5}}}}"#).unwrap();
        assert_eq!(kept.number(plays::roam::n::LOOK_MIN_S), 5.0);
        assert_eq!(kept.plays[&PlayKind::Roam].rank, defaults.plays[&PlayKind::Roam].rank);
        assert_eq!(kept.plays[&PlayKind::Roam].considerations, defaults.plays[&PlayKind::Roam].considerations);
        assert_eq!(kept.plays[&PlayKind::Buddy], defaults.plays[&PlayKind::Buddy]);
        // The whole tuning as a patch, and an empty one, are the defaults.
        let dump = serde_json::to_string(&defaults).unwrap();
        assert_eq!(Tuning::parse(&dump).unwrap().hash(), defaults.hash());
        assert_eq!(Tuning::parse("{}").unwrap().hash(), defaults.hash());
        // `null` for an optional field that has a value switches it off, and the rest is the defaults.
        let off = Tuning::parse(
            r#"{"unstick":{"progress_ms":null,"blind_stop_ms":null,"suicide_after_ms":null}}"#,
        )
        .unwrap();
        assert_eq!(off.unstick.progress_ms, None);
        assert_eq!(off.unstick.blind_stop_ms, None);
        assert_eq!(off.unstick.suicide_after_ms, None);
        assert_eq!(off.unstick.drop_shut, defaults.unstick.drop_shut);
        // A section on in the defaults (`threat.concede`, A256): a field left out keeps the
        // default, a `null` for the section is none.
        assert_eq!(defaults.threat.concede, Some(Concede::default()));
        let fails = Tuning::parse(r#"{"threat":{"concede":{"fails":3}}}"#).unwrap();
        assert_eq!(fails.threat.concede, Some(Concede { fails: 3, ..Concede::default() }));
        assert_eq!(Tuning::parse(r#"{"threat":{"concede":null}}"#).unwrap().threat.concede, None);
        // The same through `apply_patch` over another base (the bench's way): over all-off too, where the section is none.
        let mut value = serde_json::to_value(Tuning::all_off()).unwrap();
        Tuning::apply_patch(&mut value, serde_json::json!({"threat": {"concede": {"fails": 3}}})).unwrap();
        let read = Tuning::from_value(value).unwrap();
        assert_eq!(read.threat.concede, Some(Concede { fails: 3, ..Concede::default() }));
        // A `null` for a field that cannot be none, or for a name the tuning does not have, is refused, whichever way
        // it is said.
        for bad in [
            r#"{"heal":{"start_need":null}}"#,
            r#"{"sense":null}"#,
            r#"{"plays":{"roam":null}}"#,
            r#"{"threat":{"concede":{"fails":null}}}"#,
            r#"{"threat":{"concede":{"no_such":null}}}"#,
            r#"{"smoke":{"no_such":null}}"#,
            r#"{"sense":{"shot_range":70}}"#,
            r#"[1]"#,
            "{not json",
        ] {
            assert!(Tuning::parse(bad).is_err(), "{bad}");
        }
    }

    /// A server never runs on settings other than the file it was told: a file that cannot be used is an error at
    /// the start with the file and the reason, and the defaults are for no file at all.
    #[test]
    fn a_tuning_file_the_server_cannot_use_is_an_error_not_the_defaults() {
        let dir = std::env::temp_dir().join(format!("srp-loaded-tuning-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bots.json");
        let loaded = |text: &str| {
            std::fs::write(&path, text).unwrap();
            LoadedTuning::from_file(&path)
        };
        let ok = loaded(r#"{"plays":{"roam":{"numbers":{"look_min_s":5}}}}"#).unwrap();
        assert_eq!(ok.tuning().number(plays::roam::n::LOOK_MIN_S), 5.0);
        assert!(ok.data_line().contains("bots.json sha256:"), "{}", ok.data_line());
        assert_ne!(ok, LoadedTuning::default());
        assert_eq!(loaded("{}").unwrap().tuning().hash(), LoadedTuning::default().tuning().hash());
        assert_eq!(LoadedTuning::default().data_line(), "tuning=defaults");
        // The first form of the old failure: a play with numbers only, in a file that is a full tuning but for that.
        assert!(loaded(r#"{"plays":{"roam":{"numbers":{"look_min_s":4}},"buddy":{"numbers":{"look_m":5}}}}"#).is_ok());
        for bad in ["", "{not json", r#"{"sense":{"no_such":1}}"#, r#"{"plays":{"roam":{"numbers":{"no_such":1}}}}"#, r#"{"sense":{"view_deg":0}}"#] {
            let why = loaded(bad).unwrap_err();
            assert!(why.starts_with("SRP_BOT_TUNING ") && why.contains("bots.json"), "{bad}: {why}");
        }
        let missing = LoadedTuning::from_file(&dir.join("absent.json")).unwrap_err();
        assert!(missing.contains("absent.json"), "{missing}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `all_off/` is the patch that puts every option the defaults have on back off (the bench's OFF arm,
    /// `SRP_BENCH_TUNING`): each of its values differs from the default it patches, so none is stale, the tuning it
    /// makes is a valid one with the options off, and it never brings back a value wrong by the game (`KEPT_RIGHT`) or a
    /// cheat (`NO_CHEATS`).
    #[test]
    fn the_all_off_patch_switches_off_what_the_defaults_have_on() {
        let patch: serde_json::Value = serde_json::from_str(&all_off_patch()).unwrap();
        let defaults = serde_json::to_value(Tuning::default()).unwrap();
        fn leaves<'a>(value: &'a serde_json::Value, at: String, out: &mut Vec<(String, &'a serde_json::Value)>) {
            match value {
                serde_json::Value::Object(map) => {
                    for (key, value) in map {
                        leaves(value, format!("{at}/{key}"), out);
                    }
                }
                other => out.push((at, other)),
            }
        }
        let mut changes = Vec::new();
        leaves(&patch, String::new(), &mut changes);
        assert!(changes.len() > 60, "{}", changes.len());
        for pointer in KEPT_RIGHT {
            assert!(defaults.pointer(pointer).is_some(), "{pointer} is no switch of the tuning");
            assert!(patch.pointer(pointer).is_none(), "{pointer}'s old value is wrong by the game: the all-off arm keeps the default");
        }
        for pointer in NO_CHEATS {
            assert!(defaults.pointer(pointer).is_some(), "{pointer} is no switch of the tuning");
            assert!(patch.pointer(pointer).is_none(), "{pointer}'s old value is information no player has: the all-off arm keeps the default");
        }
        // Switches that are off by default and already named in the patch, so that the change of their default to on cannot
        // leave them on in the all-off arm (A195 `cover.hold_exposure`). Once a default is on the entry is a real one: take it off here.
        const OFF_BY_DEFAULT: &[&str] = &[];
        for (pointer, off) in changes {
            if OFF_BY_DEFAULT.contains(&pointer.as_str()) {
                assert_eq!(defaults.pointer(&pointer), Some(off), "{pointer} is on by default now: take it off OFF_BY_DEFAULT");
                continue;
            }
            // A play's number that is not in the default tuning is read at its table's value, which is on.
            let on = defaults.pointer(&pointer).cloned().or_else(|| {
                let (play, name) = pointer.strip_prefix("/plays/")?.split_once("/numbers/")?;
                let kind: PlayKind = serde_json::from_value(play.into()).ok()?;
                plays::num::named(kind, name).map(|number| number.default_value().into())
            });
            assert!(on.as_ref().is_some_and(|on| on != off), "{pointer} is {on:?} by default, the patch says {off}");
        }
        let off = Tuning::patched(patch).unwrap();
        assert_eq!(off.grid.jump_cap_m.get(), 1.05);
        assert_eq!(off.unstick.progress_ms, None);
        let off = serde_json::to_value(off).unwrap();
        for pointer in KEPT_RIGHT.iter().chain(NO_CHEATS) {
            assert_eq!(off.pointer(pointer), defaults.pointer(pointer), "{pointer}");
        }
    }

    /// Every boolean the defaults have on is named by the all-off patch (`all_off/`), or kept by it on purpose: wrong
    /// by the game (`KEPT_RIGHT`), a cheat (`NO_CHEATS`), or one of `KEPT_ON` below with its reason. A switch added on by
    /// default and left out of the patch fails here, so the all-off arm cannot keep a new option on unnoticed (as it
    /// kept two grid switches until they were named, before S10c step 4 removed them).
    #[test]
    fn the_all_off_patch_names_every_switch_the_defaults_have_on() {
        const KEPT_ON: &[(&str, &str)] = &[
            ("/mods/aggression_gap/invert", "a curve's shape, not a switch"),
            ("/mods/aggression_time/invert", "a curve's shape, not a switch"),
            ("/mods/urgency_time/invert", "a curve's shape, not a switch"),
        ];
        let patch: serde_json::Value = serde_json::from_str(&all_off_patch()).unwrap();
        let defaults = serde_json::to_value(Tuning::default()).unwrap();
        fn on_bools(value: &serde_json::Value, at: String, out: &mut Vec<String>) {
            match value {
                serde_json::Value::Object(map) => {
                    for (key, value) in map {
                        on_bools(value, format!("{at}/{key}"), out);
                    }
                }
                serde_json::Value::Bool(true) => out.push(at),
                _ => {}
            }
        }
        let mut on = Vec::new();
        on_bools(&defaults, String::new(), &mut on);
        // S10c step 4 left 3 on by default (the mods' curve shapes): a switch added or removed changes this number with the
        // all-off patch.
        assert_eq!(on.len(), 3, "the switches on by default: {on:?}");
        let kept: Vec<&str> = KEPT_ON.iter().map(|(pointer, _)| *pointer).collect();
        let missing: Vec<&String> = on
            .iter()
            .filter(|p| patch.pointer(p).is_none())
            .filter(|p| ![KEPT_RIGHT, NO_CHEATS, kept.as_slice()].iter().any(|list| list.contains(&p.as_str())))
            .collect();
        assert!(missing.is_empty(), "on by default, not in all_off/ and not kept on purpose: {missing:?}");
        for pointer in kept {
            let on_by_default = defaults.pointer(pointer) == Some(&serde_json::Value::Bool(true));
            assert!(on_by_default, "{pointer} is no switch on by default: take it off KEPT_ON");
            assert!(patch.pointer(pointer).is_none(), "{pointer} is in the patch now: take it off KEPT_ON");
        }
    }

    /// [lane draw] The band is a cost ratio over 1, and a patch sets it alone: the bench's C arm,
    /// `{"spacing": {"lane_draw": {"band": 1.3}}}`, keeps the draw's other values.
    #[test]
    fn the_lane_draw_band_is_over_one_and_a_patch_sets_it_alone() {
        let mut tuning = Tuning::default();
        tuning.spacing.lane_draw = Some(LaneDrawTuning { band: Positive::of(1.0), ..LaneDrawTuning::default() });
        assert_eq!(tuning.validate().unwrap_err(), "spacing.lane_draw.band");
        let wider = Tuning::patched(serde_json::json!({"spacing": {"lane_draw": {"band": 1.3}}})).unwrap();
        let draw = wider.spacing.lane_draw.unwrap();
        assert_eq!(draw.band.get(), 1.3);
        assert_eq!(LaneDrawTuning { band: Positive::of(1.3), ..LaneDrawTuning::default() }, draw);
        assert!(wider.validate().is_ok());
    }

    /// A view may be less deep at its edge, never deeper: so no patch shortens the sight alone.
    #[test]
    fn a_view_deeper_at_its_edge_than_ahead_is_refused() {
        let refused = |sense: serde_json::Value| Tuning::patched(serde_json::json!({ "sense": sense })).err();
        assert_eq!(refused(serde_json::json!({ "edge_m": 15 })), None);
        assert_eq!(refused(serde_json::json!({ "sight_m": 70, "edge_m": 70, "parts": "chest_and_head" })), None);
        for wrong in [serde_json::json!({ "sight_m": 70 }), serde_json::json!({ "edge_m": 0 })] {
            assert_eq!(refused(wrong).as_deref(), Some("sense.edge_m (at most sense.sight_m)"));
        }
    }

    #[test]
    fn validate_names_the_first_wrong_value_in_the_order_of_the_sections() {
        let wrong = |change: fn(&mut Tuning)| {
            let mut tuning = Tuning::default();
            change(&mut tuning);
            tuning.validate().unwrap_err()
        };
        assert_eq!(wrong(|t| t.sense.view_deg = 0.0), "sense.view_deg");
        assert_eq!(wrong(|t| t.sense.notice_near_ms = t.sense.notice_far_ms + 1), "sense.notice_*_ms");
        assert_eq!(wrong(|t| t.sense.sprint_body_mps = 0.0), "sense.sprint_body_mps");
        assert_eq!(wrong(|t| t.sense.use_ray_m = 0.0), "sense.use_ray_m");
        assert_eq!(wrong(|t| t.sense.use_ray_m = 5.5), "sense.use_ray_m");
        assert_eq!(
            wrong(|t| t.sense.shots = ShotRanges { unknown_m: 0.0 }),
            "sense.shots.unknown_m"
        );
        assert_eq!(
            wrong(|t| t.sense.ranges = HearingRanges { crouch_step_m: t.sense.step_m + 1.0 }),
            "sense.ranges.crouch_step_m"
        );
        assert_eq!(wrong(|t| t.think.think_ms = (0, 5)), "think.think_ms");
        assert_eq!(wrong(|t| t.think.commander_ms = 10), "think.commander_ms");
        assert_eq!(wrong(|t| t.feel.off_walk_below_m = 0.1), "feel.off_walk_below_m");
        assert_eq!(wrong(|t| t.skill.start = t.skill.max + 1.0), "skill.start");
        assert_eq!(wrong(|t| t.skill.kd_low = 9.0), "skill.kd_*");
        assert_eq!(wrong(|t| t.skill.lone_kd_low = 9.0), "skill.lone_kd_*");
        assert_eq!(wrong(|t| t.skill.score.behind_gain = 2.0), "skill.score.behind_gain");
        assert_eq!(wrong(|t| t.aim.wander_s = 0.0), "aim.wander_s");
        assert_eq!(wrong(|t| t.aim.combat.strafe_run_ms = (0, 5)), "aim.combat.strafe_run_ms");
        assert_eq!(wrong(|t| t.aim.combat.recoil_pull = 2.0), "aim.combat.recoil_pull");
        assert_eq!(wrong(|t| t.personalities.clear()), "personalities: shares must sum to 1");
        // Several wrong at once: the first section in the sorted list says so.
        assert_eq!(
            wrong(|t| {
                t.aim.wander_s = 0.0;
                t.sense.view_deg = 0.0;
                t.personalities.clear();
            }),
            "aim.wander_s"
        );
        assert_eq!(
            wrong(|t| {
                t.aim.combat.recoil_pull = 2.0;
                t.aim.burst_ms = (9, 1);
                t.skill.kd_low = 9.0;
            }),
            "aim.burst_ms"
        );
    }
}
