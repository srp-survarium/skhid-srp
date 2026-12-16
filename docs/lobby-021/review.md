# 0.21d lobby review and remaining work

The draft builds two alternate movies, Lobby and Esc. Start with the [page design](README.md)
and [route inventory](routes.md). The design describes intended behavior. This checklist
records what the offline checks cover and where a player still needs to try the result.
Keep a task open until the interaction and its appearance both work.

## What to preserve

- Use the **0.21d original** for the root, artwork, geometry and button states. Home
  uses the original bridges, compass for Rooms and continuous lower chat strip.
  Character, Inventory and Bots sit left of Play. Rooms, Clan and Players sit right.
  Leave out the PvP selector, right-side Missions list, Missions caption, daily ×2,
  account upsells, gold and repair controls. Silver belongs in equipment and price dialogs.
- Clicking the portrait opens Face and Lobby together, with small scene renders.
  Keep the live character visible. Clicking the faction panel opens Factions.
  Clicking the active faction card switches between objectives and its description.
- Keep Inventory left of Shop, one level per loadout, kit icons and inline edits.
  Use the dedicated teal artifact slot and one weight readout. Magazines apply on
  each click. Keep ammo out of both lists, purchases and sales.
- Keep the set badge beside the helmet. Its hover card shows actual pieces,
  dims missing ones and previews the bonus. Only a complete set affects totals.
  The original modifier stars belong to this alternate layout. The separate
  [0.26g cleanup](https://github.com/srp-survarium/skhid-srp/pull/4070) was
  merged into `main` without a change to stars.

## First review pass

Use [the comparison gallery](README.md#reviewing-the-windows-together) with both
widths and the originals. The saved design review included 60 staged views,
3 originals and 49 suggested pairs. Its images predate the integration with
`main`. Regenerate them for the candidate being reviewed. The pairs below
are fragments to append to the local `overview.html`. The **history** capture
shows the faction description. Match History needs its own capture.

| Compare | Already exercised offline | Remaining acceptance test |
| --- | --- | --- |
| `#original~home`, `#home~portrait` | Bridges, centered Play, compass, squad inset, rank text, combined picker and face clearance | Read the name and rank together at high prestige. Check matched Face and Lobby titles, the badge's vertical center and pressed outline, and header buttons with long names. Try a squad member's saved scene while the leader controls the backdrop. |
| `#original-inventory~inventory`, `#inventory~shop`, `#inventory~filters` | Selected tab, read-only silver, five categories, seller and subtype switching, shifted multi-select, Hide owned | Check lamp centers, the right border gap and space under X. Match the checkbox to its baseline, unify search and trim bare black space in Shop. Alternate Black Market and Scavengers rapidly, switch subtypes, then return from Appearance. Each full target must respond immediately and play exactly one click. |
| `#kit-rename~perks`, `#perks~magazines`, `#rename~kit-rename` | Kit icons without extra levels, inline edits, a blocked slot, medkit pips, shared capacity, zero silver and no submit on close | Center Regen, Speed and Weight optically in their wells. Check the loadout dropdown, rename pencil vs stars, all six quick slots and the perk that blocks the second large slot. Verify the teal container art, key marks, medkit pips without a duplicate count, and a quiet perimeter-only selection. Check the drawer background, bottom seam, icon proportions and disabled counts. |
| `#set-progress~set-active`, `#set-card~set-progress` | Missing and complete sets, change of kit, icon strip and bonus values | Use real long set names, mixed outfits and pieces covering two slots. Hover while changing kits. Keep the emblem clear of the rename pencil, lock, quality and equipped markers. Avoid extra persistent text over the doll. |
| `#comparison~alt`, `#comparison~expanded` | Fixed sample card height, active keys and removal of the duplicate Alt caption | Compare the actual x/y anchors and row baselines near the bottom edge with long translations. Try one card, a pair, close combat and Ctrl with Alt. Check recoil wrapping and the space for values. Right-click must open the appropriate action without leaving a colored tile. Dragging a donor must dismiss both current and pending comparison cards. |
| `#attachments~appearance-page`, `#modifications~upgrade` | Page switch with a fixed action button and access to both pages | Check the title, X, arrows, active and empty slots and the opaque background. Exercise the new reticle and secondary-sight controls from main, the reported RPD alternate-form action, decal edit and return, and skins without prepared thumbnails. Verify the right modifier star after a successful upgrade, reroll and refresh. Three modifiers should stay gold. |
| `#buy~quantity`, `#quantity~sale` | Sample buy, quantity and Sell duplicates windows | Compare the price, balance, slider, footer, enabled state and error variant. Check the preview never hides the target. Exercise rejection and an answer arriving after the window closes. |
| `#character~inventory`, `#character~factions` | A 3/4/5/5 requirement fixture, immediate spend, single Clear action and X gutter | Review square skill art and full-width build targets, icon centering, click sounds, short tiers, refund restrictions and the distinction between conflicts and slot locks. Test switching a shared build and read-only inspection. X and the header must stay at the same coordinates across page changes. |
| `#factions~history`, `#history~chooser` | Roman prestige, overflow into the next rank, faction toggle and removal of Shop and Information | Inspect card press feedback, lamp alignment, reward emphasis, shortened reputation labels and localized long ranks. Keep the joined faction distinct from the inspected one. Test the first choice, empty missions and a real rank-up. |
| `#waiting~rooms`, `#create-room~bot-form`, `#inside~member-list` | Bots closes on a second press, Back, X and Esc. Reopening Rooms shows the list. A mixed fixture hides unavailable maps and weather. | Try the live pool, saved defaults, no compatible map, PIN, queue, vote, countdown and reconnect. Verify a fixed outer frame across All rooms and My room. Review the Leave room state, row spacing, competing icons and nested squares. Omit a redundant room total. |
| `#clan~founder`, `#founder~invited`, `#players~player-info`, `#squad-invite~friends`, `#friends~chat` | Sample registration, invites, rosters, inspection and chat | Check registration rejection and silver, ranks and permissions, player menus and recycled rows. Compare Squad, actual invite confirmation, player search and chat focus. Verify unread tabs, overflow, mute and room chat during room transitions. |
| `#escape~leave`, `#options~controls`, `#bindings~key-prompt` | Esc, a leave prompt, settings pages and a key-capture prompt | Try World FOV endpoints, the actual clicked selection vs highlight, keyboard capture, conflict and revert. Compare the controls, close buttons and label baselines at a non-unit scale. |
| `#results~results-quiet` | Normal and private results omit inert Share and Save controls | Share and Save have no implemented actions. Verify the omission is acceptable. Check drop, replay, reward totals, reopened History and return to My room while the roster changes. |

## Dialogs and pages the gallery can miss

The [dialog audit](../../srp-026g/scripts/lobby-021/overview.py) compared 29
registered roots in the integrated draft with the original 0.26g movies. **Ten retained matching timeline
placements**. This measures the authored layout before runtime changes. A
registration alone tells us neither that the window opens nor how it looks.

- [ ] Capture the first-faction prompt (`no_faction`), busy overlay (`sync`),
  actual invitation (`invite`), faction rank (`message_unlock_rank`) and level
  unlock (`message_unlock_level`). Compare these against the original 0.21d
  notices, buttons and title plates. The invite search and the invitation itself
  are different windows.
- [ ] Trace `message_unlock` and the old `quest_selector` request. Determine which
  routes can still fire before retiring unused controls. Try `change_name` with
  a nonzero operator fee. The free path should stay inline.
- [ ] Check the runtime replacement in `enterKeyBind`. Verify that `daily_reward`
  and `promo` remain inaccessible in the alternate menus. Do not reintroduce
  those actions to fill empty space.
- [ ] Review the other 19 roots too. Four have changed timelines and 15 are
  classified by code. Exercise full and empty lists, hover, down, disabled,
  error, pending and refused states. Include maintenance, reconnect, lost
  focus, purchase warnings, confirmations and the post-match drop.
- [ ] Inventory every path from Play through queue and loading, plus match
  History, login, agreement and cursor. Only the lobby and Esc movies have
  alternate builds here. Keep this boundary explicit when judging coverage.

## Before enabling the alternate movies

- [ ] Rebuild the comparison sheet from the same commit and data. For each
  adjacent pair check typography, plate opacity, header height, X gutter,
  baseline, border joins, control dimensions, lamp position, pointer feedback
  and sound. Prefer the lighter of two clear treatments. Avoid an extra box
  inside an already framed control.
- [ ] Check 1280×720, 1920×1080, 2560×1080, 3440×1440 and 3840×1080, plus a
  resize while a popup is open. Test English and long Cyrillic and Latin labels.
  The wide harness also stresses 2560×720. Use the same coordinates for the
  drawing, pointer and drag target at every scale. Check clicks outside the
  centered strip reach the scene.
- [ ] Try a fresh and an existing account against the matching server. Save
  magazines with zero silver and no prior stack, switch kit and loadout, finish
  a match, reconnect and check quantities and balance. Verify rejection rolls
  back a rename, magazine edit or skill change. Exercise faction overflow past
  65,535 and verify rank display, seller access and mission difficulty after login.
- [ ] Verify the ordinary 0.26g client against the changed server. The release
  manifest still picks the regular movies, but shared classes, generated set
  labels, default rename cost, magazine rules and reputation messages affect
  that path as well. Decide how to roll these out together before merging.
- [ ] Keep the [native rendering study](native.md) separate from the runtime
  decision. Its Rust probe draws selected original symbols offline. The client
  still uses Scaleform. Input, text, focus, clipping, drag and asynchronous
  updates for an entire native page remain open.
