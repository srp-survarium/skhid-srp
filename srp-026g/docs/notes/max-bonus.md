# Best bonus in gold

The rules the code follows. The owner, 2026-10-22: "if you get the max value for a bonus, it should
be golden instead of green; so +5% damage is golden; +4% is green". In the same change: the upgrade
and reroll windows show it too, and in the reroll window a bonus shows its range on hover. Later the
same day: "silver received +10% should be golden too (as well as other premium bonuses), since they
are highest level achievable". 2026-12-06: "+100% energy on freedom exoskeleton should be gold in ui".

Code, in `flash/lobby_menu/src` ([lobby-source.md](lobby-source.md)):
`survarium/item/ModificationRolls` (`isBest`, `isMost`, `style`, `rangeTip`), the bonus lines of
`ItemFactory`, `InventoryList` and `ItemCard`, `MessageRerollItem` and `ModificatorListRenderer` (the
hover); the values, `RollKinds` and `RollRows`, made at the build. The check: the item cards'
Ruffle harness (`scripts/weapon-details/WeaponDetailsHarness.as`, `equipmentBonusChecks`).

## What "max" is

- Each bonus type rolls three strengths (the owner, 2026-12-04; five, `xxx0`..`xxx4` at 10, 8, 6.4,
  5.12, 4.096, until then): its three highest distinct values, ids kept, drop weights 10, 8, 6.4
  (`scripts/content-edit/three-grades-1.json`; [items.md](items.md) §1). **The max is the strongest,
  `xxx4`.** For example, damage (2002..2004) +3..+5 %, so +5 % is gold; armour (1001, 1003, 1004)
  +3, +4, +5, so +5 is gold.
- An item's mask picks the types it takes, never the strengths: any item that takes a type rolls
  all three. So the max does not depend on the item, its kind or its level.
- Types that share a property (weight, aim time, reliability, recoil, reload, anomaly armour) roll
  the same values (three; reliability, which rolls nothing, five).
- A bonus that rolls: drop weight above 0, a type some item takes (reliability too, which no
  longer rolls but items hold). One that does not roll has the rule further down.
- **What a piece holds is gold only at the value that rolls** (`ModificationRolls.HOLDING`: ammo
  bags, item slots, pocket capacity, the artefact container; properties 20, 10, 117, 9). The
  owner, 2026-12-06: "ammo bags +2 should still be green", "gold ones are +1 which are rollable".
  - Ammo bags roll one strength, +1, on body armour and back pieces ([built-in-bonuses.md](built-in-bonuses.md)):
    **a +1 line is gold, rolled or built-in alike** (the value decides, below); **a +2 line is
    green**: only built-in, the piece's own size, beyond what rolls. Its range on hover is the one
    value, `Ammo bags: [+1]`.
  - Item slots, pocket capacity and the artefact container roll nothing: green at any size.
  - A sum line of ammo bags (an item tooltip's sum of a property) follows the same rule by its
    value: +1 gold, +2 or more green, so a piece with a built-in +1 and a rolled +1 has two gold
    lines and a green sum.
- **A booster's bonuses are gold** (owner 2026-11-06: "new bonuses we added to boosters should be
  golden, not green"): a booster's bonuses are all built-in (its `default_modifications`; its masks
  take no roll and no defect), so each is the most that booster gives. Its stock ones were gold
  already by their value (the regeneration +15 %, the search time -25 %: the strongest of their
  types); now also those of a property that does not roll: the aim sway -20 % (1210), the respawn
  -20 % (1220), the delay after a hit -1 s and the limit +100 % (1290, 1300), the artefact cooldown
  -20 % (1310), the knockback (1330), and any built-in a booster gets later. The movie knows a
  booster as the item that fills a whole pocket (`fills_whole_pocket`, `QuickSlotSize.WHOLE`), as
  `PlayerInfo.pocketUnits` does; the rule is `ModificationRolls.styleOn`, which the item card's
  lines and sums use (`InventoryList.fillModifiersDescription`; Alt shows those lines).
- **A property that does not roll: the max is the most any modification of the game gives it**
  ("highest level achievable"; `ModificationRolls.isMost`, over `RollRows`, every modification of
  the game data). Gold by it:
  - the premium bonuses (owner 2026-10-22): the golden weapons' +10 % silver (1230), the premium
    armour's +20 % experience (1240) and +50 % reputation (1250 Scavengers, 1260 Black Market,
    1270, 1280; +5 % each in 0.26g, the owner's of 2026-11-08) ([premium_armour.md](premium_armour.md));
    since 2026-12-07 they roll, one strength each ([built-in-bonuses.md](built-in-bonuses.md)),
    and are gold as any kind's strongest roll;
  - the Freedom suit's energy costs -100 % (1165, owner 2026-12-06; property 189, its own, beside
    the rolled energy costs' 116);
  - the sight sway -20 % (1210) of the two torsos that come with it (`eq046_renesanse_torso_7`,
    `eq069_snow_20_torso_7`), as on the aiming booster, and of the tank skills' line at -20 %.

  Green below it: the sight sway -10 % (1211, `eq046_edge_mask_6`), the delay after a hit -0.5 s
  (1291, `bm_back_8`; the booster's 1290 gives -1 s). Never by this rule: what a piece holds
  (above).
- The value decides, not where the bonus came from: a default modification at the max is gold too.

## Where it shows

- Gold instead of green on every bonus line: item cards and tooltips, the item's list of
  modifications, and the craft and reroll windows (the item's own bonuses, the craft's new one,
  the reroll's three offers), and the shop's entries and bundle contents of the golden and
  premium items (`ItemFactory.startingModifiers`). One function colours them all
  (`ModificationRolls.style`; an item card's lines `styleOn`, which adds the boosters).
- The site's player kits (the stats page's Equipment tab, `servers/web-server/src/kits.rs`) part
  from the value rule: gold for a rolled line and for a booster's, never for a piece's built-in
  line (owner 2026-12-07: "built-in ammo bags +1 are shown as gold, only rollable ones should"),
  the built-in lines listed over the rolled ones as the card's two lists. The wiki colours no bonus.
- A bonus that is a loss stays red. A defect (the repair window's lines) never goes gold.
- An item tooltip's sum of a property is gold when it reaches the max.
- The compare view shows bars, not bonus text: unchanged.

## The reroll window's range

- Hovering a bonus in the reroll window (the item's bonuses or the three offered) shows its three
  values on one line, weakest first: `Damage: +3%  [+4%]  +5%` (five until 2026-12-04; a
  reliability bonus still shows its five).
- The others grey, the current value white and in brackets; no gold in the tip (owner
  2026-10-22: a gold max there confused). The brackets mark it without relying on colour; plain
  ASCII, as the lobby's font lacks symbols.
- The craft (upgrade) window's new bonus after a combine shows the same tip on hover.
- No tip for a bonus that does not roll (the premium bonuses: silver, experience, reputation).

## One source of truth

- The movie gets no modification id: the exe hands it `{state, icon, props:[{prop_id,
  prop_value}]}` (0x229A40), and adding a field means an exe patch.
- So the movie reads the values by `prop_id`: `RollKinds` (a kind: its property, its values as
  the cards print them, weakest first), which `srp-lobby-tables` makes of the game data at every
  lobby build (`movie.json` `derived`; [possible-bonuses.md](possible-bonuses.md)). A new kind, a
  removed one or a retune needs no lobby edit. Kinds that share a property roll the same values;
  were they to differ, a bonus reads the kind that has its value.
- The card's value is compared with the cards' values, not with modifications.tsv's: an edit
  rounds a retuned card's text to its old decimals (`content_edit.py` `shown_value`), which made a
  top grade miss before (closed #3118).
- A build without the tables (the checks' `tools/checks/movie.sh`) has them empty: nothing is gold
  but a booster's bonuses, and no range shows.
- A property that does not roll is not in `RollKinds`: its most is read from `RollRows` (every
  modification: its property and value as the cards print them), the same build's table. A
  stronger modification of the property, or one that starts to roll, moves the gold with no lobby
  edit.
