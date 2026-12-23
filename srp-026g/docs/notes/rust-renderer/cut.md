# Where the new renderer takes over

The cut between the running game and its renderer: what crosses it today, and what the Rust renderer has to take, answer and provide.

State: reading and design, 2026-12-23. Nothing is built. All addresses are of the stock 0.26g executable (base 0x10000).
How the old renderer draws: [renderer-026g.md](../renderer-026g.md). Names come from `tools/re-kit/v026g`. "v0.100b" is the public source, used for names and
structure only. What is not settled is in section 9 and nowhere else.

## 0. The result

- The command stream of the plan is real: one queue, one sender function, 57 entry points. Each command ends in one function of the
  renderer that no other code of the game calls. This is a clean place to cut.
- **It is not the whole boundary.** A command's arguments are handles to objects that the renderer's own resource classes made: scenes, models,
  materials, grass. A cut at the commands alone would leave the old renderer loading everything, with all its memory and Direct3D objects.
- **Proposal: cut at the renderer's outer edge.** The Rust side takes the commands, the 31 resource classes, the few direct calls and the few
  shared values. The constructor of the old renderer (0x117820) never runs. Then there is no Direct3D device, no geometry pool and no 320 MiB
  render arena, and no code of the old renderer runs.
- All 250 Direct3D calls that go through the engine's device object lie inside the renderer. Only Scaleform draws beside it, with pointers that
  the renderer hands it. So the native interface has to be complete before the new renderer can be the one players get.

## 1. What crosses from the engine to the renderer

### 1.1 The queue

| Fact | Proof |
|---|---|
| One queue in use: `render::world`+0, 0xB0 bytes. A second at +0xB0 is the editor's | ctor 0x1EF90 builds two `one_way_render_channel` (0x1EF10); the editor's renderer +16Ch is set to 0 at 0x1F07C |
| Every command is queued by `owner_push_back` 0x1F2C0 | its callers are the whole list below |
| Sender: the logic thread, the queue's owner. `owner_push_back` itself does not check the thread | `owner_initialize` 0x14650 stores the owner's thread at +84h; the senders below are in `game::tick`'s tree |
| Receiver: the render thread. It is the main thread and also owns the window | `engine_world::tick` 0x13CA0 calls `render_process_commands` 0x21340 at 0x13D78; `run` 0x18B30 calls `process_messages` 0x18AC0 before |
| Commands run in the order they were queued | 0x21340 walks one linked list (next at +8) |
| Some are kept and run inside the draw: lines and text of the console and the debug windows | `is_deferred_command`; run by `render_on_draw_scene` 0x21460, once with depth and once without |
| Kept commands hang on their scene or view: first at +108h, last at +10Ch. The queue also links the scenes and views of a frame, by their +110h | 0x21471, 0x214A3, 0x214F5; let go in `render_on_end_frame` 0x21700 → 0x21890 when their frame number (+54h) is over |
| The logic is at most one frame ahead | it waits while its frame number is above the renderer's count + 1 (0x1A404, 0x1A593). The count is `engine::world`+28h, raised at 0x1F1B3 by the last command of a frame, after Present |

Patch 349 makes the lead zero and signals an event where the count goes up (0x1F1B6). See [low-latency.md](../low-latency.md).

A command is a stored call: a pointer to a member function of `render::engine::world` and a copy of its arguments. Each of these functions has
exactly one reference in the executable, the command that carries it (0x118000 is also used once by the renderer itself). Exceptions: `update_skeleton`, `draw_vertices` and `draw_text` have
command classes of their own, and `draw_scene` is called directly by its command. **So the receiving side is a closed list of entry
points, all called on one thread, in order.** The queue and its sending side can stay as they are.

### 1.2 The commands

"Payload" is what is copied beside the handles: allocation size less the 0x98 bytes of a plain command. A handle is a counted pointer to an
object made by the renderer (section 5). Matrices are 4x4 floats, row vectors (`v * M`), metres.

**The world, at loading and on a change**

| Command | Sender's function | Renderer's function | Arguments | Payload | Who |
|---|---|---|---|---:|---|
| `add_model` | 0x21CD0 | 0x118430 | scene, model, matrix, shadow matrix, use the matrices | 128 | map visuals, players, weapons, scopes, grenades, traps, artefacts, wires, victory item |
| `remove_model` | 0x21F40 | 0x118540 | scene, model | – | the same |
| `clear_streaming` | 0x22140 | 0x117E70 | scene | – | `game_world::unload` 0x1F8C8E |
| `update_decal` | 0x22C80 | 0x118AF0, 0x118B20, 0x118AC0 | scene, id, decal properties | 112 | map decals 0x28EF30, hits 0x25C269 |
| `update_skeleton_decal` | 0x23010 | 0x118AE0 | scene, id, properties, skeleton model, bone | 112 | hits on bodies 0x25CA95 |
| `remove_decal` | 0x231B0 | 0x118B50 | scene, id | – | the same, and the lobby's decal editor |
| `update_environment_probe`, `remove_` | 0x23300, 0x23430 | 0x118B70, 0x118B90 | scene, id, properties | 832 | map objects |
| `update_sky_ambient_occlusion`, `remove_` | 0x23580, 0x236B0 | 0x118BB0, 0x118BD0 | scene, id, properties | 304 | map objects |
| `update_ambient_volume`, `remove_` | 0x23800, 0x23920 | 0x118BF0, 0x118C10 | scene, id, properties | 72 | map objects |
| `update_ambient_light`, `remove_` | 0x23A70, 0x23B90 | 0x118C30, 0x118C50 | scene, id, properties | 112 | map objects |
| `update_lpv_occluder`, `remove_` | 0x23CE0, 0x23E10 | 0x118C70, 0x118C90 | scene, id, matrix | 64 | map objects |
| `update_volume_fog`, `remove_` | 0x23F60, 0x24080 | 0x118CB0, 0x118CD0 | scene, id, parameters | 120 | map objects |
| `add_light`, `remove_light` | 0x24750, 0x24890 | 0x1189C0, 0x1189E0 | scene, id, **pointer** to the light's properties | – | `object_light::insert` 0x291790, `remove` 0x2917D0 |
| `set_grass`, `reset_grass` | 0x25660, 0x257D0 | 0x1190B0, 0x119110 | grass, scene | – | `object_vegetation` 0x294F26, 0x294F76 |
| `set_portal_system` | 0x245E0 | 0x119060 | scene, resource | – | `on_portal_system_loaded` |
| `register_material_parameter` | 0x24D30 | 0x1185B0 | **pointer** to {handle, name}; the renderer writes the handle back | – | `player::add_models_to_scene`, five names |
| `append_model_material`, `remove_` | 0x24FE0, 0x25140 | 0x1186B0, 0x118740 | model, material, index | – | players |
| `set_model_foreground` | 0x252A0 | 0x1187D0 | model, surface id, yes or no | – | the first person, around `set_head_visibility` |
| `set_model_visible` | 0x253E0 | 0x118890 | model, surface id, views (2 = all but the main view, 3 = all) | – | the same, weapons, scopes |

**Each frame, or while something moves**

| Command | Sender's function | Renderer's function | Arguments | Payload | Who |
|---|---|---|---|---:|---|
| `set_view_matrix`, `set_projection_matrix` | 0x219D0, 0x21B50 | 0x1182E0, 0x118300 | view, matrix | 64 | `apply_camera` 0x23DE89, 0x23DEA3 |
| `update_model` | 0x22280 | 0x1184C0 | scene, model, matrix, shadow matrix | 128 | each moving model |
| `update_skeleton` | 0x22490 | 0x15A590 | model, two sets of at most 80 matrices (this frame and the one before), count | 10,240 | each drawn player 0x24780A, weapon, moving map objects |
| `set_model_material_parameter` | 0x24E60 | 0x118610 | model, material, index, handle, up to 64 bytes | 72 | `player::render_model`, ten times a player |
| `set_environment_properties` | 0x249E0 | 0x118F30 | view, all of sun, sky, fog, exposure, grading | 624 | `blend_environment` 0x2A83FF |
| `play_particle_system`, `stop_`, `remove_`, `update_` | 0x22660, 0x22860, 0x229D0, 0x22B30 | 0x118CF0, 0x118D60, 0x118DC0, 0x118E10 | scene, instance; play and update: two matrices; play: the skeleton it hangs on; stop: seconds | 128 | weapons, grenades, traps, artefacts, damage zones, map objects |
| `add_tracer`, `update_`, `remove_` | 0x241D0, 0x24320, 0x24470 | 0x118A00, 0x118A30, 0x118A70 | scene, tracer, matrix | 64 | `game_world` 0x25B758..0x25B92C |
| `draw_scene` | 0x1F7F0 | 0x118320 | scene, view, window, rectangle, font. The scene may be null: then only lines, text and movies are drawn | 32 | `game::tick` 0x1ECD57 |
| `end_frame` | 0x1F5F0 | – (raises the frame count 0x1F190) | – | – | 0x1ECABC, 0x1ECD63, 0x1408E |
| `draw_vertices`, `draw_text` | 0x33460, 0x334E0 | 0x11E510, 0x15B130 | 28 bytes a vertex: place (4 floats), colour, texture place; or text and font | varies | the console, debug windows, `stats_graph` |
| `draw_render_statistics` | 0x25C50 | 0x118F00 | debug window, view | – | `game::tick` 0x1ECD14, when its console variable is on |
| `execute_scaleform_command` | 0x1FD50 | 0x119050 | Scaleform's own render command | – | 0x1E9BCC |

**Seldom**

| Command | Sender's function | Renderer's function | Who |
|---|---|---|---|
| `show_movie`, `hide_movie` (view, movie) | 0x1F9F0, 0x1FBB0 | 0x118F80, 0x118FE0 | login, lobby, match |
| `begin_render_options_changing` | 0x25940 | 0x117E90 | the settings' graphics tab opens, 0x1FF969 |
| `end_render_options_changing` (scene, window, two flags, a "waiting" word) | 0x25A70 | 0x118000 | Apply, 0x263063 |
| `set_gamma_correction_factor` | 0x22520 | 0x119170 | the gamma slider |
| `set_render_output_window_title` | 0x1F490 | 0x118EE0 | once, 0x1EA6EC |
| `build_lpv_geometry`, `reload_shaders`, `reload_modified_textures` | 0x25520, 0x24B10, 0x24C20 | –, 0x117E50, 0x117E60 | console commands made in `game::game` (0x1E9478, 0x1E951A, 0x1E9604) |

Commands of v0.100b that 0.26g does not have: speed tree, clouds, trampled grass, view modes, stage switches, slow motion.

### 1.3 How much on real maps

Counted in the maps' `client_project` files, day, team deathmatch. Each visual is one `add_model`, each other row one command at loading.

| | Vector `level_07` | London 0.32 `v032a_level_09` | Radar Station `level_03` | Vostok Radar Station `v011e_level_03` | Rudnya 0.69 `v069d_level_01` |
|---|---:|---:|---:|---:|---:|
| Render visuals | 2,206 | 2,104 | 870 | 1,290 | 740 |
| Different models among them | 325 | 472 | 198 | 259 | 296 |
| Lights | 16 | 38 | 16 | 19 | 0 |
| Ambient lights | 64 | 221 | 122 | 0 | 288 |
| Environment probes | 73 | 166 | 36 | 37 | 70 |
| Decals | 2 | 270 | 86 | 112 | 14 |
| Particle effects | 11 | 183 | 31 | 31 | 3 |
| Moving visuals, wire sets | 0, 0 | 23, 16 | 0, 0 | 0, 16 | 0, 5 |
| Volume fogs | 0 | 0 | 0 | 2 | 1 |

The Radar Station of [scene.md](scene.md) and [frame.md](frame.md) is `level_03`. The one from the old build is a map of its own.

Each map has one grass object and one environment. Rudnya is read from `resources.db.patch_79`; the test build used for the others does not
carry it. So a map is about 1,100 to 3,000 commands once. What a frame sends was not counted; from the
senders, a drawn player is at least 12 commands (one matrix, ten parameters, one skeleton), of which the skeleton's 10 KiB are nearly all.

### 1.4 What does not go through the queue

**Direct calls**

| Call | From | What for |
|---|---|---|
| `engine::world` constructor 0x117820, `initialize` 0x117960, destructor 0x117CE0 | 0x1EFF4, 0x15B8C, 0x1F162 | the renderer's life |
| 0x14AD30 | 0x16589 | lets go of resources at the end |
| `goto_fullscreen` 0x3CFE20 | `game::on_fullscreen_alttab` 0x1ED43D, every frame | back from alt-tab |
| `minimize` 0x3CFE80 | `game::on_alttab` 0x1ED45D, when the window loses focus | |
| camouflage and decal request types 0x119760, 0x119590, 0x14D080 | the lobby's decal editor, `bake_decals` 0x26488B | fills the request of a bake |
| 0x127C30 | `profile_skin_visual_cook` 0x20579F | fills the request of a combined character |
| 0x15E470 | the environment presenter | copies the 624 bytes |

**Calls on the renderer's objects.** The game holds model handles and calls their virtual functions on the logic thread, while the renderer
draws them. Tables: static 0x9F2B24, skeleton 0x9F0F24. What each caller does with the answer: section 2b.

| Slot | Function | Proven callers |
|---|---|---|
| +24h | locator by name: name[32], matrix, bone (0x64 bytes) | `load_weapon` 0x243AD7, 0x243AF6, 0x243B22; the hands' solver 0x392AE0, sixteen records; the fingers 0x3905C0, 0x3905FE, 0x390744 |
| +38h | bind pose: matrices, count | `player::mt_draw` 0x247714 (only the lobby's decal pose), the victory item 0x2465E7, `object_skeleton_visual` 0x29256C |
| +5Ch, +60h | set matrix, set shadow matrix | the renderer itself, in `add_model` 0x118468, 0x118475 |
| +20h, +28h, +2Ch..+34h, +3Ch, +4Ch, +50h, +54h, +58h, +64h | counts, surfaces, bounds, detail settings, constants, screen size | no caller in the game was found |

**Shared memory.** Found exactly, by the 206,518 relocations of the executable, not by a search for numbers.

| Address | Written by | Read by | What |
|---|---|---|---|
| model +10Dh | renderer | game 0x247569 | is in a scene |
| model +110h | renderer 0x1B6ABB | game 0x247513 | **the last frame it was seen** (section 2) |
| model +114h, +115h | both; game at 0x243CE4, 0x1F394C, 0x246B6F | renderer | first person; may move |
| the light's properties, `object_light`+158h | game, at loading | renderer | `add_light` stores the pointer, not a copy (`lights_db::add_light` 0x1BDE20) |
| 0x1F1DA3C | `game::pause`, `resume` | renderer, particles | pause |
| 0xA70298 | `game::tick` | renderer 0x13D018, particles | the time's speed |
| 0x1F1DA26, 0x1F1DA27, 0x1F1DA40, 0xA7029C..0xA702AC | `lobby_character` | `stage_postprocess::execute` | the picture effect when an item is upgraded in the lobby |
| 0x1F1DA2C, 0x2259228 | renderer, `find_outputs` 0x3BA3E0 | the settings' monitor and resolution lists | monitors, resolutions |
| 0x1F1D960 | start | renderer | its allocator (610 references) |

**Console variables.** 56 with storage in the executable are read by the renderer, and none of them by other code. 54 more are the renderer's
options (`r_texture_quality`, `r_shadow_quality`, `r_vsync`, `r_fullscreen`, `r_resolution`...). They are registered by the renderer
(0x3CD870) in its own memory (0x2260498). The settings menu reaches them only by name, through the console. So the new renderer registers the
same 54 names, and the menu does not change.

**Resource classes.** Section 5.

## 2. What comes back

| Answer | Who needs it | How it comes today | In the new cut |
|---|---|---|---|
| Frame finished (count) | the logic thread's wait; patch 349 | `engine::world`+28h | the same: the command `end_frame` is not touched, only the word lives in our object |
| The model was seen | `player::mt_draw`: an unseen player gets no pose, and their weapon is not drawn | +110h = frame + 1, from the visibility stage, one frame late | every person counts as seen in every frame: one value, written when the handle is made (section 2b) |
| Resource ready, or failed | every asker | the resource system's callback, on the asker's thread | the same: our cooks finish the same queries |
| Locators, bind pose, bounds, number of surfaces | weapons, hands, players | virtual calls | plain columns written at loading; the native object answers from them |
| A material parameter's handle | `player` | written into the caller's struct by the command | the same |
| "Settings are applied" | the settings tab | the word at +1Ch is exchanged with 0 | the same |
| Window made | `on_render_output_window_created` 0x1EA5E0 | the query's callback | the same |
| Monitors and resolutions | settings | two global lists | filled by the adapter from the window system |
| Bake finished (camouflage, decals) | the lobby | the query's callback, and a DDS in `user_data/streamed_textures` | the same query |
| Device lost | nobody | the game ends: `on_device_removed` 0x3B9FE0 stops with a message | section 4 |
| Statistics | a debug window | drawn by the renderer itself | the new renderer's own |

**Picking does not exist.** No function answers "what is under the cursor" or "what does this ray hit": the scan of all direct calls into the
renderer found none. Aiming and using go through the collision world. Depth and occlusion answers never leave the renderer, except the one frame number above.

## 2b. Nothing of it feeds the match

Every machine computes the whole match and has to get the same bits. So each answer of section 2 was followed to its end. **None of them reaches
the world, a hit or a position that another player sees.** All of them end in the picture or in a sound. The match reads neither "last seen" nor the
frame count.

### Who asks a model, and what for

"Picture only" means: the value ends in a render command, a sound's place, or an array on the drawing function's stack.

| Caller | Slot | What for | Where it ends | |
|---|---|---|---|---|
| `load_weapon` 0x243AD7, `barrel_point` → weapon+6E0h | +24h | the muzzle | `weapon::draw` 0x244E56 → `calculate_locator` 0x243BC0 → +620h → muzzle flash 0x24413E, 0x2445BA, the shot's sound 0x2980C5 | picture only |
| `load_weapon` 0x243AF6, `scope_point` → +744h | +24h | the scope's place | `weapon::draw` 0x244E87 → +660h → scope model 0x244FEF, 0x244BA9 | picture only |
| `load_weapon` 0x243B22, the aim locator → +7A8h | +24h | brings the sights to the eye | `calculate_aim_alignment` 0x244D40, called only at 0x295AAD in `process_hands_ik` → the first person's weapon bone in `mt_draw`'s array | picture only |
| the hands: `set_weapon_locators` 0x392B6E, 0x392BF3, 0x392C87 | +24h | hands on the gun | `solve` 0x3930B0 writes only the bone array it is given | picture only |
| the fingers: `select_locator_format` 0x3905C0, 0x3905FE, `set_weapon_model` 0x390744 | +24h | fingers on the gun | `tick` 0x390900, the same | picture only |
| `player::mt_draw` 0x247714 | +38h | the pose for the lobby's decal editor. Runs only with player+F49Ch set, which only `lobby_character::update` does (0x284A33) | its stack → `update_skeleton` | picture only |
| the victory item 0x2465E7 (0x2464F0, from its `drop` 0x246641) | +38h | its model at rest | its stack → `update_skeleton` 0x246601 | picture only |
| `object_skeleton_visual` 0x29256C | +38h | a moving map object at rest | +11968h, read only by its own 0x292620 and 0x2929D0 → `update_model` 0x292A35, `update_skeleton` 0x292A7F | picture only |
| 27 places that read "is in a scene" (+10Dh), for example 0x1F30D5, 0x247569, 0x25EEC2 | field | whether to add, move, draw or remove a model | render commands | picture only |
| all other slots | | no caller in the game was found | – | – |

**Why the hands do not reach a hit.** Bones are computed twice, by one function (`update_bones_matrices` 0x2FF600). Bit 0 of its last argument switches
the hands and the fingers on (0x2FF742, 0x2FF8A5). `mt_draw` passes 1 (0x247667, call 0x2476AB). The hit pass 0x2DA5B0 passes 2 (0x2DA6FA, call
0x2DA71C) and gives its bones to the hit shapes at 0x2DA771. So a hit shape never contains a locator.

**What the world stores of the hands** (0x393AF0, 0x390C30) is the time and the id of the wanted locator, set by animation events (0x392D90). No matrix
of a model is in it, and an answer does not change it.

**The gun's own matrix** (weapon+398h) is written in both passes (0x2E3092), so after drawing it depends on locators. Its one reader is `get_transform`
0x2435B0, and no call of it through a held item was found. `usable_object::get_transform` 0x2F8440 looks alike, but asks the map object's first collision
shape (+38h is the array of `collision_geometries`, 0x2F81F0). Shots start at the eye, from `computed_head_transform` 0x2DA4B0, not at the muzzle.

**Not model calls**, though they look alike: 0x2EA7A4, 0x2EA996, 0x2EA9C8, 0x2EAC05, 0x2DDF90, 0x32906E, 0x32909E, 0x32A327, 0x32A35B. The object there
is a game effect, and the call starts it.

### "Last seen" and the frame count

| Answer | Read by | Effect |
|---|---|---|
| "Last seen" (+110h) | one place: `mt_draw` 0x247513 | see below; picture only |
| Finished frames (`engine::world`+28h) | the logic loops 0x1A401, 0x1A590, 0x1A28F, 0x1A2BE; the editor 0x1B25D, 0x1B2B0; `mt_draw` 0x24750A | the loops wait with it. It sets the pace and is not put into the world |

`mt_draw` compares, without sign: +110h below the frame count means "not seen" (0x247519). The world's own player is always drawn (0x247576). Another
player who holds something and was not seen gets no bones and no draw (0x24757C..0x24758C). Instead `on_culled_player_draw` 0x245250 puts the weapon, its muzzle
and its scope at the player's root. So today a player who comes into view is shown for one frame with the old pose, and the weapon at the feet.

**The new renderer marks every person in every frame** ([frame.md](frame.md) says why it wants that too; patch 446 does it already). The handle gets
FFFFFFFFh in +110h when it is made. The comparison then always says "seen", and the renderer never has to write the word again. The cost is at most what the
game pays today when everybody is in view.

### The arithmetic, to give the same numbers

No row above needs the same bits. We give them all the same, so that a later use in the match cannot go wrong on this.

| Answer | From the model's file | Computed | Asked |
|---|---|---|---|
| Locator | `locators`: `name` (cut to 31 characters), `bone_idx` (u16), `position`, `rotation` (radians) | once, at loading (0x1582C0): rotation × translation. Rotation 0x725E0: x87 `fsin` and `fcos` of each angle, stored as f32; the products of two cosines and sines partly x87 at 24 bits, the rest SSE. Product 0xEE700: SSE, sums from left to right | a copy of 0x64 bytes |
| Bind pose | per bone: name, position, rotation, scale (**not used**) | at loading (0x15A000): rotation × translation, then **inverted** (0xEE040, SSE) and kept at model+140h | 0x159FB0 inverts it again, bone by bone. The answer is the inverse of the inverse, not the file's numbers |
| Muzzle, scope and aim in the world | the locator | `calculate_locator` 0x243BC0: half a turn about y × locator × bone (unless FFFFh) × world | the game's code, stays |

We compute both once, at loading. `vostok/trig.rs` (patch 136) already gives the floats of `fsin` and `fcos` without the x87.

### Late, missing, or no such locator

| Case | Today | New |
|---|---|---|
| Model late | cannot be asked: `load_weapon` runs when the weapon's queries are answered (0x24B0DC) | the same |
| Model's file missing | the cook ends the query with an error (0x124575, 0x12509E). The weapon's callback (0x24ACF0) does not test it, and `load_weapon` reads address 108h at 0x243AC0: **a crash** | the cook stops the game with the model's name |
| No `scope_point` | a copy of the barrel's record (0x243AFA) | the same: "no" is an allowed answer, nothing is written |
| No aim locator | a copy of the scope's record (0x243B26) | the same |
| No `barrel_point` | the answer is not tested (0x243AD9). The constructor has set only the bone, "none" (0x24366A), and not the matrix | an error at loading, with the weapon's name |
| No hand locator | each hand has two sets of four. Without `<hand>_idle` all eight stay as constructed (0x392B72). Another one of the first set falls back to idle (0x392BF9), one of the second set to its fellow in the first (0x392C8D) | the same |
| No finger locator | two name formats are tried. If neither is there, the first is taken (0x390610). The answer for a single finger is not tested (0x390744): the record found before it is used again | the same |
| Locator by number | no bounds check (0x158580) | not called; stops with the slot's number |
| Bind pose of a still model | writes nothing (0x15A4B0) | not called; the same stop |

### Which thread runs what

wgpu or a driver may change the x87 and SSE modes of the thread that calls it. The engine's threads run at 0x007F and 0x9FC0
([collision_world.md](../collision_world.md) section 6), and the match relies on it. **So the rule: on the logic thread the adapter calls neither wgpu
nor a driver, and does no arithmetic.**

| Thread | What of ours runs there | What it may do |
|---|---|---|
| Logic, and the task threads when `mt_player_draw` is on (0x1F7D0B) | the slots +24h and +38h; the last release of a handle; filling a request (0x119760, 0x119590, 0x14D080, 0x127C30, 0x15E470) | copy from the columns; put the id on the list of freed handles; copy the request |
| the same | sending a command: `scene_renderer` and the queue's push 0x1F2C0 | nothing of ours: native, not touched, **the only way to the renderer** |
| Resource threads | cooks of the classes 0x05, 0x06, 0x68, 0x34, 0x60, 0x6A | parse bytes; no wgpu |
| Render thread (also the window's) | all 57 entry points, the constructor, all other cooks, `goto_fullscreen`, `minimize`, the end | everything: wgpu is called here only |

- wgpu may start threads of its own. They run none of the game's code.
- On the render thread one guard at the DLL's entry keeps both control words and puts them back at the exit.
- **A missing or wrong DLL stops the game with a message.** The host loads it on the render thread, before the constructor's place 0x1EFF4. It checks that the
  file is there and that its version is the one this executable was built with. There is no way on without it, as there is none today without
  DirectX 11 (0x116F90, 0x11784C).

### The sun does not move during a match

[frame.md](frame.md) asks whether the sun's direction, the sky's shadows or the fog change. **They do not**, by code and data:

- `set_environment_properties` has one sender, 0x2A83FF, each frame. It sends the sum over the effects that play: 0x2A8480 adds the values of each one's key frame. The
  sun's `sun_position_azimut` (+40h) and `sun_angle` (+44h) are plain sums, and 0x34E020 makes the direction of them.
- Each of the 292 map projects has exactly one environment, with one set of values and no key frames.
- Of 4,678 files in `gameplay/`, four hold such effects (gherkin radiation, intoxication, storm, zone radiation). They use key frames, and none names a sun, sky
  shadow or fog value. In a key frame, what is not named is 0 (0x2597E0, 0x34DFBA). Adding 0 changes no bit.

So the shadow of still things can be drawn once for a map. The parse in the adapter compares the direction with the last one: if new content ever moves
the sun, the tiles are drawn again. Nobody has to remember it.

## 3. Who else draws, or uses the device

The device is one object (0x1E1B7F8). 59 calls on `ID3D11Device` and 191 on its context go through it, all between 0x117EC2 and 0x3DE07F, in
the renderer. The pointer to it (0x2260478) has 299 references, none outside.

| Who | Draws with | Into | With wgpu |
|---|---|---|---|
| **Scaleform** | its own Direct3D code (0x2AFE30..0x2BE600). Gets device and context at 0x119A06 | the back buffer, after the scene (`render_flash_ui` 0x13CED0) | cannot stay as it is: wgpu 27 has Direct3D 12, Vulkan, Metal and GL, no Direct3D 11. See below |
| The native interface (`feat/rust-ui`, `feat/native-ui-kit`) | CPU pictures with changed tiles, then a small Direct3D 11 compositor | the same place | the CPU part stays. Its compositor becomes a pass: draw premultiplied pictures, and the HUD's multiply and add layers over the scene |
| Video | – | – | none in the game: no media library is imported, and Scaleform has none linked |
| Fonts | Scaleform draws its own (GDI outlines, 0x55D9C6). The console's text goes through `draw_text` | – | console: one pass for coloured, textured triangles |
| Loading screen | a Flash movie (`show_loading_screen` 0x2203A0) | as Scaleform | comes with the native interface |
| Splash picture | a Windows dialog with a bitmap, on its own thread (0x1246F, 0x11F7A) | its own window | nothing |
| Console, debug windows | `draw_vertices`, `draw_text` | back buffer | the same pass |
| Debug lines | `system_renderer` 0x11CD10, 0x11E370; our collision view | the scene, with depth | a pass for lines |
| Our screenshot and capture (152, 176) | copy the back buffer, before the interface (0x13CED0) or at Present (0x3CF8FF) | – | a function of the renderer: this frame, with or without the interface |
| Performance readout (285), frame limit (255), HDR (428), borderless (275), DXVK (83) | hooks at Present and at the swap chain | – | section 6 |

**Scaleform needs an answer first.** Three ways:

| Way | Work | Verdict |
|---|---|---|
| The native interface is finished before the new renderer is offered | its compositor only. The `exclusive` mode already starts the game with no Scaleform system and no Direct3D part of it (`docs/notes/rust-ui.md` on `feat/rust-ui`, "Startup without Scaleform") | **proposed** |
| Scaleform keeps a Direct3D 11 device of its own and draws into a shared texture | a second device beside wgpu's in a 32-bit process, one importer for each backend (`create_texture_from_hal`, unsafe), a copy and a wait each frame | thrown away later; no |
| A Scaleform drawing layer on wgpu | 58 KB of native code replaced, for a library that goes | no |

The new renderer can be built and tested before that: the bridge plays every movie without Scaleform today. Only the release waits.

## 4. The device and the window

| Moment | Today | Proof | New |
|---|---|---|---|
| Window | made by the engine at the start, 'caption and system menu' | `new_window` 0x184F0, 0x186FF | stays the engine's until stage 7. The renderer gets its handle (wgpu: `SurfaceTargetUnsafe::RawHandle`) |
| Renderer | made right after, on the same thread | 0x188BF → 0x1EF90 → 0x1EFF4 | our constructor at the same place |
| No DirectX 11 | the game stops with a message | 0x116F90, 0x11784C | stops with a message if no adapter meets the limits |
| Device | in the constructor | `create` 0x3BB0F0, `create_d3d` 0x3BA7B0 | instance, adapter, device |
| Swap chain | when the game asks for its window (class 0x66) once settings are loaded | 0x1EA56B → 0x138030 → 0x3CF6C0 | the surface is set up there; size and place of the window are the adapter's |
| First frames | until the shaders are ready nothing is drawn: kept lines are run and dropped | `is_ready_for_render` 0x13C9E0, `is_effects_ready` 0x1393D0 | pipelines are built while loading (rule 19). The first frame drawn is whole |
| Window shown | with the first frame | 0x13DB11 → `show` 0x3CF600 | the same moment |
| Resize | only through Settings. `set_size` 0x3CF980, `resize` 0x3CFB30. The engine does not handle a change of the display | 0x1181CF | new surface size, new targets, between two frames |
| Fullscreen | exclusive: `SetFullscreenState`, at most once a frame | 0x3CFAF0, 0x3CFDB0 | wgpu 27 has no exclusive fullscreen: its Direct3D 12 part makes a flip-model swap chain and never calls `SetFullscreenState` (wgpu-hal 27.0.4, `dx12/mod.rs` 1264..1448). Borderless takes its place |
| Alt-tab | exclusive: minimised, and back by a test each frame | 0x18307 → 0x14020 → 0x1ED450; 0x13D58 → 0x1ED430 | both calls do nothing: a borderless window needs no change |
| Settings | `end_render_options_changing` 0x118000: new samplers, new targets, eleven stages made again, sometimes all shaders | flags of 0x3CF310: 200h and 10h all, 1C00h stages, 20h samplers, 80h size | one typed event `SettingsChanged(old, new)`; from the two the renderer derives what is rebuilt |
| Device lost | the game ends with a message | 0x3B9FE0, 0x13DDC7 | first release: the same, said clearly. Making everything again needs the files' bytes a second time; the design allows it because every GPU object has a file or a rule behind it |
| End | commands are run out, resources let go, then the renderer is destroyed, then the window is hidden | 0x16547, 0x1656C, 0x16589; 0x18967; 0x18989 | the same places |

Everything here is on one thread, the one that also reads the window's messages. wgpu is called from that thread. A frame that waits for the
display inside wgpu therefore also holds the window's messages, as `Present` does today (0x3CF90E).

## 5. From a file to a GPU object

### 5.1 The renderer's resource classes

The engine's resource system finds a "cook" by a class number, gives it the request, and the cook asks for files and answers with an object. The
renderer registers its cooks in its constructor (0x1168D0). **These classes are the second half of the boundary.** Thread "main" is the render thread.

| Class | Object | Thread | Asked by |
|---|---|---|---|
| 0x05, 0x06, 0x68 | texture, texture's file, one mip | resource thread | the renderer |
| 0x08 | texture converter | main | the renderer |
| 0x34 | a texture's options | resource thread | the renderer |
| 0x0A, 0x0B | a shader's bytes, an effect | –, main | the renderer |
| 0x1E, 0x0E | material, a material's effects | main | the renderer, particles, decals 0x28EDB3 |
| 0x12, 0x13, 0x19, 0x18 | model: static, skeleton, grass, made in memory | main | the renderer |
| 0x14, 0x15, 0x16, 0x17 | a model's instance: static, skeleton, combined; the combined model | main | the renderer |
| 0x0F, 0x10, 0x11, 0x60 | what the game holds: static, skeleton, combined, animated | main; 0x60 resource thread | the game: map visuals, 0x25DE23, 0x2586ED, 0x20579F |
| 0x0D | tracer | main | the game |
| 0x64, 0x65, 0x66 | scene, view, window | main | 0x21E5ED, 0x21ED9E, 0x1EA56B |
| 0x67 | render texture | main | the renderer |
| 0x69 | the renderer | main | the renderer |
| 0x6A | grass | resource thread | 0x294E94 |
| 0x6B, 0x6C | camouflage and decal bake | main | the lobby 0x26488B |
| 0x74 | portals | main | 0x1F85E8 |
| 0x39 and three more (0x35CD60, 0x363390) | the particle world and its effects. Not the renderer's own, but registered by it (0x116C0B) | – | the renderer (scene), the game |

### 5.2 Where Direct3D objects are made

| Kind | File | The bytes arrive in | First Direct3D object |
|---|---|---|---|
| Texture | `resources/textures/<name>.dds` (0x3BE2D0) | 0x3DD320, 0x3E2020 | 0x3BD55D, 0x3BD8B6 (2D), 0x3BDB93 (3D), all in 0x3BD120 |
| Mips while playing | the same file | `process_streaming` 0x154020 | the texture pool 0x3D30A0 |
| Model | `resources/models/<name>/render` (0x123220) | 0x123DB0 | `create_buffer` 0x3BF0E0 → 0x3D1513, or the pools (index 20 × 1 MiB, vertex 22 × 4 MiB) |
| Grass | its class | 0x1CDBD1 | the same |
| Shader | compiled DXBC | 0x3DC950 | 0x3DE891, 0x3DF04E, 0x3DF20E, when an effect is built |
| Material | binary config | 0x135440 | none of its own |

**Yes: the bytes can be taken before any Direct3D object exists.** In every row the resource system first delivers the plain file to a function of
the renderer's own cook, and the GPU object is made later by the renderer. With our cooks under the same class numbers, the old functions of
the last column are never reached. No file, path or format changes, and content patches keep working.

One exception by nature: the camouflage bake draws on the GPU, reads back (0x12EF02), compresses (0x11F3F0) and saves a DDS. In the new
renderer it is a pass with a readback. The file stays the same, so what players have baked stays valid.

### 5.3 What the game must be able to hold

The game copies handles, counts them (+D0h, released through 0xE0210), calls the slots of 1.4 and touches four fields. So the adapter makes small
native objects with exactly that and **one typed id** in them. Scenes and views also keep the queue's three words (+108h, +10Ch, +110h). Everything else of the old objects is gone: a scene is 10,188,456 bytes today, a view
122,432, a window 12,472, a shader object about 23,900 (some 1,330 a match, 30 MiB).

### 5.4 Memory

| Today | Size | After the cut |
|---|---:|---|
| Render arena, reserved and committed at the start | 320 MiB (stock 224) | not made |
| Geometry pools in the driver | 108 MiB (132 with our patch) | not made |
| The renderer's static data | 2 to 3 MiB | stays mapped, unused |
| The renderer's code | about 1 MB | stays mapped until stage 7. **It cannot be cut out:** the linker shares small functions, and some that everybody uses lie in the renderer's range (`free_impl` 0x1539D0, 0x14E800, 0x1530C0, 0x3C5510 and about 40 more) |

So the old renderer is not blocked by address ranges but by entry points: its constructor, its cooks and the functions of 1.2.

## 6. Our patches inside the renderer

82 of our 266 patch tables have a site in the renderer, its sending side, the particles or Scaleform; two only by a shared function
(143, 150). Each site gets one word. For a patch that also has sites in the game, the word is for the renderer's part.

| Word | Patches |
|---|---|
| **Code**: becomes ordinary code of the new renderer | 40 (field of view and detail), 44, 70, 83 (render scale, renderer choice), 94, 130, 152, 156, 161, 169, 176, 178, 183, 203, 221, 240, 255, 275, 285, 341, 347, 348, 350, 385, 386, 396, 420, 421, 422, 423, 426, 427, 428, 429, 434, 435, 446, 447, 450, 451; uv scrolling, the 0.21 ambient and particle strength, the distance detail; `ambient.occlusion_applied` and `apply_ssao.*` |
| **Gone**: repairs or speeds up what no longer exists | 121, 124, 134, 137, 164, 174, 182, 190, 213, 222, 223, 224, 230, 233, 234, 237, 277, 307, 326, 327, 343, 356, 357, 360, 392, 399, 410, 419, 424, 431, 436, 495, 497, and the byte changes for removed models, missing bakes, screen size, grass order, depth range, sun mask, moving objects, history format, shadow test |
| **Stays**: sits at the edge, not in the picture | 76 (needs the moment after `update_skeleton`), 125 (needs another place than Present), 300, 349 |
| **Stays while the native particle library does** | 180, 297, 298, 406, 432 |
| **Stays while Scaleform does** | 93, 216, 253, 265, 294, 378 |

For "Code" the patch is the requirement and not the source: what it does for the player has to be there, and each has a row in the picture's
comparison ([proof.md](proof.md)). The looks for ported maps (130, 178, 203, 350) are the largest group: 148 of the sites.

Our own game-side patches send commands too (weapon parts, lobby dress, reticles, sponge, second sight). They call the sending side, so
they keep working without a change.

## 7. The three cuts compared

| | Lower: at Direct3D | **At the renderer's edge (proposed)** | Higher: the game's own objects |
|---|---|---|---|
| Where | the 250 device calls | 57 entry points, 31 classes, the direct calls and shared values of 1.4 | `object_*`, `player`, `weapon`, `game_effect` |
| Native code gone | none | the whole renderer: 0x116300..0x1E8B00 and 0x3B9F40..0x3E3600, about 1 MB | the same, and the sending side (84 KB) |
| Native code that stays | the renderer, its memory, its frame, its faults | the queue, the game | the game, with its objects cut open in dozens of classes |
| To imitate | Direct3D 11 with its state, DXBC shaders, mapped buffers, queries, for Scaleform too | small handle objects with a few slots and fields | nothing of the renderer, but the insides of every sender |
| Old memory | all of it, and wgpu's beside it | gone | gone |
| Fits the rules | no: stages, light and resources stay as they are | yes: commands and files are parsed once, at one place | yes, later |
| The all-Rust program can use | nothing | everything but the adapter: the command types are the same ones the Rust game sends | the same |
| When | never | now | when the game itself is Rust: then the native queue and the adapter are deleted, and the command types stay |

The command stream **alone** (without the classes) is not a fourth choice: its handles would point to objects that the old cooks made, with the
old memory and the old device.

## 8. The proposal

### 8.1 Parts

```
 game (native)                 adapter (host, unsafe)            Rust renderer (safe)
 ---------------------------   -------------------------------   --------------------------
 logic thread
   scene_renderer 0x219D0..    (not touched)
   queue ------------------>   57 entry points  -> Command  ---> scene: applies it to columns
   calls on a model  ------->  slots answer from columns   <---- written once at loading
 resource system
   query class 0x12 ------->   our cook: bytes -> parse    ----> scene -> gpu: upload
 render thread
   draw_scene ------------->   Frame{view, window, time}   ----> frame -> gpu: submit, present
   end_frame                   (count +1, not touched)
```

- **`Command`** is one enum in `scene`, a variant for each kind, with parsed values: typed ids for handles, `Transform`, `Seconds`,
  `ViewMask`, `MaterialParameter`. Update and remove of map objects are one variant for each kind of object, with the
  object's id. An unknown value is an error with its name (rule 8).
- **The adapter** replaces the constructor 0x1EFF4, `initialize` 0x15B8C, 0x16589 and the destructor 0x1F162, hooks the entry points of 1.2, and registers the
  cooks. It is the only crate with `unsafe` and the only one that knows an address. It lives in the DLL with wgpu; the arena keeps the
  hooks' native entry code only.
- **Ids, not pointers.** The native handle object holds a typed id with a generation. When its count reaches zero, the last holder's thread puts
  the id on a list, and the render thread frees it between two frames. Today's rule is the same: 0xE0210 hands an object back to the thread that
  made it (+C4h), unless its class allows any thread.
- **Pointers in commands are read at once.** `add_light` hands over the game's memory. The adapter copies the properties when the
  command runs. Nothing in the safe crates ever refers to the game's memory.
- **What the logic thread reads** (locators, bind pose, bounds, "last seen") is written before the query is answered, and never again. So no lock
  is needed. While playing, the renderer writes one word that the game reads: "is in a scene" (+10Dh), by `add_model` and `remove_model`, as today.
- **No wgpu and no driver on the logic thread.** What of the adapter runs there, and what it does: section 2b.
- **Time comes in with the frame.** Pause and speed of time are read once, in `draw_scene`.
- **Settings**: the adapter registers the 54 option names and hands the renderer one parsed `Settings`. The 56 others are
  switches of the old renderer's insides; each is kept or dropped by name when `Settings` is written.

### 8.2 Particles

The particle library (0x358000..0x371FFF) is not in the renderer, but only the renderer drives it: it advances the library in the frame (0x13D349, with the frame's
time and the view matrix) and collects what to draw (`get_render_emitter_instances`). The library asks back through one table of nine functions
(0x9F083C: make and destroy an emitter's drawing, its scene, add, update and remove a light, three for bones), and through one object for each
emitter (material, buffers, matrix, bounds, hidden).

**Proposal: keep the library for the first release, behind exactly this table.** Its effects were tuned by hand, and five of our patches sit in
it. Its replacement is a part of its own (stage 5 of the plan).

### 8.3 Both renderers in one download

The plan wants both for some releases. The choice is made **once, at the start, before 0x1EFF4**, and holds until the game is closed: one type,
`Renderer::{Old, New}`, decides which constructor runs and which cooks are registered. There is no way back while running and no
"new failed, take the old": rule 2. The Renderer row of Settings with its "Applies after restart." exists (patch 83).

Cost: every patch of the "Code" and "Gone" rows has to stay for the old one as long as it is offered.

### 8.4 Order of work

1. The adapter with the old renderer still running: read every command into `Command`, write them to a file, draw nothing. This proves the table
   of 1.2 in real matches and gives recorded scenes for the tests.
2. Our cooks and handles, with the old renderer off: the game loads a map, plays, and shows a plain colour. This proves that nothing needs the old one.
3. Then the frame, stage by stage, held to the old pictures ([proof.md](proof.md)).

Step 2 answers most of section 9, and answers it before any shader is written.

### 8.5 Differences the player can notice

For the plan's "Differences":

| What | Why |
|---|---|
| No exclusive fullscreen: borderless instead. A resolution below the monitor's is scaled by us | wgpu has none |
| "Vulkan (DXVK)" is gone as a choice under the new renderer | wgpu itself runs on Vulkan |
| A computer with neither Direct3D 12 nor Vulkan cannot run it | wgpu 27 has no Direct3D 11. Its GL part is not proposed |

## 9. Open

| Question | What settles it |
|---|---|
| Whether anything writes a light's properties after `add_light`. `object_light` has only load, insert and remove, but our lamp patch and scripts were not followed | step 1: compare the bytes each frame in a recording |
| What a frame sends in a full match, and whether any other thread ever sends | step 1: count and thread of each command |
| Whether the 31 classes are asked for by a number that comes from data. The scan saw numbers written in the code | step 1: log class and asker of each query |
| Whether every weapon's model has a `barrel_point`. Without one the game uses a matrix that nothing set (section 2b) | a count over the weapons' models; our cook then names the weapon and stops |
| Whether any code of the match runs on the render thread, for example in a cook of the game's | reading the game's cooks for that thread. The guard of section 2b makes the answer unimportant for wgpu |
| Where `build_lpv_geometry` ends in the renderer, and whether players' maps use the light volumes at all | 0x25520's stored pointer; the maps' `lpv_occluder` rows (one on a Radar map) |
| Which picture the console's font uses | `draw_text` 0x15B130 |
| Bytes of files that arrive in one loading, and how long each lives | step 2, counted in our cooks |
| Address space of wgpu and its driver in the 32-bit process, beside a game without the render arena | a measurement; the plan asks for it before building |
| Whether waiting for the display inside wgpu can be kept as short as patch 349 makes it (wgpu's `desired_maximum_frame_latency`) | a measurement with step 2's plain colour |
| Particle memory: which arena the library uses when the renderer's is not made | its allocator, set in 0x35CD60 |
| wgpu 28 to 31: the source read here is 27.0.1. The change log up to 31.0.1 (2026-12-04) brings no Direct3D 11 back (its backend was removed) and does not mention exclusive fullscreen; platforms are still Vulkan and Direct3D 12 first, OpenGL at best effort | the source of the version we choose |
