# Weapon changes by equipment band

The [equipment pass](equipment-buffs.md) raises primary damage by **5% at
levels 1–6** and **2% at levels 7–10**, rounded to the nearest point on the
game's 100-point scale. Seven primaries also get handling changes. Only the
**Kashtan** and **FN FNC** have new recoil patterns.

## Handling changes

| Level | Item | Before → after | What distinguishes it |
|---:|---|---|---|
| 1 | TOZ-34 | Aim 270 → 225 ms | A quicker start than the Lancaster, which still has the shorter reload. |
| 2 | PP-91 “Kedr” | Aim 180 → 140 ms | The quickest aim in the low band, at 1.4 kg. |
| 2 | AEK-919K “Kashtan” | Aim 180 → 150 ms and a short reverse S-shaped camera path | A short reload with less capacity than Kedr. |
| 2 | PPSH-41 “Drum” | Aim 270 → 210 ms | The large capacity still costs 3.9 kg and a long reload. |
| 7 | AK-74N | Equip 800 → 600 ms | Faster switching than the AK-74M or Vepr. |
| 10 | AK-74M | Aim 270 → 225 ms | A quicker start than Vepr, which is lighter and reloads a little faster. |
| 10 | FN FNC | Base spread 0.30 → 0.18 and a progressive S-shaped camera path | Tighter starting spread than the AK-74M, with extra weight and a longer reload. |

The [public game wiki](https://026g.skhid.link/wiki/weapons) showed three
active kits with the Kashtan and five with the FN FNC on 16 December 2026.
The Kashtan tied for the lowest count among low-band SMGs. The FN FNC
had the lowest count among middle-band assault rifles. This counts equipped
presets. It cannot tell us how often players bring those kits into matches.

The Kashtan starts right and swings left over a shorter arc. The FN FNC
starts left and swings right. Both bend back towards centre before automatic
recovery begins. Vertical recoil, shake and recovery keep their existing
values. In the [game's camera model](../../scripts/wiki/recoil.js), 192 of
200 Kashtan paths and 189 of 200 FN FNC paths passed all three checks.
They started on the expected side, crossed over and finished closer to centre.

## Damage changes

The tables compare `d2bae22fc4` with the [current game data](../../scripts/content-edit/weapon-stats.tsv).
The last column counts retired copies kept in sync with their base item.
The 15 copies add no extra options to the roster. A dash means no copies.

### Levels 1–6

| Level | Class | Item | Damage | Copies |
|---:|---|---|---:|---:|
| 1 | Shotgun | TOZ-34 | 100 → 105 | — |
| 1 | Shotgun | TOZ-66 | 100 → 105 | — |
| 2 | Shotgun | MP-27M Lancaster | 100 → 105 | 2 |
| 2 | Shotgun | NeoStead 2000 | 100 → 105 | 1 |
| 2 | SMG | AEK-919K “Kashtan” | 35 → 37 | — |
| 2 | SMG | OTs-02 Kiparis | 35 → 37 | 1 |
| 2 | SMG | PP-91 “Kedr” | 35 → 37 | — |
| 2 | SMG | PPSH-41 “Drum” | 30 → 32 | — |
| 2 | SMG | Uzi | 40 → 42 | 2 |
| 3 | Sniper rifle | TOZ-122 | 120 → 126 | — |
| 4 | Assault rifle | SOK-94 | 65 → 68 | — |
| 4 | Shotgun | MP-153 Baikal | 100 → 105 | — |
| 4 | Shotgun | Remington 870 | 110 → 116 | — |
| 4 | SMG | PP-19-01 Vityaz | 40 → 42 | 1 |
| 5 | Assault rifle | AKS-74U | 50 → 53 | 1 |
| 5 | Sniper rifle | Remington 700 | 120 → 126 | 1 |
| 5 | SMG | H&K MP5 | 38 → 40 | — |
| 6 | Assault rifle | AKM | 45 → 47 | 2 |
| 6 | Assault rifle | AKMSU | 45 → 47 | — |
| 6 | Assault rifle | SKS | 70 → 74 | 2 |

### Levels 7–10

| Level | Class | Item | Damage | Copies |
|---:|---|---|---:|---:|
| 7 | Assault rifle | AK-74N | 50 → 51 | 1 |
| 7 | Shotgun | Benelli M4 Super 90 | 120 → 122 | — |
| 7 | Shotgun | Franchi SPAS-12 | 120 → 122 | — |
| 7 | Shotgun | KS-23M | 160 → 163 | — |
| 8 | Assault rifle | Valmet Rk.62 | 45 → 46 | — |
| 8 | SMG | H&K UMP45 | 55 → 56 | — |
| 8 | SMG | SR-2M “Veresk” | 40 → 41 | — |
| 9 | Assault rifle | vz. 58 P | 45 → 46 | — |
| 9 | Sniper rifle | SV-98 | 120 → 122 | — |
| 9 | SMG | PP-2000 | 40 → 41 | — |
| 9 | Machine gun | RPD | 45 → 46 | — |
| 10 | Assault rifle | AK-74M | 50 → 51 | — |
| 10 | Assault rifle | FN FNC | 50 → 51 | — |
| 10 | Assault rifle | L85A2 | 48 → 49 | — |
| 10 | Assault rifle | Vepr | 50 → 51 | 1 |
| 10 | Sniper rifle | Winchester Model 1894 | 94 → 96 | — |

## Playstyle checks

The [audit](../../scripts/weapon-balance/audit.test.js) covers the 79 distinct
calculator entries. It compares all 66 levelled primaries, 10 levelled
sidearms and three level-zero starters. Each item competes against other
primaries or other sidearms within its own band. Starters enter the low-band
comparison and drop out of the pacing figures.

### How fast a fight starts

This measures the aim animation plus each item's average time from first
to last front torso hit across the standard vests in the band. Each cell
shows the median item in the class. The [overall pacing table](equipment-buffs.md#fight-length)
measures time between hits alone.

| Levels | Class | 10 m | 20 m | 40 m |
|---|---|---:|---:|---:|
| 1–6 | SMG | **428 ms** | 448 ms | 565 ms |
| 1–6 | Assault rifle | 441 ms | **441 ms** | **486 ms** |
| 7–10 | SMG | 423 ms | 438 ms | 533 ms |
| 7–10 | Assault rifle | 466 ms | 466 ms | 547 ms |
| 11–15 | SMG | 384 ms | 416 ms | 508 ms |
| 11–15 | Assault rifle | 505 ms | 520 ms | 578 ms |

After damage and armour changes alone, the low-band SMG figure at 10 m
was 474 ms. Faster aim brings it below rifles at 10 m. Rifles regain the
lead at 20 m. In the middle band the SMG advantage narrows from 43 ms to
14 ms. Top-band SMGs remain quicker on this measure even at 40 m. All
these estimates assume perfect hits, so they omit the cost of spread,
camera motion, missed pellets and player reaction time.

### What the averages miss

The audit flags an item when a peer matches or beats every measure and
wins at least one. It compares mean torso times at 10, 20, 40 and 70 m,
mean helmet time and one-hit count at 20 m, capacity against the 20 m
vests, movement, weight, aim, equip time, spread, reload, initial vertical
camera kick and stopping power. It uses the calculator's default ammo and
unmodified gear. All 36 changed primaries have at least one tradeoff
against every peer in the sample. This leaves room for small differences
that players may hardly feel.

Three unchanged items still trigger the comparison on averages.

| Item | Peer | Difference outside the averages |
|---|---|---|
| PM | Fort 17 | The PM's vertical recoil grows more slowly and has a lower growth cap. The test only scores the initial kick. |
| MSBS Radon | H&K 416A5 | At 40 m the Radon wins against 4 of the 17 individual standard vests. |
| Saiga-12K | Vepr-12 | At 40 m the Saiga wins against 2 of those 17 vests. Shotgun results assume every pellet connects. |

The level 15 **Ash-12** still has a 315 ms aim time and a 5% movement
penalty. Its helmet result is a single hit against all 18 standard top-band
helmets at 20 m. Its torso result at the same distance averages 250 ms
between first and last hit. The helmet test uses the game's brain zone,
full health and no rolls or skills.

One availability exception remains. The level 3 Colt M1911's only
compatible ammo is level 8. Adding that ammo takes the kit above level 6.
The audit groups the sidearm by its own level. No ammo, prices, shop
rules, faction access, matchmaking levels or starter items changed. All
level 11–15 item stats stayed in place. A lower-level item keeps its new
stats in a higher-level kit.

## Recoil characters

The recoil part of [three levels](three-level-play.md#8-recoil-characters), in
[`weapon-stats.tsv`](../../scripts/content-edit/weapon-stats.tsv): 21 weapons and
their copies (premium, silenced) take a character. Only recoil columns move;
vertical kick, shake and recovery stay unless listed. The curve tests in the
[audit](../../scripts/weapon-balance/audit.test.js) check each character.

| Level | Weapon | Character | Columns, before → after |
|---:|---|---|---|
| 5 | AKS-74U | Tapper | `first_shot` 0.1, `first_shot_after` 0.25, `top_growth` 0.25 to 2 (none before) |
| 7 | AK-74N | Tapper | `first_shot` 0.05, `first_shot_after` 0.25, `top_growth` 0.25 to 2.2 (none before) |
| 10 | Vepr | Tapper, short | `first_shot` 0.1, `first_shot_after` 0.2, `top_growth` 0.35 to 1.9 (none before) |
| 11 | RPK-74M | Tapper | `first_shot` 0.05, `first_shot_after` 0.3, `top_growth` 0.18 to 2.4 (none before) |
| 15 | AK-12 | Tapper | `first_shot` 0.05, `first_shot_after` 0.3, `top_growth` 0.2 to 2 (none before) |
| 4 | Vityaz | S curve, mild, left first | left 1.5 → 2.3–2.4, right 1.5 → 1.5–1.6, `left_growth` 0.03 to 1.9, `right_growth` 0.15 to 2.4, `side_limit` 0 |
| 12 | MP7 | S curve, left first | left 1.65 → 3.6–3.7, right 1.8 → 2–2.1, `left_growth` 0.06 to 2, `right_growth` 0.35 to 3.2, `side_limit` 0 |
| 13 | AS Val | S curve, right first | left 1.2–1.4 → 2–2.1, right 1.8 → 3.6–3.7, `left_growth` 0.35 to 3.2, `right_growth` 0.06 to 2, `side_limit` 0 |
| 2 | PPSh-41 | Wild | left and right 1.65–2 → 0–7 |
| 6 | AKMSU | Wild | left and right 1.2–1.8 → 0–6.5 |
| 9 | vz. 58 P | Wild | left 1.4–1.98 and right 1.54–1.8 → 0–5.5 |
| 13 | 9A-91 | Wild | left 1.8 and right 1.2–1.4 → 0–6 |
| 14 | SR-3M Vikhr | Wild | left and right 1.4–1.8 → 0–6 |
| 2 | Kedr | Laser | top 1 → 0.5 |
| 5 | MP5 | Laser | top 1–1.1 → 0.55–0.6 |
| 9 | PP-2000 | Laser | top 1–1.2 → 0.5–0.55 |
| 12 | MSBS Radon | Laser | top 1.98–2.2 → 0.75–0.8 |
| 14 | P90 | Laser | top 1.2–1.6 → 0.85–1.1 |
| 14 | A-545 | Laser | top 1.5 → 0.9 |
| 14 | VHS-2 | Laser | top 1.3–1.6 → 0.8–1 |
| 14 | FN Minimi | Laser | top 1.445–1.7 → 0.85–1 |

"to 2" is the growth's limit (`*_growth_limit`). A Tapper's run starts at
`first_shot` of its kick and grows by `top_growth` a shot; a pause of
`first_shot_after` starts a new run. An S curve's side that kicks first starts
big and grows slowly, the other starts small and grows fast, so the path
crosses over and comes back. A Wild gun's side kicks range from nothing to
large in both directions, with no drift. A Laser kicks 0.37 to 0.70 as far up
as before, which moves its camera 0.54–0.57 as far as its class's Normal gun.

Unchanged, each for a reason: the Kashtan, FN FNC, M4A1, G3SG/1 and pistols
keep the characters they already have; the Ash-12, G3SG/1, SOCOM 16 and
SCAR-H are unique (rule 16); the SKS is the level 1 standard (rule 12); the
L85A2, VSS and VSK-94 already move under 0.5 of a Normal gun; the bolt and
lever rifles already come back before their next round. The UMP45 and SR-2M
Veresk are named Kicker and S curve, but their rows asked for no new recoil and
their recoil today is an ordinary SMG's.
