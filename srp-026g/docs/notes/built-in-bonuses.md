# Built-in bonuses

An item's built-in bonuses are its `default_modifications`: the client adds them from the
config, the server counts them as held (a piece never rolls a kind it comes with,
`Modifications::candidates`; the one exception is a modification whose row says it stacks with a
built-in one, the ammo bag below).

The owner's rule (2026-10-29; the bonus cells of content-edit `armor.tsv`, once `built-in-bonuses-1.json`):

- Equipment only (items_dict categories 1-7: helmet, mask, body armour, back, pants, gloves,
  boots; premium copies too). Weapons keep their presets.
- Each built-in bonus of a kind that rolls (a row of it has a drop weight and changes more than
  wear) is raised to that kind's second-strongest strength (the rows by drop weight, commonest
  first): e.g. movement +2 % (rank four of +1/+1/+2/+2/+3 %), energy costs -8 %, regeneration +12 %, weight limit +4 kg, armour +5.
  Since 2026-12-04 a kind rolls three strengths (`three-grades-1.json`, [max-bonus.md](max-bonus.md)),
  so the second-strongest is the middle one, the same rows (`xxx3`): movement +2 % (of +1/+2/+3 %),
  energy costs -8 %, regeneration +25 %, weight limit +2 kg, armour +4.
  It only raises: a stronger one keeps its value (Pilgrim's regeneration +15 %, Nomad's movement
  +5 % and aiming -10 %).
- Why: a built-in +1 % lost to any roll's +5 %, and a kind the piece comes with cannot roll, so
  nobody wore those pieces.
- Kinds that never roll (item slots, artefact container, pocket size and capacity, boosters) stay.
  So do ammo bags, which roll one strength, +1 (below): a built-in +1 is that row, a built-in +2
  (1051, which does not roll) gives more.
- Held in `scripts/content-edit/armor.tsv` (a bonus cell is the modification's id); the content-edit
  test `test_each_built_in_bonus_that_rolls_is_one_of_its_kinds_two_strongest` checks every cell
  against `modifications.tsv`.
- The owner approved one exception on 2026-12-30. Whisper of Freedom gloves
  (`gloves/fr06_hands`) keep +8% chambering speed (1472). The check pins that cell and
  its value. Every other piece still follows the two-strongest rule, including other gloves.
- The exoskeleton suits come after it (docs/notes/exo-suits.md): the Duty suit gets the weight
  limit +5 kg and regeneration +15 %, the kinds' top rows.
- Owned pieces get it at once (defaults come from the config).

## Their order

Every item keeps its built-in bonuses in one order (2026-11-14, the owner: "it should be sorted
everywhere properly", ammo bags on top): what it carries (ammo bags, item slots, pocket capacity,
artefact container), then the body (weight limit, movement, energy costs, stamina and health
regeneration), the gun (accuracy, aim, reload, recoil), the rest.

- The card: the lobby's `BonusOrder.tsv` (`srp-026g/flash/lobby_menu/tables/survarium/data/`) lists
  the order by the property each line shows, and `ItemInfoRenderer` puts every built-in line in it:
  the item's own and what a skill adds to it (an oxygen tank's, `MatchEffects.tankBonuses`). A line
  whose property has no row stops the card, never goes last; srp's `modifications::tests` holds every
  modification's property to a row (an `#[ignore]`d one on a built server data file, srp's own
  modifications too), and the weapon-details harness the tank's card.
- The data: the bonus columns of `STATS['armor']` and `STATS['boosters']` in `content_edit.py` are in
  the same order; the table edit sorts each item's `default_modifications` by them (kinds without a
  column after them, as they were) and `--check` reports a list out of it. The wiki's "Comes with"
  lists it so.
- 2026-11-23 (the owner: "oxygen tanks arti slot is now inconsistent"): Tank Container's line was
  added to the tank's card after the data's sorted list and the other tank skills' lines, so it went
  last; since then the card orders its lines itself.

## What a line does

The owner, 2026-12-10: "in lobby ui each armor should really show when hovering over it what it
does" (he had not known that several vests come with slow from bullets, nor that some protect the
arms less).

- **The card is the hover.** Pointing at an item anywhere in the lobby (the inventory and the shop,
  a kit slot, the craft and modification windows, the results screen, another player's kit) shows
  the item card (`ItemInfoRenderer`, the inventory's `InventoryItemHint`): its armour (a line a zone
  where the zones differ, `armour-zones-1.json`), every built-in line with its value in the order
  above, the rolled lines. Checked on the live rows (rev 90's game data, 273 armour items): every
  built-in modification of every piece has its card property, its text and its row in
  `BonusOrder.tsv`, so no line is missing.
- A set's bonus stays off a piece's card: the kit's set mark shows it ([set-bonuses.md](set-bonuses.md)).
- **A line says what it does on hover**: one dictionary text a property, a few words, all 12
  languages (`BonusOrder.tsv`'s `tip`, `st_srp_bonus_tip_*`; `ModificationRolls.explain`), shown as
  the game's text tooltip (`SrvProfileTipRendererStyled`, the reroll window's range tip's). Nothing
  takes space on the card.
- **Reaching the lines.** Only the card's lines take the pointer; the rest of it lets the pointer
  through to the rows and slots under it, as the whole card did. Leaving a row or a slot (the
  inventory's, the shop's, the kit's, the craft window's), its card stays 0.4 s (`CARD_LEAVE`) and
  for as long as the pointer is on its lines (or the compared card's), then goes
  (`LobbyMenu.leaveItemHint`). A press on a line does nothing. The modification and upgrade windows'
  item cards, a round's card and the results screen's go at once, as before; the floating card of
  another player's kit (the game's own tooltip) follows no pointer, so its lines are not hovered.
- `scripts/weapon-details/` (the Molot UM-2 vest on its live rows: every line, each line's tip, the
  pointer only on the lines, a line's tooltip shown) checks it.

## Rolled kinds of srp's

The owner, 2026-11-29: three new kinds on armour (and a fourth, the trousers' backpedal speed,
below), each rolled only on its slot, five strengths at the stock kinds' drop weights (10, 8, 6.4,
5.12, 4.096; three since 2026-12-04, the table's last three ids at 10, 8, 6.4, `three-grades-1.json`;
`xxx1`, `xxx3`, `xxx4` for back armour, whose values repeat), each with its own icon (cells 22-25 of the lobby's modifiers atlas,
`flash/lobby_menu/cells.tsv`). Content-edit `armour-bonuses-1.json` adds the rows,
their card properties and each piece's key at 0 (the item cook skips a modifier whose key the config
lacks); `modifications.tsv` holds their values, `armor.tsv`'s `mods` who rolls them.

| Slot | Kind (type) | Ids (since 2026-12-04) | Strengths | Player modifier | Card |
|---|---|---|---|---|---|
| Body armour | Slow from bullets (45) | 1362-1364 | -10, -12, -15 % | 42 `artefact_synergy` | 179 `st_srp_hit_slow` |
| Boots | Movement while aiming (46) | 1372-1374 | +4, +5, +6 % | 20 `movement_speed_when_aiming` | 180 `st_srp_aim_movement` |
| Trousers | Crouch-walk speed (47) | 1382-1384 | +8, +10, +12 % | srp's `srp_crouch_speed` (patch 229) | 181 `st_srp_crouch_speed` |
| Trousers, backpacks | Backpedal speed (48) | 1392-1394 | +8, +10, +12 % | srp's `srp_backpedal_speed` (patch 229) | 182 `st_srp_backpedal_speed` |
| Body armour, backpacks | Explosion damage (49) | 1402-1404 | -10, -12, -15 % | srp's `srp_blast_damage` (patch 229) | 183 `st_srp_blast_protection` |
| Boots | Quiet steps (50) | 1412-1414 | 10, 12.5, 15 % | srp's `srp_quiet_steps` (patch 229) | 184 `st_srp_quiet_steps` |
| Vest, backpack | Back armour (52) | 1431, 1433, 1434 | +1, +2, +3 (x100) | `hit_params/back/hit_types/ranged/armor` (no exe change) | 186 `st_srp_back_armor` |
| Backpacks | Ammo crate refill time (54) | 1452-1454 | -15, -20, -25 % | srp's `srp_crate_refill_time` (patch 229) | 188 `st_srp_crate_refill_time` |
| Gloves | Chambering speed (53) | 1472-1474 | +8, +9, +10 % | 21 `chamber_a_round` (no exe change) | 191 `st_srp_chamber_speed` |
| Weapons | Silver received (35) | 1230 | +10 % | none: srp's pay (`items_rules::kit_bonuses`) | 126 `st_money_modifier` |
| Body armour, trousers | Experience received (36) | 1240 | +20 % | none: srp's pay | 127 `st_experience_modifier` |
| Body armour, trousers of a faction | Reputation with it (37-40) | 1250, 1260, 1270, 1280 | +50 % | none: srp's pay | 128-131 `st_*_rep_modifier` |

The five oxygen tanks (back/edge_back_3, ren_back_3, ren_back_5, scavenger_oxygen_1, scavenger_oxygen_2) roll the backpacks' four kinds too, backpedal speed, explosion damage, back armour and ammo crate refill time (the owner, 2026-12-14: "oxygen tanks should allow roll more modifiers like other backpacks"): their `armor.tsv` masks take characters 48, 49, 52 and 54, and the four kinds' edit lists give their configs the keys at 0.

- **The pay bonuses roll** (the owner, 2026-12-07: "let's make the + to silver modifier rollable on
  weapons"; experience "for equipment", body and legs, "it should just be 20% and that's it";
  "make equipment of a specific faction able to roll +50 % [reputation] for that faction", "like
  they are built-in on premium already", "only on body and legs"). The premium copies' own
  bonuses, the game's rows, become rolls as they are: one strength a kind, its id, value, card
  line (with the faction's name for reputation, in all 12 dictionaries) and icon (66 to 70).
  `modifications.tsv` gives each the drop weight 6.4, the single-strength armour roll's (the ammo
  bag's), no edit list. The masks: every gun of `weapon-stats.tsv` takes 35 (character 34); every
  body armour and pair of trousers of `armor.tsv` takes 36 and the type of its own faction
  (`parameters/faction` of its config: 1 Scavengers 37, 2 Black Market 38, 3 Renaissance 39,
  4 Fringe Settlers 40); the seven of no faction experience only. No other slot rolls them.
  - **They fit as rolls**: every item that holds one (the 22 guns and 27 jackets and trousers whose `start` in
    `items.tsv` names it, and the plain items the retired ones became) takes its type, its
    faction's for reputation, so the load keeps them (`retired_rolls`). One of a type an item:
    a premium copy holding one rolls no other of its kind; a reroll of it offers other kinds (its
    kind has no other row).
  - **How rare**: a kind of one row at 6.4 beside the others' 24.4: on a rifle of 9 kinds silver
    is 2.8 % of a roll; experience and reputation on a jacket about as rare.
  - **How it pays** (session `rewards`, unchanged): each kit column's silver, experience and
    reputation with the account's quest faction times the sum of its worn items' bonuses (an item
    once, `items_rules::kit_bonuses`), the results screen's equipment block; another faction's
    reputation adds nothing. Of the rows (kills, help, activity) and the floor's top-up; never of
    the 30,000 for staying, the daily bonus's second pay or the quests. The most a kit gets: two
    guns +20 % silver, a jacket and trousers +40 % experience and +100 % reputation with their
    faction, what two premium guns and a premium jacket and trousers gave before; no new cap.
    The same base rates apply against bots. A forfeited or private match pays nothing.
  - Roulette, Pistols and Arms Race pay none (their kits are not the account's); bots are not
    paid.

- **Chambering speed on gloves** (the owner, 2026-12-06: "Chambering time reduction gloves!"):
  `gloves-chambering-1.json`, every pair of `armor.tsv`'s 35 gloves (masks to 53 characters). The
  game's own modifier 21 (skill 103's), which the chamber state already reads: its clip plays at
  length / `chamber_a_round_time` x max(0, 1 + S21) (0x30E55B) and the next shot waits for its end,
  so a bolt or pump weapon's chambering takes `chamber_a_round_time` / (1 + S): -7.4, -8.3,
  -9.1 % at the three strengths (the Mosin's 1.8 s: 1.667, 1.651, 1.636 s). The card says the
  speed, as the gloves' reload speed does (property 191 like 114; the line is S itself, so
  `modifications.tsv`'s one ratio of text to value holds and the Alt card's chambering reads it,
  `PlayerModifier.BY_ARMOUR_PROPERTY`); the stock chambering icon 37 (the weapons' chambering
  rolls'). The bots follow it (`bots::guns::Factors::chamber_speed`), though no bot kit rolls it.

- **Ammo bags on body armour** (the owner, 2026-12-06: "body should allow rolling +1 ammo"): the
  game's own type 17, which never rolled (drop weight 0). `modifications.tsv` gives 1050 (+1) the
  drop weight 6.4, a kind's strongest row's, and it is the kind's only row that rolls (1051, +2,
  stays built-in only): a body armour of 12 kinds rolls it 2.3 % of the time, an ordinary kind 8.9 %
  (6.4 of 6.4 + 24.4 x 11); 7.5 % of the pieces upgraded three times hold it. Every body armour's
  mask takes the type (the stock masks did); the trousers' (57) and the backpacks' (19) stock masks
  took it too, and `armor.tsv` takes it out of the trousers' and of some backpacks' (below). The lobby counts
  a kit's bags over each worn item's built-in and own modifications
  alike (add_item_kit_parameters 0x2F7470, the row's `lobby_info/ammo_bags`), and so does the server
  (`KitLayout`); a match reads no bags, only the kit's ammunition. A bag rolled onto a piece a kit
  wears counts as one the piece brings when put on: the kit's ammunition grows into it (as far as
  the rounds owned go), and the lobby is sent the kit at once ([one-pocket-a-type.md](one-pocket-a-type.md),
  "A pocket follows its size"). Rev87 sent nothing: the lobby showed the bag, and the kit's
  ammunition took it, only after the piece was put on again. Rolled away, the kit's ammunition
  comes down to the bags left, as when the piece is taken off.
- **It stacks with a built-in one** (the owner, 2026-12-06: "ammo +1 should be rollable on items
  which have builtin ammo"): the 26 body armours that come with ammo bags (21 with +1, 5 with +2,
  both exoskeletons among them) roll the +1 too (2.3 % of a roll on the 16 of 12 kinds, up to 3.2 %
  on the Freedom exoskeleton's 9), and hold it beside their own: +1 and +1, or +2 and +1, three
  bags more than the player's three. The rule is the row's, not an id
  in code: `modifications.tsv`'s column `stacks` writes `srp_stacks_with_built_in` into the row
  (srp's key; the game does not read it), and srp rolls such a modification onto an item that
  comes with one of its type (`Modification::stacks_with_built_in`, `Places::has`); every other
  kind stays out of a piece that has it built in, and among an item's own modifications there is
  still one of a type. The rows of a kind that roll all stack or none does (the lobby's tables are
  by kind; `lobby_rolls` refuses a kind that mixes). The rolled one is the item's own: the eight
  built-ins an item holds at most ([exo-suits.md](exo-suits.md)) are not involved. On the card
  ([max-bonus.md](max-bonus.md)): the rolled +1 gold, a built-in +1 gold, a built-in +2 green, the
  tooltip's sum (+2 or +3) green. Trousers do not roll it, with or without bags of their own (16
  pairs come with some).
- **Ammo bags on backpacks** (the owner, 2026-12-19: "backpacks should be able to roll +1 ammo if
  they don't have ammo"): the 18 backpacks with no ammo bag built in roll 1050 (+1), their `armor.tsv`
  masks with the type (character 17): 4.2 % of a roll on those of 7 kinds, 5.0 % on the three of 6
  (`bm_back_1`, `scavenger_back_8`, `eq069_leagues_back_2`), 3.6 % on the Pilgrim container's 8; each
  other kind 16.7 → 16.0 %, 20 → 19.0 %, 14.3 → 13.8 %. The five with bags of their own
  (`eq046_bm_back_10`, `eq046_edge_back_6`, `eq069_leagues_back_5`, `ren_back_1`,
  `stk2_novice_026_back`) do not, nor the Zarya tank (`ren_back_3`) and the Duty exoskeleton's back,
  which have one built in too. The four oxygen tanks without a bag (`edge_back_3`, `ren_back_5`,
  `scavenger_oxygen_1`, `scavenger_oxygen_2`) roll it as well (the owner, 2026-12-19: "sure"); the
  shares above are the 14 others'. A rolled bag on a backpack counts, grows and is trimmed as on body
  armour (above): `KitLayout` sums every worn item's bags whatever its slot.
- **The Backpack for ammo** (`eq046_bm_back_10`, level 15; the owner, 2026-12-19: "backpack for ammo
  should be buffed", not by more bags; the kind his "your pick"): pocket depth +1 built in (1170).
  It had a pocket and two bags at 4 kg; the Soldier's backpack (`eq069_leagues_back_5`, level 14) has
  the same with depth +2 at 8 kg. With the whole Heavy armour set (depth +1) it reaches the
  Soldier's +2.
- **Who rolls them.** Every body armour, pair of boots and pair of trousers of `armor.tsv` (61, 40, 57):
  all of a slot rolled the same kinds before, the Duty and Freedom exoskeletons' pieces included, so
  theirs get the new kind too. An item's mask character `type - 1` (`modifications.rs`): the vests'
  masks end `100001` (45 and 49), the boots' `000001`, the trousers' `0000001`. Types 42 to 44 are others' (44 the
  Artifact-master's mark, 42 and 43 #2129's).
- **Backpacks** (the owner, 2026-12-03): the 19 backpacks that rolled regeneration (type 21) roll
  backpedal speed and explosion damage in its place (masks ending `0000000011`, each pack's key at 0
  in both edit lists); the five oxygen tanks and the Duty exoskeleton's back never rolled
  regeneration and roll neither. Each sums with the trousers' or the vest's roll (srp modifiers are
  the kit's sum): at most +24 % and -30 %.
- **How an armour piece's modifier reaches the kit.** The cooked config's 68 `_modifier` floats become a
  node each (armor::armor 0x33EAA0, all 0x44 indices) that armor::add_modifiers (0x33F3A0) links into
  the kit's list of that index (kit +204h + index x 14h), where the getter (0x2D5AE0) sums them with
  the kit's float, as a Spring's nodes are.
- **Slow from bullets.** Patch 54's stagger (0x2DBCD0) scales the recent hits' stopping power by the
  getter on list 42, max(0, 1 + S): -15 % is 0.85 of the slow; an active Spring's -1 still takes it
  away. Unflinching (patch 94, `medical_skills.rs` `stopping_power`) multiplies after it.
- **Movement while aiming.** base_player::movement_speed (0x2DBB50) took, aiming, the lower of
  v x (1 + S4) and v x (1 + S4 + S20): a bonus on 20 never counted (Battle stance's +4 % a rank did
  nothing). Patch 228 keeps the second (`movement.aimed` 0x2DBC42): the boots' roll and Battle stance
  speed aiming up, a slow on 20 slows as before. #2958 temporarily disabled this after revision 76.
  Match 0x22ae4ed7 at 25.400 s reproduced a missed shared Spring refresh with the same skill
  and boot values on both clients. The player snapshot now carries the shared movement
  sample used to decide when to refresh those animations. See [the replay comparison](artefact-skills.md#shared-spring-movement-at-25400-ms).
- **Crouch-walk speed.** No modifier of the game's 68 is per state and none is free, so the
  trousers carry it on srp's own modifier `srp_crouch_speed_modifier` (exe patch 229,
  `srp-modifiers.md`): the kit's value is what its linked items carry, as the game's own lists are.
  At `movement.ratios` (0x2DBB93, after both of 0x2F0980's picks) the six crouch states' desired and
  minimal ratios (`player/movement_speed/*/crouch_*`: a crouched posture, a direction that moves,
  not the sprint) are times 1 + that value; standing still, walking and the sprint keep theirs.
  (The first version packed it into modifier 37's fraction beside the Artifact-master's mark; both
  are srp modifiers now.)
- **Backpedal speed.** The owner, 2026-11-29: a fourth kind, the trousers' second, "for retreating
  while shooting" (edit list `backpedal-speed-1.json`, icon cell 25; no item has it built in yet:
  armor.tsv's `backpedal` column is empty). srp's modifier `srp_backpedal_speed_modifier`; at the
  same `movement.ratios` the four backward states' ratios (`walk_back`, `walk_aim_back`,
  `crouch_back`, `crouch_aim_back`: 0x2F0980's back heading, directions 24, 25, 30, 31, 36, 37 of
  its table 0x2F0A34) are times 1 + that value, a crouch back times both factors. The sprint has one
  state, `sprint_fwd`, which 0x2F0980 takes for the mode 3 whatever the direction: no sprint goes
  back, so none takes it. The jumps' landing states (`jump_on_site_landing_back*`) are not this
  function's and keep theirs.
- **Explosion damage** (the owner, 2026-11-29: "blast protection", grenade and explosion damage
  -5..-15 %; content-edit `blast-protection-1.json`, icon cell 26). Armour cannot carry it: a blast hits
  each bone with piercing 1 (bullet_manager::explode pushes `fld1`, 0x339853, into hit_info +38h,
  which hit_body_part hands hit_by_type as P), so D x (1 - clamp(A - 1, 0, 1)) is D for every armour
  of 1 or less, explosive armour (and the stock armour roll's) included. So it is srp's modifier
  `srp_blast_damage_modifier` (patch 229): at `medical.hit` (after Blast Drill) an explosive hit's
  damage, before armour, is times max(0, 1 + the victim's kit's sum), on every body part: grenades and
  explosive traps alike, anyone's, the wearer's own too. Every body armour rolls it (mask character
  48); no item has it built in (`armor.tsv`'s `blast` column).
- **Quiet steps** (the owner, 2026-11-29: "your footsteps are heard 5/10/15 % less far away"; five
  strengths between his 5, 10 and 15 %). Its own edit list `quiet-steps-1.json` (the row, card
  property 184, each pair of boots' key at 0), icon cell 27 (two prints and fading waves); every pair of
  boots rolls it (the mask's character 49), and armor.tsv's `quiet_steps` column holds a built-in one
  (no item has it yet). Patch 259 plays the wearer's step sounds 1 / (1 - q) times as far from each
  game's listener, so they are heard 1 - q as far (`footsteps.md`, "Quiet steps").
- **Back armour** (the owner, 2026-12-03: backpacks lose their regeneration roll and get small kinds
  of their own). All vests can also roll the three grades, including premium variants and both exoskeletons. Content-edit `back-armour-1.json`, icon cell 29 (a pack with a shield on it); the
  stock armour roll's strengths and drop weights, on the back hit box's bullet armour only. A backpack
  had no `hit_params`, so each of the 19 with this roll (not the oxygen tanks, not the Duty
  exoskeleton's pack) gets `hit_params/back/hit_types/ranged/armor` 0 (armor.tsv's `back` column 0) and
  rolls type 52 (its mask's character 51). The client sums a box's armour over every worn item
  (`armor::on_holder_assigned`, armour-params.md), so the roll adds to the vest's back. A hit on `back`
  is cut by its armour in `hit_by_type` (0x32A058..0x32A0AC, the damage written in place) and
  `apply_damage` (0x33FA80) routes that cut damage, x1 to `body` and x1 to `pain`, through
  `hit_by_type` of each pool with piercing 0; the pools have no armour (`human_hit_params` and no item),
  so the pain needs no key of its own: a pain armour would cut the pain of every hit, wherever it lands.
  Example: AK-74M with 7N6M (D 0.5, P 0.3) on the back of a level-15 vest of 0.85: 0.5 x (1 - 0.55) =
  0.225 to the body and to the pain; with +3, 0.5 x (1 - 0.58) = 0.21 (still 5 back hits to empty a pool).
- **Ammo crate refill time** (the owner, 2026-12-03: "refill time in ammo crates", deliberately
  weak). Edit list `crate-refill-time-1.json` (the rows, card property 188, the key at 0), icon cell
  30 (a crate with a cartridge and a stopwatch). The 19 backpacks that roll regeneration roll it
  (mask character 53; not the oxygen tanks, not the Duty exoskeleton's); none has it built in (no
  armor.tsv column). The crate's 3 s (`resupply_time_in_ms`) times 1 + the kit's sum
  (`srp-modifiers.md`). The bots hold the use key 3.2 s whatever they wear (a hold past the end
  starts nothing).
- The lobby's gold for the strongest roll and the reroll window's range come from the built data
  (`RollKinds`, [max-bonus.md](max-bonus.md)): these kinds have them like any other.
- Checked: `tools/check movement-bonuses` and `srp-modifiers` (Unicorn, both exes), the content edit over rev 75's
  configs. Not played. The backpedal speed: not checked yet (none run, the owner's word: at the
  release), not played.
