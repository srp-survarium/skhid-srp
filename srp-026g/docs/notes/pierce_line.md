# Pierces: what wall a weapon's bullet gets through, and its best round on the card

The owner, 2026-11-05 (PR #1340, decided after testing it in the game): the weapon card says the
hardest wall material its bullet gets through and the damage it keeps there; the stats a round
changes show the weapon's best round ("99% of the time people use the best ammo"), a shotgun's by
kind, Buckshot and Slug (its players switch between them).

## The owner's rules

- **The rule is the game's:** a bullet gets through a material when its penetration P is above the
  material's armour A (`try_pierce` stops it at P <= A; A = 0 lets every bullet through). No other
  threshold. The VSSK with 12.7x54 VPS (P 0.84) gets through stone.
- **The value:** the material and the damage kept after it, `Concrete · 44%`: k = 1 - q^3 (2 - q), q = A / P (exe
  patch 175) against that material, 100 % at A = 0, rounded to a whole percent. Computed per
  weapon and round by the lobby (P = bullet_pierce x k_arp, single precision; below).
- **Weapon card only.** The ammo card keeps its own armour piercing stat, no Pierces row.
- **The card (normal view):** one row, `Pierces: <material> · <percent>`, of the weapon's best round:
  the harder material, then the higher percent. Compared with the other card's best, in the card's
  better / worse colours (harder wins, same material: higher percent wins, equal neutral); a weapon
  without it shows a dash, neutral. Ctrl neutral, as every row.
- **The other stats a round changes** show the weapon's best round too, each its own best (the rounds
  can differ per stat), compared best against best as today: Damage (the bar: the weapon's damage x
  the highest k_damage x pellets of its rounds), Armor penetration (the bar: x the highest k_arp),
  Bullet speed (the fastest round).
- **No round is listed:** held Shift the card shows main's rows plus Bullet speed and Pierces in
  their places, with the same best values.
- **A shotgun of both kinds** (from the data: among its rounds one of more than one pellet,
  `data/buck_shot`, the round's card line 165, and one of a single projectile), shown alone or
  beside another such shotgun: Damage, Armor penetration, Bullet speed and Pierces each its label
  alone over two rows, `• Buckshot <the best of its pellet rounds>` and `• Slug <the best of the
  others>`, the words alone (no calibre or shot size), bulleted and stepped in 16 px under the
  stat, at 0.8 of a row; the same held Shift; kind against kind between the two. **Beside any other
  gun it is a gun of slugs** ("gun vs shotgun should just be gun vs slug, with no slug
  indication"): its best slug's rows as any gun's, no kinds shown, compared best against best. Its
  native Damage and Armor penetration bars show its best slug's. Every value takes the usual
  colours (equal, Ctrl and a missing side neutral); no rows are padded. A shotgun of one kind (the
  KS-23M: buckshot only) is any weapon: its best round.
- English and Ukrainian, and every other dictionary.

## The words

| tier: material (`armor`) | key | English | Ukrainian |
|---|---|---|---|
| `glass` (0: glass, foliage, cloth, water, paper, plastic) | `st_srp_pierce_glass` | Glass | Скло |
| `metal_car` (0.08: car bodies, gas tanks) | `st_srp_pierce_car` | Car | Автомобіль |
| `wood_thin` (0.10: thin wood, hard glass, rubber) | `st_srp_pierce_plywood` | Plywood | Фанера |
| `metall_thin` (0.12: thin metal, slate) | `st_srp_pierce_tinplate` | Tinplate | Бляха |
| `brick` (0.20: brick, thick metal, trees) | `st_srp_pierce_brick` | Brick, steel | Цегла, сталь |
| `concrete` (0.23) | `st_srp_pierce_concrete` | Concrete | Бетон |
| `stone` (0.7) | `st_srp_pierce_stone` | Stone | Камінь |

The row's label `st_srp_inv_material_pierce`: "Pierces" / "Пробиває" (retail's "Material penetration"
with `Concrete · 52%` beside it does not fit the card's line). The value `st_srp_pierce_value`:
`%1$s · %2$s` (the material, `st_srp_unit_percent`). The material words are the damage calculator's
(PR #1334). Ground, gravel, asphalt, tanks (`armor` 2 to 20) stop every bullet.

## The game's rule (0.26g exe, static reading)

- P = the weapon's `parameters/bullet_pierce` x the round's `data/k_arp` (`survarium::bullet::bullet`
  0x32BA60: bullet +74h = ammo data +24h x weapon +520h); its damage +70h = bullet_damage x k_damage
  (0x2E1CF0). PROVEN.
- Each wall: `check_collision` 0x32D4E0 puts the triangle's material in bullet +4Ch and tries the
  pierce first (`try_pierce` 0x32D960), the ricochet (`try_reflect` 0x32DE40) only when it fails.
- `try_pierce`: A = the material's `physic/armor` (material +4Ch, `game_material::load_from_config`
  0x323A10). t = clamp((P - A) / A, 0, 1), 1 when A = 0; k = 1 - (1 - t)^2; with exe patch 175 (client_patch.md
  3.96) k = 1 - q^3 (2 - q), q = A / P (1 - q^2 until 2026-12-02), 1 when A = 0. k <= 0 (P <= A) stops the
  bullet; else its damage, P and speed are multiplied by k, its direction turned by a random angle up
  to the round's `pierce_dispersion_angle` x the material's `k_pierce_dispersion`. No thickness, no
  angle of incidence. PROVEN.
- With exe patch 317 (client_patch.md 3.137) a weapon's bullets weigh A as A / (1 + w), w its cooked
  `parameters/srp_wall_pierce` (the wall penetration rolls 2112-2114, weapon-rolls.md); the card
  takes the item's w, its config's and its rolls' (since 2026-12-11); patch 342 adds the round's r.
- After a wall the bullet's damage and P are also re-derived from its new speed
  (`update_bullet_position` 0x32EE90, found for the calculator): the damage left can be below k x D.
  The card's percent is k, the try_pierce factor, not that figure.

## How it reaches the card

- **One rule, in the lobby (since 2026-12-11).** `PierceLine.of(weapon, round, roll)` in the lobby
  movie computes the row for a weapon and a round with the rule above, in single precision as the
  game: P = single(bullet_pierce x k_arp); each tier's armour weighed single(A / factor), factor =
  (1 + w) + r, w the weapon's cooked share (its config's `parameters/srp_wall_pierce` plus `roll`,
  the sum of its modifications' line 192: the wall penetration rolls 2112-2114), r the round's
  `data/srp_wall_pierce`; the hardest tier with A' = 0 or P > A', and round(100 k). Nothing else
  computes it: the content build no longer does (`pierce-line-1.json`, its line 174 on every round
  and build-content's `pierce_check` are gone).
- **Its inputs** are two tables the lobby is built with (`flash/lobby_menu/movie.json`, `derived`),
  made by `srp-lobby-tables` (`survarium::v026g::damage::lobby_pierce`) of the final game files at
  every build of the movie (`release/build-content`, `tools/test-patch`), so a retune of a gun, a
  round or a material, or a new one, reaches the card with no list to keep:
  - `WallTiers`: rank (0 glass .. 6 stone), text key and armour of each tier. The tier list
    (material and text) is `WALL_TIERS` there; the armour is the material's `physic/armor` in
    `game_materials/game.materials`, and the build stops when a material is gone or the tiers'
    armour is not 0 and rising.
  - `BulletPierce`: for every item of the dictionary whose config has `parameters/bullet_pierce`
    (`weapon`) or `data/k_arp` (`round`), that number and its wall share (`srp_wall_pierce`, 0
    without the key).
- **Which roll:** the weapon's own modifications, as the card's other rolls: `item.modifiers`
  without Alt, `UpgradeWindow.withFitted` held Alt. A shop item has none, so it reads as the config.
  Held Alt the row is the kit's round's (`MatchEffects.roundOf`, alt-weapon-stats.md) with the
  weapon's roll.
- Checked once (2026-12-11) against the content build's line 174 on the players' files (the stock
  db and patches up to 92): all 173 weapon-round pairs of the dictionary gave the same tier and
  percent with no roll.
- The lobby movie: `WeaponDetails` reads the weapon's rounds once (`ItemFactory.getList`, the
  dictionary's pairs; each round's descriptor lines 21, 22, 163, 165 and its Pierces for this
  weapon with its roll, `PierceLine.of`); `roundStats` says what each of the four stats is for a round
  (damage and armour piercing the weapon's card number x the round's, whole). Bullet speed and
  Pierces are its detail rows, after Minimum damage: the best round's, compared by value
  (`PierceLine.score` = rank x 1000 + percent). A shotgun of both kinds (`kindsOf`), alone or
  beside another (`split` in `rows`), has the four as a value-less row over a Buckshot and a Slug
  `child` row each, which `ItemDetailsView` steps in by `SUBROW_INDENT` 16 after the row's first
  layout (configUI puts the label at the native column) and gives `SUBROW_STRIDE` 0.8 of a row;
  beside another gun its slugs are its rounds. Each row names the score it compares with
  (`comparison.against`, `roundStat`): the other card's best (a shotgun's best slug), or between
  two shotguns the same kind. `ItemCompare`
  gives the native Damage and Armor penetration bars the weapon's best round
  (`WeaponDetails.bestRoundFactor`; such a shotgun's best slug), whole numbers as the card shows
  them (`Util.getNumberString` cuts a fraction's float tail: 34 x 1.2 read 40.79), compared as any
  bar.
- Pellets come from the round's card line 165, which ammo-cards-1.json gives the three smallshot
  rounds (12mm buck, buck2, 23 mm) and ammo.tsv writes from `data/buck_shot`: a pellet round added
  later needs its line there, as that list says, or it counts as a slug.
- The bullet, `•`, is in every full Calibri of the lobby movie (as `·`, `–`, `…`; not `★`, `▸`).
- Kept out (the owner, after seeing a per-round listing in the game, "messy"): rows of each round;
  a 4-column table would not fit the card's line in any case.

## Rows that change with the round, unchanged (the owner's call)

A round also scales, by its own `data` keys (ammo_data::load 0x332440): the full-damage and
minimum-damage distances (`k_max_damage_distance`, `k_min_damage_distance`: Full damage up to,
Minimum damage from, the Distance bar), the minimum damage (`k_min_damage_amount`), stopping power
(`k_power`), stamina damage (`k_stamina_damage`), and the spread (`dispersion`; pellets'
`buck_dispersion`). Their rows still show the weapon's own value.

## Live data (patch 49, players' files)

Best round per weapon (a shotgun of both kinds shows it by kind): 82 Concrete, 11 Plywood (the
shotguns' slugs), 7 Brick, 2 Stone (the VSSK and
its camo copy, 12.7x54 VPS: Stone · 31%, 36% before exe patch 175), 1 Tinplate. The 12.7x54 PT on the VSSK (P 0.7 = stone's
0.7) stopped at stone: Concrete · 89% (100%); with its own wall penetration 0.4 (exe patch 342,
`round-bonuses.md`) stone weighs 0.7 / 1.4 and it gets through. By kind, from the data: 16 shotguns (Benelli M4, IZh-27 and
its two premium copies, Jackhammer, MP-153, the two Neosteads, Remington 870, Saiga-12 and its
premium, SPAS-12, TOZ-34, TOZ-66, Vepr-12 and its premium); the KS-23M fires buckshot only.

## Checked

- `scripts/weapon-details/WeaponDetailsHarness.as` (Ruffle, `DETAILS RESULT pass`), in every
  language: any weapon but a shotgun of both kinds, normal and held Shift, each stat its best
  round's from different rounds (speed 7N10, material 7N22) and no round's own row; a shotgun of
  buckshot and slugs, each stat a value-less row over its best `• Buckshot` and `• Slug`, stepped in
  (its label column checked at +16, its spacing at 0.8 of a row), fitting their line; in English
  the bars with the best round (armour piercing 35 x 1.2 = 42, damage 34 x 1.2 = 41) and a
  shotgun's slug's; kind against kind between two shotguns (more damage of buck2, more of the slug's
  damage kept); a shotgun alone shows its kinds; beside another gun no kinds, its best slug's rows
  (450 m/s green, Plywood · 19% red against the gun's best), the bars with the slug's numbers
  compared, nothing padded; a shotgun of one kind its best; a harder material over more damage
  kept (VPS Stone · 36%
  over PT Concrete · 92%), the same material by percent, a wall penetration roll (+10 %: 7N22
  Concrete · 85% over 81%; added 2026-12-11 with the fixture given as BulletPierce and WallTiers
  rows, not run yet),
  equal and Ctrl neutral, a missing side a
  dash, no row without the data, no row on the ammo card, no bar.
- Not seen in the game.
