# Graphics options: what each one does, and its hint

The owner (2026-12-09), finding his own settings had anti-aliasing off and texture filtering off: "either
way we shouldn't have options which make the game look bad, or at least it needs to be explained
clearly"; "we also have +/- for Vulkan options, maybe we can have the same for those too".

## Hints

- Every shown row of the Graphics tab but Monitor and Gamma shows a hint when the pointer rests on it, the
  Vulkan options' tip (`dxvk-option.md`, "Hints": CLIK's ToolTip, `SrvProfileTipRenderer`, the "+"/"-"
  sign column). Each tip explains the control, a benefit (+) and a cost (−). The two rows whose choices were bare
  names, Antialiasing and Ambient occlusion, have a line for each choice instead ("What the names mean" below).
- The arrow rows (CLIK `OptionStepper`) are ToolTips now, as `Button` is (`OptionStepper` extended
  `UIComponent`); its `configUI` calls the base's, which adds the hover listeners. The row's label is
  part of the stepper, so the tip comes over the label and the arrows alike. A ToolTip that the pointer
  is already over ignores the MOUSE_OVER of moving between its own parts (an arrow and the label), so the
  tip stays instead of restarting.
- The label of 3D render scale is the short name the preset hint uses in every language but English: with "3D" in
  it the Russian label was cut off (the harness measures them).
- Texts: patch 83's `srp_hud_texts` (`hud_options.rs` TEXTS) gives 17 more after the Vertical sync
  hint: the rows of `SrpVideoTab.HINTED` (Resolution, Full screen, Antialiasing, Graphics quality,
  Shadows, Lighting, Shaders, Postprocessing, Ambient occlusion, Particles, Motion blur, Distance
  detail, Texture filtering), then Renderer, Performance readout, 3D render scale and Occlusion culling;
  the Extra effects page's entries follow them (the table under Extra effects below);
  the Antialiasing row's hint carries its choices' lines too ("Antialiasing: five choices" below).
  All twelve dictionaries supply the `st_srp_*_hint` entries. The menu creates the Distance detail
  picker before the renderer requests the texts so the first synchronous reply can reach it.
- Not checked in the game: the tip's look and place in Scaleform (the Ruffle harness, `hud-options/check.sh
  --display-hints`, hovers every row in every language and checks the tip is inside the window).

## What the options do in 0.26g (read in the exe)

- The tab's items: 0x26274D..0x262C10 (`options_item_int` 0x261100: command, count, labels). The menu's
  index is the command's value. Defaults (`render::options::set_default_values` 0x3CD4D0): the quality
  rows at the Medium preset, `r_antialiasing_method` 2 (TAA; the stock label "2xTAA" until 2026-12-11), `r_max_anisotropic` 4 (16x),
  `r_graphics_quality` 2.
- Patch 439 extends the **Antialiasing** list to five choices ("Antialiasing: five choices, the
  least FPS cost first" below). The labels and count reach options_item_int on the stack at
  0x26286D. The default stays TAA. The performance report keeps its current wire format and
  represents 3 and 4 as unknown (FFh) so an older receiver can still parse the report. See
  renderer-026g.md section 10.
- Presets (0xA702B8, copied to 0x1F1B188 at 0x1FFA1A; patch 19 adds Distance detail; the table is the
  stock one, patch 344 below changes three cells): only the ten
  quality rows. None sets anti-aliasing or texture filtering; neither does the Default button
  (`apply_default_graphic` 0x1FF460: every quality row to its last choice).

  | preset  | tex | geom | shadow | light | shading | decor | post | AO | particles | motion blur |
  |---------|-----|------|--------|-------|---------|-------|------|----|-----------|-------------|
  | Minimum | Low | Med  | Low    | Low   | Low     | Low   | Min  | Off  | Low       | Off         |
  | Low     | Low | High | Low    | Low   | Low     | Low   | Low  | SSAO | Low       | Low         |
  | Medium  | Med | High | Med    | Med   | Med     | Med   | Med  | SSAO | Med       | Med         |
  | High    | High| High | High   | High  | High    | High  | High | Baked AO | High      | High        |
  | Ultra   | High| High | Ultra  | Ultra | Ultra   | High  | High | Baked DO | High      | High        |

- **Sun contact shadows** (off by default) adds a short dark edge on the unlit side of a
  sunlit object where the coarse shadow map missed the contact. This costs up to 16 extra depth
  reads per lit pixel. Apply changes it during play on either renderer. Cancel restores the saved
  value. Presets leave it alone. The console variable is `srp_sun_contact` in user.cfg.
  Patch 83 publishes it to the render thread after user.cfg loads and when the menu applies it.
  See [the sun mask](renderer-026g.md#46-the-suns-shadow-on-the-screen-stage_shadow_maskexecute-0x1a1910-sun_shadowps)
  for limits. The Ruffle test checks labels, tips, state and placement in twelve languages.
- **Specular AA** widens highlights on uneven surfaces to reduce sparkle
  in motion. Off by default. Apply saves `srp_specular_aa on` or `off`
  to user.cfg and switches the filter at the next view, including materials
  already on screen. Both renderer choices use the same setting. Presets
  leave it alone. Cancel keeps the saved choice. The renderer reads the
  initial value from patch 83 and holds one value throughout each view.
  In rain the wet pass keeps the same promise for thin and round wet
  things (`wet-gloss`, renderer-026g.md, "The wet pass").
  The Ruffle test exercises both renderer choices and all twelve dictionaries.
  Scaleform and moving geometry still need a game test.
- **Wide bloom** is off by default and independent of presets. Apply
  saves `srp_wide_bloom on` or `off` to user.cfg. Cancel leaves it
  alone. The next bloom pass uses the new setting. It changes the native
  bloom path in either renderer, preserving 0.11e profiles. See
  renderer-026g.md section 10. The Ruffle test covers all twelve
  languages. Scaleform still needs a game test.
- **Reflections** changes the opaque reflection pass on Lighting High.
  Patch 440 starts from the saved `srp_smooth_reflections` choice.
  It defaults to off, including for old user.cfg files with Lighting 3.
  Low and Medium do not run the opaque reflection pass. The independent
  switch avoids opting old Ultra users in by accident. Apply changes the
  next mask. Presets leave it alone. The DirectX and Vulkan
  choices use the same shaders. Check the edges of wet ground in motion,
  especially in front of other players. The GPU cost depends on how much
  of the picture is glossy.
- **Distance detail** is the eleventh preset row. Minimal selects Normal. Low, Medium, High and
  Ultra select Maximum, as do the Default button and a new profile. Existing profiles keep their
  saved choice until the player changes the preset or the row itself. Picking a different detail level selects Custom.
  The presets leave 3D render scale alone. Apply changes it at the next frame, without a restart
  (the window's targets are made again at the new size; renderer-026g.md §10.1, "Changed at Apply").
  The two additional choices, 85% TAA and 67% TAA, compute the opaque scene's
  colour at fewer points and draw all else at the window's size. With another
  antialiasing they keep the full window size. Turning TAA back on resumes the requested scale. The menu stores
  85 or 67 in `srp_render_scale`. The first three entries retain their
  original order and 100% is still the default. See renderer-026g.md §10.1.
- Tone mapping (`srp_tone_mapping`) is also independent of the presets.
  Classic is the default. Filmic uses a trimmed luminance meter and a curve of
  its own before grading, with the colour of the game's curve in dark and middle
  tones; a 0.11 weather keeps its own curve and takes the meter alone. Bright light and
  dark corners can look different. Apply changes the meter and colour
  curve together in the next frame, keeping the previous exposure as the
  starting point. See renderer-026g.md §10 for measurements.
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
- Anti-aliasing Off saves little over FXAA (0.3 ms, "GPU time" below), and thin railings, wires and grass crawl.
- **Antialiasing: five choices, the least FPS cost first** (patch 439; the owner, 2026-12-22, of SMAA
  T2x: its own choice, "all need explanations for people to know what they choose", "good UX").
  - The list: Off, FXAA, SMAA 1x, SMAA T2x, TAA (`smaa.rs` LIST): the two that only smooth edges, then the two
    that also calm flicker. `r_antialiasing_method` keeps the
    method's value (Off 0, FXAA 1, TAA 2, SMAA 1x 3, SMAA T2x 4), so a saved stock value means what it
    meant. The row shows the running method at its place (`options.item_initialized`, in
    options_tab::initialize_data after the item's initialize, patch 348's) and Apply writes the method
    of the place shown (`options.item_applied`, after patch 348's option_apply_value). A value outside
    the five draws no anti-aliasing and shows as Off.
  - Apply changes it at the next frame, from any choice to any other: SMAA's three passes are compiled
    at every start (the FXAA effect's techniques 1 to 3), and SMAA T2x's resolve is TAA's program
    (patch 451, `frame_resolve.rs`).
  - What each draws, as its line of the hint says:
    - Off: nothing; the sharpest picture; jagged edges, thin lines and grass flicker.
    - SMAA 1x: one sample a pixel, its edges found and blended (three passes); sharp; a line thinner
      than a pixel breaks into pieces that flicker as the view moves (#4525).
    - FXAA: one pass after a light pre-sharpen; softer than SMAA 1x, and thin lines flicker as with
      Off (far handrails walking: off 6.3, FXAA 6.6 luma levels, renderer-026g.md 10.1). The cheapest
      of the four: 0.2 to 0.3 ms where SMAA 1x takes 0.35 to 0.65 in the last round of timings (2026-12-23).
    - SMAA T2x: SMAA on frames jittered by the stock pair, each averaged with the one before
      (renderer-026g.md 10, version 4): far rods 47 to 79 % lit, 2.7 to 1.0 pieces; grass changes
      0.19 to 0.03 % standing; textures 2 to 4 % softer; what the motion vectors miss (particles, a
      moving thing's edge) shows for a frame where it was. SMAA 1x's passes, one resolve and the
      objects' motion vectors: the most GPU time of the five.
    - TAA: eight jittered frames accumulated (patch 347): the steadiest and the softest, more in
      motion; what the vectors miss can trail. The 85 % and 67 % scales need it.
  - GPU time of each choice's own passes over Off (a bench of 2026-12-23, not the game: RTX 3060 Ti, DXVK, 2560x1440,
    100 %, a picture of 15 % edge pixels, TAA's and T2x's resolve on a made-up scene): FXAA 0.28 to 0.34 ms, SMAA 1x
    0.41 to 0.58, TAA 0.83 standing and 1.0 moving, SMAA T2x 0.97 to 1.13 and 1.05 to 1.21 (by the SMAA pack).
    TAA and T2x also need the objects' motion
    vectors, a second draw of the depth and its copy, which it does not count. So the hint says "the least" of
    FXAA, "small" of SMAA 1x and "more" of the last two.
  - The 3D render scale with SMAA T2x: 100 % at the window's size; 125 % and 150 % draw the scene
    larger (the jitter half a scene pixel) and scale it down; 85 % and 67 % compute the opaque
    scene's colour at fewer points and draw all else at the window's size, with TAA only
    (renderer-026g.md 10.1, "Below native resolution"):
    with any other choice they draw at the window's size, so the scale's list is dimmed with "Needs
    Antialiasing: TAA." and picking 85 % or 67 % sets TAA (`SrpNeeds.as`). SMAA T2x serves Motion
    blur's need at Minimal post-processing as TAA does: the stage's TAA flag (0x1B2E52).
  - The hint: the row's two lines (`st_srp_antialiasing_hint`) and each choice's line, five
    texts of their own (`st_srp_aa_*_hint`), which the exe joins under the row's line in the list's
    order into the one hint `srp_hud_texts` gives (`hud_options.rs` antialiasing_hint, `smaa.rs`
    CHOICE_HINTS): a dictionary's text holds less than 512 bytes (translate_text copies a text under
    200h bytes, `check_localization_026g.py`). In the tip each line is a field of its own, no wrap: seven
    lines, the longest 132 characters (Hungarian), inside the 1280 pixels of the smallest window the harness
    checks.
- **What the names mean** (the owner, 2026-12-23: "AA and AO options are not explained clearly for users", "if
  they don't know what AA and AO is and which options do what"). A row's hint says first what is seen in the
  picture, then each choice says what it looks like and costs; the known names stay (SMAA, FXAA, TAA; SSAO). Ambient
  occlusion's has its choices' lines alone (below).
  - **Ambient occlusion's choices are named by what they draw: Off, SSAO, Baked AO, Baked DO** (the owner, 2026-12-27:
    "some AO use it and some not", "the one that isn't using it is the original"; "don't name them just Low / Medium /
    High", "write which type of AO it is"). `r_ambient_occlusion_quality` 0 to 3; the list's keys (0x262B71, the
    table 0xA74380) are `st_options_off`, `_ssao`, `_hbao` and `_ssdo`. The names are the same in every language, as
    FXAA and TAA are: translated, Russian, German, Hungarian and Portuguese are wider than the row's 90 pixels. The
    hint has each language's own word.

    | Choice | A map with a bake | A map without one | On a 0.11 weather without one |
    |---|---|---|---|
    | SSAO (1) | Same as without one. No bake is loaded (`ssao::takes_bake`). | 0.26g's `ssao_hemisphere_optimized`, 32 screen-space samples | 0.11e's `ssao_accumulation_hq_v011w`, 24 samples |
    | Baked AO (2) | `baked_ao_resolve`: the bake's occlusion | 0.69d's `ssao_contact_hq`, 16 samples for a nonnegative radius, otherwise 0.26g's stable-radius program | the same as SSAO |
    | Baked DO (3) | `baked_ao_resolve_bent`: the same and the blocked direction (target 29), by which the sun and the lamps are dimmed | Baked AO's and `ssdo`: the direction from the screen, 32 samples | the same, with the `ssdo` pass |

    SSAO keeps the original technique 0 regardless of the map's radius. The lighting pack selects 0.21's
    own version on its ports. Scenes with 0.11 lighting need that version's neutral value of 102/255.
    At quality 2 and above the map's bake replaces the screen search. `use_ssdo` (0x3CD440) requires
    quality 3 with `r_ssdo`.
  - A new profile starts on **SSAO** (`set_default_values` copies the Medium preset's 1, 0x3CD7CC), and the presets Low
    and Medium pick it: baked shade comes with High, Ultra, the Default button (each row's last choice) or the row
    itself. A saved 1, Low before, stays SSAO.
  - The row's hint is one line a choice, its type and what it costs, and does not explain occlusion (the owner,
    2026-12-27: "People know that already either way"). The 200 MB are the bake's 193 on Vector and 232 on the Radar
    Station (`baked-ao.md`). The FPS cost of the bake against the screen's is not measured, so the hint names none.
  - Baked occlusion had a row in Extra effects until 2026-12-23. The console's `srp_baked_ao on|off` compares the two
    from the next frame with Baked AO or Baked DO picked; it is not saved (`baked-ao.md`).
  - Extra effects' texts say what is seen, then the gain, then the cost. What the costs rest on (benches of the
    drafts, RTX 3060 Ti, not the game): Fine sun shadows (`srp_sun_contact`) 0.06 to 0.12 ms at 1280x720 (#4362; a hit needs its
    blocker on the screen), Wide bloom no dearer than the stock blur (#4398; it changes nothing under a 0.11e post
    profile), Detailed reflections 0.84 ms against 0.45 on a glossy floor at 1280x720 (#4406), Tone mapping within the
    stock meter's time (#4408; on a 0.11 weather only its meter works, `v011-weather.md` "Filmic tone mapping"), HDR output 0.37 ms at 1920x1080 and about 48 MiB (#4418). Highlight smoothing (`srp_specular_aa`) has no
    timing: its text says "can".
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

- **HDR output** (patch 428) appears when the output reports an attached HDR desktop and
  a usable peak. Apply saves `srp_hdr_output off|100|200|300` in user.cfg. Off is the
  default. The other choices are paper white in cd/m², capped at the display's peak.
  Restart to change the swap chain. An HDR launch uses a window or borderless fullscreen.
  The Borderless checkbox still saves the preference for SDR. Moving to an SDR monitor
  hides the row on the next refresh without deleting the saved HDR choice.
  See [the display path](renderer-026g.md#hdr-output) for requirements and limits.

## Optional full-page effects layout (#4480)

The combined 0.26g preview uses the same modal Settings window. **Extra effects**
opens both columns together. The normal Graphics selectors move out of the hit
and focus paths until Back or Esc. Each effect uses a quality selector. The
name and value take a single click as well as the arrow buttons. Hover or
keyboard focus shows the description, benefit, cost and when the choice
takes effect. Changes stay pending across the two pages until Apply or Cancel.

This movie can run with the released client. With its ordinary 40 entries in
`root.srp_hud_texts`, there is no Extra effects button and the movie asks for
no extra settings. The combined client appends 16 translated entries.

| Zero-based entries | Contents |
| --- | --- |
| 40–45 | Three-line hints for Sun contact shadows, Specular AA, Wide bloom, Reflections, Tone mapping and HDR output |
| 46–47 | Extra effects and Back to quality |
| 48–49 | Off and On |
| 50–55 | The timing of each option in hint order, such as Changes on Apply or Applies after restart |

The movie asks the six names in `SrpExtraEffects.NAMES` on entry. Only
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
  that serve, joined by " / ". The combined client
  gives it as entry 56 of `root.srp_hud_texts`, after #4480's 16 (patch 83's `TEXTS`); without it
  nothing here acts. Motion blur's hint lost its fixed "Requires postprocessing above Minimal" line,
  which was wrong with TAA.
- Already so before: Borderless is disabled unless Fullscreen is ticked, the Vulkan options button
  unless the Renderer shows Vulkan/DXVK. Not covered: with HDR output on, the run is borderless
  whatever Borderless says (`hdr_output.rs`, only on an HDR display; its hint says "Fullscreen uses
  borderless"); Wide bloom does nothing on the maps with Vostok 0.11e post (`v011w_render.rs`):
  maps, not rows.
- `tools/check display-hints` (`SettingsHarness.checkNeeds`) checks each need in both states, the
  render scale pick, Cancel and Apply, in English and Croatian (the longest lines) at UI scales 1, 1.5
  and 2, and every language's lines inside the help column and the window.
