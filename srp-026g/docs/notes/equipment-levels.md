# Three equipment levels

All qualifying matches pay at the old level 15 rates. Pick the gear and play style you enjoy.
For an equipment reward, the game rolls the level first, then picks a category and an item
available at that level. A results card makes a fresh roll with the same odds.

| Level at entry | Original grades | Equipment drops | Pistols |
| --- | --- | --- | --- |
| 1 | Starter and 1–6 | 90% level 1, 10% level 2 | TT-33, PM, Colt M1911, Fort 17 |
| 2 | 7–10 | 90% level 2, 10% level 3 | APS, CZ 75, MP-443 Grach, Colt Python |
| 3 | 11–15 | 100% level 3 | Beretta 93R, Glock 17, Mauser M.712 |

Cosmetics keep their own odds and ownership checks. A qualified finish still pays 30,000
silver on top of the rows. The same base pay applies to players and bots as opponents.
Daily bonuses and quests retain their eligibility rules. Private matches remain unpaid.
Bot matches still require participation and a finish. Account XP, skills and faction ranks
are separate from equipment level.

## What counts

- Your highest playable kit sets your level. Ammo in a loaded slot counts too. The new
  pistol grades and their matchmaking grades agree. The M1911's standard ammo fits level 1.
- The lobby records each player's level when they join, including late arrivals. Rejoining,
  changing a preset or opening a card after the match preserves that level.
  An older report without this field uses its recorded match grade.
- Rooms use the rounded average of the players' levels for the match label. Team balancing
  uses the highest equipment level and combines the old K/D rows within each level.
- The original grade stays in item configs, craft prices, history and the native protocol.
  A match uses the grade cap 6, 10 or 15 to encode its level. An uncapped room still uses 0.
  No item, account or historical record needs rewriting.
- Inventory filters are `+1`, `+2` and `+3`. Multiple levels combine, so `+2 +3` includes both.

## Balance checks

`tools/check weapon-balance` reads the content tables with the calculator's compatibility
list. It checks the three pistol pools and compares each pistol with the armour available
at its own level. For every ammo pair it checks the level of the loaded kit. An upgrade
must give a measurable benefit against gear one level higher. Same-level alternatives need
a tradeoff in the damage model or distinct pellet or timing mechanics. The model uses
standard gear and ideal inputs. It cannot predict player accuracy or win rates.

## Vest protection by zone

Each level has a vest with a reinforced back and one with a stronger chest and lighter
sleeves. The table gives base ratings before rolls or set bonuses. The vest's arm
rating covers upper arms and forearms. Gloves determine hand protection.

| Level | Vest | Chest | Back | Arms | Visible detail |
| --- | --- | ---: | ---: | ---: | --- |
| 1 | Hunter (two-piece set) | 40 | 66 | 46 | A shell covers the back from shoulders to belt. |
| 1 | Corsair | 63 | 55 | 30 | Metal front panels end at the leather sleeves. |
| 2 | Pathfinder | 60 | 82 | 65 | A broad rear panel sits under two rows of metal eyelets. |
| 2 | Sokol (Scout set) | 73 | 64 | 39 | The vest ends at the shoulders, leaving plain yellow sleeves. |
| 3 | Leshy | 73 | 91 | 77 | A grid of panels covers the back below the fur collar. |
| 3 | Nomad | 89 | 76 | 55 | A large rigid plate covers the chest. The sleeves are fabric below the shoulders. |

Biker, Survivor and Loner now protect all three zones equally at 43, 46 and 60 respectively.
The [other Hunter](equipment-buffs.md#which-hunter) with the wolf pelt keeps 53 on
all three zones. Army keeps 70 on both chest and back and 1 on the arms. At level 2,
Shturm keeps 70 across all three zones. The back rating belongs to the vest. Pathfinder’s
radio pack can hide most of the panel, so check the back rating on the vest card.

The audit models chest hits separately and also samples each vest zone equally
(chest, back and forearm). Actual hit frequencies depend on play.

| Distance | Zone sample | Level 1 median | Level 2 median | Level 3 median |
| --- | --- | ---: | ---: | ---: |
| 10 m | Chest | 196 ms | 200 ms | 240 ms |
| 10 m | All three equally | 192 ms | 200 ms | 240 ms |
| 20 m | Chest | 213 ms | 214 ms | 250 ms |
| 20 m | All three equally | 200 ms | 214 ms | 250 ms |

Three two-shot weapons need a reload against Army's chest or back at 40 and 70 m in the model.
The audit counts those cases separately from times within one magazine.

## Changing levels with ammo

When you equip a weapon, the lobby prefers compatible ammo at the active
kit's level. A level 2 weapon in a level 3 kit gets level 3 ammo if you
own at least one full clip. Otherwise the lobby tries lower levels first.
If every available choice raises the kit's level, it picks the smallest
increase. The ammo panel still lets you choose a different type.

Patch 397 reads the two weapons after the move, plus the active kit's
armour and occupied pockets. The outgoing weapon and the eight ammo
slots being cleared do not set the target. Loaded ammo still counts for
matchmaking. The original preference for the lowest item grade breaks
ties within a public level, then inventory order decides.

The two comparisons at 0x289F05 and 0x289F77 run after the game's
compatibility check. A stack too small for one clip is skipped before
the native code can clear an earlier choice. The game still divides
the bags and sends the usual inventory moves. `tools/check lobby-inventory-native`
exercises this inventory scan in Unicorn.

The table shows the level of the weapon and its selected ammo. Other gear can raise the kit further.

| Weapon | Level 1 | Level 2 | Level 3 |
| --- | --- | --- | --- |
| Vityaz, MP5 | Parabellum | 7N21 | 7N31 |
| CZ 75, MP-443 Grach | — | Parabellum or 7N21 | 7N31 |
| PP-2000 | — | 7N21 | 7N31 |
| AK-74N | — | 7N6M or 7N10 | 7N22 |
| AKM, AKMSU, SKS, SOK-94 | 7.62x39 | 7N23 | — |
| FN FNC | — | Standard | FNC III |
| H&K UMP45 | — | .45 ACP | .45 ACP +P |
| RPD | — | 7.62x39 RPD belt | 7N23 belt |

FNC III is exclusive to FN FNC, .45 ACP +P (2269) to the UMP45 and the 7N23 belt (2276) to the RPD
and its bipod form. The two new ones copy their standard round with armour piercing x1.2 (the belt also
flies at 725 m/s, as 7N23 does); each is sold where its standard round is, at the same rank. With it
the weapon needs no more hits against level 3's median vest than level 3's own weapons of its class
([three levels](three-level-play.md), section 10). The level 2 bot flanker takes 7N21 with its
PP-2000. All existing ammo choices remain compatible, including saved kits with 7N31 that now enter
level 3.

At level 3, the VSSK keeps its timing tradeoff. The Groza has three choices at that level. PAB-9
favours close-range damage, SP-5 retains more damage at distance (since the three levels it flies at
600 m/s, as it does for the VSS and VSK-94) and SP-6 favours armour penetration.

The content sources include `weapon-stats.tsv`, `ammo.tsv` and `ammo-levels-1.json`. Release builds regenerate the
site's calculator data and wiki catalogue from the packaged game data.
