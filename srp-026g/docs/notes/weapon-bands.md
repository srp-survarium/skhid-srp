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

## Three levels (2026-12-17)

The weapon numbers of [three levels](three-level-play.md) (sections 7, 9 and 10): each class owns its
range at real accuracy, each weapon its role, every weapon is playable at its own range. The figures
are the [kit model](../../scripts/kit-model/model.js)'s kill times (aim, then the rounds a kill takes
at the assumed hit share, moved by fire rate, bullet speed and recoil character; no reloads) against
the level's median vest of the equipment pass: 0.30, 0.56 and 0.80. The tables above record the
earlier pass; where a value below differs, this one is current. Copies of a weapon (premium, the
NeoStead pair) take its numbers. Recoil columns are the recoil pass's (section 8), not this one's.

### Level 1

| Weapon | Before → after | Why |
|---|---|---|
| Kashtan, Kedr, Kiparis, Uzi, Vityaz, MP5 | Pierce 0.20 → 0.25 | Light armour (0.20 to 0.28) in three hits |
| Kedr | 700 → 600 rounds a minute | A Laser hits a quarter more often: it pays in fire rate, so it keeps three hits and its PBM ladder |
| MP5 | 800 → 650 rounds a minute | The same: it was the level's best SMG at every range |
| Kiparis | 800 → 850 rounds a minute | Its role, the highest fire rate of the plain SMGs (it tied the MP5) |
| Kashtan | Damage 0.37 → 0.38 | Three hits at 20 m, so its 20 rounds still make a kill (0.95 kills a magazine before) |
| Uzi | Damage 0.42 → 0.45, 600 → 650 rounds a minute, aim 0.225 → 0.2 s | The hardest hit (it tied the Vityaz): three hits on 0.45-0.50 vests at 10 m; within 25% of the best SMG at 10 m |
| AKS-74U | Damage 0.53 → 0.48; full damage 15 → 20 m, then down to 44% (was 70%) by 40 m | A close rifle: best rifle at 20 m, behind the AKM and SKS past 40 m (its 7N6M and Tapper kept three hits to 70 m); 7N10 still takes it to level 2 in three hits |
| TOZ-66 | Buckshot down to 30% by 20 m (was 70% by 30 m) | The sawn-off's wide cone: one shot to 10 m, weak past it; the other doubles no longer lose to it everywhere |
| TOZ-34 | Aim 0.225 → 0.2 s, spread 1.0 → 0.8 | The tight cone and the slug gun: tightest of the level, quicker than the Lancaster |
| Lancaster | Reload 2.0 → 1.8 s, aim 0.27 → 0.225 s | The fastest reload of the doubles (it tied the TOZ-66), within 25% at 10 m |
| TOZ-34, Lancaster, MP-153, Remington 870, NeoStead | Buckshot down to 40% by 25 m (was 70% by 30 m) | The new vests would make buckshot one shot at 20 m |
| NeoStead 2000 | Pump 0.6 → 0.45 s | Its 12 shells in a close fight; the fastest pump |
| TOZ-122, Remington 700 | Damage 1.26 → 1.15, pierce 0.45 → 0.30, damage kept at range 0.7 → 0.8 | One hit under 0.43, two on Reinforced, Corsair's front and Army |
| Mosin (starter) | Pierce 0.40 → 0.35 | It would one-shot Reinforced (0.45), which the bought bolt rifles do not |

AKM and SKS keep their numbers (rule 12); AKMSU, SOK-94, PPSh-41 and the Drum need nothing.

### Level 2

| Weapon | Before → after | Why |
|---|---|---|
| SR-2M Veresk | 900 → 1000 rounds a minute | Its role, the fastest fire; with the PP-2000 it gives the class its 10% at 10 m |
| PP-2000 | Damage 0.47 → 0.41, aim 0.18 → 0.11 s, 680 → 780 rounds a minute | A Laser pays in damage (four hits, not three); its compact build aims fastest and fires fast enough to give level 2's SMGs their lead at 10 m at measured accuracy |
| UMP45 | Aim 0.225 → 0.17 s | The Veresk beat it on every measure; its own thing is the three-hit gun that comes up first |
| FN FNC | Spread 0.18 → 0.15 | Its tight first shot, tightest of the level (the L85A2 tied it) |
| Vepr | 3.1 → 3.0 kg | Its role, the lightest (the vz. 58 tied it) |
| Benelli M4, SPAS-12 | Buckshot down to 40% by 25 m | As level 1 |

### Level 3

| Weapon | Before → after | Why |
|---|---|---|
| KRISS Vector | 1000 → 1090 rounds a minute (with a +10% fire rate roll it stays under 1200, one shot a 50 ms step) | Close-range king: the P90 (a Laser) was faster at 10 m |
| VHS-2 | Damage 0.50 → 0.46 | A Laser pays in damage (five hits); it beat the FAMAS on every measure |
| FAMAS | 900 → 1000 rounds a minute | Its role, fast fire: 0.93 s at 10 m, so the VHS-2 no longer beats it on every measure |
| MSBS Radon | Damage 0.50 → 0.49 | A Laser pays: without it the Radon was the level's best rifle at 10, 20 and 40 m |
| FN Minimi | 800 → 650 rounds a minute | A Laser pays: at 800 it killed faster than the median rifle with 100 rounds |
| L85A2 (level 2) | Damage 0.49 → 0.43 | Already the tightest recoil of its level; on the lighter level 2 vests it needed three hits and was the fastest primary at every range |
| 9A-91 | Damage 0.50 → 0.55 | A close rifle with 20 rounds and a Wild kick: three hits to 20 m, 1.18 kills a magazine |
| SR-3M Vikhr | Aim 0.225 → 0.2 s | Moves like an SMG; within 25% at 10 m (the Groza keeps the quicker 0.18 s) |
| Groza | Reload 3.17 → 3.0 s | Its small magazine's cover (the one change to a unique) |
| AS Val | Full damage 20 → 50 m, 70% by 80 m (PAB-9 times 0.8: 40 m and 64 m) | Its slow bullet: four hits at 40 m. A 10% falloff alone left five |
| VSS, VSK-94 | SP-5 280 → 600 m/s | Their slow bullet: at 40 m 4.2 → 3.1 s. A 10% falloff changes nothing there (four hits either way). The Groza's SP-5 gains the same reach |
| VSS | 3.1 → 2.6 kg | The VSK-94 beat it on every measure |
| Vepr-12 | Buckshot down to 60% (was 70%) | Buckshot stays close: three hits past 30 m, where the Saiga-12K keeps two (its reach) |
| SVD | 4.5 → 4.3 kg | The SVU beat it on every measure |

The uniques (Ash-12, G3SG/1, SOCOM 16, SCAR-H, PKP, Groza, VSSK, KS-23M, Jackhammer) and the M4A1's
hip spread are unchanged.

### Classes and levels

| Level | 10 m SMG / rifle | SMG ahead by | 40 m SMG / rifle | Rifle ahead by |
|---:|---|---:|---|---:|
| 1 | 0.87 / 1.06 s | 18% | 3.06 / 2.27 s | 26% |
| 2 | 0.90 / 1.01 s | 10% | 3.46 / 2.38 s | 31% |
| 3 | 0.91 / 1.07 s | 14% | 3.34 / 2.61 s | 22% |

The audit checks 10% both ways at every level. Every weapon needs at most two more hits than the next
level's class median on that level's median vest (rule 10); two more for the TOZ-66 (four against two)
and the Benelli and SPAS-12 (four against two on 0.80), one more for the 9x18 SMGs, the Drum, the
Veresk and the PP-2000. Ammo ladders (section 10): the AKM, AKMSU, SKS and SOK-94 reach level 2
with 7N23; the UMP45 reaches level 3 with .45 ACP +P (2269, pierce x1.2) and the RPD with a 7N23 belt (2276,
pierce x1.2, 725 m/s), each its weapon's alone, as FNC III is the FNC's. Every upgrade needs no more
hits than the next level's class median, save the TOZ-122's and Remington 700's 7.62x51 AP (two hits
on 0.56 against the median 1.5 of the SV-98 and Winchester).

What the kill times cannot see, and is the whole point of: the AK-74N's quicker draw (0.6 s), Tapper
kick and 7N22 (the Vepr matches it otherwise); the FN FNC's spread and kick; the Remington 700's
precision (spread 0.05 against the TOZ-122's 0.10); the NeoStead's 12 shells; the TOZ-34's cone and
slugs; the Uzi's three hits on Heavy; the uniques' head hits and wall pierce.
Two 20-round rifles still make under one kill a magazine at 20 m with their slow default round: the
AS Val (0.91, 0.95 with SP-6) and the Groza (0.95; 1.18 with SP-5, 1.00 with SP-6).

## Playstyle checks

The [audit](../../scripts/weapon-balance/audit.test.js) covers the 79 distinct
calculator entries. It compares all 66 levelled primaries, 10 levelled
sidearms and three level-zero starters. Each item competes against other
primaries or other sidearms within its own band. Starters enter the low-band
comparison and drop out of the pacing figures.

### How fast a fight starts

Since the three levels the audit measures a class's range at real accuracy, with the kit model's
kill time: the median SMG must beat the median rifle by 10% at 10 m and the rifle the SMG by 10% at
40 m, at every level ("Classes and levels" above). The perfect-hit start this section measured
before (aim plus first to last hit) put level 1 and 2 SMGs barely ahead at 10 m and level 3 SMGs
ahead even at 40 m; it did not see the hit share that recoil, fire rate and bullet speed move.

### What the averages miss

The audit flags an item when a peer matches or beats every measure and
wins at least one. It compares mean torso times at 10, 20, 40 and 70 m,
mean helmet time and one-hit count at 20 m, capacity against the 20 m
vests, movement, weight, aim, equip time, spread, reload, initial vertical
camera kick and stopping power. It uses the calculator's default ammo and
unmodified gear. All 36 changed primaries have at least one tradeoff
against every peer in the sample. This leaves room for small differences
that players may hardly feel.

With the three levels' armour, weapons and recoil no item triggers it. The three it flagged before
(the PM against the Fort 17, the MSBS Radon against the 416A5, the Saiga-12K against the Vepr-12) each
have a measure of their own now.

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
