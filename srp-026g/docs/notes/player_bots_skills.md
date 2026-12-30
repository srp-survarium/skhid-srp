# Player bots: skills and carried weight (0.26g)

The server's own bots ("Player vs Bots", `player_bots.md`) are given skills
by the tier of their kits, so that the heavier equipment of the higher tiers
does not leave them overloaded, and with the builds the best players have at that gear level. Code: `crates/survarium/src/v026g/bot_skills.rs`
(the table `BOT_SKILL_TIERS`), used by the lobby's `play::server_bot`. Tags
as elsewhere: PROVEN, LIKELY, GUESS. Players by label only.

## 1. How carrying works in 0.26g

`gameplay/players/default.player`, `player.stamina_params` (PROVEN, data):
`min_carried_weight` 20, `max_carried_weight` 30,
`max_carried_weight_movement_speed_modifier` -0.2,
`max_carried_weight_spending_speed_modifier` 1.5
(`stamina_base_parameters::load` 0x329120 reads them to +18h, +1Ch, +20h,
+24h).

The client (PROVEN in the exe, image base 0x10000; how it plays is not seen
live):
- **Capacity** = 30 kg + modifier 5 `max_carried_weight`. The modifier getter
  (`apply_modifier` 0x2D5AE0) adds it, not multiplies: index 5 is in the
  additive list at 0x927E08. Its sources are the kit's modifier block (the
  skills) and the items' nodes (modifications).
- **The cost of the weight** (0x329B20, called from 0x2DAAB5 when the weight
  changes): `t = clamp((w - 20) / (capacity - 20), 0, 1)`.
  - **Stamina:** a node of `1.5 × t` on modifier 19 `stamina_spending_speed`,
    which multiplies. At the capacity, stamina is spent 2.5 times as fast.
  - **Speed:** a node of `m × t` on modifier 4 `movement_speed`, which also
    multiplies. `m` is `-0.2 × max(0, 1 + overweight_penalty)`, or 0 when
    modifier 32 `max_carried_weight_ultimate` is set. At the capacity that
    is -20 % speed.
  - So raising the capacity both moves the limit and flattens the slope from
    20 kg.
- **Overburdened** (`player_stamina::is_overburdened` 0x329C60): when the
  weight is at or over the capacity, unless modifier 31 `can_sprint` is set.
  The sprint decision (0x2DBF89) does not sprint an overburdened player.
- The lobby does not let a player press Play with a kit over the capacity
  (its own check; `loadouts.rs`, `rules.rs`). The server's bots are made by
  the server, so nothing but this table keeps them under it.

The skills that touch it (`skills_tree.options`, English texts from
`localization`):

| skill | name | per level | levels | row needs | effect at the most |
|---|---|---|---|---|---|
| 209 | Athlete | `max_carried_weight` +1 kg (revision 75 on; +2 kg in revisions 56 to 74) | 5 | 5 (row 2) | capacity 35 kg |
| 202 | Packrat | `overweight_penalty` -0.03 (revision 75 on; -0.05 in 56 to 74) | 5 | 10 (row 3) | the speed cost × 0.85 |
| 213 | Sprint | `can_sprint` 1 | 1 | 20 (row 5) | "You can sprint while overloaded." |
| 214 | Heavyweight | `max_carried_weight_ultimate` 1 | 1 | 20 (row 5) | "Portable weight no longer affects movement speed, but you can't sprint." |
| 201 | (stamina) | `stamina_spending_speed_skill` -0.04 (live tree, revision 56; -0.02 x 5 to 2026-11-09) | 3 | 0 (row 1) | opens row 2 |
| 208 | (movement speed) | `movement_speed` +0.01 | 5 | 10 (row 3) | +5 % speed |

213 and 214 exclude each other. 209 needs five points in row 1 of the
branch (201 and 204), and 202 needs ten in rows 1 and 2. No item's own
parameters add to `max_carried_weight`. The modifications 1120 to 1123 add
+1 to +4 kg, and the defect 4080 takes 3 kg (`modifications.options`). No
bot item has them.

## 2. The bots' skills before this

A bot is no account. `server_bot` builds its match profile
(`MatchProfile::from_loadouts`) with a modifier block of zeros: no skills, a
capacity of 30 kg. The block is what a match knows of anyone's skills. The
match profile has no skills list (`skills.rs`, `static_info.md` §3.1), and
every client simulates every player from it. So a bot's skills go the same
way as a player's: summed into each kit's 68 modifiers
(`SkillsTree::modifiers`).

How the match server's bots follow each skill: §5.

## 3. What the best players take, by gear level

From a copy of the 0.26g server's database (2026-10-23 04:35 UTC): 407
accounts, 220 of them with skills. Each account's character level comes
from its experience (`Account::level`). Its gear level is the highest
`kit_level` of its kits, the matchmaking's measure
(`session::v026g::matchmaking`). Read with the server's own code. In each
band, the ten best by the hidden balance rating (`g26_balance`) with 20
matches or more. The top three of `player_bots_research.md` (I, B, E) are
in the 11–15 band.

Per skill: how many of the ten take it, and the mean of their points.

| skill | gear 1–5 (12 ranked) | gear 6–10 (23 ranked) | gear 11–15 (94 ranked) |
|---|---|---|---|
| levels of the ten (median, range) | 11.5 (7–22) | 11.5 (9–21) | **29** (16–44) |
| 101 aim time | **7**, 2.9 | **8**, 3.7 | 8, 3.7 |
| 201 stamina spent | 4, 1.1 | **9**, 3.3 | 7, 3.5 |
| 204 stamina regeneration | 4, 1.7 | 4, 1.3 | 4, 1.7 |
| 209 Athlete (+2 kg) | 3, 1.5 | 3, 0.9 | **10**, 5.0 |
| 208 movement speed | 4, 1.3 | 3, 0.6 | **9**, 4.5 |
| 202 Packrat | 2, 0.3 | 0 | 8, 3.6 |
| 102 moving while aiming | 4, 0.9 | 3, 0.4 | 6, 2.6 |
| 103 chamber a round | 2, 0.5 | 5, 1.1 | 2, 0.5 |
| 108 reload | 1, 0.1 | 0 | 4, 0.7 |
| 213 Sprint (overloaded) | 0 | 0 | 2, 0.2 |
| 214 Heavyweight | 0 | 0 | 0 |

Of all 220 accounts with skills, 3 have 213, 2 have 113 and 2 have 111.
None has 214.

So below gear 11 the good players mostly put points into aim time (101)
and stamina (201, 204). From gear 11 on, all ten have the carry skill 209
at five, and nine have 208 at five. Their builds there converge on
101, 201, 202, 208 and 209 at five: player B's whole build, and the core
of A's, Y's and Z's.

What they carry (the same copy, every kit, weights as the lobby counts them,
ESTIMATED: stacks other than ammo are counted by unit). By the highest armour
or weapon level of the kit:

| levels | kits | median | 90th percentile | heaviest |
|---|---|---|---|---|
| 0–5 | 435 | 5.8 kg | 17.9 kg | 27.4 kg |
| 9–10 | 61 | 19.6 kg | 25.7 kg | 28.1 kg |
| 13–15 | 105 | 25.8 kg | 37.6 kg | 46.3 kg |

## 4. What the bots get

`BOT_SKILL_TIERS` has one row per band. A bot's band is the gear level of
its kits (`bot_skills::gear_level`, the same measure). Each row is the
band's skills in the order of their mean points, each taken to five.
Every row keeps the carry path at five: a row-1 skill at five, then 209
at five, which gives 40 kg (the sets are literals of the tree as it was to patch 49: under the tree of patch 54
the server clamps 102, 201, 204 to three ranks, 302 to two and 312 to three, `SkillsTree::modifiers`, and 209,
109, 312 and 311 are then held without the points their rows ask: no value is past the tree's maximum, but the
set is not one the skills window allows). The owner asked for it ("level up max
equipment mass for them"), and the 11–15 players all have it.

The carry path costs ten points that most players below gear 11 do not
spend. So the two lower rows sit a few levels above their band's median
(still within its range), so that aim time is not crowded out.

| band | level | skills | from the data |
|---|---|---|---|
| gear 1–5 (today's roles) | 15 | 101:5, 204:5, 209:5 | 101 first; 204 is that band's row-1 pick (1.7 against 201's 1.1) |
| gear 6–10 | 20 | + 201:5 | 201 is taken by 9 of 10 |
| gear 11–15 | 30 | + 202:5, 208:5 | the band's median level 29; B's build with 204 for 102 |

Every row passes the skills window's rules (`SkillsTree::validate`) at its
level. Each row keeps all of the row below it. Left out:
- **102:** it gives no speed (§5). Given only by the owner's kit (below).
- **103:** the bots would not use it (§5).
- **108:** the bots count a reload by its clip length (§5), and few of the
  ten take it. Given only by the owner's kit (below).
- **213:** two of ten take it.
- **214:** nobody takes it, and it takes the sprint away.

**The owner's kit (2026-10-26, on unless `SRP_BOT_KIT` is `0`/`off`/`false`, since 2026-10-30).** Every row also has
`bot_skills::AMMO_POUCH`: 102:5, 104:2, 108:3 and 109:1, 11 points (levels 26, 31 and 41),
for 109, the extra ammo bag (one more magazine of rounds in the kit). 109 needs 15 points in
the aim branch's first three rows; 101 has 5. The ten more are the least that is neither aim,
damage nor protection: the rest of those rows are 103 (the bolt's cocking speed, so the camper's
rate of fire), 105 (breath hold), 106 and 107 (dispersion). 102 gives +6 % movement speed while
aiming at its three ranks since 2026-11-09 (+5 % at five before; no effect in the client, §5), 104 +15 % weapon swap speed (the bots carry one weapon), 108 +12 %
reload speed: the client reloads sooner than the bots' clip-length timing (`Gun::reload_ms`), so
they wait up to 0.2 to 0.6 s too long until the gun takes the factor from the profile's
modifiers. The test `every_tier_is_a_set_a_player_could_have` checks that the pouch changes no
other modifier.

**Intents, resolved at the start (A372, 2026-11-12).** The rows and the two blocks are no longer sets of points but
intents (`bot_skills::SkillIntent`): the skills in order of want, the skills that may open their rows, and the points to
spend. When the server starts, `bot_skills::BotBuilds` spends them against the players' tree (`resolve`): each wanted skill
in turn first has its locked row opened by the intent's openers in the rows above it (a point at a time, no more than the
threshold needs, none for themselves, a point kept for the skill), then takes as many points as its ranks and the points
left allow; where the points run out, the least wanted go without. The level is the points spent. Every build is checked by
`SkillsTree::validate`, logged ("the bots' skills, gear up to ...": wanted, resolved, level, unspent, what fell short and
why), and a build the tree refuses keeps Player vs Bots off (`pvb::Config::from_env`). The code names no rank count, row or
threshold. Since the tree of 2026-11-09 (102, 201, 204 take three ranks, 302 two, 312 three) the openers are 201 in the
lowest tier (for 209, the carry: the owner kept it, 2026-11-12), 103 in the pouch (for 109) and 301 in the medical block
(for 312 and 311). Since the medical tree of 2026-11-19 (row 1 holds only 302 and 342, 301 moved to row 2; 311 three ranks
since the regeneration pace update) the medical block opens row 2 with 342 Brothers in Arms (one point) and resolves to
302:2, 342:1, 312:3, 311:3, its 9 points; 301 stays an opener for revision 56's tree, where it resolves to 302:2, 301:1,
312:3, 311:3 (`the_medical_block_opens_row_2_on_both_trees`). On the live tree the tiers of gear 6–10 and 11–15 leave 4
of their intents' points unspent (201 and 204 take three ranks there): the intents keep the tests' tree's points. On the tests' tree (five ranks a stock skill) the intents resolve to the old sets exactly
(`every_tier_is_a_set_a_player_could_have`); on the players' tree `tools/check bot-skills-live` checks them
(`on_the_live_data_every_build_is_a_set_the_tree_allows`).

Mass against capacity (revision 98's server game data, every kit of every tier, role, rusher kit and mask; printed by
`on_the_live_data_no_rusher_kit_is_over_its_capacity`). The capacity is 30 kg, 209's 5 kg and what the worn items add.
The speed level is `movement_level`: 1 + 208's movement speed − 0.2 × (1 + `overweight_penalty`) × t.

| tier's kits | mass | capacity | smallest margin |
|---|---|---|---|
| gear 4–5 | 16.35–20.90 kg | 35 kg | 14.1 kg |
| gear 9–10 | 20.05–28.00 kg | 35–36 kg | 7.0 kg |
| gear 13–15 | 25.05–30.20 kg | 35–37 kg | 4.8 kg |

No skill of the bots' builds adds weight or takes capacity. The heaviest gear 6–10 kit loses 10.7 % of its speed to its
weight with the skills before 2026-12-15 (level 0.913, no 202 or 208); with 202 at five (§7) it moves at 0.929.
The heaviest pieces of level 15 (the 20 kg Renaissance torso, the 35 kg Duty exoskeleton) cannot be worn whole with a
rifle and its ammo. The test `no_bot_kit_is_over_its_capacity` walks every role's two kits. A tier kit added to
`bot_kits` is checked against its row the same way.

## 5. Each skill against the bots' code

What every skill given or weighed does in the client, and whether the
match server's bots (`servers/match-server/src/v026g/bots/`) follow it.

- **101 aim time −10 % (given). Helps.**
  - The client: aiming in and out (0x2E1B50 / 0x2E1BF0) start a
    transition whose length is `apply_modifier(49 aim_time, base +5F8h)`.
    So it shortens the transition into and out of the sights. PROVEN
    (read).
  - The bots: no timer stands for that transition. The reflex holds AIM
    toward a target (`reflex.rs`, the `ads_near_m` rule) and fires by its
    own aim error and line check (`clear_shot`). PROVEN (read). A shorter
    transition only brings the sights' accuracy sooner. LIKELY a gain.
- **201 stamina spent, 204 stamina regeneration (given): −12 % and +12 % at
  their three ranks since 2026-11-09 (−10 % and +10 % at five before; the
  tree in the server's game data is the source). Helps.**
  - The bots reckon their own bar (`bots/stamina.rs`, with the kit's 201
    and 204 when `think.stamina_rates` is `kit`) and press SPRINT where the
    way and the pace allow; the client decides whether the sprint happens.
    PROVEN (read).
  - `kin.rs` predicts a held sprint at sprint speed, so a sprint the
    client stops for lack of stamina is mispredicted until the next world.
    More stamina means fewer such stops. LIKELY a gain.
- **202 overweight penalty −25 %, 208 movement speed +5 %, 209 +10 kg
  (given). Followed, and fixed.**
  - `body.rs` moves a body at its life's speed level, read from a world
    (`Kinematics::level_of`; `motor.rs` plans from the pose's speed, which
    comes from that). PROVEN (read).
  - Before this change, a new life moved at the nominal 1 until a world
    showed it moving. That is up to ~5 s, and a 6–10 kit at 0.85 lands
    ~2.6 m off. Also, `level_of` drops readings outside 0.85–1.15, so a
    slower body was never corrected.
  - **Fix:** the match server now gives every body the level its profile
    implies (`bot_skills::profile_movement_level`: the first kit's skills,
    its weight against its capacity, its items' modifications). That level
    is used until a world shows the life's own (`BodyTrack::set_prior_level`,
    `Tracker::set_prior_level`, `Bots::set_speed_level`; set in
    `game/driven/place_setup.rs`).
  - It also applies to humans, who take 208 and 209 too. A weapon's own
    ±0.05 is not counted: it is not in `item_params`.
- **102 moving while aiming (the owner's kit). Followed.**
  - Before revision 77 a positive `movement_speed_when_aiming` gave no speed: `base_player::movement_speed` (0x2DBB50)
    kept the lower of modifiers 4 and 20 together and modifier 4 alone (0x2DBC1D, 0x2DBC47). PROVEN.
  - Since revision 77 (exe patch 228) it adds +4 % a rank while aiming, +12 % at its three. The bots' movement model
    reads it from the kit (`game/driven.rs` `kit_speed_bonuses`, `aim_sum` of `kin::SpeedBonuses`). PROVEN (read).
- **103 chamber a round (the owner's kit; its third rank since 2026-12-15). Followed.**
  - The chamber state divides its clip's time by max(0, 1 + modifier 21) as the reload does with 13 (0x30E55B;
    `stamina_and_modifiers.md`). The bots read 21 from the kit's skills and worn items
    (`guns::Factors::chamber_speed`, `bots/guns.rs`), so a bolt or pump fires again when the game lets it. PROVEN (read).
- **108 reload (the owner's kit). Followed.** A reload takes `reload_time / max(0, 1 + modifier 13)` (0x30E25A); the
  bots read 13 the same way (`guns::Factors`). PROVEN (read).
- **213 / 214 (not given).**
  - 213 lets an overburdened player sprint, which `kin.rs` would follow:
    it predicts the sprint from the keys.
  - 214 stops the sprint (the game's text). The bots would press SPRINT
    and be mispredicted, since `kin.rs` knows no such rule.
- **Pain and health skills (110, 211).** Nothing in the bots reads them; the game applies them to the bot's body
  (since 2026-12-15, §7).

## 6. Not verified

- In a live client: that a bot's kit with these modifiers moves and sprints
  as computed. The formulas are read from the exe, not measured.
- That the weight the match counts (`inventory::update_weight` 0x2FC6E0) is
  the lobby's sum (`Loadout::weight`). LIKELY.
- 214 (traced): `base_player::can_sprint` 0x2DBFC4 refuses the sprint while modifier 32 is above 0 (through 0x2D5CD0;
  `stamina_and_modifiers.md`, row 32), besides the weight's speed cost it removes (0x329BD0). PROVEN. So 214 takes the
  sprint away and stays out of the bots' builds.

## 7. The doubled builds (2026-12-15)

The bots' points are at least doubled. Each tier has a last block (`BotSkillTier::last`), spent after the
pouch and the medical block, whose points open its rows: on only with the owner's kit, the medical block, and a tree that
has every skill of it (`bot_skills::last_block`; the tests' tree, 0.26g's own archive, has no medical, technical or
artefact tab, so its builds stay as above). On the live tree the builds came to 70, 72 and 92 points (35, 36 and 46
before); the skills the bots' code learned since add on top in gear 1–5 and 6–10 (76 and 78 with the pocket skills,
Dexterous Hands and Grenadier), and
gear 11–15 gives up its fillers for them. Each higher tier keeps what the lower has.

| new | points | what it gives | the bots |
|---|---|---|---|
| 202 ×5 (gear 1–10) | 5 | the weight's speed cost × 0.85 | followed (`movement_level`) |
| 112 Bear Arms | 1 | a slow weapon does not slow | followed (`kit_speeds`, the first guess too) |
| 103 third rank | 1 | bolt and pump 4 % faster | followed (`guns::Factors`) |
| 207 ×2 | 2 | fall damage −30 % | followed (modifier 30) |
| 404 Blast Drill ×2 | 2 | own and teammates' grenades hurt half | passive |
| 324 ×3 | 3 | opens Strong Bones' row; nothing for a bot (no antitoxin) | — |
| 332 Strong Bones ×5 | 5 | arms and legs +50 % | followed (the bots' pools, `pools::LimbMax`) |
| 322 Additional Medicine | 1 | a third medkit and a third bandage in their pockets | followed (the kit tables, below) |
| 106 ×3, 107 ×3 | 6 | hip and moving spread −12 % | passive (only shots not aimed in) |
| 113 Deep Pockets | 1 | one more pocket (no second weapon: no bot kit has one) | followed (the kit tables, below) |
| 401 Dexterous Hands ×3 | 3 | the ammo crate's 3 s take in 2.3 s; a battery's take animation ×1.3 | followed (the crate's hold, `plays/resupply.rs`) |
| 203 Grenadier ×2 | 2 | frags and smokes thrown at 1.2 times the speed (17 to 20.4 m/s), about 40 % farther | followed (`arc::Grenade::thrown_with`: every throw planned and tracked at the kit's power) |
| 211 ×3 | 3 | a hit takes 30 % less stamina | passive |
| 201 third rank (gear 1–5) | 1 | stamina spent −4 % | followed |
| 205 ×2 (gear 6–15) | 2 | stamina after a kill | passive |
| 502 ×5 (gear 1–10; gear 11–15 holds it) | 5 | Resistance | followed in the zones' cost |
| 501 ×3, 512 ×2, 523 ×4 (gear 11–15) | 9 | Forest Protection (bullets −20 % in an anomaly); 501 and 512 open 523 | passive |

- Left out: 321 Adrenalin (the body model drops a speed reading that far over the kit's), 214 (no sprint), 402 Dense Smoke (a cloud longer than the bots' model of it),
  334 Full Recovery (322 excludes it, and the pockets follow 322's third medkit and bandage).
- No 208 in gear 1–5 and 6–10: with it the gate bench's unplanned falls off the route
  rose 12 % a kilometre walked (z 3.9; jumps failed per press unchanged), so its five points went to 502 ×5. It costs
  the bench's bots 4.7 % of their kills a minute (they are 2.6 % slower). Gear 11–15 keeps 208, which it held before.
- Gear 11–15's fillers (105, then 110) gave their points to the skills the bots' code learned; none is left since 203.
  Gear 1–5 and 6–10 have no filler: those skills added their points on top, so those tiers end above double.
- **Grenade power.** The game throws a grenade at `throw_power × max(0, 1 + S27)` along the view
  (`grenade_set_core::throw_grenade` 0x30A250, call 0x30A2DE). Every place's kits carry their S27 (`KitPockets`, from the
  profile's kit block and worn items), so the tracker flies every place's frags and smokes at it, and a bot plans its
  frags (`reflex/grenade_arc.rs`) and smokes (`think/smoke_uses.rs`, the smoke's re-check before the pin) at its own.
- **Faster hands.** The bots' guns take a weapon out and put it away in `show_time` and `hide_time` / (1 + modifier 22)
  (skill 104, `guns::Factors::swap_speed`), so a battery's use waits the bot's own holster (`plays/zone_take.rs`), not the
  longest of the game data's. The crate's hold is `HOLD_MS` as the client counts it with Dexterous Hands
  (`technical_skills::Skills::crate_elapsed`: 3200 ms in 2462 at rank 3).
- **The pockets** (`loadouts::BotPocketRoom`, `bot_pockets`): the room is what the game's kit layout of the bot's armour
  and its tier's skills opens (`KitLayout::of_kit`): Deep Pockets' pocket, and Additional Medicine's one more unit of a
  medicine. The pockets are filled in this order, as many as open (three at least): the medkits and the bandages to the
  room's units, a trap role's traps, the radio, then one RGD-5; the radio takes the last pocket filled. So a trap role
  with five pockets carries a grenade too, and the smoke of the bot tuning goes in a free pocket where one is left
  (`KitSmoke::place`). Every bot kit is one the game's layout keeps (`every_bot_kit_is_kept_by_its_layout`, on the tests'
  data and on the players').
- The speed band: the fastest bot is 1.1026 on revision 98 (1.1526 while gear 1–10 had 208), inside the grids' 1.00–1.20
  and under the 1.11 the grids fly their jumps at.
- Every packed rank is within the game's caps (`the_game_reads_every_rank`: modifiers 43 and 45 as `medical_skills.rs`
  parses them, 47 as `technical_skills::Skills::parse`, 40 as `artefact_skills.rs`).
