# A change of target in the Rust client

Part A5b of `../PLAN-RUST-ENGINE.md`. When game code gives a player another mix, the engine makes a tree of
what is to play (the target), compares it with the one that plays, and where they differ builds a new tree of
both, with a change for every weight and speed that is another. The comparison target is the 0.26g executable
(image base 0x10000, SHA-256 `ac33d9937015c2299bf62cc6b127cb308b48a3475b30fff2ddd65479ae3bf153`). The guide is
the v0.100b source, `mixing_n_ary_tree_transition_tree_constructor.cpp` and `mixing_n_ary_tree_comparer.cpp`.

## Where the game enters

`animation_player::set_target_and_tick` 0x391860 is the one door: EAX the player, three stack arguments (the
expression, the time, the functor that says where an object stands), `ret 0xC`, AL whether another tree plays.
`select_animations` calls it for a player (0x2D975D), and 0x391921 for things of a level that play clips, with
one place for all their objects. It lets the tree go on to the time, sets the target, and when that made
another tree lets it go on to the same time.

| Function | Called from | What it does |
|---|---|---|
| `set_target` 0x391160 | 0x3918B0 | The order below. |
| `n_ary_tree_comparer` 0x39E500, with 0x39C5C0, 0x39C790, 0x39C870, 0x39CBB0, 0x39CCA0, 0x39CF90, 0x39D000, 0x39D220, 0x39D260, 0x39D450, 0x39D540, 0x39D5C0, 0x39D620, 0x39D6B0, 0x39D770, 0x39D810, 0x39DA80, 0x39DB70, 0x39E0A0, 0x39E240, 0x39E310, 0x39E390 | 0x3912E7 | Walks both trees as the builder does. Says whether anything changes (+24h), how many lexemes (+14h) and objects (+18h) the new tree has, and its size in bytes (+1Ch). |
| `n_ary_tree::set_objects_transform` 0x39F6F0 | 0x3913AB | Every object of the playing tree is set where its clips have brought it. |
| `n_ary_tree_transition_tree_constructor` 0x3A5FA0 | 0x391419 | The new tree, into the player's other buffer. |
| `merge_trees` 0x3A5B90, `change_weight_synchronization_group` 0x3A57A0, `merge_weight_synchronization_groups` 0x3A5540, `merge_weight_asynchronous_groups` 0x3A56E0, `remove_weight_synchronization_group` 0x3A3750, `add_weight_synchronization_group` 0x3A3BE0 | each other | Which lexeme stays, comes or goes. |
| `change_animation` 0x3A4D90, `new_weight_driving_animation` 0x3A4CD0 and 0x3A3C30, `add_animation` 0x3A37A0, `remove_animation` 0x3A32C0 | those | One lexeme of the new tree with its operands. |
| `new_animation` 0x3A2CE0, `new_time_scale` 0x3A28D0, `add_animation_node` 0x3A2790 | those | Its node, the speed of one that leads others, what its record starts from. |
| `add_operands` 0x3A4840, `computed_operands_count` 0x3A4B30 | 0x3A4D63, 0x3A5415 | Speed and weights of a lexeme of both trees. |
| `new_time_scale_transition` 0x3A4020, 0x3A41C0, 0x3A4330, `new_weight_transition` 0x3A31C0, 0x3A4490, 0x3A4580, 0x3A46E0, node 0x3A2750 | those | One change. |
| `n_ary_tree_node_cloner` 0x3B3C60 (the blends), 0x3B3D30 (one of them), 0x3B3D80, 0x3B3E00, 0x3B3EA0, 0x3B3F00, 0x3B3FD0, 0x3B4070, 0x3B4110 | all of those | Copies of operands. |
| 0x3A5A00, 0x3A5820 | 0x3A5E85 | Which marks of this very moment the old tree has told already. |

The conversion of the expression stays the game's until part A5a is Rust: the converter's constructor 0x397EC0,
`create_tree` 0x399410 and its end 0x398030. So does what writes a lexeme's record from its start, 0x3B0F70
(with 0x3B1740).

No hook of ours was inside any of the functions above. They called Rust at `lexemes.build`, `lexemes.sort`,
`lexemes.compare`, `lexemes.set` and `pose.stands`, which other native code still does, and at `lexemes.ends` 0x3A1830
and `lexemes.tell` 0x3A0FE0, which nothing else called: those two hooks went with this part.

## In what order

1. The converter reads the expression (0x391194). Its target tree goes to memory of its own; for a player
   without a tree straight into the next buffer, and that is all: each object is asked for its place, the tree
   plays (0x3911F3 to 0x3912B9).
2. The comparer. When nothing changes the target is let go and the answer is no (0x391307).
3. The playing tree's objects are set where they stand: what the clips move counts from here on (0x3913AB).
4. The new tree is built (0x391419).
5. The lexemes that are not in the new tree are ended for those who listen (0x3914DA), with the old tree.
6. The player's tree is the new one; the old one is let go (0x391523).
7. Who listens hears it, one level deeper in the player's count of dispatches, and the outermost dispatch
   compacts the subscriptions (0x391545). A listener may set another target.

## The buffer

A player has two buffers of 7000h bytes at +0 and +7000h; +E104h says which one is used, and the next tree goes
to the other. Everything of a tree lies in one block, in this order:

| At | What |
|---|---|
| +0 | B19B00B5h while the tree lives, FFBDDDDDh after |
| +4 | the bytes the comparer counted, and 7Ch: how much a copy of the tree takes (0x392441) |
| +8 | `n_ary_tree`, 34h bytes |
| +3Ch | a pointer to each blend, then the blends: 4 bytes one at once, 8 an even one, 0Ch a soft one |
| | the records, B0h each |
| | the event queue, 4 each |
| | the objects, 88h each |
| | lexeme by lexeme: a new speed for one that leads others, its intervals (14h each), its node (68h), its operands (4 each), then what those are |

Until its record is written, the record's first 18h bytes hold what it is to start from (`animation_state_params`):
the record it goes on from, interval, seconds, the clip's length it has gone past, weight, events. What is not
written keeps what the buffer had: the objects' second matrix, two bytes of a node, parts of a record's movement.

An operand is written with the slot of a change first, then what it is copied from, then what is new. Three are
otherwise and kept so: a change from 1 to the target's own weight or speed copies the target first (0x3A46E0,
0x3A4330), and the change of a whole lexeme (0x3A5303) and of one that leads others (0x3A2C0E) comes after its ends.

## The rules

Lexemes are paired by weight group, in both trees' weight order. A group of one tree only goes or comes whole.
In a group of both, the target's first lexeme leads (0x3A57A0), paired with the first of the old group that is
the same but for its override; the rest is paired in order (0x39C5F0 without leaders, with overrides). Lexemes
without a group are paired by the full comparison.

| | |
|---|---|
| Comes | In a new weight from nought to its own over the leader's blend in, or its own. At once when that has no length. |
| Goes | From all its weights multiplied to nought, over the leader's blend (out when the leader goes too, else in) or its own blend out. One that has no length is not in the new tree. One that goes already is copied, unless its group has a new leader. |
| Stays | Weight by weight, both lists in order: equal ones are copied; the target's in-blend against the target weight's decides whether the two are one change, the old one goes to 1 or the new one comes from 1. |
| Comes back, or its leader is new while its weights change | All its weights to all of the target's in one change (0x3A4DCE); copied as they are when they go to the same already. |
| Speed | The same rules with 1 for none. One that leads a time group instead takes the old leader's place in its interval and its speed, stretched by how much longer its interval is, and changes to its own (0x3A28D0). |
| Place | The old one's interval and seconds; the target's where it overrides or the old one stands at its end. |

### What playback relies on

Each was checked against the executable. The check of playback names them as its rules 1 to 4.

1. **What a change goes to is steady: right.** A copy of the target's weight or speed, a new 0 or 1, or all the
   target's weights multiplied where it has several (0x3A5236). The converter makes no changes in a target.
2. **A blend of no length makes no change: right.** 0x3A31C0, 0x3A4020, 0x3A41C0, 0x3A4330, 0x3A4490, 0x3A4580,
   0x3A46E0, 0x3A4F38 and 0x3A2B1D each write the target's value instead. A change is over before the tree's
   time in no new tree, because the tree goes on to that time first (0x39189F).
3. **Joined weights are products of what a lexeme had: right.** They stand where a change comes from (0x3A35B1,
   0x3A5154), and may hold changes themselves; or where one goes to, and are steady.
4. **A group is taken out whole: true of a weight group only.** `remove_weight_synchronization_group` takes out
   lexemes that share their weight, over one blend. Those in step in time are another group
   (`time_synchronization_group_id`), which spans two weight groups in nearly every recorded tree. What holds
   for them is this. While the target has any lexeme of the time group, its leader is the target's. When it has
   none, the old leader leads on while it goes, over its own weight group's blend. With a shorter one than a
   follower's it ends first, and the follower is left with a leader that is gone. Every recorded time group
   whose lexemes go over some time has one length for all of them, so no recorded leader ends first.

## Faults of the original kept

- A target that takes away a speed whose blend has no length is not seen as a change (0x39D579): the old speed
  plays on until something else changes. The same for a weight taken away while the target comes at once (0x39DA07).
- A lexeme that leads a time group and has a speed over a blend gets a new change at every target, to the speed
  it goes to already (0x3A2AD2): recorded speeds are up to six changes deep.
- The lexeme paired with a group's leader by 0x39C4A0, which leaves the override out, stays among the rest when
  only the override differs (0x3A559B), and goes as well.
