# Skill loadouts

The owner, 2026-12-06: "implement loadouts for skill tree", "and allow each loadout choose its own
skill tree loadout". This note is the design; "my pick" marks a reading the words leave open (the
last section lists them for the owner).

## What a loadout is here

- The owner's "loadout" is a **kit preset** (`presets.md`; "equipment N" / "loadout N" in his
  words, the lobby's "Loadout 1..5" in the Character panel's title, the inventory's Roman badges
  I..V). A preset is three kits ("Profile 1/2/3"). So: **each of the five loadouts picks one skill
  build, and its three kits carry that build** (my pick, by the owner's vocabulary; the per-kit
  alternative is the first open question).
- A **skill build** ("skill loadout") is one whole set of skill ranks, spent from the account's
  level as the single set was: points = level, each build on its own (`SkillsTree::validate`).

## Account levels 101–105

The original XP table through level 100 is unchanged. Each additional
level costs three times the previous step. The lobby keeps the numbered
ring through level 99 and uses the [0.28 league emblems](lobby-source.md#league-emblems-for-levels-100105)
from 100 to 105. The planner reads cumulative XP from the server,
including XP already earned above the old cap.

| Level | XP for this level | Cumulative XP | Badge |
|---|---:|---:|---|
| 100 | 25,250 | 1,287,500 | Newcomers |
| 101 | 75,750 | 1,363,250 | Survivors |
| 102 | 227,250 | 1,590,500 | Researchers |
| 103 | 681,750 | 2,272,250 | Veterans |
| 104 | 2,045,250 | 4,317,500 | Masters |
| 105 | 6,135,750 | 10,453,250 | Legendary |

Each account level grants one skill point per build. The existing reward
rule gives 5,000 silver for reaching each of 101–104 and none at 105.
Raising the cap recalculates level from stored XP. Already accumulated
XP unlocks points immediately. It does not generate past reward events.

## The state

- An account has **five builds** (`SKILL_BUILDS`, as many as loadouts), numbered 1 to 5, and each
  loadout names one (`SkillBuilds`, `session::v026g::skill_builds`): one owner for all five picks,
  the active loadout's included (the active preset is the kits and has no snapshot to carry it).
- A build is a `BuildId` (1 to 5, `survarium::v026g::skills`): a pick names a build that exists by
  construction. An empty build is a build of 0 points, never "missing"; there is no fallback
  because there is nothing to fall back from. A row of the database naming another number is a bad
  row (the load refuses it, as every other bad row of `persist`).
- **The skills in effect are the active loadout's build** (`Account::skills`): the lobby's skills
  window, the kits' modifier blocks (`kit_modifiers`, the only source of skills in a match,
  `skills.rs`), the perks' slots, the pockets and the layouts all read it; nothing else keeps a
  copy.
- Existing accounts: their skills become build 1 and every loadout picks build 1 (`persist`'s
  step: a `build` column of `g26_skills`, 0 for every row there was, and `g26_preset_builds`, a row
  only for a pick other than build 1). Nothing changes for anyone until they choose. A new
  account's starting skills (`new_account.options`) go into build 1.
- Names: a build is named by the icon of a skill the player picks for it (kept with the build;
  none picked: its most-ranked skill's), with its number beside it. No text names: the lobby has no
  way to send a text but a kit's rename (`49 00`), whose exe callback takes the kit's place (0..2)
  and reads past its three kits for any other number (`profile_rename` 0x2A6060).

## Rules

- **Spending and taking back** are today's (`rules::set_skills`, `48 00`; `reset_skills`, `48 01`;
  free since 2026-11-08 and 2026-11-27): they change the active loadout's build. Every build is
  checked by the same `validate` against the level. Nothing costs, so a second build is no way
  around a cost.
- **Choosing a build for the active loadout** (the skills window's build tabs): one server action,
  `rules::choose_skill_build`. The kits then carry the new build: each held to its layout from the
  old build's to the new one's, as a change of skills does (`change_skills`: Deep Pockets' pocket,
  Additional Medicine's medicine, Terminator's second rifle, a perk's slot the new build lacks taken
  again). Refused while the player is in a match or on its way to one (the kits of a match are its
  static info), as a loadout's choice is. The kits get a new revision; the client is sent the
  account and the skills (`8C`), so the window draws the new build.
- **A build shared by several loadouts**: editing it changes it for all of them; each saved loadout
  that uses it is held to its layout with it, as every preset was when the account had one set.
- **Choosing a loadout** (`presets::choose`) makes its build the one in effect before its kits are
  put on, so they are filled by the new build's layout (`put_on`). The level a loadout shows
  (`presets::level`, the rooms' gear check) is that of its kits with its own build.
- **The tree changed** (`settle_skills` at load): every build is settled, each by refunding.
- The admin's level change (web) is refused under the most points any build spends.

## In a match

Nothing changes in what games compute. A match takes the three kits of the active loadout, each
kit's modifier block summed from the build in effect when the match starts (static info, the same
in every game, the late joiner's and the replay's included). A respawn into another kit of the
same loadout keeps the same build; a loadout can not be chosen during a match. So: no
`simulation_changes.tsv` row, no world or static-info format change, no `srp-validate` change, no
exe patch, bots unchanged (they have their own builds, `bot_skills.rs`). Keeper's gift (once a
player), cooldowns and artefact caps keep their rules: the build does not change under them.

## The lobby

- **The builds' row** (the owner, 2026-12-06: "there should be additional line" "with buttons in the
  same style"): five buttons of the branch tabs' own kind (`SkillBranchTabCh`: their art, states and
  selected look) on the same 112 px grid, in the branch tabs' place under the title, on the
  window's pane there. The branch tabs and their glow move under the points to spend, right above
  the tree they switch (the owner, 2026-12-07: "builds and skill tree line should be swapped"), on
  a pane of their own (the owner: "they have their own clear pane underneath with borders"; the
  window's `tab_panel.png`, placed under the tabs as the window's art places it under the row, 7 px
  left and 4 px above). The points to spend stay where the window draws their band, between the
  two rows: they are the build's, whatever branch is open. The tree and the column beside it (the
  reset button, the branch's progress and its track) move down to make room: the tree's row step is fitted so its fifth row stays above
  Confirm (129 instead of 135), the track as long as from there to where it ended. Nothing overlaps; the lobby scales the
  window whole (`LobbyMenu.onStageResize`), so the row is the same at every resolution.
- **A build is named by a skill's icon** (the owner: "maybe users can put smaller version of a skill
  icon", "that is what defines their build"): each button shows the tree's own icon of the skill
  the player picked for it, else of its most-ranked skill (of two alike the deeper row's, then the
  lower id); a build with no ranks shows its number. The number is in the button's corner; the
  points it spends are in its tip. A right click on a button, or a click on the selected one,
  opens the picker: every skill of the tree, a line a branch (a long branch wraps within the row),
  each branch as the tree reads (the owner: "lvl1 from left to right lvl2 .. etc"; by the skills'
  row, then column, as the tree places them),
  the picked one outlined; a click names the build by it, the same one again is none (back to the
  most-ranked skill's). A transient (`Transient`): a press outside or Esc closes it. The pick is
  kept with the build on the server (`g26_skill_build_icons`; on every PC, after a relog), sent
  with the `S;` rows; no exe change (a number, on the presets channel).
- A click on another build selects it and draws its ranks at once from the presets list
  (prediction, `lobby-prediction.md`), asks the server (`3B` at `SKILL_BUILD_BASE + build`), and the
  answer settles it; a refusal draws the build in effect again. Unconfirmed points of the build
  left are dropped (Cancel's work) before the switch. An icon pick is shown at once too.
- The Character panel's loadout list shows each loadout's build ("Lvl. 15 · Build 2") and, in a
  column of its own at the row's right end, the icon its build tab shows (`SkillBuilds.buildIcon`, the
  one drawing for both; 28 px in the 36 px row; none for a build with no ranks, whose tab shows its
  number, already in the text). The active loadout's row follows the skills window at once: a build
  tab clicked or an icon picked shows there before srp answers (`SkillBuilds.shown`, `icon`).
- Wire (`lobby.md` §2.16.4): each preset row gets a fourth field, its build; a row a build,
  `S;<build>;<icon>;<skill>.<points>,...` (`icon` 0: none picked; several rows for a long one, in
  order), after `Q;` and before `U;`; the header's `<done>` 7 build chosen, 8 refused, 9 icon kept,
  10 refused, `<preset>` the build asked. An icon: `3B` at `SKILL_ICON_BASE` (2 090 100 000) +
  build × 1000 + skill (0: none).
- Texts: `st_srp_skill_build` ("Build", the loadout list) and `st_srp_skill_build_tip` (the
  button's tip: number, points, the right click) in every language of
  `client-patches/localization/*.tsv`.
- The stats site's Skills tab and the wiki's usage counts read the build of the active loadout.

## Open questions for the owner (my defaults implemented)

1. **Per loadout or per kit?** Implemented: per loadout (preset); its three kits share the build.
   Per kit (each Profile 1/2/3 its own build, switching at a respawn) is possible on the same data
   (the kit's block is already computed per kit) but adds a picker per kit and in-match state
   questions (Keeper's gift, artefact caps at a switch).
2. **How many builds?** Implemented: five, as many as loadouts.
3. **Names?** Implemented: a build is named by a skill's icon the player picks (the owner's
   2026-12-06), its number beside it; no text names (the lobby has no text request without an exe
   patch).
4. **Where to pick?** Implemented: the skills window's build tabs (for the active loadout); the
   loadout list only shows each loadout's build (its number and its tab's icon).
