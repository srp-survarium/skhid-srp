# A player's animation tree in a world (part A6)

The comparison target is the 0.26g x86 executable at image base 0x10000,
SHA-256 `ac33d9937015c2299bf62cc6b127cb308b48a3475b30fff2ddd65479ae3bf153`. How a
tree plays is `animation-playback.md`; what each field of a saved one means,
counted on live worlds, is `saved_mixing_tree.md`.

Close-exact: the bytes go to other games and into the world's hash, and hits are
judged on the pose of a tree that came out of a world.

## Who calls what

A tree goes one of two ways. A game keeps its own past as copies of the tree, and
goes back to one of them many times a second (rollback). A world for others is
made of such a copy, and becomes a tree of the same kind in the game that reads it.

| Entry | Called by | Now |
|---|---|---|
| `history_tree` 0x395AF0 | `base_player::serialize` (0x2DB226, Rust: `player_state.rs`) | `lexeme_world.copy`, patch 569 |
| `deserialize_state` 0x395B50 | `base_player::deserialize` (0x2DB7EE, Rust) | `lexeme_world.restore`, patch 569 |
| `resolve_links` 0x395690 | `base_player::deserialize` (0x2DB882, Rust), only for a world that was read | `lexeme_world.bind`, patch 569 |
| `serialize_state_and_compress` 0x395CA0 | `player_history_item::serialize` 0x33FE31, native | `lexeme_world.save`, patch 568 |
| `deserialize_compressed_state` 0x395D00 | `player_history_item::deserialize` 0x33FF43, native | `lexeme_world.load`, patch 568 |

Behind them, and gone with them (`gone_026g.tsv`):

| Native | What it did |
|---|---|
| 0x395A90, 0x392420, 0x3A6D20, 0x3A6B70 | A copy: the block's bytes, then every address in it moved by the distance between the blocks, then every time moved |
| 0x397250 (`n_ary_tree_serializer`), 0x396180 (bits), 0x396300 and 0x396310 (which blends), 0x396380 and 0x3963B0 (which of them), 0x396410, 0x396530, 0x3966B0, 0x3968C0, 0x396AF0, 0x396B70, 0x396C10, 0x396C70, 0x396CD0, 0x396D40, 0x397040, 0x3977E0, 0x397810, 0x397880 | The writer |
| 0x3A99C0, 0x3A8980 (bits), 0x3A8A00, 0x3A8AF0, 0x3A8BA0, 0x3A8C10, 0x3A8D30, 0x3A8D60, 0x3A8EF0, 0x3A8F40, 0x3A90C0, 0x3A9250, 0x3A9580, 0x3A9720, 0x3A98C0, 0x3A9900 | The reader |
| 0x39FFD0 | Where in its clip a lexeme is: `resolve_links` was the last to ask |

Not called any more, but still named by the operands' vtables (their slot +38h), which
the native builder writes: 0x3A68E0, 0x3A6940, 0x3A6960, 0x3A69C0, 0x3A6A00, 0x3A6A10.
Kept, because others call them: the clip resolver 0x395D70 (`engine_resolve_clip`, and
the debug dump 0x39F084), the lexeme's two constructors 0x397C30 and 0x397D30 (the
builder and the change of target), `create_animation_interval` 0x3952A0 (0x3B5478),
`mutable_buffer::resize` 0x7AB30 and `buffer_writer::w` 0x7AC10, which ours goes on
through. The tree's constructor 0x39EC60 and the order of its events 0x3A1BA0 are Rust
entries of patch 561; ours calls their rules directly.

## The bytes

One description: `crates/world-frame/src/animation.rs`. One walk (`pass`) goes along
a tree; the world check counts with it, the reader takes and the writer gives. The
parts, in the order of the bytes, with the memory each is of:

| Part | Bits | Times | Floats | Memory |
|---|---|---|---|---|
| `Head` | 6 lexemes, 1 a second object, 4 which blends | the clock | | tree +20h, +24h, +0Ch; +2Ch |
| `State`, each lexeme's | 1 interval, 1 the one before, 1 past its clip's end, 1 stays | | seconds, weight | record +5Ch, +60h, +70h, +75h; +64h, +68h |
| `Events`, each lexeme's | 6 what, then 1 interval, 8 lists, 4 mark; 1 rests, 1 ends | one each | seconds | record +78h to +87h; +90h, +94h |
| where the first object stands | | | 12 | holder +0 |
| `Node`, each lexeme's | 4 and 1 driver roles, 1 a second interval, each 10 clip and 1 which; 1 leads; two blends; 1 object, 5 group, 2 weight group, 1 stays at its end, 3 layer, 3 parts, 2 id, 1 heard, 1 moves, 2 operands | | | node +5Eh, +5Fh, +48h, interval +8, +65h, +28h, +2Ch, +30h, +40h, +44h, +50h, +54h, +58h, +5Ch, +63h, +64h, +4 |
| `Operand`, each lexeme's in turn, a change before its ends | 2 kind, a blend | since, or starts | speed and at, or weight | +4, +8, +0Ch, +10h |
| where each clip's first bone was | | | 3 | record +10h while weights change, else +38h |

A blend is one of four: at once, a sprint jump's prepare, a short jump's, and 0.3 s for
all others. How long the two of the jumps take a world does not say: they are the
settings `jump_prepare_interval_length` (0xA6FB48, 0.040 in `startup.cfg`, 0.1 in the
exe) and `short_jump_transition_time` (0xA6FB4C, 0.1), and a blend is the first whose
time it has (0x396310). It takes no bit where the tree has one, one where it has two, else two. The
times and floats stand behind the tree in two tables, each value for itself or the
different ones once with an index each, whichever is shorter (0x396F24, 0x39714C).

What the walk holds of every tree, whoever asks: an interval or an object that is named is there,
operands are a speed and then weights with every change of one kind, and the whole
fits the 7000h bytes a game reads it into.

## What a reader makes

`player_history_item` has 7000h bytes for it (+2054h). From the first on: the word
B19B00B5h and the block's size; the tree (34h); the addresses of its blends, the
blends; the records (B0h each); the addresses in the event queue; the objects (88h
each); then of each lexeme its intervals (14h each), itself (68h) with its operands'
addresses, and the operands, a change before what it goes from and that before what
it goes to. The layout is the game's, so that `clone` may take it by its size.

Computed again, not said: who leads whom and whose weight a lexeme has (from the
groups), whether it is on its way out (from what its weights end at), the sooner of
its two events, the order in time. Everything a clip or a player is needed for waits
for `bind`.

## What `resolve_links` binds, and from what

| In the tree | From | Asked of |
|---|---|---|
| an object's address (holder +80h) | its role, +84h: 0 the player, 1 what they hold | player's animations +E0E0h |
| whom a lexeme poses (node +30h) | its role, +5Dh | the same |
| who says its time (+8, +0Ch) | its role, +5Eh; FFh asks nobody, 0 is nobody | +E0A0h |
| who says its weight (+10h, +14h) | its role, +5Fh | +E0C0h |
| an interval's clip (+0) | its number, +8 | +E080h, 0x395D70 |
| where the interval starts, how long it is (+0Ch, +10h) | which of the clip's it is, kept as a bare number in +0Ch until then | the clip's marks `anim_intervals` |
| the clip's length behind which an interval went on (record +70h) | that there is one | the clip |
| where in the clip it is (+6Ch) | seconds, start, length | as at every step (0x39FFD0) |

## Our hooks inside

None had been put into these functions: `sites_026g.tsv` has no row in them. Beside
them: patch 87 checks a world before it is loaded, with the same walk; patch 85 binds
the hands of a rollback's tree after `restore` (`weapon_pickup.rs`); patch 196 guards
a player without a tree. Patch 561's `lexemes.shift` (0x3A6CB0), `lexemes.build` and
`lexemes.sort` had callers in here and keep the others they have.
