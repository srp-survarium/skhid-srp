# Equipment and fight length at levels 1–6 and 7–10

Since [three levels, three games](three-level-play.md) (2026-12-17) chest protection is **20–50**
in the low band, 0.21d's range, and **45–75** in the middle band; the bands overlap. In the low
band Corsair leads on chest, the Hunter jacket on back, and Army ties both. In the middle band
Sokol from the Scout set leads on chest, Pathfinder on back and Shturm has 72 on all three zones.
Primary damage rises by 5% at levels 1–6 and 2% at levels 7–10, rounded to the
nearest point on the 100-point scale. The [weapon table](../../scripts/content-edit/weapon-stats.tsv)
changes 36 distinct primaries and 15 retired copies. The [weapon change list](weapon-bands.md)
covers the seven handling changes, the two new camera paths and the
[playstyle checks](weapon-bands.md#playstyle-checks). Starter gear at level zero,
sidearms, ammunition, levels 11–15, prices, matchmaking and roll masks stayed as
they were during the initial buff pass. See [the three-level changes](equipment-levels.md)
for later adjustments, including level 3 vests. A primary keeps its new damage even in
a higher-level kit.

A piece keeps its built-ins in a mixed kit. Each of the 29 sets below grants one extra
effect while complete. For bonuses with several roll strengths, the set gives the smallest roll,
and with it a set may equal the best mixed kit of its level on its own playstyle's measure, never
pass it ([three-level-play.md](three-level-play.md#6-set-bonuses) section 6).
An extra pocket comes from a piece. Extra **depth** gives one more unit in each pocket.

## How the three bands play

The design goal is quick, fragile play at 1–6, a choice of play styles at
7–10, and longer fights with specialized builds at 11–15. These are estimates
from game data. The bands group the items for comparison. They do not restrict
what a player may equip in a live match.

### Roster

Each primary in the revision 98 game calculator counts once, by its own item
level. The counts exclude sidearms, level-zero starters and duplicate editions.
These are the choices introduced in each band. Lower-level items remain usable.

| Levels | Primaries | SMGs | Shotguns | Assault rifles | Sniper rifles | Machine guns | +5% movement while held |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1–6 | 20 | 7 | 6 | 5 | 2 | 0 | 9 |
| 7–10 | 16 | 3 | 3 | 7 | 2 | 1 | 3 |
| 11–15 | 30 | 3 | 3 | 15 | 5 | 4 | 4 |

### Fight length before the three-level pass

These measurements predate the Army vest and ammo changes. See
[Three equipment levels](equipment-levels.md) for the updated comparison by vest zone.

| Levels | Median at 10 m | Median at 20 m | Median at 40 m | First shot ends the fight at 10 m |
|---|---:|---:|---:|---:|
| 1–6 | 192 ms | 200 ms | 300 ms | 34% |
| 7–10 | 200 ms | 214 ms | 277 ms | 14% |
| 11–15 | 240 ms | 250 ms | 300 ms | 3% |

With only the armour buffs, the 20 m medians were 240, 248 and 250 ms.
The primary changes bring the low band back to its original 200 ms at
20 m. The middle band keeps a mix of fast and durable matchups and has
the shortest median at 40 m. At 10 m, fragility shows most clearly in
the share of fights that end on the first shot.

The `weapon-balance` check pairs each primary with each standard vest in
its band (440, 128 and 510 pairs). The [damage calculator](../../scripts/damage-calc/engine.js)
and [balance audit](../../scripts/weapon-balance/audit.test.js) use the
calculator's initial ammo choice, the cheapest compatible one, and full
health with no rolls or skills. Every shot hits the front torso, including
all pellets. Timing runs from the first hit to the last at nominal cadence.
It excludes aim time, misses, recoil, healing and network delay. The original
numbers use the armour and weapon tables at `d2bae22fc4`.

The ordering depends on the ammo mix. As a sensitivity check, taking the
highest-level compatible ammo and starting shotguns on their multi-pellet
choice gives 20 m medians of 200, 200 and 240 ms. The averages are 186,
228 and 263 ms. The first two bands can tie on the median. This estimate
uses the full roster and skips the shop, faction and kit filters used for
a real draw.

### Crossing the map

For a fixed comparison, start with full stamina, sprint 75 m and check
whether there is enough stamina left for one jump without a rest.

| Levels | Complete sets with stamina for the jump | What this lets a player do |
|---|---:|---|
| 1–6 | 19 of 21 | Most sets can take a long route and still clear an obstacle. Hunter and Novice need a pause with this load. |
| 7–10 | 4 of 8 | Viper and Warrior can make the crossing. Scout and Explorer can make it with active oxygen. |
| 11–15 | 4 of 17 | Light sets and Freedom can make the crossing. Five heavy sets exceed their sprint limit with this load. |

This compares the required pieces of each set plus 6 kg of other items
with no movement modifier. Unrequired slots stay empty, which favors sets
with fewer required pieces. The model uses [steady sprint speed and stamina
costs](stamina_and_modifiers.md), level ground, no damage, no objective in hand
and no rolls. The only skills are the tank skills on sets that include a tank.
Deep Breaths cuts sprint cost by 40%. The crossing takes less than 20 seconds,
so Oxygen Rush has yet to start. With 4 kg of extra gear the counts rise to
21, 5 and 6. With 8 kg they stay at 19, 4 and 4. A timed map run would also
include turns, slopes and acceleration.

## Which Hunter?

Both Fringe sets are called Hunter in the lobby. The level 3 jacket and pants
(`hunter_jacket`, models `edge_fighter_02`) are the two pieces from
[equipment-029](../../scripts/equipment-029/items.tsv). They get an artifact container
on the jacket and a faster search together. The shell on the back identifies the
version with 25 chest, 50 back and 30 arm protection.

The level 6 set (`hunter`, models `edge_hunter_01`) needs the hood, Malachite respirator,
jacket, Dar 2M container, pants and boots. Its **+1 pocket depth** takes its two pockets
from one unit each to two, before skills. Any gloves work. Swapping out the Dar 2M loses
the set bonus even if the replacement has its own depth bonus.

## Tradeoffs to try

- The level 4 Novice pack adds a pocket, one unit of depth and an ammo bag. With
  the complete Novice set, that gives three pockets of two units and four ammo bags.
- The level 6 Paratrooper pack gives two pockets at 2.5 kg. It trades depth for
  variety. In the level 6 starter preset, the Army kit with this pack can carry
  four different items, one unit apiece. Hunter can carry two units of each of two
  items. Both kits still start with the same supplies.
- The protective suits carry no artifact container: Chemical protection's vest has none and
  OZK-UV's whole set gives −6% sprint cost. OZK-UV's quieter boots still work if you swap the
  rest for heavier pieces.
- Watchman already has three pockets of three units. Its 4 kg pack now restores stamina
  faster and carries an artifact container, and the whole set adds 1 kg to the carry limit.
  The lighter Bundeswehr pack keeps the same pocket space at 0.5 kg but loses those perks.

## Back equipment at levels 1–6

These are the built-in bonuses on each piece, before skills, rolls and set bonuses.
Each extra unit of depth applies to every open pocket. Every pack and tank here can also roll
+1 ammo bag (the two packs that shorten the respawn time, at levels 9 and 14, do not).

| Level | Item | Weight | Pockets | Depth | Other benefits |
|---:|---|---:|---:|---:|---|
| 1 | Backpack with container | 3 kg | — | +1 | +1 artifact container |
| 3 | Marodeur container | 5 kg | +1 | +1 | +2 kg carry limit |
| 3 | Oxygen tank | 6 kg | — | — | 30 s of oxygen, +8% stamina recovery |
| 4 | Novice's backpack | 4.5 kg | +1 | +1 | +1 ammo bag |
| 5 | Medic's bag | 4.5 kg | +1 | +1 | −12% blast damage |
| 6 | Paratrooper backpack | 2.5 kg | +2 | — | Lightest pack in the band |
| 6 | Dar 2M container | 6 kg | — | — | +2 artifact containers |

## Oxygen tanks with full skills

Assume Tank Container and both ranks of **either** Tank Pocket or Tank Depth.
Every tank below adds one artifact container from Tank Container. The two right
columns count just the extra storage from that tank and the chosen skills,
before the kit limit of six pockets of five units each. A depth bonus applies
to every open pocket. Other gear, rolls and whole-set bonuses are separate.

| Level | Tank | Weight | Oxygen | Built in, even without skills | With Tank Pocket | With Tank Depth |
|---:|---|---:|---:|---|---|---|
| 3 | Scavengers’ Oxygen tank | 6 kg | 30 s | +8% stamina recovery | +1 pocket | +1 depth |
| 8 | Zarya 4N | 4 kg | 50 s | +1 ammo bag | +2 pockets | +2 depth |
| 8 | Breeze | 4.5 kg | 80→100 s | — | +2 pockets | +2 depth |
| 14 | UKV-1 | 6 kg | 120 s | — | +2 pockets | +2 depth |
| 14 | Double cylinder | 7 kg | 140 s | — | +2 pockets | +2 depth |

Storage stays available even when the tank is empty. A level 1–6 tank can use
one rank of the chosen pocket skill. Switching to a higher-level tank restores
the second rank if learned. The level 14 tanks are unchanged.

At level 8, Zarya offers an extra ammo bag and weighs half a kilo less.
Breeze gives twice as much time with Steady Breath and Deep Breaths.
Both tanks give up to +2 depth with Tank Depth. Wearing the complete Explorer
set with Breeze adds an artifact container from the set.
With uninterrupted use, Oxygen Rush starts or refreshes at 20, 40 and 50
seconds on Zarya and at 20, 40, 60, 80 and 100 seconds on Breeze. Running
out exactly on a 20-second interval triggers it once.
See [technical skills](technical-skills.md).

## Reading the tables

Armour uses the points shown on the card. Only changes from the stock game to now are
listed. Vest armour covers the front and back, and the forearms unless listed separately.
The last column needs the whole set. The other changes work on their own. Quieter steps
reduce the distance at which footsteps can be heard. Slowing and stamina loss refer to hits.

## Levels 1–6

| Level | Set | Armour and isolation | Added to pieces | Whole set |
|---:|---|---|---|---|
| 1 | Animal skin | vest 10→20, pants 10→20, boots 10→20; isolation 15→5 (vest, pants, boots) | pants +10% crouch speed, boots 12% quieter steps | −6% sprint cost |
| 1 | Biker | chest 15→20, back and forearms 10→20, pants 10→20, gloves 10→20, boots 10→19; isolation boots 0→5 | pants +10% backward speed, boots +5% speed while aiming | −10% slowing |
| 1 | Private | vest 15→25, pants 10→25, boots 15→26; isolation boots 0→5 | vest −12% blast damage, pants +1 pocket, boots +8% stamina recovery | −15% stamina lost on hit |
| 1 | Quilted jacket | vest 10→20, pants 10→20, gloves 10→20, boots 10→19; isolation 10→5 (vest, pants, gloves) | pack +1 pocket depth, pants +1 pocket, boots −8% sprint cost | 10% quieter steps |
| 3 | Bandit | vest 35→28, pants 30→28 | vest +1 pocket depth, pants +10% backward speed | +8% crouch speed |
| 3 | Chemical protection | mask 10→27; isolation mask 30→15, vest 50→15, pants 50→15, gloves 50→15, boots 50→15 | vest +1 pocket, vest without its artifact container, pants without its pocket depth, boots −8% sprint cost | −10% blast damage |
| 3 | Hunter | chest 30→25, back 30→50, forearms 30, pants 30→28; isolation vest 20→5, pants 20→5 | vest +1 artifact container | −15% artifact search time |
| 3 | OZK-UV | vest 25→28, pants 25→28, gloves 25→28, boots 25→28; isolation 40→10 (vest, pants, gloves, boots) | boots 12% quieter steps | −6% sprint cost |
| 3 | Survivor | vest 30→28, forearms 10→28, pants 30→28; isolation vest 10→5, pants 10→5 | — | health recovery starts 0.5 s sooner |
| 3 | Thug | vest 35→30, pants 35→30 | vest −12% slowing | −15% crate refill time |
| 4 | Light armored vest | vest 40→30, pants 40→30, boots 30→28; isolation vest 10→5, pants 15→5, boots 10→5 | vest +1 pocket | −10% slowing |
| 4 | Marodeur | helmet 25→32, vest 40→38, pants 40→38, gloves 40→36; isolation 30→5 (helmet, vest, pants, gloves) | pants +10% crouch speed | +1 pocket depth |
| 4 | Novice | hood 20→24, vest 40→34, pants 40→34, gloves 35→31, boots 35→32; isolation hood 20→5, vest 30→5, pants 20→5, gloves 25→5, boots 10→5 | pack +1 ammo bag, pants without its pocket depth | −15% stamina lost on hit |
| 5 | Corsair | chest 55→50, back 55→30, forearms 55→15, boots 55→32; isolation boots 10→5 | vest +1 pocket, vest −12% blast damage, boots +5% speed while aiming | +1 kg carry limit |
| 5 | Reinforced | vest 50→45, pants 50→45, gloves 50→45, boots 55→46; isolation 10→5 (vest, pants, gloves, boots) | vest −12% blast damage, pants +1 pocket | −15% stamina lost on hit |
| 5 | Saboteur | vest 45→30, pants 45→30, gloves 45→30, boots 45→30; isolation 20→5 (vest, pants, gloves, boots) | boots 12% quieter steps | +8% crouch speed |
| 6 | Army | vest 60→50, forearms 1, pants 60→42, boots 60→42; isolation pants 10→5, boots 10→5 | vest −12% slowing, pants +1 pocket | +1 kg carry limit |
| 6 | Bomber | vest 55→33, pants 50→33, boots 50→37; isolation pants 10→5, boots 10→5 | — | +8% backward speed |
| 6 | Hunter | hood 20→26, mask 20→30, vest 50→40, pants 50→40, boots 50→40; isolation hood 20→5, mask 50→10, vest 20→5, pants 20→5, boots 20→5 | — | +1 pocket depth |
| 6 | Loner | vest 60→42, forearms 30→42, pants 55→40, gloves 50→37, boots 55→40; isolation 15→5 (pants, gloves, boots) | — | −15% crate refill time |
| 6 | Paratrooper | helmet 25→30, vest 55→38, pants 55→38; isolation helmet 0→5, vest 10→5, pants 10→5 | pack +1 pocket → +2 pockets | −6% sprint cost |

## Levels 7–10

| Level | Set | Armour and isolation | Added to pieces | Whole set |
|---:|---|---|---|---|
| 8 | Explorer | hat 20→35, mask 30→42, vest 50→45, pants 50→45, gloves 50→45, boots 50→45; isolation hat 40→50, mask 65→50, vest 65→50, pants 60→50, gloves 60→50, boots 60→50 | vest +1 pocket, pants +10% crouch speed, boots 12% quieter steps | +1 artifact container |
| 8 | Scout | helmet 30→37, mask 25→41, Sokol chest 60→75, back 60→55, forearms 50→35, pants 50→58, gloves 50→58, boots 50→58; isolation helmet 40→20, mask 50→40, vest 45→20, pants 40→20, gloves 40→20, boots 40→20 | — | −15% stamina lost on hit |
| 8 | Viper | helmet 35→41, vest 65→55, pants 65→55, boots 65→55 | pants +10% backward speed | +4% speed while aiming |
| 9 | Pathfinder | helmet 35→38, chest 65→55, back 65→80, forearms 65→60, pants 65→60, gloves 65→60, boots 65→60; isolation helmet 15→20 | pack +1 pocket depth, pants +8% stamina recovery | 10% quieter steps |
| 9 | Shturm | helmet 40→45, vest 70→72, pants 70→72, gloves 70→72; isolation mask 5→10, vest 15→10, gloves 2→10 | vest −12% slowing, pants +2 kg carry limit | +1 pocket depth |
| 9 | Stalker | helmet 35→39, vest 60→50, pants 60→50, gloves 60→50, boots 60→50; isolation helmet 25→20, gloves 25→20 | boots 12% quieter steps | +1 pocket depth |
| 9 | Warrior | helmet 35→40, vest 60→65, pants 60→65, gloves 60→65 | vest −12% blast damage | −10% slowing |
| 9 | Watchman | helmet 30→36, vest 60→58, pants 60→58, gloves 60→58, boots 60→58; isolation helmet 35→20, vest 30→20, pants 30→20, gloves 30→20, boots 30→20 | pack +1 artifact container, pack +8% stamina recovery | +1 kg carry limit |

## Pieces outside sets

| Level | Piece | Change |
|---:|---|---|
| 2 | Novice's knit cap | Armour 10→21, isolation 10→5 |
| 3 | Marodeur container | +2 kg carry limit |
| 3 | Oxygen tank | +8% stamina recovery |
| 3 | Biker's helmet | Armour 20→29 |
| 3 | Scavenger hood | Armour 10→20, isolation 40→5 |
| 3 | Balaclava | Armour 25→29 |
| 3 | Buff | Armour 25→28 |
| 4 | Ropers | Armour 35→31 |
| 4 | Mounting helmet | Armour 20→27 |
| 4 | Novice's field jacket with pouches | Armour 40→34, isolation 20→5 |
| 5 | Medic's bag | −12% blast damage |
| 5 | Spiked gloves | Armour 50→36, isolation 10→5, +8% stamina recovery |
| 5 | Biker pants | Armour 55→38 |
| 5 | Corsair mask | Armour 35→37 |
| 5 | Keffiyeh | Isolation 5→10 |
| 8 | Bandit balaclava | Armour 40→44 |
| 8 | 3-Hole Balaclava | Armour 40→45 |
| 9 | Stalker's laced boots | Armour 45→50, isolation 25→20, +5% speed while aiming |
| 9 | Assault gloves | Armour 60→65 |
| 10 | Protective mask | Weight 1.5→1.4 kg |

## Scope

[armor.tsv](../../scripts/content-edit/armor.tsv) holds the numbers: these tables compare it
with the stock game after the buffs of 2026-12-16 and the three-level pass of 2026-12-17. The
comparison groups base pieces by slot and band and considers weight, armour by zone,
isolation, oxygen duration and built-in bonuses. Each piece has a tradeoff on those numbers.
This comparison excludes skills, rolls and set bonuses. The tank table above also shows the
fully skilled case. Neither comparison predicts match win rates.

[sets.tsv](../../scripts/content-edit/sets.tsv) supplies the bonuses through the existing
[whole-set rules](set-bonuses.md). Every level 11–15 set has a bonus since the three-level
pass. The replay boundary comes from the item changes, which affect older kits even with their
original set bonuses recorded.
