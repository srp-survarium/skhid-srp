| the texts | `{skills_table/<skill>/<rank>}` in `client-patches/localization` (the localization list's numbers) | a value, written in at the content build |
# The skills table

`srp-026g/crates/skills-table/skills.tsv` is the one source of the skills whose ranks travel packed
in a kit modifier: how many ranks each has, where they sit in their modifier, and what each rank
gives. Everything that reads or writes those ranks takes them from it; no copy is kept.

| Reader | How | What it takes |
|---|---|---|
| exe patches and srp (Rust) | crate `skills-table`: `include_str!` and a `const` parser | `SKILLS`, `skill(id)`, `Rank<ID>` (a rank of skill `ID`: `parse` refuses past its ranks, `value`, `percent`) |
| the skills tree (`gameplay/skills/skills_tree.options`) | each tree's edit list's `packed_skills` (`content_edit.py`, its `branch`) | each skill's `levels_amount` and its rank's step in each modifier it travels in, over the list's 0s |
| the lobby | `movie.json` `data`: `survarium.data.SkillsTable` | `KitModifiers` parses the packed modifiers by it; `MatchEffects` shows its values |

A mismatch stops a build, never a match: the Rust parser panics at compile time (a cell it cannot
read, ids out of order, values not ranks + 1, a skill asked for that the table lacks, a flag skill
of more than one rank); `packed_skills` refuses a skill the tree lacks, a level count or a
description row count (ranks + 1; none for one rank) that is not the table's, a 0 the list did not
leave, and a skill of the tree that writes a packed modifier without a row. The content build's
cache of an edit list keys the table too.

## Columns

- `skill`: the tree's id, rows in id order.
- `ranks`: its `levels_amount`, 1 to 5.
- `packed`: where its ranks travel, the modifier (an index of the 68) and the field. `47`: a digit
  of the technical tree's 47, a mixed-radix number, a digit a skill in id order, of radix ranks +
  1, the last (Bear Trap, one rank) negative ([technical-skills.md](technical-skills.md)).
  `<modifier>:<first>..<last>` (or `:<bit>`): bits of a bit-field modifier, the medical tree's 43
  and 45 ([medical-skills.md](medical-skills.md)) and the artefact tree's 40
  ([artefact-skills.md](artefact-skills.md)); a field may be wider than its ranks need (the
  five-rank fields kept three bits). Two places, a space between: Cascade (542) also sets Medic,
  43 bit 20. The parser refuses bits that overlap or are too few for the ranks. Bits no row has
  are the code's: 45 bits 2..3 (Take Cover, out of the tree) and srp's 40 bits 9..11 and 13 (the
  Keeper draw, a late joiner's mark).
- `values`: what the skill gives at rank 0, 1, ... (ranks + 1 numbers, as Rust reads the same text
  as an f32), or `-`. Integer arithmetic takes them in hundredths (`Rank::percent`).

## Changing a skill

To give a skill another rank count: its row's `ranks` and `values`, and in its edit list one more
(or fewer) level and description row. The packing follows: the steps, the exe's and srp's parse,
the lobby's. A change of ranks or values changes what a match computes: the PR adds the `next` row
of `simulation_changes.tsv`.

Hand-kept still: numbers in texts that are not the table's values (Oxygen Rush's 20 s, Spring II's
5 %/15 %, 1.5 pocket slots), the description texts of each rank (`skill_descriptions`, the lobby's tooltip),
skill ids that name a skill in code (`loadouts.rs`, `PlayerInfo.as`, the site), and effects the
code computes linearly from the rank.
