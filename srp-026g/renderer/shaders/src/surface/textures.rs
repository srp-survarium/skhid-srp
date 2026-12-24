// SPDX-License-Identifier: GPL-3.0-or-later
//! The textures of a surface.

crate::slots::slots! {
    /// A place for a texture in the material's group.
    enum Slot {
        Base = "t_base", White;
        // x and y are 0 and z is 1.
        Normal = "t_normal", Half;
        Roughness = "t_roughness", Black;
        Fresnel = "t_fresnel", Black;
        Specular = "t_specular", Black;
        DetailNormal = "t_detail_normal", Half;
        Translucency = "t_translucency", Black;
        Emission = "t_emission", White;
        SecondBase = "t_second_base", White;
        SecondNormal = "t_second_normal", Half;
        Mask = "t_mask", Black;
    }
    /// One thing for each slot.
    struct BySlot;
}
