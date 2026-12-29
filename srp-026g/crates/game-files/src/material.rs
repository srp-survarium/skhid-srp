// SPDX-License-Identifier: GPL-3.0-or-later
//! A material: `material_instances/<name>.material`.
//!
//! It has one effect for each stage of the frame it is drawn in: a solid thing one for the G-buffer, a lens three. An
//! effect's fields are read as its compile function reads them; the addresses are of those functions. A texture is here
//! only where its switch is on, since many files name a missing one behind a switch that is off.

mod read;
#[cfg(test)]
mod tests;
mod textures;

pub use read::{DEAD, OURS, SENT_AND_NOT_READ};

use crate::names::TextureName;
use crate::space::{Authored, Degrees, Hertz, Metres, Own, Point, UvPerSecond};

/// At least one stage is there.
#[derive(Clone, Debug, PartialEq)]
pub struct Material<'bytes> {
    pub solid: Option<Solid<'bytes>>,
    pub decal: Option<Decal<'bytes>>,
    pub lit: Option<Sided<Lit<'bytes>>>,
    pub forward: Option<Forward<'bytes>>,
    pub distortion: Option<Sided<Distortion<'bytes>>>,
    /// `debug`: the editor's wires.
    pub wires: Option<Authored>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sides {
    One,
    Two,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sided<Effect> {
    pub sides: Sides,
    pub effect: Effect,
}

/// The stage `g_stage`: what the G-buffer, the depth and the shadows are drawn with.
#[derive(Clone, Debug, PartialEq)]
pub struct Solid<'bytes> {
    pub casts: Casts,
    /// The vertices besides a still model's that it is made for (0x135D0E..0x135DB7).
    pub also_for: MadeFor,
    pub look: Look<'bytes>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Casts {
    NoShadow,
    Shadow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MadeFor {
    pub coloured: bool,
    pub skinned: bool,
    pub particles: bool,
    pub grass: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Look<'bytes> {
    Surface(Box<Surface<'bytes>>),
    Terrain(Box<Terrain<'bytes>>),
}

/// `g_stage_default` (0x1DDD50).
#[derive(Clone, Debug, PartialEq)]
pub struct Surface<'bytes> {
    pub sides: Sides,
    pub base: Paint<'bytes>,
    pub tint: Option<Tint<'bytes>>,
    pub cut: Cut<'bytes>,
    pub layers: Layers<'bytes>,
    /// From the texture's green.
    pub roughness: Amount<'bytes, Roughness>,
    /// From the texture's green.
    pub fresnel: Amount<'bytes, Reflectance>,
    /// The specular light's colour and what it is multiplied by. Only the red of the product is used (0x1E00A8).
    pub specular: (Authored, [f32; 3]),
    /// Multiplies the specular light, from the texture's red.
    pub specular_map: Option<Mapped<'bytes, f32>>,
    pub normal: Option<TextureName<'bytes>>,
    pub detail_normal: Option<DetailNormal<'bytes>>,
    pub detail_colour: Option<DetailColour<'bytes>>,
    /// Its red is the share of light that comes through from behind.
    pub translucency: Option<TextureName<'bytes>>,
    pub emission: Option<Emission<'bytes>>,
    pub rim: Option<Rim>,
    pub drift: Option<Drift>,
    pub relief: Option<Relief<'bytes>>,
    pub wind: Wind,
    pub skin: Option<Skin<'bytes>>,
    pub blended_over: Option<BlendedOver<'bytes>>,
    pub waves: Option<Waves<'bytes>>,
    pub sequence: Option<SurfaceSequence>,
    pub displacement: Option<Displacement<'bytes>>,
}

/// A texture's colour, or white, times a colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Paint<'bytes> {
    pub texture: Option<TextureName<'bytes>>,
    pub colour: Authored,
}

/// A number for a whole surface, or a range that a texture goes through.
#[derive(Clone, Debug, PartialEq)]
pub enum Amount<'bytes, T> {
    Same(T),
    Mapped(Mapped<'bytes, T>),
}

/// `from` where the texture is 0, `to` where it is 1. `from` can be the greater.
#[derive(Clone, Debug, PartialEq)]
pub struct Mapped<'bytes, T> {
    pub texture: TextureName<'bytes>,
    pub from: T,
    pub to: T,
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Roughness(pub f32);

/// The share of light reflected straight on.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Reflectance(pub f32);

/// A second colour where a mask's red says.
#[derive(Clone, Debug, PartialEq)]
pub struct Tint<'bytes> {
    pub mask: TextureName<'bytes>,
    pub by: TintBy,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TintBy {
    Colour(Authored),
    /// The base colour's hue turned, in half turns (0x1DE474..0x1DE49C).
    Hue(f32),
}

/// What cuts holes. The files combine the two.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut<'bytes> {
    /// Nothing is drawn where the base's alpha is less. Some files have about -21,000 and cut nothing.
    pub below: Option<CutBelow>,
    /// `use_olta`: a texture whose alpha is a pattern of holes.
    pub pattern: Option<TextureName<'bytes>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutBelow {
    pub alpha: f32,
    /// The second layer's alpha counts too, by its weight. Only with [`Layers::Two`] (0x1DE1F4..0x1DE1FF).
    pub of_both_layers: bool,
}

/// Where a mesh has a weight a vertex (0x1DE124): its colour's alpha, or its UV without a colour.
#[derive(Clone, Debug, PartialEq)]
pub enum Layers<'bytes> {
    One,
    Two(Second<'bytes>),
    /// The surface has a hole where the weight is small.
    Torn(Weight<'bytes>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Second<'bytes> {
    pub base: TextureName<'bytes>,
    pub normal: Option<TextureName<'bytes>>,
    pub tile: f32,
    pub weight: Weight<'bytes>,
}

/// `saturate(pow(|w|, (1 - mask)² * falloff) * strength)`. Some files have a strength of about -21,000 or -3.4e7.
#[derive(Clone, Debug, PartialEq)]
pub struct Weight<'bytes> {
    pub falloff: f32,
    pub strength: f32,
    pub mask: Option<TiledMask<'bytes>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TiledMask<'bytes> {
    pub texture: TextureName<'bytes>,
    pub scale: f32,
    pub turn: Degrees,
}

/// Added to the normal's x and y, times `(1 - roughness)²`.
#[derive(Clone, Debug, PartialEq)]
pub struct DetailNormal<'bytes> {
    pub texture: TextureName<'bytes>,
    pub scale: f32,
    pub tile: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DetailColour<'bytes> {
    pub texture: TextureName<'bytes>,
    /// Still models read the texture at (0, 0) and no other place.
    pub tile: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Emission<'bytes> {
    pub paint: Paint<'bytes>,
    /// On the colour after it was made light.
    pub multiplier: f32,
    pub flicker: Option<Flicker>,
}

/// `(sin(2π · frequency · t) / 2 + 1) · intensity`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flicker {
    pub frequency: Hertz,
    pub intensity: f32,
}

/// `use_fuzziness`: light along the outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rim {
    pub saturation: f32,
    pub multiplier: f32,
    /// Up to 1 it pulses.
    pub power: f32,
}

/// `use_uv_scrolling`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drift {
    pub all: UvPerSecond,
    pub normal: UvPerSecond,
    pub emission: UvPerSecond,
}

/// `use_parallax`.
#[derive(Clone, Debug, PartialEq)]
pub struct Relief<'bytes> {
    pub heights: TextureName<'bytes>,
    pub scale: f32,
}

/// `wind_motion` (0x1DE604).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wind {
    Still,
    /// 1: the leaves and branches of a mesh with colours bend, any other mesh sways as a whole.
    BendsOrSways(Bending),
    /// 2: the whole model.
    Sways(Bending),
    /// 3, in five materials. How the passes differ in it is an open question of the notes (shaders.md, 9).
    Third(Bending),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bending {
    pub frequency: f32,
    pub leaf: f32,
    pub branch: f32,
    /// Only the shadows' joined program takes it. 1 without one (0x1DF60F on).
    pub shadow_scale: f32,
}

/// `use_subsurface_scattering` (0x136821, 0x1E14E5).
#[derive(Clone, Debug, PartialEq)]
pub struct Skin<'bytes> {
    pub mask: Option<TextureName<'bytes>>,
    pub thickness: Option<TextureName<'bytes>>,
}

/// `use_alphablended_normal`: a second pair of textures laid over by the alpha of the vertex's colour.
#[derive(Clone, Debug, PartialEq)]
pub struct BlendedOver<'bytes> {
    pub normal: TextureName<'bytes>,
    pub base: TextureName<'bytes>,
}

/// `use_normal_waves`.
#[derive(Clone, Debug, PartialEq)]
pub struct Waves<'bytes> {
    pub texture: TextureName<'bytes>,
    pub speed: f32,
    pub intensity: f32,
    pub tile: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceSequence {
    pub pictures: Sequence,
    pub normals_only: bool,
}

/// `use_displacement`.
#[derive(Clone, Debug, PartialEq)]
pub struct Displacement<'bytes> {
    pub texture: TextureName<'bytes>,
    pub scale: f32,
    pub tile: f32,
    pub pictures: Sheet,
}

/// A texture that is a sheet of pictures shown one after another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    pub columns: i32,
    pub rows: i32,
    /// Sheets a second.
    pub speed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sequence {
    pub sheet: Sheet,
    /// The picture it begins with.
    pub first: i32,
}

/// `g_stage_terrain` (0x1E47C0): four layers by the four channels of a mask.
#[derive(Clone, Debug, PartialEq)]
pub struct Terrain<'bytes> {
    pub mask: TextureName<'bytes>,
    pub layers: [TerrainLayer<'bytes>; 4],
    /// `None` where `use_tdetail` is off.
    pub details: Option<[TerrainDetail<'bytes>; 2]>,
    pub blend: TerrainBlend,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TerrainLayer<'bytes> {
    pub base: TextureName<'bytes>,
    pub normal: Option<TextureName<'bytes>>,
    pub height: Option<TextureName<'bytes>>,
    pub tile: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TerrainDetail<'bytes> {
    pub texture: TextureName<'bytes>,
    pub tile: f32,
}

/// `terrain_blend_mode` (0x1E48AC). What the two do to the picture is in the shader and not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TerrainBlend {
    Zero,
    One,
}

/// `decals_default` (0x1E3070).
#[derive(Clone, Debug, PartialEq)]
pub struct Decal<'bytes> {
    pub base: Paint<'bytes>,
    pub alpha: f32,
    pub normal: Option<TextureName<'bytes>>,
    pub normal_mask: Option<TextureName<'bytes>>,
    pub normal_multiplier: [f32; 3],
    pub on_the_geometry: bool,
    pub smoothness: DecalAmount<'bytes>,
    pub fresnel: DecalAmount<'bytes>,
    pub specular: DecalAmount<'bytes>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DecalAmount<'bytes> {
    Same(f32),
    Mapped(TextureName<'bytes>),
}

/// The stage `lighting`: seen through, and lit.
#[derive(Clone, Debug, PartialEq)]
pub enum Lit<'bytes> {
    Glass(Box<Glass<'bytes>>),
    Smoke(Box<Smoke<'bytes>>),
}

/// `lighting_default` (0x1D9A00).
#[derive(Clone, Debug, PartialEq)]
pub struct Glass<'bytes> {
    pub blend: Blend,
    pub base: Paint<'bytes>,
    pub normal: Option<TextureName<'bytes>>,
    pub roughness: Amount<'bytes, Roughness>,
    pub fresnel: Amount<'bytes, Reflectance>,
    pub specular: (Authored, [f32; 3]),
    pub opacity: Opacity<'bytes>,
    pub edges: Edges,
    pub sequence: Option<Sequence>,
}

/// `particle_lighting` (0x1DB170).
#[derive(Clone, Debug, PartialEq)]
pub struct Smoke<'bytes> {
    pub base: Paint<'bytes>,
    pub normal: Option<TextureName<'bytes>>,
    pub opacity: Opacity<'bytes>,
    pub edges: Edges,
    pub fades_by_angle: bool,
    pub warp: Option<Warp<'bytes>>,
}

/// The stage `forward`: seen through or drawn over, without light.
#[derive(Clone, Debug, PartialEq)]
pub struct Forward<'bytes> {
    pub sides: Sides,
    /// Drawn before the picture is distorted, and not after.
    pub before_distortion: bool,
    /// Drawn into the G-buffer as well (0x135F24).
    pub into_gbuffer: bool,
    pub look: ForwardLook<'bytes>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ForwardLook<'bytes> {
    /// `forward_default` (0x1D8F40).
    Unlit(Box<Unlit<'bytes>>),
    /// `forward_fire_fresnel` (0x1DC9B0).
    Fire(Glow<'bytes>),
    /// `forward_default_subuv` (0x1E2250).
    Sprite(Glow<'bytes>),
    /// `forward_default_view_angle_dependent` (0x1E6870).
    ByAngle(Glow<'bytes>, AngleFade),
    /// `forward_volume_cone_base` (0x1DD410).
    Cone(Volume<'bytes>),
    /// `forward_volume_sphere_base` (0x1DD0F0).
    Ball(Volume<'bytes>),
    /// `forward_default_simpe_water` (0x1E5FE0).
    Water(Water),
    /// `sky_sphere_default` (0x1E6490).
    SkyDome(SkyDome<'bytes>),
    /// `forward_sky` (0x1DB810).
    Sky(Sky<'bytes>),
    /// `forward_fake_translucency` (0x1E1F70).
    FalseTranslucency(FalseTranslucency<'bytes>),
    /// `forward_sphere_projection` (0x1E6CD0).
    OntoSphere(Box<OntoSphere<'bytes>>),
}

/// `blend_mode` (0x1CD0B0, the table 0x1CD36C): how a colour with its alpha meets the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Blend {
    /// Replaces it, and writes depth.
    Opaque,
    /// `colour · alpha + picture · (1 - alpha)`.
    Over,
    /// `colour · alpha + picture`.
    Add,
    /// `picture · colour`.
    Multiply,
    /// `picture - colour`.
    Subtract,
}

/// What the effects without light have in common.
#[derive(Clone, Debug, PartialEq)]
pub struct Glow<'bytes> {
    pub blend: Blend,
    pub paint: Paint<'bytes>,
    /// On the colour after it was made light.
    pub multiplier: f32,
    pub opacity: Opacity<'bytes>,
    pub edges: Edges,
    pub warp: Option<Warp<'bytes>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Unlit<'bytes> {
    pub glow: Glow<'bytes>,
    pub fade: Option<AngleFade>,
    pub sequence: Option<Sequence>,
}

/// A texture's share, or all, times a number that can be over 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Opacity<'bytes> {
    pub texture: Option<TextureName<'bytes>>,
    pub multiplier: f32,
}

/// Whether it fades where it meets what stands in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edges {
    Hard,
    Soft,
}

/// `use_uv_distortion`: a texture read twice, moving two ways, shifts the UV.
#[derive(Clone, Debug, PartialEq)]
pub struct Warp<'bytes> {
    pub texture: TextureName<'bytes>,
    pub multiplier: f32,
    pub tile: f32,
    pub moves: [[f32; 3]; 2],
}

/// Fades by the angle between the surface and the eye, to this power.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AngleFade {
    pub power: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Volume<'bytes> {
    pub blend: Blend,
    pub sides: VolumeSides,
    pub paint: Paint<'bytes>,
    pub multiplier: f32,
    pub opacity: Opacity<'bytes>,
    pub attenuation: f32,
    pub moves: [f32; 3],
    pub tile: f32,
}

/// `cull_mode`, whose number is Direct3D's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VolumeSides {
    /// The file has none, and [`Forward::sides`] counts (0x1CD0D4..0x1CD10E).
    AsTheStage,
    /// 1: both sides, whatever the stage says.
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    pub fog: Authored,
    pub fog_density: f32,
    pub foam: f32,
    pub soft_intersection: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SkyDome<'bytes> {
    pub texture: TextureName<'bytes>,
    pub turn: Degrees,
    pub fog: SkyFog,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sky<'bytes> {
    pub texture: TextureName<'bytes>,
    pub colour: Authored,
    pub multiplier: f32,
    pub fog: SkyFog,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyFog {
    pub power: f32,
    pub up_to: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FalseTranslucency<'bytes> {
    pub base: TextureName<'bytes>,
    pub translucency: TextureName<'bytes>,
    pub ramp: Authored,
    pub multiplier: f32,
    pub power: f32,
    pub distortion: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OntoSphere<'bytes> {
    pub glow: Glow<'bytes>,
    pub sequence: Option<Sequence>,
    pub centre: Point<Own>,
    pub radius: Metres,
    pub colour: Authored,
    pub blend_up: f32,
    pub blend_down: f32,
}

/// The stage `distortion`: shifts the picture behind it.
#[derive(Clone, Debug, PartialEq)]
pub struct Distortion<'bytes> {
    pub texture: TextureName<'bytes>,
    pub scale: [f32; 3],
    pub fade: Option<AngleFade>,
    pub movement: DistortionMovement,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DistortionMovement {
    /// `distortion_default` (0x1DD790).
    Pictures(Option<Sequence>),
    /// `distortion_panner` (0x1DDAF0).
    Slides([f32; 3]),
}
