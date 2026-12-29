# Animation resources in the Rust client

How a skeleton, a clip and what is made of them come into memory: part A8 of `docs/PLAN-RUST-ENGINE.md`. The comparison
target is the 0.26g executable at image base 0x10000, SHA-256
`ac33d9937015c2299bf62cc6b127cb308b48a3475b30fff2ddd65479ae3bf153`.

**The line.** The resource manager asks a cook what files it needs, reads them, gives them to the cook, and takes back what the
cook made. What is between the last two is here. How files are named, asked for, read, cached and let go belongs to the
resources part of the plan, and so do configs.

## The cooks

A cook has a class, a number that a request names. Those of the animation are made before `main` and registered with 0x102D10.

| Class | What | From its files to its object | Asks for its files |
|---|---|---|---|
| 2Ch | a skeleton, `<path>.skeleton` (a config, class 1Fh) | **Rust**: 0x3ACFB0 | 0x3AD250 |
| 2Dh | a clip's file, `<path>.b-spline` | **Rust**: 0x3AAB90. Its memory is asked for at 0x3AAB00 | the manager reads the file itself |
| 2Fh | the file with its bones' names, `<path>.bones_names` (a config) | **Rust**: 0x3AA6B0 | 0x3AA880 |
| 30h | the clip as it is played, a managed resource | **Rust**: how large 0x3AACF0, made 0x3AAD00 | it is made of a 2Fh |
| 31h | a clip by its path, what everybody asks for | nothing is made: a 2Fh is asked for (0x3AA230), then a 30h of it (0x3AA0F0), and that one is the answer (0x3AA030) | the same |
| 32h | a scene of clips, `<path>.avs` (a config): windmills, fans, strips of cloth on maps | 0x3AAFC0, native, see "Left" | 0x3AC210, 0x3ABF40 |
| 200h | one clip with how it blends in | nobody asks, see "Never asked for" | 0x3ADAA0 |
| 202h | a collection of those, one of which plays | nobody asks | 0x3AE140, 0x3AE2E0, 0x3AE460 |

**Threads.** Every one of these cooks is registered with the resource manager's own thread (-4 at +10h or +14h: where it
makes its object, where it is asked), and an answer comes on the thread that asked. So one thread runs them all, one after
the other; none of them reads the world, and nobody else has an object before its query is finished.

## Entries

| Entry | Called with | Effects, in order |
|---|---|---|
| `skeleton_cook::on_sub_resources_loaded` 0x3ACFB0, to `ret 4` 0x3AD23E | the results of its request on the stack; ECX, the cook, is not read | one allocation ("skeleton", the allocator of unmanaged resources 0xA800B4); the resource given to the query (0xF0080, memory 0x21E76C8, its size); the query finished (0xF0D00: 3, 1, 0). No config: finished with 1, 1, 0Bh. No memory: how much and which (query +144h, +148h), finished with 5, 1, 0, after which the manager lets go of what nobody uses and asks again |
| the clip's file 0x3AAB90, to `ret 0Ch` 0x3AAC1D | the query, the memory (110h bytes, then the file), its size | the resource made in front of the file (0x3AAC20), given to the query (memory 0x21E7740), finished with 3, 1, 0 |
| `skeleton_animation_cook::on_loaded` 0x3AA6B0, to `ret` 0x3AA72C, caller pops | the results (the file, the names), the query | the names' config held at +108h, the one before let go; the resource given to the query with size 110h; finished. One of the two missing: finished with the first failure's own error (result +24h), told if the request says so (request +4Ch); an error of 0 finishes it as a success without a resource |
| 0x3AACF0, to `ret 0Ch` 0x3AACFD | the file with its names | how many bytes the cooked clip takes, in EAX |
| 0x3AAD00, to `ret 10h` 0x3AAD80 | the query, the file, 4, the managed resource by value | the resource pinned, the clip written, the query finished with 3, 1, 0, the pin and the reference let go |

Our hooks inside: patch 562's two (0x3B50D0, 0x3B4F40) are ordinary calls now. No other patch had one.

## What a cooked skeleton is

One allocation: the resource (110h bytes, the bones' count at +108h), the bones (1Ch each), then their names. Bone 0 is the
root. A bone's children lie side by side: those of bone 0 first, then those of bone 1, and so on in depth, so a parent always
comes before its children. The names stand in the order the config tells the bones in.

| Bone | |
|---|---|
| +00h | its name |
| +04h | its parent's record, 0 the root's |
| +08h, +0Ch | its first child's record and the one behind its last, 0 without any |
| +10h | the parts of the body it is in, `mask` of its config; all where the config says nothing |
| +14h | which of a clip's tracks is its own: its place among all names by their checksum (CRC-32), then by the name. A clip's tracks are sorted the same way, so the number holds for every clip with the same bones |
| +18h | who reads its matrix, a byte: 1 the picture, from the cook on; 2 what a bullet hits, added later by 0x3B090 (below) |

The game has 93 skeletons: 2 to 69 bones under `object_movement`, up to 13 deep, no name twice, every mask a whole number.

## What a clip's file is

A bones' count (u16), a lists' count (u8), a kind (u8); 8 bytes for each of nine curves a bone and 16 for each list, which the
file keeps free for addresses, a list's with its numbers behind the first 8 (marks u16, kinds u8, what kind of list u8); then
the curves one after the other (a count, then a frame and a value for each control point), and the lists (the marks' frames,
their kinds, the name, filled up to a whole word). The original wrote the addresses into the slots (0x3B4EA0). `spline` reads
the parts one behind the other and never looks at the slots: all 2,613 files the game has are whole that way, to the last
byte. Every field is little-endian; nothing in the file is an offset. A file with a curve that takes no time or goes back in
it stops the game with a report when it is read; none does.

## What a cooked clip is

A layout of our own (since 2026-12-29; the original's is told in `docs/notes/animation-playback.md`, "A3 boundary"). `cook`
writes it when a clip is loaded and `clip` is the only reader but for the native code named below. It is on no disk and in no
world: see "Where a cooked clip goes".

A pose wants six or nine channels of every bone at one moment. Of the 420 drawn channels of a body's clip (1,754 clips of 70
bones) 308 never change, 37 are one cubic and 75 are more, 64 each on average, at any time and not on whole frames. So a channel
is kept in one of three ways, and what is asked together lies together:

- **still**: one number. The original kept it as a cubic, a spare cubic and two knots, 48 bytes with its head.
- **lone**: one cubic, from the clip's first frame on. Four of them share a line of 64 bytes, coefficient by coefficient, and
  are worked out four at a time without turning anything over.
- **more**: records of a knot and the cubic from there on, 20 bytes. A guide says for each slot of time which record of each
  channel holds, so nobody searches a list. The channels are in the order of how many cubics they have.

A bone's row is its place in the order of its clip's tracks, the number its skeleton keeps for it (+14h), so no table leads
from the one to the other any more. Rows and channels are filled up to fours.

| From | What |
|---|---|
| +00h | the head, 19 words (`clip::head`). +08h and +0Ch (the lists), +14h and +18h (the kind) are the original's words for the readers below; +14h leads to +1Ch, where two knots, the clip's first frame and its last, stand as in the original's first channel, with our own numbers in the room of its cubics |
| +4Ch | drawn channels: the lone ones, 64 bytes a four; the still, 96 bytes for each four bones: x of all four, then y, z and the three angles. A channel that moves has no number there (7FC00000h) but which lone one it is, or with 10000h which of those of more cubics: who asks for one bone goes this way |
| | the scales: the same two, the still in 48 bytes |
| | two bytes for each lone channel and each of more cubics: which place among the still it has, where its number goes when all are read. The drawn ones' first |
| | the guide: a row for each slot, two bytes for each channel of more cubics: the last record that holds before any frame of the slot. One row more behind them |
| | the records, one channel's behind the other's |
| where +0Ch leads | the lists of marks, as the original has them |

The game gives a clip room 34h bytes behind a multiple of 80h, counted from where its arena begins (`managed_allocator_base::
allocate` 0x10A240, the granularity is set at 0xFCEE7). If the arena begins on a line of 64, which was not looked up, +4Ch is on
one too, and every array of vectors on 16. Nothing but speed hangs on it: the reader takes its numbers wherever they lie.

**How it was chosen.** Counted over the 1,754 clips of the body at 4 random moments each, six channels a bone:

| | The original's | Ours |
|---|---|---|
| Lines of 64 bytes a pose and clip | 710 (half of them 718 or more) | 148 (136): the head 2, lone 12, still 27, places and guide 8, records 99 |
| Bytes of all these clips | 228,085,488 | 192,087,064, that is 0.842 |
| Bytes of all 2,613 installed clips | 258,209,968 | 220,303,000, that is 0.853. 107 clips grow, the most by 70 KB. In the 15 of the body among them nine channels of ten have more than one cubic, in the others one of eight |

- A slot is as short as the guide may be large: 1, 1/2, 1/4 ... slots a frame, the first with which the guide takes an eighth of
  what the records take: two frames in 1,135 of the body's 1,754 clips, one in 497. A slot of one frame would save 6 lines of 100 and 25 looks at a
  next record of 57, for 8 in 100 bytes more; of four, 14 lines and 50 looks more for 4 in 100 bytes less.
- The records of all channels in the order of time would be some 80 lines for 100, but each would have to know where its channel
  goes on: a fifth more bytes of records. Three records and the next knot in a line of 64 would be some 85 (an estimate), for a
  fourteenth more. Not taken: the process is short of addresses, not of time.
- A number that is nought below nought is no still one: the original's sums make either nought of it, by the moment.

## Never asked for

Classes 200h (`single_animation_cook`, 0x3ADAA0, 0x3ADBF0) and 202h (`animation_collection_cook`, 0x3AE140 to 0x3AEB83), with
the objects they make (0x3B5DA0, 0x3B6220) and all those objects do.
Evidence, 2026-12-29: no code of the game makes a request with either number (the only 202h is the collection's own, for one
inside another, 0x3AE623), and of the 123,571 configs in the game's files and patches none names 512 or 514 as a type: the
numbers appear only as maps' and skills' ids, sizes and particle counts. There is no `.anim_collection` file. Patch 574 leaves
the two cooks unregistered, and with that nothing gets to them or to what they made. A request for such a class would find no
cook, as for any number the game does not know.

## Tracks

`anm_track` with `EtCurve` and `EtKey` is another kind of animation, Maya's curves: up to six channels (place, then turn), each
a list of keys with a tangent on either side. A map's `track` object (`survarium::object_track`) reads one out of its own
`path` when its map is loaded, on the thread that makes the map's objects, and lets it go with the map. Three tracks are in the
game's files, in 14 maps (five lobby scenes, nine evenings of level 09). Who asks one where it is: the camera of the console
command `demo_play` (0x24A365), and a particle system that names a track as its `path` (0x292E45), which none does. So the
game loads tracks and follows one only on that command. Nothing of a match hangs on it.

| Entry (patch 575) | Called with | |
|---|---|---|
| 0x393CB0, to `ret 4` 0x393CE8 | 14h bytes | the constructor; the object's first word is where our track is |
| 0x393DA0, to `ret` 0x39405A | ESI the object | the game's empty curves: ours come with the config |
| 0x394870, to `ret 4` 0x394927 | EAX the object's `path`, the object | its curves. A version but 1 has none, as in the original |
| 0x3943C0 to 0x39440F, 0x394410 to 0x394462 | EDX the object | when its first curve starts and its last ends, in XMM0. A channel without a key counts as 0 |
| 0x394140, to `ret 8` 0x3943B0 | EAX the object, the matrix, the time in seconds | the turn, then the place |
| 0x393CF0, to `ret 4` 0x393D95 | the object | the destructor. Its owner frees the 14h bytes |

The original keeps the span it found last in the curve and looks there first; ours searches, and is a function of the time.
The curves of the game stand still before their first key and after their last, and none has weighted tangents or a value that
never changes. The original can do those too (0x3A7E10, 0x3A78C0, 0x3A7BC0); ours stops with a report at a config that asks
for one, and those functions are gone.

Ours stops at Maya's marks too, which stand in the place of the tangent a key is left with: (0, 0), its value stays until the
next key, and the largest number twice, the next key's value at once. No key of the game that has another after it is left by
one (258 of them). What the original makes of a mark hangs on what the curve was asked before: the two flags (+18h, +19h) are
only cleared by a span with a cubic, a jump after a stay still stays, and on the way back in time the value may be another
key's.

## Left

- The requests in the last column of the first table, and class 31h: names of files and questions to the resource manager.
  No byte of a clip or a skeleton passes there. They go with the resources part.
- A scene of clips, class 32h: a config read into a graph of nodes and links (0x3AAFC0 to 0x3ACC30), and the nodes' own
  methods, which build the tree of what plays (0x3B5280 to 0x3B5D95). The first is a loader of a config, the second belongs
  to the tree's builder. It holds clips and reads none.

## Who still reads a cooked skeleton natively

A new layout waits for these. In Rust, `vostok::world::Skeleton` is the only reader, and `animation_resources::lay` the only
writer. "Bones' count but the root" is always `+108h - (+118h - 110h) / 1Ch`, that is the count less bone 0's first child's
number, which is 1; "a bone's matrix" is its number less the same 1.

| Code | Reads | What for |
|---|---|---|
| 0x03AF60 `get_non_root_bones_count` | +108h, bone 0's +08h | the bones' count but the root: `player::mt_draw` 0x247606, `recompute_damage_collision_bones` 0x2DA688 |
| 0x03AF90 | +108h, names; gives a record's address | a bone by its name, handed to `pose.of_bone` 0x391A20: `update_head_matrix` 0x2DA4D3, `get_bone_transform` 0x2DA561, `victory_item_core::bone_transform` 0x301404 |
| 0x03B090, 0x03B070 (`new_animated_bt_hit_model`) | +108h, names, bone 0's +08h, parents +04h; **writes** +18h | the bones a bullet hits, with `Weapon` and `Item` and all they hang on, get reader bit 2 |
| 0x1112C0, the constructor | writes +108h | called by the Rust cook |
| 0x1113A0 `get_bone_index`, 0x1113F0 `find_bone_by_name` | +108h, names +00h | a bone's number by its name, for everybody below |
| 0x246575 (a battery's draw) | +108h, bone 0's +08h | the bones' count but the root |
| 0x247592, 0x24771C `player::mt_draw` | +108h, bone 0's +08h, names | the same count; the matrix of `Weapon` |
| 0x292509, 0x2927AD, 0x2928FC, 0x2929F3 `object_skeleton_visual` | +108h, bone 0's +08h, names | room for its matrices, their count, the matrix of `Weapon` |
| 0x295A3B `process_hands_ik` | names, bone 0's +08h | the matrices of `Weapon` and `Item` |
| 0x2A62D0 (a player's equipment sounds) | +108h, names, bone 0's +08h | the matrices of `LeftFoot` and `RightFoot` |
| 0x2DA60D `recompute_damage_collision_bones` | +108h, bone 0's +08h | the bones' count but the root |
| 0x2E2FE7 `weapon_core::compute_bones_matrices` | +108h, names, bone 0's +08h | the matrix of `Weapon` |
| 0x2FF65C `update_bones_matrices` | +108h, names, bone 0's +08h | the matrix of `Weapon` |
| 0x38DBE0, 0x38DDB0 `legs_ik_solver` | +108h, names, +04h, +08h; keeps a record's address (`Hip`, solver +74h) | the numbers of a foot, of its first child and of the three bones above it |
| 0x38DE42, 0x38E11C, 0x38EFE4, 0x38F8C6 `legs_ik_solver` | bone 0's +08h | a bone's matrix |
| 0x390470 `fingers_to_weapon_corrector` | +108h, names, bone 0's +08h | the matrices of 2 x 15 finger bones |
| 0x3928B0, 0x392910 `hand_to_weapon_ik_solver` | +108h, names, bone 0's +08h | the numbers of the hands, and of the weapon's `left_hand_cont` and `right_hand_cont` |
| 0x392EFB, 0x392FB7, 0x3930BE, 0x3931A6 `hand_to_weapon_ik_solver` | bone 0's +08h, +04h of a hand and of what it hangs on | a hand's chain of three |
| 0x397B40, 0x397BD0 | +04h up to the root, bone 0's +08h | a bone against the object, from matrices against the parents |

Nobody native reads a bone's parts (+10h), its track (+14h) or the end of its children (+0Ch): only the pose does.

## Who still reads a cooked clip natively

In Rust, `animation::clip::Clip` is the only reader, on bytes that `pose::PinnedClip` pins, and `animation::cook` the only
writer. "Its length" is the last knot's frame less the first's in the first channel of the first bone (+14h to the channels'
heads, there the count and the offset, 20 bytes a knot, the knots behind the cubics), over 30.

| Code | Reads | What for |
|---|---|---|
| 0x244324, 0x244934 `weapon` (a shot's particles) | its length | when in the clip the event is |
| 0x297D6E `weapon_sound_effect::on_sound_event` | its length | the same for a sound |
| 0x30D783, 0x30E5F3, 0x30EE73 `computed_..._animation_time_scale` | its length | how fast a reload, a shot, a shotgun's reload plays |
| 0x33048D `register_recoil_animations` | its length | how many ms each of a weapon's eight recoil clips takes |
| 0x394E76 `create_animation_intervals`, 0x39513E `create_animation_interval` | its length; the list `anim_intervals`: its count +20h, its offset +24h, its frames | a clip cut into parts by its marks |
| 0x3950A3 `animation_intervals_count` | the list `anim_intervals`: its count | how many parts |
| 0x3A85C0 `get_channel_id`, 0x3A86C0 `find` | the lists' count +08h and place +0Ch, their names, 2Ch each | a list by its name, for the three above and 0x3A5915 |
| 0x3A0028 `update_clip_time` | its length | the builder's own time of a clip |
| 0x3959CD `resolve_links` | its length | a saved tree gets a clip's end back (state +70h) |
| 0x3A5865 `change_animation` | the lists of two clips, by their names | which lists both have |
| 0x3B102D `n_ary_tree_weight_calculator` | its length | where a clip starts that is led by another |
| 0x3B446A `next_event_in_interval` | its length; the lists' count and place, their counts, kinds +28h and frames | the next event of a clip the builder just made |
| 0x3B54F5, a node of a scene of clips | the clip's kind, whether +18h is 1 | whether what it plays is laid over others |

0x39EE87 (`dump_animation_states`), 0x3964F4 (`write_animation_state`), 0x3A68F1, 0x3A8C51 (a saved tree's states) and 0x3B0F8A
pin a clip and read none of it. All but the first seven, `resolve_links` and the scene's node are the tree's builder, its
change of target and what they call. The bones' tracks (+00h, +04h), the bones' count (+10h) and the cubics have no native reader left.

The list is whole for this reason: a managed resource's bytes are had through its node ([resource + D4h] + 34h) and nowhere else,
and only five functions of the original add those two up (of the 209 places that load a +D4h): the three that make a
pinned pointer (0x3DD9E0, which 0x3DD990 calls, 0x3AAE50 and 0x1EE830) and two of the resource manager's (0xF0140, 0xF0220),
which hand a query's bytes to its cook. All 71 calls of those three and of 0x3DD990 were followed to what they do with the bytes: those
named here are all that have a clip and are not gone. None of our own C or assembly reads one.

## Where a cooked clip goes

Into the memory of this one process, and out of it with it.

- **A world has numbers.** An interval of a saved tree is a clip's id, ten bits, an index into the ids that the match has
  registered (`animation-ids.md`); each game takes its own clip for it (the resolver, 0x2D7C50). `write_animation_state`
  (0x396410) pins a clip and writes nothing of it. The world's parser bounds the id and there is no field of a clip's bytes, so
  another layout changes no byte of a world.
- **No disk.** The resource manager writes a resource only for a query that has something to save at its +E0h
  (`save_generated_resource` 0xF8500, `process_write_query` 0x10FB30). The clip's cooks, the original's and ours, finish theirs
  without it, and a clip's file is always there, so none is "generated". What is cached on the disk is the file.
- What compares cooked clips compares those of one process: the lobby's idle (`lobby-dress.md`, "A clip is its curves").
