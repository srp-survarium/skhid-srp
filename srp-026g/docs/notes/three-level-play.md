# Three levels, three games

The balance of the whole game, following the owner's rules of 2026-12-17. The tables of this pull
request carry it; nothing has been played yet. "Now" columns are main at `6ad6f8d32c`.

The earlier passes ([equipment levels](equipment-levels.md), [equipment buffs](equipment-buffs.md),
[weapon bands](weapon-bands.md)) made the three levels exist. This note says how each one plays.

## 1. The rules

| # | Rule | Source |
|---|---|---|
| 1 | **Level 1 is hardcore**: you die quickly, carry a little less and have too little isolation to use anomalies. | owner |
| 2 | **Level 2 is the normal game.** | owner |
| 3 | **Level 3 stretches every mechanic to its limit**: Forest Protection, fighting from inside anomalies, artefact builds, the heaviest and the lightest kits. | owner |
| 4 | **Every level has every playstyle**, each with a counter: heavy, chest, back, pockets, silent, artefact, isolation, and mixes. | owner |
| 5 | **A set brings a full kit level with a good mixed kit**, never above it. | owner |
| 6 | **Weapon classes own a range**: SMGs close, automatics at medium, shotguns close and at medium with slugs, sniper rifles long, machine guns through cover. | owner |
| 7 | **Weapons inside a class are mixes** (the P90 is weaker than the Vector close, with more rounds and more reach). | owner |
| 8 | **Ammo is a build choice** that can move a weapon up a level. Players keep one ammo type; only shotguns swap in a match. | owner |
| 9 | **Recoil gives weapons character**: a flat start that then climbs steeply (AK-74), hard-to-control guns (FN FNC), visible S curves, less randomness. | owner |
| 10 | **Adjacent levels can fight**: a weapon needs at most 1–2 more hits against the next level's armour than that level's own weapons. | owner |
| 11 | **Damage is judged with accuracy**: about one round in four hits at medium range, so recoil, spread, kick, weight and magazine size count as much as damage. | owner |
| 12 | **Level 1 resembles 0.21**, where the SKS and the AKM were well balanced against each other. | owner |
| 13 | **Ammo is for enjoyment, never the scarce resource**: running dry is a bad constraint. Backpacks can roll +1 ammo bag. | owner |
| 14 | **Boosters change how a kit plays** and are part of the model. | owner |
| 15 | **Reloads do not decide medium range.** A 20-round weapon still kills a target with its magazine, and has something small to cover for the ten missing rounds. | owner |
| 16 | **Unique weapons stay unique**: the Ash-12 (one hit to the head, uncomfortable to use), the DMRs G3SG/1 and SOCOM 16, each its own weapon. | owner |
| 17 | **Every weapon is playable by the end**, whatever it is: good at its own style of play, not good everywhere. Buckshot is not strong at every range, and all weapons stay different. | owner |
| 18 | **Bullet speed decides medium range a lot** (the VSS is very hard to use there). A slow bullet can be paid for with a falloff of only 10%, or made faster. | owner |
| 19 | **Every number is a lever**: falloff, bullet speed, damage, pierce, fire rate, magazine, reload, aim time, spread, weight. None is fixed. | owner |
| 20 | **Min-maxing is possible**: a player can go all in on speed, on artefacts, on sound or on armour, and it shows. | owner |
| 21 | **It is a shooter first.** Bonuses that win fights come first; isolation is chosen by almost no one and only matters when it reaches 100%. | owner |
| 22 | **An oxygen tank is always played with its skills**, is strong with them, and is balanced with them in mind: it is another way to play. | owner |
| 23 | More mechanics will be added. Each new one gets a row in the level rules below. | owner |

## 2. How a fight is measured

Every number below comes from the damage model in `scripts/weapon-balance` (the calculator's engine):
a hit deals `damage x (1 - clamp(armour - pierce, 0, 1))` to a body of 1.0 health.

| Measure | Definition | Used for |
|---|---|---|
| **Hits to kill** | Chest hits against a vest, default ammo | Levels, counters, rule 10 |
| **Rounds to kill** | Hits to kill divided by accuracy, which the recoil character moves (section 8) | Magazine size, reload pressure |
| **Kill time** | Aim time plus the rounds to kill at the weapon's fire rate; no reloads | Class roles by range |
| **Kills per magazine** | Magazine divided by rounds to kill | Machine guns, small magazines (rule 15) |

Accuracy is measured where it can be: 3.65 million shots of public matches, 2026-11-25 to
2026-12-16.

| Measured | Rounds that hit | Average kill distance |
|---|---:|---:|
| Automatic rifles, any fire rate above 350 a minute | 18.4% (top players 20.1%) | 16 m |
| Rifles at 350 rounds a minute or less | 23.8% | |
| SMGs | 17.3% | 12 m |
| Machine guns | 15.1% | 18 m |
| Bolt and semi-automatic sniper rifles | 31.7% (top players 34.9%) | 27 m |

Fire rate above 350 a minute changes nothing: 18.3% at 351–650 and 18.4% above. Only the average
is recorded, not the share by range, so the shape below is an assumption fitted to those averages:

| Range | 10 m | 20 m | 40 m | 70 m |
|---|---:|---:|---:|---:|
| Automatic fire, 800 m/s bullet | 22% | 18% | 12% | 7% |
| Scoped sniper rifle | 35% | 35% | 30% | 25% |

Three things move a weapon off that row:

| What | Effect on the share of rounds that hit |
|---|---|
| **Slow fire** | A weapon at 350 rounds a minute or less: x1.3 (measured) |
| **Bullet speed** | A slow bullet needs a lead on a moving target: a 280 m/s round hits 0.88 as often at 10 m, 0.68 at 40 m and 0.60 at 70 m (assumed) |
| **Recoil character** | Section 8 (from the camera model) |

Shotguns count half again for their cone. A sniper rifle's real measure, one hit that kills, is not
in the kill times: the VSSK is the second most used weapon of top players and the slowest of its
class in this model.

## 3. Level rules

| Mechanic | Level 1: hardcore | Level 2: normal | Level 3: limits |
|---|---|---|---|
| **Chest armour** | 0.20–0.50, median 0.30 (0.21's range) | 0.45–0.75, median 0.56 | 0.62–0.92, median 0.80 |
| **Hits to kill, same level, 20 m** | 2–3 | 3–4 | 4–5 |
| **Median kill, perfect aim, 20 m** | 171 ms | 215 ms | 250 ms |
| **Rounds to kill at 25%** | 8–12 | 12–16 | 16–20 |
| **Isolation per piece, ordinary set** | up to 0.05 | up to 0.20 | up to 0.30 |
| **Isolation per piece, isolation set** | 0.15 | 0.50 | 0.75 |
| **The same, all in: the best roll on every piece (+0.25) and full Resistance (+0.25)** | 0.65 | 1.0 | 1.0 with either one |
| **Can a kit be immune to anomalies** (rule 21) | No, whatever it does | Only the isolation set, all in: every roll and the full skill | The isolation set with the skill or its rolls; mixes with both |
| **Artefact containers from gear** (six places with the pockets) | 0–1; artefact set 2 | 0–1; artefact set 3 | 0–1; artefact set 3 |
| **Pockets x depth, ordinary set** | 1 x 1 to 2 x 2 | 2 x 1 to 2 x 2 | 2 x 1 to 3 x 2 |
| **Pockets x depth, pockets set** | 3 x 2 | 3 x 3 | 4 x 4 |
| **Ammo bags** (rule 13: never scarce) | 3–5; a vest and a backpack can each roll +1 | 3–6; same rolls | 4–8; same rolls |
| **Oxygen** (with the tank's skills, rule 22) | One tank, 30 s; +1 pocket | 50 s and 100 s; +2 pockets | 120 s and 140 s; +2 pockets |
| **Full set weight** | 5–16 kg | 12–19 kg | 10–35 kg |
| **Weapon classes** | no machine gun; the PPSh is the volume gun | one machine gun | four machine guns |
| **Recoil characters per class** | two | two or three | all seven |
| **Set bonus** | one, smallest roll | one, smallest roll | one or two |

The bands overlap on purpose: the spread between playstyles inside a level is wider than the step
between levels, so a light level 2 kit has less armour than a heavy level 1 kit and pays for
what it has instead. That is also what keeps adjacent levels able to fight (rule 10).

Why these: at level 1 a rifle kills in three hits whatever you wear, so armour buys one extra hit at
most and positioning decides. At level 3 the gap between the lightest and heaviest chest is two hits
and 25 kg, isolation reaches immunity, and a magazine holds only one or two kills at real accuracy.

Rule 10 holds with these ranges: level 1 SMGs need 5.2 hits on level 2 vests against 4.2 for level 2
SMGs; level 2 rifles need 4.5 on level 3 vests against 4.0.

### Level 1 and 0.21

0.21d's whole armoury is today's level 1: its vests ran from 0.20 to 0.50 and its guns were the PPSh,
Kiparis, Uzi, Vityaz, AKS-74U, AKM, SKS, the shotguns and the bolt rifles. A level 1 piece that existed
in 0.21d takes its 0.21d armour; the others are placed between them.

| Vest | 0.21d | Now | New |
|---|---:|---:|---:|
| Biker, Quilted jacket, Chemical protection | 0.20 | 0.43, 0.41, 0.40 | 0.20 |
| Light armored vest, Thug | 0.30 | 0.52, 0.50 | 0.30 |
| Corsair | 0.40 | 0.63 | 0.50 chest (the chest specialist) |
| Hunter | 0.40 | 0.53 | 0.40 |
| Army | 0.50, arms 0.10 | 0.70, arms 0.01 | 0.50, arms 0.01 |

| | Damage | Pierce | Rounds a minute | Magazine | Full damage to |
|---|---:|---:|---:|---:|---:|
| SKS, 0.21d | 0.60 | 0.60 | 300 | 10 | 80 m |
| AKM, 0.21d | 0.45 | 0.60 | 600 | 30 | 60 m |
| SKS, now | 0.74 | 0.40 | 300 | 10 | 30 m |
| AKM, now | 0.47 | 0.40 | 600 | 30 | 20 m |

With the new vests the SKS kills in two hits and the AKM in three, both in 200 ms with perfect aim.
At real accuracy the SKS's slower, better-aimed shots make it 6 of its 10 rounds for a kill and the
AKM 12 of 30: 1.3 s against 1.5 s at 20 m, level at 10 m. The SKS wins the first exchange at range
and the AKM wins everything after it. Neither needs a change. Two limits:
0.21d had a second protection value (`reduce`) that 0.26g has not, and its hit formula is not derived
here, so 0.21d's own kill times are not compared. And 0.21d's Chemical protection had 0.50 isolation,
which rule 1 overrides.

## 4. Armour playstyles and counters

The first seven are the owner's, and Oxygen is his too (rule 22). Mobile and Gunfighter name what
many sets already are.

| Playstyle | What it buys | What it pays | Beats | Loses to |
|---|---|---|---|---|
| **Heavy** | Top armour on every zone, less slowing and stamina loss when hit | Weight, sprint, noise | SMGs, buckshot, flankers | Sniper rifles, high-pierce ammo, anomaly fights |
| **Chest** | Top chest, light sleeves and back | Back and arms | Rifles head on | Silent and Mobile from behind |
| **Back** | Top back | Chest | Flankers, retreats under fire | Anything head on |
| **Pockets** | Pockets, depth, ammo bags | Armour for its weight | Long fights, sieges, grenades | Fast kills: SMGs, buckshot |
| **Silent** | Quiet steps, crouch speed | Armour | Chest, Pockets, sniper rifles | Heavy, Back |
| **Artefact** | Containers, search, power | Weight, armour | Equal fights, with a charged artefact | Being rushed before it charges; Coil |
| **Isolation** | Standing in anomalies (fully only at level 3) | Armour for its weight outside them | Anyone who follows it into an anomaly | Fights in the open |
| **Mobile** | Speed, sprint cost, backpedal | Armour, pockets | Heavy in the open, sniper rifles | Chest in a corridor |
| **Gunfighter** | Aim time, recoil, reload, spread | Pockets, isolation | Equal armour in a duel | Heavy, numbers |
| **Oxygen** | While the tank is on: sprint cost -40%, sway -20%, +10% speed for 20 s after every 20 s; always one more container and one or two more pockets | The backpack slot, 4 to 7 kg, and 13 skill points; it ends when the air does | Anyone it can outrun or outlast for its seconds | A fight that lasts longer than the tank |

## 5. Sets

Armour columns are chest / back / arms on the vest. Pockets are pockets x depth for the whole set.
"Art." is artefact containers from gear. Isolation is per piece.

### Level 1 (grades 1–6)

| Set | Gr. | Playstyle | Armour now | Armour new | Iso now | Iso new | Pockets | Bags | Art. | Signature |
|---|---:|---|---|---|---:|---:|---|---:|---:|---|
| Animal skin | 1 | Silent | 40/40/40 | 20/20/20 | 0.15 | 0.05 | 2 x 1 | 3 | 0 | Quiet steps, crouch speed; the set adds sprint cost -6% |
| Biker | 1 | Mobile | 43/43/43 | 20/20/20 | 0.05 | 0.05 | 1 x 1 | 4 | 0 | Backpedal, speed while aiming, reload |
| Private | 1 | Pockets (ammo) | 45/45/45 | 25/25/25 | 0.05 | 0.05 | 2 x 1 | 5 | 0 | Two ammo bags, blast |
| Quilted jacket | 1 | Pockets + Artefact | 41/41/41 | 20/20/20 | 0.10 | 0.05 | 2 x 2 | 4 | 1 | Pack with a container |
| Bandit | 3 | Pockets + Mobile | 48/48/48 | 28/28/28 | 0.05 | 0.05 | 2 x 2 | 4 | 0 | Backpedal, crouch |
| Chemical protection | 3 | **Isolation** | 40/40/40 | 20/20/20 | 0.50 | 0.15 | 2 x 1 | 3 | 0 | The level's most isolation |
| Hunter (jacket) | 3 | Back + Artefact | 40/66/46 | 25/50/30 | 0.20 | 0.05 | 1 x 1 | 4 | 1 | Shell on the back, search time |
| OZK-UV | 3 | Isolation + Pockets | 44/44/44 | 28/28/28 | 0.40 | 0.10 | 2 x 2 | 3 | 0 | Even armour and isolation, good pockets, quiet boots |
| Survivor | 3 | Mobile (recovery) | 46/46/46 | 28/28/28 | 0.10 | 0.05 | 2 x 1 | 3 | 0 | Health recovery starts sooner |
| Thug | 3 | Mobile | 50/50/50 | 30/30/30 | 0.05 | 0.05 | 1 x 1 | 4 | 0 | Speed, crate refill |
| Light armored vest | 4 | Mobile | 52/52/52 | 30/30/30 | 0.10 | 0.05 | 2 x 1 | 4 | 0 | Sprint cost |
| Marodeur | 4 | Heavy (recovery) | 50/50/50 | 38/38/38 | 0.30 | 0.05 | 2 x 2 | 3 | 0 | Health regeneration |
| Novice | 4 | **Pockets** | 49/49/49 | 34/34/34 | 0.25 | 0.05 | 3 x 2 | 4 | 0 | The level's most pockets |
| Corsair | 5 | **Chest** | 63/55/30 | 50/30/15 | 0.05 | 0.05 | 2 x 1 | 3 | 0 | Metal front, leather sleeves |
| Reinforced | 5 | **Heavy** | 54/54/54 | 45/45/45 | 0.10 | 0.05 | 2 x 2 | 4 | 0 | Every zone, blast |
| Saboteur | 5 | **Silent** | 51/51/51 | 30/30/30 | 0.20 | 0.05 | 2 x 2 | 3 | 0 | Quiet steps, crouch speed, reload |
| Army | 6 | Heavy (bare arms) | 70/70/1 | 50/50/1 | 0.05 | 0.05 | 2 x 1 | 5 | 0 | Strongest chest and back |
| Bomber | 6 | **Mobile** | 55/55/55 | 33/33/33 | 0.05 | 0.05 | 2 x 1 | 3 | 0 | Speed twice, backpedal |
| Hunter | 6 | **Artefact** | 53/53/53 | 40/40/40 | 0.20 | 0.05 | 2 x 2 | 3 | 2 | Dar 2M, two containers |
| Loner | 6 | Balanced | 60/60/60 | 42/42/42 | 0.15 | 0.05 | 2 x 2 | 4 | 0 | A little of everything |
| Paratrooper | 6 | Pockets + Mobile | 55/55/55 | 38/38/38 | 0.10 | 0.05 | 3 x 1 | 5 | 0 | Three pockets, sprint cost |

- No Gunfighter set at level 1: handling comes from single pieces (gloves, boots).
- Containers leave Animal skin, Chemical protection and OZK-UV. The two set bonuses that were a
  container both become sprint cost -6%.
- The protective suits (Chemical protection, OZK-UV, and OZK-18KB at level 3) are one line: even
  armour and isolation, nothing outstanding, good pockets, and nothing to do with artefacts.
- The Fringe is the faction most on artefacts: each level's pure artefact set is theirs (Hunter,
  Explorer, Pilgrim). The others have a bit of it without being built around it: the Scavengers' Quilted jacket at level 1, the Black
  Market's Watchman at level 2, the Black Market's Omicron, Keeper and both exoskeletons at level 3.
- Pockets fall on two sets only, by one unit of depth each: Novice (3 x 3 to 3 x 2) and Chemical
  protection (2 x 2 to 2 x 1). Every other set keeps what it has.
- Open: a level 1 mixed kit (Bandit vest, Marodeur trousers and container) still carries four
  pockets of three, more than any level 2 kit. It was so before; closing it means taking pocket
  depth from several level 1 pieces players own, which is the owner's call.

### Level 2 (grades 7–10)

| Set | Gr. | Playstyle | Armour now | Armour new | Iso now | Iso new | Pockets | Art. | Signature |
|---|---:|---|---|---|---:|---:|---|---:|---|
| Explorer | 8 | **Artefact** + **Isolation** | 60/60/60 | 45/45/45 | 0.60–0.65 | 0.50 | 4 x 2 | 3 | The anomaly suit: two containers and the tank's one, four pockets with the tank's skill, Breeze's 100 s of oxygen |
| Scout | 8 | **Chest** + Mobile | 73/64/39 | 75/55/35 | 0.40–0.50 | 0.20 | 2 x 1 | 0 | Sokol's front plate, speed |
| Viper | 8 | **Mobile** | 65/65/65 | 55/55/55 | 0.10 | 0.10 | 2 x 1 | 0 | Backpedal, speed, speed while aiming |
| Pathfinder | 9 | **Back** + Silent | 60/82/65 | 55/80/60 | 0.20 | 0.20 | 2 x 2 | 0 | Rear panel, quiet steps |
| Shturm | 9 | **Heavy** | 70/70/70 | 72/72/72 | 0.10 | 0.10 | 2 x 2 | 0 | Carry limit, recoil gloves |
| Stalker | 9 | **Silent** + Gunfighter | 63/63/63 | 50/50/50 | 0.20–0.25 | 0.20 | 2 x 2 | 0 | Quiet boots, sway, reload: the marksman's skin |
| Warrior | 9 | **Gunfighter** | 66/66/66 | 65/65/65 | 0.20 | 0.20 | 2 x 1 | 0 | Recoil, blast |
| Watchman | 9 | **Pockets** + Artefact | 64/64/64 | 58/58/58 | 0.30–0.35 | 0.20 | 3 x 3 | 1 | The level's most pockets, one container on the pack |

- The light kits get lighter: Explorer and Stalker now have less armour than level 1's heaviest,
  and pay it for containers, isolation and quiet.
- Explorer keeps its set bonus (pocket depth). With its Breeze tank's skills it has three containers
  and four pockets of two, which is level 2's artefact set without adding anything.
- Pockets and containers in these tables count a tank's skills (rule 22): Scout's Zarya gives it
  four pockets and a container, OZK-18KB's UKV-1 five pockets of three and a container.
- The largest change is isolation: Scout and Watchman lose theirs, Explorer keeps the top.

### Level 3 (grades 11–15)

| Set | Gr. | Playstyle | Armour now | Armour new | Iso now | Iso new | Pockets | Art. | Kg | Signature |
|---|---:|---|---|---|---:|---:|---|---:|---:|---|
| Sniper | 11 | **Silent** + Gunfighter | 76/76/76 | 62/62/62 | 0.20 | 0.20 | 2 x 2 | 0 | 10 | Sway, aim time, quiet steps |
| Combat | 12 | **Pockets** | 78/78/78 | 78/78/78 | 0.20 | 0.20 | 4 x 4 | 0 | 25 | Carry limit +5 kg |
| Leshy | 12 | **Back** + Mobile | 73/91/77 | 65/92/70 | 0.25 | 0.25 | 2 x 1 | 0 | 10 | Rear grid, backpedal; the set adds movement speed +1% |
| Molot UM-2 | 12 | Heavy + Pockets (ammo) | 79/79/79 | 82/82/82 | 0.20 | 0.20 | 1 x 1 | 0 | 25 | Two ammo bags, blast, recoil |
| Omicron | 12 | Isolation + Silent | 78/78/78 | 72/72/72 | 0.60 | 0.55 | 3 x 2 | 1 | 24 | Regeneration, quiet steps |
| Veles | 13 | **Gunfighter** | 80/80/80 | 78/78/78 | 0.20–0.25 | 0.25 | 1 x 1 | 0 | 17 | Aim time three times |
| Firefighter | 14 | Isolation + Pockets | 82/82/82 | 80/80/80 | 0.70 | 0.60 | 2 x 3 | 0 | 22 | No pack needed |
| Keeper | 14 | Heavy + Artefact | 81/81/81 | 81/81/81 | 0.25–0.30 | 0.30 | 3 x 2 | 1 | 23 | Blast, closed helmet |
| Mercenary | 14 | **Mobile** | 80/80/80 | 70/70/70 | 0.20 | 0.20 | 4 x 1 | 0 | 18 | Speed on four pieces |
| OZK-18KB | 14 | **Isolation** + Pockets | 83/83/83 | 70/70/70 | 0.70–0.75 | 0.75 | 3 x 2 | 0 | 28 | Immune without the skill, 120 s of oxygen |
| Duty exoskeleton | 15 | Heavy + **Gunfighter** | 89/89/89 | 89/89/89 | 0.70 | 0.30 | 3 x 2 | 1 | 31 | All on weapon handling: recoil, reload, aim time |
| Freedom exoskeleton | 15 | Heavy + **Mobile** | 88/88/88 | 86/86/86 | 0.80 | 0.30 | 3 x 2 | 1 | 23 | Always running: speed, sprint, hip-fire spread; the M4A1's kit |
| Heavy armour | 15 | Heavy + Pockets | 88/88/88 | 88/88/88 | 0.20 | 0.20 | 4 x 3 | 0 | 28 | Four ammo bags |
| Nomad | 15 | **Chest** + Mobile | 89/76/55 | 90/72/50 | 0.30 | 0.30 | 2 x 1 | 0 | 17 | Rigid chest plate, regeneration |
| Pilgrim | 15 | **Artefact** + Isolation | 85/85/85 | 82/82/82 | 0.90 | 0.65 | 3 x 4 | 3 | 32 | Artefact power, immune with full Resistance |
| Zubr UM-4 | 15 | **Heavy** | 92/92/92 | 92/92/92 | 0.50 | 0.30 | 2 x 2 | 0 | 35 | The most armour in the game |

- Pockets and artefact containers share six quick places. Pilgrim's three pockets and three
  containers fill them, so it stays at three containers; Explorer keeps three by taking its tank's
  skill as pocket depth, two pockets of four.
- Isolation becomes a choice at level 3: both exoskeletons and Zubr give theirs up. OZK-18KB is
  immune with full Resistance or with its rolls; Pilgrim, Firefighter and Omicron need both.
- Forest Protection (bullets -20% inside an anomaly) is then worth its four points for OZK-18KB,
  Pilgrim, Firefighter and Omicron, and for nobody else.

## 6. Set bonuses

1. A set gives one modifier of its own playstyle at the smallest roll a piece can have.
2. The check: for each playstyle, build the best mixed kit of that level slot by slot. The full set
   with its bonus may equal that kit on the playstyle's own measure and may not pass it.
3. A set that already equals the best mixed kit gets a bonus outside its playstyle instead.
4. Measured (`scripts/kit-model/model.js`), the best mixed kit against the best set of each level:

| Measure | Level 1 mix / set | Level 2 mix / set | Level 3 mix / set |
|---|---|---|---|
| Pocket units | 10 / 6 | 8 / 9 | 30 / 16 |
| Ammo bags | 6 / 5 | 6 / 5 | 8 / 7 |
| Artefact containers | 3 / 2 | 3 / 3 | 3 / 3 |
| Movement speed | 4% / 4% | 4% / 4% | 9% / 6% |
| Aim time | 7% / 7% | 7% / 7% | 31% / 15% |
| Recoil | — | 8% / 8% | 18% / 10% |
| Reload speed | 12% / 12% | 12% / 12% | 39% / 24% |
| Blast damage | 24% / 12% | 12% / 12% | 30% / 27% |

   At levels 1 and 2 a set already equals a mix on almost every measure, so their bonuses stay one
   small modifier. At level 3 a mix wins handling and pockets by a wide margin: a level 3 set's
   bonus may be up to the gap on its own measure (Veles up to 16 points of aim time, Combat's
   pockets), which is where "bring everything to an equal level" has room.
5. Level 3's ten sets without a bonus each get one, at least:

| Set | Bonus |
|---|---|
| Sniper | Breath sway -10% |
| Combat | Crate refill time -15% |
| Leshy | Movement speed +1% (its trousers already give backpedal, and a set may not pass a mix) |
| Molot UM-2 | Stamina lost on hit -15% |
| Omicron | Health recovery starts 0.5 s sooner |
| Veles | Speed while aiming +4% |
| Firefighter | Blast damage -10% |
| Keeper | Slowing when hit -10% |
| Mercenary | Sprint cost -6% |
| OZK-18KB | Pocket depth +1 |

## 7. Weapon classes

| Class | Home range | Counters | Countered by | What gives it the range |
|---|---|---|---|---|
| **SMG** | 0–15 m | Light and medium armour, Mobile, Silent | Heavy; any rifle past 25 m | Fire rate, aim time, speed while held; pistol rounds of 260–400 m/s lose the rest |
| **Automatic rifle** | 15–50 m | Everything evenly | SMGs inside 10 m, sniper rifles past 60 m | 700–900 m/s bullets, pierce |
| **Shotgun, buckshot** | 0–12 m | Light armour: one shot | Heavy; distance | Pellets; 250 m/s |
| **Shotgun, slug** | 15–40 m | Light and medium: two shots | Heavy chest; rifles' volume | One 450 m/s slug with 1.5 times the reach |
| **Sniper rifle** | 50 m and up | Heavy; anyone standing still | Mobile, Silent, close range | Scope, 800 m/s, one hit to the head |
| **Machine gun** | 20–50 m, through cover | Players behind walls and in doorways | Flankers; its own reload and weight | 100 rounds, wall pierce |

Kill time at real accuracy decides a class's range: aim time plus the rounds a kill takes at the
accuracy of section 2, against the level's median vest. Reloads are not counted: they do not decide
medium range (the owner, 2026-12-17). At 10 m the median SMG must beat the median rifle by 10% or
more, and at 40 m the rifle must beat the SMG by 10% or more, at every level.

| Level | 10 m, SMG / rifle | SMG ahead | 40 m, SMG / rifle | Rifle ahead |
|---:|---|---:|---|---:|
| 1 | 1.35 / 1.57 s | 14% | 3.83 / 2.87 s | 25% |
| 2 | 1.32 / 1.47 s | 10% | 3.80 / 2.96 s | 22% |
| 3 | 1.38 / 1.68 s | 18% | 4.16 / 3.30 s | 21% |

These are the final tables at measured accuracy. On main, at the same accuracy, SMGs are slower
than rifles at 10 m at levels 1 and 2.

- **Medium range already belongs to rifles** at every level, by bullet speed: an SMG's pistol round
  hits two thirds as often at 40 m. The classes need no blanket falloff rule for it. Falloff and
  bullet speed stay levers for single weapons (rule 19): they are how a weapon gets its own range.
- **Close range was what was missing**, at levels 1 and 2. Level 2's lead is the thin one: it rests
  on the PP-2000's and the Veresk's fire rates.
- **Machine guns** are no faster per kill than rifles. Their game is the magazine: four to six
  kills in 100 rounds where a rifle has one or two in 30, which is what lets the PKP shoot through
  walls at someone it cannot see. They need no change.

The changes: level 1 SMGs gain pierce (0.20 to 0.25) so they kill light armour in three hits,
level 1 and 2 SMGs gain what else they need at 10 m, and buckshot at levels 1 and 2 falls to 40% by
25 m because the lighter vests would otherwise make it a one-shot at 20 m.

### Slow bullets

The 9x39 guns (VSS, VSK-94, AS Val, 9A-91, Groza) fire at 270–280 m/s and the .45 Vector at 260 m/s.
For the close ones that is their price. The VSS and VSK-94 are meant for medium range and are the
weakest weapons of their class there (4.2 s at 40 m against 2.2 s for the SVD), and the AS Val is a
rifle that plays like an SMG past 25 m. Each of the three gets one of: a falloff of only 10% (damage
kept at 0.90 instead of 0.70–0.80), or a faster bullet; both can be tried in the lab.

### Every weapon playable

The model's table "Is every weapon playable" lists, per level, how far each weapon is behind its
class's best at its own best range, and any peer that is at least as good on kill time at all four
ranges, kills a magazine, aim time, reload and weight. What it still flags on the final tables:

| Level | Weapon | The model says | What the model cannot see |
|---:|---|---|---|
| 1 | NeoStead 2000, MP-153 | 86% and 50% behind the best shotgun at 10 m | 12 shells; a fast second shot |
| 1 | Kedr, Kiparis | Their best range comes out as 20 m, where they are 52% and 45% behind | At 10 m they are within a quarter of the class's best |
| 1 | SKS, Remington 700 | The SOK-94 and the TOZ-122 match them on everything | Reach and spread; precision |
| 2 | UMP45, KS-23M | 44% and 40% behind at 20 m | Three hits close; a 23 mm shell |
| 2 | FN FNC, AK-74N | The AK-74M and the Vepr match them on everything | The FNC's first-shot spread and curve; the AK-74N's ammo ladder and draw time |
| 3 | VSSK, Ash-12, G3SG/1, SOCOM 16, PKP, Groza | 26% to 248% behind at 10 m | The uniques: one hit that kills, pierce, wall fire, three ammo types |
| 3 | VSS, VSK-94, AS Val | 33% behind at 10 m | Silence; they are medium-range guns measured at their worst range |

None of these is beaten where its point lies, by the judgement of the weapon's own row in section 9.
They are the ones to look at first when the balance is played.

Playable is not equal. A weapon is brought up at its own range and left weak outside it: buckshot
stays a close-range round, an SMG stays poor at 40 m, a bolt rifle stays poor at 10 m. A fix that
makes a weapon good at a second range is the wrong fix unless that range is its role (slugs, the
P90's reach).

### Small magazines

A 20-round automatic still kills a target with its magazine: every one makes 1.25 kills a magazine
at 20 m and real accuracy, against 1.5 to 2.5 for its 25- and 30-round peers. It must have
something to cover for the ten missing rounds, small, of its own kind:

| Weapon | Level | Covers with |
|---|---:|---|
| Kashtan | 1 | Reload 2.0 s against 2.6 s, aim 0.15 s against 0.22 s, 1.7 kg against 2.8 kg |
| PP-2000 | 2 | Four hits against 4.5, reload 2.1 s against 2.4 s, 1.4 kg |
| MP7 | 3 | Four hits against five (pierce 0.50) |
| 9A-91 | 3 | Reload 2.4 s against 3.0 s, 1.8 kg against 3.4 kg |
| Groza | 3 | Aim 0.18 s against 0.25 s, three ammo types; its reload (3.2 s) is slower than its peers' and should not be |
| AS Val | 3 | Reload 2.5 s against 3.0 s, silent |
| Ash-12, SCAR-H | 3 | Three hits against four |

So only the Groza lacks a clear cover: its reload goes to the class's 3.0 s or under.

## 8. Recoil characters

| Character | What the player feels | Rewards | Weapons |
|---|---|---|---|
| **Normal** | Today's recoil, unchanged: a steady climb from the first shot | Pulling down, long bursts | most weapons |
| **Tapper** | The first three or four shots barely move; then it climbs steeply | Taps and short bursts at range | AKS-74U, AK-74N, Vepr (two or three), AK-12, RPK-74M; the M4A1's milder run |
| **S curve** | A clear sweep to one side, across, and back | Learning the pattern | Kashtan and FN FNC (narrow); Vityaz (mild), MP7, AS Val |
| **Laser** | Almost no movement, low damage or pierce | Tracking, long sprays | Kedr, MP5, PP-2000, L85A2, P90, A-545, VHS-2, MSBS Radon, FN Minimi, VSS, VSK-94 |
| **Kicker** | One large kick, slow fire | Placed single shots | the bolt and lever rifles; G3SG/1 |
| **Wild** | Random side kicks | Hip fire inside 10 m, nothing else | PPSh-41, AKMSU, vz. 58, 9A-91, SR-3M Vikhr |

Normal is the default: a weapon keeps today's recoil unless its row in section 9 names another
character. Randomness goes down on the new ones except Wild, and curves get wider so they can be seen
and learned. Each class has at least two characters at every level. The weapons and the columns each
one changed are in [weapon bands](weapon-bands.md#recoil-characters).

What each character is in the game's camera model (`scripts/wiki/recoil.js`, aimed, over 200 seeded
paths), as the curve tests of `scripts/weapon-balance/audit.test.js` check it:

- **Tapper:** shot 3 or 4 of a run is at most 0.4 of the way the same kicks without the run would
  take it (0.24 to 0.37), the climb from shot 6 to 12 is 1.5 to 1.9 times as steep, and a tap after
  the run's pause (0.2 to 0.3 s) kicks as a first shot again.
- **S curve:** at least a quarter of a degree of view each way, the same on every path, and back
  towards centre at the magazine's end. Neighbours of a level start to opposite sides: the Kashtan
  right and the Vityaz left, the MP7 left and the AS Val right. The Kashtan and FN FNC keep their
  narrower curves of 2026-12-16 (0.1 to 0.25 degrees).
- **Laser:** at most 0.6 of the camera movement of its class's Normal gun at the same fire rate over 20
  rounds (0.22 to 0.57).
- **Wild:** after 10 shots the side is 0.6 to 0.7 degrees from centre against 0.05 for a Normal gun,
  to either side at random, and 98% or more of 10 rounds from the hip stay inside a torso's width at
  10 m. Held for 10 rounds, 73 to 80% stay inside that width at 20 m and half or less at 40 m.
- **Kicker:** a bolt or lever rifle's kick is 1.7 times an AK-74M's and is back on the aim point
  before its next round. A semi-automatic's cannot be: the way back starts only after the weapon
  could fire again (recoil.md), so the SVD, SVU, SOK-94 and SKS carry each kick into the next shot.
  The SKS kicks 0.4 as far as the AKM: by the camera it is closer to a Laser.

### Recoil is part of the kill time

A character changes how many rounds hit, so it changes the kill time as much as damage does:
`rounds to kill = hits to kill / accuracy`, and the kill time is those rounds at the weapon's fire
rate. Each character multiplies the accuracy of section 2, on top of its fire rate and bullet speed:

| Character | 10 m | 20 m | 40 m | 70 m |
|---|---:|---:|---:|---:|
| Normal | x1.00 | x1.00 | x1.00 | x1.00 |
| Tapper | x0.86 | x1.14 | x1.31 | x1.14 |
| S curve | x0.97 | x0.95 | x0.94 | x0.98 |
| Laser | x1.27 | x1.25 | x1.23 | x1.08 |
| Kicker, bolt or lever | x1.00 | x1.00 | x1.00 | x1.00 |
| Wild | x0.95 | x0.92 | x0.90 | x0.93 |

How they were measured, in the camera model, for the weapons of each character against the Normal gun
of their class and level with the same fire rate and magazine (Kiparis, Vector, AKM, AK-74M, H&K
416A5 and Fort-401's recoil): a burst from rest, aimed, at the full rate, of 10 rounds at 10 m, 6 at
20 m, 4 at 40 m and 2 at 70 m. The player pulls down at the slope of the weapon's mean climb over that
burst, misjudged by 30% (a normal draw a burst), and does not follow it sideways; pulling down keeps
the climb small, so its taper is off (recoil.md). Each round's aim also errs on both axes by a normal
spread, set at each range so that the Normal gun puts section 2's share of its rounds on a torso of
0.4 x 0.6 m. A character's multiplier is its share over that. The audit's test "recoil characters move
the share of a burst on a torso" prints them.

- The Tapper and Laser figures depend on how well players pull down: with the pull-down misjudged by
  15% the Tapper is x0.75, x0.97, x1.08, x1.04 and the Laser x1.10 to x1.02; with 45%, x0.95, x1.28,
  x1.49, x1.26 and x1.39 to x1.14. The S curve and Wild figures hardly move.
- The S curve costs little because a quarter to half a degree is inside a torso to 20 m; a player who
  follows the sweep loses nothing.
- Wild costs little in these bursts: a side kick is about 0.1 degree of view for each of its config
  numbers and stops at 2.2 degrees right and 2.4 left, so the vertical climb decides more. It costs
  much more in a long spray (above).
- A semi-automatic Kicker has no single figure: fired at its full rate against a Normal kick at the
  same rate, the SVD is x0.87, x0.81, x0.81, x0.88, the SOK-94 x1.06 to x1.00 and the SKS x1.43 to
  x1.13.
- Not in it: spread, the hip shake, the weapon's own animation and a moving target. Live shots and
  hits per weapon replace these figures once there are enough.

What they do on level 1 guns at 20 m against a median vest, each weapon's own multiplier at 20 m (the
fire rate and bullet speed of section 2 left out):

| Weapon | Character | Hits | Accuracy | Rounds | Kill time | Magazine left |
|---|---|---:|---:|---:|---:|---:|
| AKM | Normal | 3 | 25% | 12 | 1.1 s | 18 of 30 |
| AKS-74U | Tapper | 3 | 28% | 11 | 0.9 s | 19 of 30 |
| SKS | Kicker | 2 | 35% | 6 | 1.0 s | 4 of 10 |
| Kedr | Laser | 4 | 29% | 14 | 1.1 s | 16 of 30 |
| PPSh-41 | Wild | 4 | 24% | 17 | 1.0 s | 54 of 71 |

So a weapon's damage, fire rate and magazine are set together with its character: a Laser pays in
damage or pierce, a Tapper in a steep climb for anyone who holds the trigger, a Wild gun in
everything past 10 m held, and a Kicker in its fire rate. Spread, kick size and weight move the same
accuracy figure by smaller amounts.

## 9. Weapons

Each weapon's role and recoil character. Every number that moved from main, weapon by weapon, is in
[weapon-bands.md](weapon-bands.md) ("Three levels" and "Recoil characters").

### Level 1

| Weapon | Class | Role | Recoil |
|---|---|---|---|
| Kedr | SMG | Fastest aim, lightest | Laser |
| Kashtan | SMG | Short reload, 20 rounds | S curve |
| Kiparis | SMG | Highest fire rate of the plain ones | Normal |
| PPSh-41 | SMG | 71 rounds: the level's volume gun | Wild |
| Uzi | SMG | Hardest hit, slow, heavy | Normal |
| Vityaz | SMG | All-round; ammo to levels 2 and 3 | S curve, mild |
| MP5 | SMG | Accurate; ammo to levels 2 and 3 | Laser |
| AKS-74U | Rifle, close | A rifle that handles like an SMG | Tapper |
| AKMSU | Rifle, close | Hard hit, short reach | Wild |
| AKM | Rifle | Three hits, the medium-range standard | Normal |
| SOK-94 | Rifle, semi | Two hits, 10 rounds | Kicker |
| SKS | Rifle, semi | Two hits, long reach; ammo to level 2 | Kicker |
| TOZ-66 | Shotgun | Sawn-off: widest cone, 1.8 kg | — |
| TOZ-34 | Shotgun | Tight cone: the slug gun | — |
| Lancaster | Shotgun | Fastest reload of the doubles | — |
| MP-153 | Shotgun | Fast second shot | — |
| Remington 870 | Shotgun | Hardest single shot | — |
| NeoStead 2000 | Shotgun | 12 shells, slow reload | — |
| TOZ-122 | Sniper | Fast bolt | Kicker |
| Remington 700 | Sniper | Most precise | Kicker |

With these a sniper rifle kills with one chest hit through every level 1 vest under 0.45 and needs
two against Reinforced, Corsair's front and Army, which is what Heavy and Chest pay their weight for.

### Level 2

| Weapon | Class | Role | Recoil |
|---|---|---|---|
| SR-2M Veresk | SMG | Fastest fire, short reload | Normal |
| UMP45 | SMG | Three hits, slow fire, quick aim | Normal |
| PP-2000 | SMG | Compact; ammo to level 3 | Laser |
| AK-74N | Rifle | Tap rifle; ammo to level 3 | Tapper |
| AK-74M | Rifle | The level's standard, quick aim | Normal |
| Vepr | Rifle | Lightest, fastest reload | Tapper, short |
| Valmet Rk.62 | Rifle | Most pierce | Normal, strong |
| vz. 58 P | Rifle, close | Light, fast fire | Wild |
| FN FNC | Rifle | Hard to control, tight first shot; FNC III to level 3 | S curve, growing |
| L85A2 | Rifle | Longest reach | Laser |
| RPD | Machine gun | 100 rounds, through cover | Normal |
| Benelli M4 | Shotgun | Semi-automatic | — |
| SPAS-12 | Shotgun | Eight shells | — |
| KS-23M | Shotgun | 23 mm: its own ammo, one shot | — |
| SV-98 | Sniper | Precise bolt | Kicker |
| Winchester 1894 | Sniper | Light, fast lever | Kicker |

### Level 3

| Weapon | Class | Role | Recoil |
|---|---|---|---|
| Vector | SMG | Close-range king | Normal, fast |
| P90 | SMG | 50 rounds, reach | Laser |
| MP7 | SMG | Pierce 0.50: the anti-Heavy SMG | S curve |
| 9A-91 | Rifle, close | 1.8 kg, 20 rounds | Wild |
| SR-3M Vikhr | Rifle, close | Moves like an SMG | Wild |
| Groza | Rifle, close | Three ammo types, three roles | Normal |
| AS Val | Rifle | Silent, 20 rounds | S curve |
| M4A1 | Rifle | The hip-fire rifle: the one weapon comfortable from the hip, made for the Freedom exoskeleton's running game | Tapper |
| AK-12 | Rifle | Pierce 0.45: against Heavy | Tapper |
| A-545 | Rifle | 900 rounds a minute, low pierce: against light kits | Laser |
| VHS-2 | Rifle | Tightest spread | Laser |
| FAMAS | Rifle | Fast fire, steep climb | Normal, strong |
| H&K 416A5 | Rifle | Hardest-hitting automatic | Normal |
| MSBS Radon | Rifle | Longest reach: 35–70 m | Laser |
| FN SCAR-H | Battle rifle | 20 rounds, deliberate | Kicker |
| Ash-12 | Unique | Kills with one hit to the head; uncomfortable on purpose (slow aim, heavy, slows the player, big kick) | Kicker |
| G3SG/1 | Unique (DMR) | Tap rhythm at range, 10 rounds | Kicker |
| SOCOM 16 | Unique (DMR) | Pierce 0.80: the armour breaker | Kicker |
| RPK-74M | Machine gun | 45 rounds, the light one | Tapper |
| FN Minimi | Machine gun | Fastest sustained fire | Laser |
| Fort-401 | Machine gun | No movement penalty | Normal |
| PKP Pecheneg | Machine gun | Through walls, 100 rounds | Normal, strong |
| Saiga-12K | Shotgun | Reach for a shotgun | — |
| Vepr-12 | Shotgun | Eight shells, fast | — |
| Jackhammer | Shotgun | Automatic, inside 25 m only | — |
| VSS, VSK-94 | Sniper, silent | Automatic, 20 rounds, medium range | Laser |
| SVD | Sniper | Semi-automatic standard | Kicker |
| SVU | Sniper | Quicker aim | Kicker |
| VSSK Vychlop | Sniper | Pierce 0.72: against Heavy | Kicker |

**Uniques.** The Ash-12, G3SG/1, SOCOM 16 and SCAR-H are each their own weapon, as are the PKP, the
Groza with its three ammo types, the VSSK, the KS-23M and the Jackhammer. The class rules of section
7 do not apply to them: their range, damage and handling stay as they are, and a change to one is
made for that weapon alone.

Level 3 needs the fewest weapon changes: its roles were built one by one already.

## 10. Ammo

1. One default ammo per weapon, at the weapon's own level.
2. An upgrade ammo moves the kit to the next level and must close the gap of rule 10: the weapon
   with it needs no more hits than that level's own class median.
3. Ladders today: Vityaz and MP5 (1, 2, 3), SKS (1, 2), PP-2000, AK-74N and FN FNC (2, 3).
   To add, one per class and level where missing: AKM (1 to 2), UMP45 (2 to 3), RPD (2 to 3).
4. A same-level alternative is a different role, as the Groza's three: close damage, damage at
   distance, pierce.
5. Shotguns carry buckshot and slugs and swap in a match; no other class is designed around a swap.

## 11. All in on one thing

A set is a rounded kit (rule 5). A min-max kit is the opposite, and usually a mix of pieces from
several sets (armour is the exception: that is mostly Zubr): every slot picked and rolled for one
bonus, with the booster and the artefact that feed it, and whatever armour and pockets that leaves.
The model's table "All in on one thing" gives each level's ceiling from pieces, rolls and booster:

| All in on | Ceiling today | Where it comes from | What it costs | Change |
|---|---|---|---|---|
| **Speed** | +14% at every level, +19% with a Spring carried, +24% while it is active | A speed roll on vest, trousers and boots (3% each), the speed booster (5%) | The lightest vest of the level (0.20, 0.45, 0.62 chest) | None: it exists and it shows |
| **Sound** | Steps 15% quieter | One roll, on the boots only | Nothing | Trousers can roll quiet steps too, and a quiet set's bonus adds to it: 15% + 15% + 10% |
| **Armour** | The level's heaviest set with an armour roll on every piece (+0.03) and a back armour roll (+0.06) | Zubr at level 3: 0.95 chest, 0.98 back | 35 kg, no sprint to speak of | None |
| **Artefacts** | Level 1: 2 containers; levels 2 and 3: 3, with search time -50% and Pilgrim's power +15%; more only by giving up pockets, six places in all | The pure artefact set, gloves' search roll, the artefact booster | Pilgrim's 32 kg; at level 1 Hunter's 6 kg Dar 2M | None beyond section 5 |
| **Isolation** | Level 1: 0.65 a piece at most, never immune; level 2: 1.0 with every roll and the full skill; level 3: 1.0 with either | The isolation set with an isolation roll on every piece | Armour for its weight | None beyond section 5 |
| **Handling** | Levels 1 and 2: one roll of each kind, on the gloves (aim time 8%, recoil 10%, reload 15%); level 3: aim time 31%, recoil 20%, reload 42% from built-ins across the kit | Gloves at levels 1 and 2; Veles, Duty and Combat pieces at level 3 | At level 3 the heavy vests those pieces belong to | None: level 3 is where it stretches |
| **Stamina** | Sprint cost -40%, recovery +38% to +54% | Rolls on vest, trousers, boots and pack | Nothing | None |
| **Carrying** | +14 kg at levels 1 and 2, +16 kg at level 3 | Rolls and the weight booster | Nothing | None |

Two rules follow. Nothing in this design may cap stacking: a mixed kit that goes all in on one
bonus is meant to pass every set on that bonus and lose on the rest. And a bonus that only one slot
can carry cannot be min-maxed, which is why sound gets a second slot.

## 12. Rolls and boosters

Every slot's rollable kinds and strengths are in the model's report ("What each slot can roll"),
read from each item's mask. The changes:

- **Backpacks roll +1 ammo bag** (rule 13): character 16 of every backpack's mask, as body armour
  has it. Oxygen tanks too.
- **Trousers roll quiet steps** (rule 20), as boots do: 10/12/15%.
- **Respawn backpacks are the exception.** A pack that shortens the respawn time (the field radio,
  the anti-radar) is a normal backpack of its level for pockets, with no ammo bag built in and no
  ammo bag roll: it is for dying more often, not for shooting more (the owner, 2026-12-17).
- **Isolation is a threshold, not a scale** (rule 21). Partial isolation wins no fight, so almost
  nobody takes an isolation roll over a combat one; it matters at 100%, where a player can stand in
  an anomaly and shoot out of it. A roll adds 0.15 to 0.25 to a piece and Resistance up to 0.25 more,
  and both stay as they are. What was broken is who could reach 100%: level 1's Chemical protection
  at 0.50 a piece got there. Section 5's base values set the threshold by level instead: never at
  level 1, only all in at level 2, with the skill or the rolls at level 3.

| Booster | Effect | Playstyle it feeds |
|---|---|---|
| Aiming | Breath sway -20% | Gunfighter, sniper rifles |
| Artefact | Search time -25%, artefact wear | Artefact |
| Regeneration | Regeneration +30%, starts 1 s sooner | Heavy, Recovery mixes |
| Respawn | Respawn time -20% | Any |
| Speed | Speed +5%, stamina recovery +10% | Mobile, Silent |
| Weight | Carry limit +5 kg, melee knockback | Heavy, Pockets |

No booster feeds Isolation, Chest, Back or Pockets directly. Boosters stay level-free: the same six
at every level, each worth more to the playstyle it feeds.

## 13. The model

`node scripts/kit-model/model.js [tables folder]` prints, for each level: every set (weight, armour by
zone, isolation and anomaly damage, pockets, bags, containers, hits to kill by class, the gold kit,
built-ins and set bonus), each set against the best mixed kit, the most a kit can stack of one
bonus, what each slot rolls, every weapon
(hits against the lightest, median and heaviest vest and the next level's, rounds, kills a
magazine, kill time at four ranges) and the pieces outside sets; then the boosters.
`node scripts/kit-model/design.js <srp-026g> <folder>` writes this note's armour, isolation and
falloff numbers into a copy of the tables, to run the model on. Neither changes the game.

## 14. What players do

From the same matches (1,506 public matches, 424 players; "top" is the 50 best by kills to deaths
with 20 or more matches, "rest" the 211 others with 5 or more).

| | Top | Rest |
|---|---|---|
| Play at level 3 | 49 of 50 | 206 of 211 |
| Kit uses in a whole set | 13% | 29% |
| Pieces with three rolls | 91% | 49% |
| Kit weight, armour and weapons | 30.8 kg | 25.6 kg |
| Rifle / sniper rifle / SMG / machine gun / shotgun, share of kit uses | 64 / 24 / 6 / 5 / 1% | 51 / 31 / 10 / 3 / 4% |
| A speed booster in the pockets | 77% of kits | 47% |
| A second weapon carried | 12% | 43% |

Rolls the top hold, of the pieces that can roll the kind (a random draw would give about a quarter
on vest and trousers, a third on gloves, a half on boots):

| Slot | Almost always | Almost never |
|---|---|---|
| Vest | Movement speed 88%, armour 85% | Isolation 7%, slowing when hit 11%, blast 1%, back armour 4% |
| Trousers | Movement speed 92%, carry limit 60%, armour 53% | Isolation 8%, crouch speed 4%, stamina lost on hit 1% |
| Boots | Movement speed 91% | — (isolation 35%: the one slot where it is taken) |
| Gloves | Reload 84%, recoil 81%, aim time 79% | Isolation 3%, grenade throw 0% |
| Backpack | Carry limit 86%, weight 83% | Blast 7%, back armour 19% |
| Weapon | Fire rate 70%, range 55% | Spread 6%, weight 2% |

What this says about the design:

- **Levels 1 and 2 have no public play to measure.** A new account starts at level 3, in the Keeper
  set with an AK-12. Everything this note sets for levels 1 and 2 is judged by the model alone until
  players are there.
- **Speed is not a min-max choice, it is the default**: nine in ten top pieces that can roll it
  have it. Section 11's "all in on speed" describes what nearly everyone already wears.
- **Mixes win at level 3**: one top kit use in eight is a whole set. The commonest kit is a heavy
  vest and trousers with Nomad's boots and gloves and Keeper's container. Rule 5's set bonuses are
  aimed at exactly this gap.
- **Isolation is as the owner said**: off the head it is 3.6% of top rolls, boots apart. Half of the
  top take the Resistance skill instead.
- **SMGs and shotguns are barely played at level 3** by the top (6% and 1%); the AK-12 (a quarter of
  top kit uses), the VSSK, the VHS-2 and the SCAR-H lead.

## 15. Not designed yet

Grenades and traps, medicine, melee, helmets and masks by level, stamina and the carry limit, the
Zubr and exoskeleton weights, oxygen tanks, pistols by level, and whatever mechanic comes next.
Each gets a row in section 3 before any of its numbers move.

## 16. Order of work

1. Level 1 armour, isolation and pockets (section 5), with the SMG pierce and sniper damage of
   section 9: the furthest from the rules.
2. Falloff by class at all three levels (section 7).
3. Recoil characters, one class at a time (section 8).
4. Level 2 and level 3 isolation and armour.
5. Set bonuses, with the mixed-kit check (section 6).
6. Ammo ladders (section 10).

Each step is played in the [balance lab](weapon-lab.md) before it becomes a pull request, and its
model figures replace the "now" columns here.
