#!/usr/bin/env bash
# check.sh <main_menu.swf> <hud.swf> [work dir]: the Settings' hit marker list and "Hide player
# scores" (exe patch 83, docs/notes/hide-hit-markers-scores.md) in Ruffle, on a private CPU-only
# virtual display:
# - SettingsHarness.as: the HUD group (its heading, the two checkboxes) from the exe's answers, the
#   Gameplay tab's two columns (Friends, HUD; Crosshair, Language, Quest progress), a toggle of each
#   pending until Apply, Cancel, the tabs, every dictionary's labels (inside the panel, their glyphs)
#   and the field of view group under the HUD group (patch 83's uro_fov: the stock slider, its heading in the headings' look, Apply, Cancel);
#   and its crosshair and minimap position choices (inside their lists); the Graphics tab's
#   Renderer list (docs/notes/dxvk-option.md: under Monitor, the rows under it
#   moved, every dictionary's label in the column, Apply, Cancel) and its Vulkan options... button under it: disabled
#   while the list shows DirectX 11, its panel over the column (the five options, every dictionary's texts
#   inside it), closed by a press outside it or Esc, each option pending until Apply, Cancel; the window's restart note beside Apply (every dictionary's
#   text left of Apply in two lines at most) while a saved setting (the Renderer's, the Language's) is not the running one, on every tab;
# - SettingsHarness.as also: patch 219's Weapon view (docs/notes/weapon-view-settings.md): the tab's standard
#   button under the field of view, its window in the Settings' skin (Key bindings' frame, title and close
#   button) at 1280x720 and the movie scaled 1.5, the tab's slider and checkbox look, every dictionary's labels
#   and note inside it, Apply, Cancel, Esc, the checkbox greying the angles; its preview (the slider moved picks
#   its view, the tabs, the held and world scales, the distance's crossfade, every dictionary's tab names
#   fitting); screenshots settings-weapon-view.png and settings-weapon-view-2x.png (the movie scaled 2, the red dot);
# - SettingsHarness.as also: "Start oxygen tank on respawn" (exe patch 252, docs/notes/tank-autostart.md): the
#   left column's last row a step under the Language list, from the exe's answer, every dictionary's label inside
#   the column above the window's bottom, a toggle pending until Apply, Cancel;
# - SettingsHarness.as also: the Graphics tab's "Performance readout" (exe patch 285, docs/notes/perf-readout.md):
#   a quality row's step under the right column's last row, from the exe's answer, every dictionary's label inside
#   the column above the window's bottom, a toggle pending until Apply, Cancel;
# - HudHarness.as: the crosshair's hit marker: all, a kill's mark only, none (a kill through a wall,
#   exe patch 167, as a kill's mark only); the Tab list off as today,
#   on names only, each team by clan tag then name (clanless next, bots last; case-insensitive);
#   the Tab map's names with Alt, and "Names on map" reversing Alt; "Names on minimap" the corner minimap's, Alt not changing them.
# - SettingsHarness.as also: the controls tab's "Lock vertical sensitivity" and its slider (exe
#   patch 112, docs/notes/mouse-pitch.md): locked it follows the main slider x 0.5625, unlocked it is its own;
#   both sliders at their borders (0.01, 10), Apply and the exe's answers there.
# Screenshots into the work dir: settings.png (at rest), settings-checked.png (a toggle, Apply
# enabled), settings-crosshair-open.png, settings-hit-markers-open.png, settings-minimap-open.png, settings-graphics.png (Vulkan picked),
# settings-vulkan.png (its options' panel open), settings-hint.png (an option's hint),
# settings-renderer-open.png (the Renderer list open); the Graphics shots draw checkbox labels centred on their
# box, as Scaleform does (Ruffle draws them at their field's top),
# settings-controls-off.png, settings-controls-on.png, kill-marker.png (Kill marker only, a kill), list-scores.png, list-names.png,
# perf-readout.png (the performance readout, English and Russian). Exits 0 when both say
# pass. No game, no server.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
menu=$(readlink -f "$1")
# With --display-hints only the Graphics hover tips run (every hinted row, every language), on the rebuilt menu alone;
# screenshots of the Antialiasing, Ambient occlusion and 3D render scale rows' (display-hint-<row>[-ru].png) and of
# Extra effects on Baked occlusion into the work dir.
if [[ $2 != --display-hints ]]; then hud=$(readlink -f "$2"); fi
. "$here/../ruffle_harness.sh"
harness_work "${3:-}"

# Every dictionary's texts of the HUD group and the Language choice (SettingsHarness.check), as JSON.
texts=$("${PYTHON:-python3}" - "$here/../../client-patches" <<'PY'
import json, sys
sys.path.insert(0, sys.argv[1])
from localization_026g import CATALOG, LANGUAGES, read_translations
keys = ('st_srp_hit_markers_all', 'st_srp_hide_scores_option', 'st_srp_options_hud', 'st_srp_language_option',
        'st_srp_language_restart', 'st_srp_hide_quests_option', 'st_srp_crosshair_dynamic', 'st_srp_crosshair_static',
        'st_srp_crosshair_hidden', 'st_srp_static_minimap_option', 'st_minimap_off', 'st_minimap_bottom', 'st_minimap_top',
        'st_srp_map_names_option', 'st_srp_renderer_option', 'st_srp_renderer_dx11', 'st_srp_renderer_dxvk',
        'st_srp_mouse_lock_option', 'st_srp_mouse_vertical_option', 'st_srp_vulkan_options',
        'st_srp_vulkan_frame_limit', 'st_srp_vulkan_off', 'st_srp_vulkan_low_latency', 'st_srp_vulkan_tear_free',
        'st_srp_vulkan_dedicated_gpu', 'st_srp_vulkan_overlay', 'st_srp_vulkan_overlay_fps',
        'st_srp_vulkan_overlay_frametimes', 'st_srp_vulkan_overlay_full', 'st_srp_world_fov_option',
        'st_srp_vulkan_frame_limit_hint', 'st_srp_vulkan_overlay_hint', 'st_srp_vulkan_low_latency_hint',
        'st_srp_vulkan_tear_free_hint', 'st_srp_vulkan_dedicated_gpu_hint', 'st_srp_hit_markers_kill',
        'st_srp_hit_markers_hidden', 'st_srp_weapon_view_heading', 'st_srp_weapon_fov_option',
        'st_srp_weapon_fov_aimed_option', 'st_srp_weapon_fov_scope_option', 'st_srp_weapon_fov_world_option',
        'st_srp_sight_distance_option', 'st_srp_sight_distance_note', 'st_srp_unit_cm', 'st_srp_weapon_view_iron',
        'st_srp_weapon_view_red_dot', 'st_srp_weapon_view_scope', 'st_srp_weapon_view_hip',
        'st_srp_tank_autostart_option', 'st_srp_minimap_names_option', 'st_srp_key_bindings', 'st_srp_keys_movement',
        'st_srp_keys_combat', 'st_srp_keys_items', 'st_srp_keys_talk', 'st_srp_keys_interface',
        'st_srp_borderless_hint', 'st_srp_vsync_hint', 'st_srp_borderless_option', 'st_srp_perf_readout_option',
        'st_srp_hud_perf_frame', 'st_srp_hud_perf_cpu', 'st_srp_hud_perf_gpu', 'st_srp_hud_perf_memory',
        'st_srp_hud_perf_limit_cap', 'st_srp_hud_perf_limit_memory', 'st_srp_hud_perf_limit_gpu',
        'st_srp_hud_perf_limit_gpu_vsync', 'st_srp_hud_perf_limit_game', 'st_srp_hud_perf_limit_render',
        'st_srp_hud_perf_limit_none', 'st_srp_hud_perf_limit_vsync', 'st_srp_hud_perf_limit_outside',
        'st_srp_hud_perf_ms', 'st_srp_hud_perf_worst',
        # the Graphics rows' hints, in patch 83's TEXTS order (SettingsHarness.GRAPHICS_HINT on)
        'st_srp_resolution_hint', 'st_srp_fullscreen_hint', 'st_srp_antialiasing_hint', 'st_srp_graphics_preset_hint',
        'st_srp_shadow_quality_hint',
        'st_srp_lighting_quality_hint', 'st_srp_shading_quality_hint',
        'st_srp_post_process_quality_hint', 'st_srp_ao_quality_hint', 'st_srp_particles_quality_hint',
        'st_srp_motion_blur_quality_hint', 'st_srp_distance_detail_hint',
        'st_srp_texture_filtering_hint', 'st_srp_renderer_hint',
        'st_srp_perf_readout_hint', 'st_srp_render_scale_hint', 'st_srp_occlusion_hint',
        'st_srp_sun_contact_hint', 'st_srp_specular_aa_hint', 'st_srp_wide_bloom_hint',
        'st_srp_smooth_reflections_hint', 'st_srp_tone_mapping_hint', 'st_srp_hdr_output_hint',
        'st_srp_effects_button', 'st_srp_effects_back',
        'st_srp_occlusion', 'st_srp_occlusion_accurate', 'st_srp_occlusion_fast',
        'st_srp_sun_contact_option', 'st_srp_specular_aa_option', 'st_srp_wide_bloom_option',
        'st_srp_smooth_reflections_option', 'st_srp_tone_mapping', 'st_srp_tone_mapping_classic',
        'st_srp_tone_mapping_filmic', 'st_srp_hdr_output', 'st_options_off', 'st_options_on',
        'st_srp_effects_apply', 'st_srp_effects_apply', 'st_srp_effects_apply', 'st_srp_effects_apply', 'st_srp_effects_apply', 'st_srp_language_restart',
        # SettingsHarness.NEEDS on
        'st_srp_needs', 'st_antialiasing_option', 'st_post_process_options', 'st_ambient_occlusion_options',
        'st_lightning_quality_option', 'st_motion_blur_amount_options', 'st_options_minimum', 'st_options_low', 'st_options_medium',
        'st_options_high', 'st_options_fxaa', 'st_options_2taa', 'st_options_ssao', 'st_options_hbao', 'st_options_ssdo',
        'st_srp_render_scale')
catalogs = (read_translations(CATALOG / f'{name}.tsv') for name, *_ in LANGUAGES)
# patch 83 sends the Antialiasing and the Ambient occlusion rows' hints with each choice's line under them, in the
# row's order (hud_options.rs choices_hint)
CHOICES = {'st_srp_antialiasing_hint': ('st_srp_aa_off_hint', 'st_srp_aa_fxaa_hint', 'st_srp_aa_smaa_hint',
                                        'st_srp_aa_smaa_t2x_hint', 'st_srp_aa_taa_hint'),
           'st_srp_ao_quality_hint': ('st_srp_ao_ssao_hint', 'st_srp_ao_baked_hint', 'st_srp_ao_directional_hint')}
def sent(catalog, k):
    return '\n'.join(catalog[c] for c in (k, *CHOICES.get(k, ())))
print(json.dumps([[sent(catalog, k) for k in keys] for catalog in catalogs],
                 ensure_ascii=False, separators=(',', ':')))
PY
)

harness_compile "$here/SettingsHarness.as" 1280,720
cp "$menu" "$work/main_menu.swf"
if [[ $2 == --display-hints ]]; then
    harness_display 1280x720 ffmpeg-full
    harness_run SettingsHarness.log -p high --no-gui --width 1280 --height 720 "-Ptexts=$texts" -PdisplayHints=1 SettingsHarness.swf
    for name in en hr; do
        wait_for SettingsHarness.log "DISPLAY HINTS NEED SHOT page-$name\$" \
            && ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size 1280x720 -i "$display" -frames:v 1 "$work/need-reflections-$name.png" || true
    done
    for name in antialias ao_q srp_render_scale antialias-ru ao_q-ru srp_render_scale-ru; do
        wait_for SettingsHarness.log "DISPLAY HINTS SHOT $name\$" \
            && ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size 1280x720 -i "$display" -frames:v 1 "$work/display-hint-$name.png" || true
    done
    wait_for SettingsHarness.log 'DISPLAY HINTS \(pass\|fail\)' || true
    harness_stop
    harness_report 'DISPLAY HINTS .*' SettingsHarness.log
    grep -q 'DISPLAY HINTS pass' "$work/SettingsHarness.log"
    exit
fi
harness_compile "$here/HudHarness.as" 1280,720
cp "$hud" "$work/hud.swf"
harness_display 1280x720 ffmpeg-full

# run <harness>: Ruffle on the harness in the background, its log <harness>.log
run() { harness_run "$1.log" -p high --no-gui --width 1280 --height 720 "-Ptexts=$texts" "$1.swf"; }
shot() { ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size 1280x720 -i "$display" -frames:v 1 "$work/$1"; }

run SettingsHarness
wait_for SettingsHarness.log 'SETTINGS SHOT settings' && shot settings.png
wait_for SettingsHarness.log 'SETTINGS SHOT weapon-view' && shot settings-weapon-view.png
wait_for SettingsHarness.log 'SETTINGS SHOT weapon-view-2x' && shot settings-weapon-view-2x.png
wait_for SettingsHarness.log 'SETTINGS SHOT checked' && shot settings-checked.png
wait_for SettingsHarness.log 'SETTINGS SHOT open' && shot settings-crosshair-open.png
wait_for SettingsHarness.log 'SETTINGS SHOT hits' && shot settings-hit-markers-open.png
wait_for SettingsHarness.log 'SETTINGS SHOT minimap' && shot settings-minimap-open.png
wait_for SettingsHarness.log 'SETTINGS SHOT graphics' && shot settings-graphics.png
wait_for SettingsHarness.log 'SETTINGS SHOT vulkan' && shot settings-vulkan.png
wait_for SettingsHarness.log 'SETTINGS SHOT hint' && shot settings-hint.png
wait_for SettingsHarness.log 'SETTINGS SHOT renderer-open' && shot settings-renderer-open.png
wait_for SettingsHarness.log 'SETTINGS SHOT controls-off' && shot settings-controls-off.png
wait_for SettingsHarness.log 'SETTINGS SHOT controls-on' && shot settings-controls-on.png
kill $ruffle_pid 2>/dev/null || true
run HudHarness
wait_for HudHarness.log 'HUD SHOT kill' && shot kill-marker.png
wait_for HudHarness.log 'HUD SHOT scores' && shot list-scores.png
wait_for HudHarness.log 'HUD SHOT names' && shot list-names.png
wait_for HudHarness.log 'HUD SHOT perf' && shot perf-readout.png
harness_stop

harness_report 'SETTINGS .*\|HUD .*' SettingsHarness.log HudHarness.log
! grep -q "RESULT fail" "$work/SettingsHarness.log" "$work/HudHarness.log" \
    && grep -q "SETTINGS RESULT pass" "$work/SettingsHarness.log" && grep -q "SETTINGS controls pass" "$work/SettingsHarness.log" \
    && grep -q "SETTINGS borders pass" "$work/SettingsHarness.log" && grep -q "SETTINGS apply-cancel pass" "$work/SettingsHarness.log" \
    && grep -q "SETTINGS Graphics: Vulkan options pass" "$work/SettingsHarness.log" \
    && grep -q "SETTINGS weapon view pass" "$work/SettingsHarness.log" \
    && grep -q "SETTINGS weapon view preview pass" "$work/SettingsHarness.log" \
    && grep -q "HUD RESULT pass" "$work/HudHarness.log"
