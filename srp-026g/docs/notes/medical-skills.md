# Medical skill tree

Source: `scripts/content-edit/medical-skills-1.json`, listed in `release/content.tsv`.
The third skill tab has 39 points in a full build: fifteen skills, of which
the two tier-5 unlocks exclude each other. Thresholds count points in earlier
tiers of this branch: 0, 3, 7, 12 and 17. In rows 2-4 the painkiller's skills
are in column 1, and the antitoxin's in column 4 of rows 1-4. The 2026-11-19 changes below
were released in revision 68 (#2258); the 2026-12-06 ones (Second Wind in row 1, Sharp Eye 12/15/18 %,
Fleet Foot) are not released.

| Tier | Required points | ID | Skill | Per rank / unlock | Maximum |
|---|---:|---:|---|---|---|
| 1 | 0 | 342 | Brothers in Arms | Incoming allied damage -50% | One rank |
| 1 | 0 | 302 | Fast Bandaging | First-aid kit and bandage use time -5% | -10% |
| 1 | 0 | 324 | Second Wind | +20/+30/+40 stamina as an antitoxin takes effect | +40 |
| 2 | 3 | 301 | Potent Painkiller | Painkiller duration +5/+6/+7 s (no protection since 2026-12-10) | +7 s |
| 2 | 3 | 311 | Metabolism | Regeneration starts 0.5 s sooner | 1.5 s sooner |
| 2 | 3 | 312 | Medical Training | First-aid kit and bandage healing +8% | +24% |
| 2 | 3 | 314 | Sharp Eye | Aim time -12/-15/-18% while an antitoxin is active | -18% |
| 3 | 7 | 303 | Numb Legs | Sprint stamina -20% while a painkiller is active | -40% |
| 3 | 7 | 321 | Adrenalin | Movement +5% below 30 body health | +15% |
| 3 | 7 | 325 | Fleet Foot | Movement speed +3/+4/+5% while an antitoxin is active | +5% |
| 4 | 12 | 323 | Unflinching | Bullets' slow -10% while a painkiller is active | -40% |
| 4 | 12 | 332 | Strong Bones | Arm and leg maximum health +10% | +50% |
| 4 | 12 | 333 | Concentration | Reload speed +10/+15/+20% while an antitoxin is active | +20% |
| 5 | 17 | 334 | Full Recovery | Health regenerates to full | One rank |
| 5 | 17 | 322 | Additional Medicine | One extra medicine per medicine pocket | One rank |

Fast Bandaging's factor comes after the stock one (`medkit::set_active` 0x33D481, then the patch's hook) and only for an
item that heals: the painkiller's delay is never shortened. Before revision 50 a rank took 2 % (counted on recorded
matches: the largest delays left at rank 5 are 1,750 ms of a 2 s medkit); from 50, 5 %: no recorded delay exceeds it.

The four-column layout, from tier 1 down to tier 5 (`R` Full Recovery and `M`
Additional Medicine, one or the other):

```text
| - B F W |    Brothers in Arms, Fast Bandaging, Second Wind
| P M T E |    Potent Painkiller, Metabolism, Medical Training, Sharp Eye
| N A - L |    Numb Legs, Adrenalin, Fleet Foot
| U S - C |    Unflinching, Strong Bones, Concentration
| - R M - |    Full Recovery XOR Additional Medicine
```

Points held: tier 1 = 6, tiers 1-2 = 18, tiers 1-3 = 26, tiers 1-4 = 38; a full build 39.

## Potent Painkiller: time only (the owner, 2026-12-10)

The owner: "the painkiller's factor −0.01 a rank skill should change to not increase pain protection and
only increase time (it can be a bit more to cover for the nerf)"; then the time: "10 -> 15/16/17".

- **Potent Painkiller** (301): the painkiller's active time +5, +6 and +7 s at ranks 1, 2 and 3 (was
  +1.5 s a rank): 15, 16 and 17 s instead of 10 (11.5, 13 and 14.5 before); its pain protection is the
  painkiller's own at every rank, the hit's coefficient 0.9 (was 0.9 - 0.01 a rank, 0.87 at rank 3).
  Ranks, place and transport (modifier 43, bits 0..2) unchanged.
- Where: `medical_skills.rs` `PAIN_DURATION_MS` (one table, by rank), read by
  `Skills::pain_duration_ms` (start, tick, restore, HUD, overdose's `Running`); `medical::protect` no
  longer reads the skill (`pain_coefficient` is gone); the lobby's Alt medicine card (`MatchEffects.as`
  `PAIN_DURATION`, the same seconds: Duration 10 -> 17 s at rank 3, pain protection as the card's); the
  skill's tooltip (`medical-skills-1.json`: +5, then +1 and +1, +7 at the full rank) and its description
  in the twelve languages ("Adds to the painkiller's duration:"). The server and the bots do not model it.
- The overdose (medicines.md): with one Black Market Medkit the overlap is at most its relief's 10 s at
  every rank, as before (the painkiller's relief, its 1 s use and its active time, is 11 s or more); at
  rank 3 the painkiller pressed up to 5 s before the medkit (2.5 s before) still covers all of it. Only
  back to back medkits (the second's relief 3 s after the first's ends: its use and heal; 2.8 s with
  Fast Bandaging 2) can share a longer painkiller: at most its relief - 3 s, 13, 14 and 15 s at ranks
  1 to 3 (10, 11 and 12.5 s before; rank 3 +2.5 s, 50 of the infection pool's 100; an overlap of 5 s
  already kills from a full pool).

## The antitoxin column of 2026-12-06 (owner decisions)

The owner: "let's move antitoxin second wind to lvl1, sharp eye should get +7% per pop and let's make
another lvl3 antitoxin skill, which is 3 points +3/+4/+5 speed bonus"; then Sharp Eye "12 / 15 / 18 %".

- **Second Wind** (324) moves to row 1, column 4 (0 points needed); its effect, ranks and transport are
  unchanged.
- **Sharp Eye** (314): the aim time -0.12/-0.15/-0.18 added to modifier 49's sum while an antitoxin is
  active (was -0.05/-0.10/-0.15); three ranks as before. The Alt antitoxin card's "Aim time" line follows.
- **Fleet Foot** (325, new, row 3 column 4, Second Wind's old place): while an antitoxin is active
  (set_active's flag, as Sharp Eye and Concentration: from the press, its use time and its 15 s), the
  movement speed +0.03/+0.04/+0.05 (the value at each rank, as the column's others: rank 2 is +4 %, not
  +7 %) added to modifier 4's sum S4, as the gear's speed: v x (1 + S4 + bonus). Icon: the antitoxin and a
  badge of two chevrons (`make_icons.py` `chevrons`). Texts st_srp_medical_325_* in the twelve languages
  (English "Fleet Foot", Russian "Лёгкий шаг"); the Alt antitoxin card gets a "Movement speed" line
  (st_srp_medicine_movement_speed). Transport: modifier 45 bits 14-15 (16384.0 a rank).
- Where the speed is taken (`sprint_state.md`, "Speed"): the clips' rate is `movement_speed` 0x2DBB50's
  value when the animations are selected, the step's length is capped every step by `max_speed` 0x2DC010
  at desired x max(0, 1 + S4). Fleet Foot is in both: `medical.speed` (0x2DBC84, where movement_speed's
  walked and aimed branches join, before the floor of the minimal ratio) adds ratio x bonus, and
  `movement.cap` (0x2DC068, the site #3316's step-cap commit declares, with the same row) scales the
  desired speed by (f + bonus) / f, f the kit's max(0, 1 + S4) read through the getter. A speed the kit
  stopped (S4 at -1 or below) stays stopped. Adrenalin's and Oxygen Rush's factors still multiply the
  result at the function's end.
- Its start and end: medkit::set_active runs `medical.duration_start` (0x33D41B) both ways after storing
  m_active; for an antitoxin of a Fleet Foot holder it now asks for a selection (+33Eh), as patch 94 does
  at a heal or a wound for Adrenalin, so a state held with the same keys (Shift held) takes the new speed
  at once, on and off. The natural end is set_active(0) too (medkit::tick 0x33DA3E). With #3316 merged its
  per-tick comparison sees the same change and finds it in the game's own selection (no second one); without
  it, these two selections are what make the clips follow, and the cap follows at every step either way.
- Saved builds: moving a skill up only adds to the points above every row, so every build the tree before
  allowed stays valid as it is (no refund, nothing for `SkillsTree::settle` to take back; the server test
  `second_wind_in_row_one_keeps_every_build_saved_before`). Nobody holds Fleet Foot. The kits' modifier
  blocks are unchanged (Sharp Eye's ranks travel as before). The new account's grant stays valid.
- A simulation change: the `next` row of `simulation_changes.tsv`.
- Checked (implemented and tested, not played, not released): patch-crate tests (806; `medical`'s ranks with Fleet
  Foot's field and its refusal of 65536, Sharp Eye 12/15/18, Fleet Foot's clip and cap rules); i686 Clippy gives no
  warning in the files changed (its errors on main are in other files); `check_medical_skills_026g.py` `check_fleet_foot`
  (Unicorn, the exe built here): movement_speed whole from its entry to 0x2DBC91 for walk, aimed, sideways, back,
  crouch and sprint, and max_speed whole, the real getter of modifier 4 at S4 0, +0.15, -0.1 and -1.5, ranks 0..3,
  an antitoxin made with the real record layout (the pool's name inline at +0, the amount at +10h, beside the
  template's six at 0) on and off beside an active painkiller and science medkit: v x (1 + S4 + bonus) and desired
  x (1 + S4 + bonus) floored as the game's, a stopped speed stopped; set_active's site with an antitoxin, a science
  medkit and a painkiller, on and off: +33Eh set only for the antitoxin of a holder with a rank; the same outcomes for
  kits 0 and 2. Sharp Eye's, Second Wind's and the file's other checks pass; its first, `check_pressed_entry`
  (Medic's Lifebone entry), fails on main too (0.82, want 1.0). `check_movement_bonuses_026g.py`,
  `check_hooks_026g.py` (28 ok), `check_engine_026g.py` pass. `survarium` skills tests (11) with the new one;
  CPU Ruffle on the lobby movie built from source: the medical harness passes (every skill at its edit list's
  position and pips, the icons' pixels, 325 included) once its stale `pocketUnits` call with three arguments
  (failing on main) is left out; the weapon-details harness passes its medicine lines (Aim time 88/82 %, Movement
  speed 103/104/105 %, green, fitting in every language) and stops later at the reroll window's check, as on main.
  Not run: a match in the game (the owner's live game ran through the work, his rel85 test setup was up at the end).

## Full Recovery and Metabolism (owner decisions, 2026-12-02)

The owner: "remove supply pocket survival skill and replace it with a skill which let's you
passively heal fully", "similar to what rations already give", "it needs a new icon also",
"three stacked rations", "new perk should exclude additional medicine"; then "we need to nerf
metabolism a bit", "each metabolism skill should give +0.5s up to 1.5s and other 2.5 s should
become built in", "is 3 points", "skill stays where it is"; "speed up regen default values a
bit", "so that if people put everything into regen it starts to feel", "regen build should start
healing 2s and heal in like 5 seconds, no? otherwise medkits are always better"; the 2.5 s in the
data, not in code; Rations keep their -2 s (-1 s since 2026-12-03).

- **Full Recovery** (334, tier 5 column 2, one rank, in Supply Pocket's place): passive
  regeneration goes to full health (the only source since 2026-12-03; the Rations did too before): modifier 9 (`engineer_use_time`) +1, which
  srp sums into the kit's block and exe patch 94 reads as the regeneration limit's raise
  (`regeneration-booster.md`). It and Additional Medicine
  exclude each other. Icon: three Rations stacked (the booster's lobby render, cell [10, 3];
  `make_icons.py`, `icons-069.tsv`). Texts st_srp_medical_334_* in the twelve languages.
- **Supply Pocket** (331) leaves: saved points come back (`SkillsTree::settle`, no new rule: a
  skill the tree no longer has), and the kits are sent again, reshaped as for any change of it.
  Its bit 16 of modifier 43 is no longer read.
  Additional Medicine saved beside it stays. Deep Pockets is the one weapon perk left.
- **Metabolism**: 3 ranks of 0.5 s (was 4 of 1 s); a saved fourth rank comes back.
- **Every player** regenerates sooner and faster, in the data (`regeneration-1.json`):
  `regeneration_timeout` 5.5 s (was 8; a float now, which the game's reader 0x320458 takes as it
  takes the int), body, head, arms and legs 6.25 % of their maximum a second (were 3 %; pain keeps
  10 %).
- **The regeneration bonuses** (`modifications.tsv` 1090-1094, the gear's three slots and the
  Rations' built-in 1094): +10/+15/+20/+25/+30 % (the owner, 2026-12-03, "a tiny bit" less, whole
  numbers; +12.5..+37.5 % in revision 81, +5..+15 % before); since 2026-12-04 three, 1092-1094
  +20/+25/+30 % (`three-grades-1.json`). One bonus drives every pool's speed,
  pain's too (body_part::regenerate's modifier 2, 0x32A4E2). Since 2026-12-03 only body armour and
  trousers roll it; backpacks no longer do (they roll backpedal speed and explosion damage instead,
  `built-in-bonuses.md`), and a backpack's built-in one stays (bm_back_8 +25 %, edge_back_6 +30 %).
- **What it gives** (the owner, later: pain "no bonuses should be 10s, bonuses 4s", "body parts
  from 16s to 8s", one shared bonus): no bonuses, the body back to its 50 % in 8 s (16.7 s before)
  and pain 0 to 100 % in 10 s, 5.5 s after a hit; Metabolism 3, three +37.5 % pieces and the
  Rations (speed x2.5) and Full Recovery: the body 0 to 100 % in 6.4 s and pain in 4 s, 2 s after a
  hit. Since 2026-12-03 the most is a rolled +30 % vest and trousers, edge_back_6's built-in +30 %
  and the Rations' +30 % (speed x2.2) with Full Recovery (the Rations no longer heal to full): the body 0 to 100 % in 7.3 s and pain in 4.5 s, 3 s after a
  hit with Metabolism 3.
- A simulation change: the `next` row of `simulation_changes.tsv`.

## Icons (owner decision, 2026-11-22)

The owner: "let's change icon for additional medicine skill, it should have many medkits/bandages,
right now it conflicts with sharp eye, second wind, concentration"; "I would also make painkiller and
antitoxin icons have small icon bottom right, just like we did for technical skills". Each drug
skill has its own icon, made as the technical tree's item skills are
(`scripts/medical-skills/make_icons.py`, using `scripts/technical-skills/make_icons.py`): the drug's
lobby render (its config's `ui_desc/icon` cell of `LobbyMenu_AmmoIcons`) filling the square, a
white badge in the bottom-right corner.

| Skill | Render | Badge |
|---|---|---|
| 301 Potent Painkiller | painkiller [10, 1], the ampoule | plus (a longer painkiller) |
| 303 Numb Legs | painkiller | 0.69d0 `modifiers/11.png`, a runner (sprint stamina) |
| 323 Unflinching | painkiller | `modifiers/0.png`, a shield (hits' stopping power) |
| 314 Sharp Eye | antitoxin [16, 1], the syringe, on the diagonal | `modifiers/7.png`, a crosshair (aim time) |
| 324 Second Wind | antitoxin | `modifiers/10.png`, lungs (stamina) |
| 333 Concentration | antitoxin | stopwatch (reload speed) |

Additional Medicine (322) shows the military medkit and the Medikit fanned with a field dressing in
front (the owner's pick of eight); its `survival/11.png` is no longer used. Each skill has its
own class (`MedicalSkill069<id>`) in `SkillIcon069.as`; `icons-069.tsv` names every icon's sources.

## The antitoxin's skills and the 2026-11-19 retune (owner decisions)

- New column 4 of rows 2-4, the antitoxin's, three ranks each (the owner's
  values); painkiller skills in column 1 (Potent Painkiller moved to row 2
  for it), and every painkiller skill shows the painkiller's icon, every
  antitoxin skill the antitoxin's (Additional Medicine's, the owner: "we
  already have it in Add. Medicine"; since 2026-11-22 each its own, "Icons" above). Row 1 is Brothers in Arms (column 2)
  and Fast Bandaging: its 3 points open row 2; Metabolism row 2 column 2,
  Medical Training column 3.
- "An antitoxin" is a drug whose data/influences heal the infection pool and
  nothing else (`drug::Effect::Antitoxin`; the science medkit heals infection and
  the body: a medkit). "Active" is native set_active's flag, as for the
  painkiller (its use delay included): from the press, the antitoxin's 1 s of
  use and its 15 s of active time (the owner, 2026-11-20: "it should last 15
  seconds"; 10 s before), whatever hits its holder (a bullet no longer stops
  an antitoxin, drug-interrupt.md); his death ends it.
- Sharp Eye (314, new, row 2): while an antitoxin is active, the sight's aim
  time (modifier 49, as it comes up and as it goes down) takes -0.05/-0.10/
  -0.15 added to the kit's sum: B x max(0, 1 + S - bonus). Icon: retail
  0.69d0 `survival/11.png` (Additional Medicine's; since 2026-11-22 its own, "Icons" above).
- Second Wind (324, new, row 3): when an antitoxin's active time begins (its
  use delay over, the first tick of medkit::tick's active time, right after
  its remove_affects), its holder's stamina +20/+30/+40, never past its
  maximum. Once a use.
- Concentration (333, row 4, the name kept; the owner: "it is still
  concentration"): its sight sway while a painkiller is active is gone; now
  reload speed +0.10/+0.15/+0.20 added to modifier 13's sum while an
  antitoxin is active, at every reload state (the clip speed B x (max(0, 1 +
  S) + bonus)). Three ranks (was four); no longer exclusive with Unflinching.
  Unflinching and Numb Legs show Potent Painkiller's ampoule (`survival/1.png`; since 2026-11-22
  each its own, "Icons" above).
- Take Cover (313) leaves the tree ("useless, we will rethink it"): its
  native code and transport field stay, nothing sets them.
- Metabolism: four ranks of 1 s (was five of 0.5 s), row 2.
- Thresholds 0/3/7/12/17 (were 0/3/10/15/20; the owner: "the jump from lvl 2
  to lvl 3 is too big").
- Saved skills (`SkillsTree::settle`, no new rule): Take Cover's points come
  back; Metabolism's fifth rank and Concentration's fourth come back; a
  skill whose row the saved points no longer reach comes back, with the rows
  it opened (Potent Painkiller in row 2 now needs 3 points in row 1). The
  kits are sent again.
- Held Alt, the antitoxin's card shows Concentration ("Reload speed") and
  Sharp Eye ("Aim time") lines (srp's texts, st_srp_medicine_*);
  Second Wind's is a flat amount and has none.
- It changes what a match computes: words in `simulation_changes.tsv`'s
  row 68.

## Brothers in Arms in tier 1 (owner decision, 2026-11-14)

The owner: "move brothers in arms skill from lvl3 to lvl1 and make it single
point to give +50".

- Skill 342 moves from tier 3 to tier 1, column 1, and takes one rank, which
  gives the whole -50% of a teammate's damage (what its two ranks of -25%
  gave). The thresholds stay 0, 3, 10, 15 and 20. Tier 1 holds 6 points, tier 3
  holds 5 (Numb Legs column 2, Adrenalin column 4), a full build 31.
- Its tooltip is a ranked skill's, the description and the value: "+50%",
  and "Current value: 0%" until the point is taken. The dictionaries' texts
  state no number and are unchanged. The lobby wraps a one-rank skill's
  tooltip at 250 px (`PerkTipRenderer`, as the unlocks' sentences): where the
  line is longer, the value goes to the next line. Both text rows keep their
  space inside the green span ("<green> +50"), so the wrap takes the value
  whole (Ruffle split " <green>+50" after its plus).
- Transport: its three bits at 21 of modifier 43 stay and hold 0 or 1; 2..7
  are refused (no medical skill at all). The exe (`BROTHERS`, an unlock:
  the hit times 0.5) and the lobby's `KitModifiers.as` take the same.
- Saved skills (`SkillsTree::settle`, no new rule): a saved rank 2 becomes
  rank 1 and its point is free again. The rank that stays counts from tier 1,
  so tiers 2 and 3 are always kept. Tiers 1-3 and 1-4 hold one point less
  than they did with both ranks, so a build saved with rank 2 loses a row
  when that point was the last one the row asked:

  | Saved with rank 2 | Taken back besides the second rank |
  |---|---|
  | tiers 1-3 held exactly 15, tier 4 taken | tier 4's skills, and the tier-5 unlock if taken |
  | tiers 1-3 held 16 or more, tiers 1-4 exactly 20, a tier-5 unlock taken | the tier-5 unlock |
  | any other | nothing |

  A saved rank 1, or none, changes nothing. What is taken back is refunded
  (one more point in the tiers above opens the row again), the kits are sent
  again, and a Supply Pocket taken back reshapes them as any change of it.
- It changes what a match computes (a teammate's hit at one rank): it has its
  `simulation_changes.tsv` row.

## Brothers in Arms: the teammate is the hit's attacker (2026-12-14)

The owner: "fix it right". The skill halves every hit a teammate deals. From its first build (#1177)
to 2026-12-14 it took the teammate from the wrong field, and almost never worked.

- Every hit enters a player through `base_player::hit`, the hit receiver's vtable +24h (0x2D9A60:
  bullets and the gun's stock from `bullet::try_pierce`, blasts from `bullet_manager::explode`) or
  +20h (0x2D9AE0: traps, damage zones, the Sponge's cloud, Toxic Smoke). Its second argument is the
  attacker, a player's +110h (null for a damage zone's own hit); `hit_info::hit_info` stores that
  object's +4 byte, the place, at hit +44h (0x32BA52; 0FFh with no attacker). Kill credit and the
  kill feed read it (`generate_killed_event`, 0x2D9F09).
- The hit's +20h is its initiator: the bullet itself, a grenade's or a Sponge's hit inflictor, null
  for a trap's and a zone's hits. Its +4 is the hit's id (`hit_body_part` hands it to `hit_by_type`,
  0x2E50BF): a bullet's is the match's count of bullets fired, a grenade's and a Sponge's FFFFFFFFh.
  The skill read that as the place: it halved the bullets numbered 0 to 19 whose number was a
  teammate's place, from anyone, an enemy too, and nothing else.
- Now: `medical.hit` (order 1, after the hand kill) takes the attacker from the hit's +44h
  (`vostok::melee::DealingHit::attacker`, none for no attacker or the victim's own hit), finds its
  player on the active roster and halves the damage when it is the victim's teammate (the team rule
  of Cascade and Blast Drill: the same team, 0 or 1; in Free for All each player's team is 4 + his
  place, so nobody). It covers every hit a teammate deals: a bullet, the gun's stock (still lethal:
  500 of the hand kill's 1000), a grenade's blast (0.26g's grenades have no fragments: only a gun's
  fire, 0x2E251A, and the stock's hit, 0x33ABF6, emit bullets), a trap, a Sponge's splash and
  cloud, Toxic Smoke. A damage zone's own hit (fire, radiation, anomalies) and the victim's own hits
  are left as they are. On a teammate's grenade Blast Drill multiplies with it, as designed.
- `fields_026g.tsv`'s `medical_hit owner` (+20h, typed as a player with its place at +4) is gone.
- Proof: `check_brothers_in_arms_026g.py` deals hits through the game's own path in Unicorn
  (`base_player::hit` with the arguments `try_pierce`, `explode` and the trap's `hit_victim` give it,
  `hit_info::hit_info`, `hit_impl`, `hit_body_part` and the patches' chain, to the damage
  `hit_by_type` is handed): a teammate's bullet number 4321, his grenade and his trap halved, an
  enemy's bullet number 1 (the teammate's place) whole, Free for All whole. Main fails it: the
  enemy's bullet halved, the rest whole.

## Concentration until 2026-11-19 (owner decisions, 2026-11-06 and 2026-11-09)

Replaced on 2026-11-19 (above): this is what it was.

- New skill 333, tier 4 column 4, 4 ranks; Strong Bones column 2, Unflinching
  column 3. Unflinching and Concentration exclude each other (antiskills both
  ways, as Supply Pocket and Additional Medicine).
- Since 2026-11-09 (the owner: "reduce sway by 5% per skill point when
  painkiller is active"): while a painkiller is active (the same test as Numb
  Legs and Unflinching), the sight's sway is 5% less a rank (-20% at rank 4).
  It replaces the 2026-11-06 hearing effect (environment -10% / opponents'
  sounds +10% a rank, the local player only), which is gone with its sound
  sites (commit 61205cf06 has them).
- The sway is the game's own: modifier 61 `breath_vibration` ("Sight sway",
  the gear's -20 % bonus 1210), and Concentration adds -0.05 a rank to it,
  as percentage points (skill-design rule): the gear's -20 % and rank 4
  together give -40 %, never below no sway.
- It is part of the match: every game of it computes the aimed weapon's sway
  in the simulation (weapon_core::tick), so it has its `simulation_changes.tsv`
  row.
- Name kept ("Concentration", retail 0.69's st_trained_ears_name); the
  description says "While a painkiller is active, reduction in sight sway:"
  with the stock "Sight sway" words of each language.
- Icon: retail 0.69d0 `skills/survival/15.png` (a brain), bytes unchanged,
  MedicalSkill069333 (`icons-069.tsv`).

## 2026-11-06 changes (owner decisions)

- Unflinching: 4 ranks of -10% (was 2 of -20%), the same -40% maximum; tier 4,
  now column 3. Its modifier-45 field is 3 bits at bit 4 (16.0 a rank, 0..4).
  Saved ranks above the old 2 cannot exist, so no new refund rule.
- Numb Legs moves from tier 1 to tier 3 (column 2). Tier 1 then holds 5 points,
  so tier 2 opens at 3 (was 5) and tier 1 still leaves a choice.
- A row unlocks the branch points it asks, whole: the stock window (and srp's
  walk after it) rounded the reached `branch_points` down to fives, which would
  leave a threshold of 3 locked. The lobby source (`CharWindow.as`) and
  `SkillsTree::unlocked_branch_points` take it whole; for the stock tree, whose
  thresholds are fives, nothing changes.
- The skills window's progress bar reaches a row's mark at that row's
  `branch_points` from the tree and moves evenly between two rows
  (`CharWindow.indicatorPoints`): the medical tab marks 3, 10, 15 and 20; a
  stock tab (0/5/10/15/20) draws its points as before.
- Tiers 3 and 4 shuffled: tier 3 Brothers in Arms column 1, Numb Legs 2,
  Adrenalin 4; tier 4 Strong Bones column 2, Unflinching 3.
- Saved skills: `SkillsTree::settle` refunds a saved Numb Legs only when rows 1
  and 2 no longer hold its 10 points (ids unchanged); a full build saved before
  stays as it is.
- Potent Painkiller is additive (until 2026-12-10, "time only" above): +1 percentage point of pain protection a rank
  (the hit's coefficient minus 0.01 a rank, never below 0: 0.9 -> 0.89, 0.88,
  0.87, so 10% -> 13%) and +1.5 s, replacing the relative +8% a rank. The
  descriptions say it adds to the painkiller's protection; the lobby's Alt
  medicine card uses the same rule. Held Alt, the medicine cards also show Numb
  Legs, Unflinching and Concentration (a painkiller) and Take Cover (a medicine
  that heals) as lines of their own, "100 -> current %" (alt-weapon-stats.md).
- Icons: Numb Legs shows Potent Painkiller's `survival/1.png` (the same
  embedded bitmap, MedicalSkill069301; its own MedicalSkill069303 is gone). Take
  Cover shows retail 0.69d0 `skills/physical/15.png` (234 "Mobility", a crouched
  soldier; MedicalSkill069313, bytes unchanged), a try the owner judges in game;
  Medic keeps `survival/14.png`.

## 2026-11-05 retune (owner decisions)

- Numb Legs (new, 2 ranks): while a painkiller is active, sprinting costs 20%
  less stamina a rank. Sprint cost only; jumps and other costs are unchanged.
- Take Cover (new, 2 ranks): first-aid kits and bandages heal +10% a rank while
  the player is effectively crouched, checked at each heal tick. It multiplies
  with Medical Training. Effective crouch is the controller's, which stays set
  under a low ceiling, never the crouch key.
- Unflinching (new; 4 ranks since 2026-11-06, 2 before): while a painkiller is
  active, the movement slow of bullets (their stopping power) is 10% less a rank. It multiplies with Spring's
  factor, whose active already removes the slow.
- "A painkiller is active" is native set_active's flag on a painkiller in the
  player's inventory: the whole time its pain protection is linked, from the use
  (0x33D638) to its end (0x33DA3E).
  The Black Market Medkit's painkiller effect after its heal (since 2026-12-03,
  medicines.md) is none: no painkiller skill acts on it (`Relief`, `Relieved`).
- Fewer ranks, the same or a near maximum: Potent Painkiller 3 x (+8%, +1.5 s; additive +1 point since 2026-11-06);
  Fast Bandaging 2 x -5%; Medical Training 3 x +8%; Adrenalin 3 x +5% below
  30 health (was 20); Brothers in Arms 2 x -25% (one rank of -50% in tier 1
  since 2026-11-14). Metabolism and Strong Bones keep five ranks.
- Potent Painkiller shows both values per rank and in the final result.
- Medic (341) leaves the tree; it returns later in an anomalous tree. Its native
  code (activation sharing, the Larkspur 20-instance pool, the length clock) and
  its transport bit 20 stay as they are. It returned in the artefact tree:
  Cascade (542) sets bit 20 (artefact-skills.md), so a Larkspur's
  activation heals the teammates within 6 m (Cascade's reach) with its glow; since the owner's
  rev51 games every kind's activation (Spring, Lifebone, Onyx) plays its glow on them, a
  Lifebone's also heals (`share_active`). The sections below about Medic describe that code.
- Supply Pocket and Additional Medicine move to tier 5 and exclude each other,
  symmetrically; Supply Pocket keeps its exclusion of 111 and 113.
- Saved skills are settled when an account loads (`Account::repair`,
  `SkillsTree::settle`): ranks past a skill's levels, Medic, Additional Medicine
  beside Supply Pocket (Supply Pocket stays: it shapes the saved loadout) and
  skills whose row is no longer reached are taken back. Their points are free
  again (points to spend are the level minus the points held), the kits are sent
  again, and the five-items-a-pocket cap handles pockets that become overfilled.
- Icons: unchanged 0.69d0 survival PNGs chosen by the owner: Numb Legs
  `survival/9.png` (since 2026-11-06 `survival/1.png`, above), Take Cover `survival/14.png` (Medic's former icon; since 2026-11-06
  `physical/15.png`),
  Unflinching `survival/7.png` (`scripts/medical-skills/icons-069.tsv`).

Current equipment limits (owner clarification): **six quick slots total**, shared
between supply pockets and artifacts. Six supply pockets leave no artifact slot;
four supply pockets leave at most two artifact slots. Each supply pocket holds
**at most five items after all bonuses**, including Additional Medicine. Storage
stacks and ammunition quantities are not restricted to five.

Painkiller protection added percentage points (2026-11-06 to 2026-12-10). The stock
coefficient 0.9 means 10% protection: at rank 3 it becomes 0.87, or 13%
protection, for 14.5 instead of 10 seconds.
The English Medic description ended exactly: `"They glow, you shine"`; its texts
leave the edit list with the skill.

Supply Pocket excludes Terminator (111), the existing shooting Supply Pocket (113)
and Additional Medicine (322); the exclusions are symmetric. Medicine capacity uses category 10,
the native medicine category, excluding whole-pocket items (the boosters).
Whole-pocket items remain one; the server applies the same cap to moves, preset
fills and account repair without deleting inventory stock. The menu uses committed skills, never an unsaved preview. Server reset
validation obtains available branches from the loaded tree instead of assuming
two tabs. The stock movie contains only two icon sets; `SkillIcon069.as`
displays original 0.69d survival PNGs for branch 3 within the existing
skill renderer, their bytes unchanged in `flash/lobby_menu/bitmaps/`, and the drug skills' and
Additional Medicine's made by `scripts/medical-skills/make_icons.py` ("Icons" above);
`scripts/medical-skills/icons-069.tsv` records the sources, mapping and SHA-256.

## Native implementation

`rust/patches/src/medical_skills.rs` contains safe rank parsing and calculations;
`vostok/medical.rs` owns the native object boundary. `medical_skills.toml` declares
patch 94's hooks; this is a code patch ID, not a release revision. The generated
engine library supplies every new call. Fields and sites are in their TSVs.

The unchanged 68-float modifier block transports the ranks as exact integers in
two unused slots, parsed once together (`Skills::parse`); either one invalid
leaves the player with no medical skill at all.

- Slot 43 `armored_trap`, 24 bits, the layout it shipped with: bit offsets 0
  (Potent Painkiller, 0..3), 3 (Fast Bandaging, 0..2), 6 (Metabolism, 0..5),
  9 (Medical Training, 0..3), 12 (Adrenalin, 0..3), 15 (Additional Medicine),
  16 (Supply Pocket), 17 (Strong Bones, 0..5), 20 (Medic, retained: set by the artefact tree's Cascade) and
  21 (Brothers in Arms, three bits: 0..1 since 2026-11-14, 0..2 before). Ranked
  fields keep three bits; unlocks use one.
- Slot 45 `can_defuse_traps`, 16 bits (14 before 2026-12-06): Numb Legs at 0 (2 bits, 1.0 a rank,
  0..2), Take Cover at 2 (2 bits, 4.0, 0..2; out of the tree since
  2026-11-19), Unflinching at 4 (3 bits, 16.0, 0..4), Concentration at 7 (3
  bits, 128.0, 0..3 since 2026-11-19, 0..4 before), Second Wind at 10 (2 bits,
  1024.0, 0..3), Sharp Eye at 12 (2 bits, 4096.0, 0..3), Fleet Foot at 14 (2 bits, 16384.0, 0..3).
  The tree's full set is 64962 (15810 before Fleet Foot).
- Metabolism's field (bit 6) takes 0..4 since 2026-11-19 (0..5 before).
- The parser refuses fractional, nonfinite, negative or too-large values and
  any rank past its skill's levels. The lobby's `KitModifiers.as` parses the
  same. Only the base profile value is decoded.
- Do not repurpose either slot for gear or a trap feature.
- Slot 45 evidence (2026-11-05, the exact 0.26g exe): all 94 calls of the
  modifier getter 0x2D5AE0 and its rounding wrapper 0x2D5B80 resolve to an index
  and none is 45 (44 friendly_trap is read at 0x304D4C, 46 at 0x30500F, 48 at
  0x247054); apply_kit_parameter 0x2F7660 is called with 5, 14, 15, 16 and 17
  only; the name `can_defuse_traps_modifier` is referenced only by the two name
  tables (0x9284FC, 0x9C9C9C), not by code (25 and 64, read by name, have code
  references 0x224609 and 0x22462C); no kit-stride (704h) access reads its
  offset; neither the stock resources.db nor server-game-data.db nor any edit
  list contains `can_defuse_traps`. Only the weighted getter 0x2D5BC0 takes
  indices from configs, which never name it. The same scan finds no read of 43.

Healing uses native modifier 57; the supply pocket uses native modifiers 15 and
64. Fast Bandaging is filtered to healing medicines at the native use-time site,
without altering global modifier 33.

The combo skills' sites (sites_026g.tsv; fields_026g.tsv rows):

- Numb Legs: `medical.sprint`, 0x329AAD in player_stamina::sprint, XMM0 the sprint
  cost a second after modifiers 19 and 67, before the elapsed-time multiply. The
  stamina is embedded at base_player+6C0h (ctor 0x2D6E5C, tick 0x2D8FBC): field
  `player_stamina.player` at -6C0h.
- Take Cover: `medical.medicine_heal`, 0x33D948 in medkit::tick, XMM0 the amount of
  this influence (drug_amount times the elapsed time, after the minimum's comiss;
  the hook keeps the flags for the `ja`), EBP the holder. 0x33D93D was refused: a
  base relocation lies under it.
- Effective crouch: player+494h is the bt_character_controller wrapper (made at
  0x2D6EF1 by 0x3569D0); its +0 the Bullet controller; its +201h byte the
  effective crouch, set by the crouch states' request (0x337810) and cleared only
  when it can stand (+202h; 0x337830) or by a jump (0x2D793E); serialized at
  0x7FBA0; player_step 0x7BDA0 shapes the capsule from it (setup_crouch_state
  0x7F1A0 writes +203h). It is 0.69d's controller +251h.
- Unflinching: patch 54's stagger hook at 0x2DBD89 (artefacts_026g.asm) stays the
  one owner of that site. After Spring's getter it calls patch 94's generated
  entry `medical.stopping` (cdecl: the player, the sum in and out; every register
  kept), which multiplies the sum by the painkiller factor. No second hook.

Painkiller duration is adjusted at start, tick, deserialize comparison and HUD
presentation. Native remaining-time fields remain the sole timer state. Limb
maximum health and regeneration delay are derived once after the constructor
binds the model's owner (site 0x2D706F). Native respawn reset restores that maximum;
loading current health does not multiply it again. Adrenalin reads normalized
body health; native damage and healing request movement selection again.

Medic runs at actual artefact activation (0x313333, ESI item, EDI simulation
time), after native enable/effect and before the activation timestamp/state
assignment. It obtains the source from item+250h / inventory+174h, reads its
simulation core, then visits active places in order. The visual effect helper is
also invoked by deserialize and must never perform this gameplay healing.
It excludes self, enemies, dead/inactive players and targets outside Cascade's reach (6 m;
5 m before the owner's 2026-11-07 change).
Each successful native lookup is an owned reference released on every exit.
For recipients it removes the Larkspur config's affects, fills every body part
like patch 54 (body, head, pain and, since the owner's 2026-11-14 report, both
hands and both legs, each to the recipient's own maximum; artefacts.md), and
adds a native effect instance with the recipient's calculator.
The places it reaches are the copy's for its whole active (since 2026-11-11 patch 109 gives a
Spring's and an Onyx's active to them wherever they go, artefact-skills.md "Resonance or Cascade");
an activation without Medic's bit reaches none.
The source's normal activation and cooldown continue unchanged. Brothers in Arms
uses the same core lookup and team rule, after spawn invulnerability and before
native body-part damage processing. Environmental and self damage are unchanged.

The antitoxin's skills (2026-11-19; `medical_skills.rs` `reload_speed`,
`aim_time`, `second_wind`; `vostok::medical::{reload, aim_start, aim_end,
drug_begin}`; sites_026g.tsv `medical.reload*`, `medical.aim_*`,
`medical.drug_begin`). Concentration's 2026-11-09 sway site (`medical.sway`,
0x31D727) is gone with it.

- Modifier 13 (`reload_speed`) has four reads, one in each reload state's
  get_weapon_lexeme: 0x30E25A (weapon_core_reload_state), 0x30F61D (double
  barrel), 0x30FF07 (pistol, state 314) and 0x3110D5 (the shotgun's
  substate), each the clip speed (+138h, the shotgun's +14Ch) x max(0, 1 +
  S13) with EDI the state, [[EDI+120h]+8] the player. The 93 apply_modifier
  calls resolve to an index (ESI); no other is 13. A lohook after each call
  (6 bytes replayed: push / mov edx,[esp+14h] / mov ecx,[edi+154h]) turns M =
  B x f into M / f x (f + bonus), f the kit's max(0, 1 + S13) read again
  through the getter.
- Modifier 49 (`aim_time`) has two reads: weapon_core::instant_aim_start
  (0x2E1B9A) and instant_aim_end (0x2E1C3B), +5F8h x max(0, 1 + S49) into
  the sight's time (+608h). The lohooks at 0x2E1B9F / 0x2E1C40 (replaying
  `movss xmm2,[edi+604h]`) make M / f x max(0, f - bonus).
- Second Wind: medkit::tick (0x33D790) runs remove_affects (0x33D86D) and
  links the drug_activity node once, on the tick whose remaining time is
  the whole active time (0x33D860). The lohook at 0x33D872 (EDI the drug,
  EBP its holder; `movzx edx,byte [ebp+115h]` replayed) gives an antitoxin's
  holder its stamina (player+6C0h: +0 the most, +6Ch now).
- The antitoxin test (`vostok::drug::effect`, patch 84's too) reads the drug's influences: +280h the records (14h
  each, the pool's name inline at +0, the amount at +10h: a drug is one when, of its records, only infection's amount is above 0; the live config has that one record, a config made from the medkit template would keep its seven at 0), +288h their
  count (medkit::tick's loop, 0x33D8F5 / 0x33DA1B).

## Effect ownership, capacity and duration

Each recipient receives an independent native effect from the source resource.
The original attempt reused mutable effect state and crashed during restore;
independent emission alone still exhausted the particle pool on activation.
The `artefact_lifebone` cook hook at 0x2EC81E requests at least 20 instances before
its asynchronous child cooks allocate their pools. Other resources are unchanged.
The retained crash dump has ten loaded Larkspur objects with distinct resources
and emitters, supporting a per-artefact pool budget. The owner confirmed the
corrected pool no longer crashes on activation near allied bots.

The source calculator freezes the resource's one-second animation until the
artefact ends. Shared effects now use a permanent stateless native calculator
and copy the activation duration into their existing length field. Their native
node stores the activation time. No player/item pointer is retained. The engine's
local visual rollback stream serializes the existing length/start and permanent
calculator pointer; no authoritative gameplay field is added. Ordinary clocks
continue unchanged. This local visual format is not an interchange format between
different executables.

The retained dump reports two 0x310-byte particle-instance allocations per loaded
resource. Raising each pool from 1 to 20 adds 29,792 bytes of records plus 304
bytes of free/active pointers: 30,096 bytes (29.4 KiB) per loaded Larkspur resource.
This excludes nested renderer allocations, allocator overhead and playing nodes.

## Validation and review

Automated checks cover all thirteen skills; not all of them have been played manually.

- `check_medical_skills_026g.py`: ranks 0–5; start/tick/restore durations;
  healing-only use time; native protection; limb health and repeated respawn;
  regeneration; movement threshold and damage/heal refresh; friendly fire;
  team/life/radius filtering; reference balance; independent effects; six shared
  slots and five-item capacity. Outcomes match across two independent heaps.
- Native particle regression: all 20 free-to-active claims at the original crash
  site, arbitrary-order returns and reuse. Rendering is substituted.
- Clock regression: 3/5/6.5-second expiry, timestamp wrap, native length and clock
  serialization, local pointer decoding/restored expiry, unchanged normal clocks.
- Review found that the original visual hook could heal on deserialize. The
  corrected activation hook passes regression checks that visual reconstruction
  never heals and absent visual resources do not suppress gameplay healing.
  Independent source/native-code review found no further blocking issues.
- Rust rank/effect tests and affected patch-crate Clippy pass under Nix/i686.
  Server reset/equipment/repair/preset and bot-loadout tests, plus affected-crate
  Clippy, passed for the medical feature before the final native-only correction.
- `survarium/tests/medical_skills.rs` parses the content-built tree, validating
  the thirteen skills' progression, layout, 32-point full build, exclusions and
  native modifier transport.
- CPU Ruffle exercises the built lobby: medicine and whole-pocket capacities,
  drag limits, unsaved previews, reset, combined slot bounds and the ten original
  0.69 bitmap dimensions/alpha/bounds. Embedded bitmap pixels match the sources.
- Full manifest builds on base 2480a68b3 passed with 18,213 files. The final
  pre-review local patch changed only seven localization files. Latest-main
  integration and four additional locale translations passed the fresh build
  recorded below.
- World round-trip checks passed for eight corpus worlds on fresh A/B and resync
  fixtures; three snapshots from the crashed match passed the earlier ownership
  correction. These run patched codec hooks, not a whole rendered native world.

The last owner-requested local launch was 2026-11-03 19:09:30 UTC with the
retained level-100 CamoBob profile and PvB enabled. Logs confirmed lobby sign-in
and DXVK 2.7.1/Vulkan on the RTX 3060 Ti. That executable was
`1cfb1b387724f64ad6251671f498a7000d0db94d84da13b0ea1712d47cec4c83`, before the
activation-only review correction. Source REVISION remains 44; local revision
45 builds do not reserve a release number. Final glow duration, live two-client
synchronization and release are not claimed by the automated evidence.

Final integration with main b4f6ab938: full manifest build passed for 18,773 files,
with 652 new/changed files (including main's reload and Blackout content). Patch
SHA-256 `fc11460688e72f06faa5ea8f4a12b1858e7ebc467353b2e374eff3f348d5de91`;
server data `a0fa6a2379213c3fb32180373ee262d8662520ca28cb822a6439347f73825125`.
The generated skill tree integration test and compiled lobby Ruffle harness pass.
After the rebase, 38 session rules, 10 account repair, one simulation-list and 15
bot-loadout tests pass, as does session/survarium Clippy. The reviewed executable
passes all eight world round trips on fresh A/B and resync fixtures.

The broader `selftest_026g.py` passed arena, engine ABI, hook/call-shape and
cert-only structural checks before stopping at its Windows-only certificate
check: Linux Python has no `ctypes.WinDLL`. It did not complete its remaining
variants; this is not reported as a full self-test pass. The new lobby source
movie is `eb2ba8b7c606f5978095225a8784585d015d8d5df5edfc110a45c8501aeea0d9`;
its latest-main changes still need an owner gameplay check
before publishing. No release has been made.


## Revision 45 follow-up (2026-11-03)

The owner reported Medic failing between two human allies in live match
`0x2d034412`. Read-only logs/recording confirm both on team 0 and revision 45;
the account read confirms skill 341 selected. Match logs contain resyncs; their
cause has not been established from those logs.

The direct failure was an activation-path bypass. The existing `fire_kind`
detour at 0x313300 activated each ready artefact in arena code, copying native
enable/effect/timestamp/state instructions. The review moved Medic to 0x313333
inside native action, so the normal pressed path never reached it. The fix
calls the existing original-action bridge from each ready artefact's activation.
This preserves multi-artefact activation and Onyx timing, reaches Medic once per
actual activation, and keeps deserialize/visual reconstruction free of healing.

The real-entry regression starts at the detoured 0x313300, runs native Lifebone
activation and checks an ally's health. The exact revision-45 EXE leaves it at
0.1 instead of 1.0. This test also covers multiple Larkspurs, repeated presses,
key-up, and pressing an active artefact while another of its kind is ready.
Production recording E4 profiles contain Medic bit 20: packed modifier 43 is
1,792,557 initially and 12,311,405 later, in all three kits. The account's later
skill list alone was not evidence of the earlier profile, so both were checked.

A separate correctness fix removes the recipient requirement for player+33Fh
(`inserted`). Native remove clears it at 0x2DA79D and insert sets it at 0x2DA869.
It is not serialized life state: the codec writes/reads +33Ch, +33Dh and +33Eh,
not +33Fh. The retained old crash dump has a living active player temporarily
removed during deserialize; that does not prove an ordinary activation saw it
clear. Medic now uses the active roster, serialized alive state, team and
position; fixtures check identical choices regardless of temporary insertion.

These tests establish the bypass and the unnecessary flag dependency; they do
not prove that every live resync was caused by Medic. A fresh two-human match
remains the final played confirmation. The change is not released.

Validation of this follow-up: native real-entry regression, all three kits and
independent heaps, 20-effect particle pool/clock checks; existing artefact
regressions (85 stock, 84 patched); affected Rust tests/Clippy; session booster,
pocket, preset and repair tests; CPU Ruffle medical UI and HUD notice checks.
Eight snapshots from the reported match round-trip through the patched codec
hooks with two fresh heaps and a resync heap. This is not a full native world
simulation. The global localization audit has the same pre-existing medical
catalog/manifest findings on released source and this branch; all ten language
catalogs still have zero missing, extra, empty, placeholder, markup or UTF-8
errors. The complete content manifest build is checked separately.

## Validation of the 2026-11-05 retune

Implemented and tested locally; not played, not released.

- `check_medical_skills_026g.py` (Unicorn, built exe): Potent Painkiller 0..3 and
  Fast Bandaging 0..2 at start/tick/restore, use time and protection, ranks past
  the levels refused (no skill at all); Adrenalin at 0.3/0.29/0.19 health; Numb
  Legs, Take Cover and Unflinching for every modifier-45 rank combination 0..2
  plus rank 3 refused, painkiller active/inactive (an active bandage is no
  painkiller), effective crouch against the crouch key alone, and Spring
  active/inactive through the real stagger 0x2DBCD0; two kits, identical
  outcomes; the Medic checks unchanged. PASS.
- `check_artefacts_026g.py`: 85 stock and 84 patched checks as expected, the
  stagger cases among them.
- Patch-crate Rust tests (121) and i686 Clippy, no warnings.
- `survarium` skills tests (`SkillsTree::settle`), session account (with the
  refund test), rules, persist and simulation-list tests; session/survarium
  Clippy, no warnings.
- `release/build-content 49` (a local build; no number reserved): all 18823
  files the manifest makes are as it makes them; the built tree passes
  `survarium/tests/medical_skills.rs` (positions, thresholds, ranks, 30-point
  build, exclusions, modifiers 43/45/57).
- Ruffle harness on the built lobby movie: `MEDICALSKILLS RESULT pass`.
- `engine_026g.py`, `hooks_026g.py` and `link_026g.py` checks current.

## Validation of Concentration's sway (2026-11-09)

Implemented and tested locally; not played, not released. (The hearing
version's checks of 2026-11-06 went with it; commit 61205cf06 has them.)

- `check_medical_skills_026g.py` (Unicorn, built exe), `check_sway`: the
  native breath tick from 0x31D6F1 to 0x31D72D, the real apply_modifier of
  index 61 and the hook between, for the dispersion 0, 0.3 and 2, the kit's
  S61 0, -0.2, -0.9 and -1.5, Concentration 0..7 (5..7 refused) with and
  without Unflinching (refused beside it), painkiller on/off (an active
  bandage is no painkiller): B x max(0, 1 + S - 0.05 x rank), the argument
  unchanged; kits 0 and 2 the same. PASS; the file's other checks PASS.
- Patch-crate tests (218, the new sway test among them) and i686 Clippy, no
  warnings.
- `engine_026g.py`, `hooks_026g.py` current; `link_026g.py --write`, then
  current; `check_hooks_026g.py` 28 ok. The after_move and lobby-activate
  chains without Concentration's handlers: `check_lobby_scene`,
  `check_lamps`, `check_ragdoll`, `check_weapon_pickup` pass.
- `check_localization_026g.py` PASS; `release/build-content 54` (a quick
  local build; no number reserved) builds, skills_tree.options changed by the
  edit list.
- Ruffle on that build's lobby movie: `DETAILS RESULT pass` (the painkiller
  card's Sight sway line 100 -> 95 % and -> 80 %, green, in every language
  beside its value).
- Not played: how -5 % to -20 % of the sway feels at the sight.

## Validation of the 2026-11-06 changes

Implemented and tested locally; not played, not released.

- Patch-crate `cargo test medical` (3 tests: Unflinching 0..4 and 5..7
  refused, modifier 45 below 128, the additive painkiller 0.9/0.89/0.88/0.87)
  and i686 Clippy, no warnings.
- `check_medical_skills_026g.py` (Unicorn): Potent Painkiller's protection
  0.5 x (0.9 - 0.01 x rank); every modifier-45 combination of Numb Legs 0..2,
  Take Cover 0..2 and Unflinching 0..4 (-10% a rank) plus ranks 3/3/5..7
  refused; the rest unchanged. PASS.
- `survarium` skills tests (the whole-threshold walk, tier 2 at 3, settle:
  a full build saved before the move stays, Numb Legs refunded when rows 1-2
  no longer hold 10), session account tests (the saved row-1 Numb Legs build
  unchanged, kits not sent again) and the simulation-list test; Clippy on
  both crates, no warnings.
- `engine_026g.py`, `hooks_026g.py` current; `link_026g.py --write` (new
  lock), then current.
- `release/build-content 49` (a local build; no number reserved): all 18960
  files the manifest makes are as it makes them; patch
  `fbf094cd39e8d61a959da3d4d43bbc51f8615a9c053928bcd6d38c341a0211cf`, server
  data `ea4ca3e2f8b7d5e2fd2b95192fc4241a9b0ab15c77711c4f3fd563bdc3203fd9`.
  Its skills tree passes `survarium/tests/medical_skills.rs` (positions,
  thresholds 0/3/10/15/20, ranks, 32-point build, modifier 45 = 74).
- Ruffle on that lobby movie: `MEDICALSKILLS RESULT pass` (layout, tier 2
  refused at 2 and open at 3, tier 3 at 10, Unflinching stops at 4, the
  +3% / +4.5 s texts, Numb Legs on the painkiller bitmap, Take Cover's
  physical/15 pixels) and `DETAILS RESULT pass` (Alt card 10 -> 13%,
  Unflinching 5 refused, full combo 74 valid).
- The progress bar (lobby movie built from source, sha256
  `f87241fecf1007c8510fb07d022648a8b20bfd23b6e6f8c249c4d06d793d850c`):
  `MEDICALSKILLS RESULT pass` with the bar's value checked on the medical tab
  (below the row-2 mark at 2, the marks at 3/10/15/20, full with tier 5 taken)
  and on a stock 0/5/10/15/20 tab at every point 0..20 (min(points + 1, 21),
  as before, then full); the old drawing fails the medical marks. `DETAILS
  RESULT pass` on the same movie. Not seen in the game.

## Validation of the 2026-11-14 change (Brothers in Arms in tier 1)

Implemented and tested locally; not played, not released.

- Patch-crate tests (332) and i686 Clippy, no warnings: the field at 21 takes
  0 and 1, 2..7 are refused, a teammate's hit times 0.5.
- `check_medical_skills_026g.py` (Unicorn, the exe built here): a teammate's
  hit 0.8 -> 0.4 at the one rank, the player's own, an enemy's and an empty
  place's unchanged; ranks 2..7 refused, the hit whole; the file's other
  checks PASS.
- `engine_026g.py`, `hooks_026g.py` current; `link_026g.py --write`, then
  current (patches.code alone changed); `check_engine_026g.py`,
  `check_hooks_026g.py` (28 ok) and `check_module_report_026g.py` pass.
- `survarium` (452 tests) and `session` (533) with Clippy, no warnings.
  `SkillsTree::settle` over every distribution of points over the rows that
  the tree before allowed (3,124, a row's skills filled from either end),
  with 0 to 2 ranks: 168 lose row 4 (and row 5 with it), 56 the tier-5 unlock
  alone, every other only the second rank. The account's settle gives the
  points back and sends the kits again.
- `release/build-content 59` (a quick local build without the step cache,
  with Battle stance's retune; no number reserved): 29757 files made, 8 differ
  from players' (skills_tree.options and the lobby movie among them); patch
  `0db5e6613e90082aee7c85b4af6e1404c490fa87467dd6b7ccde3934f1cd0a60`, server
  data `9ae1db0c189a8d2c70661ff503aa29e1d07143ac8aff9cd410465eca30bb5ce9`.
  Its skills tree passes `survarium/tests/medical_skills.rs` (Brothers in Arms
  at [1, 1], one rank, threshold 0, the 31-point build, bit 21 of modifier
  43) and `tests/artefact_skills.rs`.
- Ruffle on the lobby movie built from source: `MEDICALSKILLS RESULT pass`
  (Brothers in Arms in row I with one pip, its point opening tier 2 with two
  more, both tooltip texts) and `DETAILS RESULT pass` (float 43 with 2 at bit
  21 refused, with 1 valid; with the old bound that check fails). The medical
  harness failed on main at its pocket checks, which called
  `LocalPaperDoll.pocketUnits` with two arguments (one since 2026-11-10, "a put
  fills the pocket"): they now check the put.
- The exe's tooltip loop (fill_skills_properties, 0x223E45..0x224058) read
  again: one text a rank from 0 to `levels_amount`, "Current value" below the
  last, no case of its own for a skill of one rank.
- The wiki's skills page is the release's to build, from the patches players
  have (`release/build-site`, `built-from.tsv`): no page changes here.
  `skills-tab/build.py` over the released patches makes main's pages byte for
  byte; with this build's patch it moves the skill to tier I (one rank,
  "+50%") and gives Battle stance +4% / +12%, nothing else.
- Not played: the skills window and the wrapped tooltip in the game, a
  teammate's hit in a match, a live account's settle.
