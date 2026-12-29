// SPDX-License-Identifier: GPL-3.0-or-later
//! The textures of a material, for a host that loads them.

use super::*;

impl<'bytes> Material<'bytes> {
    /// Every texture the material asks for, in no order. One can come twice.
    pub fn textures(&self) -> Vec<&TextureName<'bytes>> {
        let mut all = Textures(Vec::new());
        match &self.solid {
            None => {}
            Some(Solid { look, .. }) => match look {
                Look::Surface(surface) => all.surface(surface),
                Look::Terrain(terrain) => all.terrain(terrain),
            },
        }
        if let Some(decal) = &self.decal {
            all.paint(&decal.base);
            all.maybe(&decal.normal);
            all.maybe(&decal.normal_mask);
            for amount in [&decal.smoothness, &decal.fresnel, &decal.specular] {
                if let DecalAmount::Mapped(texture) = amount {
                    all.0.push(texture);
                }
            }
        }
        match self.lit.as_ref().map(|lit| &lit.effect) {
            None => {}
            Some(Lit::Glass(glass)) => {
                all.paint(&glass.base);
                all.maybe(&glass.normal);
                all.amount(&glass.roughness);
                all.amount(&glass.fresnel);
                all.maybe(&glass.opacity.texture);
            }
            Some(Lit::Smoke(smoke)) => {
                all.paint(&smoke.base);
                all.maybe(&smoke.normal);
                all.maybe(&smoke.opacity.texture);
                all.0.extend(smoke.warp.iter().map(|warp| &warp.texture));
            }
        }
        match self.forward.as_ref().map(|forward| &forward.look) {
            None | Some(ForwardLook::Water(_)) => {}
            Some(ForwardLook::Unlit(unlit)) => all.glow(&unlit.glow),
            Some(ForwardLook::OntoSphere(sphere)) => all.glow(&sphere.glow),
            Some(
                ForwardLook::Fire(glow) | ForwardLook::Sprite(glow) | ForwardLook::ByAngle(glow, _),
            ) => all.glow(glow),
            Some(ForwardLook::Cone(volume) | ForwardLook::Ball(volume)) => {
                all.paint(&volume.paint);
                all.maybe(&volume.opacity.texture);
            }
            Some(ForwardLook::SkyDome(dome)) => all.0.push(&dome.texture),
            Some(ForwardLook::Sky(sky)) => all.0.push(&sky.texture),
            Some(ForwardLook::FalseTranslucency(leaf)) => {
                all.0.extend([&leaf.base, &leaf.translucency]);
            }
        }
        all.0
            .extend(self.distortion.iter().map(|stage| &stage.effect.texture));
        all.0
    }
}

struct Textures<'a, 'bytes>(Vec<&'a TextureName<'bytes>>);

impl<'a, 'bytes> Textures<'a, 'bytes> {
    fn maybe(&mut self, texture: &'a Option<TextureName<'bytes>>) {
        self.0.extend(texture);
    }

    fn paint(&mut self, paint: &'a Paint<'bytes>) {
        self.maybe(&paint.texture);
    }

    fn amount<T>(&mut self, amount: &'a Amount<'bytes, T>) {
        if let Amount::Mapped(mapped) = amount {
            self.0.push(&mapped.texture);
        }
    }

    fn glow(&mut self, glow: &'a Glow<'bytes>) {
        self.paint(&glow.paint);
        self.maybe(&glow.opacity.texture);
        self.0.extend(glow.warp.iter().map(|warp| &warp.texture));
    }

    fn surface(&mut self, surface: &'a Surface<'bytes>) {
        self.paint(&surface.base);
        self.0.extend(surface.tint.iter().map(|tint| &tint.mask));
        self.maybe(&surface.cut.pattern);
        let weight = match &surface.layers {
            Layers::One => None,
            Layers::Two(second) => {
                self.0.push(&second.base);
                self.maybe(&second.normal);
                Some(&second.weight)
            }
            Layers::Torn(weight) => Some(weight),
        };
        let mask = weight.and_then(|weight| weight.mask.as_ref());
        self.0.extend(mask.map(|mask| &mask.texture));
        self.amount(&surface.roughness);
        self.amount(&surface.fresnel);
        self.0
            .extend(surface.specular_map.iter().map(|map| &map.texture));
        self.maybe(&surface.normal);
        self.0
            .extend(surface.detail_normal.iter().map(|detail| &detail.texture));
        self.0
            .extend(surface.detail_colour.iter().map(|detail| &detail.texture));
        self.maybe(&surface.translucency);
        if let Some(emission) = &surface.emission {
            self.paint(&emission.paint);
        }
        self.0
            .extend(surface.relief.iter().map(|relief| &relief.heights));
        if let Some(skin) = &surface.skin {
            self.maybe(&skin.mask);
            self.maybe(&skin.thickness);
        }
        if let Some(over) = &surface.blended_over {
            self.0.extend([&over.normal, &over.base]);
        }
        self.0
            .extend(surface.waves.iter().map(|wave| &wave.texture));
        self.0
            .extend(surface.displacement.iter().map(|moved| &moved.texture));
    }

    fn terrain(&mut self, terrain: &'a Terrain<'bytes>) {
        self.0.push(&terrain.mask);
        for layer in &terrain.layers {
            self.0.push(&layer.base);
            self.maybe(&layer.normal);
            self.maybe(&layer.height);
        }
        let details = terrain.details.iter().flatten();
        self.0.extend(details.map(|detail| &detail.texture));
    }
}
