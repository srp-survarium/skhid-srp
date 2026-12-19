# Set bonus: skill points

Status (2026-12-19): built on `feat/set-skill-points`: the table's rows and reader, the set ranks
(state, database, `48 00`, settle at load), the kits' blocks, the presets list's rows, the skills
window, the set card's line, the wiki's and the site's line, the texts. Compiled (`cargo check` of
`survarium`, `session`, `lobby-server`, `web-server` with their tests; the lobby movie); one unit
case written, not run. Nothing played, no check run.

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

- `<set>/skill_points/tree` (the tree's branch: 3, 4 or 5, a skill id's hundreds) and
  `<set>/skill_points/points` (5), both or neither. Beside a set's modification lines or instead
  of them (the owner, 2026-12-19: "lower level sets can give it too": nearly all lower sets have
  lines already).
- The reader refuses, naming the row: points outside 1..=5 (`SetsTable::parse`), two sets of one
  tree with different points (`ArmourSets::resolve`: one pool a tree, mine), a tree the skills tree
  has no skill of (`ArmourSets::check_trees`, run with it by `tables::check` and `shared`).
- Provisional rows, mine (one set a tree in each equipment band, so a player of any level can build
  around a tree; the owner moves them): anomalies OZK-UV (3), Explorer (8), Keeper (14); survival
  Survivor (3), Scout (8), Leshy (12); technical Saboteur (5), Shturm (9), Mercenary (band 11-15).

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
  - a set rank never changes a kit's layout (pockets, their depth, ammo bags, weapon slots, the
    extra medicine, a trap's or grenade's pocket units): checked per skill by the layout's own
    reading of a block (`set_skill_points::buyable`, `loadouts::same_layout`, the one reader
    `KitLayout::of_block` uses), so Tank Pocket, Tank Depth, Toxic Smoke, Bear Trap, Additional
    Medicine and Artifact Container are not bought with set points. Mine, for
    set-bonuses.md's reason (a kit that takes a piece off would drop what they hold) and so that
    a kit's layout stays its build's alone. Tank Container (an artefact container) may be: a kit
    holds nothing in one outside a match.
- **The ranks in effect of a kit**: `Account::kit_ranks(kit)`: the build's own ranks, and its set
  ranks of the tree of the set the kit wears whole (`ArmourSets::whole`), merged rank by rank. Its
  readers: the kit's block (`kit_modifiers`: the lobby, the match's static info, a late join and a
  resync read the block) and the kit's layout (`kit_layout`, `keep_to_layout`, `change_item`), both
  through `kit_skills` (the perks' and Tank Container's filter). What a build's change holds a
  saved preset's kits to (`follow_skills`, `pockets_of`, the perks' slots, `has_perk`) reads the
  own ranks: the same layout by the rule above.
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

## The window

- In a tree with set points in effect (a kit of the active loadout wears such a set whole), the
  points band shows the set's points beside the own ones: "Set: 3 / 5" in green, its tip naming the
  set and that its ranks count only in a kit that wears it whole.
- A click in that tree spends a set point while the set has points left there, then own points
  (set points can go nowhere else: mine). A row opens for a set point by own and set points above
  it, for an own point by own points above it. A right click takes back the skill's set rank
  first. A take-back that strands a rank is refused as today.
- A set rank is drawn as a green pip of the skill's ranks.
- srp's presets list carries the set ranks (`T;<build>;<skill>.<points>,...`) and the active
  loadout's pools (`P;<tree>:<points>:<kits>:<set's name key>:<skill> <skill>...`: the skills the
  points do not buy, so the window spends an own point there); the movie asks for the list after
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
  line "+5 skill points: <tree>" (`st_srp_set_skill_points`).
- The wiki's Sets table and the site's set card name the points beside the lines.
- Texts in every `client-patches/localization/*.tsv`.

## Release

- Database: a new table `g26_set_skills` (account, build, skill, points), a schema step; nothing
  changes for existing rows.
- Content: `sets.tsv` (rows), the lobby movie, the localization. No exe change.
- No `simulation_changes.tsv` row: a match reads the kits' blocks of its static info, which a
  replay holds (set-bonuses.md, "Replays").

## Accepted limits

- Between Confirm and the next presets list the window may draw the set ranks as they were (a
  list asked before the request answers first); the list after the account push draws them right.
- A dealt kit (Roulette, Pistols, Arms Race, Faction Wars) keeps the ranks the lobby kit's set paid
  for: the match has the block only, not which ranks are the set's.
- Two sets of one tree in two kits of a loadout share the tree's one spending.
