# Set bonus: skill points

Status (2026-12-19): built on `feat/set-skill-points`: the table's nine rows (chosen by the rule
below) and reader, the set ranks (state, database, `48 00`, settle at load), the kits' blocks, the
presets list's rows, the skills window, the set card's line, the wiki's and the site's line with
an icon a tree (modifiers cells 46-48), the texts; set points buy any skill of the tree and are the
equipment's (a tree's points while any kit of the loadout wears its set, in every kit, a tree once);
since the owner's test of 2026-12-19 they are points as the own are, one build of the tree with
them, and spent last. Compiled (`cargo check` of `survarium`, `session`, `lobby-server`,
`web-server` with their tests; the lobby movie); the unit case, the session tests about skills
and the window's Ruffle harness (`scripts/set-skill-points/`) run and pass. The owner tested the builds before it in the game; not this one.

The owner, 2026-12-19: "we need some armor set give new interesting bonus +5 skill points in a
give[n] skill tree", then "techincal, survival, anomalies", then "lower level sets can give it
too", and why it is not too strong: "It is not too strong, since all it does is equalize lower lvl
players w/higher lvl ones". Points are the account's level, so 5 more points in one tree matter
most to an account with few points and little to one that already has the rows it wants there: a
catch-up, as set bonuses are meant to be ([set-bonuses.md](set-bonuses.md)). "Mine" marks a pick
the owner's words leave open.

## What a player gets

- **The equipment's points** (the owner, 2026-12-19, on the first build's points of a kit: "maybe we
  can even make it give the points for the whole equipment, I kinda like that", then "though the
  same bonus shouldn't stack, so you have to have 3 different types of equipment"). An equipment, a
  loadout (its three kits and its skill build), has a tree's 5 set points while at least one of its
  kits wears a whole set of that tree. The ranks bought with them count in all its kits, as the
  build's own ranks do. A tree's points do not stack: two kits in sets of one tree give them once;
  three kits in sets of the three trees give the three pools, 15 points, 5 a tree.
- The three trees: technical (the fourth tab, 401..445), survival (the third, "Survival and first
  aid", the medical tree 301..342: the owner confirmed it, 2026-12-19) and anomalies (the fifth,
  "Knowledge of the Forest", the artefact tree 501..543).
- They are points as the own are (the owner, 2026-12-19, after his test: "should act just like
  normal points"), only in their tree, spent after the own ("those green points should be spent last
  always") and shown apart (green, their own pool): the ranks bought with them hang on the set.
- Any kit gives them, a kit that can not play too (an empty kit wearing the set; no "loaded" rule:
  the owner's "you have to have 3 different types of equipment").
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
- Valid by these rules (`survarium::v026g::set_skill_points::validate`), checked where they are
  made (the request) and settled where what they hang on changes (below, "Rules"):
  - the own ranks and the set ranks in effect are one build of the tree, by its ordinary rules: rows
    open by the tree's points, whoever paid; a skill's ranks, own and set, at most its levels;
    exclusive pairs. Nothing is locked because of who paid;
  - the own ranks cost at most the level; a tree's set ranks at most its points;
  - set ranks of a tree no kit of the loadout has a set of now are out of effect, held to their
    points only.
- Why (the owner's test, 2026-12-19: "I cannot spend 8 points", "I spent green ones on lvl1 (5)"):
  the first build held the own ranks valid alone, so a row opened for own points by own points
  above it only, and the window spent set points first. He took 8 own points back in the anomalies
  tree and confirmed (22 own ranks of 32 saved, 10 free); in the technical tree his first clicks in
  row I took its 5 set points; row II asks 4 own points above it under that rule, so his own points
  had no row open there past row I (the 8 he named: the 10 less two in row I, it seems; the window's
  pending clicks are not logged). Under one build those 5 open row II (4 asked) for any
  point, and the clicks take the own points first.
- They buy any skill of the set's tree (the owner, 2026-12-19, asked why six skills that change a
  kit's layout were left out: "considering those are just normal points"; first built without
  Tank Pocket, Tank Depth, Toxic Smoke, Bear Trap, Additional Medicine and Artifact Container). A
  pocket, a depth, a trap's or grenade's pocket units or a perk they give is every kit's while the
  equipment has the tree's points, and goes as any gear's does when it stops (below, "Order of
  events").
- **The ranks in effect of an equipment**: `Account::loadout_ranks` (`set_trees`, `ranks_in_effect`):
  the build's own ranks, and its set ranks of each tree a set one of its kits wears whole gives
  points in (`ArmourSets::whole`, a tree once), merged rank by rank; one value for all its kits.
  Every reader of a kit's skills reads it: the kit's block (`kit_modifiers`: the lobby, the match's
  static info, a late join and a resync read the block), its layout (`kit_layout`, `change_item`,
  `sync_kits`, `keep_to_layout_after` with the equipment's ranks of the request's kit's gear
  before and after, `loadout_ranks_with`), its pockets' roles and perks (`kit_pockets`, `has_perk`,
  `set_perk_slot`, `forget_perk_slots`, the presets list's `K;` row). A saved loadout's the same of
  its build and its three saved kits' gear (`loadout_ranks_of`: `follow_skills`,
  `forget_perk_slots`). `KitLayout::of_block` is main's: the layout reads the block it is given.
- Packed ranks (modifiers 40, 43, 45, 47) are sums of levels: merged ranks within each skill's
  levels make the same digits a build of those ranks makes.

## Rules (2, 3, 8)

- Whole set only. The last piece off of the equipment's last set of a tree: the tree's set ranks
  are out of effect in every kit at once (the blocks are made again with the account); they stay in
  the build. The own ranks are then settled as any build that no longer fits
  (`SkillsTree::settle`, on the own and the set ranks still in effect): an own rank in a row the
  smaller sum no longer reaches is taken back, a free point again. What the player sees: the
  technical set's 5 green ranks in row I, his own in rows II and III; he takes the gloves off: the 5
  green ranks go from the window, and his own ranks of rows II and III, which those 5 had opened,
  come back as free points; row I's own ranks stay.
- The set whole again in any kit: its set ranks are back as spent where they still fit the tree as
  it stands; a skill the own points have filled to its levels meanwhile keeps its own ranks and the
  green over them is dropped, free in the pool; of an exclusive pair the higher id stays, whoever
  paid (the tree's rule). The refunded own points stay free.
- One path for it: `Account::settle_build` (`set_skill_points::settle`), for every build at the
  load (`settle_skills`; another loadout's build as if its sets were worn), and for the build in
  effect, when it has set ranks, at the end of every change of the kits (`sync_kits`: a request's
  moves, a purchase, a sale, another loadout put on) and of the build chosen (`choose_build`);
  then the trim, as for any change of the build (`change_build` → `follow_skills`). Never in the
  middle of a change: a loadout put on fills its kits one by one, and a kit emptied on the way would
  refund ranks the loadout has.
- `48 00` carries the whole: the own ranks, and the set ranks as ids `1000 + skill` (the exe copies
  the movie's `{id, value}` pairs as they are, `apply_skills` 0x2A5580). One request, one check.
- A reset of a tree (`48 01`) takes back its own and set ranks.
- A set row changed or gone: its tree's set ranks are settled to the new points (deepest row
  first), or all go, at the load (the same `settle`).
- A loadout with no kit in such a set shows no set points; its build keeps its set ranks.

### Order of events: one trim

What a kit holds follows its layout as for any gear that gives slots (a backpack's pockets, the
Heavy armour set's depth; `one-pocket-a-type.md`): the layout is computed from the kit's block
(`KitLayout::of_block`), `KitLayout::followed` brings what the kit holds to the room left, the
units stay owned in the stash. A change of one kit's gear that gives or ends a tree's points
changes every kit's ranks, so all three kits follow, through the path a change of the build takes
(`follow_skills`); another change of gear stays the kit's own. No second mechanism:
- **A piece taken off** (or swapped, or its slot covered): `rules::relocate` holds the kit to its
  layout with the equipment's ranks of its gear before and after (`keep_to_layout_after`), then
  `Account::follow_gear`: when the equipment's ranks changed, `follow_skills` holds all three kits
  from the ranks before to after. The player takes the gloves off kit 2, the last set of the tree in
  the equipment: a pocket the set's ranks opened disappears in kit 1 and kit 3 as in kit 2, its
  items back in the stash; a deeper pocket comes down to the units the smaller one holds; every
  kit's totals lose the ranks; the window's set points go. Then `sync_kits` settles the build (above,
  "Rules"): the own ranks only the set's reached are refunded, and `follow_skills` trims for those.
  With another kit still in a set of the tree, nothing changes but kit 2's own gear.
- **The piece put back**: every kit has the ranks again; a pocket they open is back, empty; a deeper
  pocket fills as far as the units owned go (`followed`'s rule for a pocket made larger).
- **A worn piece sold** (or gone otherwise): `sync_kits` holds every kit to its layout with the
  equipment's ranks without it (the same trim in all three), and gives every kit a new revision
  (each one's block may have changed).
- **Loadouts swapped** (`presets::choose`): each new kit is filled through `fill_kit` and
  `relocate` (the same follow as a piece put on), then `sync_kits`: a saved pocket a set's rank
  opens is filled when one of the loadout's kits wears the set whole.
- **The build's set ranks changed** (`48 00`, a reset `48 01`): `change_build` → `follow_skills`:
  every kit of the loadouts that carry the build, the active kits and the saved ones, goes from its
  equipment's ranks before to after: a pocket gone is emptied, one added comes empty.
- **A set's row changed between releases** (points, tree, pieces): at load `settle_skills` refunds
  the set ranks no longer valid (`change_build`, the same follow), then `sync_kits` holds every kit
  to its layout (a set no longer whole: its tree's pockets go).
- **Artifact Container bought with set points**: a kit holds nothing in a container outside a match,
  so the container leaves nothing to trim; the pocket it takes the place of is trimmed when the
  equipment gets the tree's points (as when the skill is learned) and comes back empty when it loses
  them. A kit's choice of its slot (container or pocket) is taken again as for a skill unlearned.

## The window

- In a tree with set points in effect (a kit of the active loadout wears such a set whole), the
  points band shows the set's points at its right end, clear of the own points, in two short lines
  after the tree's icon (below): "Set points: 3 / 5" and "from Profile 2", naming the kits that give them (`P;`'s `kits`, as the kit tabs are
  titled; "from all profiles" when all three do: `st_srp_set_points_kits`,
  `st_srp_set_points_all_kits`). A skill's tip says, under its ranks bought with them, that they hold
  in every profile of the loadout while the set is worn, and where (`st_srp_set_points_tip`).
- A click spends an own point while one is free, and a set point of the tree only when the own
  points are all spent (the owner, 2026-12-19: "those green points should be spent last always").
  Rows open by the tree's points, whoever paid. A right click takes back the skill's set rank first,
  else an own one; a take-back that strands a rank is refused as for any build (`strandedSkills`).
- So in a tree with points of both, the clicks take the own points first: a player who wants his
  own points in another tree spends them there first, or takes them back here. A saved build with
  set ranks low and own ranks high (the first build spent the set's first) is as valid: one build of
  the tree.
- A set rank is drawn as a green pip of the skill's ranks. The green is the lobby's own `green` text
  style (#5c7d47, the skills' values in their tips; `SkillBuilds.SET_GREEN`), for the pips (their
  light in it, lifted a third), the label and the tips (the owner, 2026-12-19, on the first green:
  "a bit too едкий", acid).
- srp's presets list carries the set ranks (`T;<build>;<skill>.<points>,...`) and the active
  loadout's pools, a row each (`P;<tree>:<points>:<kits>:<set's name key>:<icon>`: three in one row passed the 63 bytes a name holds, and the third was cut off); the movie asks for the list after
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
  line "Technical skill points  +5", as "Pocket capacity  +1" reads above it: one short text a tree
  (`st_srp_skill_points_survival`, `_technical`, `_anomalies`: "Survival skill points", "Technical
  skill points", "Forest knowledge points"; `SkillPoints::text`, the movie's `ArmourSet.POINTS_TEXTS`).
  The owner, 2026-12-19, on the first one ("Skill points, whole loadout: <tree>"): "it should have
  short text "whole loadout" is useless". srp's own texts, not the skills tabs' names: the exe hands
  those to the tabs alone (`fill_skills_progress` 0x224828), the lobby movie is not given them, and
  his test card read `#st_engineering_skills_label`.
- The wiki's Sets table and the site's set card name the points beside the lines, with the icon, in
  the same words.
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
- A build two loadouts carry (`skill-loadouts.md`) settles to the loadout in effect: put on the one
  without the set, the own ranks only the set reached are refunded for both.

