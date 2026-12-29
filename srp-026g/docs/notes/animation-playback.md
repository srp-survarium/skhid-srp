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
lies on the disk (`animation-resources.md`). The layout of a cooked clip is still this one.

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

## Drawing experiment

Only the render layer at the user's local-bone call in
`portable_interactive_object_core::update_bones_matrices` (0x2FF6F1) may
reuse a pose for **one** frame. Off by default. Keep the world transform,
hands, weapon, feet, event queue, time advancement and damage layer current.
Use the projected height of the player so zoom restores full frequency.
Never reuse the previous pose after a gap, a change of owner or skeleton,
or in a pass whose eligibility cannot be established.


## Staggered render poses

Patch 563 is opt-in with `SKHID_DISTANT_POSES=on`, read once when the
arenas are ready. At `game_world.after_move` (0x1F7C3C) the world has
advanced and player draw jobs have yet to start. The step at EBP+8 is
game::tick's frame time. Pause is at EBP+10h. Take the latest completed
camera from `camera.apply` (0x23DDD0) once for this group of jobs.
`game_world.deactivate` drops the saved poses.

Use A1's `pose.against_parents` entry. Prove the call chain before
treating the animated object as a player. The return must be 0x2FF6F6,
the caller's frame must return to 0x295723 and its caller to 0x2476AD
in mt_draw. Only unscaled render layer 1 qualifies. The other caller
(damage layer 2), single-bone queries, object motion and all clocks
stay at full frequency. Store only matrices actually produced by the
render traversal. Do not copy any of the unused slots. The fresh root
placement, weapon adjustments, hands, feet and conversion to object
space still run on every draw.

A player enters below 1/14 of the screen height and leaves at 1/12.
Use camera depth and the projection's vertical scale. Keep players near
the line of sight at full rate. Never skip more than one consecutive
frame. Take the previous frame's eligible roster, distribute reuse
between even and odd frames and choose by place, independent of job
arrival order. Only reuse a matching life, model, item, skeleton and
bone count, with continuous movement and a frame step of at most 17 ms.
Skip no work on a pause, a gap in visibility or a missing camera.
