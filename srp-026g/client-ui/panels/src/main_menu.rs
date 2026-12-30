use super::*;
pub mod buttons;
pub mod constants;
pub mod controls;
pub mod controls_controls;
pub mod controls_managers;
pub mod main_menu_fla;
pub mod menu;
pub mod messages;
pub mod options;
pub mod symbols;
mod video;

// The game sends the hints and application notices in this order.
// Use exactly the same commands for the controls and the callback filter.
pub const VIDEO_EFFECTS: [&std::ffi::CStr; 6] = [
    c"srp_sun_contact",
    c"srp_specular_aa",
    c"srp_wide_bloom",
    c"srp_smooth_reflections",
    TONE_MAPPING,
    HDR_OUTPUT,
];

const TONE_MAPPING: &std::ffi::CStr = c"srp_tone_mapping";
const HDR_OUTPUT: &std::ffi::CStr = c"srp_hdr_output";
