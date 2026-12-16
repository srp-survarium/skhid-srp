# Improvements for the 0.26g lobby

Reviewed 2026-12-16 against the released tag `026g-rev98` and
`origin/main` at `3d5cc846d4`. Only `MatchMakingSettings.as` and
`MatchEffects.as` changed in the lobby movie between those revisions.
Keep both current versions. Use the existing 0.26g movie and artwork for
these changes. The comparisons below concern control behavior and layout,
independently of the renderer.

## Merged 0.26g cleanup

[PR #4070](https://github.com/srp-survarium/skhid-srp/pull/4070) merged these changes into `main` at `9951b34105`. The candidates below were outside that PR.

| Element | Implementation | Player actions to preserve |
| --- | --- | --- |
| Right-hand Missions tracker | Stop instantiating the auxiliary `SrvQuestsPanel` in `LobbyMenu`. The tracker would restore its own visibility when data arrived. | Open the full Missions window via the existing routes. Keep progress updates and faction rewards. |
| Daily ×2 and its three cells | Hide the whole `StatusPanel.panelFaction.btnShowDailyMessage` control and remove its click and tooltip paths. Keep the game callbacks for daily data and the reward dialog. | The faction panel works independently. Rewards and the results breakdown are unchanged. |
| Set badge left of the helmet | Keep the helmet-side badge and add progress segments. Its tooltip shows the actual equipment icons, dimmed missing pieces and the bonus preview. | Keep loadouts, Equip whole set, bonus attribution in stat tooltips and the badge on the stats site. |

## Next two independent changes

**1. Draw each skill tier's actual cost.** In 0.26g
`CharWindow.indicatorPoints` already reads `branch_points` and interpolates
between equally spaced rows. The unlock check also uses the supplied thresholds.
The individual skill rank indicators already handle variable ranks. Change
the **branch track**. Extract the existing threshold array once and use it to
draw the marks between consecutive available tiers. The reference is
[showTiers](../../srp-026g/flash/021d/lobby_menu/src/TopPanelPlayerProgressCh.as).
Keep the 0.26g track position, scale and existing Confirm/refund flow.

- Medical thresholds 0, 3, 7, 12, 17 need **3, 4, 5, 5** marks. At six points
  the first three and three of the next four are filled. Avoid a trailing
  requirement after the last tier.
- Stock thresholds 0, 5, 10, 15, 20 still need four groups of five.
  Test a missing row, switching branches, refunds and another player's
  read-only tree. Extend `player-skills`, `skills-take-back` and `skill-builds`.
  The variable-cost fixture is in [HomeCheck](../../srp-026g/scripts/lobby-021/HomeCheck.as).

**2. Keep the preview in place while holding Alt.** In 0.26g
`ItemDetailsView.show` inserts an extra caption only when effects are present.
A wider value can wrap its label too. `ItemInfoRenderer.detailsFrame` then
relays a resize. `LobbyMenu.onHintTargetRender` and `onWeaponDetailsResize`
move the card up when it would leave the screen. The text can shift even
when the outer card has room. Header alignment alone cannot fix this.

- Give the 0.26g hint a constant footprint and highlight the active key
  in place. Reserve the larger required row height across the two Alt
  states and both cards for each display mode. Calculate it on data,
  language or expanded-mode changes. Keep the player's normal hover anchor.
- Test a single card and a pair near the bottom edge. Compare screen
  coordinates, card bounds and corresponding row baselines before, during
  and after Alt. Include a long translation and Ctrl. Shift intentionally
  expands the card. Preserve genuine extra information on other item types.
  Extend `weapon-details`. The 0.21d reference only asserts card height for
  its sample, so it is insufficient to establish this across all translations.

## Other candidates from the two reviews

| Priority | Candidate | 0.26g implementation and regression case |
| --- | --- | --- |
| High | Right-click leaves a slot looking pressed | In `ItemDragSlot.handleMouseDown`, reject a secondary press, disabled slot and existing drag before changing the visual state. Check the context menu and a subsequent left drag. |
| High | A preview covers the upgrade destination | In `LobbyMenu`, clear the current and pending comparison on drag start. Suppress new cards during capture. Check release, cancellation, re-hover and narrow windows. |
| High | Rapid seller and subtype changes get lost | Use one selection owner in `InventoryList` and `FilterList`. Preserve the 0.26g category IDs, sounds and tab widths. Test All → Black Market → Scavengers immediately, Shift toggling and returning from Appearance. |
| High | Scaled rename clicks miss | Use stage bounds consistently in `ItemRendererInv.renameHit` and `LocalPlayerProfile` for the pencil, name and rows. Test at non-unit scale and wide aspect ratios. Keep the existing confirmation and cost policy. |
| Medium | Bot creation shows unusable choices | Filter before grouping each map's weather choices in `RoomsCreate` with `modeHasBots` and `tileUsable`. Keep validation at submit. Test a mixed map and no eligible choices. The current `ffa-ui` test expects disabled entries and the previous deselection on leaving bots. Change the visibility expectation separately from any decision on restoring selections. |
| Medium | Quantity shortcuts stop responding | In `NumericStepperSrv`, defer only to the focused editable field with a real selection. Test stale selection after blur and typing then moving to another control. |
| Small | Reused friend separator keeps another row's text | Clear the name explicitly in `FriendListRender.updateText`. Test recycling from a player to a separator and back. |
| Small | Face chooser covers the result | Test a side-anchored `CardWindow` with the current close-on-selection behavior and `face-picker`. Check the face at narrow widths. |

## Keep separate

The 0.26g item colors and Equip whole set already exist. The 0.26g badge now previews progress and bonuses. Extending the same view to each inventory card with a translated set name would need the generated set name table. Do not copy the full room, shop or skill-window replacements.
Free renames, unlimited ammo, prestige and immediate skill commits change
player rules or persistence. They need decisions separate from visual fixes.
