# The skills table

`srp-026g/crates/skills-table/skills.tsv` is the one source of the skills whose ranks travel packed
in a kit modifier: how many ranks each has, where they sit in their modifier, and what each rank
gives. Everything that reads or writes those ranks takes them from it; no copy is kept.

| Reader | How | What it takes |
|---|---|---|
| exe patches and srp (Rust) | crate `skills-table`: `include_str!` and a `const` parser | `SKILLS`, `skill(id)`, `Rank<ID>` (a rank of skill `ID`: `parse` refuses past its ranks, `value`, `percent`) |
| the skills tree (`gameplay/skills/skills_tree.options`) | edit lists' `packed_skills` (`content_edit.py`) | each skill's `levels_amount` and its rank's step in its modifier, over the list's 0s |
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
- `packed`: the modifier (an index of the 68). 47, the technical tree's, is a mixed-radix number:
  a digit a skill in id order, of radix ranks + 1, the last (Bear Trap, one rank) negative
  ([technical-skills.md](technical-skills.md)).
- `values`: what the skill gives at rank 0, 1, ... (ranks + 1 numbers, as Rust reads the same text
  as an f32), or `-`. Integer arithmetic takes them in hundredths (`Rank::percent`).

## Changing a skill

To give a skill another rank count: its row's `ranks` and `values`, and in its edit list one more
(or fewer) level and description row. The packing follows: the steps, the exe's and srp's parse,
the lobby's. A change of ranks or values changes what a match computes: the PR adds the `next` row
of `simulation_changes.tsv`.

Hand-kept still: the description texts of each rank (`skill_descriptions`, the lobby's tooltip),
skill ids that name a skill in code (`loadouts.rs`, `PlayerInfo.as`, the site), and effects the
code computes linearly from the rank.
