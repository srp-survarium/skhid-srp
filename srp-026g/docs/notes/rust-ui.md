# Rust movie host for 0.26g

The bridge to the [native interface](native-ui.md): it plays the movies
not yet replaced by a native screen. This is an experimental client path
behind `SKHID_RUST_UI`. A normal launch
continues to use the original movies and Scaleform. No new resource patch,
network message, simulation change or player release is needed for a local
test. See [the work log](../RUST-CLIENT-WORK.md) for what has run in a game.

## Keep the source movies

The existing authoring process, localized strings, timeline animations,
controls, fonts, icon packs and ActionScript remain in the eight SWFs mounted
by the game. A content update reaches both implementations from one source.
The host takes the bytes already resolved by the game's cook. It never writes
a movie to disk. The asset tests use the published base and each layer in
`release/patches.tsv`, in mount order.

A standalone HUD showed how to read the art and fit it to the
view. Hand-translating its labels and positions would still leave the state
machines of the lobby, settings, replay, focus and chat to reproduce. Here
Rust runs the movies with the AVM2 from the project's Ruffle test version
and owns their game interface, clock, input, display and renderer.
The player has no host network, file or command execution backend.

`client-ui/src/movie.rs` adapts a private copy for AVM2. It checks the movie
name and document class, resolves class-only image and embedded font
placements, translates exporter-specific visibility and timeline data,
installs a small ActionScript port and supplies the GFx focus API.
The few ActionScript compatibility edits apply only to the named scripts.
No extracted SWF, proprietary tool or generated bridge is checked in.

The SWF's DefineScalingGrid describes a sprite. At registration the
renderer gets a shape. `movie/guides.rs` associates the two only for
an untransformed child with an unambiguous parent. For rectangular
bitmap fills the nine regions share rounded edges. The outer strips
retain their authored width in the root clip's coordinate system.
The host reads that scale from the movie after mount and resize.
Shared, rotated or irregular artwork keeps the usual vector draw.

The port calls CLIK's `validateNow` on the lobby's bottom bar before
the initial resize. Its `configUI` installs the listener that places
the bar and the Rooms window. At the movie's own 1280×720 size a
later resize may never arrive. An extra global render event here
would select the first trader while the seller tabs are still empty.

A direct SWF Bitmap becomes per-instance BitmapData, losing the link
to its skin by draw time. For an anonymous, untransformed lossless
image inside a sprite with guides, `movie/skins.rs` generates a
private rectangular bitmap fill on load. The image keeps its own
definition and linkage. Distinct placements of the same art can
have different guides. Named instances, script events and placement
updates keep their original representation.

Some panel skins have a constant centre. For a one-to-one mapping
from local pixels to texels, check the current transformed colour
of every centre texel and its one-texel border before using a flat
fill for the middle band. Other centres, strip edges and corners
retain their normal texture samples.

The black frame behind the corners is a vector fill with a hole.
The same band mapping applies to each endpoint of an axis-aligned
contour. Horizontal and vertical edges stay straight across the
bands, so the path keeps its winding rule and a single antialias
pass. The projection also applies when that path writes a mask.

Replay player names and numbered buttons align upright glyph origins
to pixels. Filtered main menu text and individual lobby labels keep
their fractional translation when the host samples a cached texture.
Mask rectangles around text fields are separate from visible artwork.
Mixed groups in the lobby keep their pixel alignment. The texture
identifies its current content, even if an offscreen surface changes
use without changing bytes. The renderer makes both adjustments before
comparing display lists and computing damage. Login and HUD keep
their original positions.

The lobby, replay and main menu movies use the native
`TextFieldEx.setVerticalAlign` for centering. The GFx thunk at
`0x77FB00` delegates to `0x77B2E0` via `0x866EF0`. It selects the
two-bit alignment in the document view, with 3 for center. The
embedded script method is empty. The private movie copy connects
that method to the port. It tracks fields only while on stage and
returns the visible rectangle, scale and laid-out text height after
the render notification. No text is copied. The painter matches
the field's clip to the mask emitted by the pinned player, accounting
for the two-pixel local gutters and translations through nested
bitmap caches. It centers the glyphs, selection, underline and caret
inside that clip without moving the control or changing its hit area.
A skewed, overflowing or ambiguous box keeps the player's placement.
Only the center setting used in these assets has a custom placement.

The CLIK slider and the ammo slider both call gotoAndPlay with a
state label in draw. Their one-frame skins have no labels. Playing
an invented frame can run an outer timeline's frame script during
construction, before its children exist. On the Video tab this left
the gamma adjustment overlay unfinished. The adapter skips that one
call for a one-frame slider. Animated skins still run it.

The replay camera list groups a player's successive connections, then
sorts by team. Ties affect the camera selected by a click on a row.
The host provides the same tie order as the original Array.sortOn
(`0x7396C0` calling `0x72B4A0`). The adapter substitutes this one
call in `set_players_list` after the movie has grouped the rows.
Only team numbers cross the port for sorting. The returned permutation
reorders existing objects, including their lists of camera IDs.
The mounted tests click through both views of the second row, leave
and rejoin on another connection, then select free view. They also
distinguish the frame buttons, which change the slider by one unit,
from the tick keys, which add or subtract 50 ms.

The lobby locks its tabs while loading. GFx treats a missing color transform
as an instruction to reset a tint. Flash raises AVM 2007 and abandons the
whole row. The private movie copy constructs an identity ColorTransform at
that assignment and the equivalent one in player rows. A legacy ammo weight
calculation checks that a slot actually has the old `id` field before
reading it. Both translations preserve branch targets. Three listeners
which ignore their Event now accept it as an optional argument.

The seller bar can still have an empty data provider and a selected index
of −1 when the account inventory arrives. The first inventory filter uses
Faction.NONE in that case, matching the later filters. In MessageApply
and MessageExit, an acceptance callback receives the original message
data if it declares a parameter. A zero-argument method gets no argument.
This keeps actions like Quit and Leave Match callable without changing
the signatures of any other listener or method.

On returning to the lobby, ButtonNotificationMatchLog calls the base
updateText before it builds the match label. The base now writes an
empty string when that label is null or undefined. This keeps the
subclass running through the subsequent localized assignment.

Where the movie defines MouseEventEx, the port translates the AVM's left,
right and middle press, release and click events to the game's button
indices. It preserves the target, local coordinates and modifiers. The
original event stops during capture, so the control receives the click
once. Dragging out of an item still depends on the player's hit testing.

GFx reads the point of `hitTestPoint` in stage coordinates, and the
movies pass it `stageX` and `stageY`. The pinned player reads it in the
document's coordinates, which every movie scales to the window. At any
size but the movie's own, a press on the Rooms PIN picked a room's row
and the preset title, preset rows and the rename box missed. Each
script that calls `hitTestPoint` gets that name replaced in its
constant pool by the port's test on `DisplayObject.prototype`, which
converts the point and calls the original. No instruction moves. A
script that uses the name other than as a call stops the load.

GFx and Flash test what is under a resting pointer on every frame.
The pinned player tests only when the pointer moves or a button
changes, so a window drawn anew under a still pointer kept its
removed target: `get_mouse_over` told the game the pointer was off
the interface and the wheel turned what had been there. After each
timeline frame, before a wheel event and before the lobby answers
`get_mouse_over`, the host moves the pointer one twip and back. The
player tests again and sends its usual roll out and roll over. In
every movie but the cursor, the
port stops these two moves before any listener of the movie hears them.

GFx answers a call the movie cannot take with a failure the game
ignores. The game of revision 111 calls `add_chat_recent` at each chat
line, and no movie has it. Such a call is traced and the movie plays
on. Only a movie that cannot run at all ends its worker.

The game sends Shift, Ctrl and Alt under their own Windows codes, 160
to 165, and the movies test for those. The host maps them to the
player's keys and the port gives the codes back by the key's side.

Methods that declare no parameter and are called with one are listed
in `movie.rs` (`unused_arguments`): the corner buttons, the match
settings toggle, and Buy, Sell and the bought callback of the item
card. Each gets one optional parameter, checked to be written before
any read.

A field made by script names "Calibri" without asking for embedded
fonts. GFx finds the movie's font by name. The player gave such a field
its own Noto Sans. `movie/fonts.rs` offers the movie's faces of a
family when a field asks for it by name, read from the movie's bytes at
that moment.

GFx sends a link's event after the click of either button. The port
sends it after the click it forwards and stops the player's own, which
comes at the left press alone. The lobby chat opens a name's menu by it.

`sort` and `sortOn` keep GFx's order of rows that compare equal (its
sort at `0x72B4A0`: a stable insertion up to nine rows). The port has
the algorithm, and each call of the two names reaches it through a
prototype, as `hitTestPoint` does.

CLIK receives keyboard navigation before the player's default focus
change. The port follows a nested text field up to its control, steps
through eligible controls and cancels the second traversal. Deletion
and edit keys stay with the text field. After Tab the host flushes
pending layout without advancing the timeline, so a following text
event in the same game update goes to the newly selected field.

The input owner alone can lend a clipboard transfer to a single
editing event. Copy and cut require a selection outside a password
field. Paste needs an editable field. The DLL checks that the
foreground window still belongs to the game before opening the
Windows clipboard. On the lobby pipes, an explicit key-down in
the current batch grants one request at that command's position.
Skipping an unused grant expires it. An incorrect direction, stale
position, repeated request or invalid UTF-8 closes the stream.
The helper never opens the clipboard. The Windows test uses an
isolated virtual display, synthetic text and a mock recipient.

## Local build and selection

From the repository root, with the usual private ActionScript tool paths,
stock game and published test assets available, run

```sh
tools/test-build 111 /tmp/rust-ui-exe exe ui
```

This example uses the revision of the test data used during development.
Use the revision installed in the local test setup. The UI build checks
both PE machine types and the DLL export. Put the resulting `skhid_ui.dll`
and `skhid_lobby.exe` beside the matching test game executable in the
isolated client's `binaries/x86`. Choose
one of the modes in the local client's environment **before starting it**.

| SKHID_RUST_UI | Game behavior |
| --- | --- |
| Unset or unknown | All original movie sites remain untouched. |
| `cursor` | Rust draws the cursor for both menus. |
| `login` | Rust also draws the login screen. The original handles game actions. |
| `all` | Try all supported layers, with the original handling game actions. |
| `compare` | The original draws. Sample the same target with Rust in a private copy and compare RGB after each sampled original draw. |
| `interactive` | Rust draws both cursors, login and replay controls. Each successfully displayed screen takes its own input and passes typed actions to the game. |
| `standalone` | Try independent Rust instances for all eight movies. A refusal during loading leaves that movie with the original factory. Use on a disposable test client. |
| `exclusive` | Start without the Scaleform system, heap, loader or D3D renderer. Every movie must open with Rust. Use only in an isolated test client. |

Set `SKHID_RUST_UI_TRACE=1` for `game/user/skhid-ui.log`. It counts lifecycle
events at powers of two. An unsuccessful movie call can identify a public
method by its declaration line in the checkout used to build the DLL.
The diagnostic also records up to twelve numeric method identifiers on
a failed call. These are the AVM method names after the last slash, up to
the first parenthesis, accumulated as `n = 31*n + UTF-16 code unit`
modulo 2³² starting at zero. The movie thread also observes uncaught
AVM event errors. Neither path logs an exception message.
For local input tests only, also set `SKHID_RUST_UI_LAYOUT=1` to sample
the lobby panel and settings page, the centres of a fixed list of
visible controls including replay buttons, the scoreboard, kits
and range desk controls and which bounds contain
the pointer. The sample interval is 250 ms. Replay action counts
refer to delivery to the game. They cannot establish where the game
subsequently put the camera.
Draw timing covers the movie worker's render call. Mean, 95th percentile
and peak cover groups of 128 draws. The interval includes time off screen
and cannot measure game FPS. Worker completion reports process-wide
free virtual memory, including the largest contiguous region.

With tracing on, `SKHID_RUST_UI_PROFILE=1` adds counts and inclusive
microseconds in bitmap, shape, tint, mask, blend, cache, surface and
drawing operations. Shape timings include glyphs, solid fills, gradients,
bitmap fills, nine-slice grids and frames. Reset measures preparing
changed tiles and Restore brings forward unchanged pixels. Many
of these operations nest. Adding the times double-counts
work. The lobby's render profile describes the helper's address space.
The game's movie creation and HUD profiles describe the game itself.
The queue and completion samples start when the render thread asks
for an image. Queue stops when the consumer reaches that request.
Completion stops when a frame is available, including the lobby
round trip and pixel transfer. A batch charges the oldest coalesced
request once. Neither interval measures time from a click to display.
The HUD, main menu and lobby also report the time from queuing
input to the first successful D3D submission of an image painted
after it. Each image carries the number of inputs processed, even
when the pixels did not change. Skipping a frame delays its samples
until a later image is submitted. Timing data stays in the DLL. It
reports batches of 32 pointer motions or 16 other inputs. A hidden
view can retain at most 1,024 samples. Further samples are counted
as skipped. The measurements exclude delays before the engine sends
the event, changes by later game callbacks, the swap chain and the
physical display.
The draw interval samples successive visits to a visible movie on
the render thread. In cursor mode the other movies report the
original interval at the corresponding draw site, without the
readback overhead of a comparison.
The latest Advance counter samples whether the worker has finished
a paint including the most recent timeline update when a draw
starts. A settled image can be current without uploading new bytes.
For each texture the profile sums bytes submitted by 128 changed
uploads and compares them with the same number of full images.
Already identical frames contribute to neither total.

The HUD layout trace reports the scoreboard, the first visible
row in each column, the localized menu choices and the reply line.
It never copies player names or menu text into the trace.
ChatInput marks a visible input with keyboard focus. The game
movie can draw the empty field before the player first opens chat.

`SKHID_RUST_UI_VERIFY=1` also draws each partially repainted frame from
scratch and compares all bytes before presentation. A mismatch uses
the fresh frame and records the failure. The option also reads back
each partially updated UI texture before drawing and compares every
pixel with its complete CPU image. On a mismatch it uploads the full
image. An unavailable readback is reported separately. The lobby
worker checks that all bytes omitted from a transfer are unchanged.
The DLL checks that every recycled buffer matches the last complete
frame before applying a delta. A failed check sends the full frame
or discards the buffer respectively. These checks
add CPU, memory and synchronization costs.

Comparison mode samples the scene before either implementation and the
two composites over that same scene. A pixel is active if any RGB channel
in either result differs from the scene by more than eight levels. The
second line reports the mean channel error restricted to that union and
the number active in only one of the two outputs. The count outside 64
levels covers the entire sample. This avoids hiding a missing control
behind a low error averaged across an almost transparent screen.
With `SKHID_RUST_UI_ALIGN=1`, the comparison also measures local
translations of up to six pixels in the four worst cells of a six by
four grid. A positive offset is right or down in Rust. This diagnostic
never changes where anything is drawn.
Only numerical summaries leave the comparison. No account data, keys,
script arguments or images are recorded. Readback stalls the renderer.
Use a normal replacement mode for performance measurements. Unset the mode
and restart to restore the stock path. A missing export, wrong version or
table size or event layout leaves every movie hook uninstalled. An
`exclusive` start also checks for the lobby executable at that point.

## Startup without Scaleform

Only `exclusive` installs the ten additional startup and allocation
hooks. Like every mode, it first verifies the DLL and obtains write
access for the complete set of sites before installing any of them.
At `0x2AE550` the game skips its call to System::Init. The embedded
factory at `0x2AE750` returns with empty loader and queue pointers.
`0x2AEAB7` skips the loader's texture-manager assignment. The normal
cook still pins the mounted bytes and allocates the same view.

The output window expects an object at offset `0x30B0` even for an
empty frame. At `0x2AEFF0` the renderer constructor initializes the
same four words but creates no HAL or Renderer2D. The window still
sets the output dimensions and resizes its swap chain. Hooks at
`0x119B38` and `0x2AF190` skip the HAL reset and bind. The original
draw loop retains its no-op profiling call and ordering of views.

The external handler and the three function handlers for chat, item
moves and settings now get 16 or 12 bytes from the game's CRT. Their
ordinary constructors still assign the recipient and vtable. After
retiring a registration, the exclusive deleting destructor reproduces
the base vtable write and calls the paired CRT free only when bit zero
of the flags is set. The normal reference operations and game callback
implementations keep their original ABI.

Each movie creation first checks that the original heap slot at
`0xAF30E0` is still null. Mixed allocation would make deletion unsafe.
There is no original factory to accept a refused movie once this mode
has started. If the DLL cannot create a required movie, the test client
displays an error and exits. Unset the mode and restart to recover.

## Independent movie creation

The alternative factory at `0x2AEB47` receives the original resolved bytes
before `CreateMovie`. The loader can decline a movie without touching the
cook's input or its new view. An accepted movie supplies a Rust instance
with its own x86 method tables. The return is at `0x2AEC09`, past both
instructions replaced by the post-factory hook. The view has no original
definition or display list. A missing device or pending frame skips that
draw. Once the factory has returned, this view cannot fall back to an
original display in the middle of a session.

The generated thiscall entries use the arena's alignment macro. The game
still calls its own movie wrappers. Their virtual calls reach Rust. The
bag at movie +8 keeps a reference to the game handler through the two
generated engine bindings. Main menu startup installs a handler on its
cursor too (`0x1FFF3F`). The login handler reads the checkbox back through
the movie root during sign-in. That read waits behind queued writes on
the AVM thread, without holding the registry or sender lock. Only the
game thread executes the handler. Closing a movie releases its state
after removal from the registry. The restart of player icons at match
initialization replaces its AVM and discards the previous icon array.

The game's handler can die first. The external recipient and world UI
call the deleting destructor directly at `0x2AF9D6` and `0x2369F8`, even
with outstanding movie references. Every owner of that allocation shares
one registration. The two deleting-destructor hooks at `0x2AE610` and
`0x2AF9F0` retire it before the object's vtable changes. They wait for
an in-flight reference operation. A normal final release returns to
`0x505CD2` and skips retirement, including the reentrant call from the
last movie owner. A new handler at the same address gets a fresh registration.

The HUD asks for `root.chat` before assigning `send_function`. That
assignment binds the game handler to this movie. The game loop services
an owned request on the thread that installed the handler. Its input
object supports the same `GetMember("text")` as the original at
`0x20859B`. A timeout cancels a call still awaiting dispatch. Once
claimed, the call must return its actual result. No text is logged.
The game's function wrapper at `0x2AFA20` and external interface at
`0x2AF940` come from the engine function library. The adapter checks
the game vtables before calling them.

Private chat additionally needs the active tab. The lobby and HUD
can now return a GFx uint from `root.active_tab_id`. The sender at
`0x208A39` and the local echo at `0x208F3A` read the word at
result +8. The sender looks up that ID in a list of name and ID
records. A normal call goes to the owning stage. Inside a private
send the stage is already waiting for the game. The port therefore
supplies the submitting tab together with the text and channel. The
game thread checks that the tab still belongs to the live chat
handler before dispatching. Only this thread and movie can answer
with the captured ID and only until the send returns. Non-private
channels carry no tab snapshot.

The lobby's chat control can change focus during a layout event.
Before new text or a typing query, the host finishes invalidated
layout and lets the focused CLIK input validate its editable child.
This keeps a switch between conversations from dropping the first
character or treating it as a lobby shortcut.

The lobby receives lines through `LobbyChat.findAppropriateTab`.
Its dynamic call to `addMessage` includes the internal package
`survarium.chat` in the search. The published `LobbyChatTab` declares
the method protected. The loaded copy exposes this one trait to
that package. When an inactive tab blinks, frame 91 of symbol 855
replaces the background at depth 2. `BottomTab.updateText` can run
in the gap before the replacement is visible. Skip only the mouse
policy on an absent background and keep the label updates.

The pinned AVM can change `TextField.scrollV` without notifying
AVM2 listeners. The login and lobby movies attach a listener when
CLIK configures a text area. After a frame, a populated on-stage
field whose first visible line changed gets a bubbling `scroll`
event. Start with the actual line before layout. A synthetic
initial event could enable the agreement button before reaching
the end. CLIK continues to own the scrollbar, the lobby reader's
position and the decision about enabling a button.

The settings movie reads options before its first draw. A synchronous
request wakes the owning game thread while it waits on the AVM. A game
call can immediately invoke a method on this same movie. The bridge
records those writes on that thread and replays them inside the original
AVM call before returning. Other movies and threads retain their own
ordering. After each settings call an invalidated stage gets its layout
event even if the menu is still hidden. This completes the baseline before
the first user edit. A checkbox, selector and slider return different
types according to the handler that the game bound.

The lobby uses the same mechanism for queries about typing, the top
window and pointer focus. Asking whether a window is active also clears
the movie's Escape latch. Both the HUD and lobby answer the hide key's
query. The inventory relocation function and ammo and skill callbacks
take typed rows. `GetElement` and `GetMember` return the integer fields
that the game reads directly, including quantities and item and slot IDs.

## Threads and ownership

* Patch 631 installs generated entries during the initial arena allocation.
  The loaded module stays resident. A movie ID is an opaque cookie. No
  game references or renderer pointers cross to the worker. The game
  borrows an independent movie through the resource's lifetime. Preview
  layers retire on destruction, unsupported data or queue overflow. Closing
  and reopening the same ID creates independent state.
* Native game calls build GFx objects and arrays incrementally. The host
  tracks identities within one movie, resolves references when the call
  is made and queues owned values. The hook accepts up to 128 arguments
  per call. The lobby used 68 in one call during local testing. Skill
  branches use arrays with both named and numbered entries. The port
  restores those arrays before the movie sees them. The table
  and each resolved graph have separate limits of 131,072 slots and
  16 MiB of text. Commands retain their memory allowance while waiting
  for the first viewport. The worker constructs, advances and
  destroys its own AVM. A slow render can coalesce display updates. Input
  and clock events remain ordered. A preview has no game action channel.
  Settings callbacks and the chat and relocation functions have local
  stand-ins in this mode. A button handed between two game calls stays
  in the movie that owns it. Rust looks it up inside the new stage for
  an enable or highlight operation.
* Timeline steps use the game's Advance convention with no extra
  frames requested. Accumulated seconds below the movie's frame
  period advance only timers. Reaching the period runs the timeline
  once and keeps the fractional remainder. Script timers get the full
  elapsed interval in both cases. This keeps ENTER_FRAME listeners on
  the original cadence, even on a 120 Hz movie at 25 updates per second.
* After a presentation the independent HUD requests its next paint
  when the timeline advances. The lobby and main menu request it on
  the first player input instead. There is at most one such request
  between draws. If a later update arrives, the next draw asks for
  a fresh paint as usual. Presentation never waits for a new frame.
  Painting on every menu tick ran ahead of the game calls that
  followed it and hurt readiness in the lobby.
* The lobby's decompressed movie alone is 93,093,979 bytes on 111.
  Windows runs that one stage in `skhid_lobby.exe` to leave space
  for the game, driver and HUD when switching between lobby and match.
  The DLL starts the helper next to the game, waits for the protocol
  version (`SKLOBBY3` for integer queries and clipboard edits) and sends the
  mounted SWF once. Two inherited anonymous pipes
  carry length-limited batches of owned values, viewport, time and input,
  synchronous queries and replies. The helper has no native dispatch
  table. Calls return to the same parser and game-thread request queue
  in the DLL. The first frame and a resize transfer the full surface.
  Later frames transfer consecutive changed blocks. The game replaces
  its immutable frame only after validating and reading all the runs.
  A supervisor owns just that child. It bounds startup exchanges to
  120 seconds and subsequent batches to 30 seconds. Between batches
  an idle lobby can stay open indefinitely. Closing the view allows
  two seconds for an orderly shutdown before the supervisor stops
  the child to unblock pipe I/O. A dead parent closes the pipe.
* A missing target or a pending size change can recover on the next
  render. A stopped stream loses its layer. If an independent view
  still owns that movie, the DLL reports the loss once. A dialog
  offers to close the test client. No is the default, so a player
  can finish a match with the failed part of the interface missing.
  Only restarting restores that movie. The game releases callbacks
  at the usual view teardown, even after such a failure.
* The interactive login handoff uses the first successfully displayed Rust layer. An
  earlier key or click retires that candidate. An owned input bypasses
  `HandleEvent` in the original, so a single Enter cannot reach both forms.
  Only the login tick at `0x21EBD6` drains the queue. It acquires a reference
  to state 6, checks both vtables, mirrors the save checkbox for the game's
  synchronous read, calls the game's external interface and releases the
  reference. The worker has no access to the game or its network connection.
* The replay handoff also waits for presentation. The game keeps the key
  mapping in `replay_keys`. The active player gets a requested key and a
  changed set of seats once each. The replay client alone drains play,
  seek, rate, camera smoothing, free view, following and button sounds at
  `game_world.after_move`. A seek ends the drain for that frame. This
  keeps both the reading of the replay and its simulation before the seek,
  including when the controls are hidden or playback is paused. Mirrored
  game calls cannot issue duplicate playback actions.
* Each sorted movie is composited at its original place in the D3D11 draw
  loop. Rust rasterizes premultiplied RGBA with tiny-skia, shares immutable
  frames and reuses an unchanged drawing prefix. A shape with only
  transparent solid fills after the colour transform can be left
  out of the paint list. The movie still positions and hit-tests
  it. Stencil geometry still draws even with zero alpha. Changes in
  a display list compare ordered draws on 32-pixel tiles. The footprint
  includes the old and new mask coverage, including nesting. Changed
  backing textures invalidate a tile even if the handle stayed the same.
  Draws keep their absolute coordinates. Rectangular fills can stop
  two pixels beyond a repaint without moving the texture origin.
  Scaled bilinear bitmap rectangles reuse the same horizontal
  samples across rows of completely covered pixels. A fractional
  edge uses the original pattern with that interior cut out.
  Each tile has a range in one bounded list of command indices.
  Only dirty pixels need the initial background when repainting.
  A growing background is drawn completely. On a recycled image
  only clean tiles touched by a selected colour draw or changed
  since that image need restoring from the last frame. With no
  known baseline copy all clean pixels. In the lobby helper the rasterizer can retain
  one extra surface through 4K, in the game through 2560×1440. Only
  an allocation with no readers can be reused. A weak reference to its
  exact allocation lets a consumer use a smaller source rectangle.
  Skipped frames, recycled storage, a resize and a new D3D texture
  fall back to a full upload. The pipe computes its own rectangle
  from the runs it received. Blocks crossing row boundaries cover
  both rows. The DLL can recycle a surface up to 32 MiB after all
  readers release it. It copies the region changed since that
  surface from the current frame before applying the next update.
  The new frame always has a new identity. A settled view drops
  the spare. The stopped cursor timeline is cached as small anchored tiles.
  The HUD places its damage effects below the interface, even when
  the player hides the HUD. A frame keeps the leading multiply and
  additive groups in order, separate from ordinary premultiplied UI.
  Damage multiplies each scene channel by
  `1 - opacity * (alpha - premultiplied_channel)`. The grenade
  first multiplies by its mud layer, then adds
  `opacity * premultiplied_channel` for the flare. Drips in front
  of it darken the result. The device keeps the rectangular textures
  resident and intensity changes update only the constants.
  A more complex group such as a mask uses the normal rasterizer
  to produce one source surface. Once the ordinary interface starts
  drawing, further blends stay inside that interface.
  The shader runs in a deferred
  command list with state restoration. A missing frame, mismatched size or
  unavailable target leaves the original draw in place on a mirrored view.

## Checks

* `tools/check rust-ui` runs the host and mounted-movie tests and Clippy.
* `tools/check rust-ui-hooks` exercises the generated native entries on the
  patched image with Unicorn, including the disabled and fallback paths.
* `tools/check rust-ui-d3d11` builds and lints the x86 DLL and helper, loads the DLL's actual
  ABI in Wine, tests D3D11 output and state preservation, and exercises the
  login action channel and private conversation routing without a
  server. Clipboard checks use a separate virtual display with
  synthetic text.

## Limits

All modes except `exclusive` still initialize the original system, heap
and renderer. The wrappers still speak the original GFx ABI. The
asynchronous display may lag during a long frame or initialization.
Returning to the original after a failure can discard unsubmitted edits.
Local bot matches, range sessions, replays and menu checks cover part
of the live game. Multi-user interactions, IME and accessibility
behavior, device recovery, long-session memory and latency need
separate evidence before any default change. See the
[work log](../RUST-CLIENT-WORK.md) for tested languages and display
sizes. The renderer targets these movies. General browser Flash and
Stage3D are outside its scope.
