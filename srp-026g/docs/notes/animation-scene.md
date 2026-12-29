# A scene of clips in the Rust client

What an object of a map plays: a windmill, a fan, a strip of cloth. Part A9 of `docs/PLAN-RUST-ENGINE.md`. The comparison target
is the 0.26g executable at image base 0x10000, SHA-256 `ac33d9937015c2299bf62cc6b127cb308b48a3475b30fff2ddd65479ae3bf153`. The
v0.100b source has nothing of it: the executable is the only source.

A scene is a file of the engine's animation viewer (`resources/animations/viewer_scenes/<name>.avs`, a config): nodes and links
between them. Of the nodes some are **targets**, which an object plays one at a time, by number. A target plays a **clip** or a
**mix** of clips, for ever, or for a while and then the next target.

## Who asks for one

One place: `survarium::object_skeleton_visual::load` (0x291E77), for class 32h with the name `resources/animations/%s` of its
`animation`. Of the 153 other places of the code that have the number 32h as a word or push it, one registers the cook and none
asks. The object is in a map's `client_objects`. In the game's files and patches (123,571 configs, read 2026-12-29):

- 820 objects in 88 of the maps' configs name a scene: windmills, fans, satellite dishes, the anomaly of level 06, the cloth of
  level 09;
- there are 19 scenes, each used;
- each of the 19 has one clip of one interval and one target that plays it for ever, at speed 1 from its start. None has a mix, a
  second target or a `playing_time`;
- every object names target 0 at `animation_timescale` 1. 493 have `animation_cyclic` off, which matters only to a scene whose
  last target ends;
- none has `bind_weapon` or `bind_as_weapon_to`, so an object's hands (`hand_to_weapon_ik_solver`, `fingers_to_weapon_corrector`
  inside of it) are never asked for either.

So the game plays 820 clips by way of a small language of nodes. The file can say more than that, and ours keeps all of it.

## The config

| Under `scene` | |
|---|---|
| `nodes` | a list of tables, each with `id` and `type` |
| type 0, a target | `caption`, `TARGET_<number>` |
| type 1, a clip | `intervals`: a list of `interval_id`, the place among those the clip is cut into, and `animation`, the clip's path; `cycle_from_interval_id`, -1 for all; `offset` in seconds; `time_scale.value`; `time_synchronization` with `time_synchronizing_group` (-1 none) and `time_interpolator`; `weight_synchronization` with `weight_synchronizing_group` and `weight_interpolator`; `mixing_type`; if it is there `playback_type` (0 round, 1 stays, 2 ends) and `bone_mask` |
| type 2, a mix | nothing of its own |
| `links` | a list of `src_id`, `dst_id`, and by what they join: `playing_time` in seconds from a target into the next, `weight` and `interpolator` from a clip or a mix into a mix, nothing into a target |
| an interpolator | `type` 0 at once, 1 even, 2 soft; `time`; `epsilon` |
| `models`, `options`, a node's `position`, a clip's `animation_model_name` and `time_scale.interpolator` | the viewer's own: the game does not read them |

A number may be a whole one or a float.

## Functions

| Function | Called from | What it is now |
|---|---|---|
| 0x3AAF50 registers the cook of class 32h: made on any thread, asked on the resource manager's (-1, -4) | the start-up | native |
| `translate_query` 0x3AC210: asks for `<name>.avs`, class 1Fh | the cook's table 0xA24A10, +1Ch | native, see "Left" |
| 0x3ABF40: asks for every clip of the config, class 31h, node by node and interval by interval | the answer to the one above | native, see "Left" |
| `on_animation_loaded` 0x3AAFC0 | the answer to the one above, by a bound function (0x3AC145) | **Rust**, patch 576, `scene_cook.make` |
| `delete_resource` 0x3AC310: the scene's destructor, then its memory back to the process's allocator | the cook's table, +20h, when nobody holds the scene | native: it is the same for every resource made so |
| the scene's destructor 0x3B5B10, with 0x3B5B30 | the scene's table 0xA25008, by 0x3AC8DF | **Rust**, patch 576, `scene_cook.end` |
| what a target plays 0x3B5A60 | the target's table 0xA24FFC, +4h: `object_skeleton_visual::insert` 0x29229F, `calculate_animation_bone_matrices_if_needs` 0x292706 and 0x292750 | **Rust**, patch 577, `scene_play.say` |
| the scene's constructor 0x3B5A80 | 0x3AB012 | native, called by the Rust cook: it is a resource's head |

Behind them, with no other caller, go: `make_interpolator` 0x3AAED0, the allocations of each kind of node 0x3AC3A0 to 0x3AC69F, a
longer list of shares 0x3AC330, a node's destructors 0x3B5280, 0x3B52A0, 0x3B52C0 and 0x3B5790, what a clip plays 0x3B5400, what
a mix plays 0x3B57E0, a node times a weight 0x3B51A0 with 0x3B5C60, 0x3B5CB0 and 0x3B5D30.

No hook of ours was inside.

## The cooked scene

A resource's head (108h bytes), then:

| Scene | |
|---|---|
| +108h | the list of its nodes, in the config's order: first, end, allocator, end of its room |
| +118h | the table of its targets by number, 0 where none has it, as a list |

| Node | Target | Clip | Mix |
|---|---|---|---|
| +00h | class 0xA24FFC | 0xA24FE4 | 0xA24FF0 |
| +04h | `id` | `id` | `id` |
| +08h | 0 | 1 | 2 |
| +0Ch | the node it plays | `cycle_from_interval_id` | the list of its shares: {node, {weight, blend}} |
| +10h | how long it plays in ms, -1 for ever | the list of its intervals: {`interval_id`, the clip, held} | |
| +14h | the target after it, 0 none | | |
| +18h | its number | | |
| +20h | | `playback_type` | |
| +24h | | `bone_mask`, all where it says nothing | |
| +28h | | `mixing_type`, which nobody reads | |
| +2Ch | | `offset` | |
| +30h | | speed | |
| +34h, +38h | | how the speed changes, and the group in step | |
| +3Ch, +40h | | how the weight changes, and the group that comes and goes together | |

The original has each node, each list, each interval and each blend in a piece of memory of its own, and when a scene ends it
loses the weight of each share of a mix with its blend (0x3B5790 gives back their list alone). Ours is one piece, the head first,
so giving the head back gives all of it back. The records are the same.

**Read natively after the cook**, all by `object_skeleton_visual`:

| Code | Reads |
|---|---|
| 0x29222A `insert` | +118h of the scene, and in it the target `animation_target_id` |
| 0x292296, 0x2926FD, 0x292744 | the target's class, for its method +4h |
| 0x292689 `calculate_animation_bone_matrices_if_needs` | the target's +10h: whether its time is over |
| 0x2926B1 | the target's +14h: the next one, or with `animation_cyclic` the first one again |

Nothing else of a scene is read natively: when `object_skeleton_visual` is Rust, the scene can be a value of ours, and what it
plays go to the builder without an expression between.

## What a target plays

`+4h(this, room for an expression, the buffer)`. The buffer is 7000h bytes of the caller's stack; the caller hands the expression
to the player's `set_target_and_tick` (0x3918F0) and lets it go. The expression's nodes are those of
`docs/notes/animation-builder.md` (part A5): a clip's lexeme, a weight, their product, a sum.

- A clip's intervals come from 0x3952A0: where in the clip each is, and how long. `offset` falls into one of them by their
  lengths; that one plays first, the rest of the offset into it. An end belongs to the interval it ends.
- Its layer is 1 if its last interval's clip is one that is laid over others (kind 1 of a clip's file), else 0.
- It has no leaders and no drivers, poses the one object there is (0), and its events are heard.
- A mix is the sum of its shares, each times its weight. **Fault of the original, kept:** all the weights change as the first
  share's does (0x3B58A5 reads the first one's blend each time).

## Threads

The cook runs on the thread that asked, as every cook of the animation (`animation-resources.md`); nobody else has the scene until
its query is finished. A target is asked on the thread that ticks the map's objects. Neither writes a world: these objects are
only drawn.

## Left

The two requests, 0x3AC210 and 0x3ABF40, go with the resources part, as those of the other cooks do (`animation-resources.md`,
"Left"): the first is a file's name; the second walks the config and hands the manager a list of names. One rule of the scene is in
it: the clips are asked for in the order of the nodes and their intervals, and the cook finds them by that order alone.
