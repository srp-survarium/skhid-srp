//! How far the others hear a player's steps and shots, from the game's sound files (the server's
//! game data carries their options: `resources_db::server::SOUND_OPTIONS`), as the exe plays a
//! sound by its distance (`docs/notes/footsteps.md`, "How far a step is heard";
//! `weapon-reverb-layers.md`):
//!
//! - the distance is the listener's to the sound, at least 1 m (`notify_listener2` 0x5C438);
//! - a composite sound plays each enabled layer whose window holds the distance (`min_distance` to
//!   `max_distance`, a nested composite's within its parent's; 0x63D60), a layer of a room
//!   (`sound_environment`) only in that room (exe patch 155);
//! - a layer's gain is its sound's `spl_preset` volume curve at the distance, clamped to 0..1
//!   (`calculate_hdr_audio_frame` 0x5C9F2; the curve as `curve_line_points` loads it, 0x62A80, and
//!   evaluates it, 0x25F30); the preset `default` has no curve: 2 / d past 2 m, 1 within (0x5C9F9;
//!   the raw_options loader sets the curve's flag for every other preset, 0x614C6);
//! - a voice plays only while its gain is above [`CUT`] (0x5CA87): a sound is heard as far as one of
//!   its layers plays. Clearly, it is heard as far as one is above [`CLEAR`].
//!
//! [`check`] reads the steps at start, so data without the files is refused there.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use binary_config_parser::tree::ConfigValue;

use super::dictionary::Dictionary;
use super::game_data::{self, GameData, GameDataError, GameFiles};
use super::match_msgs::static_info::MatchItem;
use super::weapon_kit;

/// The gain a voice must be above to play (0x5CA87): 0.01, −40 dB.
pub const CUT: f32 = 0.01;
/// The gain a sound is clearly heard above: 0.1, −20 dB, a tenth of its full strength. What the
/// lobby's weapon card and the site give a shot's reach by (2026-12-14): at the cut every
/// unsilenced gun is 215 m and every silenced one 200 m, where a silenced shot is already 26 dB
/// quieter at 50 m; at this level a silenced gun is 20 m, a shotgun or a bolt-action rifle 115 m,
/// any other gun 128 m. No level separates pistols from rifles: they play the same distant layers.
pub const CLEAR: f32 = 0.1;
/// The engine's least distance of a sound (0x5C438..0x5C4CA).
const LEAST_M: f32 = 1.0;
/// Where a sound is heard outdoors: the room exe patch 155 puts every point of a map without zones
/// in, and Rudnya's outdoors (`docs/notes/room-acoustics.md`). No step has a layer of it.
pub const OUTDOORS: &str = "rudnya_outdoor";

/// The resource types of a sound's name (`*_sound_type`, a weapon's `[type, name]`).
const SINGLE: i32 = 256;
const COMPOSITE: i32 = 257;
const COLLECTION: i32 = 258;

const PAIRS: &str = "game_materials/material.pairs";
const MATERIALS: &str = "game_materials/game.materials";
/// The ground the steps are heard on: the game's own default material.
const GROUND: &str = "default";

/// The load's least run of a tangent (0x9CBA48), and the evaluation's least segment.
const EPSILON: f32 = 1e-5;

/// What `curve_line_points` keeps of a key (0x62A80): its place, its value (`position` y less
/// `delta`: the sound code evaluates with both factors 0, 0x5C9DD), the slopes to its tangents, and
/// whether it is cubic (any `key_type` but 3).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Key {
    x: f32,
    y: f32,
    slope_in: f32,
    slope_out: f32,
    cubic: bool,
}

/// A preset's volume curve (`sounds/spl/<preset>.spl` `volume`).
#[derive(Clone, Debug, PartialEq)]
struct Curve(Vec<Key>);

impl Curve {
    /// The keys `key0`, `key1`, ... up to the first missing one, ordered by place.
    fn parse(table: &ConfigValue) -> Result<Self, String> {
        let point = |key: &ConfigValue, name: &str| match key.get(name) {
            Some(&ConfigValue::Float2(p)) => Ok(p),
            _ => Err(format!("a key without its {name}")),
        };
        let run = |run: f32| if run > EPSILON { run } else { EPSILON };
        let mut keys = Vec::new();
        while let Some(key) = table.get(&format!("key{}", keys.len())) {
            let [lx, ly] = point(key, "left_tangent")?;
            let [x, y] = point(key, "position")?;
            let [rx, ry] = point(key, "right_tangent")?;
            let delta = key.get("delta").and_then(ConfigValue::as_f32).unwrap_or(0.0);
            keys.push(Key {
                x,
                y: y - delta,
                slope_in: (y - ly) / run(x - lx),
                slope_out: (ry - y) / run(rx - x),
                cubic: key.get("key_type").and_then(ConfigValue::as_i32) != Some(3),
            });
        }
        keys.sort_by(|a, b| a.x.total_cmp(&b.x));
        Ok(Self(keys))
    }

    /// The value at `x` (0x25F30): the first key's before it, the last's after it, between two keys
    /// a line when both are linear, else the cubic of their values and slopes over the segment
    /// taken as 0..1 (the slopes not scaled by its width, 0x260BD..0x26136).
    fn at(&self, x: f32) -> f32 {
        let keys = &self.0;
        let (Some(first), Some(last)) = (keys.first(), keys.last()) else {
            return 0.0;
        };
        if keys.len() == 1 || x <= first.x {
            return first.y;
        }
        if x >= last.x {
            return last.y;
        }
        keys.windows(2)
            .find_map(|pair| {
                let (a, b) = (pair[0], pair[1]);
                let width = b.x - a.x;
                if a.x > x || x > b.x || width.abs() <= EPSILON {
                    return None;
                }
                let t = (x - a.x) / width;
                if !a.cubic && !b.cubic {
                    return Some((1.0 - t) * a.y + t * b.y);
                }
                let (t2, t3) = (t * t, t * t * t);
                Some(
                    (2.0 * t3 - 3.0 * t2 + 1.0) * a.y
                        + (t3 - 2.0 * t2 + t) * a.slope_out
                        + (3.0 * t2 - 2.0 * t3) * b.y
                        + (t3 - t2) * b.slope_in,
                )
            })
            .unwrap_or(0.0)
    }
}

/// How a sound's gain falls with its distance.
#[derive(Clone, Debug, PartialEq)]
enum Falloff {
    /// Its preset's volume curve.
    Curve(Curve),
    /// The preset `default`: 2 / d past 2 m.
    Inverse,
}

impl Falloff {
    /// The gain at `distance_m`, 0 to 1.
    fn gain(&self, distance_m: f32) -> f32 {
        let d = distance_m.max(LEAST_M);
        let gain = match self {
            Self::Curve(curve) => curve.at(d),
            Self::Inverse if d > 2.0 => 2.0 / d,
            Self::Inverse => 1.0,
        };
        gain.clamp(0.0, 1.0)
    }

    /// The farthest distance its gain is above `level`: infinite when its curve's last key is, 0
    /// when it never is.
    fn above_m(&self, level: f32) -> f32 {
        let Self::Curve(curve) = self else {
            return 2.0 / level;
        };
        let last = curve.0.last().map_or(LEAST_M, |k| k.x).max(LEAST_M);
        if self.gain(last) > level {
            return f32::INFINITY;
        }
        let mut d = last;
        while d >= 0.0 && self.gain(d) <= level {
            d -= 0.01;
        }
        d.max(0.0)
    }
}

/// A sound a layer may play, where and at what distances it plays.
#[derive(Clone, Debug, PartialEq)]
struct Layer {
    /// Its room (`sound_environment`); none: everywhere.
    room: Option<String>,
    from_m: f32,
    to_m: f32,
    falloff: Falloff,
}

impl Layer {
    fn plays_in(&self, room: &str) -> bool {
        self.room.as_deref().is_none_or(|r| r == room)
    }

    /// Its gain at `distance_m`: 0 out of its window.
    fn gain(&self, distance_m: f32) -> f32 {
        if distance_m < self.from_m || distance_m > self.to_m {
            return 0.0;
        }
        self.falloff.gain(distance_m)
    }

    /// The farthest distance its gain is above `level`, if any.
    fn reach_m(&self, level: f32) -> Option<f32> {
        let mut d = self.falloff.above_m(level).min(self.to_m);
        while d >= self.from_m {
            if self.falloff.gain(d) > level {
                return Some(d);
            }
            d -= 0.01;
        }
        None
    }
}

/// A sound as the others hear it: the layers it may play (a collection's every recording one).
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    layers: Vec<Layer>,
}

impl Sound {
    /// Its gain at `distance_m` in `room`: its loudest layer's there.
    pub fn gain(&self, distance_m: f32, room: &str) -> f32 {
        self.layers
            .iter()
            .filter(|l| l.plays_in(room))
            .map(|l| l.gain(distance_m))
            .fold(0.0, f32::max)
    }

    /// How far it is heard in `room` above the gain `level` ([`CUT`]: at all, the farthest
    /// distance one of its layers plays at; [`CLEAR`]: clearly): the farthest distance one of its
    /// layers is above it; 0 for a sound never so heard.
    pub fn reach_m(&self, room: &str, level: f32) -> f32 {
        self.layers
            .iter()
            .filter(|l| l.plays_in(room))
            .filter_map(|l| l.reach_m(level))
            .fold(0.0, f32::max)
    }
}

/// What is on a gun's muzzle when it fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Muzzle {
    /// Nothing, or its factory silencer.
    Own,
    /// A device in its muzzle slot: a factory silencer makes way for it.
    Device,
}

impl Muzzle {
    /// What a gun of a match has there, by the records its games are sent. Records that a game refuses hold no device.
    pub fn of(gun: &MatchItem) -> Self {
        let records: Vec<_> = gun.upgrades.iter().map(|upgrade| upgrade.record()).collect();
        let kit = weapon_kit::unpack(&records).unwrap_or_default();
        if kit.iter().any(|held| held.param == weapon_kit::MUZZLE_SLOT) { Self::Device } else { Self::Own }
    }
}

/// The composite sounds of the shot the others hear of the weapon whose config is `options`: those of its fire state's
/// third view (`states.fire.sounds.third_view`, `[257, name]` each; its other events are not the shot). A device on the
/// muzzle of a gun with a factory silencer (its config's `data/srp_muzzle_shot`) puts that table's `third_view` in the
/// first event's place, as the item cook does (`vostok::config::apply_muzzle_shot`; `docs/notes/attachments.md`,
/// "Factory muzzle sounds").
pub fn shot_composites(options: &ConfigValue, muzzle: Muzzle) -> Result<Vec<&str>, GameDataError> {
    let events = third_view(options);
    let mut names: Vec<&str> = events.iter().copied().filter_map(composite).collect();
    if let (Muzzle::Device, Some(shot)) = (muzzle, device_shot(options)) {
        let replaced = shot
            .get("third_view")
            .and_then(ConfigValue::as_str)
            .ok_or_else(|| GameDataError("data.srp_muzzle_shot without its third_view".into()))?;
        if events.first().copied().and_then(composite).is_none() {
            return Err(GameDataError("data.srp_muzzle_shot, and the first third-view event is not a composite".into()));
        }
        names[0] = replaced;
    }
    Ok(names)
}

/// The shot of a gun with a factory silencer once a muzzle device replaces it.
fn device_shot(options: &ConfigValue) -> Option<&ConfigValue> {
    options.get("data")?.get("srp_muzzle_shot")
}

/// The events of a weapon's fire state the others hear (`states.fire.sounds.third_view`).
fn third_view(options: &ConfigValue) -> Vec<&ConfigValue> {
    options
        .get("states")
        .and_then(|s| s.get("fire"))
        .and_then(|f| f.get("sounds"))
        .and_then(|s| s.get("third_view"))
        .map(ConfigValue::children)
        .unwrap_or_default()
}

/// The name of a sound event that is a composite (`[257, name]`).
fn composite(event: &ConfigValue) -> Option<&str> {
    match event.children()[..] {
        [kind, name] if kind.as_i32() == Some(COMPOSITE) => name.as_str(),
        _ => None,
    }
}

/// How far the others hear a sound outdoors ([`OUTDOORS`]), in whole metres.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    /// Clearly: above [`CLEAR`].
    pub clear_m: u16,
    /// At all: above the game's [`CUT`].
    pub heard_m: u16,
}

impl Reach {
    fn of(sound: &Sound) -> Result<Self, GameDataError> {
        let metres = |level: f32| {
            let reach = sound.reach_m(OUTDOORS, level);
            if !(reach > 0.0 && reach.is_finite()) {
                return Err(GameDataError(format!("a sound heard {reach} m away above {level}")));
            }
            Ok(reach.round() as u16)
        };
        Ok(Self { clear_m: metres(CLEAR)?, heard_m: metres(CUT)? })
    }
}

/// How far the others hear a weapon's shot ([`Reach`]): what the lobby's weapon card
/// ([`lobby_shot_reach`], clearly) and the site's weapon pages (both) show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShotReach {
    /// Its shot as its config has it: with nothing in its muzzle slot.
    pub own: Reach,
    /// With a muzzle device in place of its factory silencer ([`Reader::muzzle_shot`]); `None` for
    /// a gun whose shot no device changes.
    pub muzzle: Option<Reach>,
}

/// How far the others hear each weapon's shot ([`ShotReach`]) of `files`, by dict id: every item
/// of the dictionary whose config is a weapon's (`parameters.type` `wpn_...`, as
/// [`super::weapons::derive`] takes them).
pub fn shot_reaches<F: GameFiles>(files: &F) -> Result<BTreeMap<u16, ShotReach>, GameDataError> {
    let path = super::dictionary::PATH;
    let dictionary = files.file(path).ok_or_else(|| GameDataError(format!("no {path}")))?;
    let dictionary = Dictionary::parse(dictionary).map_err(|cause| GameDataError(format!("{path}: {}", cause.0)))?;
    let mut reader = Reader::new(files);
    let mut out = BTreeMap::new();
    for item in &dictionary.items {
        let path = item.cfg_name.as_str();
        let Some(config) = game_data::config(files, path)? else {
            continue;
        };
        let weapon = config
            .get("parameters")
            .and_then(|p| p.get("type"))
            .and_then(ConfigValue::as_str)
            .is_some_and(|kind| kind.starts_with("wpn_"));
        if weapon {
            let reach = reader.shot_reach(&config).map_err(|cause| GameDataError(format!("{path}: {}", cause.0)))?;
            out.insert(item.dict_id, reach);
        }
    }
    Ok(out)
}

/// The lobby's table of how far each weapon's shot is heard (`flash/lobby_menu/movie.json`,
/// `derived`; `srp-lobby-tables`): `ShotReach.tsv`, for every weapon ([`shot_reaches`]) its
/// `dict_id`, how far its shot is clearly heard, `clear` ([`ShotReach::own`]), and `muzzle`
/// ([`ShotReach::muzzle`], empty for none). The card shows them as they are (`WeaponDetails`).
pub fn lobby_shot_reach<F: GameFiles>(files: &F) -> Result<(&'static str, String), GameDataError> {
    let mut text = String::from("dict_id\tclear\tmuzzle\n");
    for (dict_id, reach) in shot_reaches(files)? {
        let muzzle = reach.muzzle.map_or_else(String::new, |m| m.clear_m.to_string());
        text.push_str(&format!("{dict_id}\t{}\t{muzzle}\n", reach.own.clear_m));
    }
    Ok(("ShotReach.tsv", text))
}

/// Reads sounds of the game's files, each preset once.
pub struct Reader<'a, F: GameFiles> {
    files: &'a F,
    presets: HashMap<String, Falloff>,
}

impl<'a, F: GameFiles> Reader<'a, F> {
    pub fn new(files: &'a F) -> Self {
        Self { files, presets: HashMap::new() }
    }

    fn config(&self, path: &str) -> Result<ConfigValue, GameDataError> {
        game_data::config(self.files, path)?.ok_or_else(|| GameDataError(format!("no {path}")))
    }

    /// The sound `name` of the resource type `kind`; a name of none is silence.
    fn sound(&mut self, kind: i32, name: &str) -> Result<Sound, GameDataError> {
        let mut layers = Vec::new();
        if !name.is_empty() {
            self.add(&mut layers, kind, name, None, (0.0, f32::INFINITY), 0)?;
        }
        Ok(Sound { layers })
    }

    /// The shot the others hear of the weapon whose config is `options`, with nothing in its muzzle slot
    /// ([`shot_composites`]).
    pub fn shot(&mut self, options: &ConfigValue) -> Result<Sound, GameDataError> {
        self.composites(&shot_composites(options, Muzzle::Own)?)
    }

    /// Its shot with a device in its muzzle slot; `None` for a gun whose shot no device changes.
    pub fn muzzle_shot(&mut self, options: &ConfigValue) -> Result<Option<Sound>, GameDataError> {
        if device_shot(options).is_none() {
            return Ok(None);
        }
        self.composites(&shot_composites(options, Muzzle::Device)?).map(Some)
    }

    /// The sound of the composites `names` played together.
    fn composites(&mut self, names: &[&str]) -> Result<Sound, GameDataError> {
        let mut layers = Vec::new();
        for name in names {
            self.add(&mut layers, COMPOSITE, name, None, (0.0, f32::INFINITY), 0)?;
        }
        Ok(Sound { layers })
    }

    /// How far the others hear the shot of the weapon whose config is `options` ([`ShotReach`]).
    pub fn shot_reach(&mut self, options: &ConfigValue) -> Result<ShotReach, GameDataError> {
        Ok(ShotReach {
            own: Reach::of(&self.shot(options)?)?,
            muzzle: self.muzzle_shot(options)?.as_ref().map(Reach::of).transpose()?,
        })
    }

    fn add(
        &mut self,
        layers: &mut Vec<Layer>,
        kind: i32,
        name: &str,
        room: Option<&str>,
        (from_m, to_m): (f32, f32),
        depth: usize,
    ) -> Result<(), GameDataError> {
        let at = |what: String| GameDataError(format!("the sound {name}: {what}"));
        if depth > 8 {
            return Err(at("composites nested too deep".into()));
        }
        match kind {
            COMPOSITE => {
                let config = self.config(&format!("sounds/composite/{name}.composite_sound"))?;
                let composite = config.req("composite_sound").map_err(|e| at(e.0))?;
                if composite.get("use_master_layer_index").and_then(ConfigValue::as_bool) == Some(true) {
                    return Err(at("its layers follow a master layer's gain, which this does not read".into()));
                }
                for item in composite.get("sound_items").map(ConfigValue::children).unwrap_or_default() {
                    if item.get("enabled").and_then(ConfigValue::as_bool) != Some(true) {
                        continue;
                    }
                    let number = |key: &str| item.get(key).and_then(ConfigValue::as_f32);
                    let window = (
                        from_m.max(number("min_distance").unwrap_or(0.0)),
                        to_m.min(number("max_distance").unwrap_or(f32::INFINITY)),
                    );
                    let own = item.get("sound_environment").and_then(ConfigValue::as_str).filter(|r| !r.is_empty());
                    let kind = item.get("resource_type").and_then(ConfigValue::as_i32).unwrap_or(SINGLE);
                    let file = item.str_at("filename").map_err(|e| at(e.0))?;
                    self.add(layers, kind, file, own.or(room), window, depth + 1)?;
                }
            }
            COLLECTION => {
                let config = self.config(&format!("sounds/collections/{name}.sound_collection"))?;
                let items = config
                    .get("collection")
                    .and_then(|c| c.get("sound_items"))
                    .map(ConfigValue::children)
                    .unwrap_or_default();
                for item in items {
                    let file = item.str_at("filename").map_err(|e| at(e.0))?;
                    self.add(layers, SINGLE, file, room, (from_m, to_m), depth + 1)?;
                }
            }
            SINGLE => layers.push(Layer {
                room: room.map(str::to_owned),
                from_m,
                to_m,
                falloff: self.falloff(name)?,
            }),
            other => return Err(at(format!("resource type {other}"))),
        }
        Ok(())
    }

    /// The falloff of the recording `name`: its raw_options' `spl_preset`.
    fn falloff(&mut self, name: &str) -> Result<Falloff, GameDataError> {
        let path = format!("sounds/single/{name}.raw_options");
        let options = self.config(&path)?;
        let preset = options
            .get("options")
            .and_then(|o| o.get("spl_preset"))
            .and_then(ConfigValue::as_str)
            .ok_or_else(|| GameDataError(format!("{path}: no options.spl_preset")))?;
        if preset == "default" {
            return Ok(Falloff::Inverse);
        }
        if let Some(falloff) = self.presets.get(preset) {
            return Ok(falloff.clone());
        }
        let path = format!("sounds/spl/{preset}.spl");
        let spl = self.config(&path)?;
        let volume = spl.req("volume").map_err(|e| GameDataError(format!("{path}: {}", e.0)))?;
        let curve = Curve::parse(volume).map_err(|why| GameDataError(format!("{path}: {why}")))?;
        let falloff = Falloff::Curve(curve);
        self.presets.insert(preset.to_owned(), falloff.clone());
        Ok(falloff)
    }

    /// The steps the others hear of each gait on the default ground: its pair's
    /// `collision_sound`.
    fn steps(&mut self) -> Result<Vec<(Gait, Sound)>, GameDataError> {
        let materials = self.config(MATERIALS)?;
        let id = |name: &str| {
            materials
                .get("materials")
                .map(ConfigValue::children)
                .unwrap_or_default()
                .into_iter()
                .find(|m| m.get("name").and_then(ConfigValue::as_str) == Some(name))
                .and_then(|m| m.get("id").and_then(ConfigValue::as_i32))
                .ok_or_else(|| GameDataError(format!("{MATERIALS}: no material {name}")))
        };
        let ground = id(GROUND)?;
        let pairs = self.config(PAIRS)?;
        let pairs = pairs.get("pairs").map(ConfigValue::children).unwrap_or_default();
        let mut steps = Vec::new();
        for gait in Gait::ALL {
            let foot = id(gait.material())?;
            let pair = pairs
                .iter()
                .find(|p| {
                    let mut ids = [p.get("mtrl_1_id"), p.get("mtrl_2_id")].map(|v| v.and_then(ConfigValue::as_i32));
                    ids.sort_unstable();
                    let mut want = [Some(foot), Some(ground)];
                    want.sort_unstable();
                    ids == want
                })
                .ok_or_else(|| GameDataError(format!("{PAIRS}: no pair of {} and {GROUND}", gait.material())))?;
            let kind = pair.get("collision_sound_type").and_then(ConfigValue::as_i32).unwrap_or(SINGLE);
            let name = pair.get("collision_sound").and_then(ConfigValue::as_str).unwrap_or("");
            steps.push((gait, self.sound(kind, name)?));
        }
        Ok(steps)
    }
}

/// A walker's gait, by the foot material the game steps with (`material.pairs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gait {
    Walk,
    Sprint,
    Crouch,
}

impl Gait {
    pub const ALL: [Self; 3] = [Self::Walk, Self::Sprint, Self::Crouch];

    /// Its foot material as the others hear it (`footsteps.md`, step-sounds-1).
    fn material(self) -> &'static str {
        match self {
            Self::Walk => "actor",
            Self::Sprint => "actor_sprint",
            Self::Crouch => "actor_crouch",
        }
    }
}

static STEPS: OnceLock<Vec<(Gait, Sound)>> = OnceLock::new();

/// The steps of each gait on the default ground, of the server's game data.
pub fn steps() -> &'static [(Gait, Sound)] {
    STEPS.get_or_init(|| Reader::new(game_data::shared()).steps().expect("the steps' sounds read"))
}

static SHOTS: OnceLock<BTreeMap<u16, ShotReach>> = OnceLock::new();

/// How far the others hear the shot of the weapon `dict_id` of the server's game data
/// ([`shot_reaches`]); `None` for an item that is not a weapon.
pub fn shot_reach(dict_id: u16) -> Option<ShotReach> {
    SHOTS.get_or_init(|| shot_reaches(game_data::shared()).expect("the weapons' shots read")).get(&dict_id).copied()
}

/// The game data's load (`game_data::init`): the steps and the weapons' shots read ([`steps`]'s,
/// [`shot_reach`]'s), so data without the sound files is refused at the start.
pub(super) fn check(data: &GameData) -> Result<(), GameDataError> {
    let steps = Reader::new(data).steps()?;
    STEPS.get_or_init(|| steps);
    let shots = shot_reaches(data)?;
    SHOTS.get_or_init(|| shots);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(x: f32, y: f32, slope_in: f32, slope_out: f32, cubic: bool) -> Key {
        Key { x, y, slope_in, slope_out, cubic }
    }

    fn layer(room: Option<&str>, to_m: f32, falloff: Falloff) -> Layer {
        Layer { room: room.map(str::to_owned), from_m: 0.0, to_m, falloff }
    }

    #[test]
    fn a_curve_is_flat_outside_its_keys_and_a_line_between_linear_ones() {
        let curve = Curve(vec![key(1.0, 1.0, 0.0, 0.0, false), key(11.0, 0.0, 0.0, 0.0, false)]);
        assert_eq!(curve.at(0.0), 1.0);
        assert_eq!(curve.at(6.0), 0.5);
        assert_eq!(curve.at(20.0), 0.0);
    }

    #[test]
    fn a_cubic_segment_takes_the_slopes_unscaled() {
        let curve = Curve(vec![key(0.0, 1.0, 0.0, -0.5, true), key(10.0, 0.0, -0.25, 0.0, true)]);
        let t: f32 = 0.5;
        let expected = (2.0 * t.powi(3) - 3.0 * t * t + 1.0)
            + (t.powi(3) - 2.0 * t * t + t) * -0.5
            + (t.powi(3) - t * t) * -0.25;
        assert!((curve.at(5.0) - expected).abs() < 1e-6);
    }

    #[test]
    fn the_preset_default_falls_as_two_over_the_distance() {
        assert_eq!(Falloff::Inverse.gain(0.5), 1.0);
        assert_eq!(Falloff::Inverse.gain(4.0), 0.5);
        assert!((layer(None, f32::INFINITY, Falloff::Inverse).reach_m(CUT).unwrap() - 200.0).abs() < 0.02);
    }

    #[test]
    fn a_layer_is_heard_to_its_window_or_where_its_gain_falls_to_the_cut() {
        let line = Falloff::Curve(Curve(vec![key(0.0, 1.0, 0.0, 0.0, false), key(100.0, 0.0, 0.0, 0.0, false)]));
        assert_eq!(layer(None, 35.0, line.clone()).reach_m(CUT), Some(35.0));
        assert!((layer(None, f32::INFINITY, line).reach_m(CUT).unwrap() - 99.0).abs() < 0.02);
    }

    #[test]
    fn a_rooms_layer_plays_only_in_its_room() {
        let flat = Falloff::Curve(Curve(vec![key(0.0, 1.0, 0.0, 0.0, false)]));
        let sound = Sound { layers: vec![layer(None, 10.0, flat.clone()), layer(Some("school_hall"), 40.0, flat)] };
        assert_eq!(sound.reach_m(OUTDOORS, CUT), 10.0);
        assert_eq!(sound.reach_m("school_hall", CUT), 40.0);
        assert_eq!(sound.gain(20.0, OUTDOORS), 0.0);
    }

    /// The test data's steps are 0.26g's own: walking on the `steps` preset (silent from 17 m, its
    /// gain at the cut at 15.3 m), and no crouching step on the default ground.
    #[test]
    fn the_test_datas_steps_are_the_stock_ones() {
        let reach = |gait| steps().iter().find(|(g, _)| *g == gait).unwrap().1.reach_m(OUTDOORS, CUT);
        assert!((reach(Gait::Walk) - 15.3).abs() < 0.1, "{}", reach(Gait::Walk));
        assert_eq!(reach(Gait::Crouch), 0.0);
    }
}
