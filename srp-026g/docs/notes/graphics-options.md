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
  The presets leave 3D render scale alone. Apply changes it at the next frame, without a restart
  (the window's targets are made again at the new size; renderer-026g.md §10.1, "Changed at Apply").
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
- Postprocessing: Minimal draws no motion vectors (TAA ghosts on moving things; no motion blur, whatever
  Motion blur says), no sun rays; the AO's temporal filter works only at High. Motion blur's three
  levels are the blur's length (0.2, 0.6, 1.0) at the same cost.
- Anti-aliasing Off saves little over FXAA (0.3 ms, "GPU time" below), and thin railings, wires and grass crawl.
- **Antialiasing: five choices, the least FPS cost first** (patch 422; the owner, 2026-12-22, of SMAA
  T2x: its own choice, "all need explanations for people to know what they choose", "good UX").
  - The list: Off, FXAA, SMAA 1x, SMAA T2x, TAA (`smaa.rs` LIST): the two that only smooth edges, then the two
    that also calm flicker. `r_antialiasing_method` keeps the
    method's value (Off 0, FXAA 1, TAA 2, SMAA 1x 3, SMAA T2x 4), so a saved stock value means what it
    meant. The row shows the running method at its place (`options.item_initialized`, in
    options_tab::initialize_data after the item's initialize, patch 348's) and Apply writes the method
    of the place shown (`options.item_applied`, after patch 348's option_apply_value). A value outside
    the five draws no anti-aliasing and shows as Off.
  - Apply changes it at the next frame, from any choice to any other: SMAA's three passes and SMAA
    T2x's resolve are compiled at every start (the FXAA effect's techniques 1 to 3; the temporal
    effect's technique 2, `smaa_resolve`, before the upscale's 3).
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
  picture, then each choice says what it looks like and costs; the known names stay (SMAA, FXAA, TAA; SSAO,
  HDAO, SSDO in brackets).
  - Ambient occlusion's choices are Off, Low, Medium, High (`st_options_ssao`, `_hbao`, `_ssdo`, the list's
    keys at 0x262B74, hold those words). On a map without a bake: Low 8 samples, Medium 16 of the same shade
    (`ssao_contact`, `ssao_contact_hq`), High Medium's and SSDO, which dims the sun and the lamps in the same
    places. On the 0.11 weathers Low and Medium are one program (`ao_contact.rs`, Pair::V011w).
  - With the map's bake, Low and Medium draw the same. High does not: the baked draw then also writes the blocked
    direction (`baked_ao_resolve_bent`, target 29), which the sun and the lamps read.
  - The row's hint is one text, under 512 bytes: all the exe sends for it (484 in Ukrainian). More needs the exe to join
    texts as it does for Antialiasing.
    So it does not say that Low and Medium are one picture on a baked map.
  - Baked occlusion had a row in Extra effects until 2026-12-23, when the owner agreed to remove it: a map's bake is
    drawn whenever Ambient occlusion is not Off (`ssao.enabled` is not reached with Off). The console's
    `srp_baked_ao on|off` compares; it is not saved (`baked-ao.md`).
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
