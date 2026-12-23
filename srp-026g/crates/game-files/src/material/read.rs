// SPDX-License-Identifier: GPL-3.0-or-later
//! From a material's file to its record. A key is read where its effect's compile function reads it, or named as unused.

use super::*;
use crate::Path;
use crate::config::{Fields, Value, parse};
use crate::fault::{Fault, ParseError, Parsed, Wrong};

/// Fields of `g_stage_default` that the game does not ask for there: the executable does not have the name, or only an
/// effect that no material has asks for it.
pub const DEAD: &[&str] = &[
    "TODO_remove_this_value",
    "alpha_cutoff_angle_start",
    "alpha_cutoff_power",
    "alpha_model_parameter",
    "anisotropic_direction_texture",
    "constant_diffuse_attenuation_color",
    "constant_diffuse_attenuation_color_multiplier",
    "constant_diffuse_power",
    "constant_fresnel_color",
    "constant_fresnel_intensity",
    "constant_fresnel_power",
    "constant_roughness_v_direction",
    "constant_specular_power",
    "constant_specular_power_max",
    "constant_specular_power_min",
    "constant_vertex_blended_factor",
    "constant_vertex_blended_tiling",
    "dark_border",
    "fresnel_at_0_degree",
    "fresnel_material_type",
    "light_border",
    "max_diffuse_map_alpha",
    "max_roughness",
    "min_roughness",
    "parallax_u_scale",
    "parallax_u_scrolling_speed",
    "parallax_v_scale",
    "parallax_v_scrolling_speed",
    "texture_alpha_influence",
    "texture_alpha_multiply_vertex_alpha",
    "texture_diffuse_power",
    "texture_fresnel_at_0_degree",
    "texture_specular_power",
    "texture_vertex_blended_mask",
    "texture_vertex_blended_specular",
    "use_alphablended_diffuse",
    "use_angle_dependant_alpha_test",
    "use_bound_normals",
    "use_diffuse_as_specular",
    "use_diffuse_attenuation",
    "use_fresnel",
    "use_fresnel_at_0_degree_texture",
    "use_fresnel_material_type",
    "use_tdiffuse_power",
    "use_tspecular_power",
    "use_up_directional_normals",
    "use_vertex_blended_diffuse",
    "use_vertex_blended_mask",
    "use_vertex_blended_specular",
    "use_vertex_blended_textures",
];
/// Fields of `g_stage_default` that the game sends to the card, where no program reads them.
pub const SENT_AND_NOT_READ: &[&str] = &[
    "constant_translucency",
    "constant_variation_color",
    "constant_variation_multiply",
    "constant_variation_position_devider",
    "constant_variation_rotate",
    "constant_variation_scale",
    "is_anisotropic_material",
    "min_reflection_angle",
    "reflection_power",
    "specular_color_multiplier",
    "texture_cubemap",
    "texture_cubemap_mask",
    "texture_variation_mask",
    "use_anisotropic_direction_texture",
    "use_grass_fresnel_effect",
    "use_indirect_specular",
    "use_reflection",
    "use_reflection_diffuse",
    "use_reflection_mask",
    "use_variation_mask",
    "use_vertex_alpha_test",
];
/// Fields that our own patches read: an old build's program in place of the effect's own.
pub const OURS: &[&str] = &[
    "srp_cone_v011w",
    "srp_grass_v021d",
    "srp_pixel_shader",
    "srp_pixel_shaders",
    "srp_water_v021d",
];

/// The parameters of an effect or a stage: each a table with a `value`.
struct Parameters<'a, 'bytes>(&'a mut Fields<'bytes>);

impl<'bytes> Parameters<'_, 'bytes> {
    fn value<T>(
        &mut self,
        key: &str,
        read: impl FnOnce(&mut Fields<'bytes>) -> Parsed<T>,
    ) -> Parsed<Option<T>> {
        self.0.table_if_there(key, |fields| {
            // The editor's; the executable does not have the name.
            fields.unused(&["is_model_parameter"]);
            read(fields)
        })
    }

    fn need<T>(
        &mut self,
        key: &str,
        read: impl FnOnce(&mut Fields<'bytes>) -> Parsed<T>,
    ) -> Parsed<T> {
        self.value(key, read)?
            .ok_or_else(|| Wrong::from(Fault::Missing).under(key))
    }

    fn flag(&mut self, key: &str) -> Parsed<bool> {
        self.need(key, |fields| fields.flag("value"))
    }

    /// Takes a parameter that the game reads, with the one value that it has in every file.
    fn always(&mut self, key: &str, its: impl FnOnce(&Value<'bytes>) -> bool) -> Parsed<()> {
        self.need(key, |fields| fields.always("value", its))
    }

    fn always_off(&mut self, key: &str) -> Parsed<()> {
        self.always(key, |switch| matches!(switch, Value::Flag(false)))
    }

    fn whole(&mut self, key: &str) -> Parsed<i32> {
        self.need(key, |fields| fields.whole("value"))
    }

    fn number(&mut self, key: &str) -> Parsed<f32> {
        self.need(key, |fields| fields.number("value"))
    }

    fn number_or(&mut self, key: &str, games: f32) -> Parsed<f32> {
        Ok(self
            .value(key, |fields| fields.number("value"))?
            .unwrap_or(games))
    }

    fn three(&mut self, key: &str) -> Parsed<[f32; 3]> {
        self.need(key, |fields| fields.three("value"))
    }

    fn colour(&mut self, key: &str) -> Parsed<Authored> {
        self.need(key, |fields| fields.four("value").map(Authored))
    }

    /// The texture `key`. An empty name is the game's own `editor/default` (0x3D98F9).
    fn texture(&mut self, key: &str) -> Parsed<TextureName<'bytes>> {
        self.need(key, |fields| {
            let name = fields.text("value")?;
            let name = if name.is_empty() {
                "editor/default".into()
            } else {
                name
            };
            TextureName::new(name).map_err(|error| Wrong::from(Fault::Name(error)).under("value"))
        })
    }

    /// The texture `key` where the flag `switch` is set.
    fn texture_if(&mut self, switch: &str, key: &str) -> Parsed<Option<TextureName<'bytes>>> {
        self.when(switch, |all| all.texture(key))
    }

    /// `inside`'s value where the flag `switch` is set. It is called in either case, so that its keys are known to be
    /// the switch's; what is wrong with them counts only where the switch is on.
    fn when<T>(
        &mut self,
        switch: &str,
        inside: impl FnOnce(&mut Self) -> Parsed<T>,
    ) -> Parsed<Option<T>> {
        let value = inside(self);
        self.flag(switch)?.then_some(value).transpose()
    }

    fn sides(&mut self) -> Parsed<Sides> {
        Ok(if self.flag("two_sided")? {
            Sides::Two
        } else {
            Sides::One
        })
    }

    fn amount<T>(
        &mut self,
        [switch, texture, from, to, same]: [&str; 5],
        unit: impl Fn(f32) -> T,
    ) -> Parsed<Amount<'bytes, T>> {
        let same = self.number(same);
        let mapped = self.when(switch, |all| {
            let (texture, from, to) = (all.texture(texture), all.number(from), all.number(to));
            Ok(Mapped {
                texture: texture?,
                from: unit(from?),
                to: unit(to?),
            })
        })?;
        Ok(match mapped {
            Some(mapped) => Amount::Mapped(mapped),
            None => Amount::Same(unit(same?)),
        })
    }

    fn roughness(&mut self) -> Parsed<Amount<'bytes, Roughness>> {
        let keys = [
            "use_troughness",
            "texture_roughness",
            "constant_roughness_min",
            "constant_roughness_max",
            "constant_roughness",
        ];
        self.amount(keys, Roughness)
    }

    fn fresnel(&mut self) -> Parsed<Amount<'bytes, Reflectance>> {
        let keys = [
            "use_tfresnel",
            "texture_fresnel",
            "constant_fresnel_min",
            "constant_fresnel_max",
            "constant_fresnel",
        ];
        self.amount(keys, Reflectance)
    }

    fn specular(&mut self) -> Parsed<(Authored, [f32; 3])> {
        Ok((
            self.colour("constant_specular_color")?,
            self.three("constant_specular_color_multiplier")?,
        ))
    }

    fn base(&mut self) -> Parsed<Paint<'bytes>> {
        Ok(Paint {
            texture: self.texture_if("use_tdiffuse", "texture_diffuse")?,
            colour: self.colour("constant_diffuse")?,
        })
    }

    fn sequence(&mut self) -> Parsed<Sequence> {
        let columns = self.whole("constant_sequence_array_width");
        let rows = self.whole("constant_sequence_array_height");
        let first = self.whole("constant_sequence_start_frame_index");
        let speed = self.number("constant_sequence_play_speed");
        Ok(Sequence {
            sheet: Sheet {
                columns: columns?,
                rows: rows?,
                speed: speed?,
            },
            first: first?,
        })
    }

    fn opacity(&mut self) -> Parsed<Opacity<'bytes>> {
        Ok(Opacity {
            texture: self.texture_if("use_ttransparency", "texture_transparency")?,
            multiplier: self.number("constant_transparency")?,
        })
    }

    fn edges(&mut self) -> Parsed<Edges> {
        Ok(if self.flag("use_soft_edges")? {
            Edges::Soft
        } else {
            Edges::Hard
        })
    }

    fn warp(&mut self) -> Parsed<Option<Warp<'bytes>>> {
        self.when("use_uv_distortion", |all| {
            let texture = all.texture("uv_distortion_texture");
            let multiplier = all.number("uv_distortion_multiplier");
            let tile = all.number("uv_distortion_tile");
            let first = all.three("distortion_1_moving_direction");
            let second = all.three("distortion_2_moving_direction");
            Ok(Warp {
                texture: texture?,
                multiplier: multiplier?,
                tile: tile?,
                moves: [first?, second?],
            })
        })
    }

    fn angle_fade(&mut self) -> Parsed<AngleFade> {
        Ok(AngleFade {
            power: self.number("attenuation_power")?,
        })
    }

    fn blend(&mut self) -> Parsed<Blend> {
        Ok(match self.whole("blend_mode")? {
            0 => Blend::Opaque,
            1 => Blend::Over,
            2 => Blend::Add,
            3 => Blend::Multiply,
            4 => Blend::Subtract,
            number => return Err(unknown("blend mode", "blend_mode", number)),
        })
    }

    fn glow(&mut self, warp: Option<Warp<'bytes>>) -> Parsed<Glow<'bytes>> {
        Ok(Glow {
            blend: self.blend()?,
            paint: Paint {
                texture: self.texture_if("use_temissive", "texture_emissive")?,
                colour: self.colour("constant_emissive")?,
            },
            multiplier: self.number("constant_emissive_multiplier")?,
            opacity: self.opacity()?,
            edges: self.edges()?,
            warp,
        })
    }

    fn sky_fog(&mut self) -> Parsed<SkyFog> {
        Ok(SkyFog {
            power: self.number("sky_fog_power")?,
            up_to: self.number("sky_fog_up_limit")?,
        })
    }
}

fn unknown(what: &'static str, key: &str, number: i32) -> Wrong {
    let number = number.into();
    Wrong::from(Fault::UnknownNumber { what, number })
        .under("value")
        .under(key)
}

/// The effect of a stage: its name, and its parameters by `inside`.
fn effect<'bytes, T>(
    stage: &mut Fields<'bytes>,
    inside: impl FnOnce(&str, &mut Parameters<'_, 'bytes>) -> Parsed<T>,
) -> Parsed<T> {
    stage.table("effect", |fields| {
        fields.unused(OURS);
        let name = fields.text("effect_id")?;
        inside(&name, &mut Parameters(fields))
    })
}

fn no_effect(stage: &'static str, name: &str) -> Wrong {
    let name = name.to_owned();
    Wrong::from(Fault::UnknownName { what: stage, name }).under("effect_id")
}

impl<'bytes> Material<'bytes> {
    pub fn parse(path: &Path, bytes: &'bytes [u8]) -> Result<Self, ParseError> {
        parse(path, bytes, |fields| {
            fields.table("material", |fields| {
                // What the editor made it from and wrote of it. Of the terrain's materials also three flags that belong
                // into a stage, where they are too.
                fields.unused(&["common", "instance"]);
                fields.unused(&["is_cast_shadow", "is_diffuse_attenuation", "is_emissive"]);
                let material = Self {
                    solid: fields.table_if_there("g_stage", Solid::parse)?,
                    decal: fields.table_if_there("decals", |stage| {
                        effect(stage, |name, all| match name {
                            "decals_default" => Decal::parse(all),
                            _ => Err(no_effect("decal effect", name)),
                        })
                    })?,
                    lit: fields.table_if_there("lighting", |stage| {
                        Ok(Sided {
                            sides: Parameters(stage).sides()?,
                            effect: effect(stage, Lit::parse)?,
                        })
                    })?,
                    forward: fields.table_if_there("forward", Forward::parse)?,
                    distortion: fields.table_if_there("distortion", |stage| {
                        Ok(Sided {
                            sides: Parameters(stage).sides()?,
                            effect: effect(stage, Distortion::parse)?,
                        })
                    })?,
                    wires: fields.table_if_there("debug", |stage| {
                        effect(stage, |name, all| match name {
                            "debug_editor_wireframe" => {
                                // 0x1E2F17.
                                all.always("draw_mode", |mode| matches!(mode, Value::Whole(0)))?;
                                all.colour("draw_color")
                            }
                            _ => Err(no_effect("debug effect", name)),
                        })
                    })?,
                };
                match &material {
                    Self {
                        solid: None,
                        decal: None,
                        lit: None,
                        forward: None,
                        distortion: None,
                        wires: None,
                    } => Err(Fault::Missing.into()),
                    _ => Ok(material),
                }
            })
        })
    }
}

impl<'bytes> Solid<'bytes> {
    fn parse(stage: &mut Fields<'bytes>) -> Parsed<Self> {
        // The executable does not have their names; `is_emissive` is in none of its lookups of a stage.
        stage.unused(&[
            "is_diffuse_attenuation",
            "is_emissive",
            "use_foliage_sun_backlighting",
        ]);
        // Every material is made for still models.
        stage.unused(&["with_static_meshes"]);
        let mut state = Parameters(stage);
        Ok(Self {
            casts: if state.flag("is_cast_shadow")? {
                Casts::Shadow
            } else {
                Casts::NoShadow
            },
            also_for: MadeFor {
                coloured: state.flag("with_static_vertex_color_meshes")?,
                skinned: state.flag("with_skeletal_meshes")?,
                particles: state.flag("with_particles")?,
                grass: state.flag("with_vegetation")?,
            },
            look: effect(stage, |name, all| match name {
                "g_stage_default" => Surface::parse(all).map(|this| Look::Surface(Box::new(this))),
                "g_stage_terrain" => Terrain::parse(all).map(|this| Look::Terrain(Box::new(this))),
                _ => Err(no_effect("solid effect", name)),
            })?,
        })
    }
}

impl<'bytes> Surface<'bytes> {
    fn parse(all: &mut Parameters<'_, 'bytes>) -> Parsed<Self> {
        all.0.unused(DEAD);
        all.0.unused(SENT_AND_NOT_READ);
        let layers = Layers::parse(all)?;
        let of_both_layers = all.flag("alpha_test_consider_vertex_blend")?;
        Ok(Self {
            sides: all.sides()?,
            base: all.base()?,
            tint: Tint::parse(all)?,
            cut: Cut {
                below: all.when("use_alpha_test", |all| {
                    Ok(CutBelow {
                        // 0x1DEE03.
                        alpha: all.number_or("alpha_ref", 0.25)?,
                        of_both_layers: of_both_layers && matches!(layers, Layers::Two(_)),
                    })
                })?,
                pattern: all.texture_if("use_olta", "texture_transparency")?,
            },
            layers,
            roughness: all.roughness()?,
            fresnel: all.fresnel()?,
            specular: all.specular()?,
            specular_map: all.when("use_tspecular_intensity", |all| {
                let texture = all.texture("texture_specular_intensity");
                let from = all.number("constant_specular_intensity_min");
                let to = all.number("constant_specular_intensity_max");
                Ok(Mapped {
                    texture: texture?,
                    from: from?,
                    to: to?,
                })
            })?,
            normal: all.texture_if("use_nmap", "texture_normal")?,
            detail_normal: all.when("use_detail_nmap", |all| {
                let texture = all.texture("texture_detail_normal");
                // 0x1DFD31.
                let scale = all.number_or("scale_detail_normal", 1.0);
                let tile = all.number_or("tile_detail_normal", 1.0);
                Ok(DetailNormal {
                    texture: texture?,
                    scale: scale?,
                    tile: tile?,
                })
            })?,
            detail_colour: all.when("use_tditail_diffuse", |all| {
                let texture = all.texture("texture_ditail_diffuse");
                let tile = all.number("constant_ditail_texture_tile");
                Ok(DetailColour {
                    texture: texture?,
                    tile: tile?,
                })
            })?,
            translucency: all.texture_if("use_ttranslucency", "texture_translucency")?,
            emission: Emission::parse(all)?,
            rim: all.when("use_fuzziness", |all| {
                let saturation = all.number("fuzziness_saturation");
                let multiplier = all.number("fuzziness_multiplier");
                let power = all.number("fuzziness_power");
                Ok(Rim {
                    saturation: saturation?,
                    multiplier: multiplier?,
                    power: power?,
                })
            })?,
            drift: all.when("use_uv_scrolling", |all| {
                let mut speed = |u: &str, v: &str| {
                    let (u, v) = (all.number(u), all.number(v));
                    Ok::<_, Wrong>(UvPerSecond([u?, v?]))
                };
                let maps = speed("all_maps_scroll_u_direction", "all_maps_scroll_v_direction");
                let normal = speed(
                    "normal_map_scroll_u_direction",
                    "normal_map_scroll_v_direction",
                );
                let emission = speed(
                    "emissive_map_scroll_u_direction",
                    "emissive_map_scroll_v_direction",
                );
                Ok(Drift {
                    all: maps?,
                    normal: normal?,
                    emission: emission?,
                })
            })?,
            relief: all.when("use_parallax", |all| {
                let heights = all.texture("texture_bump");
                let scale = all.number("constant_parallax_scale");
                Ok(Relief {
                    heights: heights?,
                    scale: scale?,
                })
            })?,
            wind: Wind::parse(all)?,
            skin: {
                let mask = all.texture_if("use_subsurface_scattering_mask_map", "texture_sss_mask");
                let thickness = all.texture_if("use_thickness_map", "texture_thickness");
                all.when("use_subsurface_scattering", |_| {
                    Ok(Skin {
                        mask: mask?,
                        thickness: thickness?,
                    })
                })?
            },
            blended_over: all.when("use_alphablended_normal", |all| {
                let normal = all.texture("texture_alphablended_normal");
                let base = all.texture("texture_alphablended_diffuse");
                Ok(BlendedOver {
                    normal: normal?,
                    base: base?,
                })
            })?,
            waves: all.when("use_normal_waves", |all| {
                let texture = all.texture("normal_waves_texture");
                let speed = all.number("normal_waves_moving_speed");
                let intensity = all.number("normal_waves_intensity");
                let tile = all.number("normal_waves_tile");
                Ok(Waves {
                    texture: texture?,
                    speed: speed?,
                    intensity: intensity?,
                    tile: tile?,
                })
            })?,
            sequence: {
                let normals_only = all.flag("apply_sequence_to_normals_only")?;
                (all.when("use_sequence", |all| all.sequence())?).map(|pictures| SurfaceSequence {
                    pictures,
                    normals_only,
                })
            },
            displacement: all.when("use_displacement", |all| {
                let texture = all.texture("displacement_texture");
                let scale = all.number("displacement_scale");
                let tile = all.number("displacement_tile");
                let columns = all.whole("displacement_sequence_array_width");
                let rows = all.whole("displacement_sequence_array_height");
                let speed = all.number("displacement_sequence_play_speed");
                Ok(Displacement {
                    texture: texture?,
                    scale: scale?,
                    tile: tile?,
                    pictures: Sheet {
                        columns: columns?,
                        rows: rows?,
                        speed: speed?,
                    },
                })
            })?,
        })
    }
}

impl<'bytes> Tint<'bytes> {
    fn parse(all: &mut Parameters<'_, 'bytes>) -> Parsed<Option<Self>> {
        // A name in spite of its key.
        let mask = all.texture("use_diffuse_color_mask_texture");
        let hue = all.number("constant_diffuse_masked_hue");
        let colour = all.when("use_constant_mask_color", |all| {
            all.colour("constant_diffuse_color_mask_color")
        });
        all.when("use_masked_diffuse_color", |_| {
            Ok(Self {
                mask: mask?,
                by: match colour? {
                    Some(colour) => TintBy::Colour(colour),
                    None => TintBy::Hue(hue?),
                },
            })
        })
    }
}

impl<'bytes> Layers<'bytes> {
    fn parse(all: &mut Parameters<'_, 'bytes>) -> Parsed<Self> {
        let base = all.texture("texture_vertex_blended_diffuse");
        let normal = all.texture_if("use_vertex_blended_normal", "texture_vertex_blended_normal");
        let tile = all.number("constant_vertex_blended_textures_tile");
        let falloff = all.number("constant_vertex_blended_falloff");
        let strength = all.number("constant_vertex_blended_strength");
        let mask = all.when("use_tiled_vertex_blended_mask", |all| {
            let texture = all.texture("texture_vertex_blended_tiled_mask");
            let scale = all.number("constant_tiled_mask_uv_scale");
            let turn = all.number("constant_tiled_mask_uv_rotation");
            Ok(TiledMask {
                texture: texture?,
                scale: scale?,
                turn: Degrees(turn?),
            })
        });
        let weight = || {
            Ok::<_, Wrong>(Weight {
                falloff: falloff?,
                strength: strength?,
                mask: mask?,
            })
        };
        Ok(match all.whole("vertex_blend_technique")? {
            0 => Self::One,
            1 => Self::Two(Second {
                base: base?,
                normal: normal?,
                tile: tile?,
                weight: weight()?,
            }),
            2 => Self::Torn(weight()?),
            number => return Err(unknown("way to blend", "vertex_blend_technique", number)),
        })
    }
}

impl<'bytes> Emission<'bytes> {
    fn parse(all: &mut Parameters<'_, 'bytes>) -> Parsed<Option<Self>> {
        let texture = all.texture_if("use_emissive_map", "texture_emissive");
        let colour = all.colour("constant_emissive");
        let multiplier = all.number("constant_emissive_multiplier");
        let flicker = all.when("use_emissive_flickering", |all| {
            let frequency = all.number("constant_emissive_flickering_frequency");
            let intensity = all.number("constant_emissive_flickering_intensity");
            Ok(Flicker {
                frequency: Hertz(frequency?),
                intensity: intensity?,
            })
        });
        all.when("use_emissive", |_| {
            Ok(Self {
                paint: Paint {
                    texture: texture?,
                    colour: colour?,
                },
                multiplier: multiplier?,
                flicker: flicker?,
            })
        })
    }
}

impl Wind {
    fn parse(all: &mut Parameters<'_, '_>) -> Parsed<Self> {
        let frequency = all.number("detailed_bend_parameters_frequency");
        let leaf = all.number("detailed_bend_parameters_leaf_amplitude");
        let branch = all.number("detailed_bend_parameters_branch_amplitude");
        let shadow_scale = all.number_or("wind_scale", 1.0);
        let bending = || {
            Ok::<_, Wrong>(Bending {
                frequency: frequency?,
                leaf: leaf?,
                branch: branch?,
                shadow_scale: shadow_scale?,
            })
        };
        Ok(match all.whole("wind_motion")? {
            0 => Self::Still,
            1 => Self::BendsOrSways(bending()?),
            2 => Self::Sways(bending()?),
            3 => Self::Third(bending()?),
            number => return Err(unknown("wind", "wind_motion", number)),
        })
    }
}

impl<'bytes> Terrain<'bytes> {
    fn parse(all: &mut Parameters<'_, 'bytes>) -> Parsed<Self> {
        all.0.unused(&[
            "constant_specular_color",
            "constant_specular_color_multiplier",
            "constant_specular_intensity_max",
            "constant_specular_intensity_min",
            "constant_specular_power",
            "constant_specular_power_max",
            "constant_specular_power_min",
            "specular_color_multiplier",
        ]);
        // 0x1E4E18, 0x1E51D5 on.
        all.always("constant_tiles", |tiles| {
            matches!(tiles, Value::Three([10.0, 10.0, 10.0]))
        })?;
        all.always("num_used_terrain_layers", |count| {
            matches!(count, Value::Whole(4))
        })?;
        all.always_off("use_specular_intensity_map")?;
        all.0.unused(&["texture_specular_intensity"]);
        let bumps = all.flag("use_nmap")?;
        let mut layer = |[base, normal, height, uses_height, tile]: [&str; 5]| {
            let normal = all.texture(normal);
            Ok::<_, Wrong>(TerrainLayer {
                base: all.texture(base)?,
                normal: bumps.then_some(normal).transpose()?,
                height: all.texture_if(uses_height, height)?,
                tile: all.number(tile)?,
            })
        };
        let layers = [
            layer([
                "texture_diffuse_0",
                "texture_normal_0",
                "texture_height_0",
                "use_height_map_0",
                "constant_tile_0",
            ])?,
            layer([
                "texture_diffuse_1",
                "texture_normal_1",
                "texture_height_1",
                "use_height_map_1",
                "constant_tile_1",
            ])?,
            layer([
                "texture_diffuse_2",
                "texture_normal_2",
                "texture_height_2",
                "use_height_map_2",
                "constant_tile_2",
            ])?,
            layer([
                "texture_diffuse_3",
                "texture_normal_3",
                "texture_height_3",
                "use_height_map_3",
                "constant_tile_3",
            ])?,
        ];
        Ok(Self {
            mask: all.texture("texture_mask")?,
            layers,
            details: all.when("use_tdetail", |all| {
                let mut detail = |texture: &str, tile: &str| {
                    let (texture, tile) = (all.texture(texture), all.number(tile));
                    Ok::<_, Wrong>(TerrainDetail {
                        texture: texture?,
                        tile: tile?,
                    })
                };
                let first = detail("texture_detail_0", "constant_detail_tile_0");
                let second = detail("texture_detail_1", "constant_detail_tile_1");
                Ok([first?, second?])
            })?,
            blend: match all.whole("terrain_blend_mode")? {
                0 => TerrainBlend::Zero,
                1 => TerrainBlend::One,
                number => return Err(unknown("terrain blend", "terrain_blend_mode", number)),
            },
        })
    }
}

impl<'bytes> Decal<'bytes> {
    fn parse(all: &mut Parameters<'_, 'bytes>) -> Parsed<Self> {
        all.0.unused(&[
            "constant_fresnel_alpha",
            "constant_smoothness_alpha",
            "smoothness_interpolation",
            "texture_fresnel_alpha",
            "texture_smoothness_alpha",
            "use_tfresnel_alpha",
            "use_tsmoothness_alpha",
        ]);
        all.always_off("use_reflection")?;
        all.0.unused(&["texture_cubemap"]);
        let mut amount = |switch: &str, texture: &str, same: &str| {
            let same = all.number(same);
            Ok::<_, Wrong>(match all.texture_if(switch, texture)? {
                Some(texture) => DecalAmount::Mapped(texture),
                None => DecalAmount::Same(same?),
            })
        };
        Ok(Self {
            smoothness: amount(
                "use_tsmoothness",
                "texture_smoothness",
                "constant_smoothness",
            )?,
            fresnel: amount("use_tfresnel", "texture_fresnel", "constant_fresnel")?,
            specular: amount(
                "use_tspecular_mask",
                "texture_specular_mask",
                "constant_specular_mask",
            )?,
            base: all.base()?,
            alpha: all.number("diffuse_alpha")?,
            normal: all.texture_if("use_nmap", "texture_normal")?,
            normal_mask: all.texture_if("use_normal_mask_texture", "texture_normal_mask")?,
            normal_multiplier: all.three("normal_multiplier")?,
            on_the_geometry: all.flag("blend_with_geometry_normals")?,
        })
    }
}

impl<'bytes> Lit<'bytes> {
    fn parse(name: &str, all: &mut Parameters<'_, 'bytes>) -> Parsed<Self> {
        match name {
            "lighting_default" => Glass::parse(all).map(|this| Self::Glass(Box::new(this))),
            "particle_lighting" => Smoke::parse(all).map(|this| Self::Smoke(Box::new(this))),
            _ => Err(no_effect("lit effect", name)),
        }
    }
}

impl<'bytes> Glass<'bytes> {
    fn parse(all: &mut Parameters<'_, 'bytes>) -> Parsed<Self> {
        all.0.unused(&[
            "alpha_model_parameter",
            "constant_diffuse_power",
            "constant_roughness_v_direction",
            "constant_specular_power",
            "constant_specular_power_max",
            "constant_specular_power_min",
            "fresnel_at_0_degree",
            "max_roughness",
            "min_roughness",
            "texture_diffuse_power",
            "texture_fresnel_at_0_degree",
            "texture_specular_power",
            "use_fresnel_at_0_degree_texture",
            "use_indirect_specular",
            "use_parallax",
            "use_tspecular_power",
        ]);
        all.always_off("is_anisotropic_material")?;
        all.always_off("use_alpha_test")?;
        // The game asks for the switch as `use_tspecular_inensity`, which no file has: the map is never on.
        all.0.unused(&[
            "constant_specular_intensity_max",
            "constant_specular_intensity_min",
            "texture_specular_intensity",
            "use_tspecular_intensity",
        ]);
        Ok(Self {
            blend: all.blend()?,
            base: all.base()?,
            normal: all.texture_if("use_nmap", "texture_normal")?,
            roughness: all.roughness()?,
            fresnel: all.fresnel()?,
            specular: all.specular()?,
            opacity: all.opacity()?,
            edges: all.edges()?,
            // Four files are from before there were sequences.
            sequence: if all.0.has("use_sequence") {
                all.when("use_sequence", |all| all.sequence())?
            } else {
                None
            },
        })
    }
}

impl<'bytes> Smoke<'bytes> {
    fn parse(all: &mut Parameters<'_, 'bytes>) -> Parsed<Self> {
        all.0.unused(&[
            "constant_fresnel",
            "constant_fresnel_max",
            "constant_roughness",
            "constant_roughness_max",
            "constant_specular_color",
            "constant_specular_color_multiplier",
            "constant_specular_intensity_max",
            "constant_specular_intensity_min",
            "texture_fresnel",
            "texture_roughness",
            "texture_specular_intensity",
            "use_alpha_test",
            "use_tfresnel",
            "use_troughness",
            "use_tspecular_intensity",
        ]);
        Ok(Self {
            base: all.base()?,
            normal: all.texture_if("use_nmap", "texture_normal")?,
            opacity: all.opacity()?,
            edges: all.edges()?,
            fades_by_angle: all.flag("fresnel_attenuation")?,
            warp: all.warp()?,
        })
    }
}

impl<'bytes> Forward<'bytes> {
    fn parse(stage: &mut Fields<'bytes>) -> Parsed<Self> {
        let mut state = Parameters(stage);
        Ok(Self {
            sides: state.sides()?,
            before_distortion: state.flag("force_pre_distortion")?,
            into_gbuffer: state.flag("draw_to_gbuffer")?,
            look: effect(stage, ForwardLook::parse)?,
        })
    }
}

impl<'bytes> ForwardLook<'bytes> {
    fn parse(name: &str, all: &mut Parameters<'_, 'bytes>) -> Parsed<Self> {
        Ok(match name {
            "forward_default" => {
                // From newer builds; the executable has none of the names.
                all.0.unused(&[
                    "apply_distortion_to_emissive_only",
                    "emissive_map_scroll_u_direction",
                    "emissive_map_scroll_v_direction",
                    "emissive_map_tiling_u_factor",
                    "emissive_map_tiling_v_factor",
                    "transparency_map_scroll_u_direction",
                    "transparency_map_scroll_v_direction",
                    "transparency_map_tiling_u_factor",
                    "transparency_map_tiling_v_factor",
                    "use_ttransparency_dxt1",
                    "use_uv_scrolling",
                    "use_uv_tiling",
                ]);
                let warp = all.warp()?;
                Self::Unlit(Box::new(Unlit {
                    glow: all.glow(warp)?,
                    fade: all.when("use_angle_depended_attenuation", Parameters::angle_fade)?,
                    sequence: all.when("use_sequence", Parameters::sequence)?,
                }))
            }
            "forward_fire_fresnel" => {
                let warp = all.warp()?;
                Self::Fire(all.glow(warp)?)
            }
            "forward_default_subuv" => {
                let warp = all.warp()?;
                Self::Sprite(all.glow(warp)?)
            }
            "forward_default_view_angle_dependent" => {
                Self::ByAngle(all.glow(None)?, all.angle_fade()?)
            }
            "forward_volume_cone_base" => Self::Cone(Volume::parse(all)?),
            "forward_volume_sphere_base" => Self::Ball(Volume::parse(all)?),
            "forward_default_simpe_water" => {
                // The executable asks for none of them.
                all.0.unused(&[
                    "texture_reflection",
                    "use_local_reflections",
                    "use_ttransparency",
                    "wave_power",
                ]);
                Self::Water(Water {
                    fog: all.colour("water_fog_color")?,
                    fog_density: all.number("wave_fog_density")?,
                    foam: all.number("foam_intensity")?,
                    soft_intersection: all.number("soft_intersection_factor")?,
                })
            }
            "sky_sphere_default" => Self::SkyDome(SkyDome {
                texture: all.texture("sky_texture")?,
                turn: Degrees(all.number("sky_rotation")?),
                fog: all.sky_fog()?,
            }),
            "forward_sky" => Self::Sky(Sky {
                texture: all.texture("texture_emissive")?,
                colour: all.colour("sky_color")?,
                multiplier: all.number("sky_color_multiplier")?,
                fog: all.sky_fog()?,
            }),
            "forward_fake_translucency" => Self::FalseTranslucency(FalseTranslucency {
                base: all.texture("texture_diffuse")?,
                translucency: all.texture("texture_translucency")?,
                ramp: all.colour("constant_ramp_color")?,
                multiplier: all.number("constant_translucency_multiplier")?,
                power: all.number("constant_translucency_power")?,
                distortion: all.number("constant_translucency_distortion")?,
            }),
            "forward_sphere_projection" => {
                let warp = all.warp()?;
                Self::OntoSphere(Box::new(OntoSphere {
                    glow: all.glow(warp)?,
                    sequence: all.when("use_sequence", Parameters::sequence)?,
                    centre: Point::new(all.three("sphere_position")?),
                    radius: Metres(all.number("sphere_radius")?),
                    colour: all.colour("sphere_color")?,
                    blend_up: all.number("sphere_blend_up")?,
                    blend_down: all.number("sphere_blend_down")?,
                }))
            }
            _ => return Err(no_effect("forward effect", name)),
        })
    }
}

impl<'bytes> Volume<'bytes> {
    fn parse(all: &mut Parameters<'_, 'bytes>) -> Parsed<Self> {
        Ok(Self {
            blend: all.blend()?,
            sides: match all.value("cull_mode", |fields| fields.whole("value"))? {
                None => VolumeSides::AsTheStage,
                Some(1) => VolumeSides::Both,
                Some(number) => return Err(unknown("side to leave out", "cull_mode", number)),
            },
            paint: Paint {
                texture: all.texture_if("use_tdiffuse", "texture_diffuse")?,
                colour: all.colour("constant_volume_color")?,
            },
            multiplier: all.number("constant_volume_color_multiplier")?,
            opacity: all.opacity()?,
            attenuation: all.number("attenuation_scale")?,
            moves: all.three("move_direction")?,
            tile: all.number("uv_tile")?,
        })
    }
}

impl<'bytes> Distortion<'bytes> {
    fn parse(name: &str, all: &mut Parameters<'_, 'bytes>) -> Parsed<Self> {
        Ok(Self {
            texture: all.texture("texture_distortion")?,
            scale: all.three("distortion_scale")?,
            fade: all.when("use_angle_depended_attenuation", Parameters::angle_fade)?,
            movement: match name {
                "distortion_default" => {
                    DistortionMovement::Pictures(all.when("use_sequence", Parameters::sequence)?)
                }
                "distortion_panner" => DistortionMovement::Slides(all.three("panner")?),
                _ => return Err(no_effect("distortion effect", name)),
            },
        })
    }
}
