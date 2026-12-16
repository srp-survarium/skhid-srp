# Testing a native 0.21d lobby

**Recommendation.** Keep the original 0.21d movies as art libraries. Let Rust
own what a control shows, its layout, focus, hit area and actions. Start with
the inventory grid, its preview and selection. Leave the existing client path
available until the replacement handles an entire screen and its dialogs.

This is an offline drawing experiment. The local client still uses Scaleform.
The experiment added no runtime, network, build or release dependency.

## What vostok-rs already does

The [reproduction guide](https://github.com/hatemosphere/vostok-rs/blob/f1f3c6baad207e78ba41bcc02f40c725dbdf1aff/docs/reproduce.md)
covers a separate Rust game and its comparisons with 0.26g. The closest
example is its [loading screen](https://github.com/hatemosphere/vostok-rs/blob/f1f3c6baad207e78ba41bcc02f40c725dbdf1aff/crates/game/src/loading.rs#L131-L155).
It reads specific named symbols from the lobby movie.
The [reader](https://github.com/hatemosphere/vostok-rs/blob/f1f3c6baad207e78ba41bcc02f40c725dbdf1aff/crates/assets/src/swf.rs#L512-L567)
follows placements, bitmap fills and font references without running ActionScript.
The [HUD renderer](https://github.com/hatemosphere/vostok-rs/blob/f1f3c6baad207e78ba41bcc02f40c725dbdf1aff/crates/game/src/hud_draw.rs#L1-L16)
draws changed elements on the CPU and presents them as Bevy textures.
The [Escape menu](https://github.com/hatemosphere/vostok-rs/blob/f1f3c6baad207e78ba41bcc02f40c725dbdf1aff/crates/game/src/menu.rs#L1-L11)
is a small Bevy implementation. That revision has no lobby to return to.

## What drew here

On 2026-12-16 an isolated Rust program used the three upstream modules
`swf`, `hud_draw` and `hud_fit` at the revision linked above. It read local
movie bytes, used the serial draw paths and zune-jpeg, and wrote RGBA images
instead of uploading textures. Neither the game nor a Flash VM ran in this test.
The [standalone reproduction kit](native-probe/README.md) takes a pinned
upstream checkout and local movies. Both remain outside the repository.
The reference hashes record the original experiment. Later lobby builds
will have different movie hashes and can have different symbol IDs.

For each named root below, the test called `parse_some` on that name alone,
checked every ID returned by `Movie::references`, and drew frame zero. Counts
include the root and all definitions the reader resolved. Roots share assets.
Each produced nonempty pixels. Unresolved IDs can silently disappear while
the rest of a window still draws.

| Movie | Symbol | Definitions read | Unresolved IDs |
| --- | --- | ---: | --- |
| Original 0.21d lobby | SrvInventoryItem | 77 | None |
| Original 0.21d lobby | PaperDollSlotQuick | 33 | None |
| Original 0.21d lobby | SrvCategoryTab | 30 | None |
| Original 0.21d lobby | SrvInventoryList | 117 | None |
| Original 0.21d lobby | SrvCharWindow | 68 | None |
| Local lobby 122 | SrvCategoryTab | 30 | None |
| Local lobby 122 | SrvCharWindow | 47 | None |
| Local lobby 122 | SrvInventoryReskin | 273 | None |
| Local lobby 122 | InventoryItemHint | 39 | None |
| Original 0.21d Esc | SrvSettingsWndow | 130 | None |
| Local Esc 122 | SrvSettingsWndow | 148 | 434, 436 |

Both gaps are `DefineMorphShape` tags under
`settingsTabs_15 → OptionStepperCyclic → changeFlashAnimated_35`. Rebuild
the stepper's change feedback in Rust or add support for those two shapes.
The scan covers only references the reader understands. It cannot catch
a skipped effect, a missing runtime child, a bad font choice or a broken click.

The first unbound card showed the placeholder name, lock and price. For the
interactive sheet Rust supplied three example titles, hid unused fields, drew
the original equipment art and set `modifierRank` to frames 2, 3 and 5
(blue, green and gold). The tab uses its separate lit icon frame. The quick
slot uses its own teal `_artifact` child. The browser only selects precomputed
images. The first HTML file works offline on its own.

On all three examples the card's pressed and selected frames (zero-based
29 and 38) rendered identically with those bindings. The alternative retains
the resting frame and tints only the outer two pixels. The test compared
the interior pixels with the resting card. These are sample states, not
evidence of animation timing or native client input.

## Moving one screen

1. **Keep the design and data separate.** Use the original item, slot and
   category symbols by name and movie hash. Build from the original 0.21d
   controls. Use the existing [route inventory](routes.md) to identify
   incoming data and outgoing actions. The 224 lobby and 20 Esc root methods
   are a source inventory. Check actual callers before porting them.
2. **Make the grid interactive offline.** Feed snapshots and item changes
   into a safe Rust model. Track selection by item identity across filtering
   and recycling. A single layout pass supplies painting and hit rectangles.
   Exercise hover, click, capture, drag outside, focus loss and keyboard
   comparison. Dismiss stale previews on removal, page change and drag.
   Test the tab, tile, star, name, set details and preview together. Compare
   1920 × 1080, 2560 × 1080 and 2560 × 720, long translations and Cyrillic.
   Measure scrolling and dirty tile uploads before choosing a texture cache.
3. **Prove the host boundary.** For the existing executable, first demonstrate
   one texture over the [3D lobby](../../srp-026g/client-patches/rust/patches/src/lobby_scene.rs)
   through resize, device reset and teardown. The Bevy presentation path
   belongs to a different host. Follow the [Rust client plan](../../srp-026g/docs/PLAN-RUST-CLIENT.md)
   for engine bindings and lifetime. Keep the current inventory service and
   [item deltas](../../srp-026g/client-patches/rust/patches/src/lobby_inventory.rs).
   Route events to one screen owner at a time, including [text input](../../srp-026g/client-patches/rust/patches/src/text_input.rs),
   cursor, shortcuts, sound and modal capture. On handoff release capture
   and ignore replies belonging to a closed view. Test rollback by reopening
   the existing screen from authoritative state.
4. **Retire dependencies explicitly.** Move Inventory and Shop together with
   their shared previews, drag targets and workshop dialogs. Repeat the
   route and visual checks for the other pages, chat, shared dialogs and
   Esc. Audit the remaining movies, including login, cursor, HUD, loading
   and post-match UI, before removing Scaleform from the client. A native
   lobby alone leaves other consumers.
