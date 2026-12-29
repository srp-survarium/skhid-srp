# The spatial index: finding what a camera or a light can see

Part of the engine in Rust ([the plan](../PLAN-RUST-ENGINE.md), issue #5111). Class: **free**
(rendering only; judged by what the player sees and by frame time). Status on 2026-12-29:
the queries are on main (#5131); the tree without the game's own nodes is **built, not played,
not released.**

## What it replaces

`vostok::collision::loose_oct_tree` (vtable 0x9DE254, 17 methods) is the engine's one answer to
"which objects are in this volume". The 0.26g executable makes ten of them:

| Tree | Made at | Kept at | What is in it | Asked by |
|---|---|---|---|---|
| The scene's models | `render::scene::scene` 0x14F94F | scene +9B7664h | each render model's collision object (model +118h) | below |
| The scene's decals and ambient volumes | 0x14F91E | scene +9B7660h | | `scene::add_decal`, `update_skeleton_decal`, `update_ambient_volume`, `stage_forward::execute`, `stage_visibility::frustum_culling` |
| The scene's environment probes | 0x14F980 | scene +9B7668h | | `scene::update_environment_probe`, `stage_visibility::frustum_culling` |
| The scene's ambient lights | 0x14F9B1 | scene +9B766Ch | | `scene::update_ambient_light`, `stage_visibility::frustum_culling` |
| The grass patches | `grass_cook::on_layers_loaded` 0x12AF94 | grass_world +1C0h | each grass patch's object | `grass_world::process_culling` 0x16052E, its shadow pass 0x160806 (patch 307) |
| The lights | `lights_db::lights_db` 0x1BD6F7 | lights_db +200Ch | | not traced yet |
| The portal sectors, two | `portal_sector_structure` 0x34BF3F, 0x34BF81 | +130h, +134h | | not traced yet |
| The sound scene's, two | 0x579BB, 0x579EC | sound scene +268h, +26Ch | | not traced yet |

Gameplay does not use this class: what a player's body, a bullet or a grenade touches goes through
`vostok::physics` (Bullet's broadphase), which #5104 ports. So nothing here can change a match.

### Every caller of the models' tree

All fifteen references to scene +9B7664h in the executable, by the method they call:

| Method | Slot | Callers |
|---|---|---|
| `insert(object, transform)` | +0 | `scene::add` 0x14FE97; `move` itself when a box leaves the tree's cube (0x3A2AF); the move helper (0x3A6D7, 0x3A6FC) |
| `erase(object)` | +4 | `scene::remove` 0x15019A; `move` itself (0x3A2A5) |
| `move(object, transform)` | +8 | `scene::update` 0x14FEFA |
| `cuboid_query(mask, cuboid, callback)` | +14h | `select_models`' moved-only query, 0x150638 and 0x1507C8 |
| `cuboid_query(mask, cuboid, objects)` | +18h | `select_models` 0x150673 and 0x150803; `portal_sector_system::perform_frustum_culling_and_sectors_test` 0x1C72D7, which `portal_sector_system::select_models` (0x1C5F20) hands the tree to |
| `unmove_all()` | +34h | `renderer::render` at the frame's end, 0x13DE76 |
| the deleting destructor | +40h | `scene::~scene` 0x14FB3A |

The tree's other ten methods (box queries +0Ch and +10h, the triangle query +1Ch, the ray queries
+20h and +24h, and the rest) are never called on this tree: no other code reads the field, and
`portal_sector_system` only passes the pointer on to the one function named above. Patch 234
already hooks exactly these seven.

## What the game's tree does to an object

Read in 0.26g, with the v0.100b source as the guide (`collision/sources/loose_oct_tree.cpp`); the
two agree in everything below.

- An object (`collision::object`) has its box at +4 (six floats), `next` at +1Ch, its node at
  +20h, its type bits at +28h and a moved byte at +2Ch.
- `insert` (0x39E30) asks the object for its box in the world (its own vtable +20h, `update_aabb`),
  stores it and links the object into the node it fits (`insert_impl` 0x39D50). The first object of
  an empty tree is also marked moved (`initialize` 0x394C0 at 0x39509).
- `move` (0x3A1C0) asks for the new box. If it still lies inside the tree's cube (`out_of_bounds`
  0x39C90 says no) the object is unlinked, inserted again through the vtable and **marked moved**
  (0x3A6DC, 0x3A701). If it left the cube, the object is erased and inserted through the vtable
  and **its moved byte is left as it was**.
- `erase` (0x3A1B0) unlinks it; a tree left with one node and at most eight objects is taken apart
  and built again (`remove_impl` 0x3A600), which marks the first object put back moved, as the
  first object of any empty tree.
- `unmove_all` (0x396C0) walks every node and clears every moved byte.
- `select_models`' moved-only query uses the same frustum walk with a callback (0x150220) that
  keeps the objects whose moved byte is set.

## What is Rust now

The crate `crates/spatial-index` answers the two frustum queries, keeps the moved marks and does the
frame's reset. It knows no address, thread, clock or allocator: the host lends its rooms and names
its objects by any `Copy` value, so a renderer of our own asks the same code. `#![forbid(unsafe_code)]`.

`client-patches/rust/patches/src/vostok/models_tree.rs` is the adapter: it reads the game's objects,
cuboids, result vectors and callbacks, and holds each native object's key. Patch 234's hooks are
unchanged (`model_culling.toml`).

**The scene's model tree is Rust's alone.** Its `insert`, `move` and `erase` are done in the
adapter and the game's own never run, so the game's tree has no node, no root and is never
initialized:

- `insert` asks the object for its box (its own `update_aabb`, 0x1598B0 for a render model's
  object: the model's box moved by the transform) and stores it at the object's +4, as 0x39E52
  does. The first object of an empty tree is marked moved, as `initialize` marks it.
- `move` does the same and marks the object moved. The game asks the object for its box twice
  a move; once is enough, the function writes nothing but the room it is given.
- `erase` takes the object out of the index. The object's `next` and node words stay 0: nothing
  outside the tree's own code reads them (in the v0.100b source only `loose_oct_tree.cpp` and its
  colliders do).
- The frame's `unmove_all` clears the marked objects' bytes; the destructor is the game's, which
  finds no node to free.

**When the index cannot go on** (an object that is not a render model's, or no room to grow) the
tree gets the game's methods back and the game's own tree is built from the index's objects by its
own `insert_impl` (0x39D50), their moved bytes kept. The game's method then does the step that
could not be done. No such object comes in a match; the check drives one.

**With `SKHID_CULLING_CHECK=1`** the game's tree is kept beside the index, every vector query is
the game's and the index's answer is compared with it, as before.

**Three things differ from the game**, each with its row in the plan's Differences:

1. A move that takes a box out of the tree's cube marks the object moved. The game leaves the
   byte as it was. There is no cube here.
2. The mark a tree built again gives its first object is not made (a tree of at most eight objects).
3. A query whose result vector is full fills it, leaves the rest out and says so in the patches'
   log. The game asserts and writes past the vector's end (`push_back` 0x3C4E9).

A cuboid whose plane names a far corner that is not one stops the game (a panic, logged): the
game makes none (`frustum::frustum` 0xEF940 writes each corner from its normal), and with no nodes
there is no walk to fall back on.

**Still native:** the other nine trees.

### An object is found exactly when the game finds it

`Frustum::takes` is the one definition: no plane has the far corner of the object's box behind it,
the box being centre ± extents of the object's ((min + max) × 0.5, (max − min) × 0.5, as
`cuboid_object::query` 0x3C92C makes it), the distance summed as `aabb_plane::test` sums it,
((nx·x + nz·z) + ny·y) + d, outside when below 0. Every faster path makes the same sums in the same
order, so each object gets the game's verdict, including for boxes and planes that hold infinities
or values that are not numbers. The order objects come in is the index's own (the stages sort what
they draw).

### How it is laid out

A query reads memory in three steps, each over floats that lie together (`group.rs`):

1. **Every `Top`**: the boxes around four groups of 32 objects, a row a coordinate, with the groups'
   moved marks, on two 64-byte lines for 128 objects. A plane is tested against four groups at once.
   A group whose box a plane has outside is passed over; one inside every plane is handed out by
   its marks and type bits alone.
2. **A crossing group's `Members`**: 32 floats a row, two lines a row. Only the rows of the planes
   the group's box crosses are read (usually one or two of six), front to back, four objects an
   instruction.
3. **The names** of the objects found, sixteen to a line. Keys, which only an update, a removal or
   an ordering needs, lie after them.

- The objects are kept in space order (their boxes' centres along a Morton curve), so a group's box
  is small. They are put in order again when a quarter of them (or 256) are new.
- **Objects that keep moving are held apart.** A wandering player's box would otherwise widen the
  box around its 31 neighbours for the rest of the match. Which objects were updated is counted
  over 64 frames; four still objects that moved, or 32 moving ones that came to rest, make the next
  ordering move them over. An update itself leaves an object where it is.
- The plane tests are `core::simd` (`#![feature(portable_simd)]`): `core::arch`'s intrinsics cannot
  be called from code that forbids `unsafe`. Each lane is the scalar sum, so nothing rounds differently.

### What it costs

Measured on a model of a match's frames (`tests.rs`, `timing`): a map of still models with things
walking about it, and each frame the view's query, its moved-only query, four sun cascades, the
walkers' updates and the reset. "Before" is the algorithm and layout patch 234 had (blocks of four
objects with all their data together, every plane tested for a crossing group), built the same way.
Every variant finds the same objects.

| 4,000 still, 48 moving, a frame | Before | Now | |
|---|---:|---:|---:|
| Time, 32-bit build (least of 7 runs, busy machine) | 50.1 µs | 17.9 µs | −64 % |
| Instructions (callgrind, x86-64 build) | 924,000 | 242,000 | −74 % |
| Data reads | 219,000 | 51,000 | −77 % |
| First-level cache read misses (simulated) | 7,100 | 2,900 | −60 % |

With 12,000 still and 96 moving: 124.4 µs to 44.4 µs, 2,128,000 instructions to 589,000, 17,800
misses to 7,900. Of the saving in instructions about half is the layout and half the three rules
(crossed planes only, a group's type bits once, movers apart).

**This is a model, not the game.** Its frusta take far more of the map than a real match's (about
1,000 objects a query here; the replay behind patch 234's first check had 209 a query). In a real
frame the whole index is well under one percent of the frame's time before and after: patch 234
already took the large saving. Not measured: the game's frame time with it.

Address space: a mirrored tree takes four rooms of at least 64 KiB each (384 KiB for 4,096 objects,
against 256 KiB before).

## How it is proven

| Level (`verify-port`) | What | State |
|---|---|---|
| 1, where it calculates | `cargo test -p spatial-index`: 29 random histories of 3,000 inserts, updates, removals, resets and orderings each, every query held against a direct scan with `Frustum::takes`, with boxes and planes that are no boxes and no planes; the three savings switched off one by one; stopped and resumed queries; removal between two parts of a query | passes |
| The patch in both executables | `tools/check model-culling` (Unicorn: the scene's own add, update, remove, `select_models`, `unmove_all` and destructor in the original and the patched build; every object's box and moved byte after every step, only the two differences above let through and counted; the game's tree without a node; the tree given back and built again) | see the work log |
| 5, the picture | The same camera path with `SKHID_CULLING_CHECK=1` (every query also answered by the game's walk and compared) | not run |
| 6, frame time | Before and after in the same replay | not run |
| 7 | The owner plays it | not done |

## Next

1. The grass patches' tree (patch 307 walks the native nodes with a shorter reach today).
2. The scene's other three trees, the lights' and the portal sectors', once their callers are traced.
3. The same index in the renderer of our own (`srp-026g/renderer`).
4. The key in the object's own node word instead of a hash of addresses, once nothing needs the
   game's tree beside the index (the check does today).
