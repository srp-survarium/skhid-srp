# An expression becomes a tree, in the Rust client

Part A5a of the animation. The comparison target is the 0.26g x86 executable
at image base 0x10000, SHA-256
`ac33d9937015c2299bf62cc6b127cb308b48a3475b30fff2ddd65479ae3bf153`. The tree's
bytes are close-exact: worlds save them, and the parts that are not Rust yet
read them.

Game code says what is to play as an expression: lexemes (a clip's intervals
and how they play), multiplied by weights, and added. The player's
`set_target` (0x391160) has it converted into a tree, compares that with the
tree that plays, and changes over when they differ.

## Functions

| Entry | Who calls it | What it is now |
|---|---|---|
| `n_ary_tree_converter::n_ary_tree_converter` 0x397EC0 | `set_target` 0x391194 alone. EDI the converter (98h bytes of its stack), ECX and the stack the expression and four functors of the player | `Target::of` |
| `create_tree` 0x399410 | 0x3911EA alone, into the player's own memory for the first target and into the stack for every other | `Target::lay_out`, into the player's block or a list of its own |
| `~n_ary_tree_converter` 0x398030 | 0x39132C, 0x3915D6, the two ways out of set_target | nothing: a `Target` holds nothing of the game's |

`set_target` is Rust too (patch 566, `animation-transition.md`) and calls the
two itself, so none of these has a hook.

Behind them, with no other caller, go: `fill_weights` 0x3980C0,
`compute_buffer_size` 0x398180, the order of an expression's lexemes 0x398400,
`create_binary_multipliers` 0x398770, `sort_animations` 0x3987D0,
`simplify_weights` 0x398DA0, 0x398F00 and 0x398FB0 (who leads a weight group),
`process_interpolators` 0x3991D0, the library's sorts and searches
0x39A260..0x39C3xx of those types, and the visitors of the binary tree:
the initializer 0x3AF730..0x3AF7D0, the simplifier 0x3AF850..0x3B0200, the
weaver 0x3B0210..0x3B0619, the size calculator 0x3B0620..0x3B0830, the search
for a nought 0x3B08A0, the redundant multiplicand 0x3B08D0, the node
constructor 0x3B0910..0x3B0AF0.

Shared with the restored tree (0x3A9250), so still native until that is Rust:
the node's two constructors 0x397C30 and 0x397D30, the record's start 0x3B0F70,
the holders' sort 0x39A800 and 0x39A920. The crate has all three:
`Room::lexeme`, `Begins::record`, and the order by role.

Game code writes the expression, and stays native: `animation_lexeme_init`
0x2969A0, the node from its parameters 0x394BB0, the copies 0x2966F0, 0x296830,
0x340E80, 0x340FB0, 0x2DEDC0, 0x2DEE00, the operators 0x3419B0, 0x341A30,
0x340ED0, 0x2E4990, 0x30D6D0, 0x3B51A0 and the constructors written out in
some thirty of its functions. They go with the game code that calls them.

## The expression

| Node | Class | Has |
|---|---|---|
| a lexeme | 0xA0B4EC | everything of a node in the tree but links, +14h..+80h (`expression_node` in `fields_026g.tsv`), its intervals in the expression's buffer |
| a product | 0xA1CECC | +14h what is weighed, +18h a weight |
| a weight | 0xA1CEAC | +14h how it changes, +18h how much |
| a sum | 0xA111E4 | +14h, +18h |

Nothing in the game makes a subtraction, adds two weights or puts a weight on
the left: `animation::build::Says` has the three shapes there are. Who owns an
expression: `select_animations` (0x2D9690) in 7000h bytes of its stack, or an
`object_skeleton_visual` (0x292714). It is read, never written: the original
links its nodes into its own lists and copies into its buffer, which nobody
reads afterwards.

## The tree's memory

| At | What |
|---|---|
| +0 | B19B00B5h while it is somebody's, FFBDDDDDh once let go (0x391221) |
| +4 | how large all of it is |
| +8 | the tree, 34h bytes |
| +3Ch | the table of the blends (interpolators), then the blends: 4, 8 or 12 bytes, sorted, one of each |
| | the records, B0h each, in the order of the lexemes |
| | the queue, a pointer to each record, the soonest event first |
| | the objects, 88h each, by role |
| | each lexeme: its intervals (14h each), its node (68h), the slots of its operands, its speed (14h) if that is not 1, its weights (0Ch each) |

The player has two rooms of 7000h bytes, +0 and +7000h, and +E104h says which
is in use; a target that is only compared is on the stack. The tree's object
order (+1Ch) points to the player's functor at +E060h. A tree holds one
reference of each interval's clip. A record holds nothing: where it could pin
a clip (+50h) it has none, as the original hands 0x3DD990 an empty resource.

## The start of a record

A record starts with an event of its own (`Events::first`, 0x3B0F70): the
lexeme starts, now. Marks and ends that stand at the very place it starts from
come with that event (0x3B4800, 0x3B42F0, 0x3B4400), its lists a bit each. The
last argument of 0x3B0F70 is the lists whose marks of this moment were heard
already: 0 here, what 0x3A5A00 has found for a lexeme that goes on from the
tree before. Lexemes with a pace of their own start first, then those in step
with one, as far into the interval as that one is, by how long the two are.

## Our hooks inside

None. `lexemes.build` (0x39EC60) and `lexemes.sort` (0x3A1BA0), called at
0x39A222 and 0x39A237, are answered in the crate now: `Mix::lay` writes the
tree's head, `order::sort` the queue. The restored tree still calls both.

## Effects

Calls out, in the original's order: for each interval the number of its clip
(+E000h; the original asks twice, once to sort and once to lay), an object's
role (+E060h), the roles of the two drivers (+E020h, +E040h), then for each
lexeme laid the driver of its weight, if it has one. No allocation in the
original; ours takes its lists from the process's heap and gives them back.
