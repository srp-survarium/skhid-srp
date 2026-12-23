//! The frame's environment on its way to the renderer (the sun's colour,
//! clouds, fog, colour grading, blur), for patch 496: blended by the game
//! from the map's project and the effects at play, handed over by value and
//! made anew the next frame, so a change to it lasts one frame.

use core::sync::atomic::{AtomicU32, Ordering};

use super::context::Context;
use super::resources::KeptTexture;
use super::world::{GameWorld, floats, read, write_floats};
use crate::raw;

/// The most colour gradings an environment blends.
const GRADINGS: usize = 4;

/// The environment of a frame of a match, at `environment.blended`.
pub struct FrameEnvironment<'t> {
    environment: raw::EnvironmentProperties,
    pub world: GameWorld<'t>,
}

/// The blurs and the bloom of a frame, as the environment names them.
#[derive(Clone, Copy)]
pub struct FrameBlur {
    pub bloom_ratio: f32,
    pub channel_amount: f32,
    pub channel_power: f32,
    pub radial_amount: f32,
    pub radial_intensity: f32,
    pub radial_power: f32,
}

impl<'t> FrameEnvironment<'t> {
    /// None for a scene that is not the game world's (the lobby's), or a
    /// world without a match.
    pub fn at_blended(ctx: &'t Context<'_>) -> Option<FrameEnvironment<'t>> {
        // SAFETY: the context is this site's: the presenter, its environment
        // inside it and the scene it blends for, alive on the game's thread.
        // The scene is only compared with the static game's world by address
        // before it is read as one.
        unsafe {
            let presenter = raw::site::environment_blended::presenter(ctx)?;
            let world = raw::image::game().world();
            if presenter.scene()?.address() != world.address() {
                return None;
            }
            world.pvp_match()?;
            Some(FrameEnvironment { environment: presenter.environment(), world: GameWorld::of(world, ctx.thread()) })
        }
    }

    /// The listener's place this frame.
    pub fn listener(&self) -> [f32; 3] {
        // SAFETY: three f32 of the live world.
        unsafe { floats(self.world.this.listener()) }
    }

    /// The colours of the light, the clouds and the fog, each through `turn`.
    pub fn recolor(&mut self, turn: impl Fn([f32; 3]) -> [f32; 3]) {
        let e = self.environment;
        // SAFETY: each is three f32 of the environment, the hook's to write.
        unsafe {
            for at in [e.sun_red(), e.clouds_color(), e.clouds_fog_color(), e.mie_fog_color()] {
                write_floats(at, turn(floats(at)));
            }
        }
    }

    /// The clouds' own light and the sky's on them, times `by`.
    pub fn light_clouds(&mut self, by: f32) {
        let e = self.environment;
        // SAFETY: as recolor's; the skylight is one f32.
        unsafe {
            write_floats(e.clouds_color(), floats::<3>(e.clouds_color()).map(|c| c * by));
            *e.clouds_skylight() = read(e.clouds_skylight()) * by;
        }
    }

    /// Adds `texture` to the frame's colour gradings with `weight` of the
    /// whole (0 to 1), the others keeping the rest. All four in use by the
    /// game: they stay as they are.
    pub fn grade(&mut self, texture: KeptTexture, weight: f32) {
        let e = self.environment;
        // SAFETY: the environment's four slots and weights, the hook's to
        // write; a slot past the count holds no texture (the environment is
        // made anew each frame), and the reference added is the slot's, let
        // go with the environment (0x15E470).
        unsafe {
            let count = read(e.grading_count()) as usize;
            if count >= GRADINGS {
                return;
            }
            let mut weights: [f32; GRADINGS] = floats(e.grading_weights());
            weights[..count].iter_mut().for_each(|w| *w *= 1.0 - weight);
            weights[count] = weight;
            write_floats(e.grading_weights(), weights);
            AtomicU32::from_ptr(texture.0.references()).fetch_add(1, Ordering::AcqRel);
            e.color_gradings().at(count).set_texture(Some(texture.0));
            *e.grading_count() = count as u32 + 1;
            *e.use_color_grading() = 1;
        }
    }

    /// Blurs the frame, where the game's own effects do not blur it more.
    pub fn blur(&mut self, blur: FrameBlur) {
        let e = self.environment;
        // SAFETY: the environment's words, the hook's to write.
        unsafe {
            *e.use_channel_blur() = 1;
            *e.use_radial_blur() = 1;
            for (at, value) in [
                (e.bloom_ratio(), blur.bloom_ratio),
                (e.channel_blur_amount(), blur.channel_amount),
                (e.channel_blur_power(), blur.channel_power),
                (e.radial_blur_amount(), blur.radial_amount),
                (e.radial_blur_intensity(), blur.radial_intensity),
                (e.radial_blur_power(), blur.radial_power),
            ] {
                *at = read(at).max(value);
            }
        }
    }
}
