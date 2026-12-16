# A collimator's reticle chosen per scope (0.69d0's reticle modification)

**Version scope:** 0.69d0 as the reference, client 0.26g and srp's lobby server as the target. The
owner (2026-11-27): "implement dot modification for scopes like 0.69 had it"; "different colors,
sizes, patterns"; "you set it on a scope, which then applies to every weapon which has this scope".
Tags: PROVEN (read in the data or code named), LIKELY, OPEN, [srp] our choice.

## Player controls

Right-click an owned collimator in Inventory or a fitted slot in Attachments and choose
**Modification**. Left-clicking a slot in Attachments still filters the inventory.
With the editor open, click any owned copy in the grid to switch the model and
controls in place. Right-click a copy for **Modification**, **Buy** or **Sell**.
The two shortcuts appear when both fitted scopes are editable. Pattern, size and
colour save on click. Brightness previews while dragging and saves once on release.
All edits are free. The grid also shows a silver offer for each unlocked model
you do not own. Click the offer to try a design on the workbench, then choose
**Buy** and confirm the price to keep it. Switching away discards a trial.

Both previews show the same short hint for dragging to rotate and scrolling to zoom.
The side controls take its place when a second sight is fitted on the weapon.
Double-clicking the scope preview also resets its camera. Esc or the X returns to the
previous view. The saved mark follows the item to every weapon, including the one
the lobby character holds. Selling the item clears its choice.

For a second setup, right-click the module in Inventory or in its fitted slot and choose
**Buy**. Confirm the price, then choose **Modification** on the new copy. Buying a copy
leaves the first one fitted. Each owned collimator shows its own mark above the name at the
bottom right. The fitted slots and the floating weapon card show the corresponding marks.

While waiting for players you can rotate the camera around your character
and see both saved marks on the mounted sights. In first person both
marks stay on their models when you lower the view.
The six shortcuts below work with the view raised or lowered. They edit only the
selected sight. After switching to the side sight, lowering the view keeps it selected.

Lobby choices persist. Changes in a match stay with the same copy across deaths and
kit changes until the match ends or the player leaves. The next match starts with
the saved lobby choices. The [active sight](second-sights.md#local-view-after-a-respawn)
also survives respawns, but changing kits or starting a match returns to the main sight.

A teammate sees both mounted marks on the held model, including live changes.
A pickup carries the last holder's pattern, size, colour and brightness for each
sight. Editing that pickup affects the next drop and leaves both accounts alone.
If no player supplied a design, the model starts with its default.

Pattern, size and colour each wrap after their last option. Brightness uses the same
scale as the lobby slider and stops at either end. Rebind all six keys in
**Settings → Controls** under the sight switch. The editor shows the applied bindings,
including unbound actions.

| Setting | Default key | Behaviour |
|---|---|---|
| Pattern | Page Up / Page Down | Next / previous pattern, wrapping in both directions |
| Size | End | Cycle 100%, 80%, 60%, 40% |
| Colour | Home | Cycle the scope's colours |
| Brightness | Insert / Delete | Raise / lower by one, limited to 0–10, default 6 |

Every shop collimator now offers all ten patterns and eight colours (red, green,
blue, yellow, orange, cyan, magenta and white). The original lists in
`reticles.tsv` stay first so existing defaults and saved indices keep their meaning.
`edit.py` appends the remaining patterns and colours in a stable order. Built-in and magnified optics keep their
original markings. The server and client use the lists in `data/srp_reticle` without hardcoded
scope IDs. Sharing a design changes no match simulation, world or replay data.

An earlier branch, `feat/scope-reticles` (983949c51, 2026-11-15, not merged), kept the choice per
weapon in the scope variant's kit bits. The variants are retired since then, and the owner now wants
the choice per scope, so that branch is not the base for this work.

## What 0.69d0 had

### The data (PROVEN, `gameplay/game.options`)

Only the ten collimator modules have the keys. A magnified scope has one reticle and no choice.

- `possible_reticles`: a list of `{path}`, the reticle models. Index 0 is the default.
- `reticle_colors`: a list of float3 colours.
- `attach_params.slots_to_add { id: reticle, locator: aim }`: the reticle is a model of its own,
  drawn at the optic's `aim` locator. The piggyback sights have `reticle_2` and `reticle_3`.

| module (our scope item) | shapes, in order | colours |
|---|---|---|
| `aimpoint_compm4_collimator` (2110) | dot_04, dot_03, dot_02, dot_01 | red, green |
| `eotech_552_collimator` (2109) | eotech_552_o (ring and dot), eotech_552_xr308, dot_04..01 | red, green |
| `eotech_xps2_collimator` (2114) | the same as the 552 | red, green |
| `ekp8cobra_collimator` (2108) | dot_04..01, ekp8cobra_cross, ekp8cobra_tick, ekp8cobra_tick_with_dot | red, green |
| `ncstar_4_collimator` (2113) | dot_04..01, ncstar_4_cross, ncstar_4_bullseye, ncstar_4_starburst | red, green, blue |
| `leupold_dppro_collimator` (2112) | dot_04..01, leupold_dppro_triangle | green, red |
| `docter_red_dot_sight_collimator` (2111) | dot_04..01 | green, red |
| `hensoldt_rsas_collimator` (2116) | dot_04..01 | green, red |
| `walther_competition2_collimator` (2120) | dot_04..01 | green, red |
| `belomo_pk01_collimator` (2115) | dot_04..01 | red, green |

- The dot's four sizes are four models (`ncstar_4_dot_04` .. `_01`). The other shapes have one size
  each. So 0.69d0 kept size and shape in one list; colour was a list of its own.
- The 13 reticle models are each one quad, under
  `models/weapons/modules/collimators/<optic>/reticles/<name>_reticle.model`. They share one material,
  `material_instances/weapons/modules/collimators/collimator_reticles`, which is a forward effect.
  Its emission texture is the atlas `textures/weapons/modules/collimators/collimator_reticles/collimator_reticles`
  (the shape is the atlas's alpha), with `collimator_reticle_noise` as its transparency texture.
  `emission_color` and `autoexposure_bias` are model parameters (`is_model_parameter`).
- The module items had a rarity. In `game.options` a collimator's `parameters/rarity` lists 0, 1 and
  2 (grey, green, blue). The orange (3), gold (4) and legendary (5) rarities came from drops
  (`modules_drop_options/modules_rarity`) and chests.

### The exe (PROVEN, `private/music-research/retail-069d.exe`; rows in `tools/re-kit/v069d/functions.tsv`)

- **Load.** The collimator's module loader (0x20023cda4) reads `possible_reticles` into a vector of
  model resources and `reticle_colors` into a float3 vector at module+0x1d0/+0x1d8.
- **State.** A collimator module item keeps three bytes: +0x302 the shape, +0x303 the colour, +0x304
  the brightness. They are part of the weapon state in the world (0x2006ce5e9 reads three bytes for
  each module). The module's visual has a copy at +0x2b0..+0x2b2. The shape and colour index into
  the module's lists modulo their length. Brightness is clamped to 0..10. The item's constructor
  (0x200134e10) LIKELY sets 0, 0 and 6.
- **Input, in a match.** Five key actions (the table at 0x200aa1c20, input bits 46..50):
  `reticle_next` (PageUp), `reticle_prev` (PageDown), `reticle_next_color` (Home),
  `reticle_inc_bias` (Insert), `reticle_dec_bias` (Delete). `process_reticle_input` (0x2006cd120)
  handles them:
  - **Shape** (0x2006d8420) changes only if the module's rarity (+0x240) is 3 or more, which is
    orange or better.
  - **Colour** changes only if the rarity is 4 or more, which is gold or legendary.
  - **Brightness** (0x2006d8520) has no condition. It steps between 0 and 10.
  - Each change goes through 0x200343c10. That becomes the player's timed record
    {module dict id, shape, colour, brightness}, which 0x200344190 applies to every module of that
    dict id on the player's weapons (0x200344360 applies it from the input history). The choice
    belongs to the module type, not to the gun.
- **Draw.** `weapon::update_transforms` (0x2002b9260) compares the item's bytes with the visual's
  copy each frame. For a byte that differs it calls the apply function for the shape (0x2002bafd0),
  the colour (0x2002bb4b0) or the brightness (0x2002bb780):
  - The shape picks the reticle model `possible_reticles[shape]`, which goes into the scene at the
    reticle slot (0x2006062c0, 0x200605690).
  - The colour and brightness go to that model's material parameters through 0x2006051c0. It takes
    {float3 `reticle_colors[colour]`, float brightness, flags 1 colour | 2 brightness}, which become
    the model parameters `emission_color` and `autoexposure_bias` (LIKELY by the flags; the
    material has no other colour parameter).
- **Kept across matches.** Each apply also writes {dict id, shape, colour, brightness} into a table
  of 512 entries in the game object (0x20011c250, +0x16cf8c0). `survarium::game::load_stored_scopes_data`
  (0x20011b940, a qualified diagnostic) reads that table from the local file `scopes.data`, and
  0x20011be80 writes it back. A new module visual takes its entry by dict id (the chunk at 0x2002c4790).
  The choice was the player's own, on their machine, per module type.
- **Who sees it.** The reticle model is drawn only in the holder's first-person aimed view.

### The UI (PROVEN, `flash_movies/lobby_menu.swf`, `hud.swf`, `localization/*/localization`)

- There was no lobby control. The module's tooltip (`ModuleTooltip`) lists, for a collimator,
  `st_change_reticle` "Change reticle:" and `st_reticle_brightness` "Brightness". From orange rarity
  it adds `st_reticle_collimator` "Type", and for gold or legendary also `st_reticle_color` "Color".
- The key bindings' names are `st_next_reticle` "Next collimator reticle",
  `st_prev_reticle` "Previous collimator reticle", `st_next_reticle_color` "Change reticle color",
  `st_inc_reticle_bias` "Increase reticle brightness" and `st_dec_reticle_bias` "Decrease reticle
  brightness". The texts exist in all of 0.69d0's languages.

So in 0.69d0 the reticle was neither a modification, an upgrade slot nor a shop item. Brightness
was free. Shape and size came with an orange module, and colour with a gold or legendary one. All
three were changed in a match with keys and remembered per module type in a local file.

## Before this change, how 0.26g drew a collimator's reticle (PROVEN, `attachments-scopes.md`)

- Each collimator's aimed model (pack `weapon-modules`) has the players' emitter baked in: a dot
  0.66 mm across, or the EOTech ring. It sits at the optic's `aim` place, scaled to the lit size of
  0.69d0's `ncstar_4_dot_04`. Its material is `weapons/modules_069/collimator_glowing_dot_red` (red,
  with the fade by angle removed, pack version 8).
- Only the local player's weapon ever adds an aimed model to the scene
  (`add_aimed_rifle_scope_to_scene` 0x244B60 from `weapon::draw` 0x244E10, first person only).
  A second sight's aimed model is asked for at the cook and drawn in place of its own (patch 161,
  `attachments.draw` 0x245017).
- The renderer cannot recolour one surface of a model. Per-model parameters reach only materials
  appended to a model (`scene_renderer::set_model_material_parameter_impl` 0x24E60). So a colour is
  a material of its own, and a shape or size is a mesh of its own.

## The build's contract [srp]

The client patch is 396. Pack `weapon-modules@59` supplies the models and
`scope-reticles-1.json` supplies the lists.

### The data: `data/srp_reticle` in a scope item's config

An edit list, `scope-reticles-1.json`, made by `scripts/scope-reticles/edit.py` from
`scripts/scope-reticles/reticles.tsv`, adds one table to each listed scope item's config. Every
scope item without the table has no choice: the server refuses a choice for it, and the exe draws
its aimed model as it is.

```text
data/srp_reticle {
    patterns: [ { name: "dot", model: "weapons/reticles_069/dot" }, ... ]   1..16, index 0 the default
    sizes:    [ 1.0, 0.8, 0.6, 0.4 ]                                       1..8 scale factors, index 0 the default
    colours:  [ { name: "red", rgb: [1.0, 0.0, 0.0] }, ... ]                1..8, index 0 the default
}
```

- `name` is ASCII `[a-z0-9_]`, at most 23 bytes. The window's text for a pattern is
  `st_srp_reticle_pattern_<name>` and for a colour `st_srp_reticle_colour_<name>`.
- `model` is a static model of pack `weapon-modules@59`. It is a quad lit by its own emission, centred at its
  local origin, with its sight line along the model's +z as the aimed model's. Its size at scale 1.0
  is 0.69d0's. Its one material is `weapons/reticles_069/reticle`, whose `constant_emissive` and
  `constant_emissive_multiplier` are model parameters.
- `sizes` are factors on the model's own size, the same for every pattern. The default list is
  0.69d0's four dot sizes as ratios to `ncstar_4_dot_04`.
- Brightness is not in the data: it is 0..10 everywhere, default 6 (0.69d0's), and the exe maps it
  to the emissive multiplier.
- Index 0 of each list must look like today's reticle: the dot, or the EOTech ring, in red
  (every dot is red today). So red comes first on all ten, although 0.69d0 put green first on the
  Docter, DeltaPoint, RSA-S and Walther; changing those prefixes would remap existing choices.

### The server

Built on `feat/reticle-server` (`survarium::v026g::reticles`, `session::v026g::reticles`,
`persist/reticles.rs`, `lobby::reticles`).

- `g26_scope_reticles(account_id, item_id, pattern, size, colour, brightness, PRIMARY KEY
  (account_id, item_id))` (schema step 38), one row for each scope item whose choice is not the
  default. A save writes the account's choices whole.
- `survarium::v026g::reticles` reads `data/srp_reticle` of every scope item (category 22) into
  `Reticles` (by dict id, at most 32 scope items with lists; a malformed table stops srp at start).
  `ReticleLists::reticle(Numbers) -> Option<Reticle>` is the only way to make a `Reticle` other
  than `Reticle::DEFAULT` (0, 0, 0, 6). `Brightness` is 0..=10. `rgb` is a float3 or a list of
  three numbers, each 0..16. A size is above 0 and at most 16. A model is 1 to 95 printable ASCII
  bytes.
- **The request.** `46 05 <kit> <host> <upgrade> <u64 value>`. When host == upgrade it is a
  reticle and nothing else (an item is never its own cosmetic). The item must be one of the
  account's scope items with lists, and the value
  `pattern | size << 8 | colour << 16 | brightness << 24 | 0x52 << 56` (0x52 'R' marks it; bytes
  4 to 6 zero) must be held by the lists (`items_rules::place_upgrade_with` → `Placed::Reticle`).
  Otherwise the second sight's side or a decal's place, as before.
  - In the lobby, the server sends `A9`, the inventory, the account and the money (`wire::after_change`).
  - Match keys use a separate cosmetic message. The server ignores persistent requests from
    an older client in a match before they can change the stored preference.
  - Refused: `84 46 st_cannot_upgrade_item`, then the same.
- **The answer: `A9`.** 0.26g's premium-discount id, which srp never sends. Its transport class is
  "reliable, unique and ordered", so it keeps its order with the inventory and the account. It is
  sent **before every inventory** (`89`): at the sign-in and after every change
  (`wire::after_change`). The inventory's arrival is what makes the movie's items
  (setup_inventory_data), so the table must be there first.

```text
u8 n lists × {                                  every scope type with lists, each once
    u16 dict id,
    u8 n patterns (1..16) × { u8 len, name, u8 len, model },
    u8 n sizes (1..8) × f32,
    u8 n colours (1..8) × { u8 len, name, f32 r, f32 g, f32 b },
}
u16 n items (0..128) × { u32 item id, u16 dict id, u8 pattern, u8 size, u8 colour, u8 brightness }
                                                 the account's scope items with lists, by item id
u16 n second sights (0..1024) × { u32 weapon item id, u32 scope item id }
```

  The lists are those of every scope type, not only those the account owns. A gun picked up in a
  match may carry a scope the account lacks. Its mark uses the same lists as the original holder.
  Each item names a listed scope and indexes its lists. A second sight must be one of
  those items. A weapon occurs at most once in the last list. The server reads this list
  from the account before packing the weapon's upgrades for the older client. The packed
  kit can represent a second sight by model alone, losing the choice between two copies.
- At load a choice is held against the item's current lists. A choice they no longer hold, an
  item with no lists and an item the inventory lacks all read as the default (logged).
- Selling the scope (any change that takes the item out of the inventory) drops its choice
  (`Account::sync_kits` → `ScopeReticles::keep_owned`), and the next save deletes its row.

### The exe (patch 396, Rust module `reticle`)

- **The table** (`reticle/table.rs`, built on `feat/reticle-server`). `A9` is taken at
  `lobby_client.dispatch`: on_message_received 0x274A39, past the messaging ids and before the
  jump table, whose A9 case (the premium discount) never sees it. It is parsed once into a typed
  table of the lists by dict id and the items by item id, held in a `vostok::Lock` for the process.
  A message that does not parse leaves the table empty (one line in the patches' log). Model paths
  go into an append-only pool (`vostok::names::NamePool`), so a model's `&'static CStr` never
  changes.
- For a personal copy, `DrawnGun::profile_item` finds the held weapon in slot 7 or 10
  of the current kit and reads its profile item. `weapon_kit::Logical` resolves that
  item's records. An explicit sight gives its own item ID. A named second sight uses
  the weapon's item ID to look up that copy in `A9`. Both require the model in view
  to match. `reticle::table::drawn` returns the drawing and its edit target together.
  A missing or mismatched copy draws the model's default and accepts no edits. A model
  without lists keeps its existing markings.
- Patch 396 takes the combined arena limit from `0x3b0000` to `0x3c0000` for personal
  copies and to `0x3d0000` for the per-player model banks and pickup history. The item
  mapping and selection code grew the local executable by 8 KiB over the first PR build.
  The 3D editor and combined workbench changes added another 8 KiB in total.
- **The window's side.**
  - `srp_set_reticle(item, pattern, size, colour, brightness)`, five AS3 uints (ints and Numbers
    are taken too). It is hooked at `lobby.callback` after patch 207's `srp_set_upgrade_value`
    (reticle at order 6). It sends `46 05 <kit> <item> <item> <value>` through
    `engine_send_apply_decal` only when the table has the item with lists that hold the choice
    and the inventory has the item. Otherwise it sends nothing and writes a log line (at most one
    a second). Either way it returns al 1 without the native dispatch.
  - The weapon object's `srp_second_item` carries the exact second sight from the same
    table. The packed kit's own item ID already identifies a main sight.
  - `setup_inventory_data`, at `lobby_menu.inventory_item` (0x28867F, the item's AS3 object
    filled), gives each scope item of the table a member `srp_reticle`:

```text
srp_reticle = {
    pattern: uint, size: uint, colour: uint, brightness: uint (0..10),
    patterns: Array of String (the names, in order),
    sizes: uint (how many),
    colours: Array of String (the names, in order),
}
```

    An item without it has no choice: no lists, or a table emptied by a bad message. The movie's
    texts are `st_srp_reticle_pattern_<name>` and `st_srp_reticle_colour_<name>`.
- **The drawing.**
  - Each mounted sight with a table entry draws a mark whenever its normal or
    aimed model is visible in first person. The two instances have independent
    transforms and materials, even when both use the same pattern.
  - Scale the pattern about the module's `aim` locator, then apply the visible
    model's frame. For the main sight this is `[weapon+660h]`.
  - Its emission is the shader constant `solid_color_specular` = `rgb` times the brightness's
    multiplier, on the material appended to the pattern's model ("The drawing, as built").
  - The second sight uses the same part transform patch 161 submitted.
  - Models are queried when first needed and kept for the process.

### The content (pack `weapon-modules@59`)

- 0.69d0's 13 reticle meshes as ten pattern models (the dot's four sizes are one model, the
  size list its scales), each as 0.69d0's (its origin the aiming point, its size 0.69d0's), under
  `weapons/reticles_069/`.
  Each name is 0.69d0's without the optic and size prefix: `dot`, `eotech_ring`, `eotech_xr308`,
  `ncstar_cross`, `ncstar_bullseye`, `ncstar_starburst`, `cobra_cross`, `cobra_tick`,
  `cobra_tick_dot`, `dppro_triangle`.
- The atlas (the noise texture is not used: 0.26g's forward stage has one transparency map, which
  is the atlas's alpha).
- The one material.
- `scripts/scope-reticles/pack.py` overlays the project's @12 patterns on @51. It gives the
  ten fixed emitters zero-area triangles while preserving the original settings and surface names.
  An older archive still mounts the old surface when a patch omits it. Removing its settings alone
  made the native model reader reject all the materials and draw the sight body grey.
- To build @59 run `python3 -I pack.py <packs>/weapon-modules-53 59 --smooth`
  with Rust 2024, NumPy and Pillow. `atlas.rs` draws each curve at four samples
  per old texel along each axis. Packing the tiles into 2048 × 2048 takes
  5.33 MiB for ten BC3 levels through 4 × 4. Each reduction averages the
  squared mask because the material samples both emission and transparency.
  `pack.py` rewrites only the UV pair in each vertex. The dot and the second
  quad of the combined chevron use a separate tile with four times the texels
  on each axis. At the 128 × 128 level the dot spans 21.2 texels instead of
  5.3. On the old tile the four middle samples all had alpha 122, producing
  a flat square. The new one falls from 215 at the centre to 70 on the axis
  and 13 on the diagonal at 18% of the quad width along each axis.

### The movie (`srp-026g/flash/lobby_menu`)

- The right-click menu opens Modification on a specific owned item. Regular modifier
  rolls keep their window and button. The inventory validates ownership and ignores
  predicted IDs. An account update refreshes the editor or closes it when the item
  disappears, changes kind or loses its reticle lists.
- The editor uses the Modification column beside the inventory. It borrows the tile
  list for owned copies and silver offers and restores the previous list and selection on close. A
  fitted shortcut resolves the actual item ID, including a second copy of the same
  model. Selecting another item sends only a local preview request.
- The first owned collimator carries `srp_reticle_offers` for unowned models in
  the current A9. The list is omitted if none are missing. Each entry holds a model
  ID and its default choice and lists. The shop supplies unlocked entries and
  prices, with one tile per missing model. Eligible previews call `srp_inspect_offer`
  with a model ID and four indices. The normal purchase queue associates the
  chosen design with the confirmed copy and drops it on refusal. Only owned item
  IDs reach the server's edit request.
- Right-clicking a fitted module uses the window's normal Buy confirmation. An inventory
  row in the attachment window can also open Modification. A purchase leaves the existing
  slot intact. The miniatures reuse the editor's pattern drawing with a minimum stroke,
  size and opacity so that even the smallest, dimmest choice remains legible. They pass
  mouse events through to the tile. The weapon card puts each mark by its own sight name.
- The separate Left/Right control stays on Attachments and shows the switch key
  (`{SCOPE_NEXT}`) when the second sight is fitted.
- The page displays the in-match keys alongside the choices. Its reference for size
  and brightness is the 3D model on the left. The inventory marks use a minimum stroke
  to remain legible on a small tile.
- The native editor (`srp_inspect_reticle`) uses patch 45's camera request,
  `frame_view`, drag, rotation matrix and wheel. The tick computes the same rows
  for a standalone item as it does for the held weapon. It uses a half-metre
  display for framing. The model and mark have fixed display scale and turn
  around the model's bounding box centre. Use the complete model on the bench.
  The aimed meshes for the RSA-S, CompM4 and PK-01 omit parts of their bodies. The wheel moves the camera through
  the room. A return request restores the previous weapon pose or inventory view.
  Closing (`srp_end_inspection`), deactivation and shutdown release the view. A late
  asset callback only fills the cache.
- A weapon on the bench can be outside the active kit. `srp_bench_reticles` supplies
  both owned item IDs. Each draw checks the fitted models and places the marks with
  their normal lobby models. A separate instance for the second slot lets two copies
  share a pattern with different colours and brightness. Only the first-person view
  receives in-match key edits.
- Outside the workbench, the local character update reads the weapon instance in
  the character's hands and the item from the shown profile. This profile follows
  kit changes even when the game reuses an existing model. The same normal-model
  rendering path checks each fitted ID and type. Squad characters cannot take
  ownership of this view.
- A click or a finished slider drag calls `srp_set_reticle` with all four values.
  During a drag, `srp_inspect_brightness` updates only the current model. No server
  request or grid redraw is needed for intermediate values. The movie finishes the
  drag on release, focus loss, switching copies or closing the page.
- The EOTech ring and XR308 are distinct patterns. XR308 has ticks at the upper dot
  and alternating marks beside the dots below. The small icon follows this layout.
- The header contains the item name alone. The older title remains in the dictionaries
  for local upgrades. Each label, pattern name, colour name, binding and shortcut
  has a text in all 12 languages of `client-patches/localization/`.

## The drawing, as built [srp]

The lobby and a match can both have a mark on screen during a transition.
The lobby, local third-person view and first-person view each have their
own pair of model caches. The inspection view uses the lobby's first slot.
World queries remember their destination until the callback,
even when the user has left the view that requested the model. Only the
first-person pair supplies the keyboard target.

On 2026-12-16 the revision 99 disconnect dump showed one Cobra cross
instance three times in the lobby's model vector and still submitted as
a foreground mark. An instance has just one scene membership byte and
one octree link. Reusing it across scenes could move or remove it through
the wrong tree. The match crashed contracting an empty root at 0x39FD0.
Both downloaded revision 99 dumps failed during an update at 0x3A6B2.
In both, the moving object's node (EBP) had just one member, the first
submitted reticle. The renderer needed to find a different object there.
The third dump also preserved the reticle's own node pointer in a different
tree. The same instance was linked into two trees with just one next pointer.

| Report (local clock of the game) | Object being moved (ECX) | Node's first object (+24h) | Submitted model (+118h is its object) |
|---|---|---|---|
| 12:43:43 | 880596B0 | 850BCF80 | 850BCE68 |
| 13:11:00 | 89040768 | 8531CEF8 | 8531CDE0 |

Both use the revision 99 build's first submitted slot at 0A7D6858. In
the 13:11 report the link at 813C10E4 points to the reticle whose own
node is 84CC4BE4. The list ends there. Disconnect began at 13:11:00.423
and the game logged the exception at 13:11:00.516.

**The renderer's appended material (option a).** Each pattern has its own model asset.
All patterns use the same material asset. The client sets colour, size and brightness
on separate instances for marks that can appear together on the workbench.

The first in-game check used the headless capture rig
(`private/local-clients-reticle-choice/`, 2026-11-27; the AK-74M with the NcSTAR 4, the exe's table
replaced by a stub that steps every 3 s; `captures/proof-a6/`, `sheet-centre-x2.png` the screen's
middle 160 px of each picture): the red dot at size 1 and 0.4 (6 and 4 px across at 1280x720,
centred within 0.5 px), the cross red then green, the green cross at brightness 0, 6 and 10
(dim, as today's dot, bright with the bloom's halo); gone when the aim is let go, back when aimed
again. The ten patterns (`captures/proof-patterns/`, a stub stepping through them every 2.5 s):
each drawn, its aiming point on the screen's centre (the dot's, the rings' and the crosses' middle,
the XR308's top dot), upright (the ticks' and the triangle's tips up, the Cobra cross's post down,
as in the atlas) and not mirrored (the XR308's 6 and 12k right of their dots, 9 left,
`xr308-x8.png` beside `xr308-atlas.png`). A pattern asked for the first time shows a frame or
two later (its query). These early captures used a stub. The integrated checks below exercise the server table.

**How the renderer draws an appended material** (PROVEN, instructions read; rows in the re-kit):

- `stage_forward::render_forward_models` 0x1AB340 draws each forward surface with its own
  material's forward effect, then, for each entry of its model instance's appended list (+1CCh,
  `append_material` 0x1595B0), the entry's material effects for the surface's key
  (`material_effects_instance::get_material_effects` 0x16B070 on entry +90Ch, the key the
  render surface's +48h): `apply_pass`, the entry's parameters over the shader's constants
  (0x159350, each 0x159AD0), then `render_forward_model` 0x1AB0F0 (0x1AB4BB..0x1AB550).
- So an appended "material" is a **material effects instance** (what a render surface's +1Ch
  is), not a material resource: a class 30 material appended crashed the foreground pass
  (ACCESS_VIOLATION at 0x1AB514, its +21Ch read as a list). The patch appends the pattern model's
  own surface's (`get_all_surfaces` 0x159700, the first surface instance's +38h, +1Ch).
- A parameter is a handle {id, name, kind} the renderer fills (`register_material_parameter`
  0x24D30, the id by the name, 0x3C8BC0); `set_model_material_parameter_impl` 0x24E60 copies the
  value into the command and the render thread keeps it per appended entry (0x159550, 0x1592E0).
- forward_default's compile (0x1D9512..0x1D9652) sends `constant_emissive.rgb` times
  `constant_emissive_multiplier`, and 1, as one float4, `solid_color_specular`; the transparency
  is `solid_transparency`. So the reticle's one parameter is `solid_color_specular` =
  (r, g, b) x multiplier, 1.

**The material** (`weapons/reticles_069/reticle`, made of the players' emitter, patch 21's loc2
`collimator_glowing_dot_red`): the atlas as its emissive and its transparency map
(`use_temissive`, `use_ttransparency`), added (`blend_mode` 2: its black is nothing), both sides,
no fade by the view's angle, `constant_transparency` 1 and `constant_emissive_multiplier` **0**:
the model's own pass adds black, the appended copy draws the reticle. `forward_base.ps` has a
program of that switch set for every vertex input type.

**Atlas resolution.** At `forward.compile_begin` (0x1D910D) patch 396
selects the game's resident texture settings only when both maps name
`weapons/reticles_069/collimator_reticles`. The two locals set at
0x1D8F7B and 0x1D8F8C feed both calls to `set_texture` (0x1D950D and
0x1D95E8). The ordinary streamed request starts with five mips. On this
ten-level atlas that leaves a 64×64 image until finer levels arrive.
The resident request asks for all levels up front, about 5.33 MiB of
BC3 data for the shared 2048×2048 atlas at full quality. Normal filtering
and the renderer's quality settings still apply.

`tools/check forward-effects` checks both texture requests and runs
the DDS mip range calculation at 0x3E17D0 on a matching header. It
does not simulate asynchronous loads or GPU sampling.

**Brightness** uses a quarter stop per step on the reticle material. The multiplier is
`2.5 × 2^((level − 6) / 4)`. Level 6 matches the old minimum of 2.5. Levels 0 and
10 give about 0.884 and 5. The earlier range of 2.5 to 80 produced a strong halo.
The [foreground pass](renderer-026g.md#92-other-passes-one-line-each) draws both selectable and stock
marks on the scene after bloom has sampled it. Only the mark draw drops the
projection jitter. Tone mapping still applies. `temporal-aa@19` reads up to
two projected marks from the same frame and skips history for bright samples
inside them. The plain renderer draws just before its screen copy.

**The frame**: the module's `aim` locator of the modules table (the attach's eye; the porter
refuses a collimator whose slots give two) at its origin, in the eye's axes (a locator's frame
on its slot is the locator after a half turn about y, `Placement::child`, which the camera
takes), scaled by the size about that origin, times the visible model's frame (+660h, or the second
sight's part's frame as patch 161's draw put it). The origin is where the players' dot was baked
(pack version 8), centred within 0.5 px on every gun then.

**Lifecycle.** At `attachments.draw` (0x245017, after patch 161) the two
first-person slots follow their respective models. Raising and lowering the
view can change the visible model without reloading the mark. Hiding a sight
retires its submitted instance. Both leave at `attachments.hidden`, `.culled`,
`.release` or when Artefact carry hides the weapon. Each bank requests its
patterns on demand on the game thread (`game.tick`) and keeps them for the
process. Each material is appended once and updated only when its emission changes.

The warmup orbit camera shows the local player's ordinary mounted models
in the world pass. It resolves both designs from the same fitted copies as
first person, even before any live design updates. The draw follows the
visible model's projection throughout the match. On a camera change it
retires the previous projection's marks before showing their replacements,
including when the new models are still loading.

**Colour during a draw.** The pixel shader skips assigning constants if
the next surface uses the same table (0x3DAFB5). The original appended pass
leaves its override in the shared buffer. At `forward.appended` (0x1AB534)
the custom pattern now applies its effect, saves the bound float4, applies
the override and draws once. It restores those 16 bytes with the engine's
`set_memory` so patch 134 schedules the next upload. The saved value lives
only on the render thread's stack. This covers the character, workbench
and first-person views. Other materials follow the original loop.

### Sharing a mark during a match

A weapon-specific paint can supply its own `srp_gun` for the displayed
body. That key selects the attachment transform. To find the fitted scope
on a spawned weapon, match the slot's inventory entry against the active
kit's profile record. First-person drawing also checks that the slot holds
the drawn item. Publishing uses the same profile check. The lobby character
checks the inventory entry when present and falls back to the model key
for previews without one. A shared scope item keeps one choice across
slots and kits. A mismatched profile record gives no edit target.

The lobby connection carries the change in order with the player's other messages.
`46 0E` carries a little-endian u32 static match ID, then a 12-byte mark.
`A9 FF` carries the same ID, the u8 roster place assigned by the lobby and that mark.
FF cannot be a list count. This message never replaces the inventory or acknowledges an edit.
The mark consists of a slot (7 or 10), a flags byte, the u32 acquisition time in
simulation milliseconds, the u16 model dictionary ID and four bytes for pattern,
size, colour and brightness. Bits 0, 1 and 2 mean second sight, pickup time
(instead of spawn time) and dropped copy. Other bits are invalid.

The lobby checks the sender's live match and seat, then checks the design against
the game data. Each match keeps the last marks of each slot and the most recent
drop per place for late joins. Either team can pick up a drop. Only the local
player and teammates have their held models matched for drawing. Teammates use
the world pass, at the mounted models' depth. Each sight on each player has its
own transform and emission. Patterns load on demand.

The client's death hook remembers the current acquisition. Only a successful
pickup switch links the new acquisition to that source. This link lets a mark
arriving after the pickup reach the new holder until they make their own edit.
A borrowed copy never resolves through the picker's profile. The lobby table
still owns edits on personal items. All live state clears on match exit.
No world fields or input bits are added. Replay files do not record the relay.

### In-match changes and checks

The keyboard handler at `hold_keys.key` (0x23FE37, order 1) takes presses of the six
bound actions (5Ch through 61h). They use the game's controls and binding tables
and have no simulation bits. Patch 212 expands the action placeholders in the editor
and refreshes them on a binding change. Holds, releases and unrelated keys do nothing.
It requires a live match and an alive, inserted local player. Only the
selected sight on the held weapon has an edit target. Patch 161 displays
the second sight's aimed model when that sight is selected, including at the hip.
The input target follows that selection through a model query and clears on
hide, release or leaving first person. Each owned item holds its saved choice and an optional
match override. An inventory refresh keeps valid overrides for the same item and type.
Both `match_recovery.close` and `lobby_menu.activated` clear all overrides. The lobby
always reads the saved choice. Only a lobby edit sends `46 05`.

- `tools/check reticle` drives the patched executable in Unicorn with a main and a second sight.
  A shared pixel table reproduces colour carryover on the original path.
  The patched draw keeps red and green on the pattern, restores the
  previous surface value and flags it for upload. The test stubs the
  draw itself and exercises the game's table binding and parameter writes.
  It checks the held model, material, frame, removal, editing at the hip,
  the transition to the raised view, key presses during loading,
  no persistent save on a match key, an inventory refresh and both ways to clear the edits.
  Two copies with different choices exercise the newer copy in each weapon slot.
  The orbit test checks the main mark's colour, size and placement across
  two transforms, the transition to first person, a late second-sight
  callback, hiding the weapon and isolation from the lobby.
- `tools/check weapon-table` checks the native camera on both subjects, including
  the standalone item's pivot through both limits of wheel movement.
- `tools/check reticle-table` covers the dispatcher, inventory member and lobby call.
  `tools/check reticle-steppers` checks tile reuse, the second of two copies, Buy for all
  module kinds, both fitted slots, the floating card, direct switching, slider endpoints,
  closing the editor and text fit in 12 languages in Ruffle.
- The lobby test `reticles_in_the_built_game_data_keep_the_lobby_choice_after_a_match` runs alone
  with `SRP_GAME_DATA` set to the built archive. Use the lobby-server library tests with that
  filter and `-- --ignored`. It enters and ends a simulated match and checks the resulting
  inventory for all ten scopes. It checks a peer's relayed mark and refuses a
  wrong match or unsupported brightness. The stock test archive has no selectable scopes.

### Earlier local play on 2026-12-15 and 2026-12-16

These trials preceded the change to temporary match edits and the softer brightness curve.

The integrated client used the server's real table. The first run exposed incompatible
model settings on the NcSTAR. Keeping the original surface list in @53 restored the body
textures. In a local Player vs Bots match, the NcSTAR and DeltaPoint switched with Y.
After editing both during play, the window showed a green bullseye at 8 and a green dot
at 10. The same NcSTAR on the AK-74M showed the same values. Another run checked the
EOTech 552 ring, XR308 and dot and the repurchased DeltaPoint's default red dot.

The 3D workbench showed two different NcSTARs, the EOTech 552 and the DeltaPoint.
After returning from the editor, the match showed the newer NcSTAR's green cross.
A brightness change made in play appeared on that item in the lobby. The first copy
kept its blue bullseye.

On the revised Modification page I switched between the owned copies in the grid
and between the two fitted items using their shortcuts. Changing the DeltaPoint
triangle to a dot updated the model, shortcut and tile. After switching back to
the triangle and closing the editor, both marks were visible together on the
weapon in Attachments and Appearance. The weapon kept its angle and zoom. See
[the work log](../RUST-CLIENT-WORK.md) for the match IDs and limits of the checks.

## More optics and patterns later

Each of these is a content change once the first build is in place. Rough sizes:

- **The magnified scopes' own reticles in other colours** (PSO-1 old and new, ACOG TA31 and TA01,
  Elcan, aperture, Leupold 3-7 and Mk4, 1P69). Their grid is a surface of their aimed model
  (`scope_aimgrid_s`, `scope_reddot_s`). Each scope would need:
  - its grid taken out into a reticle model, ported per scope;
  - a list in its config;
  - a check that the grid's centre and scale stay as they are.

  Size: M a scope, about half a day each.
- **The guns' own default optics** (the HK416's and MSBS's EOTech, the Kriss's and P90's Walther,
  and the other patch-19-era aimed models with a baked dot). Each needs the dot taken out of its
  aimed model and a reticle place. Size: M each.
