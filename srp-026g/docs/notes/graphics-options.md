# Graphics options: what each one does, and its hint

The owner (2026-12-09), finding his own settings had anti-aliasing off and texture filtering off: "either
way we shouldn't have options which make the game look bad, or at least it needs to be explained
clearly"; "we also have +/- for Vulkan options, maybe we can have the same for those too".

## Hints

- Every shown row of the Graphics tab but Monitor and Gamma shows a hint when the pointer rests on it, the
  Vulkan options' tip (`dxvk-option.md`, "Hints": CLIK's ToolTip, `SrvProfileTipRenderer`, the "+"/"-"
  sign column). Each tip explains the control, a benefit (+) and a cost (−).
- The arrow rows (CLIK `OptionStepper`) are ToolTips now, as `Button` is (`OptionStepper` extended
  `UIComponent`); its `configUI` calls the base's, which adds the hover listeners. The row's label is
  part of the stepper, so the tip comes over the label and the arrows alike. A ToolTip that the pointer
  is already over ignores the MOUSE_OVER of moving between its own parts (an arrow and the label), so the
  tip stays instead of restarting.
- Texts: patch 83's `srp_hud_texts` (`hud_options.rs` TEXTS) gives 17 more after the Vertical sync
  hint: the rows of `SrpVideoTab.HINTED` (Resolution, Full screen, Antialiasing, Graphics quality,
  Shadows, Lighting, Shaders, Postprocessing, Ambient occlusion, Particles, Motion blur, Distance
  detail, Texture filtering), then Renderer, Performance readout, 3D render scale and Occlusion culling.
  All twelve dictionaries supply the `st_srp_*_hint` entries. The menu creates the Distance detail
  picker before the renderer requests the texts so the first synchronous reply can reach it.
- Not checked in the game: the tip's look and place in Scaleform (the Ruffle harness, `hud-options/check.sh
  --display-hints`, hovers every row in every language and checks the tip is inside the window).

## What the options do in 0.26g (read in the exe)

- The tab's items: 0x26274D..0x262C10 (`options_item_int` 0x261100: command, count, labels). The menu's
  index is the command's value. Defaults (`render::options::set_default_values` 0x3CD4D0): the quality
  rows at the Medium preset, `r_antialiasing_method` 2 (TAA; the stock label "2xTAA" until 2026-12-11), `r_max_anisotropic` 4 (16x),
  `r_graphics_quality` 2.
- Presets (0xA702B8, copied to 0x1F1B188 at 0x1FFA1A; patch 19 adds Distance detail; the table is the
  stock one, patch 344 below changes three cells): only the ten
  quality rows. None sets anti-aliasing or texture filtering; neither does the Default button
  (`apply_default_graphic` 0x1FF460: every quality row to its last choice).

  | preset  | tex | geom | shadow | light | shading | decor | post | AO   | particles | motion blur |
  |---------|-----|------|--------|-------|---------|-------|------|------|-----------|-------------|
  | Minimum | Low | Med  | Low    | Low   | Low     | Low   | Min  | Off  | Low       | Off         |
  | Low     | Low | High | Low    | Low   | Low     | Low   | Low  | SSAO | Low       | Low         |
  | Medium  | Med | High | Med    | Med   | Med     | Med   | Med  | SSAO | Med       | Med         |
  | High    | High| High | High   | High  | High    | High  | High | HDAO | High      | High        |
  | Ultra   | High| High | Ultra  | Ultra | Ultra   | High  | High | SSDO | High      | High        |

- **Distance detail** is the eleventh preset row. Minimal selects Normal. Low, Medium, High and
  Ultra select Maximum, as do the Default button and a new profile. Existing profiles keep their
  saved choice until the player changes the preset or the row itself. Picking a different detail level selects Custom.
  The presets leave 3D render scale alone. Its changes take effect after restart.
- **Texture filtering: 8x or 16x** (patch 348, the owner 2026-12-10: "16x default and ability to switch
  to 8x"; `client-patches/README.md`, "Texture filtering: 16x or 8x"). In the stock game nothing read
  `r_max_anisotropic` (options+CCh): the world's textures use `s_anisotropic`, made with MaxAnisotropy 8 as
  a constant (`register_samplers` 0x157730), whatever the row said. Now the sampler takes 16x from the
  value 4 (the stock default) and above, 8x below; the row offers 8x and 16x. A saved Off, 2x, 4x or 8x
  shows and draws 8x, the picture it had; the default shows and draws 16x. Apply recreates the samplers
  (the command's change reason 20h).
- **Rows that do nothing, not shown** (`SrpVideoTab.UNREAD`; the rows under them move up). Their native
  options stay: a preset still sets them, a saved value is kept, and none changes the picture.
  - Textures (`r_texture_quality`, +C8h) and Geometry (`r_geometry_quality`, +D4h): no reader of
    either among the options' 190 readers (every load of `[0x2260498]`); the commands' names are used
    only by the menu and their registration. Texture sizes follow the video memory
    (`allocate_texture_pool` 0x11A5C0: full size from 1 GB), model detail Distance detail. Captured (map
    500, three of the owner's spots, his settings, 2560x1440): each at its lowest against his High
    differs from his settings no more than his settings do from themselves in a second run (pixels off by
    more than 8 of 255: spot 1 0.16 and 0.14 % against 0.33 %, spot 5 1.30 and 1.21 % against 1.54 %,
    outdoors spot 3 within the wind's 30 %; the differences are the fire's flames and grass sparkle).
  - Decorations (`r_decorations_quality`, +F4h): no reader either (grass follows its LOD distances and
    Distance detail). Captured at Low against the owner's settings: spot 5 0.92 %, spot 3 within the
    wind's 28 %, spot 1 4.4 % - all of it the sky's clouds, which drift between runs; no grass, wall or
    object changes. (A first run came out all black at every spot; its repeat did not: a capture fault.)
- The shader permutation's macros (0x3CD320) map Lighting and Shading 1, 2, 3 to 3 and Particles 1 to 0.
  Lighting: High adds screen-space reflections (`options::use_ssr` 0x3CD460, `>= 2`); no reader told
  Ultra from High. Shading ("Shaders quality"; the movie's `_water_q`): Low is the cheap programs (flat
  relief, simple water, shader LODs, earlier culling); above it only the sun-shadow caster cull changed
  (x0.85, x0.75, x0.5 at 0x175218).
- **Lighting: Low, Medium, High; Shaders: Low, High** (patch 344, the owner's picks 2026-12-10;
  `client-patches/README.md`, "Graphics rows"). The lists are built with 3 and 2 choices; Shaders' High
  is what Ultra was: every stored value above Low culls at Ultra's 0.5. The presets and "Default
  settings" give the rows a choice they show; a saved old value shows as the list's last choice
  (`options_item_int::initialize` takes the index no further than the count) and draws as before.
- Shadows: Low 3 cascades, 512 maps, filter radius 1, no grass shadows, smaller local maps; Medium 4
  cascades, 1024; High the filtered sun and 16-tap local shadows; Ultra High with 2048 sun maps.
- Postprocessing: Minimal draws no motion vectors (TAA ghosts on moving things), no sun rays, and no
  motion blur unless TAA is on (`stage_postprocess::execute`: TAA's path goes to the blur at 0x1B2FAE,
  the others test the quality first at 0x1B2FA1); the AO's temporal filter works only at High. Motion
  blur's three levels are the blur's length (0.2, 0.6, 1.0) at the same cost.
- Anti-aliasing Off saves only FXAA's one pass, and thin railings, wires and grass crawl.
- **Occlusion culling** (the owner, 2026-12-17, on #4142's cost, "someone might take it for fine
  framerate", renderer-026g.md 5.7). Like Distance detail above it, the arrow picker (`SrpOcclusion`,
  #4207) uses `OptionStepperCyclic` with quality increasing to the right. **Fast** is on the left
  and **Accurate** on the right. The movie keeps patch 83's original indices when reading and
  saving a choice (Fast = 1, Accurate = 0). Selecting High or Ultra sets
  Accurate. Selecting Fast under either changes Graphics quality to Custom. Other presets leave
  occlusion alone. Opening the tab preserves the player's saved value, including older profiles.
  Apply saves `srp_occlusion accurate|fast` in user.cfg (patch 83, `hud_options::Occlusion`). A missing
  line means Accurate. Patch 392's two render-thread hooks read the saved choice at each call.
  - Accurate: a world surface the hi-Z answered hidden stays left out only while the camera's step from the
    answer's camera is one the answer holds for: what was behind a corner is drawn the frame one steps out.
  - Fast: whatever the step, as revision 100: fewer surfaces drawn while moving, and what is behind a corner
    (a player standing still there too) can show a few frames late as one steps out. Measured for main
    before #4142 against #4142 (5.7, 2560x1440, the render thread): sprinting 0.30 ms less on School, 0.06 ms
    on London. Fast with this exe was not measured.
  - In both, a surface is left out only on an answer of its own, about a view it was in, and a thing that
    moved since its test (a player who moves or turns) is drawn the frame it moves.
  - Texts `st_srp_occlusion` (the label), `_accurate`, `_fast` and `_hint` in every dictionary. English:
    "Occlusion culling", "Accurate", "Fast"; "Skips drawing what walls hide. + Fast: a little higher frame
    rate while you move. - Fast: what is behind a corner can appear a few frames late". The
    `display-hints` harness checks placement, labels, choices and tips in all twelve dictionaries.
    `distance-detail` exercises both arrows, presets, Apply, Cancel and reopening the tab.
## Optional full-page effects layout (#4480)

The combined 0.26g preview uses the same modal Settings window. **Extra effects**
opens both columns together. The normal Graphics selectors move out of the hit
and focus paths until Back or Esc. Each effect uses a quality selector. The
name and value take a single click as well as the arrow buttons. Hover or
keyboard focus shows the description, benefit, cost and when the choice
takes effect. Changes stay pending across the two pages until Apply or Cancel.

This movie can run with the released client. With its ordinary 40 entries in
`root.srp_hud_texts`, there is no Extra effects button and the movie asks for
no extra settings. The combined client appends 18 translated entries.

| Zero-based entries | Contents |
| --- | --- |
| 40–46 | Three-line hints for Sun contact shadows, Specular AA, Horizon AO, Wide bloom, Reflections, Tone mapping and HDR output |
| 47–48 | Extra effects and Back to quality |
| 49–50 | Off and On |
| 51–57 | The timing of each option in hint order, such as Changes on Apply or Applies after restart |

The movie asks the seven names in `SrpExtraEffects.NAMES` on entry. Only
answered rows appear. The checkboxes use the normal setting reply, optionally
including the current process value. Tone mapping and HDR also return their
choices, with a blank label and no choices to withdraw HDR when the output
changes. Both pages share one list of pending changes. The runtime
implementation of each effect remains in its individual draft.

`tools/check display-hints` supplies example replies to the movie and checks
the page with and without HDR at UI scales 1, 1.5 and 2. Run the same
geometry and interaction checks with the renderer's actual labels, choices,
translated hints and timings when assembling a set of effects.

## A choice that needs another row (#4482, 2026-12-21)

The owner, 2026-12-21, on his saved 67 % render scale with antialiasing Off: "bad UX that I can change
things which don't do anything". A choice that does nothing while another row holds some of its
choices says so; nothing changes a saved choice, and Apply and Cancel work as before. The rules are
one table in `SrpNeeds` (the code that decides each in brackets); the needed row's shown value counts,
pending or saved.

| Choice | Does nothing unless | Before | Now |
| --- | --- | --- | --- |
| Horizon AO (Extra effects) | Ambient occlusion HDAO or SSDO (`ssao::horizon_filter`) | switchable, the other AO drew; its hint's first line names High and Ultra | disabled with its value while unmet |
| Reflections (Extra effects) | Lighting High (`options::use_ssr`, `>= 2`) | switchable, no reflection pass ran; its hint names High lighting | disabled with its value while unmet |
| Motion blur | Postprocessing above Minimal, or TAA (`stage_postprocess::execute`, above) | changeable, no blur; its hint said "Requires postprocessing above Minimal" | disabled with its value while unmet |
| 3D render scale 85 % and 67 % | Antialiasing TAA (`render_size::temporal_enabled`) | the scene drew at 100 % and the row showed 67 %; its hint said they need TAA | picking one sets Antialiasing to TAA; one shown without TAA is dimmed |

- A row that needs another is disabled and dimmed with its value (its arrows and keys off, the pointer
  kept for its tip) and comes back as soon as a row serves. Its explanation names the need: on the main
  page a last line of its hint, on Extra effects a line under the cost in the help column.
- Some choices of a row need another (render scale): picking one sets the needed row to its first
  choice that serves, as a pending change the row shows (and blinks, the stepper's own glow); Cancel
  takes both back. A saved 85 or 67 with another antialiasing stays saved: the list is dimmed and its
  hint names TAA until TAA is picked. The render scale's choices are in `render_size.rs`'s
  `Scale::ALL` order (100, 125, 150, 85, 67); a client without 85 and 67 never shows them.
- The line is `st_srp_needs` ("Needs %1$s: %2$s."), with the needed row's own label and its choices
  that serve, joined by " / ": "Needs Ambient occlusion quality: HDAO / SSDO." The combined client
  gives it as entry 58 of `root.srp_hud_texts`, after #4480's 18 (patch 83's `TEXTS`); without it
  nothing here acts. Motion blur's hint lost its fixed "Requires postprocessing above Minimal" line,
  which was wrong with TAA.
- Already so before: Borderless is disabled unless Fullscreen is ticked, the Vulkan options button
  unless the Renderer shows Vulkan/DXVK. Not covered: with HDR output on, the run is borderless
  whatever Borderless says (`hdr_output.rs`, only on an HDR display; its hint says "Fullscreen uses
  borderless"); Wide bloom does nothing on the maps with Vostok 0.11e post (`v011w_render.rs`),
  Horizon AO nothing on the 0.11e scenes, on maps with a negative AO radius and with the console's
  `r_ssao_use_filtering off`: maps and a console switch, not rows.
- `tools/check display-hints` (`SettingsHarness.checkNeeds`) checks each need in both states, the
  render scale pick, Cancel and Apply, in English and Croatian (the longest lines) at UI scales 1, 1.5
  and 2, and every language's lines inside the help column and the window.
