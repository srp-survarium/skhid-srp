# Main menu: the screen's interface and parts

The Esc menu, its message boxes, and Settings with its four pages, the
Bindings and Weapon view windows. Read 2026-12-29 from the ActionScript
(`flash/main_menu/src`), the converted panels, `client-ui/model`, the 0.26g
executable (addresses are its VAs, base 0x10000), the patches, and the art
of a build of this tree's `main_menu.swf`. Nothing was run.

Short names below: `AS` is `flash/main_menu/src`; `Settings.as` is
`survarium/menu/Settings.as`; `sym` is `client-ui/panels/src/main_menu/symbols.rs`,
and `menu`, `video`, `options`, `messages`, `fla` are the files of that folder.

The movie has one instance for the whole game. It is hidden in the lobby and
in a match, and shown by Esc or by the lobby's settings button.

## Calls in

19 calls: 11 of the stock executable, 8 of our patches, parsed by
`client-ui/src/native/main_menu/message.rs`. The converted
panels' host makes none of its own (`Query::Finish` after each call only
lays the view out, `client-ui/src/ffi/native.rs` 418-423).

A row of a settings page is named by two numbers everywhere: the tab (0
Gameplay, 1 Controls, 2 Graphics, 3 Sound) and the row's id in the tab
([the rows](#settings-rows)).

At load the game calls in one order (0x1FFF64 to 0x1FFF93): `set_labels`,
`set_settings` for the four tabs, `set_values` for the four,
`set_keybindings`, then `set_keybind` for each row. `set_options` comes later,
each time the menu is shown. So nothing comes before the captions, and no value
before its row.

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.set_labels` | list of `{name, label}`, both String | stock 0x2001A0, once when the movie loads | The captions, by name ([below](#captions)) |
| `root.set_settings` | tab Number, list of rows `{label, setter[, dataProvider]}`; `setter` is a function in the game and an index at the host boundary; `dataProvider` is a list of String (a list row) or `{snapInterval, minimum, maximum}` (a slider), absent on a check box | stock 0x200E04, each tab once when the movie loads | The stock rows of a tab. The open tab binds at once |
| `root.set_values` | tab Number, list of `{id, value}`, saved Bool (always true) | stock 0x263290 (`options_tab::initialize_data`): one a tab at load, and one after every `accept_changes` | The saved values of a whole tab |
| `root.set_value` | tab Number, id Number, value (Bool for a check box, else Number), saved **Number** 1 or 0 | stock, five senders below | One row's value; 1 is the saved one, 0 a change waiting for Apply |
| `root.set_data_provider` | 2, 1, list of String | stock 0x201997, when Monitor's setter or its revert runs | The resolutions of the picked monitor |
| `root.set_options` | list of `{action, label}` | stock 0x2005A9, each time the menu is shown (`game_options::activate` 0x20102B) | The Esc menu's buttons: `back`, `settings`, `leave_match` (only over a match), `exit_to_os` |
| `root.show_settings` | Bool | stock: true 0x28C5A2 (the lobby's settings button), false 0x201643 (the key of "show options", action 43h, before the menu closes) | Opens Settings in place of the Esc menu, or closes it |
| `root.set_keybindings` | list of 70 `{action_id, group_id, type, label}`; group 0 lobby (5 rows), 1 chat (2), 2 match (63); type 1 can be bound, 0 cannot (the two chat rows) | stock 0x201C81, once at load, with patch 62's table | The key rows, without their keys |
| `root.set_keybind` | action Number, key text String ("" none), saved Bool | stock: true for every row after `set_keybindings` and after `cancel_changes(1)` (0x201EC5); false when a key was given (0x201549) and for each row at Default settings | A row's key. False makes the Controls tab changed |
| `root.end_keybind` | none | stock 0x201333, 0x2015B3, 0x20170D, 0x2017EB: a key, a mouse button or the wheel answered the wait, or the conflict's question is up | The "press a key" box closes, the wait is over |
| `root.show_reassign_message` | String | stock 0x201317 (`st_conflict_message` and the other actions) | The "already used" question |
| `root.srp_hud_texts` | 57 String ([order](#srp_hud_texts)) | patch 83 (`hud_options.rs` 1320, 1483), answer to `srp_hud_texts` | Captions and hints of our rows |
| `root.srp_check_option` | name, label, saved, [running, choices...], all String | patches 83, 112, 219, answers to a call of the same name ([table](#our-settings)) | A check box or a list the game keeps in `user.cfg` |
| `root.srp_slider_option` | name, label, saved, [least, most, then per name], all String | patches 83, 112, 219, 258, the same way | A slider of ours |
| `root.srp_language` | label, note, saved, running, then name and own name of each language, all String | patch 79 (`language.rs` 90-110), answer to `srp_language` | The Language list |
| `root.srp_microphone` | label, "default" text, saved id ("" default), then id and name of each device (16 at most), all String | patch 66 (`voice.rs` 792-817), answer to `srp_microphone`; never without the voice library | The Microphone list |
| `root.srp_mic_test` | text String | patch 66: answer to `srp_mic_test` without an argument, then by itself whenever the test's state or second changes while the menu is shown (`voice.rs` 885-900) | The test button's whole caption |
| `root.srp_keys` | one String, lines of tab-separated fields ([format](#srp_keys)) | `key_bindings.rs` 91-122, on patch 83's hook: answer to `srp_keys`, `button_default_controls` and patch 258's four hold calls, and by itself when a key ends a hold's wait | The Bindings window's whole table |
| `root.srp_weapon_view_texts` | 9 String: title, distance's note, `%1$s cm`, hip, iron sights, red dot, scope, "Default settings", "Close" | patch 219 (`weapon_view_options.rs` 310-321), answer to `srp_weapon_view_texts` | The Weapon view window's captions |

`root.set_value`'s five senders:

| At | Values | When |
| --- | --- | --- |
| 0x2610BA (`options_item_base::revert`) | tab, id, saved value, 1 | `cancel_changes(tab)`, every row of the tab |
| 0x2614B4 (`options_item_int::scaleform_call`) | 2, 8, 5, 0 | A quality row was set to a value its preset does not have: the preset row becomes Custom |
| 0x2621E6 (the preset's setter) | 2, quality row, value, 0, one call a row | A preset other than Custom was picked. Distance detail comes last (patch 19) |
| 0x261E4D | 2, 1, index, 0 | Monitor was changed: the resolution's new place, after `set_data_provider` |
| 0x1FF578 | 2, ids 9 to 18, 4, 0 | `button_default_video`. The value 4 is past every list: each row takes its last choice |

**A value with 0 is sent back.** The movie sets the control, the control
reports its change, and the row's setter is called with the value it really
took. The preset's setter writes no other row itself (0x2620A0-0x262240): the
game learns the new quality rows only from these `skhidSetting` calls, one for
each row that changed, the hidden rows 9, 10 and 14 among them. The same holds
for the default video values and the resolution. A value with 1 is never sent
back.

The executable also tries `root.set_viewport` on every movie (0x2AF4D1).
This movie has no such function. The host answers it before any screen
(`ui_host_invoke_v`).

**Replies come inside calls.** A setter (`skhidSetting`) and every `srp_*`
call are answered before they return: the game invokes the menu while the
menu waits (`game.rs` 264-279, `ui/exchange.rs` 161-179). So
`set_value(2,8,5,0)` arrives while the changed row's own handler runs. A
screen returns its question and gets each reply as a message of its own.
`accept_changes`, `cancel_changes`, `menu_button`, `options_tab_changed`,
`start_bind_key` and the buttons are queued instead: their `set_values` or
`set_value` comes on a later call.

In the old movie, never called:

- `handle_promo_key_validation`, the second argument of `set_options`
  (promo codes), `key` and `toggle` in the rows of `set_keybindings`.

### Settings rows

What `set_settings` sends, from the constructor at 0x262300 and the label
tables at 0x2005FC-0x200ACA. Kind: check (Bool), list (Number, the choice's
place), slider (Number). Control names are the art's.

Tab 0, Gameplay, 16 rows:

| Id | Game's name | Kind | Control | On the page |
| ---: | --- | --- | --- | --- |
| 0 | `g_invite_from_friends` | check | `_setter_invite` | shown, always greyed |
| 1 | `g_friends_signin_notification` | check | `_setter_message` | shown, always greyed |
| 2 | `swear_filter` | check | `_set_censure` | shown |
| 3 | `g_messages_only_from_friends` | check | `_only_friends` | shown, always greyed |
| 4 | `g_private_messages_in_game` | check | `_no_in_batle` | shown: "Hide chat in match" (patch 58) |
| 5 | `g_hide_spam` | check | `_hide_spam` | shown: "Disable voice chat" (patch 66) |
| 6 | `g_crosshair_type` | list, no choices | none (`theCross` is not in the art) | no |
| 7 | `g_crosshair_static` | check | `_setter_static_cross` | hidden; the crosshair list's Dynamic and Static set it |
| 8 | `is_ui_minimap_fixed` | check | `_setter_static_minimap` | shown, caption from `srp_hud_texts` 5 |
| 9 | `minimap_position` | list of 3 | `_setter_static_minimap_position` | shown |
| 10 | `show_quests_progress` | check | `_setter_static_show_quests` | shown **inverted** as "Hide quests", caption from `srp_hud_texts` 1 |
| 11 | `progress_quests_text_alpha` | slider, step 0.1 | `_slider_quest_alpha` | hidden |
| 12 | `enable_torrent_seeding` | check | `_setter_static_use_seed` | hidden |
| 13 | `change_seeding_upload_rate` | list | `_upload_speed` | hidden |
| 14 | `show_enemy_killed_marker` | check | none (`_setter_kill_cross` is not in the art) | no |
| 15 | `collect_statistics_option` | check | `_setter_static_allow_statistics` | hidden |

Tab 1, Controls, 2 rows:

| Id | Game's name | Kind | Control | On the page |
| ---: | --- | --- | --- | --- |
| 0 | `mouse_invertion` | check | `_setter_inverse_mouse` | shown |
| 1 | `sensitivity` | slider, 0.01 to 10, step 0.05 | `_slider_mouse_sens` | shown, its value can be typed |

The movie's table has ids 2 to 5 too (`_default_button`, the three key
lists). The game sends no such row.

Tab 2, Graphics, 20 rows. Labels are `st_*_option(s)` keys of the game:

| Id | Game's name | Kind, choices sent | Control | On the page |
| ---: | --- | --- | --- | --- |
| 0 | `r_monitor_index` | list | `_select_monitor` | shown, off with one monitor |
| 1 | `r_resolution` | list of "WxH" | `_fscr_resolution` | shown |
| 2 | `r_fullscreen` | check | `_fullscreen` | shown |
| 3 | `r_vsync` | check | `_vsync` | shown |
| 4 | `r_antialiasing_method` | list of 5 (patch 439: Off, FXAA, SMAA 1x, SMAA T2x, TAA) | `_antialias` | shown |
| 5 | `r_max_anisotropic` | list of 2 (patch 348: 8x, 16x) | `_filtering` | shown |
| 6 | `r_gamma_correction_factor` | slider, step 0.01 | `gamma_option`, in the art `slider_gamma` | shown |
| 7 | `fov` (names no variable) | slider | none; the art's `_slider_fov` is placed invisible | no |
| 8 | `r_graphics_quality` | list of 6 (Minimum, Low, Medium, High, Ultra, Custom) | `_overall_graphics` | shown |
| 9 | `r_texture_quality` | list of 3 | `_texture_q` | hidden: the game reads it nowhere |
| 10 | `r_geometry_quality` | list of 2 | `_geometry_q` | hidden, the same |
| 11 | `r_shadow_quality` | list of 4 | `_shadow_q` | shown |
| 12 | `r_lighting_quality` | list of 3 (patch 344) | `_lighting_q` | shown |
| 13 | `r_shading_quality` | list of 2 (patch 344) | `_water_q` | shown ("Shaders quality") |
| 14 | `r_decorations_quality` | list of 3 | `_decorations` | hidden: read nowhere |
| 15 | `r_post_process_quality` | list of 4 | `_post_process` | shown |
| 16 | `r_ambient_occlusion_quality` | list of 4 | `_ao_q` | shown |
| 17 | `r_particles_quality` | list of 3 | `_particples_q` | shown |
| 18 | `r_motion_blur_quality` | list of 4 | `_motion_blur` | shown; off while its need is unmet |
| 19 | `r_distance_detail` (patch 19) | list of 3 | `_distance_detail`, made by the movie | shown |

Tab 3, Sound, 7 rows:

| Id | Game's name | Kind | Control | On the page |
| ---: | --- | --- | --- | --- |
| 0 | `s_general_volume` | slider, step 1 | `_total_volume` | shown |
| 1 | `s_ingame_volume` (patch 144) | slider, step 1 | `_game_volume` | shown |
| 2 | `s_music_volume` (patch 88) | slider, step 1 | `_sound_volume` | shown |
| 3 | `s_chat_volume` (patch 66) | slider, step 1 | `_sound_сhat` (its "с" is Cyrillic) | shown |
| 4 | `s_use_microphone` (patch 66) | check | `_use_mik` | shown |
| 5 | `s_mic_sens` | slider, step 1 | `_mic_sens` | hidden; its place is the voice column's |
| 6 | `s_ptt_button` | check | `_ptt` | hidden |

The least and most of the sliders are their console variables' and come in
`dataProvider`. The tables above give only what the row itself says.

### Our settings

Each is asked with a call of its own name without an argument when its page
binds, and written with one String on Apply. The game saves it, then answers.

`root.srp_check_option`, saved and running "0"/"1" or a choice's place:

| Name | Page | Control | After `name, label, saved` | Patch |
| --- | --- | --- | --- | --- |
| `srp_hide_scores` | Gameplay | check | | 83 |
| `srp_map_names`, `srp_minimap_names` | Gameplay | check | | 83 |
| `srp_tank_autostart` | Gameplay | check | | 252 through 83 |
| `srp_hide_crosshair` | Gameplay | third choice of the crosshair list | | 83 |
| `srp_hide_hit_markers` | Gameplay | list of 3, its label empty | running, 3 choices | 83 |
| `srp_weapon_fov_world` | Weapon view | check | | 219 |
| `srp_mouse_vertical_locked` | Controls | check | | 112 |
| `srp_perf_readout` | Graphics | check | | 285 through 83 |
| `srp_dxvk` | Graphics | list; its two choices are `srp_hud_texts` 6 and 7 | running | 83 |
| `srp_dxvk_frame_limit` | Graphics | list of 6 | running, choices | 83 |
| `srp_render_scale` | Graphics | list of 5 | running, choices | 83 |
| `srp_occlusion` | Graphics | arrow picker, shown in reverse (Fast left, Accurate right) | running, Accurate, Fast | 392 through 83 |
| `srp_borderless` | Graphics | check, off while Fullscreen is not ticked | running | 275 through 83 |
| `srp_dxvk_low_latency` | Graphics | check | running, not used by the movie | 349 through 83 |
| `srp_dxvk_overlay` | Vulkan panel | list of 4 | running, choices | 83 |
| `srp_dxvk_tear_free`, `srp_dxvk_dedicated_gpu` | Vulkan panel | check | running | 83 |
| `srp_sun_contact` | Extra effects | switch | (no running: applies at once) | 83 |
| `srp_specular_aa`, `srp_wide_bloom`, `srp_smooth_reflections` | Extra effects | switch | running | 83 |
| `srp_tone_mapping` | Extra effects | choice of 2 | running, choices | 83 |
| `srp_hdr_output` | Extra effects | choice of 4 | running, choices; or an **empty label** and no choices: the monitor has no HDR, the row goes away | 83 |

`root.srp_slider_option`, whole numbers in the slider's own steps:

| Name | Page | After `name, label, saved` | Unit | Patch |
| --- | --- | --- | --- | --- |
| `uro_fov` | Gameplay | least, most | degree | 83 |
| `srp_weapon_fov`, `_aimed`, `_scope`, `srp_sight_distance` | Weapon view | least, most, steps a unit (1, 10, 100, 1); the distance is signed | degree, cm | 219 |
| `srp_mouse_vertical` | Controls | nothing | 1/100 | 112 |
| `srp_mouse_aim`, `srp_mouse_scope` | Controls | least, most, default | 1/100 | 112 |
| `srp_mouse_accel` | Controls | least, most, default, tip | 1/100 | 112 |
| `srp_mouse_accel_start`, `srp_mouse_accel_limit` | Controls | least, most, default | 1/100 | 112 |
| `srp_hold_time` | Bindings window | least, most, default | 1/100 s | 258 |

"Applies after restart." shows while saved differs from running for the
language, `srp_dxvk`, the frame limit, the render scale, Borderless, the
three Vulkan options or an extra effect. Not for occlusion and low latency.
In fact the answers for the render scale, tone mapping and the four effects
that are switches always say the saved value runs (`hud_options.rs`
1477-1590): of the effects only HDR ever brings the note up.

### srp_hud_texts

| Places | Text |
| --- | --- |
| 0 to 5 | "HUD:", "Hide quests", Dynamic, Static, Hidden crosshair, "Static minimap" |
| 6 to 9 | DirectX 11, Vulkan, the restart note, "Vulkan options" |
| 10 to 14 | hints: frame limit, overlay, low latency, tear-free, dedicated GPU |
| 15 to 20 | "Bindings" (button and title), the five kinds: movement, combat, items, talk, interface |
| 21, 22 | hints: Borderless, Vertical sync |
| 23 to 35 | hints: resolution, fullscreen, antialiasing (with a line a choice), preset, shadows, lighting, shaders, post process, ambient occlusion, particles, motion blur, distance detail, filtering |
| 36 to 39 | hints: Renderer, performance readout, render scale, occlusion |
| 40 to 45 | the six effects' texts: three lines, what it does, "+ gain", "- cost". Tone mapping's has a fourth in every language ("On (v0.11) maps Filmic only changes the brightness a little."), which the movie never shows |
| 46 to 49 | "Extra effects", "Back", Off, On |
| 50 to 55 | when each effect applies |
| 56 | `Needs %1$s: %2$s.` |

The movie accepted shorter lists from older executables (15, 21, 23, 56). The
sender in this tree always sends 57. The screen parses exactly 57.

### srp_keys

`key_bindings.rs` 91-122, `hold_keys.rs` 966-1000. A field never holds a tab
or a line end. Unknown lines do not occur.

| Line | Meaning |
| --- | --- |
| `K name code text` | A key of the binder: "kSPACE", 57, "Space". Mouse codes are above 255, Esc is 1. The game's table has some names twice, and the first counts. Two keys can have one text |
| `A action name` | A match, lobby or chat row's key by name, "" none |
| `T hold text`, `T move text`, `T key text` | "(hold)", the question before a hold is moved (`%s` the other action), "Hold %s" |
| `P` | The holds wait for Apply |
| `H action name tap` | An action a hold may fire, its key ("" none); tap 1: a key with this action as its own can take a hold |
| `W action` | The hold whose key the game waits for |
| `R code` | The key just refused |
| `C action code other` | The key is the hold of `other`: ask before moving it |

### Captions

`set_labels` names the movie reads: `settings_label`, `button_apply`,
`button_exit`, `button_cancel`, `button_ok`, the tabs
(`gameplay_options_type`, `controllers_options_type`, `video_options_type`,
`sound_options_type`), `apply_changes_msg`, `exit_match_confirm_text`,
`_accept`, `_cancel`, `exit_game_confirm_text`, `_accept`, `_cancel`,
`bind_text`, `s_friends`, `s_lobby`, `s_game`, `s_sound_volume`,
`s_voice_chat`, `button_default_controls`, `button_default_video`,
`button_optimal_video`. Without a label the movie shows `#name`.

Read but with nothing to show them: `s_cross`, `s_quest_propgress`,
`s_chat_keys` (fields the pages hide), `s_chat`, `s_minimap`,
`s_minimap_position`, `graphic`, `adjust_gamma` (not in the art),
`btn_promo_key_label`, `enter_promo_key`. The rows come from the game's own
list `main_menu_strings`; that list was not read, so which of these names it
really has is not established.

## Calls out

58 names, typed in `client-ui/src/native/main_menu/call.rs`. `skhidSetting` is
the host's name for a row's `setter`; the rest are `ExternalInterface.call`
names. The host refuses anything else (`client-ui/src/game/menu.rs`, whose test
takes every call of the screen).

A number that was dragged reaches the game as the movie computed it, a count
times the step: 3 x 0.05 is 0.15000000000000002. The screen sends 0.15. The
game reads a 32-bit float, where both are the same, so a comparison of the two
menus' calls has to compare such numbers as 32-bit floats.

| Name | Arguments | When |
| --- | --- | --- |
| `menu_button` | `"back"` | Resume pressed; Esc with nothing open (the first button's action) |
| `menu_button` | `"leave_match"`, `"exit_to_os"` | Yes on their question |
| `options_tab_changed` | tab | A tab is selected, the first one at `set_labels` too. The game acts on 2 (reads the monitors), patch 66 stops a microphone test |
| `skhidSetting` | setter's index, new value (Bool or Number); **answers** the value the game took, of the same type (a list's place is held to the list, 0x26137A) | Every change of a stock row by the player, at once, not on Apply |
| `accept_changes` | tab | Apply; Yes on "apply the changes?" with the tab that was left. The game saves the tab and answers `set_values`. Patch 258 puts the holds in effect at any tab's |
| `cancel_changes` | tab | Cancel or Exit; No on that question. The game answers `set_value` for each row, for tab 1 `set_keybind` for each key |
| `button_default_video` | none | Default on Graphics |
| `button_default_controls` | none | Default settings on Controls. The game answers `set_keybind(.., false)` and `srp_keys` |
| `start_bind_key` | action | A row's key was pressed in the Bindings window. The game waits for a key and takes its cursor away |
| `reassign_ok_clicked`, `reassign_cancel_clicked` | none | The "already used" question. The game does nothing on cancel |
| `sound_play` | 0 click, 1 hover, 13 message | Buttons, check boxes and the pickers' arrows; a message box opening. Tabs, lists, sliders and the Bindings window's keys are silent |
| the 36 names of [our settings](#our-settings), `srp_language`, `srp_microphone` | none, or one String | None when their page binds; the String on Apply, when the pick differs from the saved one |
| `srp_hud_texts` | none | Gameplay and Graphics bound |
| `srp_weapon_view_texts` | none | Gameplay bound |
| `srp_microphone_use` | device id, or none for the saved one | A pick, at once; Cancel; a picked device is gone |
| `srp_mic_test` | none, the voice volume 0 to 100, or `"stop"` | Sound bound; the button; Settings closed |
| `srp_keys` | none | The Bindings window opened; a frame after a key changed |
| `srp_hold_wait` | action, or `""` | A hold row pressed; the wait ended by another press or by closing |
| `srp_unbind_hold` | action | The waiting hold row pressed again |
| `srp_bind_hold` | `"action code"` | A key of the drawn keyboard pressed during the wait |
| `srp_move_hold` | `"action code"` | Yes on the move question |

What each page asks when it binds, in order:

- Gameplay (15): `srp_hide_scores`, `srp_map_names`, `srp_minimap_names`,
  `srp_hud_texts`, `srp_tank_autostart`, `uro_fov`, `srp_weapon_view_texts`,
  `srp_weapon_fov_world`, `srp_weapon_fov`, `_aimed`, `_scope`,
  `srp_sight_distance`, `srp_language`, `srp_hide_hit_markers`,
  `srp_hide_crosshair`.
- Controls (8): `srp_mouse_vertical_locked`, `srp_mouse_vertical`,
  `srp_hold_time`, `srp_mouse_aim`, `srp_mouse_scope`, `srp_mouse_accel`,
  `_start`, `_limit`.
- Graphics (17): `srp_perf_readout`, `srp_dxvk_low_latency`, `srp_dxvk`,
  `_overlay`, `_tear_free`, `_dedicated_gpu`, `_frame_limit`,
  `srp_render_scale`, `srp_occlusion`, `srp_borderless`, `srp_hud_texts`,
  then the six effects when those texts arrive.
- Sound (2): `srp_mic_test`, `srp_microphone`.

A page binds when its tab is selected, when `set_settings` reaches the open
tab, and after the "apply the changes?" question. Under that question the
page that is left binds once more. The first bind of all, at `set_labels`,
asks for neither `srp_hide_hit_markers` nor `srp_hide_crosshair`: those two
come after the page's own rows, and there are none yet.

Never sent any more, though the source has them: `hide_menu`, `logout`,
`end_bind_key`, `request_promo_key_validation`, `srp_bind_key` and
`srp_unbind_key` (only through `SrpKeysWindow.selector`, which nothing sets),
`menu_button` with `settings` or `logoff`, `button_optimal_video` (the button
is always greyed, and the game does nothing on it), `sound_play` 4 and 8 (the
promo field), `__handleEvent`.

## Parts

Sizes are the movie's units: 1 pixel at 1920 x 1080 and below.

### 1. The shell

Scale, centring, Esc, and which of the two windows shows.

- `AS/MainMenu.as` (265); `sym` 923-1431; `Layout.as` (572) and
  `LayoutData.as` for "centre in the stage".
- Scale: stage width / 1920 below an aspect of 1.85, else height / 1080,
  never under 1. The message boxes, lists and tips take it too.
- Esc, first that applies: an open message closes **without an answer**; the
  Bindings window, the Weapon view window, the Vulkan panel or the effects
  page closes; Settings closes; `menu_button("back")`.
- In: `show_settings`. Out: `menu_button`.
- Dead: the root's `MainTimeline` (69 lines, `btnNormal` is not in the art),
  the `screenAdjust` branch of Esc.

### 2. The Esc menu

The box with three or four buttons.

- `AS/survarium/menu/ActionMenu.as` (169), `SrvActionMenu.as`,
  `survarium/controls/ButtonBarSelect.as` (140); `menu` 3-374, `controls`
  3-233, `sym` 15265-15342.
- In: `set_options`. Out: `menu_button`, `sound_play`. "Settings" opens the
  window here, without a call. "Leave match" and "Exit" ask first.
- Height: 37 a button; background + 26; the pattern under it to its bottom.
- Art: `SrvActionMenu` (`background`, `tiledSprite`, `menu_buttons`),
  `SrvButtonV5Ch`, `HintLinePattern`.
- Dead: `btnPromo` and `showPromo`, `handlePromoKeyValidation`, `onClose`,
  `closeMe`, `logout`, the placeholder rows of `configUI`.

### 3. Message boxes

- `AS/survarium/controls/Message.as` (352): one box at a time over a black
  sheet, 0.1 s in and out (scale 0.9 to 1, alpha), centred, the focus kept
  inside and given back. `common/controls.rs` 580-1185, `common/messages.rs`.
- Four kinds, all of `MessageApply.as` (176) but the third:

| Kind | Opened by | Yes | No |
| --- | --- | --- | --- |
| question | leave, exit, moving a hold | the action | nothing |
| "apply the changes?" (`MessageApplySettings`) | Settings closed or a tab left with changes | `accept_changes(old tab)`, then as No | `cancel_changes(old tab)`; our options put back; page bound again |
| "press a key" (`MessagePressKeybind`, 41) | a key's wait | no buttons; closed by `end_keybind` | |
| "already used" (`MessageReassign`) | `show_reassign_message` | `reassign_ok_clicked` | `reassign_cancel_clicked` |

- Enter's release says yes. Each opening asks `sound_play` 13.
- Text Calibri 18 bold, centred, wrapped at 236; box 300 wide, its height the
  text's + 64 + the button + 10; the two buttons side by side.
- Art: `BackBlack`, `MessageSmallBackground`, `SrvButtonSkinned`,
  `MessageEnterAnyKey` (`textField`, `textFieldAction`, `Icon`).
- `messages` 3-428, 692-805.
- Dead: `MessageEnterPromo` (159, `messages` 430-690) with `SrvTextInput`,
  the warning and the loading sign; `updatePattern`'s two sprites, never
  added to the box; `hideMessages`, `showMessages`.

### 4. The Settings window

Frame 650 x 565, title, close button, four tabs, Apply, Cancel/Exit, the
restart note.

- `Settings.as`: captions 555-635, `configUI` 818-933, page change 1770-1800,
  Apply 685-775, Cancel 777-816, close 530-553, putting back 1722-1768,
  buttons 1643-1655, note 489-502; `main_menu_fla/settingsTabs_15.as` (891)
  sets the page's controls up. `menu` 1350-4368, `fla` 419-2189.
- In: `set_labels`, `set_settings`, `set_values`, `set_value`,
  `set_data_provider`, `show_settings`. Out: `options_tab_changed`,
  `accept_changes`, `cancel_changes`, `skhidSetting`.
- Apply is on while any row or option differs from its saved value. The other
  button reads Cancel then, else Exit. Exit also closes the window; Cancel
  puts everything back and stays.
- Art: `SrvSettingsWndow` (`textFieldLabel`, `settings_content`, `tabs`,
  `btn_close`, `btn_accept`, `btn_cancel`, `bottomContainer`),
  `settingsTabs_15` (one frame a page), `InventoryTabButton`, `SvButton1`,
  `SvButton2`, `ButtonCloseWindow2`, `HintLinePattern`.
- Dead: `selectIndex` (tests only), `onRenderValues`, `someOneChangedData`.

### 5. The Gameplay page

Left: Friends (six check boxes, three greyed), Language, "Start oxygen tank
on respawn". Right: the HUD group, World FOV, the Weapon view button.

- `Settings.layoutGameplay` 1345-1420 (the order and the steps come from the
  art's own places), `SrpCheckGroup.as` (115), `SrpCheckOption.as` (133),
  `SrpCrosshairChoice.as` (187), `SrpHitMarkerChoice.as` (110),
  `SrpLanguage.as` (212), `SrpFieldOfView.as` (112). `options` (751),
  `sym` 4182-4405, `menu` 3424-3650.
- In: `srp_hud_texts` 0 to 5, `srp_check_option`, `srp_slider_option`,
  `srp_language`, the rows of tab 0. Out: their settings, `skhidSetting`.
- HUD rows top to bottom: crosshair, hit markers, hide scores, hide quests,
  names on map, names on minimap, static minimap, minimap position.
- The crosshair list is two settings: Hidden is `srp_hide_crosshair`; Dynamic
  and Static are row 7, changed through its setter.
- Language's list opens upward, the others down.
- Art: `CheckBoxSkinned`, `DropdownMenuSkinned`, `OptionScrollingList`,
  `OptionsListRenderer`, `SrvOptionSlider`, `SetingsButton`.
- Dead: the headings `s_cross` and `s_quest_propgress`, `crossList`
  (`avatarList_19`, 140 lines, placed invisible), rows 6, 11 to 15,
  `bottomContainer`.

### 6. The Weapon view window

A dimmed screen and a window in the Settings skin: left four view tabs over an
800 x 450 preview; right three angle sliders, "Weapon at the world FOV", Sight
distance with its note, Default settings, Apply, Close.

- `SrpWeaponView.as` (846), `SrpWeaponPreview.as` (332); `sym` 13327-15263,
  12620-13325.
- In: `srp_slider_option`, `srp_check_option`, `srp_weapon_view_texts`. Out:
  its own five settings and the texts' call.
- Its values are changes of the Gameplay page. Its own Apply writes them alone
  and leaves the window open; the page's Apply writes them and closes it.
- The three angles are greyed (0.45) while the check box is ticked. A slider's
  move picks the view it shows.
- The preview: a world picture and one or two gun pictures, scaled by the ratio
  of half-angle tangents (`worldAngle`, `scaleOf`, `tierOf`, 119-140), the two
  sight distances around the value cross-faded; drawn on the next frame, so
  five changes of one press load once. 44 pictures (`flash/main_menu/pictures`:
  41 layers with alpha, 3 worlds), decoded only while shown.
- It shrinks to fit a small screen (12 to each edge).
- Art: `SrpSettingsGround` cut in nine, `ButtonCloseWindow2`,
  `InventoryTabButton`, copies of the window's Apply and Cancel buttons.
- Dead in it: base64 decoding of the pictures (the view has them as files).

### 7. The Controls page

Left: Mouse sensitivity, Lock vertical sensitivity, Vertical, Aim and Scope
sensitivity, Invert mouse, Bindings, Default settings. Right: the lobby's five
keys, for reading; the mouse acceleration's three sliders and its curve.

- `Settings.layoutControls` 1480-1559, `applyKeys` 637-683,
  `SrpMouseVertical.as` (230), `SrpMouseSlider.as` (153), `SrpAccel.as` (291),
  `SrpHoldTime.as` (121). `menu` 3699-3993, 2198-2293, `sym` 9506-10154,
  2066-2770, 4507-4722.
- In: `set_keybindings`, `set_keybind`, `srp_slider_option`,
  `srp_check_option`, rows 0 and 1. Out: `button_default_controls`, the eight
  settings, `skhidSetting`.
- Locked: the vertical slider shows main x 0.5625, greyed. Unlocked again from
  a saved lock it keeps the shown value.
- Default settings also sets aim, scope, acceleration, start, limit and hold
  time to their defaults, waiting for Apply. Not the two sensitivities.
- The curve: 36 high, speed 0 to 40 across, gain 1 to 4 up (`SrpAccel.draw`
  224-270). The heading has a tip.
- The lobby rows: `SrvBindKeyListRender` 30 high, label and key box, no press.
- Dead: the lists `keysGame` and `keysChat` (still filled, hidden),
  `chk_toggle` (no row has `toggle`), all of `BindKeyRender`'s input
  (`menu` 376-781 but its text), `s_game` (not in the art).

### 8. The Bindings window

A keyboard, a mouse, the kinds' chips, Key hold time, and the match's rows in
columns by kind, each with its key; hold rows under the actions that can have
one.

- `SrpKeysWindow.as` (1,476); `sym` 4724-8906.
- In: `srp_keys`, `set_keybindings`, `set_keybind`, `end_keybind`,
  `srp_slider_option` (`srp_hold_time`). Out: `srp_keys`, `start_bind_key`,
  `srp_hold_wait`, `srp_bind_hold`, `srp_unbind_hold`, `srp_move_hold`.
- Layout, `build` 653-736: a unit of 32 to 64 so keyboard and lists fit; the
  key column as wide as the widest key text; the least height for as many
  columns as the width takes (`flow` 606-642); shrunk whole only below the
  least unit. One text size for all key legends and one for all actions, 8 at
  the least.
- States: idle; a row waits (`start_bind_key` to `end_keybind`); a hold waits
  (`W` line). A wait paints its row and key orange; keys that cannot take a hold
  fade to 0.22; a refused key is edged red.
- The pointer over a chip fades the other kinds; over a row lights every row
  with the same key.
- Without the selector a press of a drawn key starts the wait of its first
  action; a free key does nothing.
- Art: `SrpSettingsGround` in nine parts, `ButtonCloseWindow2`,
  `SrvOptionSlider`; keys, rows and chips are drawn.
- Dead: `selector` and `UNBIND` (nothing sets it).

### 9. The Graphics page

Left: Monitor, Renderer, Vulkan options, Resolution, Fullscreen and Borderless,
Vertical sync, Frame rate limit, Antialiasing, Texture filtering, Gamma, the
two preset buttons. Right: Preset, eight quality rows, Occlusion culling, 3D
render scale, Performance readout, Reduce input lag, Extra effects.

- `SrpVideoTab.as` (141), `SrpDistanceDetail.as` (60),
  `Settings.placePerfReadout` 1583-1602, `SrpExtraEffects.roomForButton`
  240-254 (the final places of the right column), `SrpRendererChoice.as` (324),
  `SrpGraphicsList.as` (99), `SrpFrameLimit.as` (10), `SrpBorderless.as` (132),
  `SrpOcclusion.as` (101), `SrpNeeds.as` (169). `video` (574), `sym` 2772-3044,
  4407-4505, 10156-11119, 11145-11418.
- In: the rows of tab 2, `set_data_provider`, `srp_check_option`,
  `srp_hud_texts` 6 to 39 and 56. Out: `skhidSetting`, `button_default_video`,
  its settings.
- A preset moves the quality rows by the game's replies. High and Ultra also
  set occlusion to Accurate here; picking Fast under them makes the preset
  Custom here, since the game does not know that row.
- Needs (`SrpNeeds` 38-48): Smooth reflections needs Lighting High; Motion blur
  needs Post process above Minimum, or SMAA T2x or TAA; render scales 85% and
  67% need TAA. An unmet row is off at half strength and its tip says why;
  picking such a scale sets Antialiasing to TAA.
- Every row but Monitor and Gamma has a tip.
- Art: `DropdownMenuSkinnedLabel`, `OptionStepperCyclic` (with its `glow`),
  `CheckBoxSkinned`, `SrvOptionSlider`, `SetingsButton`,
  `SrvProfileTipRenderer`.
- Dead: rows 7, 9, 10, 14; `screenAdjust` (`mc_screen_brAdjust_37`, 99 lines,
  placed invisible, `showScreenAdjust` has no caller); Optimal's press;
  `SrpGraphicsList.unavailable`.

### 10. The Vulkan options panel

A panel hanging from its button: the overlay list, tear-free, dedicated GPU.

- `SrpVulkanOptions.as` (690); `sym` 11420-12618, `video` 332-432.
- In: `srp_check_option` for its three names, `srp_hud_texts` 9, 11, 13, 14.
  Out: the three settings.
- Off while the Renderer list shows DirectX 11. Open, the button stays pressed
  and its arrow turns; a press outside or Esc closes it, and that same press on
  the button does not open it again.
- Art: `SetingsButton`, `DropdownMenuSkinnedLabel` (its arrow is cut from it),
  `CheckBoxSkinned`, `SrpSettingsGround`. Nothing is dead.
- Frame, surface and shadow are drawn (520-646): the window's border bands, its
  background picture where it lies, ten shadow bands.

### 11. The Extra effects page

Takes the Graphics page's place: up to six choices on the left; on the right
the focused one's name, text, gain, cost, need and when it applies.

- `SrpExtraEffects.as` (336), `SrpEffectChoice.as` (164); `sym` 3046-4180.
- In: `srp_check_option` for the six names, `srp_hud_texts` 40 to 56. Out: the
  six settings.
- Art: `OptionStepperCyclic`, `SetingsButton`; the rest is text and lines.
- The button reads "Extra effects" or "Back". Rows are evenly spaced; without
  HDR there are five. The pointer or the focus on a row explains it; a press on
  its name or value steps to the next choice.
- Long captions wrap to two lines and shrink from 15 to 12.

### 12. The Sound page

Left: four volumes. Right: Use microphone, the Microphone list, the test
button.

- `Settings.layoutVoice` 1112-1126, `SrpMicrophone.as` (182), `SrpMicTest.as`
  (116); `menu` 3083-3125, `sym` 8908-9504.
- In: the rows of tab 3, `srp_microphone`, `srp_mic_test`. Out: `skhidSetting`,
  `srp_microphone`, `srp_microphone_use`, `srp_mic_test`.
- Art: `SrvOptionSlider`, `CheckBoxSkinned`, `DropdownMenuSkinned`,
  `SetingsButton`. Dead: `_mic_sens`, `_ptt`.
- The list is asked again as it is pressed open. A pick is used at once and
  saved by Apply. More than 9 devices scroll by the wheel.
- The test button sends the voice volume as it stands, applied or not. It shows
  only what the game says.
- Both stay away until the game answers.

## Controls

Uses are what a player can see.

| Control | Uses | Behaviour relied on |
| --- | ---: | --- |
| Button | 18 | Art with `up`, `over`, `down`, `disabled`, each a run of frames played once. Release over it is the press; Enter's press and release too. `sound_play` 1 when the pointer enters, 0 on release. Disabled: no sound, still takes the pointer. Width set by the caller, the text field stretched, the art not; wider only for a long text. Focusable |
| Check box | 23 | The same frames twice (`selected_`). Label up to two lines, centred on the box, itself pressable. The old one asks for each sound twice, its class and its base both |
| Tab bar, radio | 3 (Settings, Esc menu, Weapon view's views) | One selected; the press of the selected one does nothing; arrow keys move, Enter picks. The Esc menu is vertical and selects nothing |
| Drop-down list | 10 | Two looks: label at its left, or none. Popup over everything, up or down, scaled with the page, 184 wide or the box's, 9 rows at most (Microphone) and the wheel for more; no scroll bar. Closes on a press outside, on focus lost, on Esc (see [below](#to-decide-not-to-copy)). Arrow keys and Enter in it. A pick is told only while it is open; setting a value never tells |
| Slider | 18 | Thumb drag with snapping told at every step; a press on the track jumps there; Left and Right a step, Home and End. Value text at its right. Greyed at 0.45. Double click on the value of the ten that cannot be typed: back to the saved one (gamma, volumes) or the default (World FOV, Weapon view) |
| Typed slider value | 8 of them (sensitivity, vertical, aim, scope, three of acceleration, hold time) | Digits, point and comma, 6 at most; a press selects all; Enter or leaving applies, held to the range, rounded to its step; anything else shows the old value. Its box: rest, hover, focused colours |
| Arrow picker | 19 | Two arrows, off at the ends, repeating while held; Left, Right, Home, End; a 44-frame glow on a change; label left, value between the arrows |
| Tip | 25 | 300 ms after the pointer enters, under the control (over it at the screen's end), from the pointer's x, inside the screen, over popups. Lines starting "+ " and "- " have the sign in a column. Goes when the pointer leaves the whole control |
| Message box | 4 kinds | Queue of one shown, black sheet, focus held inside and given back, 0.1 s tween |
| Window over the page | 2 | Dimmed screen (0.6), a press beside closes, nine-part frame, close button, fits the screen, rebuilt on resize |
| Panel popup | 1 (Vulkan) | A list inside it opens over it and does not close it |
| Read-only list | 1 (the lobby's keys) | Five rows, no scrolling |

Not used: scroll bar, context menu, drag and drop, HTML text.

What the scene does not offer yet and these need: pointer, wheel, keys, focus;
popups above everything and hit order; width and height apart from scale with
nine-part art; a text's measured width and height, size, alignment, wrap,
filters; an input field; a picture as a fill (tiled and in parts) and a mask;
the stage's size; what a screen asks of the game with its reply.

## Typed state that exists

In `client-ui/model/src`, used by the panels through `controller.rs`:

| File | Owns | Keep? |
| --- | --- | --- |
| `settings.rs` (317) | the four tabs, the row table by id, values, the set of changed rows, "being installed" | no |
| `choice.rs` (177) | saved and picked value with Answer, Pick, Save, Revert; the hit markers' enum | no |
| `video.rs` (247) | saved, running, count; captions that come late; the Vulkan rows | no |
| `languages.rs` (119) | the language list, a pick kept through a new order | no |

All four serve the converted panels alone and go with them, and so do their
arms of `controller.rs`. What they knew is in
`client-ui/src/native/main_menu`, without `Value` and without a control's
state beside the model's:

| File | Owns |
| --- | --- |
| `stock.rs`, `ours.rs` | the 45 rows and our 38 settings by name, their values and what the game says of them |
| `scale.rs` | a place in a list, a slider's steps and range |
| `settings.rs` | the window: page, what a page opened, the question; one `step` from an event to the calls it makes |
| `settings/draft.rs` | a saved value and the one shown |
| `settings/rows.rs`, `settings/options.rs` | each row and setting from "not told yet" on, Apply, Cancel, restart |
| `keys.rs` | the actions with their keys, saved or given; what the window waits for, a question among it; kinds, holds, shared and refused keys |
| `keys/table.rs` | the parse of `srp_keys` |
| `keys/board.rs` | the places of the drawn keys, the columns, the unit, every part's place in the window |

No typed state yet: message boxes and the Esc menu (M2), the weapon preview's
view (M14).

The rules of the settings' model:

- A row the game has not described, or whose value it has not said, has no
  value to show or to pick from: such an event is refused.
- A stock row that shows another value than before, by the player or by
  `set_value(.., 0)`, calls its setter, and a row that stands there already
  does not. So the game's waiting value is always the one shown.
- Apply and Cancel change the model at once. The answers then say what it
  knows. A saved value said again leaves a change alone, another one
  replaces it.
- The answer of a setter carries what was asked, and counts only while the
  row still stands there.
- Apply writes in one order on every page (`options.rs`, `on_page`). The old
  movie took it from a Dictionary, the panels from the order of the first
  edits: a script that compares the calls makes its changes in the new order.

`choice.rs` keeps a pick when the same saved value is answered again, and drops
it when the saved value changed.

## Tests that exist

In `client-ui/tests/movies.rs`, on the released movie:

| Test | Lines | Covers |
| --- | --- | --- |
| `graphics_choices` | 2027-2225 | Renderer, frame limit, Vulkan rows, late captions, a malformed report, Cancel, Apply's order of writes, restart |
| `gameplay_choices` | 2227-2369 | hit markers, tank, crosshair, Cancel, Apply |
| `confirmation_dialogs` | 2371-2623 | all four tabs, `bind_controls_tab` (1870), `key_bindings` (1933), `video_effects` (1962), a stock row's setter and Apply, a sparse `set_values`, the language list, `confirm_actions` (170: leave, exit, Enter) |
| `settings_before_first_draw` | 969, from `mounted_movies` | settings sent before the first frame, setter replies through the native queue |
| `mounted_movies`, its MainMenu arm | 2897 | `show_settings` shows one window and hides the other |

They read state by member names (`root.settings_window._renderer...`) and set
`selectedIndex` directly. A screen has no such names: they are scripts of calls
and presses to copy, not to keep. `game/menu.rs` tests the outgoing filter;
`settings.rs`, `choice.rs`, `video.rs` and `languages.rs` have tests of their
own.

Fuller scenarios, with the texts of every language, run in Ruffle:
`scripts/hud-options/SettingsHarness.as` (3,130 lines), `scripts/keys-window`,
`scripts/mouse-options`, `scripts/mic-test`, `scripts/language-option`,
`scripts/distance-detail`. `scripts/keys-window/rows.py` makes real rows and a
real key table for a fixture.

`tests/support/compare.rs` compares a screen in work with the panels, step by
step, in one region. Its `Game` answers a value only. This movie's game answers
by calls into the movie inside the callback, so the harness needs a game that
returns replies, or half of these pages cannot be compared.

### Where the panels are not the movie

The comparison is against the panels. They already differ from the ActionScript
on purpose; the screen follows the panels here:

- `set_labels` keeps the selected tab (the movie went to the first).
- `set_values` and `set_value` install only the rows they name.
- The panels lose a key that waits for Apply. `set_keybind(.., false)` marks
  the Bindings window as changed, and the `srp_keys` answer a frame later
  marks it unchanged when no hold waits (`menu.rs` `set_keybind`,
  `set_binding_keys`): Apply goes off again. The ActionScript counted the two
  apart. The screen keeps them apart too, so a comparison shows Apply on where
  the panels have it off. Read in the source, not tried.
- An answer with the same saved value keeps the player's pick in a check box,
  a list, a picker and the language. Our sliders and the lock of the vertical
  one still go back to the saved value at every answer, in the panels too.
- A malformed report is refused whole.
- The restart note's text comes from `srp_language` too.
- "Apply the changes?" puts back aim, scope and acceleration too. The movie
  left them.
- Apply takes the whole set of changes before its first call.

What the settings' model does otherwise on purpose. Each needs its row in the
engine plan's Differences when the screen ships, and stays out of the scripts:

- Esc on "apply the changes?" goes back to the page with the changes, and the
  tab bar with it. Before, the bar stayed on the new tab, so Apply then saved
  that tab's rows and not the changed ones.
- Our sliders and the lock keep a change through a repeated answer, as the
  other controls do. It shows under the question, where the old page asks
  again and its sliders jump back.
- A slider never leaves its range. The mouse sensitivity (0.01 to 10 by 0.05)
  could be dragged to 0.
- `show_settings(false)` with Settings already closed says nothing to the
  game. The movie stopped a microphone test that cannot be running.

### To decide, not to copy

Read in the source, not seen in a game:

- Yes on "apply the changes?" saves only the tab's stock rows. Every option of
  ours that was picked is put back, as with No (`MessageApplySettings.as` 23-30,
  `Settings.as` 1722-1768). The model still does this. To save them all, `Yes`
  in `Settings::answer` calls `options.apply` before it accepts.
- Esc with a list open closes the list and reaches the shell too, which closes
  a window or Settings (`DropdownMenu.as` `handleInput`, `MainMenu.as` 239-263).
- `show_settings(false)` with changes asks its question after the game has
  hidden the menu; it is there at the next opening.

## Work packages

Sizes are lines of ActionScript to read (the shared CLIK classes not counted)
and an estimate of Rust to write. Regions are at 1920 x 1080 unless said.

"Shared" names the controls of the table above, built once for all movies:
S-input (pointer, keys, focus, popups), S-text (measured and styled text),
S-art (nine-part and tiled fills, sizes), S-button, S-check, S-tabs, S-list,
S-slider, S-picker, S-tip, S-dialog.

| Id | Covers | AS | Rust | Needs |
| --- | --- | ---: | ---: | --- |
| M1 `calls` | `Message::parse` for the 19 calls, the closed set of questions to the game, the reply rule; the comparison's game with replies; a fixture of all four tabs' rows and texts | 300 | 1,000 | |
| M2 `esc-menu` | parts 1, 2, 3 | 1,400 | 900 | M1, S-button, S-tabs, S-dialog |
| M3 `settings-model` | drafts of the 45 stock rows and of our options in one place, Apply, Cancel, leaving, restart; no picture | 1,100 | 900 | M1 |
| M4 `settings-window` | part 4: frame, tabs, buttons, note, an empty page | 700 | 500 | M2, M3 |
| M5 `sound` | part 12 | 750 | 500 | M4, S-slider, S-check, S-list |
| M6 `gameplay` | part 5 | 1,050 | 800 | M4, S-slider, S-check, S-list |
| M7 `controls` | part 7 | 1,200 | 900 | M4, S-slider with typing, S-tip |
| M8 `graphics` | part 9 with needs and tips | 1,250 | 1,100 | M4, S-list, S-picker, S-check, S-tip |
| M9 `vulkan` | part 10 | 690 | 600 | M8 |
| M10 `effects` | part 11 | 500 | 500 | M8 |
| M11 `keys-model` | the table's parse, rows by kind, holds, waits, columns, unit; no picture | 800 | 800 | M1 |
| M12 `keys-window` | part 8's picture and presses | 700 | 900 | M7, M11 |
| M13 `weapon-window` | part 6 without its preview | 850 | 800 | M6 |
| M14 `weapon-preview` | the preview's choice of pictures and its drawing | 330 | 400 | M13 |
| M15 `finish` | the whole script, `program` to Screen, panels deleted, digest kept | | 300 | all |

M1, M3 and M11 can start before any shared control.

| Id | How to compare | What could go wrong |
| --- | --- | --- |
| M1 | Unit tests: each call with its real shape, each neighbour refused | `set_value`'s last argument is a Number, the others' a Bool. A check box's value is a Bool. `setter` is an index here, a function in the game |
| M2 | `set_options` with 3 and 4 rows, press and Enter on each, Esc; whole frame, also 3840 x 2160 | The 0.1 s tween's frames and rounding; the focus after a box closes; the pattern's tile size |
| M3 | Unit tests against the scripts of `graphics_choices`, `gameplay_choices`, `confirmation_dialogs` | A reply inside a setter; the preset's rows, which must be sent back; row 10 inverted; a change that returns to the saved value |
| M4 | `set_labels`, the four tabs, `show_settings`; the frame without the page | `options_tab_changed` 0 at the first labels; the title's place and shadow |
| M5 | `set_settings(3)`, `set_values(3)`, the two answers, drags, a pick; the page's region | The Cyrillic control name; the list asked again while a pick waits; no answer without the voice library |
| M6 | The 15 answers in order, every row toggled, Apply, Cancel; the page's region, and the popups past it | Row places computed from the art; crosshair as two settings; Language opening upward over the page |
| M7 | The 8 answers, lock and unlock, typing, Default settings; the page's region | Follow-the-main at replies, not only at drags; the thumb of a greyed slider; caret and selection |
| M8 | The 17 answers and 20 rows, each preset, Fast under High, a scale without TAA; the page's region | The order of places (three functions move the same rows); the picker's glow; the gamma slider's own name differs from its row's |
| M9 | Open, close by each way, a list inside it; the left column | The press that closes must not open; the background picture's phase under the panel |
| M10 | Open with and without HDR, each row focused, a need unmet; the page's region | Rows hidden under the page must come back as they were; text heights |
| M11 | Unit tests on `rows.py`'s table; the columns at 1280 and 1920 | A row whose key the table does not name; the refresh a frame after `set_keybind` |
| M12 | Open, a wait and its end, a hold taken, refused, moved; whole frame at 1280 x 720 and 1920 x 1080 | One size for all texts needs exact text measures; keys not on the drawn board; the tie between equal kinds |
| M13 | The texts, sliders, check box, tabs, Default, both Applys, Esc; whole frame | Two Applys that count the same changes; the value's field width from samples |
| M14 | Each view at the ends of each slider; the pane | Memory: pictures must be let go when hidden; the draw one frame late |
| M15 | All of it as one script at three sizes, then the game | `Stage::controls`, the trace's panel name and the main menu's text sampling (`render/text.rs`) name this movie |

The points under "To decide" need an answer before M2. The first is one line
of M3 either way.

Written, and used by nothing yet: M1 but for the comparison's game with
replies, M3, and M11. `settings/tests.rs` has a small copy of the game that answers
every call of the settings as the executable and our patches do, with all four
tabs' rows: the comparison's game can be made from it. `keys/tests.rs` has the
same for the keys, with `rows.py`'s real rows.

For M12: keys that are bound and not drawn stand in the order of the binder's
table (`Keys::strays`), three in a row under the mouse. The movie took them
from an Object, in no order of its own. The pointer over a chip or a row, the
colours and the text sizes are the picture's.
