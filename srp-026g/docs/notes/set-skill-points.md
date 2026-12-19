# Set bonus: skill points

Status (2026-12-19): built on `feat/set-skill-points`: the table's nine rows (chosen by the rule
below) and reader, the set ranks (state, database, `48 00`, settle at load), the kits' blocks, the
presets list's rows, the skills window, the set card's line, the wiki's and the site's line with
an icon a tree (modifiers cells 46-48), the texts; set points buy any skill of the tree, and every
reader of a kit's skills (its block, layout, pockets, perks) reads its ranks in effect. Compiled (`cargo check` of `survarium`, `session`,
`lobby-server`, `web-server` with their tests; the lobby movie, 15 atlas cells); one unit case
written, not run. Nothing played, no check run.

The owner, 2026-12-19: "we need some armor set give new interesting bonus +5 skill points in a
give[n] skill tree", then "techincal, survival, anomalies", then "lower level sets can give it
too", and why it is not too strong: "It is not too strong, since all it does is equalize lower lvl
players w/higher lvl ones". Points are the account's level, so 5 more points in one tree matter
most to an account with few points and little to one that already has the rows it wants there: a
catch-up, as set bonuses are meant to be ([set-bonuses.md](set-bonuses.md)). "Mine" marks a pick
the owner's words leave open.

## What a player gets

- A kit that wears a whole set whose row in `sets.tsv` names a tree has 5 more skill points, to
  spend in that tree only. The three trees: technical (the fourth tab, 401..445), survival (the
  third, "Survival and first aid", the medical tree 301..342: the owner confirmed it, 2026-12-19) and
  anomalies (the fifth, "Knowledge of the Forest", the artefact tree 501..543).
- They are spent in the skills window as the account's own points are, shown apart from them: the
  ranks bought with them hang on the set. In a kit without the whole set they are not there.
- Bots, new accounts and accounts without such a set are untouched.

## The table (rule 1)

- `<set>/skill_points/tree` (the tree's branch: 3, 4 or 5, a skill id's hundreds),
  `<set>/skill_points/points` (5) and `<set>/skill_points/icon` (the tree's cell, below), all or
  none. Beside a set's modification lines or instead of them (the owner, 2026-12-19: "lower level
  sets can give it too": nearly all lower sets have lines already).
- The reader refuses, naming the row: points outside 1..=5 (`SetsTable::parse`), two sets of one
  tree with different points (`ArmourSets::resolve`: one pool a tree, mine), a tree the skills tree
  has no skill of (`ArmourSets::check_trees`, run by `tables::check`), a row without its icon, sets of
  one tree with two icons or two trees with one (`resolve`).
- Which sets: the owner, 2026-12-19, "idk, you choose balance wise"; his standing words on sets, that
  they "should slightly improve whole equipment bonuses", "not make them stronger than mixing sets,
  more like bring everything to an equal level". So the points go to sets that are behind, never to
  the strong ones, and never where they come nearly free. The rule, mine, in order:
  1. Commitment: the set dresses at least 4 slots (at grades 7-15 at least 5): a two-piece set would
     hand 5 points to any mixed kit with that jacket and trousers.
  2. Fit: anomalies to the isolation suits (they pay armour for isolation, and the anomaly tree is
     what a player in an anomaly uses); survival to light kits that live by medicine; technical to
     trap, explosive and soldier kits.
  3. Of those, in a grade band, the weakest kit: the lowest total armour of the whole set at its
     grade, ties by the weaker bonus; at 11-15 a set with no bonus today.
  4. One set a tree in each band (1-6, 7-10, 11-15), no set two trees.
- The numbers (revision 109's server game data, built 2026-12-19: each piece's config by its
  `items_dict` entry, `content_edit.py --dump-stats armor`): armour is the sum of the pieces'
  physical armour off the back and forearms (`armor.tsv`'s `armor`), isolation the sum of their
  anomalous armour (`ano`), weight in kg, pockets and depth what the pieces' built-in bonuses add.
  ★ marks the nine sets that give points; a dash, no bonus today.

  | Band | Set | Grade | Pieces | Armour | Isolation | kg | Pockets / depth | Bonus today | Points |
  |---|---|---:|---:|---:|---:|---:|---|---|---|
  | 1-6 | Animal skin | 1 | 3 | 1.20 | 0.45 | 5.0 | 1 / 0 | +1 artefact container | 3 pieces |
  | 1-6 | Biker | 1 | 4 | 1.68 | 0.15 | 5.0 | 0 / 0 | slowing -10 % | |
  | 1-6 | Private | 1 | 3 | 1.34 | 0.10 | 5.7 | 1 / 0 | stamina lost on hit -15 % | 3 pieces |
  | 1-6 | Quilted | 1 | 5 | 1.63 | 0.35 | 7.7 | 1 / 1 | steps 10 % quieter | ★ survival |
  | 1-6 | Bandit | 3 | 2 | 0.95 | 0.10 | 7.1 | 1 / 1 | crouch speed +8 % | 2 pieces |
  | 1-6 | Chemical protection | 3 | 5 | 1.87 | 2.30 | 11.0 | 1 / 1 | blast -10 % | |
  | 1-6 | Hunter jacket | 3 | 2 | 0.85 | 0.40 | 6.5 | 0 / 0 | artefact search -15 % | 2 pieces |
  | 1-6 | OZK-UV | 3 | 4 | 1.76 | 1.60 | 9.1 | 1 / 1 | +1 artefact container | ★ anomalies |
  | 1-6 | Survivor | 3 | 2 | 0.91 | 0.20 | 6.0 | 1 / 0 | recovery 0.5 s sooner | 2 pieces |
  | 1-6 | Thug | 3 | 2 | 0.99 | 0.10 | 7.9 | 0 / 0 | crate refill -15 % | 2 pieces |
  | 1-6 | Light armored vest | 4 | 3 | 1.52 | 0.35 | 10.0 | 1 / 0 | slowing -10 % | 3 pieces |
  | 1-6 | Marodeur | 4 | 4 | 1.80 | 1.20 | 12.6 | 1 / 0 | +1 depth | |
  | 1-6 | Novice | 4 | 6 | 2.12 | 1.18 | 16.1 | 2 / 2 | stamina lost on hit -15 % | |
  | 1-6 | Corsair | 5 | 2 | 1.18 | 0.15 | 11.1 | 1 / 0 | +1 kg carry | 2 pieces |
  | 1-6 | Reinforced | 5 | 4 | 2.17 | 0.40 | 12.4 | 1 / 1 | stamina lost on hit -15 % | |
  | 1-6 | Saboteur | 5 | 4 | 2.01 | 0.80 | 8.3 | 1 / 1 | crouch speed +8 % | |
  | 1-6 | Army | 6 | 3 | 1.90 | 0.25 | 13.3 | 1 / 0 | +1 kg carry | 3 pieces |
  | 1-6 | Bomber | 6 | 3 | 1.59 | 0.25 | 9.6 | 1 / 0 | backward speed +8 % | 3 pieces |
  | 1-6 | Hunter | 6 | 6 | 2.15 | 1.30 | 16.4 | 1 / 0 | +1 depth | |
  | 1-6 | Loner | 6 | 4 | 2.22 | 0.50 | 12.8 | 1 / 1 | crate refill -15 % | |
  | 1-6 | Paratrooper | 6 | 4 | 1.40 | 0.20 | 12.6 | 2 / 0 | sprint cost -6 % | ★ technical |
  | 7-10 | Explorer | 8 | 7 | 3.17 | 3.50 | 15.3 | 1 / 0 | +1 depth | ★ anomalies |
  | 7-10 | Scout | 8 | 7 | 3.31 | 2.55 | 15.4 | 1 / 0 | stamina lost on hit -15 % | |
  | 7-10 | Viper | 8 | 4 | 2.36 | 0.40 | 12.9 | 1 / 0 | speed while aiming +4 % | 4 pieces |
  | 7-10 | Pathfinder | 9 | 6 | 2.93 | 0.95 | 17.6 | 1 / 1 | steps 10 % quieter | ★ survival |
  | 7-10 | Shturm | 9 | 5 | 3.05 | 0.47 | 18.3 | 1 / 0 | +1 depth | ★ technical |
  | 7-10 | Stalker | 9 | 7 | 3.31 | 1.15 | 17.6 | 1 / 0 | +1 depth | |
  | 7-10 | Warrior | 9 | 4 | 2.38 | 0.80 | 11.8 | 1 / 0 | slowing -10 % | 4 pieces |
  | 7-10 | Watchman | 9 | 6 | 2.92 | 1.55 | 16.7 | 2 / 2 | +1 kg carry | |
  | 11-15 | Sniper | 11 | 6 | 4.06 | 1.37 | 9.8 | 1 / 1 | - | |
  | 11-15 | Combat | 12 | 6 | 3.71 | 1.05 | 25.3 | 3 / 3 | - | |
  | 11-15 | Leshy | 12 | 5 | 3.54 | 1.25 | 10.5 | 1 / 0 | - | ★ survival |
  | 11-15 | Molot UM-2 | 12 | 5 | 3.77 | 1.00 | 25.4 | 0 / 0 | - | |
  | 11-15 | Omicron | 12 | 7 | 4.21 | 3.60 | 23.5 | 2 / 1 | - | |
  | 11-15 | Veles | 13 | 6 | 4.25 | 1.75 | 16.7 | 0 / 0 | - | |
  | 11-15 | Firefighter | 14 | 6 | 4.41 | 4.10 | 21.7 | 1 / 2 | - | ★ anomalies |
  | 11-15 | Keeper | 14 | 7 | 4.62 | 1.85 | 23.3 | 2 / 1 | - | |
  | 11-15 | Mercenary | 14 | 6 | 3.74 | 1.00 | 17.7 | 3 / 0 | - | ★ technical |
  | 11-15 | OZK-18KB | 14 | 7 | 4.50 | 4.25 | 27.5 | 2 / 1 | - | |
  | 11-15 | Duty | 15 | 4 (6 slots) | 3.41 | 2.80 | 30.6 | 2 / 2 | sway -10 %, aiming movement +4 % | |
  | 11-15 | Freedom | 15 | 4 (6 slots) | 3.28 | 3.20 | 22.8 | 2 / 2 | movement +2 %, hip dispersion -6 % | |
  | 11-15 | Heavy armour | 15 | 7 | 4.82 | 1.15 | 28.1 | 3 / 1 | +1 depth, blast -15 % | |
  | 11-15 | Nomad | 15 | 5 | 3.89 | 1.50 | 17.3 | 1 / 0 | steps 10 % quieter | |
  | 11-15 | Pilgrim | 15 | 6 | 4.10 | 4.50 | 32.3 | 2 / 3 | artefact power +15 % | |
  | 11-15 | Zubr UM-4 | 15 | 5 | 4.45 | 2.50 | 34.6 | 1 / 1 | +3 kg carry, slowing -10 % | |

- What the rule gave, band by band:
  - 1-6. Anomalies: the isolation suits of 4 slots or more are Chemical protection and OZK-UV, both
    grade 3; OZK-UV has the lower armour (1.76 to 1.87). Survival: of the light kits (Biker 5 kg,
    Quilted 7.7, Saboteur 8.3), Quilted has the lowest armour at grade 1 (1.63 to Biker's 1.68);
    Survivor, a two-piece set, fails the first step. Technical: Paratrooper (a soldier kit, 1.40 at
    grade 6, the band's weakest for its grade) over Saboteur (2.01 at grade 5).
  - 7-10. Anomalies: Explorer, the band's isolation suit with the lower armour (3.17 to Scout's
    3.31). Survival: Pathfinder (2.93 at grade 9); Scout has the band's highest armour for its grade
    (3.31 at 8, as much as the strongest grade 9 set). Technical: Shturm, the soldier kit. Watchman
    has 0.13 less armour, but its pieces give 2 pockets and 2 depth to Shturm's 1 and 0, and Shturm
    has the band's lowest isolation (0.47) and is its heaviest (18.3 kg): the weaker kit whole. Mine,
    against the rule's letter.
  - 11-15. Anomalies: Firefighter, the isolation suit with the lowest armour for its grade (4.41 at
    14 to OZK-18KB's 4.50; Omicron's 4.21 is the most of the grade 12 sets); Keeper, the strongest
    armour of the sets without a bonus, is no isolation suit. Survival: Leshy (3.54, the band's
    lowest armour, 10.5 kg). Technical: Mercenary (3.74 at grade 14, far under the grade's 4.41 to
    4.62).

## The state and its owner

- `SkillBuilds` keeps beside each build's ranks its **set ranks**: `(skill, points)` bought with
  sets' points, in set trees only, at most the tree's points each tree. Each build keeps its own
  (rule 4: a loadout's build and its set go together). One owner, as the builds.
- Valid by these rules (`survarium::v026g::set_skill_points`), checked where they are made (the
  request, the load):
  - the build's own ranks are valid alone, as today (`SkillsTree::validate` against the level):
    an own rank never hangs on set points;
  - own and set ranks together keep the tree's rules (rows open by the tree's points in effect,
    own plus the set's; a skill's ranks at most its levels; exclusive pairs);
- They buy any skill of the set's tree (the owner, 2026-12-19, asked why six skills that change a
  kit's layout were left out: "considering those are just normal points"; first built without
  Tank Pocket, Tank Depth, Toxic Smoke, Bear Trap, Additional Medicine and Artifact Container). A
  pocket, a depth, a trap's or grenade's pocket units or a perk they give is the kit's while it
  wears the set whole, and goes as any gear's does when it stops (below, "Order of events").
- **The ranks in effect of a kit**: `Account::kit_ranks(kit)` (`ranks_in_effect`): the build's own
  ranks, and its set ranks of the tree of the set the kit wears whole (`ArmourSets::whole`), merged
  rank by rank. Every reader of a kit's skills reads it: the kit's block (`kit_modifiers`: the
  lobby, the match's static info, a late join and a resync read the block), its layout
  (`kit_layout`, `keep_to_layout_after` with the ranks of the gear before and after a request,
  `change_item`, `sync_kits`), its pockets' roles and perks (`kit_pockets`, `kit_has_perk`,
  `set_perk_slot`, `forget_perk_slots`, the presets list's `K;` row), and a saved loadout's kits
  the same of their own saved gear and their loadout's build (`follow_skills`, `forget_perk_slots`).
  `KitLayout::of_block` is main's: the layout reads the block it is given.
- Packed ranks (modifiers 40, 43, 45, 47) are sums of levels: merged ranks within each skill's
  levels make the same digits a build of those ranks makes.

## Rules (2, 3, 8)

- Whole set only. A piece off: the set ranks are gone from that kit's block at once (the block is
  made again with the account); put back, they are back as spent. They stay in the build.
- `48 00` carries the whole: the own ranks, and the set ranks as ids `1000 + skill` (the exe copies
  the movie's `{id, value}` pairs as they are, `apply_skills` 0x2A5580). One request, one check.
- A reset of a tree (`48 01`) takes back its own and set ranks.
- Own ranks changed in any other way (the load's settle, a new account's grant): the set ranks are
  settled on them by refunding (`settle`: a set rank no longer valid goes, deepest row first, as
  `SkillsTree::settle`). A set row changed or gone: its tree's set ranks are settled to the new
  points, or all go.
- A loadout with no kit in such a set shows no set points; its build keeps its set ranks.

### Order of events: one trim

What a kit holds follows its layout as for any gear that gives slots (a backpack's pockets, the
Heavy armour set's depth; `one-pocket-a-type.md`): the layout is computed from the kit's block
(`KitLayout::of_block`), `KitLayout::followed` brings what the kit holds to the room left, the
units stay owned in the stash. No second mechanism:
- **A piece taken off** (or swapped for another item, or its slot covered): `rules::relocate` ends
  in `keep_to_layout_after` with the ranks in effect of the gear before and after. The player sees
  the pocket the set's ranks opened go, its items back in the stash, a deeper pocket come down to
  the units the smaller one holds, the kit's totals without the ranks, and the window's set points
  gone when no other kit of the loadout wears such a set.
- **The piece put back**: the pocket is back, empty; a deeper pocket fills as far as the units owned
  go (`followed`'s rule for gear that makes a pocket larger); the ranks are back as spent.
- **A worn piece sold**: `sync_kits` holds the kit to its layout without it: the same trim.
- **Loadouts swapped** (`presets::choose`): the new kits are filled through `fill_kit` and
  `relocate` by their own layout with their ranks in effect (the loadout's build, its set ranks,
  their gear): a saved pocket a set's rank opens is filled when its kit wears the set whole.
- **The build's set ranks changed** (`48 00`, a reset `48 01`): `change_build` → `follow_skills`:
  every kit of the loadouts that carry the build, the active kits and the saved ones, goes from its
  ranks in effect before to after: a pocket gone is emptied, one added comes empty.
- **A set's row changed between releases** (points, tree, pieces): at load `settle_skills` refunds
  the set ranks no longer valid (`change_build`, the same follow), then `sync_kits` holds every kit
  to its layout with its gear (a set no longer whole: its ranks' pockets go).
- **Artifact Container bought with set points**: a kit holds nothing in a container outside a match,
  so the container leaves nothing to trim; the pocket it takes the place of is trimmed when the set
  becomes whole (as when the skill is learned) and comes back empty when it breaks. The kit's choice
  of its slot (container or pocket) is kept and applies again with the set.

## The window

- In a tree with set points in effect (a kit of the active loadout wears such a set whole), the
  points band shows the set's points beside the own ones, after the icon below: "Set points: 3 / 5 ·
  Profile 1, 3" in green, naming the active loadout's kits that wear such a set (`P;`'s `kits`, as the
  kit tabs are titled; "All profiles" when all three do: `st_srp_set_points_kits`,
  `st_srp_set_points_all_kits`). A skill's tip says, under its ranks bought with them, the set and
  the kits they work in (`st_srp_set_points_tip`).
- A click in that tree spends a set point while the set has points left there, then own points
  (set points can go nowhere else: mine). A row opens for a set point by own and set points above
  it, for an own point by own points above it. A right click takes back the skill's set rank
  first. A take-back that strands a rank is refused as today.
- A set rank is drawn as a green pip of the skill's ranks.
- srp's presets list carries the set ranks (`T;<build>;<skill>.<points>,...`) and the active
  loadout's pools (`P;<tree>:<points>:<kits>:<set's name key>:<icon>`); the movie asks for the list after
  every account push, and draws the build shown again with it when nothing is pending.
- Confirm sends own and set ranks in one `apply_skills`; set ranks of a tree the loadout has no
  set of now go back as they were (the request is the build's whole).
- Without any points of their own in the tree, 5 set points reach: survival row II (3 in row I
  open row II, 2 left there), technical row II (4 open it, 1 left), anomalies row I only (row II
  needs all 5 above it).
- All five trees take about 162 points (31 + 31 + 39 + 31 + 30, one skill of each exclusive pair)
  against 105 at the highest level: no account fills every tree, so a set's points always buy
  something in a tree that is not full.

## Shown

- The kit panel's set badge counts a set with skill points as a set with a bonus; its card has the
  line "Skill points: <tree>  +5" (`st_srp_set_skill_points` and the tree's tab name).
- The wiki's Sets table and the site's set card name the points beside the lines, with the icon.
- **The icons**, one a tree (the owner, 2026-12-19: "also draw good icon", then on one icon for all
  "almost but it needs to be different for each skill tree?"): the tree's emblem of the skills
  window's tab (`lobby_menu.swf` sprite 2033, bitmaps) redrawn in the stock cells' look (the grey
  body with a light top edge, a facet in shade as the stock shield's, the soft shadow, the stock
  drawings' size) with a plus at the lower right (the badge place of the crate refill icon, cell
  30), by `scripts/set-skill-points/make_icon.py` into `flash/lobby_menu/cells/`:
  - survival, cell 46: the tab's syringe, plunger at the lower left, needle at the upper right;
    the tab's cross behind it left out (beside the badge it read as a second plus);
  - technical, cell 47: the tab's open bear trap seen from above, simplified to its jaws' ring
    with inward teeth, the hinges at both ends and the pressure plate (its springs left out); not
    the stock wrench and hammer (cell 20);
  - anomalies, cell 48: the tab's leaf, its stem at the lower left, its midrib a groove.
  The icon is the table's: each set's row names its tree's cell (`skill_points/icon`), and the reader
  holds the sets of a tree to one icon and two trees to two (`ArmourSets::resolve`); a row without
  its icon is refused, naming it (`SetsTable::parse`). So a tree that gets such a set without an icon
  of its own fails the table check. The lobby's `Sets` table (`icon`) and the presets list's `P;` row
  carry it to the set card and the skills window's set points, the wiki and the site read it (their
  `mods/<cell>` files come with the release's icon build, which cuts every drawn cell).
- Texts in every `client-patches/localization/*.tsv`.

## In a match: ordinary skill points

The owner, 2026-12-19, on a dealt kit (Roulette, Pistols, Arms Race, Faction Wars) keeping the
ranks the lobby kit's set paid for: "this is just normal skill points, no magical logic or other
code passes". A set's ranks are ordinary ranks in the kit's block: no mode, match or dealt kit
treats them otherwise, and nothing strips or derives them again.

## Release

- Database: a new table `g26_set_skills` (account, build, skill, points), a schema step; nothing
  changes for existing rows.
- Content: `sets.tsv` (rows), the lobby movie, the localization. No exe change.
- No `simulation_changes.tsv` row: a match reads the kits' blocks of its static info, which a
  replay holds (set-bonuses.md, "Replays").

## Accepted limits

- Between Confirm and the next presets list the window may draw the set ranks as they were (a
  list asked before the request answers first); the list after the account push draws them right.
- Two sets of one tree in two kits of a loadout share the tree's one spending.
- A skill whose effect outlasts the kit that caused it (Rearm, Bear Trap, Toxic Smoke, Dense Smoke,
  Scavenger, Return to Sender, Resonance, Cascade) is read from the player's current kit, so a
  set-bought rank of it stops counting after a respawn in a kit without the set; before this feature
  a loadout's kits always had the same skills, so the case could not arise. Read so from the client
  patches' reading of the current kit (`vostok::medical::kit_modifiers`), not verified in the exe for
  each skill.

## Per kit, not per loadout (open)

The owner, 2026-12-19: "the only worry is that it gives skill per kit, not per whole equipment, this
needs to be thought out" (equipment: a loadout, its three kits and one build). As built, the points
are a kit's: only a kit that wears the set whole has the ranks; the window shows a tree's points
when any kit of the active loadout does (`P;`'s `kits`, which the window does not show). The
build's own ranks are what the exe's skills window (`8C`), the site's Skills tab, the wiki's counts
and another player's information window read. In a match a kit's skills are its block, read from the
current kit at each spawn.
