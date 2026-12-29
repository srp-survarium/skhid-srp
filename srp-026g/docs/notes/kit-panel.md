# The kit screen's panel

The kits a player picks from before the start and while dead: the panel over the tabs that shows the kit
under the mouse. The owner, 2026-12-27: "when you dead or start the game and hover over sets you see wall
of text"; "can it show also icons of wepaons/armor that you wear", "and properly show all slots being
filled in", "right now it skips many"; "filled in artifacts are also shown"; "and it should take courier
into account and show what will be transferred too (use the same logik)".

## What the stock panel left out

The hud movie's own `HUDPlayerProfile` (its `HUDPaperDoll`), the stock 0.26g panel: a line of text a slot.
The game gives the movie every filled slot of the 23 (`root.setup_player_profiles` at the match's start,
`initialize_match` 0x235D10..0x23604C: `dictId`, `slotId`, `condition_or_stack`).

| Slots | | Stock panel |
| --- | --- | --- |
| 7, 10 | the weapons | shown |
| 0..6 | helmet, mask, jacket, backpack, trousers, gloves, boots | shown |
| 8, 9, 11, 12, 19..22 | the ammunition | given to the movie, no line for it in the symbol |
| 13..18 | the pockets | the first `item_slots` of them; the others' items thrown away (`handleQuickSlots`) |
| the containers | artefacts | never given: the match's state, not the kit's |

`item_slots` and `artifact_slots` are too low: the hud asks the kit's own modifiers (15 and 14 by
`apply_modifier`, 0x2360B0 and 0x236151) before any kit has spawned, so what the worn items give is not
in them yet. The lobby asks `apply_kit_parameter`, which adds the worn items.

## The panel

`survarium.player.KitPanel` (hud movie): every slot, an empty one as an empty box with its name; the
weapons with their names, a stack with its count. A piece that covers other slots (an exoskeleton's
body: the back and the legs) is dimmed in those. The quick positions are in the match's order: the
pockets' items, the empty pockets, the containers.

The icons are the lobby's, small: `flash/hud/movie.json`'s `sheets` names the lobby's three sheets, and
the build draws them into the hud movie from the finished lobby movie, the packs' icons in it
(`tools/actionscript/README.md`), cell for cell, so an item's `icon_row` and `icon_column` find it. They
are bitmaps of the movie: 14.2 MB decoded for as long as the game runs, 2.9 MB of its file. A cell is cut
when first shown (`IconContainer`).

### Labels and slot borders in Scaleform

The v116 HUD's `DefaultLabel3` (935) places text field 934. Its sample text is wrapped in
`<b>`, and the only embedded Open Sans Condensed face is bold (55). An offstage label can
still have the regular default when the panel reads it, before the label's frame 1 script.
Scaleform logged missing Open Sans Condensed and drew boxes for names and counts.
The panel reads the populated format and explicitly selects embedded bold for every label.

Scaleform also stroked diagonals from the panel's origin to the offset slot rectangles.
Each slot now draws its frame at (0, 0) in a shape positioned at that slot. This keeps
the yellow Courier stroke within its own box.

## What the kit would really have (exe patch 530)

The mouse on a tab: `srp_kit_preview(kit)`, answered `root.srp_kit_preview(kit, pockets, containers, own,
six dictionary ids)` (`kit_preview.rs`, `vostok/kit_preview.rs`, the site `hud.callback`).

- Pockets: the player's one, the kit's block (skills, set), the worn items' modifiers and the tank skills',
  6 at most: the lobby's count. `apply_kit_parameter` itself would count a kit's worn items twice once the
  kit has spawned (they are linked into its lists then).
- Containers: as the kit's spawn lays them (0x2FD1C3..0x2FD2A5).
- The artefacts the kit holds, then those Courier would bring. Courier's part is patch 109's own code: the
  kit that gives (`artefact_courier::giver`: only the kit the player is in, only with the skill in the kit
  picked) and the artefacts it holds in their order (`Inventory::kit_artefact`), as many as there are empty
  containers. In the panel they have a yellow frame and the skill's name.

It only reads: nothing a match computes, no server data.

## Checks

- `client-patches/check_artefact_courier_026g.py` (Unicorn, the built exe): each kit of a dead player shown
  through the hud's callback, then the game's spawn in it: the same artefacts in the same order.
- `scripts/kit-panel/check.sh` (Ruffle) checks the picture in each filled slot, Courier's mark,
  the separate slot frames, and the embedded bold format. It checks text layout in all twelve
  languages, including item names in the weapon box. Use `--picture` for a look.
- In the game, hover over a kit before spawning or while dead. Check the names and counts,
  the slot borders including Courier's, and the game log for missing fonts. The original
  Ruffle layout check passed even when Scaleform drew boxes and diagonals.
