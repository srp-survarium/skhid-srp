# Faction Wars equipment by matchup

Open [Faction Wars](/wiki/faction-wars?lang=en&level=1) on the local wiki for the issued items, markings, weapon attachments and quantities. The tables record the 18 draws checked against the new uniforms and backpacks in the generated server game data. Each level has one draw per pair of factions. The server randomly assigns the sides.

## Uniform colours

Look at the vest and trousers. Each faction keeps its colour across all three levels, even when the teams switch sides.

| Faction | Look for | Camouflage |
| --- | --- | --- |
| Scavengers | Light grey flecks | [wz. AT-1 Plamiak](../../scripts/camo-atlas/classics/urban-flecktarn.webp) |
| Black Market | Muted navy and slate | [NFP Blue](../../scripts/camo-atlas/classics/nfp-blue.webp) |
| Renaissance Army | Olive green with dark flecks | [M/84](../../scripts/camo-atlas/classics/m-84.webp) |
| Fringe Settlers | Warm sand and rust stripes | [Desert Tiger Stripe](../../scripts/camo-atlas/art/desert-tiger-stripe.webp) |

Attack and Support use different backpacks. They share the other armour pieces, camouflage and faction badge. A pack that completes a set can also activate a set bonus. The [mode notes](faction-wars.md) describe the choices and slot checks.

Each cell gives the uniform, primary and **item slots / artifact containers** before personal skills. The server fits compatible optics, muzzle devices and grips and keeps factory scopes. The local wiki shows the exact draw for each matchup.

## Level 1

| Faction | Attack | Support | Opponent | Attack | Support |
| --- | --- | --- | --- | --- | --- |
| Scavengers | Chemical protection, MP-153 Baikal (3/1) | Chemical protection, OTs-02 Kiparis (2/2) | Black Market | Marodeur, Remington 870 (3/1) | Marodeur, H&K MP5 (3/1) |
| Scavengers | Chemical protection, OTs-02 Kiparis (3/1) | Chemical protection, Remington 700 (2/2) | The Renaissance Army | OZK-UV, AEK-919K "Kashtan" (3/1) | OZK-UV, AKM (3/1) |
| Scavengers | Chemical protection, OTs-02 Kiparis (3/1) | Chemical protection, Remington 700 (2/2) | The Fringe Settlers | Hunter, PP-91 "Kedr" (3/1) | Hunter, SKS (2/2) |
| Black Market | Marodeur, AKS-74U (3/1) | Marodeur, H&K MP5 (3/1) | The Renaissance Army | OZK-UV, AKMSU (3/1) | OZK-UV, AEK-919K "Kashtan" (3/1) |
| Black Market | Marodeur, AKS-74U (3/1) | Marodeur, H&K MP5 (3/1) | The Fringe Settlers | Hunter, SKS (3/1) | Hunter, PP-91 "Kedr" (2/2) |
| The Renaissance Army | OZK-UV, AKM (3/1) | OZK-UV, AEK-919K "Kashtan" (3/1) | The Fringe Settlers | Hunter, SKS (3/1) | Hunter, PP-91 "Kedr" (2/2) |

## Level 2

| Faction | Attack | Support | Opponent | Attack | Support |
| --- | --- | --- | --- | --- | --- |
| Scavengers | Pathfinder, AK-74N (3/1) | Pathfinder, L85A2 (2/1) | Black Market | Watchman, Valmet Rk.62 (3/1) | Watchman, FN FNC (3/1) |
| Scavengers | Pathfinder, AK-74N (3/1) | Pathfinder, L85A2 (2/1) | The Renaissance Army | Scout, AK-74M (3/2) | Scout, AK-74 (2/1) |
| Scavengers | Pathfinder, AK-74N (3/1) | Pathfinder, L85A2 (2/1) | The Fringe Settlers | Explorer, Vepr (3/2) | Explorer, PP-2000 (2/3) |
| Black Market | Watchman, Valmet Rk.62 (3/1) | Watchman, FN FNC (3/1) | The Renaissance Army | Scout, AK-74M (3/2) | Scout, AK-74 (2/1) |
| Black Market | Watchman, FN FNC (3/1) | Watchman, Remington 700 (3/1) | The Fringe Settlers | Explorer, Vepr (3/2) | Explorer, SV-98 (2/3) |
| The Renaissance Army | Scout, AK-74M (3/2) | Scout, SR-2M "Veresk" (2/1) | The Fringe Settlers | Explorer, Vepr (3/2) | Explorer, PP-2000 (2/3) |

## Level 3

| Faction | Attack | Support | Opponent | Attack | Support |
| --- | --- | --- | --- | --- | --- |
| Scavengers | Nomad, SOCOM 16 (3/1) | Nomad, KRISS Vector (3/1) | Black Market | Heavy Armor, H&K G3SG/1 (4/1) | Heavy Armor, FN P90 (4/1) |
| Scavengers | Nomad, MSBS Radon (3/1) | Nomad, FAMAS (3/1) | The Renaissance Army | Zubr UM-4, FN SCAR-H (4/2) | Zubr UM-4, AK-12 (2/1) |
| Scavengers | Nomad, FAMAS (3/1) | Nomad, KRISS Vector (3/1) | The Fringe Settlers | Pilgrim, Ash-12 (3/2) | Pilgrim, FN P90 (3/2) |
| Black Market | Heavy Armor, H&K 416A5 (4/1) | Heavy Armor, H&K G3SG/1 (4/1) | The Renaissance Army | Zubr UM-4, AK-12 (4/2) | Zubr UM-4, SOCOM 16 (2/1) |
| Black Market | Heavy Armor, H&K 416A5 (4/1) | Heavy Armor, H&K G3SG/1 (4/1) | The Fringe Settlers | Pilgrim, Fort-401 (3/2) | Pilgrim, SOCOM 16 (3/2) |
| The Renaissance Army | Zubr UM-4, AK-12 (4/2) | Zubr UM-4, SVD (2/1) | The Fringe Settlers | Pilgrim, FN SCAR-H (3/2) | Pilgrim, SVU (3/2) |

## Supplies

Read each row from left to right until the kit runs out of pockets. Each kit carries one type of medkit. Pocket depth ranges from two to five. Most kits carry three medkits. Pilgrim carries four, and Zubr Support carries two against Nomad and three against the other factions. The source is `scripts/content-edit/rooms.tsv`.

| Level | Attack | Support |
| --- | --- | --- |
| 1 | Blue medkit, painkiller, grenade | Blue medkit, antitoxin, trap |
| 2 | Green medkit, bandages, grenade | Yellow medkit, bandages, trap |
| 3 | Orange medkit, painkiller, grenade, bandages, antitoxin, trap | Orange medkit, antitoxin, trap, bandages, painkiller, grenade |
