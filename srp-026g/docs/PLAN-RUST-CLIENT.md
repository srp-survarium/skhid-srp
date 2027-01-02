# Rust client transition

Replace the 0.26g client's internals one complete responsibility at a time,
keeping the game playable. The first finish line is Rust-owned match networking,
synchronization, input history and rollback coordination, with native world
simulation behind an explicit adapter. Then replace login/lobby and the remaining
engine. The owner's one-month target is an ambition, not a measured estimate.

This is the canonical plan approved on 2026-11-03. Read
[RUST-CLIENT-WORK.md](RUST-CLIENT-WORK.md) before starting a session. Update both
documents when a gate passes or a decision changes. Do not infer completion from
code existing: distinguish implemented, host-tested, native-tested, played and
released. No release is authorized by this plan.

## Decisions and evidence

- [Physics and collision](PLAN-RUST-ENGINE.md#physics-and-collision-in-5104)
  are one release candidate in #5104. Rust owns the match queries, the
  controller and the physics tick. Walker records still use 67 bytes.
  Impacts change the simulation, with the same pending replay boundary as
  #5102 and #5103. The [test log](RUST-CLIENT-WORK.md#physics-and-collision-in-5104)
  covers native checks, private matches and delayed-input replay. A sideways
  slide off a ledge keeps the old map walker's slope for bot routes.
  The owner's playtest is still open. The candidate is off main and unreleased.

- [Lighting High](notes/renderer-026g.md#opaque-screen-space-reflections-high-patch-440)
  uses the material's specular strength for local highlights in both
  reflection modes. The standard trace uses the current projection and
  its filter uses the surface normal. Native bindings and software D3D11
  checks passed. In-game verification remains open.

- The [model mirror](notes/performance-026g.md#model-movement) owns the
  render thread's dense slot index and pending movement bits. Native tree
  methods still own object lifetimes. Particle lists and animation tracks
  are borrowed only for the current tick or bone. The simulation and
  networking ownership boundaries are unchanged.
  The [combined checks](RUST-CLIENT-WORK.md#2026-12-29--client-performance-and-map-points)
  also cover the [map points](notes/collision-view.md#fixed-locations)
  in PIN rooms and replays.
- The [range desk](notes/shooting-range-desk.md) owns a local, unregistered
  preview. After Take, input returns to play while the preview finishes.
  The ordered host decision transfers the prepared gun to the pickup code.
  An ordinary primary pickup clears the desk choice and preserves the build
  list. The serialized world layout is unchanged. Both views use the
  lobby camera's movement method, a common rotation and fitted balance point.
  The range keeps models across part changes. Local sessions exercised the
  handoff, lobby list, target drops and incremental fittings. The final input
  changes and taking a target's gun are covered by native tests. [Range preparation](notes/shooting-range.md#8a-the-local-host-srp_offline-range)
  is shared by the Windows host and a background launch after PLAY.
  These changes have no player release yet.

- [Physics reference lifetime](notes/client_patch.md#3154-physics-reference-lifetime)
  stays in the native constructor. Patch 415 keeps the allocator with the
  reference so a sensor can release it after its object has gone. Unicorn
  reproduced the revision 106 Sponge exit fault and verified both release
  orders. In-game verification and release remain open.

- [Sponge](notes/sponge.md) can enter its two unarmed container states in
  the London garage. The shared reader uses the number of containers in
  the *owning* anomaly. Keeper's hidden copies remain ineligible, even on a
  map with regular Sponge deposits. No new fields, record version or native
  action code for London. Host tests passed on the feature branch.
  Local match `0x3892d66e` recorded the
  first Sponge emerging, then entering inventory and making a cloud.
  At 259.70 s a Sponge and an Onyx were ready together in separate sites.
  See the [work log](RUST-CLIENT-WORK.md) for the limits of this evidence.
  The combined build with Sponge II remains untested and unreleased.

- [Duplet](notes/weapon_fire.md#duplet) uses the second fire mode of
  the TOZ-34, TOZ-66 and MP-27M. Patch 417 puts both shells on one
  animation event. A real pair gets two muzzle effects, a layered
  report and both hammers on the TOZ-66. The native shot and clip-end
  logic and the world format stay the same. The native and HUD checks
  passed and the owner approved the local playtest. See the
  [work log](RUST-CLIENT-WORK.md) for evidence and release status.

- [Weapon parts](notes/weapon-parts.md) use the existing attachment requests
  and a stable weapon ID (#4190). The game reads the selected parts from
  regular modification rows following the earned rolls. The native config
  builder selects the PPSh drum and paired AK-74 reload clips. Patch 205
  applies the magazine multiplier after the reload bonus. The workbench,
  pickup and reload fixtures passed under Unicorn. See the [work log](RUST-CLIENT-WORK.md)
  for data and account tests. In-game verification and release remain open.

- [Sense of Nature](notes/artefact-skills.md#sense-of-nature-503) keeps recent
  births through the first asynchronous sound load. The skill's distant sound
  now fades over the final metre of its 75 m range (#4204). Mono recordings
  let the native point mixer pan over its full range as the player turns
  (#4218). The native check reaches the XAudio2 output matrix. Listening
  in game and release remain open.

- [Gifts of Nature](notes/artefact-skills.md#gifts-of-nature-514) now flashes
  every eight seconds of match time (#4205). This client presentation change
  passed the patch crate and localization checks. In-game timing and release
  are pending. See the [work log](RUST-CLIENT-WORK.md).

- [Faction Wars](notes/faction-wars.md) uses the existing Blackout hooks for
  matches and replays. The server supplies Attack and Support kits in ordinary
  player and bot profiles. The Rust client reads the interface policy from
  options tag 2. The native and movie harnesses passed. The local wiki
  shows the same 19 draws as the server. A client was launched locally.
  A completed playthrough and release remain unconfirmed.

- The [AK-74 paired reload](notes/weapons-stk2.md) keeps the next turn per
  slot alongside sight selection, then on the drop and pending pickup.
  The hand track identifies a reload already in progress. The two clients
  and server use the same record decoders. The model shows the active
  magazine through the switch to a new owner. The spare moves across the
  model, with the same local translation in the clip and drawn pose.
  Both readers preserve which spare is empty. The native reserve stack
  accounts for rounds left in the first magazine. A final partial pair
  exchanges its two counts at the seat. The saved starting side lets the
  end event skip a second exchange, including across world restoration.
  All sixteen configurations use the same four attachment slots. The stock
  is cosmetic. Equipment-level ammo selection stays with patch 397 on main.
  See the [work log](RUST-CLIENT-WORK.md) for native and corpus results.

- The full [Pilgrim set](notes/artefacts.md#pilgrim-set) uses the existing
  packed bonus in kit modifier 37. The holder scales remaining power by
  1.15 for effects and quick slots. Onyx now reduces damage and piercing by
  65% at ordinary full power. Revision 100 shipped these changes. The quick
  slot's one number (PR #4161, display only, unreleased) is the power its
  effects have; a restoring copy's climbs from it to the next use's power,
  reaching it as the use returns. Ship the exe; the HUD movie is unchanged.

- Next Medkit selects the first ready type only on key down. Unicorn
  checked the first type becoming busy before hold and release, then a
  second press selecting the next type.

- Page Down cycles to the previous pattern on the currently selected
  sight. Page Up retains its existing action ID. The editor shows both
  bindings and the match sends no new input bits.

- [Reticles](notes/reticle-choice.md) use distinct model instances for
  the lobby, warmup orbit and first person. Both local views resolve the
  same fitted copies. Unicorn exercised two returns to the same lobby with
  both scenes alive. Live orbit and disconnect testing and release remain open.

- [Offline sign-in](notes/offline-mode.md) requires the game process marker
  and the offline server endpoint. The game rejects unregistered switches.
  Unicorn checked key selection and Wine reached the local lobby.

- The lobby and server apply [Tank Pocket and Tank Depth](notes/technical-skills.md#tank-pocket-and-tank-depth-413-414)
  using the worn tank's item level. The shared Rust calculation preserves learned
  ranks across equipment changes. The kit and world formats are unchanged.

- A [ragdoll hit](notes/corpse-shot-dark.md) uses the match ID, victim's place and spawn
  time to select the same voice on each client and in replays. Playback stays local to the
  drawn body. The notice and simulation are unchanged.

- 2026-12-16, [automatic ammo in the lobby](notes/equipment-levels.md#changing-levels-with-ammo)
  (patch 397). The equip action ranks compatible stacks by the active
  kit's level after the move. Unicorn exercised both slots. Local only,
  awaiting a visual check in the lobby.

- 2026-12-16, [scope reticles](notes/reticle-choice.md) (#2760, patch 396).
  The local follow-up restores the shared pixel constant after drawing a
  custom pattern. Unicorn verified colour isolation. The red lobby glass
  reported on revision 99 still needs visual confirmation.
  A second local fix uses the inventory weapon to find the fitted scope
  when a skin replaces the model. Unicorn covered two painted weapons
  sharing one scope across slots and kits. In-game verification is pending.
  The local build also requests the full reticle atlas on first use.
  The DDS check confirmed the change in initial resolution. Check the
  sharpness of the first pattern in a running match.
  Rust owns the ordered lobby table, validation, in-match key handling and rendering.
  The item editor uses the weapon workbench's camera, framing, wheel, drag and
  rotation code. The slider previews brightness locally and saves on release.
  Three rebindable actions cycle pattern, size and colour. Two more raise and
  lower brightness by one within 0–10. The editor previews shop offers
  by model and saves by confirmed inventory ID. The workbench uses the complete
  model for rotation. The preview and the lobby character use the saved marks.
  A copy's match edits survive respawns and kit switches until match exit.
  The two first-person marks follow the visible models at the hip as well
  as in the raised view. Only the selected sight accepts edits. Unicorn
  covered lowering the view and changing the side mark before raising it.
  The owner saw broken white lines in motion on the new atlas.
  The late draw on the resolved buffer gave an empty sight. The restored
  scene draw showed the mark again, with a trail and a square yellow dot.
  Patch 386 now projects each drawn mark for `temporal-aa@19`. The dot has
  a dedicated tile in `weapon-modules@59`. Both changes await in-game review.
  The ordered lobby link shares live designs by roster place and acquisition.
  A pickup inherits both marks from the last holder. Teammate marks use
  separate world models. The host checks cover the relay and a second drop.
  Multiplayer visuals still need an in-game check.
  The active sight is separate. Patch 206 requests a normal switch once on a
  same-kit respawn and forgets the preference on kit change or match exit.
  Host and executable tests cover local input and both renderer paths.
  Match simulation and world data are unchanged.
  Unreleased. See [the work log](RUST-CLIENT-WORK.md) for evidence and coverage limits.

- First-person marks, both stock and customizable, use the foreground
  renderer once after bloom or before the plain copy (patch 386). Only
  the marks use a foreground projection without temporal sample offsets.
  The [work log](RUST-CLIENT-WORK.md) records the checks and their limits.

- An Arms Race client's first snapshot can name a gun held by a prepared kit
  before the world activates its place. The native load results for the
  December 4 live match are in the [work log](RUST-CLIENT-WORK.md).

- Arms Race now uses the match's animation registry for precooked ladder weapons. The
  December 4 [work log](RUST-CLIENT-WORK.md) records the crash reproduction and local tests.

- Freeze Tag now resumes a frozen animation at the thaw tick across rollback
  and snapshot load. The native lifecycle regression and the recorded split
  are documented in the December 2 [work log](RUST-CLIENT-WORK.md).

- The 32-bit startup region filler now probes the upper reservation boundary.
  Wine 11.23 played five complete server recordings across two maps with the
  standard pools in a local client build. [Startup memory](notes/startup_memory.md) and the work
  log record the test scope.

- The standalone observer-turn change puts recent signed yaw in the player
  snapshot. The 225 ms history covers eased turns and earlier bullet crossings.
  The Rust client uses it for third-person draw, damage bones and
  bullet crossings on the existing simulation clock. Build and play evidence
  is in the December 1 [work log](RUST-CLIENT-WORK.md).

- The owner accepted the standing turns on the 20 Hz match clock. Evaluate the
  visible pose at draw time and test the hit pose at the bullet crossing time.
  The extreme-turn trials exercise signed input through 360° and immediate
  reversals. The local 0.26 client now evaluates planted feet, leg IK and hip
  weight transfer on the same timeline. The December 1 work log records the
  native replay measurements and the limits of between-tick hit reconstruction.

- Preserve current wire formats, deterministic gameplay and replay behavior
  during ports. Make intentional behavior changes separately.
- Retail movement audio follows its own authored cadence. Keep the 0.26g body
  clock, visual foot contacts and damage-bone timing in the native simulation. The sprint sound
  clock is listener-side presentation state.
- Migrate P2P early, keeping it opt-in. Complete the match runtime before the
  broader login/lobby and UI integration.
- Use the existing Rust arena and generated hooks, with raw bindings confined to
  `vostok`. Pure logic must remain independent of native addresses so it survives
  eventual removal of the native executable.
- The exact 0.26g executable is the behavioral authority; identify the patched
  baseline too, because it contains extensions absent from stock.
- `../vostok` is the older reconstructed C++ reference the owner confirmed. Its
  version is **0.100b**, not 0.11. Use it for implementation/ownership evidence,
  not as a specification for 0.26g lockstep.
- The 0.21d EXE/PDB are available at
  `/mnt/hdd/Projects/Survarium Builds/survarium_full_021d/game/binaries/x86/`.
  `../vostok-versions/versions/0.21d/builds/2010/` records their identities and
  procedure structure; the catalog also contains 0.11 evidence.
- Record the build, address, source revision and confidence of each finding.
  Add established function/ABI findings to the re-kit in the same change.

Start with [peer_prediction.md](notes/peer_prediction.md),
[rust_patches.md](notes/rust_patches.md), [transport.md](notes/transport.md),
[match.md](notes/match.md), [login_chat.md](notes/login_chat.md), and
[snapshot_rules.md](notes/snapshot_rules.md). Their historical status statements
are not current test results; use the work log for this migration's evidence.

The initial inspection found C/NASM peer prediction with a Rust server, an
allocation-free `no_std` Rust arena, and reusable server transport/client-model
tests. The inspected arena lock occupied 516,230 bytes of the 1 MiB limit; this
was not a fresh build measurement. Several lower world/history ABI entries are
still inferred. The initial working tree contains extensive unrelated changes
and untracked P2P work: HEAD alone cannot reproduce it.

## Ownership and interfaces

```text
OS sockets / TLS / cryptography / native callbacks
                    |
          platform and engine adapter
                    |
          typed events / effect results
                    |
             Rust match runtime
       transport / synchronization / input timeline
                    |
              native world adapter
                    |
              world simulation
```

Add two pure library crates:

- `net-protocol`: shared wire types, bounded parsing/encoding, sequence arithmetic
  and constants; no sockets, engine bindings or allocation requirement.
- `client-runtime`: client transport, lifecycle, clock/sync state, prediction and
  timeline; typed events in, effects out; no raw engine access.

The existing patch crate integrates them. Platform/engine access stays in
`vostok` through generated bindings. Preserve the server transport API while
extracting protocol code underneath it. Keep independent model/captured-byte
tests independent; production must not depend on test models.

Use distinct types for monotonic time, game time, grid ticks, precise event time,
player/session IDs, sync generations and connection/world epochs. Preserve
off-grid precise inputs and profile inputs; a grid-only timeline is incorrect.
Parse untrusted bytes once into typed values. Each machine has one transition
function and variants carrying only valid state.

Introduce a resource-owning runtime container, not a larger `GameCell<T: Copy>`.
Run transitions to completion; release Rust borrows before native effects; return
effect results as events. Reentrant reset/destruction invalidates the world epoch
immediately, before native memory is released. Reject subsequent stale effects.
No engine reference may outlive its valid callback scope.

Large buffers use explicit bounded storage outside the code arena, with an
audited platform allocation owner behind `vostok`, not a new global allocator.
Establish capacity/overflow contracts from the supported native traffic before
transport cutover. Do not silently discard confirmed inputs on exhaustion.
Native snapshots initially remain opaque owned resources with paired
construction/destruction. Their representation is a later replacement.

The oxygen tank has no quick key (the walk skips the back; its press is the
input snapshot's bit 29 command). Native and lobby harness evidence is recorded
in the December 9 work log.

## Work packages and status

Code status, 2027-01-02, on `feat/net-rust` (not on main): the crates `net-protocol` and
`client-runtime` are back in the workspace and the servers read the wire with `net-protocol`
(stage 0 of [the engine plan](PLAN-RUST-ENGINE.md)). What the sections below describe as
installed in the exe (the `pp_rust_*` entries, `vostok::runtime`, the C peer sources) was not
brought: the arena framework replaced that way in, and the direct paths' pull requests were
closed. Where each piece is and why it was or was not taken is in the
[work log](RUST-CLIENT-WORK.md), 2027-01-02.

Separate startup fix (2026-11-03): the Rust `startup_memory` hook retries
failed resource reservations through the native allocator. Implemented,
host/native tested, and allocation-tested under Wine 9.0 (both prefix modes),
11.0 WoW64 and 11.8 Staging WoW64; not played or released. This does not
complete a networking migration gate. Evidence: [startup_memory.md](notes/startup_memory.md)
and the startup-memory entry in the work log.

| ID | State | Dependencies | Ownership after completion | Next action |
|---|---|---|---|---|
| T0 | baseline recorded | none | unchanged baseline | Archive reconstructed byte-for-byte; real-game acceptance remains later |
| T1 | the pure owner on the branch; nothing in the exe | T0 | runtime lifetime and effects | `client-runtime::owner` is back with its tests. Its exe part (`vostok::runtime`) was not brought: the match transport keeps its state behind `vostok`'s own lock |
| T2 | the pure crates on the branch; nothing in the exe or the servers | T1 | peer protocol and prediction state | Shelved with the direct paths' pull requests (closed 2026-12-13). The peer machine, the rendezvous and their C oracles build and pass |
| T3 | on the branch, the servers use it | T0 | shared protocol definitions | ACK, framing, tables, time and input codecs are `net-protocol`; next the control and snapshot/static-info envelopes, with T5 |
| T4 | written and tested on the branch (patch 612); see the work log for what was run | T3 | match socket and transport | The owner's play; then the lobby's link with T8 |
| T5 | designed, not built ([match-sync-design.md](notes/match-sync-design.md)) | T4 | match protocol and synchronization | Replace native match dispatch/lifecycle |
| T6 | planned | T1, T2, T5 | input/history/rollback decisions | Prove stepping seam, then transfer timeline |
| T7 | planned | T6 | complete match runtime | Mixed-client acceptance and retirement audit |
| T8 | planned | T7 | login/lobby networking | Replace connections, then message families |

### Map points in the collision view (2026-12-21)

Patch 156 reads player spawn checks, Research capture volumes and battery
locations from the current match. The existing camera and debug draw hooks
show them in PIN rooms and replays. The view changes no simulation, world or
network data. Tested with Rust and Unicorn and played locally under Wine on
maps 61, 62, 117 and 145, including an 8v8 with 15 bots. See the
[controls](notes/collision-view.md#fixed-locations)
and [work log](RUST-CLIENT-WORK.md) for coverage. Unreleased.

### Private match free camera (2026-12-20)

Patch 441 implements `demorecord` in the Rust client. It shares the live
PIN-room permission read with `collision` and gives camera input back to
the game at a frame boundary. The client uses the existing native director
and free camera. No transport, world, simulation or replay format changes.
The controls shipped in revision 116 after local play on map 61 with and
without bots. The lighting correction restores the native project track
on activation. A private flight now keeps one camera path in client memory
for `demo_play`. The client uses its own frame clock for playback and
forgets the path on leaving the match. The changes passed the linked
camera check and await in-game confirmation. See the
[work log](RUST-CLIENT-WORK.md) for evidence and validation limits.

### Faction Wars voting (2026-12-18)

The room commits both factions and their sides when dealing a card. The
lobby movie displays their emblems in team order. At launch the roster
determines the equipment level for that pairing. The existing match
options carry the team IDs to late joiners and replays. See the
[work log](RUST-CLIENT-WORK.md) for coverage and pending checks.

### Public room voting (2026-12-16)

The lobby keeps mixed rooms at caps 6, 10 and 15 plus FFA-only. PLAY
ranks eligible rooms by human count. The movie identifies bot and PvP
cards and can offer a loadout change before entering an empty room.
Public bot rounds reuse the growing roster protocol. Public bot votes,
private bot rooms and Player vs Bots offer 108 map, weather and mode
combinations on the eight originals, Vostok and Chemical Plant v0.11,
and School and Chemical Plant v0.21. Both v0.21 ports use the corresponding
0.26 day bot layouts. The menu requests 255 rows to fit all 108 choices and
the status header. Older requests for 32 rows still select daytime maps.
Blackout shares Batteries bot data and awareness. Simulation and saved
worlds are unchanged. The combined list and v0.21 routes await testing.
See the [work log](RUST-CLIENT-WORK.md) and [room rules](notes/rooms.md).

### Keeper items (PR #369)

The safe `sponge` crate owns the throw, independent gas clouds and the
shared world record. Sponge II records the thrower's skill at the pin pull.
The engine hands the item back to ground pickup at impact. Each cloud
keeps its own timer, damage zone and kill credit. The artefact system owns
charge and Pilgrim restoration. [Rattle II](notes/rattle.md#rattle-ii)
filters bear trap contacts for a crouched passive holder and, during activation,
for the holder and Cascade recipients at any speed. The same active Rattles
control sound volume. [Coil](notes/coil.md#resonance-and-cascade)
extends one pulse around nearby teammates. Both use the existing saved places
for an activation. See [Sponge II](notes/sponge.md#sponge-ii)
and the [work log](RUST-CLIENT-WORK.md) for test coverage and the
remaining local match and corpus checks.

### T0 Baseline and handoff

Create this plan and work log, link them from agent instructions and the notes
index. Record exact executable/resource identities, source revisions and hashes
of selected dirty/untracked dependencies. Inventory entry points, callbacks,
state owners and overlapping patches. Make standalone P2P checks reproducible.
Preserve unrelated work; do not stash/reset the tree or commit unrelated changes.

Exit: another session can reproduce the selected baseline without this chat or
omitting untracked files. Separate failures from checks not yet run. A hash
manifest identifies a baseline but is not, by itself, a source backup.

### T1 Runtime ownership and boundary proofs

Implement non-copy runtime ownership, lifecycle epochs, event/effect handling and
bounded storage. Verify transport and world capture/restore/step/release seams
against 0.26g, including constructors, failure paths, callbacks and destruction.
Write executable ABI/lifetime/reentrancy checks before using inferred bindings.

`vostok::runtime::Runtime<T: Send>` now gates access through the generated Windows
thread-ID import. Binding is explicit. Owner references cannot escape a checked
callback; synchronous entries capture `Owner::current`, while reentrant effects
retain their original handle. Acquisition/publication also synchronizes Rust
state if Windows reuses a terminated thread's ID. This is not evidence that a
particular game hook may touch a native world: thread identity and engine lifetime
must both be established at integration. Native engine references/destructors do
not belong in a Send Rust resource merely to satisfy the container's bound.

`Owner::replace` now supports one pending replacement during an executing
callback. A newer replacement retires the previous pending value, old work is
immediately stale, and return/unwind publishes only the surviving replacement.
Destruction can cancel that pending value. This is bounded lifecycle handling,
not a general transport event queue. The peer bridge rejects recursive ordinary
operations and retires speculation, since a recursive server confirmation may
already have changed native confirmed history. It never silently drops that
confirmation while retaining conflicting hints.

Exit: each exposed operation has proven calling convention and ownership.
Unproven world operations block T6, not independent protocol work.

### T2 P2P migration

Port parser, peer state, reconciliation, rendezvous lifecycle and platform
integration in small equivalence-preserving steps. Preserve authentication,
limits, quarantine, protocol bytes and opt-in behavior. Keep temporary projection
behind one adapter until T6. Retire each C/NASM logic owner when its Rust successor
takes ownership; retain necessary generated ABI glue.

Exit: existing adversarial, crypto, real-socket and native-pool scenarios pass
against Rust. A host parser test does not prove native projection safe.

The bounded peer machine now lives in `client-runtime::peer`, with one transition
API, validated directed identities/hints, owned secret-provider keys, optional
sequence state, and at most eight owned hints. A frozen C/OpenSSL oracle compares
302,009 events on both host and i686, including internal rate/replay state and
wire bytes. The freestanding arena executes 704 additional peer traces against
that oracle through a generated entry. Its HMAC provider is emulated with Python;
it is not the Windows provider. `vostok::crypto::Key` provides native CNG HMAC with owned key
storage, source/drop erasure, fixed-access comparison, fail-closed hash ownership
and nonblocking cached provider initialization. Generated SDK bindings and the
actual freestanding adapter pass emulator failure/trace checks and real CNG
interoperability under Wine.

The production arena configuration now uses `client-runtime::peer_bank` through
the generated `pp_rust_peer` cdecl export. Rust exclusively owns twenty directed
identities, receive state, hints and outbound sequences; reverse-direction
encoding uses the same owned key. Refresh preserves quarantine and sequence
state. C exchanges copied inputs/frames/wire packets and captured epoch tokens;
it no longer owns a `pp_link` or returns a pointer to one. Its old machine is
excluded from the arena and retained only as a test reference. Lifecycle uses
the existing connect/reset/destroy hooks. No second set of lifecycle hooks is
installed. RNG, AES introduction decryption and rendezvous HMAC now also use
Rust-owned CNG operations through generated exports. One process-owned DLL
reference serves the independent capabilities; per-operation AES keys borrow
their algorithm owner, and plaintext is withheld until authentication and cleanup
succeed. The TLS mailbox, persistent master key and nonwrapping login request
sequence are now Rust-owned through `pp_rust_login`. Import does not initialize
crypto; callbacks can replace/clear the owner without publishing stale output.
Connection metadata and the credential epoch are also Rust-owned. Match reset and
reconnect preserve the credential and its sequence. Rendezvous decisions now
belong to Rust too. The generated `pp_rust_socket` entry now owns DNS results,
nonblocking socket construction, send/receive and deferred close. Connection
phase and opaque client/core identity now belong to Rust through
`pp_rust_connection`. Typed Rust APIs now sequence connect/reset/destroy and
provide projection capture/current/status/frame/confirmation queries. Native
history/pool parsing and engine effects now live in `vostok::native_projection`;
the safe `native_projection` handler orchestrates projection. Its scoped collection
owns cleanup on exit, using the sole `client-runtime::projection` journal. C keeps
ABI forwards only; it has no native field reads, projection loop or state block.
The remaining lifecycle forward orders Rust invalidation before Rust match
lifecycle. Connect/disconnect now call Rust restore directly and preserve the
pre-restore connection epoch across callbacks.

Reset/destruction retires all projection phases; captured old completions cannot
touch a retired world or overwrite a replacement. Peer-only cancellation drains
installed nodes in the live world. Native preconditions still prohibit eviction,
rounding and existing-input replacement for speculative inserts; ordinary native
input handling preserves all flags, precise times and result codes. The confirmed
wrapper and before-send restore also execute in Rust. Generated fields expose
the previously tested layout; they do not confer lifetime permission by themselves.
Restore-created replacement connections survive old disconnect completion and
an outer reconnect attempt. Packet and projection drivers now retain copied
scope tokens through typed APIs instead of private byte-buffer calls.
The retired C crypto implementation is a test reference; only compatibility
forwarding functions remain in the C crypto bridge. Test key providers
never enter the production build. Native-pool and provider-reentry checks now
exercise the production Rust bridge; exact evidence and remaining acceptance
gates are in the latest work-log entry. This configuration has not been played
or released.

`client-runtime::rendezvous::Round<LoginKey>` is now installed behind the
existing generated `pp_rust_peer` entry. It owns the sole peer Bank, endpoint
expiry/routing, hello/challenge, control replay and receive budgets, and admitted
publication/probe batches. The C control machine and direct key-injection ABI
are retired. A Preparing state has no Bank; Ready replaces the match scope with
a complete Round and returns a new epoch, including during an active callback.

The independent Login owner survives match reset. Control operations take a
scoped credential loan and discard results after replacement; failed credential
epoch checks retire the round too. Per-peer send tickets carry the captured
match epoch through native player query/release callbacks. Encode takes the
admitted ticket, not another caller-supplied input. Rust checks the captured
scope before sending or using native eligibility. The production native fixture
introduces peers through TLS selection, Ready and the control/decryption path.

Frozen C/OpenSSL comparisons still establish pure behavior on host and i686;
the independent arena probe is retained. Installed-boundary and real UDP/CNG
callback evidence is recorded separately in the newest work-log entry. This is
an installed code cutover, not full-game acceptance or release. Actual mixed-client gameplay and the broader native world-lifetime gates remain
open.

`client-runtime::connection` now owns Off/Opening/Connecting/Binding/Resetting/Running
through one total transition function. The native coordinator stores only opaque
client/world identities and copied metadata. It retires peer/socket resources
after releasing the connection mutation loan; reset retains login/socket while
replacing the round. The C runtime adapter contains only ABI forwards. Installed native tests cover
replacement during CNG and unmapped identity values; Wine covers the Rust engine
boundary with substituted engine effects and actual UDP/CNG. Ready construction now
uses `vostok::peer_connection::NativeReady` through generated `pp_rust_ready`:
native setup is copied before provider calls, and Binding publishes the world
identity so reset/destruction during RNG cancels construction. Wine makes the
old world inaccessible inside that callback and verifies no later read or
Running publication. Rust now also owns pump generation/resync/frozen reads,
publication input capture/admission and player eligibility. A scoped strong
reference releases the queried player before checking for epoch replacement.
Wine drives the actual Rust engine boundary with query/final-release replacement
and inaccessible publication input during clock callbacks. Packet orchestration
now runs in the safe `peer_connection` handler through typed effect/socket APIs,
retaining captured epochs across every call. Wine verifies the 32-datagram work
limit and cancellation during send. The projection driver now also executes in Rust against actual native input/
history pools in the emulator. These tests do not establish arbitrary recursive
native world safety or actual-game acceptance.

Socket epochs are independent of round epochs. Construction publishes an Opening
scope before DNS/provider calls, so teardown can cancel it; Ready alone owns the
socket. Reset retains the socket and copied server configuration. Destruction
invalidates immediately and closes after the active OS call returns. DNS lists
and partial sockets have scoped destructors, and stale endpoint/datagram outputs
are discarded. No OS socket handle crosses the generated boundary. Process
Winsock startup and the system DLL reference retain their previous process-long
lifetime. The shared initialization cache refuses recursion without waiting.
`Handle::is_current` distinguishes an authorized pending attachment from a
revoked lease still waiting for cleanup. The new native/real-UDP lifecycle tests
and exact acceptance limits are recorded in the work log.

### T3 Shared protocol core

Extract framing, ACKs, message metadata and time/input codecs. Supply the
server-to-client decoding a real client needs. Preserve existing server APIs
through adapters and keep the independent client models as test oracles.

ACK/framing now live in `net-protocol`; `udp-transport` retains allocating
compatibility wrappers. Parsing writes private descriptors into a caller-owned
`MessageBuffer` and exposes a borrowed view only after the whole datagram passes.
Do not replace this with an iterator that lets callers apply early messages or
ACKs before a malformed later message is found. The buffer is 4,032 bytes on the
tested i686 build (6,048 on x86-64); place it in the native runtime's explicitly
owned storage at integration. Cargo i686 tests do not prove arena linkage. The
standalone arena probe now proves exercised ACK/framing/time/input paths compile,
link and execute through generated entries with the real arena toolchain; no
native connection or game-world operation is installed by that probe.

Time/input codecs now provide validated offsets, distinct game time/tick types,
byte-preserving values and borrowed E9–F5 event decoding. Time resolution exposes
checked and wrapping policies explicitly; native unsigned wrap must not silently
inherit the server's rejection policy. Server compatibility APIs consume the
shared client-input decoder and retain their existing public shapes. Client
timeline events require an initialized, validated roster of 1–20 players.

Exit: server regressions pass; old/new bytes and rejection behavior agree for
supported traffic. Tests still include an independent reading of the format.

### T4 Match transport

Implement client sequencing, reliability, deduplication, multipart assembly,
pacing, timeout and disconnect. Cut over at the match transport interface, first
delivering messages to native match handlers. Rust exclusively owns this
connection's socket and queues; native transport is bypassed.

Exit: real clients complete matches with the existing server; loss, duplication,
reorder, sequence wrap, resource exhaustion and teardown checks pass.

The transport is `client_runtime::link` and the exe's part is patch 612
([match-link.md](notes/match-link.md): the boundary, the threads, the bounds, what
differs from the original). It is cut in at the game's match client, the engine's own
abstract class for the match's link, so the lobby's link stays the engine's until T8.
T1's owner is not used: the logic thread owns the link outright, and what it shows the
network thread is one block of plain words.

### T5 Match synchronization

[The 0.26g synchronization map](notes/sync_core.md) traces the original client
and proposes state machines for T5 and T6. Its pacing prototype stayed on #452.

Replace port negotiation, static-info delivery, loading/ready, time correction,
generations, snapshots, roster events, relays/corrections, hash reports, uploads,
reconnect and exit. World loading and serialization remain explicit native effects.

Exit: Rust makes every match protocol decision. Mixed baseline/replacement clients
agree on confirmed state through late join, resync and reconnect. No native match
machine also processes the same messages.

### T6 Timeline and rollback

Investigation evidence (2026-11-03, not a cutover gate): PvP world comparisons
isolate repeated bullet-only disagreements; a native fixture reproduces weapon
identity loss when an in-flight bullet is restored after its owner's slot changes.
The captured incident's cause is not established. See snapshot_rules.md §8 and
the work log; passing transport controls does not establish native determinism.

Transfer local/confirmed histories, received-input bookkeeping, profile inputs,
membership events, dirty ranges, retention, rollback scheduling and prediction.
Peer hints become a separate speculative branch under the same timeline owner.
Use opaque native world-state handles and the proven stepping adapter.

Before cutover, establish every native read of input/history structures, event
ordering and externally visible side effect. Prove stepping does not re-enter
native scheduling. The adapter explicitly captures/restores state, advances a
simulation interval, obtains canonical state/hash, presents and releases worlds.
Handles carry an epoch and cannot survive reset/destruction.

Exit: Rust decides what to restore/replay. Native scheduling and temporary peer
node insertion are bypassed. Confirmed hashes, uploads, replays and irreversible
effects agree. Calling native `game_world_core::move` for rollback decisions is
not completion. If the seam cannot be isolated, record the dependency and revise
the boundary contract before proceeding; do not silently widen the implementation.

### T7 Acceptance and retirement

Audit all remaining native dependencies. Remove retired implementations and
migration hooks after their gates pass. Keep behavior fixtures; remove port-only
comparison machinery when its migration work is finished.

Exit: Rust owns networking and timeline coordination; remaining simulation
responsibilities are individually documented behind the adapter.

### T8 Login and lobby

Reuse transport/runtime infrastructure for lobby ordering and lifetime. Replace
login framing/lifecycle, then lobby/chat message families and typed state. Keep
TLS/cryptographic providers behind an adapter initially. Separate UI application
from parsing, preserving the native safe push order.

Exit: Rust owns login/lobby/match connection and protocol state. Every retired
handler has a replacement and compatibility evidence.

## Cutover and verification rules

- Baseline, shadow and replacement modes are selected before construction.
  Support documented stage combinations only. Shadow computes effects on copied
  events without sending or mutating the live world; compare simulation in
  isolated worlds or separate runs.
- One owner per socket, queue, input list and mutable history. Never switch owners
  halfway through a connection or partially mutated world. Roll back with a new
  connection/process or previous tested artifact, not a partial state copy.
- Server confirmation outranks peer hints. P2P failure disables prediction without
  changing confirmed state. Preserve defined behavior, not native memory corruption;
  isolate intentional safety/gameplay fixes with their own tests and compatibility
  treatment.

Fixtures must cover both transport directions, ordered lobby messages, multipart
limits, malformed lengths, wrapping counters, exhausted queues, stalled receivers;
partial login replies, credential expiry/cancellation; ready/first snapshot,
duplicate/older generations, resync with continuing inputs, late join and slot reuse;
grid/precise/profile inputs, local merging, move/discard, membership and finality;
peer contradictions, stale epochs, bad MACs, crypto failure and unavailable routes;
long frames, focus, same-timestamp reset, reentrant destruction and repeat entry;
death/respawn, inventory/weapons, score/completion and sound/UI effects that must
not happen twice during replay.

Compare exact contractual bytes, message semantics/timing where grouping can
legitimately differ, and exact canonical simulation state/hashes (not float
tolerances). Native checks execute actual routines and verify register/FPU state
and lifetimes. Models alone cannot prove native contracts.

Use the isolated local-client launcher for baseline/baseline,
baseline/replacement and replacement/replacement, P2P on/off. Before default
cutover require completed real matches through join/play/resync/exit, no unexplained
confirmed-state/replay differences, bounded memory/queues across lifecycle cycles,
and recorded frame cost, rollback depth, resync rate and input age against the same
baseline scenario. Validate Windows and Wine platform boundaries. Real NAT testing
is required before considering P2P enabled by default.

Iterate with focused tests/native checks and the port equivalence gate. Before
pushing run all selftest variants, every Unicorn check, workspace clippy and
affected tests, including the client Rust workspace. Build content only if changed.
Refresh generated bindings/hooks and the arena lock as inputs change. Feature work
never reserves revisions. Intentional match-computation changes add a `next` row
to simulation_changes.tsv. Release maintenance/restart/swap still requires the
owner's go at that moment through the existing release workflow.

## Session protocol and subsequent engine replacement

At session start read this plan, the latest handoff and Git status. Pick the first
unblocked item and confirm its baseline. Work on one ownership transfer at a time.
At session end record files, exact commands/results, fixtures/hashes, facts learned,
rejected approaches, blockers and the next concrete action. Architecture decisions
belong here; chronology belongs in the work log. Keep large captures outside Git
with retrieval paths/hashes. Never claim played/released from synthetic tests.

After T7, extend this process to action interpretation and deterministic gameplay;
world serialization/history representation; movement/collision/physics, weapons,
inventory, rules and world objects; animation/presentation; resources, rendering,
audio, UI/platform integration and finally the native executable shell. Before
each expansion add a package naming its owner, replaceable interface, native
dependencies and equivalence gate. Those later contracts are not yet investigated.
