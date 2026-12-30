# Animation playback in the Rust client

## A2 boundary

The comparison target is the 0.26g x86 executable at image base 0x10000,
SHA-256 `ac33d9937015c2299bf62cc6b127cb308b48a3475b30fff2ddd65479ae3bf153`.
A1 is the pose evaluator on branch commit `77ac591dd6`. Root motion, event
times and the pose read by hit tests are close-exact. Compare all used
floats by bits, including signed zeros. Check callbacks in order. The
optional drawing policy below has a separate visual contract.

| Entry or helper | Calls and ownership |
|---|---|
| `n_ary_tree::tick` 0x3A19F0 | `animation_player::tick` 0x39180F holds a tree reference and owns the callback depth. Replace at entry with `lexemes.tick`, returning AL through the native `ret 16`. |
| `set_object_transform` 0x39F690 | Called from 0x39197E, 0x39F72C, 0x3A1AE6 and the player's rotation path. `lexemes.set` replaces it through `ret 8`. The per-node reset 0x39F450 also sets the initial movement origin during tree construction. |
| `get_object_transform` 0x39F360 | Keep A1's `pose.stands` for callers in rotation, walking, physics, restore, 0x3919B4, 0x39F71D and the tick. 0x39F390 checks the record **pointer**, including the non-null empty array. 0x3B2D20 walks consecutive records in pose order. A pose query needs neither a playback list nor node back-pointers. |
| Time and motion | 0x3A0230 visits synchronization groups (0x3A0190), advancing steady records at 0x3A00C0 or integrating at 0x39FD70, 0x39FD00 and 0x39F860. 0x39FFD0 also serves link resolution. The integration step of 10 ms belongs to the mixer and is independent of the match tick. |
| Events | 0x3A0260 marks objects. 0x3A0DF0 and 0x3A0360 process starts, take the moving objects' transforms, process the other changes and reset their origins. 0x3A1690 collects notifications, 0x3A1E40 and 0x3A02D0 remove finished nodes, 0x3A0F00 advances the queue, then callbacks run. A stop request is latched for the caller. |
| Expressions | 0x397960, 0x3B0B00–0x3B0F70, 0x3B1300–0x3B1571, 0x3B3820–0x3B3B15 evaluate blends, weights, speeds and clip time. 0x3A15D0 computes the speed reported to a listener. 0x3B17E0, 0x3B42F0–0x3B4C80 and 0x3B6960–0x3B7002 select, locate and time the next event. Constructors, transition code and restore also use some of these helpers. Only unreachable code can be retired. |
| `n_ary_tree::n_ary_tree` at 0x39EC60 | Tree storage in ESI, count in EAX, records in ECX, eight stack arguments. Called at 0x39A222 (conversion), 0x3A6110 (transition) and 0x3A9F70 (restore). Set the initial ownership and order, reset only records with a pending weight start (0x80) through the same root sampler as playback. Return the tree in EAX through the original `ret 32`. The caller takes the first reference. |
| Movement origins at 0x39F450 | With construction, object reset and event processing replaced, every call to 0x3B3180 and 0x3B3340 is retired. Remove patch 136's old knot assembly. A1 and A2 share the Rust channel sampler. Record offsets, clock and resource layout stay the same on restore. |
| Forget an object at 0x3A1BF0 | Only 0x391A03, retiring an active item, passes the tree and a pointer to its object id. It holds a reference until the call returns through `ret 8`. Use the same removal as 0x3A1E40. Relink both orders, release the departing intervals, move live B0h-byte records with their pins, rebuild the queue and drop holders nobody uses. |
| Event order at 0x3A1BA0 | Restore at 0x395C4C, first mix at 0x39A237 and transition at 0x3A6128 pass the range of state pointers in ESI and EAX and the object order on the stack. The caller pops. This replaces the initial sort (0x3A2190, 0x3A2220). Removal also sorts and 0x3A2290 reinserts after advancing. 0x3B1880 compares unsigned times, nodes, event bits (0x3B1720), then node addresses. |
| Node comparison at 0x39C5F0 | The comparer in ECX and two nodes on the stack, result in EAX through the last `ret 8`. Used by the tree comparer, transition, node sorts and the event queue. The flags at +4 and +5 select weight drivers and overrides. Compare weight and time groups, leader, playback, object rank (0x10E2A0 or key), parts, driver, unique id, notifications, movement, intervals (0x39C4F0) and override. A provisional node need not have a record. Object rank belongs to the player. |

The new entry hooks have no prior interior patch to chain. The tree
stays in engine memory. The native builder, transition and snapshot paths
share the same layout. The adapter uses `fields_026g.tsv` for the two node
lists (+4, +8), records (+10h), event queue (+14h), holders (+18h), object
order (+1Ch), counts (+20h, +24h) and clock (+2Ch). Each B0h-byte record
holds the prior and accumulated motion, pin, interval, time, weight, flags
and pending clip and weight events. Node links, interval resources,
expression slots, drivers and listeners must stay valid for their use.
Never carry a borrowed clip across a callback. Notifications retain a
resource reference through removal and listener dispatch. The caller
releases its tree reference and compacts callbacks on outermost return.

### Listener dispatch and interrupted clips

| Entry | Contract |
|---|---|
| 0x3A0FE0 through 0x3A15C3 | The tick (0x3A17FB) and a change of target (0x391561) send the events of one moment. EAX is the first event, the stack supplies the address of the channel head, time and the address of the clean flag. AL returns the accumulated interrupt bit. Caller pops. |
| 0x39EBD0 | Only called while dispatching. Each 28h-byte callback parameter block holds its own clip reference, object, id, channel name, time, three floats, domain byte, interval, user flag, continue and interrupt. The listener receives the original channel name pointer. Invoke the tagged manager's second entry with the member buffer and this block through the shared Boost call at 0x10E2A0. |
| 0x3A1830 through 0x3A19E3 | A new target at 0x3914DA supplies the old tree in ECX, then the time, order, replacement, scratch buffer and channels. 0x39C4A0 searches the new tree with both comparison flags off. Emit a 24h-byte record only for a missing node with an interested channel 3 listener. The old player retains the tree during the search. Return the list in EAX. The caller releases its references after dispatch. |
| 0x3A15D0 | Report the speed in a notification. Both scheduled and interrupted events use it. 0x3A86C0 finds a mark list by its case-sensitive label and still has other native callers. |

The old source lacks the gate at 0x3A11A4. When a completion listener clears
the continue byte, skip the named marks of that event only. The interrupt
byte latches independently. Run every matching handler in list order.
A handler can disable itself or another handler, or register a new one.
Read the next link after it returns. Only the outermost player dispatch
can compact the buffer. A named mark keeps a resource pin for that pass.
The nearest key wraps with the clip duration in frames and ties go to the
earlier mark. Unlike event scheduling, dispatch reads the actual kind byte
even for named lists. These entries have no earlier hooks inside.

Since part A5b (`animation-transition.md`) nothing native calls 0x3A0FE0, 0x3A1830 or the node comparison 0x39C5F0,
and they have no hook any more.

### Player ownership and clocks

At 0x3917D0 the animation player in ESI takes one time in milliseconds
on the stack and returns the interrupt bit in AL through 0x39185D. Its
callers include player simulation, the draw of a dead player (patch 196
guards a missing tree), render objects at 0x292795, and both sides of
a target change at 0x39189F and 0x3918BC. It owns the following state.

| Entry or field | Contract |
|---|---|
| 0x392300 and 0x392370 | A query in ECX, result in EAX. Read the next event (+14h, first record +A0h) or tree time (+2Ch). Both return 0 without a tree. An allocated empty tree returns FFFFFFFFh for next event. Neither query calls out. |
| 0x3915F0 | Only from 0x3917E0. The unsigned deadline is the tree time plus the player's own gap at +EB18h. At or past it, only for nonempty trees outside dispatch (0x3923C0), shift origins and pending times by the elapsed milliseconds. This holds playback through a long absence. It differs from skipping a render sample. Omit the stock diagnostic log on this path. |
| 0x3A6CB0 | Node and elapsed time on the stack, caller pops. Also used by clone at 0x3A6D89 and the existing pause path. Visitor A245ECh shifts steady speed (+10h, 0x3A6C40), both transition kinds and their children (0x3A6C80), and visits each input of a compound weight (0x3A6C50). Steady weights have no clock. Add to +80h, +90h, +A0h only where the corresponding flag word four bytes later is nonzero. |
| +E100h, +E108h, +E114h, +E116h | Current tree, list head, dispatch depth and clean flag. Hold one extra tree reference across all callbacks. A callback can change the player's current tree. Release the original before decrementing the depth, compact only on outermost return and only when dirty. Our unsubscribe and tick compact by a call inside the port; only a change of target still enters at 0x391E10. |
| 0x3919E0 | Forget an active object from the player in EAX, using EDX as its key. A temporary reference protects the tree during removal. |
| 0x391BE0 | Reset on spawn. Detach the tree, release the player reference, destroy the subscription list (0x391DB0), then reset its head, buffer cursor and capacity. |
| 0x39ED10 | Release a tree's contents on its last reference. The caller owns the block. The animation player marks it free at -8. A saved tree in a clone buffer has a different owner. Do not mark the clone's preceding bytes. |
| 0x3B3B40 and 0x3B3BC0 | All expression nodes and interpolators are in-place. Their non-deleting destructors have no resources (0x340E60 with argument 0). Release the two interval resources in +4, +0 order, clear both list heads and release pins of the remaining records in mix order. No record has a pin by then: only a question for a pose fills it (0x3B1A1A) and it empties it before it answers (0x3B1AF7). |

Check references during calls, after removal and after teardown. Cover a
missing tree separately on the Rust player. The native tick would read
a null tree at 0x3A19F9. Keep the tree-only comparison entries for direct
tests of mixer state without a player.

### Subscription buffer

The owner is the same player, on the same thread. No callback pointer
escapes the active dispatch. The buffer starts at +E118h and has A00h
bytes. Keep the four-byte cursor, wire-compatible records and name
alignment, including the bytes after the NUL and the untouched padding.

| Entry | Contract |
|---|---|
| 0x391C40 through 0x391D9F | ESI player, five stack arguments, callee pops. Append to the first channel matching the name, or append a new channel and name. Each 38h-byte listener copies the delegate at +0, holds the optional resource in +20h, and takes the object filter at +24h, subscriber key at +2Ch, domain FFh and enabled byte 1 (0x390DC0). Reserve the whole record before publishing it. A full buffer rejects a new subscription without a partial write. |
| 0x3921A0 through 0x3922F0 | EAX name, player and subscriber on the stack, callee pops. Disable the first matching subscriber, move its callback to temporary storage and clear it. A known channel outside a dispatch causes compaction even if no subscriber matched. A missing channel does nothing. |
| 0x391DB0 through 0x391E07 | EAX list head. Release resources in channel and subscription order and clear each delegate. Deserialization and reset own the list. |
| 0x391E10 through 0x392193 | One player on the stack, callee pops: a `splice`, entered by the game only from a change of target (0x391586), where nothing lives in a volatile register. Takes over patch 408's compact_callbacks entry. Retain enabled listeners in channel order, omit empty channels and preserve record padding. A kept reference can transfer directly for a trivially copied functor. A managed functor must go through its manager for each clone and destroy, including the temporary list. Rebuild the cursor from the live lists even if its old value is stale. |
| Delegate operations | Use the engine's common Boost copy (0x28F040), move (0x1EE910) and clear (0x11140). The registered function can have a tagged manager and 24 inline bytes or a nontrivial manager. Its manager sees operations 0, 1 and 2, respectively. |

Two rules of the buffer make the compaction cheap. A channel's name is
followed by its first listener, always: both writers put them there
together, and a channel whose first listener is gone is written anew with
the next one. So the distance between the two is the name's length in
words. And nothing but the list is in the buffer: records leave it only in
a compaction. So the channels whose listeners are all enabled and one after
the other from the buffer's start stay as they are, the first other one is
right where they end, and every record still to be moved is after that. Only
this rest is copied aside, once, and written again from the copy. A list
with a managed functor makes the original's round trip instead.

Check against the actual player functions and the independent Unicorn
cases for weapon activation. Compare the full buffer, adjacent memory,
references, destruction order, manager operations and bound data. Stack
positions are local to the implementation. Match temporary buffers by
the live object, retaining exact addresses for non-stack arguments.

## A3 boundary

Since part A8 the whole cook is Rust, the calls below are inside of it, and the file is read as it
lies on the disk (`animation-resources.md`). The layout below is the original's: ours is another
since 2026-12-29 (there, "What a cooked clip is"), with the same knots and cubics in it.

A cook runs on a resource thread. It calculates the allocation at 0x3AACF5
and fills the same allocation at 0x3AAD55. The 0.26g contract covers all
nine channels, signed zero, repeated knots, the final knot, relative
offsets and space left for events. This cook writes directly into the
engine buffer. It must not allocate a second rig.

| Entry or helper | Calls and ownership |
|---|---|
| `computed_size` 0x3B50D0 | One raw clip on the stack, caller pops. Return EAX through 0x3B5193. Count 20 bytes per knot including the final one, 144 per bone, 44 per list of marks plus 5 per mark, and the 28 byte header. |
| `create_in_place` 0x3B4F40 through 0x3B50C8 | ESI holds the result and the first stack argument the raw clip. Return ESI in EAX through the native `ret 4`. Its only caller at 0x3AAD55 pins the destination. The source holds its config at +108h throughout the call. |
| Names at 0x3B7090 | Read the config's `bones_names` array through the existing config adapter. Each name has 63 bytes plus NUL, its CRC-32 and original track number. Sort on unsigned CRC then name bytes (0x3B73B0 and 0x3B74E0). Use the final table as workspace. |
| Marks at 0x3A8620 and 0x3A84A0 | Each source list stores times then kinds then a NUL-terminated name. Each 44-byte cooked list has a name of at most 31 bytes, a count, a byte offset from the count to the kinds followed by times, and a type. The packed times can be unaligned, including the last float in a clip. |
| `bone_animation::create_in_place` 0x3B3200 | A single caller at 0x3B5044. This in turn calls 0x3B3250 for the channels and 0x3B3050 to count knots. 0x3B33B0 converts one span. 0x3B3050 is used again at 0x3B5057 and in the size calculation. Retire only after replacing both callers. |

The native writer copies unspecified bytes after bone names from a temporary
stack table, and leaves each spare cubic and the end of each label untouched.
Zero this padding so the complete byte slice of a cooked resource is
initialized. Compare the two cooks on every defined byte, the returned size
and address, source and guards. Check zero padding separately. The installed
set has one unique name per track and a kind per mark throughout.

## Less work for far players (patch 563)

Off. `SKHID_DISTANT_POSES` is read once when the arenas are ready: `off` (or not there), `1`, `2` or `3` (also `on`), the most
that may be left out. The rules are `crates/animation/src/detail.rs`, without an address; `pose_rates.rs` tells them what the
game has and puts their answer where the game wants it.

| Level | From (part of the screen's height) | Back at | What is mixed | Bones mixed a frame, of the player's 69 |
|---|---|---|---|---|
| 0 | | | every bone, every frame | 39 |
| 1 | under 1/8 (11 m without a scope) | 1/7 | all but the small bones | 34 |
| 2 | under 1/14 (20 m) | 1/12 | those on every other frame | 17 |
| 3 | under 1/60 (85 m) | 1/50 | those on every fourth | 8.5 |

The bones are of a player whose fingers are around a gun: those 30 are mixed for nobody, whole or not (`animation-ik.md`, "Whose the
fingers are"). A hand whose fingers do as the clips say, as in a reload, has 15 more, at levels 2 and 3 a half and a quarter of
that. With nothing in hand that has places for fingers level 0 mixes all 69.

**Who.** Everybody but this game's own player, whoever its camera follows, the dead (patch 76 gives their bones) and a body of
no match. Never whoever is near the aim: within 2 m of the line of sight or within 3 degrees of it, whichever is more, and a
quarter more than that to begin with. Level 3 takes frames of 20 ms at the most and level 2 of 40 ms, so 80 ms lie between two
mixes at the most. A pause, a longer frame, a frame without a camera or one they were not drawn on, another life, item, model or
skeleton, or a leap of their clips' clock: their next pose is whole, and what was kept is not used again. So is the first one
after they were posed whole.

**The small bones** are told by name: a finger's joint (`Left` or `Right`, `Thumb`, `Index`, `Middle`, `Ring` or `Pinky`, 1 to
3), a toe, an eye, `Jaw`. In `scavengers_01.skeleton`, the only human one, they are 30 + 2 + 2 + 1 = 35 of 69, and nothing hangs
on one but the finger's next joint. They keep the matrix against their parent that they had on the body's first frame at any
level, so they go where the hand, the foot and the head go. The fingers of who holds a gun are never held.

**What a frame shows.** Showing the last pose again on the frames between makes the limbs stand and leap. A body is shown late
instead, by one frame at level 2 and by three at level 3: what is shown is then always between two poses that are there. On the
frame of a mix at level 2 that is the pose half-way between the last two, on the next one the last. The moment shown is the time
of the frame that many before, to the millisecond, so uneven frames do not make uneven steps: each frame shows the step the one
before it made. Places are mixed in a straight line, turns as the sum of the two on the short side, made one long. On the way
to a level a body becomes later by an eighth of a frame a frame (7/8 of its speed for 8 frames, for 24 at level 3), and is mixed
on each of them where it must. A body that is to be whole again is so at once: one step as long as two, or as four.

**Which frame.** A body is mixed when what is to be shown lies after its newest pose. That alone makes every second or fourth
frame; who shares a frame is put right at the frame's begin: when the next frame would mix more than its share of the bodies
that are at a level, those over it, by place, are mixed now. So no frame mixes more than half of the bodies at level 2, rounded
up, and a quarter of those at level 3, whatever places they have and whatever order their draws come in.

**What is of this frame at every level.** Where the body stands, the gun's own bones, the turn of the Weapon bone, the hands'
and the feet's solvers, the finger corrector, the joining of the bones, the events, the clock, and all a bullet hits: those
questions (reader 2, 0x391A20) are never touched. The Weapon bone itself is one of the body's bones and as late as the hands
that hold it, so the gun stays in them.

**Where it is told.** `player_draw.pose` (0x247655) and `player_draw.posed` (0x2476AD) stand before and after mt_draw's one call
for the bones of the body and of what it holds, with no branch between them. The first makes the frame's one decision about the
body and marks the thread with it; `pose.of_a_holder` (what is held asks, 0x2FF6E0) or `pose.against_parents` (empty hands), on the
same thread, takes the question of reader 1 for this very player and skeleton for the body's picture; the second takes the mark
off and keeps what was posed. The camera is
`camera.apply`'s newest, the frame's length `game_world.after_move`'s; `game_world.deactivate` drops everything.

**The experiment before it did nothing in a match.** It knew the draw by three return addresses, the last of them 0x2476AD of
the caller of 0x2956E0; but a gun's bones are asked for through `weapon_core::compute_bones_matrices` (0x2E2F50), so that
address is 0x2E2FC2. It also left out whoever had a pending item (+12Ch), which is the held one while nothing is changed:
everybody. Its check had made up a stack and a player that fitted.

**The finger corrector and the hands' solver (part A7)** run on every frame at every level. Which joints of a body are the gun's
on a frame goes into its pose (`detail::Fingers`): they are left out, and what is not is mixed with the body.

**A setting.** `MOST` in `pose_rates.rs` is all there is to set, at any time: a frame takes it as it is when it begins. The
place for it is a row beside Distance detail (`docs/notes/graphics-options.md`), kept and told as the hud's options are
(`hud_options.rs`).

**Proof.** `cargo test -p animation detail`: levels and their edges, uneven frames, 1 to 16 players on even places in any
order, all that makes a body begin anew, fingers that leave the gun and come back. `check_pose_rates_026g.py`: eleven players
through mt_draw's own code in the original and in the built exe, off and at each level, each matrix against the original's (a
drawn bone's to 1e-5, which patch 560 allows it; what a bullet hits to the bit) or against the rule, which it has a second time.
Six of them hold a gun and are asked for by all of `update_bones_matrices`, their hands and fingers put on it: a finger at one of
the gun's sets has the original's bits at every level. Not seen in the game.
