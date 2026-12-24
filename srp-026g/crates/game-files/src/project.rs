// SPDX-License-Identifier: GPL-3.0-or-later
//! A map's project: `projects/<level>/<variant>/client_project`.
//!
//! What stands where, and what the match's rules are set up from. Positions are the file's.

use crate::Path;
use crate::ambient_lights::AmbientLight;
use crate::config::{Fields, Text, Value, parse, within};
use crate::decals::Decal;
use crate::fault::{Fault, ParseError, Parsed, Wrong};
use crate::lamps::{Lamps, Placed};
use crate::names::{Asked, SkinnedName, StillName};
use crate::probes::Probe;
use crate::space::{Angles, Corners, Map, Milliseconds, Own, Placement, Point, Seconds};
use crate::stations::{Station, Waiting};
use crate::weather::{LitAs, V011, Weather};

#[derive(Clone, Debug, PartialEq)]
pub struct Project<'bytes> {
    pub name: Text<'bytes>,
    /// By [`StillId`]. The baked shade and the breakable lamps name a placed model by the same number.
    pub stills: Vec<Still<'bytes>>,
    /// By [`ModeStillId`]: models that a mode of play puts up and takes away by their names. Only a [`Station`] has any
    /// ([`Shows`](crate::stations::Shows)), so one that no station names is never seen.
    pub mode_stills: Vec<ModeStill<'bytes>>,
    pub solids: Vec<Solid>,
    pub mode_solids: Vec<ModeSolid<'bytes>>,
    /// By [`ObjectId`].
    pub objects: Vec<Object<'bytes>>,
    /// What can be broken, and what is seen of it before and after. A map without the table has none.
    pub lamps: Lamps<'bytes>,
    /// The corners the drawn map (the picture in the interface) covers; some maps have none.
    pub drawn_map: Option<Corners<Map>>,
    pub look: Look,
    pub rules: Rules<'bytes>,
}

/// Whose programs draw a map's light, sky, fog and last picture. Our own patches brought those of older builds with the
/// maps taken from them, and a project names them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    V026g,
    V011(V011),
    V021d,
}

/// A place in [`Project::stills`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StillId(pub u32);

/// A place in [`Project::mode_stills`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ModeStillId(pub u32);

/// A place in [`Project::objects`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId(pub u32);

#[derive(Clone, Debug, PartialEq)]
pub struct Still<'bytes> {
    /// `visual_name` where there is one, else `lib_name` (0x22C611..0x22C640). Only the first names a set of materials.
    pub model: Asked<StillName<'bytes>>,
    pub place: Placement<Map>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModeStill<'bytes> {
    pub name: Text<'bytes>,
    pub model: Asked<StillName<'bytes>>,
    pub place: Placement<Map>,
}

/// A placed collision mesh, or walker's mesh, of a model.
#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    /// A folder of the archive: `models/<name>.model/collision`, `hq_collision` or `walker_collision`.
    pub shape: Path,
    pub place: Placement<Map>,
    /// The bits it is, and the bits it meets.
    pub group: i32,
    pub mask: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModeSolid<'bytes> {
    pub name: Text<'bytes>,
    pub solid: Solid,
}

/// An object of `client_objects`. One without fields is a kind this crate knows and does not read.
#[derive(Clone, Debug, PartialEq)]
pub struct Object<'bytes> {
    /// What other objects call it. Two may share one.
    pub name: Text<'bytes>,
    pub place: Placement<Map>,
    pub stands: Stands,
    pub kind: Kind<'bytes>,
}

/// When an object is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    Always,
    /// `is_temporary`, which the game reads of lights, particles, sounds, wires and things that move: while a
    /// [`Station`] that names it is in play. The map's own start leaves it out (0x285587).
    WithItsStation,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind<'bytes> {
    /// A thing that plays an animation where it stands.
    Moving(Moving<'bytes>),
    /// Shapes other objects name as the space they work in.
    Space(Vec<Shape>),
    Damage(Damage<'bytes>),
    Resupply(Resupply<'bytes>),
    Protection(Protection<'bytes>),
    Anomaly(Box<Anomaly<'bytes>>),
    ArtefactContainer(ArtefactContainer<'bytes>),
    SpawnBox(SpawnBox<'bytes>),

    /// One that is not `on` gives no light, and nothing switches it on (0x1B7210 leaves it out of every frame).
    AmbientLight {
        on: bool,
        light: AmbientLight,
    },
    Decal(Decal<'bytes>),
    Environment(Box<Weather<'bytes>>),
    EnvironmentProbe(Probe<'bytes>),
    Light,
    LpvOccluder,
    ObjectSound,
    Particle,
    Track,
    Vegetation,
    VolumeFog,
    WireSet,
    /// Kinds the game loads (0x22CFB3, 0x22D014, 0x22D42F, 0x22D57A, 0x22D8FA) and no map has.
    SkyAmbientOcclusion,
    AmbientVolume,
    VolumetricSound,
    HumanNpc,
    Ladder,
}

/// `skeleton_visual`.
#[derive(Clone, Debug, PartialEq)]
pub struct Moving<'bytes> {
    /// Without `.skinned_model`, as the file has it.
    pub model: SkinnedName<'bytes>,
    pub animation: Text<'bytes>,
    pub plays: Plays,
    /// The animation's own scale moves it too.
    pub scales: bool,
    pub offset: Option<Placement<Own>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plays {
    Once,
    Cyclic,
}

/// A part of a `collision_geometry`, in the geometry's own frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub solid: Primitive,
    pub place: Placement<Own>,
}

/// The unit solids a [`Shape`] scales.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Primitive {
    Sphere,
    Box,
    Cylinder,
}

/// The names of the [`Kind::Space`] objects a zone works in.
pub type Spaces<'bytes> = Vec<Text<'bytes>>;

/// `damage_zone`.
#[derive(Clone, Debug, PartialEq)]
pub struct Damage<'bytes> {
    pub spaces: Spaces<'bytes>,
    pub kind: DamageKind,
    /// Of a health of 1. A zone that only shows or sounds has 0.
    pub most: f32,
    pub most_armour_pierced: f32,
    pub every: Milliseconds,
    pub hits: Hits,
    /// The parts of the body it hits.
    pub parts: Vec<Text<'bytes>>,
    /// The share of [`Self::most`] by the distance from the middle (0) to the edge (1), as (distance, share).
    pub by_distance: Vec<[f32; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageKind {
    Toxic,
    Shock,
    Fire,
    Radiation,
    Blunt,
    Explosive,
}

/// How a damage zone counts (0x319AF0, 0x31A410).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hits {
    /// A share of the whole each tick, the whole in one interval.
    Steadily,
    /// The whole at once, at most once an interval.
    AtOnce,
}

/// `resupply_zone`.
#[derive(Clone, Debug, PartialEq)]
pub struct Resupply<'bytes> {
    pub spaces: Spaces<'bytes>,
    pub team: i32,
    pub takes: Milliseconds,
}

/// `effect_zone`: a team's bodies in it cannot be hurt.
#[derive(Clone, Debug, PartialEq)]
pub struct Protection<'bytes> {
    pub spaces: Spaces<'bytes>,
    pub team: i32,
    pub lasts: Milliseconds,
    pub fades: Milliseconds,
}

/// `artefact_container`.
#[derive(Clone, Debug, PartialEq)]
pub struct ArtefactContainer<'bytes> {
    pub spaces: Spaces<'bytes>,
    pub search: Seconds,
    pub cooldown: Seconds,
}

/// `victory_items_spawn_box`: the two spawners in a station's box, and the box's model, by name.
#[derive(Clone, Debug, PartialEq)]
pub struct SpawnBox<'bytes> {
    pub spawners: [Text<'bytes>; 2],
    pub visual: Text<'bytes>,
}

/// `generic_anomaly_core`.
#[derive(Clone, Debug, PartialEq)]
pub struct Anomaly<'bytes> {
    /// What feeds its energy; `None` where that is switched off.
    pub energy: Option<Energy>,
    pub artefacts: Artefacts<'bytes>,
    pub states: Vec<AnomalyState<'bytes>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Energy {
    pub initial: f32,
    pub decrease_speed: f32,
    pub maximum: f32,
    pub on_walk: f32,
    pub on_run: f32,
    pub on_sprint: f32,
    pub on_jump: f32,
    pub on_shot: f32,
    pub on_explosion: f32,
    pub on_character_hit: f32,
    pub on_character_kill: f32,
    pub on_container_used: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Artefacts<'bytes> {
    /// `artefacts_enabled`. The rest is there and is used by our server's modes in either case.
    pub enabled: bool,
    pub first_after: Seconds,
    pub again_after: Seconds,
    pub variation: Seconds,
    pub chance: f32,
    pub at_once: i32,
    pub pool: Vec<Pooled>,
    /// Names of [`Kind::ArtefactContainer`] objects.
    pub containers: Vec<Text<'bytes>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pooled {
    /// The item's number in the game's dictionary.
    pub item: i32,
    pub count: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AnomalyState<'bytes> {
    pub enabled: bool,
    pub threshold: f32,
    pub lasts: Seconds,
    pub energy_on_exit: f32,
    pub priority: i32,
    pub begins_on_shot: bool,
    pub begins_on_zone: bool,
    pub groups: Vec<ZoneGroup<'bytes>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ZoneGroup<'bytes> {
    pub enabled: bool,
    pub keeps_all_active: bool,
    pub in_order: bool,
    pub active_from: Seconds,
    pub active_to: Seconds,
    pub most_charged: i32,
    pub recharge: Seconds,
    /// Names of the damage zones it switches.
    pub zones: Vec<Text<'bytes>>,
}

/// `server_objects`: what the modes of play are set up from. A lobby has none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rules<'bytes> {
    pub respawns: Vec<Respawn<'bytes>>,
    pub containers: Vec<ItemContainer<'bytes>>,
    pub spawners: Vec<ItemSpawner<'bytes>>,
    pub stations: Vec<Station<'bytes>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Respawn<'bytes> {
    pub place: Placement<Map>,
    pub layer: Text<'bytes>,
    pub team: i32,
    pub priority: i32,
    pub number: i32,
}

/// `victory_items_containers`: where a team brings the batteries.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemContainer<'bytes> {
    pub place: Placement<Map>,
    pub layer: Text<'bytes>,
    pub spaces: Spaces<'bytes>,
    pub team: i32,
    pub number: i32,
}

/// `victory_item_spawners`: where a battery can lie.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemSpawner<'bytes> {
    pub name: Text<'bytes>,
    pub place: Placement<Map>,
    pub layer: Text<'bytes>,
    /// Where the battery itself lies, in the map's frame too.
    pub item: (Point<Map>, Angles),
}

/// Keys of every object that say nothing about it: the editor's own, its library and its folder.
const OF_THE_EDITOR: &[&str] = &["lib_guid", "lib_name", "name", "pivot", "tool_name", "type"];

impl<'bytes> Project<'bytes> {
    pub fn parse(path: &Path, bytes: &'bytes [u8]) -> Result<Self, ParseError> {
        parse(path, bytes, |fields| {
            fields.unused(UNUSED);
            fields.unused(OURS);
            let stills = fields.tables("render_visuals", Still::parse)?;
            let lit = lit(fields)?;
            let objects = fields.tables("client_objects", |fields| Object::parse(fields, lit))?;
            let mut placed = Placed::new(stills.len(), &objects);
            let lamps = fields
                .table_if_there("srp_lamps", |fields| Lamps::parse(fields, &mut placed))?
                .unwrap_or_default();
            let mode_stills = fields.tables("temporary_render_visuals", |fields| {
                Ok(ModeStill {
                    name: fields.text("render_name")?,
                    model: Asked::still(fields.text("lib_name")?)
                        .map_err(|wrong| wrong.under("lib_name"))?,
                    place: Placement::parse(fields)?,
                })
            })?;
            let mut waiting = Waiting::new(&mode_stills, &objects);
            let rules = fields
                .table_if_there("server_objects", |fields| {
                    Rules::parse(fields, &mut waiting)
                })?
                .unwrap_or_default();
            Ok(Self {
                name: fields.text("project_name")?,
                stills,
                mode_stills,
                solids: fields.tables("collision_objects", Solid::parse)?,
                mode_solids: fields.tables("temporary_collision_objects", |fields| {
                    // 0x22C58F.
                    if fields.has("same_walker_collision") {
                        fields.always("same_walker_collision", |flag| {
                            matches!(flag, Value::Flag(true))
                        })?;
                    }
                    Ok(ModeSolid {
                        name: fields.text("name")?,
                        solid: Solid::parse(fields)?,
                    })
                })?,
                objects,
                lamps,
                drawn_map: match (
                    fields.three_if_there("levelmap_min")?,
                    fields.three_if_there("levelmap_max")?,
                ) {
                    (Some(min), Some(max)) => Some(Corners {
                        min: Point::new(min),
                        max: Point::new(max),
                    }),
                    (None, None) => None,
                    (min, _) => {
                        let key = if min.is_none() {
                            "levelmap_min"
                        } else {
                            "levelmap_max"
                        };
                        return Err(Wrong::from(Fault::Missing).under(key));
                    }
                },
                look: Look::parse(fields)?,
                rules,
            })
        })
    }
}

impl Look {
    fn parse(fields: &mut Fields<'_>) -> Parsed<Self> {
        let v011 = fields.table_if_there("srp_renderer_v011w", V011::parse)?;
        let v021 = fields.has("srp_renderer_v021d");
        if v021 {
            fields.always("srp_renderer_v021d", |flag| {
                matches!(flag, Value::Flag(true))
            })?;
        }
        match (v011, v021) {
            (None, false) => Ok(Self::V026g),
            (Some(v011), false) => Ok(Self::V011(v011)),
            (None, true) => Ok(Self::V021d),
            (Some(_), true) => {
                Err(Wrong::from(Fault::Several("a map's look".into())).under("srp_renderer_v021d"))
            }
        }
    }
}

/// Top keys of a project that this crate has no field for.
pub const UNUSED: &[&str] = &[
    // The editor's view.
    "camera",
    // Rooms and doorways of three old builds' maps, and boxes that hide; the game's culling has its own note.
    "portal_system",
    "visibility_occluders",
    // An empty copy of the one under `server_objects`.
    "victory_item_spawn_points",
];

/// Top keys of a project that our own patches read and this crate has no field for.
pub const OURS: &[&str] = &[
    "srp_composition_v044a",
    "srp_lobby",
    "srp_range_desk",
    "srp_sound_environments",
];

impl<'bytes> Still<'bytes> {
    fn parse(fields: &mut Fields<'bytes>) -> Parsed<Self> {
        // The portal system's rooms it stands in.
        fields.unused(&["sectors"]);
        let library = fields.text("lib_name")?;
        let (key, name) = match fields.text_if_there("visual_name")? {
            Some(name) => ("visual_name", name),
            None => ("lib_name", library),
        };
        Ok(Self {
            model: Asked::still(name).map_err(|wrong| wrong.under(key))?,
            place: Placement::parse(fields)?,
        })
    }
}

impl Solid {
    fn parse(fields: &mut Fields<'_>) -> Parsed<Self> {
        let name = fields.text("lib_name")?;
        let shape = name.strip_prefix("resources/").unwrap_or(&name);
        Ok(Self {
            shape: Path::new(shape)
                .map_err(|error| Wrong::from(Fault::Name(error)).under("lib_name"))?,
            place: Placement::parse(fields)?,
            group: fields.whole("cgroup")?,
            mask: fields.whole("cmask")?,
        })
    }
}

/// The names in a list of tables that each hold only `name`.
pub(crate) fn named<'bytes>(fields: &mut Fields<'bytes>, key: &str) -> Parsed<Vec<Text<'bytes>>> {
    fields.tables(key, |fields| fields.text("name"))
}

pub(crate) fn one_of<T: Copy>(what: &'static str, number: i32, set: &[T]) -> Parsed<T> {
    usize::try_from(number)
        .ok()
        .and_then(|index| set.get(index))
        .copied()
        .ok_or_else(|| {
            let number = number.into();
            Fault::UnknownNumber { what, number }.into()
        })
}

/// By whose programs a map's probes and ambient lights are drawn. Its environment says so, which may stand after them.
fn lit(fields: &mut Fields<'_>) -> Parsed<LitAs> {
    let marks = fields.tables("client_objects", |fields| {
        let kind = fields.text("game_object_type")?;
        let mark = (kind == "environment")
            .then(|| {
                fields.table("properties", |fields| {
                    let mark = Weather::mark(fields);
                    fields.unread();
                    mark
                })
            })
            .transpose();
        fields.unread();
        mark
    })?;
    Ok(LitAs::of(marks.into_iter().flatten().flatten().next()))
}

impl<'bytes> Object<'bytes> {
    fn parse(fields: &mut Fields<'bytes>, lit: LitAs) -> Parsed<Self> {
        let kind = fields.text("game_object_type")?;
        fields.unused(OF_THE_EDITOR);
        fields.unused(&["layer"]);
        let kind = Kind::parse(&kind, fields, lit)?;
        let waits = match kind {
            Kind::Light | Kind::Moving(_) | Kind::ObjectSound | Kind::Particle | Kind::WireSet => {
                fields.flag_if_there("is_temporary")?.unwrap_or(false)
            }
            _ => {
                fields.unused(&["is_temporary"]);
                false
            }
        };
        Ok(Self {
            name: fields.text("full_name")?,
            place: Placement::parse(fields)?,
            stands: if waits {
                Stands::WithItsStation
            } else {
                Stands::Always
            },
            kind,
        })
    }
}

impl<'bytes> Kind<'bytes> {
    fn parse(kind: &str, fields: &mut Fields<'bytes>, lit: LitAs) -> Parsed<Self> {
        let known = match kind {
            "skeleton_visual" => return Moving::parse(fields).map(Self::Moving),
            "collision_geometry" => return space(fields).map(Self::Space),
            "damage_zone" => return Damage::parse(fields).map(Self::Damage),
            "resupply_zone" => {
                return Ok(Self::Resupply(Resupply {
                    spaces: named(fields, "collision_geometries")?,
                    team: fields.whole("team")?,
                    takes: Milliseconds(fields.whole("resupply_time_in_ms")?),
                }));
            }
            "effect_zone" => {
                return Ok(Self::Protection(Protection {
                    spaces: named(fields, "collision_geometries")?,
                    team: fields.whole("team")?,
                    lasts: Milliseconds(fields.whole("invulnerability_duration")?),
                    fades: Milliseconds(fields.whole("invulnerability_attenuation")?),
                }));
            }
            "generic_anomaly_core" => {
                return Anomaly::parse(fields).map(|core| Self::Anomaly(Box::new(core)));
            }
            "artefact_container" => {
                return Ok(Self::ArtefactContainer(ArtefactContainer {
                    spaces: named(fields, "collision_geometries")?,
                    search: Seconds(fields.number("artefacts_search_time_sec")?),
                    cooldown: Seconds(fields.number("artefacts_cooldown_time_sec")?),
                }));
            }
            "decal" => return Decal::parse(fields).map(Self::Decal),
            "victory_items_spawn_box" => {
                let mut name = |key| fields.table(key, |fields| fields.text("name"));
                return Ok(Self::SpawnBox(SpawnBox {
                    spawners: [name("first_spawner")?, name("second_spawner")?],
                    visual: name("visual_geometry")?,
                }));
            }
            "ambient_light" => {
                return Ok(Self::AmbientLight {
                    on: fields.flag("enabled")?,
                    light: AmbientLight::parse(fields, lit)?,
                });
            }
            "environment" => {
                let weather = fields.table("properties", Weather::parse)?;
                return Ok(Self::Environment(Box::new(weather)));
            }
            "environment_probe" => return Probe::parse(fields, lit).map(Self::EnvironmentProbe),
            "light" => Self::Light,
            "lpv_occluder" => Self::LpvOccluder,
            "object_sound" => Self::ObjectSound,
            "particle" => Self::Particle,
            "track" => Self::Track,
            "vegetation" => Self::Vegetation,
            "volume_fog" => Self::VolumeFog,
            "wire_set" => Self::WireSet,
            "sky_ambient_occlusion" => Self::SkyAmbientOcclusion,
            "ambient_volume" => Self::AmbientVolume,
            "volumetric_sound" => Self::VolumetricSound,
            "human_npc" => Self::HumanNpc,
            "ladder" => Self::Ladder,
            unknown => {
                return Err(Fault::UnknownName {
                    what: "kind of object",
                    name: unknown.to_owned(),
                }
                .into());
            }
        };
        fields.unread();
        Ok(known)
    }
}

impl<'bytes> Moving<'bytes> {
    fn parse(fields: &mut Fields<'bytes>) -> Parsed<Self> {
        fields.always("animation_target_id", |id| matches!(id, Value::Whole(0)))?;
        fields.always("animation_timescale", |scale| {
            matches!(scale, Value::Whole(1))
        })?;
        fields.always("is_combined", |flag| matches!(flag, Value::Flag(false)))?;
        fields.always(
            "particle",
            |name| matches!(name, Value::Text(name) if name.is_empty()),
        )?;
        Ok(Self {
            model: SkinnedName::new(fields.text("lib_name")?)
                .map_err(|error| Wrong::from(Fault::Name(error)).under("lib_name"))?,
            animation: fields.text("animation")?,
            plays: if fields.flag("animation_cyclic")? {
                Plays::Cyclic
            } else {
                Plays::Once
            },
            scales: fields.flag("use_scale_anim_channel")?,
            offset: fields.table_if_there("offset", Placement::parse)?,
        })
    }
}

fn space(fields: &mut Fields<'_>) -> Parsed<Vec<Shape>> {
    fields.unused(&[
        "collision_filter_group",
        "collision_filter_mask",
        "filter_group",
        "filter_mask",
        "mode",
    ]);
    fields.tables("meshes", |fields| {
        let solid = [Primitive::Sphere, Primitive::Box, Primitive::Cylinder];
        Ok(Shape {
            solid: one_of("solid", fields.whole("type")?, &solid)
                .map_err(|wrong| wrong.under("type"))?,
            place: Placement::parse(fields)?,
        })
    })
}

/// The points of the curve `key`.
fn curve(fields: &mut Fields<'_>, key: &str) -> Parsed<Vec<[f32; 2]>> {
    fields.map(key, |_, point| {
        within(point, |fields| {
            fields.unused(&["delta", "key_type", "left_tangent", "right_tangent"]);
            fields.two("position")
        })
    })
}

impl<'bytes> Damage<'bytes> {
    fn parse(fields: &mut Fields<'bytes>) -> Parsed<Self> {
        // What it looks and sounds like.
        fields.unused(&[
            "activated_particle",
            "activated_sound",
            "activated_sound_resource_id",
            "deactivated_sound",
            "deactivated_sound_resource_id",
            "effect_zones",
            "game_effect_on_inside",
            "hit_particle",
            "hit_sound",
            "hit_sound_resource_id",
            "idle_particle",
            "idle_sound",
            "idle_sound_resource_id",
            "sound_zones",
        ]);
        // The share by the body's speed.
        for [_, share] in curve(fields, "speed_curve")? {
            if share != 1.0 {
                return Err(Wrong::from(Fault::NeverSeen).under("speed_curve"));
            }
        }
        let kind = fields.text("damage_type")?;
        Ok(Self {
            spaces: named(fields, "collision_geometries")?,
            kind: match kind.as_ref() {
                "toxic" => DamageKind::Toxic,
                "shock" => DamageKind::Shock,
                "fire" => DamageKind::Fire,
                "radiation" => DamageKind::Radiation,
                "blunt" => DamageKind::Blunt,
                "explosive" => DamageKind::Explosive,
                _ => {
                    let what = "kind of damage";
                    let name = kind.into_owned();
                    return Err(Wrong::from(Fault::UnknownName { what, name }).under("damage_type"));
                }
            },
            most: fields.number("max_hit")?,
            most_armour_pierced: fields.number("max_armor_piercing")?,
            every: Milliseconds(fields.whole("interval_in_msec")?),
            hits: if fields.flag("continuous_hit")? {
                Hits::Steadily
            } else {
                Hits::AtOnce
            },
            parts: fields.texts("hit_parts_filter")?,
            by_distance: curve(fields, "hit_curve")?,
        })
    }
}

impl<'bytes> Anomaly<'bytes> {
    fn parse(fields: &mut Fields<'bytes>) -> Parsed<Self> {
        let energy = Energy {
            initial: fields.number("energy_initial")?,
            decrease_speed: fields.number("energy_decrease_speed")?,
            maximum: fields.number("energy_maximum")?,
            on_walk: fields.number("energy_on_walk")?,
            on_run: fields.number("energy_on_run")?,
            on_sprint: fields.number("energy_on_sprint")?,
            on_jump: fields.number("energy_on_jump")?,
            on_shot: fields.number("energy_on_shoot")?,
            on_explosion: fields.number("energy_on_explosion")?,
            on_character_hit: fields.number("energy_on_character_hit")?,
            on_character_kill: fields.number("energy_on_character_kill")?,
            on_container_used: fields.number("energy_af_container_use")?,
        };
        Ok(Self {
            energy: fields.flag("energy_enabled")?.then_some(energy),
            artefacts: Artefacts {
                enabled: fields.flag("artefacts_enabled")?,
                first_after: Seconds(fields.number("artefacts_first_spawn_time_sec")?),
                again_after: Seconds(fields.number("artefacts_respawn_time_sec")?),
                variation: Seconds(fields.number("artefacts_respawn_variation_sec")?),
                chance: fields.number("artefacts_respawn_chance")?,
                at_once: fields.whole("max_artefacts_count")?,
                pool: fields.tables("artefacts", |fields| {
                    Ok(Pooled {
                        item: fields.whole("dict_id")?,
                        count: fields.whole("count")?,
                    })
                })?,
                containers: fields.texts("artefact_containers")?,
            },
            states: fields.tables("states", AnomalyState::parse)?,
        })
    }
}

impl<'bytes> AnomalyState<'bytes> {
    fn parse(fields: &mut Fields<'bytes>) -> Parsed<Self> {
        Ok(Self {
            enabled: fields.flag("enabled")?,
            threshold: fields.number("energy_threshold")?,
            lasts: Seconds(fields.number("active_time_sec")?),
            energy_on_exit: fields.number("energy_on_exit")?,
            priority: fields.whole("select_priority")?,
            begins_on_shot: fields.flag("shoot_trigger")?,
            begins_on_zone: fields.flag("zone_activity_trigger")?,
            groups: fields.tables("groups", |fields| {
                Ok(ZoneGroup {
                    enabled: fields.flag("enabled")?,
                    keeps_all_active: fields.flag("keep_all_zones_active")?,
                    in_order: fields.flag("sequential_activation")?,
                    active_from: Seconds(fields.number("min_active_time_sec")?),
                    active_to: Seconds(fields.number("max_active_time_sec")?),
                    most_charged: fields.whole("max_charged_count")?,
                    recharge: Seconds(fields.number("recharge_time_sec")?),
                    zones: fields.texts("zones")?,
                })
            })?,
        })
    }
}

impl<'bytes> Rules<'bytes> {
    fn parse(fields: &mut Fields<'bytes>, waiting: &mut Waiting<'_, 'bytes>) -> Parsed<Self> {
        // The bots have their own ways.
        fields.unused(&["patrol_graphs"]);
        // Empty in every file: a key in one would be unknown.
        for empty in ["damage_zones", "team_base_points"] {
            fields.table_if_there(empty, |_| Ok(()))?;
        }
        Ok(Self {
            respawns: fields.tables_if_there("respawn_points", |fields| {
                of_the_rules(fields);
                fields.unused(&["full_name"]);
                // How near an ally or an enemy keeps a body from standing up here: the server has its own rules.
                fields.unused(&[
                    "ally_check_radius",
                    "ally_zones",
                    "enemy_check_radius",
                    "enemy_zones",
                    "invulnerability_time",
                    "invulnerability_time_ms",
                ]);
                Ok(Respawn {
                    place: Placement::parse(fields)?,
                    layer: fields.text("layer")?,
                    team: fields.whole("team")?,
                    priority: fields.whole("priority")?,
                    number: fields.whole("point_id")?,
                })
            })?,
            containers: fields.tables_if_there("victory_items_containers", |fields| {
                of_the_rules(fields);
                // Its model is among the stills too.
                fields.unused(&["full_name", "visual_geometry"]);
                Ok(ItemContainer {
                    place: Placement::parse(fields)?,
                    layer: fields.text("layer")?,
                    spaces: named(fields, "collision_geometries")?,
                    team: fields.whole("team")?,
                    number: fields.whole("id")?,
                })
            })?,
            spawners: fields.tables_if_there("victory_item_spawners", |fields| {
                of_the_rules(fields);
                fields.unused(&["point_id", "priority"]);
                Ok(ItemSpawner {
                    name: fields.text("full_name")?,
                    place: Placement::parse(fields)?,
                    layer: fields.text("layer")?,
                    item: fields.table("spawned_item", |fields| {
                        Ok((
                            Point::new(fields.three("position")?),
                            Angles(fields.three("rotation")?),
                        ))
                    })?,
                })
            })?,
            stations: fields.tables_if_there("victory_item_spawn_points", |fields| {
                of_the_rules(fields);
                fields.unused(&["full_name"]);
                Station::parse(fields, waiting)
            })?,
        })
    }
}

fn of_the_rules(fields: &mut Fields<'_>) {
    fields.unused(OF_THE_EDITOR);
    fields.unused(&["game_object_type", "is_temporary"]);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::Project;
    use crate::Fault;
    use crate::build::{ConfigValue, I, bytes, list, path, t, table, with};

    pub(crate) fn placed(entries: &[(&str, ConfigValue)]) -> ConfigValue {
        let three = |x: f32| ConfigValue::Float3([x, 2.0, 3.0]);
        let place = [
            ("position", three(-1.0)),
            ("rotation", three(0.5)),
            ("scale", three(1.0)),
        ];
        table(&[entries, &place].concat())
    }

    pub(crate) fn project(stills: &[ConfigValue], objects: &[ConfigValue]) -> ConfigValue {
        table(&[
            ("project_name", t("a map")),
            ("render_visuals", list(stills)),
            ("temporary_render_visuals", list(&[])),
            ("collision_objects", list(&[])),
            ("temporary_collision_objects", list(&[])),
            ("client_objects", list(objects)),
        ])
    }

    #[test]
    fn a_still_is_what_visual_name_says_in_the_files_own_frame() {
        let stills = [
            placed(&[("lib_name", t("house"))]),
            placed(&[("lib_name", t("house")), ("visual_name", t("shed[2]"))]),
        ];
        let file = bytes(&project(&stills, &[]));
        let project = Project::parse(&path(), &file).expect("a project");
        let asked: Vec<_> = (project.stills.iter())
            .map(|still| (still.model.model.as_str(), still.model.variant.number()))
            .collect();
        assert_eq!(asked, [("house", 0), ("shed", 2)]);
        assert_eq!(project.stills[0].place.position.xyz, [-1.0, 2.0, 3.0]);
    }

    #[test]
    fn an_object_of_an_unknown_kind_is_an_error_with_its_name_and_place() {
        let ladder = placed(&[("game_object_type", t("ladder")), ("full_name", t("l"))]);
        let unknown = with(&ladder, &["game_object_type"], Some(t("escalator")));
        let file = bytes(&project(&[], &[ladder, unknown]));
        let error = Project::parse(&path(), &file).expect_err("no such kind");
        let (what, name) = ("kind of object", "escalator".to_owned());
        assert_eq!(
            (error.at.as_str(), error.fault),
            ("client_objects[1]", Fault::UnknownName { what, name })
        );
    }

    #[test]
    fn a_value_that_varies_in_no_file_is_not_passed_over_when_it_does() {
        let slower = placed(&[
            ("game_object_type", t("skeleton_visual")),
            ("full_name", t("windmill")),
            ("animation_target_id", I(0)),
            ("animation_timescale", I(2)),
        ]);
        let file = bytes(&project(&[], &[slower]));
        let error = Project::parse(&path(), &file).expect_err("an unread speed");
        assert_eq!(
            (error.at.as_str(), error.fault),
            ("client_objects[0].animation_timescale", Fault::NeverSeen)
        );
    }
}
