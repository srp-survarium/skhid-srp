# Faction Wars equipment by matchup

Open [Faction Wars](/wiki/faction-wars?lang=en&level=1) on the local wiki for the issued items, their quantities and the two roles. The tables below record the 18 draws of the local build on main `6ad6f8d32c` (revision 100 content), read from that page: six at each level, one for every two factions. The server picks two factions for the starting equipment level and randomly assigns the sides. Map and weather do not affect the draw.

Every armour piece is fully modified: movement speed +3 % where it takes it, its other places drawn once for each matchup and the same on both sides where both pieces take them ([Faction Wars](faction-wars.md), "Bonuses"); the wiki lists each kit's bonuses. A faction wears the same two uniforms at a level whatever the opponent; its guns follow the opponent. Each cell gives the uniform, the primary and **item slots / artifact containers** before personal skills. Pockets are three deep. A Support kit has at least one container. The Pathfinder kits use different backpacks.

## Level 1

| Faction | Attack | Support | Opponent | Attack | Support |
| --- | --- | --- | --- | --- | --- |
| Scavengers | Reinforced, MP-153 Baikal (2/0) | Chemical protection, OTs-02 Kiparis (2/1) | Black Market | Corsair, Remington 870 (2/0) | Marodeur, H&K MP5 (2/1) |
| Scavengers | Reinforced, OTs-02 Kiparis (2/0) | Chemical protection, Remington 700 (2/1) | The Renaissance Army | Army, AEK-919K "Kashtan" (2/0) | OZK-UV, AKM (2/1) |
| Scavengers | Reinforced, OTs-02 Kiparis (2/0) | Chemical protection, Remington 700 (2/1) | The Fringe Settlers | Hunter, PP-91 "Kedr" (2/2) | Hunter, SKS (1/1) |
| Black Market | Corsair, AKS-74U (2/0) | Marodeur, H&K MP5 (2/1) | The Renaissance Army | Army, AKMSU (2/0) | OZK-UV, AEK-919K "Kashtan" (2/1) |
| Black Market | Corsair, AKS-74U (2/0) | Marodeur, H&K MP5 (2/1) | The Fringe Settlers | Hunter, SKS (2/2) | Hunter, PP-91 "Kedr" (1/1) |
| The Renaissance Army | Army, AKM (2/0) | OZK-UV, AEK-919K "Kashtan" (2/1) | The Fringe Settlers | Hunter, SKS (2/2) | Hunter, PP-91 "Kedr" (1/1) |

## Level 2

| Faction | Attack | Support | Opponent | Attack | Support |
| --- | --- | --- | --- | --- | --- |
| Scavengers | Pathfinder, AK-74N (2/0) | Pathfinder, L85A2 (3/1) | Black Market | Viper, Valmet Rk.62 (2/0) | Watchman, FN FNC (3/1) |
| Scavengers | Pathfinder, AK-74N (2/0) | Pathfinder, L85A2 (3/1) | The Renaissance Army | Shturm, AK-74M (2/0) | Scout, AK-74 (2/1) |
| Scavengers | Pathfinder, AK-74N (2/0) | Pathfinder, L85A2 (3/1) | The Fringe Settlers | Warrior, Vepr (2/0) | Explorer, PP-2000 (2/2) |
| Black Market | Viper, Valmet Rk.62 (2/0) | Watchman, FN FNC (3/1) | The Renaissance Army | Shturm, AK-74M (2/0) | Scout, AK-74 (2/1) |
| Black Market | Viper, FN FNC (2/0) | Watchman, Remington 700 (3/1) | The Fringe Settlers | Warrior, Vepr (2/0) | Explorer, SV-98 (2/2) |
| The Renaissance Army | Shturm, AK-74M (2/0) | Scout, SR-2M "Veresk" (2/1) | The Fringe Settlers | Warrior, Vepr (2/0) | Explorer, PP-2000 (2/2) |

## Level 3

| Faction | Attack | Support | Opponent | Attack | Support |
| --- | --- | --- | --- | --- | --- |
| Scavengers | Nomad, SOCOM 16 (2/0) | Firefighter, KRISS Vector (2/1) | Black Market | Heavy armour, H&K G3SG/1 (4/0) | Omicron, FN P90 (3/1) |
| Scavengers | Nomad, FAMAS (2/0) | Firefighter, MSBS Radon (2/1) | The Renaissance Army | Zubr UM-4, AK-12 (2/0) | OZK-18KB, FN SCAR-H (3/1) |
| Scavengers | Nomad, FAMAS (2/0) | Firefighter, KRISS Vector (2/1) | The Fringe Settlers | Keeper, Ash-12 (3/1) | Pilgrim, FN P90 (3/3) |
| Black Market | Heavy armour, H&K 416A5 (4/0) | Omicron, H&K G3SG/1 (3/1) | The Renaissance Army | Zubr UM-4, AK-12 (2/0) | OZK-18KB, SOCOM 16 (3/1) |
| Black Market | Heavy armour, H&K 416A5 (4/0) | Omicron, H&K G3SG/1 (3/1) | The Fringe Settlers | Keeper, Fort-401 (3/1) | Pilgrim, SOCOM 16 (3/3) |
| The Renaissance Army | Zubr UM-4, AK-12 (2/0) | OZK-18KB, SVD (3/1) | The Fringe Settlers | Keeper, FN SCAR-H (3/1) | Pilgrim, SVU (3/3) |

## Supplies

Read each row from left to right until the kit runs out of pockets. Each kit carries one type of medkit, three of it. Item stacks follow the pocket depth. The source is `scripts/content-edit/rooms.tsv`.

| Level | Attack | Support |
| --- | --- | --- |
| 1 | Blue medkit, painkiller, grenade | Blue medkit, antitoxin, trap |
| 2 | Green medkit, bandages, grenade | Yellow medkit, bandages, trap |
| 3 | Orange medkit, painkiller, grenade, bandages, antitoxin, trap | Orange medkit, antitoxin, trap, bandages, painkiller, grenade |
