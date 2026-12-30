# HUD, the game modes: the screen's interface and parts

What the HUD movie shows for a game mode: the score bar and what hangs under
it, the round's black, the notices, the modes' marks on the maps and in the
Tab list, and the hidden interface of Blackout and Faction Wars. Everything
else of the HUD is the hud-core note's. Read 2026-12-29 from the ActionScript,
the converted panels, the 0.26g executable (addresses are its VAs, base
0x10000), the patches and the art of `flash_movies/hud.swf` in patch 116.
Nothing was run. The calls in were checked against their senders the same day
for HM1, whose code is `client-ui/src/native/hud/modes.rs` and `modes/`.

The modes, by the number the game sends in `root.set_game_type`:

| Mode | Type | Bar's frame | Bar shows | Row under it | Tab list | Mode notice | Patch |
| --- | ---: | ---: | --- | --- | --- | --- | --- |
| Protective device | 2 | 3 | artefact slots, two counts | none | two teams | none | stock |
| Protective device, charging stations | 3 | 4 (same art as 3) | the same | none | two teams | none | stock |
| Team Deathmatch | 4 | 5 | two gauges and numbers, or heads at 0 | none | two teams | none | stock |
| Research | 5 | 5 | two gauges and numbers | the units | two teams | none | 53 |
| Free for All, all variants | 8 | 5 | the time alone | none | one ranking | none | 142 |
| Freeze Tag | 12 | 5 | two gauges and numbers | none | two teams, frozen names | `freeze_tag` | 160 |
| Artifact Hunt | 13 | 5 | gauges and numbers, or heads in sudden death | the artefact | two teams | none | 171 |
| Catch the Artifact | 19 | 5 | the time alone | the lying artefacts | one ranking, held time | `catch_artifact` | 270 |
| Arms Race | 20 | 5 | the time alone | none | one ranking, ladder kills | none | 279 |
| Blackout | 2 | 3 | hidden, the time on Tab | none | names only | `blackout` | 65 |
| Faction Wars | 2 | 3 | hidden, the time on Tab | none | names only, faction headers | `faction_wars` | 65 |

Blackout and Faction Wars are type 2 with the interface forced hidden. Their
lobby numbers 6 and 21 never reach the movie. The movie has no mission mode:
a match's tasks are `set_quests_progress`, hud-core's.

## Calls in

The modes' own calls, 14. "Frame" is a drawn frame of a match
(`update_player_icons`, 0x23AA10), before the 40 ms gate of `update_ui`.
"Refresh" is the part of `update_ui` behind that gate, and only when the
checksum of the hud's state changed (0x23B2FB). Every domain given is the
sender's, and the parser refuses the rest.

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.research_update` | 5 + 10n Numbers, n up to 3: own team (0 without one), points 0, points 1, goal, n; per unit id, x, -z, owner, capturing (0, 1, 2 none), progress 0..100, inside 0, inside 1, own player inside (0, 1); then per unit the ms left, in whole seconds | patch 53, `research_update_hud`, called at 0x23B3DE in a refresh, at a change and every 60th refresh without one | The units' row, the units on both maps, the goal as both gauges' maximum. The two points are not read: `set_game_progress` brings them |
| `root.artefact_hunt_update` | 30 Numbers, the whole state ([the table](../artefact_hunt.md), "HUD calls"). The phase decides the rest: the artefact lies in 3 and 5 and has a place only there, is carried in 4, is nowhere in the others; a wave comes in 2 to 5 exactly while sudden death is off; sudden death comes in 6 only and is on in 2 to 5, 7 and 8 only | patch 171, at a change of a shown value and every 60 frames | The bar, the row, the wave, the black, the bases, the artefact and the carrier on both maps |
| `root.catch_battery_update` | 18 Numbers: own, top, target (seconds held), lying count, a return's whole ms; 3 times x, -z, ms left; carried count, 3 places; zeros past either count | patch 270, at a change of a shown value and every 60 frames | The row, the artefacts and the carriers on both maps. Own, top and target are checked and shown nowhere |
| `root.catch_battery_held` | 20 UInt, seconds held a place | patch 270, at a change | The Tab list's order and its points column as m:ss |
| `root.arms_race_kills` | 20 UInt, 0..31 a place | patch 279, at a change | The Tab list's order and its points column |
| `root.freeze_tag_score` | 3 UInt: own, enemy, wins of a match (5), which neither passes | patch 160, every frame with a viewed player on a team | The gauges and their maximum |
| `root.freeze_tag_update` | 7 UInt: frozen (0, 1), thaw progress ms, status 0..8, ms left, thaw ms (4000), ms to the own thaw (0 exactly when not frozen), whole ms (0 in play) | patch 160, the same | The use line, the result notice, the round's black, one sound |
| `root.freeze_tag_rows` | 1 UInt, a bit a place | patch 160, the same | Frozen places: Tab names, teammates' dots and names on both maps |
| `root.freeze_tag_revealed` | 1 UInt, a bit a place | patch 160, the same | A revealed enemy's red dot on both maps |
| `root.freeze_tag_reveal` | 4 UInt: own side's who (0 none, 1 viewer, 2 teammate) and ms left, the enemy side's (0 none, 3). 0 ms left: revealed, told for 3 s | patch 160, the same | A popup when a side starts to count and one when its last player is revealed |
| `root.force_interface_hidden` | Bool, or Bool, Bool (`true, true`: Faction Wars) | patch 65, once a match and movie, `false` for every other mode | Forces the interface hidden, names only in the Tab list, no allies on the maps in Faction Wars, starts the mode's notice |
| `root.srp_faction_wars_teams` | 2 UInt, faction ids 1..4 of team 0 and team 1, never the same | patch 65, right after the call above. Not in a recording made before they were sent | The Tab list's two faction headers |
| `root.mode_notice` | Bool | patch 214, at each match's start after `root.reset` | Whether the mode's notice may show. The first word of a match counts |
| `root.set_ffa_progress` | 3 UInt: own kills, top kills, target (1 or more) | patch 142, at a change | None to see: it hides the team counters again |

The match bar's calls, 10, all of the stock executable. The hud-core screen
needs the same ones, so one package owns them (HM2).

| Path | Arguments | Sent from | Effect |
| --- | --- | --- | --- |
| `root.set_game_type` | 1 UInt: 2, 3, 4, 5, 8, 12, 13, 19, 20 | `initialize_match`, 0x234D6B | The mode: the bar's frame, the ranking, the chat's team tab, the notice begun, the last mode's state dropped |
| `root.set_artifacts_required` | 1 UInt | 0x234E4B, types 2 and 3 | The number of slots, both counts 0 |
| `root.set_tickets_required` | 1 UInt | 0x234DD5, type 4 | Both gauges' maximum |
| `root.show_game_info` | Bool, always `true` | 0x23576C, `initialize_match`'s end | The bar shows. `root.reset` hides it |
| `root.show_pregame` | Bool | 0x236B27, `update_ui` | The countdown shows. `false` as play starts |
| `root.set_pregame` | String, `"%s %02d:%02d"` | 0x236C00 | The countdown's text. `force_interface_hidden` tells it again too, inside the movie |
| `root.set_match_time` | String, `"%02d:%02d"` or empty | 0x236A9C | The match's time left |
| `root.set_game_progress` | 2 UInt, the viewed team first | 0x2365BF | The points. Artifact Hunt draws its own instead, the solo modes nothing |
| `root.set_last_players` | 4 UInt: own alive, own total, enemy alive, enemy total | 0x236610, type 4 only | The heads |
| `root.set_respawn_time` | String, `"%s %02d:%02d"` or empty | 0x236D01 | The respawn line. The death screen's fading reads it too |

A refresh sends `show_pregame(true)` and `set_pregame` while the countdown
runs, else `show_pregame(false)` and `set_match_time`. Then in both cases
`set_game_progress`, `research_update`, `set_last_players`,
`set_respawn_time`, in this order (stock skipped them in the countdown;
`PREGAME_PROGRESS` in `patch_026g.py` does not). All but `set_match_time` and
`research_update` are sent only when the value differs from the last one this
process sent, a value kept in statics (0xACFC1C to 0xACFC30, 0x2260AAD,
0x2261880) that nothing else reads or writes, while each match has a new movie
(hud-core, `root.reset`). So a match that begins with the points told last does
not get them: one joined again with its score unchanged, or a Team Deathmatch
after one left before its first death, on the same side. Until they change the
movie shows no gauges and no numbers, and the bar, with the time, hangs 70 px
right of the middle, 14 px left of it after the HUD's next layout (the first
statics are 888, 888 and 255, so the first match always gets them). The screen
does the same: it knows no more. Within one movie, over a late join's second
`root.reset`, the points and the heads stand in the modes' state.

One case the movie gets wrong, and the screen with it for now: a player who
leaves a match in its countdown and enters another one in its countdown is
sent no second `show_pregame(true)`, and `root.reset` hid the countdown. Found
by reading, not seen in a game.

`initialize_match` sends, in order: `root.reset`, the two team names, the game
type, the tickets or artefacts, the Tab list, `mode_notice` (patch 214's hook
at 0x235709), `show_game_info(true)`. Then in each frame: the forced interface
(patch 65, hook order 1), Free for All (3), Freeze Tag (4), Artifact Hunt (5),
Catch the Artifact (7) and Arms Race (8). Last the refresh, with the bar's
calls and Research's among them.

Calls hud-core owns that a mode's part also reacts to:

| Path | What the modes need of it |
| --- | --- |
| `root.set_parameterized_message` | String (translated), UInt size 33, UInt shift 20, UInt ms. One caller has size 66 and shift 50: `st_time_was_resynchronized` (0x27C1DB), for the ms the game was behind. The modes' start lines (6000 ms, `mode_welcome` of patch 142; Research patch 53), their events (Artifact Hunt 4000 ms) and results. Shares its place with Freeze Tag's notice |
| `root.show_artefact_offer` | String key: `st_pickup_item` (types 13, 19), `st_put_item` (13), empty for none. Patches 171, 270; also 78 and others |
| `root.reset` | Every mode's state ends |
| `root.show_player_list`, `root.show_profiles_selector`, `root.focus_chat` | What the forced interface keeps on the screen |
| `root.hide_interface`, `root.interface_hidden` | The key does nothing while forced (patch 62) |
| `root.setup_player_profiles` | A kit whose name is a faction's key gives the own faction |
| `root.list_set_players`, `root.list_update_player` | The rows the ranking orders |
| `root.update_players`, `root.update_local_player` | The dots the marks sit on |
| `root.update_objects` | Rows `id`, `type`, `pos_x`, `pos_y`. The executable sends `base`, `base_highlighted`, `base_enemy`, `artifact` in types 2 and 3, `battery_spawn` in type 3, and `resupply` |
| `root.srp_hud_options` | "Hide player scores" also gives a names-only list |
| `root.set_localization_data` | Every text of a mode comes from here; a notice waits for it |

In the old movie, never called:

- of the root: `set_capture_progress`, `set_match_time_progress` (its
  `radialTime` child does not exist), `setTeams`, `set_teams_names`,
  `interface_forced`, `freezeNotice` (a check harness reads it).
  `set_artifacts_progress` is called by the movie itself only;
- of the classes: all of `ModeIntroduction` (constructor, `begin`, `reset`,
  `update`, `receive`), `ModeIntroText.chat`, `GameChat.addIntroduction`,
  `ForcedView.notice`, `KeptLayer.kept`, all of `CaptureBar` (constructor,
  `percent` read and written, `swap`);
- only for check harnesses: `ArtefactHuntRow.texts`,
  `ArtefactHuntRow.carryScale`, `ArtefactHuntWave.text`,
  `ResearchAlert.state`.

## Calls out

| Name | Arguments | When |
| --- | --- | --- |
| `sound_play` | Number 12 | Freeze Tag: the frame the viewed player goes from not frozen to frozen (`HUD.as` 2130). The host takes 0, 1, 5 and 12 (`src/game.rs`) |

No other mode part calls the game. The kits (`profile_changed`), the chat and
the Tab list's menu are hud-core's.

## Parts

Files are under `flash/hud/src`, converted ones under `client-ui/panels/src`.
`modes.rs`, `controls.rs` and `symbols.rs` are those of `hud/`. HUD units are
pixels at 1920 x 1080: the root's scale is width / 1920 below an aspect of
1.85, else height / 1080.

### The match bar

The points and the time at the top of the screen, `progress_indicator`.

- **Source:** `SrvMatchProgress.as` (372 lines, of which the used part is the
  frame scripts, 338 to 369), `HUD.as` 2019-2110, 2317-2345, 2481-2574,
  2784-2856, 2888-2994, `controls/TopRow.as` 45-56,
  `controls/SectionStatusIndicator.as`, `modes/FfaProgress.as`,
  `fpsHUD_fla/mc_artifacts_progress_control_41.as`,
  `scaleform/clik/controls/StatusIndicator.as` and `Label.as`.
- **Converted:** `symbols.rs` 11652-12481 and 6506-6688, 7167-7230,
  7487-7740, 8109-8277, 8322-8530; `modes.rs` 2256-2316; `controls.rs`
  11148-11268, 11582-11689; `fps_hud_fla.rs` 225-327.
- **Calls in:** the ten of the second table, `freeze_tag_score`,
  `research_update` (the goal), `artefact_hunt_update`, `set_ffa_progress`.
- **Art:** `SrvMatchProgress`, 5 frames, its registration point the bar's
  centre:

| Frame | Children (x, y) |
| ---: | --- |
| 1, 2 | modes 0 and 1, which no map plays: dead, with `SrvCaptureBar` and the two capture gauges |
| 3, 4 | `art_teams` (0, -26.5), `team_1_progress` `DefaultLabel34` (-49.65, -37), `team_2_progress` `DefaultLabel4` (57.65, -37), `match_time_2` `DefaultLabel2` (-66, -8, x scale 2.116), `respawn_time` `DefaultLabel33` (-100, 34, x scale 1.667), `team_1` and `team_2` always hidden |
| 5 | an unnamed shape, `team_1_score` `DefaultStatusIndicator` (-39, -18, mirrored), `team_2_score` `DefaultStatusIndicatorRed` (39.1, -18), `team1LastPlayers` (-39, -23, mirrored) and `team2LastPlayers` (39, -23) `SrvSectionStatusIndicator`, `team1Progress` (-137, -25) and `team2Progress` (104, -25) text fields, `match_time_2_tdm` `DefaultLabel3` (-37.55, -36.5), `respawn_time` (-100, 10) |

  Also `ArtifactMC` (3 frames: empty, own, enemy), `WhiteDead` and `RedDead`
  (2 frames: alive, dead), made by code.
  The unnamed shape is a soft dark shade under the bar, from -240 to 247.55:
  with it the bar is 487.55 wide, and with ten heads a team, shown or not,
  492.55 (a row of nine is inside the shade). Frames 3 and 4 are 594 wide by
  their two hidden names.
- **Behaviour:** Team Deathmatch shows a team's gauge while it has points and
  its heads at 0. The slots fill from the left for the own team and from the
  right for the enemy, 20 px each, centred, the two counts 20 px and 14 px
  outside the row, which a filled slot at an end makes 6 px longer there. In
  Artifact Hunt the gauges and texts move apart by half the wave's room (24 px),
  the time left by the same. The time says `00:00`, the art's own text, until
  the first `set_match_time` on a new picture; a match after one with the same
  picture has none there. The bar is centred by the layout in types 2, 3, 4, 8
  and 12: its whole width is measured, hidden children too, and half of it,
  rounded up, is the offset kept from the last `set_game_progress` or
  `set_artifacts_required`, so its middle is at the screen's or up to a pixel
  right of it. Both calls lay the whole HUD out anew; `set_last_players` does
  not. In types 5, 13 and 19 the middle of its visible parts is on the screen's
  middle, in type 20 the time's.
- **Dead:** frames 1 and 2, `capture_progress_bar*`, `team_1`, `team_2`,
  the component inspector's setters, `FfaProgress.tell`'s arguments.

### The countdowns under the bar

The match start's countdown and the respawn line.

- **Source:** `controls/ResearchCountdownLayout.as` (162),
  `modes/ModeIntroText.as` 57-68 (`pregame`), `HUD.as` 1761-1790, 2952-2965,
  2989-2994.
- **Converted:** `controls.rs` 9698-10012, `modes.rs` 2479-2520, `symbols.rs`
  6102-6166, 8448-8473, 8518-8529.
- **Calls in:** `show_pregame`, `set_pregame`, `set_respawn_time`,
  `set_game_type`; Faction Wars' own faction from the kits.
- **Art:** `SrvContextInfoPregame` (its `contextText`, Open Sans Condensed
  Bold 25, centred; its `premiumMembers` box is removed at the start),
  `respawn_time` of the bar.
- **Behaviour:** plain, the countdown's text is 90 px down in the middle, under
  the bar: the clip hangs 10 px down, and an empty shape of 400 x 174 in it
  keeps it there whatever the text's width. The respawn line is in the bar.
  With a row (types 5, 13, 19) both go under the
  row's visible content: size 18, white, a dark edge (glow 3, strength 3),
  whole pixels, 4 px under the content, the respawn line 6 px under the
  countdown while both show. They follow the row at the next frame or the next
  word on them, not at the row's own call. The respawn line there is another
  text in the letters of the bar's (`DefaultLabel33`). In Faction Wars the own faction's name is a line
  above the countdown. `ModeIntroText.pregame` is always called without a
  mode: its wrapped branch is dead.

### Research's units

Up to three circles under the bar.

- **Source:** `controls/ResearchUnits.as` (253), `controls/ResearchAlert.as`
  (82), `controls/TopRow.as`, `HUD.as` 2576-2620, 2858-2950.
- **Converted:** `controls.rs` 10130-10848, `common/controls.rs` 1515-1708,
  `symbols.rs` 7741-7874, 8278-8447.
- **Calls in:** `research_update`.
- **Art:** `ResearchSwords` and `ResearchWarning` (bitmaps, 54 x 53), the font
  of `DefaultLabel3`.
- **Behaviour:** radius 14, ring 4, 48 px apart, 34/24 larger with the own
  player inside, 30 px under the bar's visible parts. Own blue 0x3D9AE8,
  enemy 0xE8443D, nobody 0x8A8A8A. A letter drawn by code, a ring for a
  running capture, the time left as m:ss rounded up, 16 px. One alert: swords
  while both teams are inside, a warning while the enemy alone takes it, its
  alpha 1 to 0 to 1 over 2000 ms from its start.
  An alert that a report repeats keeps the alpha of its last frame.
- **Shared:** the letter, the ring, the colours and the alert's sign with its
  pulse are in `client-ui/src/native/glyphs.rs`, for the markers in the world
  too, which have them at other sizes; a unit's face (`Unit::face`) is that of
  the maps.

### Artifact Hunt's row

One circle with the orb, up to three lines under it, the next respawn wave
beside the time.

- **Source:** `modes/ArtefactHuntState.as` (257), `modes/ArtefactHuntRow.as`
  (264), `modes/ArtefactHuntWave.as` (75), `modes/ArtefactHuntLook.as` (101),
  `HUD.as` 2622-2638, 2752-2782.
- **Converted:** `modes.rs` 3-1506, `symbols.rs` 7875-7900, 8060-8108.
- **Calls in:** `artefact_hunt_update`.
- **Art:** the fonts of `DefaultLabel3` and `SrvContextInfoPregame`.
- **Behaviour:** the circle is grey (nowhere: orb dim, alpha 0.5; lying: a
  ring and m:ss of its life) or the carrier's team colour, 34/24 larger while
  the viewed player carries. The lines: "Sudden death" (from the delivery
  before it), the time or "You carry the artifact", and "Round restarts in"
  or the round's countdown as MM:SS. The wave is whole seconds, size 20,
  3 px right of the time on its baseline; at 0 it starts over until an update
  says none. Every time runs from the call's arrival on the view's clock.
- **Texts:** `st_srp_hud_artefact_hunt_sudden_death`,
  `st_srp_hud_artefact_hunt_carrying`, `st_round_restart_in`,
  `st_final_countdown`.
- **Dead:** `clockLeft` and `clockWhole` (values 8 and 9) are read by nothing.

### Catch the Artifact's row

A circle for each lying artefact, 48 px apart, in Artifact Hunt's look, a
ring and m:ss until it returns elsewhere.

- **Source:** `modes/CatchBatteryState.as` (173), `modes/CatchBatteryRow.as`
  (142), `HUD.as` 2640-2657, 2713-2750.
- **Converted:** `modes.rs` 1507-2071, `symbols.rs` 7901-7926, 7992-8059.
- **Calls in:** `catch_battery_update`.
- **Art:** the font of `DefaultLabel3`.
- **Behaviour:** no ring and no time while the return's whole length is 0
  (before play, once decided).

### The round's black

- **Source:** `modes/RoundFade.as` (67). **Converted:** `modes.rs` 3262-3397.
- **Calls in:** `artefact_hunt_update`, `freeze_tag_update`; `set_game_type`
  clears it.
- **Behaviour:** the whole screen black by t²(3-2t) over phase 7, back over
  the first 500 ms of phase 8. It lies over the pain effects and the death
  screen's fading and under the whole HUD, so hiding the interface leaves it.
  Artifact Hunt's runs each frame between updates; Freeze Tag's changes only
  with its call, every frame.

### Freeze Tag's line and result

- **Source:** `HUD.as` 2112-2177. **Converted:** `symbols.rs` 6689-6917.
- **Calls in:** `freeze_tag_update`, `freeze_tag_score`.
- **Calls out:** `sound_play(12)`.
- **Art:** `SrvContextInfo`, 2 frames, the second with
  `ArtifactStatusIndicatorLine` (hud-core's use prompt).
- **Behaviour:** the use prompt says "Frozen (m:ss)", "Thawing teammate…" or
  the countdown, in place of the game's own prompt and any offer, also while
  the kits are up, and hides while the chat is typed in. The thaw's bar is 120 px
  long. Plain play leaves the prompt to the game, so the text
  `st_srp_hud_freeze_help` is chosen but never shown: with status 0, not
  frozen and no progress the line is empty. The results (status 1 to 6) are
  Freeze Tag's notice, held while the status lasts, its seconds rounded up.

### Short messages

Two lines of text over the middle: the game's (`contextInfo3`, hud-core's
call) and Freeze Tag's own (results and reveals).

- **Source:** `controls/ShortMessage.as` (129), `modes/RevealNotice.as` (70),
  `HUD.as` 2215-2308, 2358-2372.
- **Converted:** `controls.rs` 11269-11491, `modes.rs` 3026-3198, `symbols.rs`
  6951-7150, 7244-7289, 10827-10864.
- **Calls in:** `set_parameterized_message`, `freeze_tag_update`,
  `freeze_tag_reveal`.
- **Art:** `SrvContextMessage3`, held at frame 15 of 30; its field is 950 px
  wide, wraps, centred.
- **Behaviour:** 500 ms in, held, 500 ms out; told again while shown it goes
  on from its alpha with a full hold. A reveal holds 4000 ms. The first line
  ends 20 % down the screen, in whole units; 6 px under the mode notice if that reaches lower,
  and Freeze Tag's is 6 px under the game's while both show. Both places are
  set when either message is told (each second of a verdict is told) and when
  the mode notice reaches lower than it did then, not when one ends. Each
  telling lays the whole HUD out and brings its clip over every other part.

### The mode notice

A paragraph under the time in an account's first matches of a mode.

- **Source:** `modes/ModeNotice.as` (113), `modes/ModeIntroText.as` (70),
  `HUD.as` 754-797. **Converted:** `modes.rs` 2390-2543, 2734-3025,
  `symbols.rs` 4140-4234.
- **Calls in:** `mode_notice`, `set_game_type` (12, 19),
  `force_interface_hidden` (Blackout, Faction Wars), `show_pregame`,
  `set_match_time`, `set_localization_data`.
- **Art:** the font of `SrvContextInfoPregame`, size 18, a drop shadow.
- **Behaviour:** begun by its mode, it waits for the match's word, the texts
  and the next `show_pregame` or `set_match_time`. Shown through the
  countdown, then 10 s, Freeze Tag's 20 s. 600 px wide (the narrower widths of
  `ModeNotice.place` need a screen under 640 HUD units, and none is under
  1920), 12 px under the lowest of countdown, time and row, never above 65 px.
  The countdown counts with its clip's empty box, so under it the notice
  stands at 196 px whatever its text. Placed at each `show_pregame` and
  `set_match_time`, and at each frame. One notice a match.

### The forced interface

Blackout and Faction Wars: everything hidden but what the player asks for.

- **Source:** `controls/ForcedView.as` (116), `controls/KeptLayer.as` (95),
  `HUD.as` 645-693, 799-904. **Converted:** `controls.rs` 2421-2589,
  2971-3107, `symbols.rs` 4064-4085, 4235-4417.
- **Calls in:** `force_interface_hidden`, `show_player_list`,
  `show_profiles_selector`, `focus_chat`, `hide_interface`.
- **Shown while forced:** always the countdown, the use prompt and the mode
  notice. On Tab, alive: the player's ammo and body, the quick slots, the
  time, the chat with its lines held, who is speaking, the Tab list. On Tab
  with the kits up: the time, the chat, who is speaking, the Tab list, the
  kits. While typing: the chat. The quests' tasks never.
- **How the movie does it:** it moves each part into a layer over the hidden
  root and back. In a typed screen this is one function from the interface's
  state to which parts show; no part needs to move.
- **Dead:** the `notice` state.

### The modes' marks on the maps

On the corner map and the Tab map, over hud-core's minimap.

- **Source:** `controls/Minimap.as` 144-179, 456-647, 692-742;
  `controls/MinimapObjectPlayer.as` 27-137; `controls/ResearchMinimapPoint.as`
  (36), `controls/ArtefactMinimapPoint.as` (25), `controls/CarryRing.as` (58),
  `controls/RevealedMark.as` (25), `modes/FrozenPlaces.as` (41),
  `modes/RevealedPlaces.as` (33), `HUD.as` 2179-2213, 2310-2315.
- **Converted:** `controls.rs` 3-66, 166-263, 3442-3786, 3827-3969,
  5082-5421, 10013-10129, 10849-10905; `modes.rs` 2317-2389, 3199-3261;
  `symbols.rs` 6918-6950, 7151-7166.
- **Calls in:** `research_update`, `artefact_hunt_update`,
  `catch_battery_update`, `freeze_tag_rows`, `freeze_tag_revealed`,
  `force_interface_hidden`.
- **Art:** `Base`, `BaseHighlighted` (25 frames, plays), `BaseEnemy`; the
  other marks are drawn by code.

| Mark | Mode | Rule |
| --- | --- | --- |
| Unit, radius 7, letter and ring | Research | at x, -z; kept at the corner map's edge (105 px) |
| Bases | Artifact Hunt | own, own highlighted while the viewed player carries, enemy |
| Orb, radius 7, a glow | Artifact Hunt, Catch the Artifact | a lying artefact; kept at the edge |
| Ring, radius 8, a glow | the same | the carrier's dot, round the middle of what the art draws of it (its shadow counts), and the own arrow while the viewed player carries. The movie also ringed the viewed player's own dot, `PlayerLocal`, whose art is a transparent box of 5: a second ring 4 units beside the arrow's. The screen has none there |
| Ice blue 0x66C2FF glyph and name | Freeze Tag | a frozen teammate, never an enemy or the own arrow. Thawed, the squad's glyph is green again: that is the colour the art places it with (`Scene::untint`) |
| Red dot, radius 6 | Freeze Tag | a revealed enemy (`PlayerRed` has no picture in any of its 12 frames) |
| No dot at all | Faction Wars | every ally but the own player, and everyone until the own team is known |

A name stands over what is on the dot when it is written, and again when a red
mark comes or goes. A ring that comes later leaves it where it is.

- **Dead:** the types `container` and `flag`, which nobody sends.

### The modes' Tab list

Over hud-core's player list.

- **Source:** `controls/PlayerList.as` 33-59, 116-350, 495-567,
  `controls/PlayerListRenderer.as` 108-116, 178-181, 201-242,
  `modes/FactionHeader.as` (79), `modes/WarFaction.as` (54),
  `player/ProfileSelector.as` 37-54, 114-127, `chat/GameChat.as` 43-57,
  `HUD.as` 825-843, 2659-2711.
- **Converted:** `controls.rs` 5526-5998, 6204-6325, 6547-6813, `modes.rs`
  2072-2255, 3398-3502, `symbols.rs` 4290-4337, 5924-5942, 7927-7991.
- **Calls in:** `set_game_type`, `catch_battery_held`, `arms_race_kills`,
  `freeze_tag_rows`, `force_interface_hidden`, `srp_faction_wars_teams`,
  `setup_player_profiles`.
- **Art:** `FactionEmblemScavengers`, `FactionEmblemBlackMarket`,
  `FactionEmblemRenaissance`, `FactionEmblemBorder` (bitmaps), `PlayerListz`
  (`team1`, `team2`, `team1list`, `team2list`), the font of
  `SrvContextInfoPregame`.
- **Behaviour:** solo modes (8, 19, 20) are one ranking, ten rows in the left
  column and the rest in the right, by held time, ladder kills, kills, score,
  rank (all highest first), deaths (fewest first), then place. The team names
  hide and the chat has no team tab. Names only: by clan, players without one,
  bots, then by name; the column icons hide and a name takes the whole row. A
  faction header is its emblem in a 30 px box and its name, 22 px down to 12
  to fit the column, instead of the team's name, both or neither.

## Controls

No mode part takes the pointer, the keyboard, focus or the wheel. The forced
interface must leave the kits and the Tab list's rows usable.

| Control | Uses | Behaviour relied on |
| --- | ---: | --- |
| Gauge | 2 | A 101-frame clip. The frame is max(1, round(value / maximum x 101)), counted from 1. The value is clamped. A new maximum alone does not move it. One is mirrored |
| Pip row | 2 | Heads 20 px apart, the first `value` on frame 1, the rest on frame 2. Count and value change together |
| Slot row | 1 | Two teams fill one row from both ends, 3 frames, centred |
| Label with the font of an art label | 14 made by code | Plain text, one line, centred on a point or left; measured width and height; the ascent of its first line (the wave); a colour of its own |
| Wrapped text | 3 | The notice at 600 px, the two messages at 950 px; the bottom of the text, the line count |
| Shrink to fit | 2 | The faction names, whole sizes 22 to 12 |
| Timed message | 2 | 500 ms in, a hold (also without end), 500 ms out, refreshed without a dip, ended early |
| Pulse | 3 | Alpha 1, 0, 1 over 2000 ms from its start |
| Eased cover | 1 | One black rectangle over the screen under the HUD, by the view's clock |
| Picture | 8 | Smoothed bitmaps: 2 a unit, 2 emblems |
| Dark edge | 12 | Black glow, blur 3, strength 3, alpha 0.9; the notice a drop shadow (1 px down, blur 3, strength 2); the marks' glows (blur 6 and 4) |
| Layout | 5 nodes | Anchors top, centre and bottom with offsets in HUD units, again at a resize; a node centred by its visible parts; a node under another's visible bottom |
| Clock formats | 3 | m:ss rounded up, MM:SS rounded up, m:ss of whole seconds |

`ui::Scene` does not have yet, and these parts need:

- a text's line count;
- a request to the game (the one sound).

It has a text made by the screen in an art label's font (`letters` with
`caption` for one line, `column` for a wrapped one), a text's width
(`text_width`, `line_room` for one not made yet) and mean line
(`line_height`), the ascent of its first line (`ascent`), a text in another
size (`write_sized`), a glow of any
strength (`surround`) and a shadow (`cast_shadow`).

The frame gives the rest: the layers, the black's among them, the anchors, the
screen's size with a call when it changes, and the texts by key.

## Typed state that exists

`client-ui/src/native/hud/modes.rs` and `modes/` (HM1): `Message`, every call
of the two tables and the short message; `Modes`, the state, with one way to
change it (`step`), what changed as its answer, and what the parts read:
`mode`, `bar`, `standing`, `times`, `forced`, `own_faction`, `notice`, `said`,
`freeze_tag`, `black`. No picture. The match bar draws from it (HM2,
`modes/bar.rs`), and the notices (HM4, `modes/notices.rs`). Who
holds the interface, with the key, Tab and the kits, is the HUD's frame's: a
step hands it the mode that does, or none (`Effect::Force`). Teams, places, spots
of the maps and the readers are the HUD's (`hud/ids.rs`, `hud/maps.rs`,
`hud/read.rs`).

`client-ui/model` owns nothing of the modes. Near them:

- `model/src/kit.rs` and `model/src/performance.rs`: hud-core's;
- `src/native/player_icons/message.rs`: `Team` and the parse of Research's
  other call; `player_icons/research.rs`: `Look`;
- `src/native/glyphs.rs`, of both screens since HM5: a unit's letter, face and
  alarm with its sign, the capture's ring, the teams' colours, the artefact's
  orb and light, the ice blue;
- the rules' crates (`artefact-hunt-rule`, `catch-battery-rule`,
  `arms-race-rule`, `research-rule`, `srp-validate`) have the domains of every
  number sent, on the sender's side.

`ArtefactHuntState.refusal` and `CatchBatteryState.refusal` list what the movie
refuses. The parser of Artifact Hunt refuses more, all of which its sender
excludes: a phase and an artefact that disagree, a hunt with neither wave nor
sudden death, other bases than the two.

## Tests that exist

In `client-ui/tests/movies.rs`, on the live HUD movie:

| Test | Line | What it exercises here |
| --- | ---: | --- |
| `revealed_player` | 3463 | Type 12, both maps, `freeze_tag_revealed`, a held Tab map, the mark's pixels |
| `match_controls` | 3843 | From 4041: `force_interface_hidden` with Tab and the use prompt |
| `scoreboard_rows` | 3618 | The Tab list's rows and menu; no mode |

`client-ui/tests/hud_marks.rs` calls `research_update`,
`artefact_hunt_update`, `catch_battery_update`, `freeze_tag_rows`,
`freeze_tag_revealed` and Faction Wars' `force_interface_hidden`, once each.
`hud_bar.rs` and `hud_rows.rs` call the first three through matches. No host test
calls `catch_battery_held`,
`arms_race_kills`, `freeze_tag_score`, `freeze_tag_update`,
`freeze_tag_reveal`, `srp_faction_wars_teams`, `mode_notice` or
`set_ffa_progress`.

The Ruffle harnesses do, on the old movie. Their steps and expected values can
be copied as scripts, but for calls the game never makes, which a screen
refuses: `freeze_tag_update` with six numbers, `set_game_type` 0 and 1, a mode's
call in another mode, and `hud-rewrites`' Artifact Hunt without a wave.

| Script | Check | Covers |
| --- | --- | --- |
| `scripts/artefact-hunt-hud/HuntHudHarness.as` (539 lines) | `artefact-hunt-hud` | Every phase, the wave, sudden death, refusals, a late join, both maps, the change to another mode |
| `scripts/catch-artifact-hud/CatchHudHarness.as` (285) | `catch-artifact-hud` | The row, the carriers, the notice, refusals, the time centred |
| `scripts/freeze-tag-hud/FreezeHudHarness.as` (780) | `freeze-names` | Frozen and revealed dots, the popups, the notice's place in every language, a timeline at the game's pace |
| `scripts/hud-rewrites/HudRewritesHarness.as` (858) | `hud-rewrites` | Research, the countdowns under a row, resizes, modes one after another |
| `scripts/blackout-kits/KitsHarness.as` (594) | `blackout-ui` | The forced interface, Tab, the kits, the chat |

`client-ui/tests/support/compare.rs` (`against_panels`) runs one script on the
panels and on a screen in work and compares a region of every frame. `client-ui/tests/player_icons.rs` is the
model of such a script.

## Work packages

Sizes are lines of ActionScript to read and of Rust to write, estimated. The
HUD's skeleton (opening, layers, layout, texts, the root's `reset`) is
hud-core's and comes first. Regions are x, y, width, height at 1920 x 1080 and
rounded outward by reading, not measured in a picture.

1. **HM1, modes' calls and states. Done 2026-12-29**, 2,000 lines and 1,500 of
   tests, nothing drawn and nothing seen in a game. Both tables' calls and the
   short message, one `Mode` with each variant's own state, the times as
   functions of a moment handed in, the mode notice, the timed message, Freeze
   Tag's verdicts and popups, the forced interface and the factions' headers.
   HM2 to HM7 draw from it: `Modes::step` names the parts that changed, and a
   part whose times run reads the state each frame. The HUD's screen owns the
   one `Modes`. `Hud::step` feeds it its four events and sends each effect on:
   `Draw(part)` to the part's arm in `Hud::draw_mode`, a stub of
   `hud/unwritten.rs` until its package puts its line there, `Force` to the
   frame, `FreezeSound` to the requests that wait for a screen to ask the game
   ([the lines a part adds](hud-core.md#building-a-part-into-the-frame)).
   `hud/tests.rs` holds who is told what, `tests/hud_frame.rs` the forced
   interface and every game type's start against the movie.
2. **HM2, the match bar. Done 2026-12-29**, 800 lines, nothing seen in a game.
   `modes/bar.rs`: the art's two pictures of the bar and how it stands across
   the screen; `bar/teams.rs` the gauges, numbers and heads, with the room of
   Artifact Hunt's wave; `bar/slot_row.rs`; `bar/caption.rs`, a label of the art
   as CLIK laid it out; `bar/countdown.rs`, with the own faction. Also the time
   alone while a mode holds the interface, planned for HM7. The countdown and
   the respawn line under a row are HM3's.
   Proof (`tests/hud_bar.rs`): six sessions at 1920 x 1080, with another size
   and back in two of them: every mode, each way from one picture to the other,
   the countdown, points, heads, slots, the respawn line, the key, a held
   interface with and without the Tab list, a match joined again with a score
   the game does not repeat. 270 frames equal the panels'
   byte for byte; in types 5, 13 and 19 over the upper 68 px and without the
   wave's place, since HM3 over the rows too. Before the test was cut to that, every type through a whole
   match at three sizes and every pair of modes one after another were equal
   over 4,511 frames. Four breaks were each caught: the enemy's count placed
   without the lit slots' width, the heads under the points left out of the
   bar's width, the gauge cut instead of rounded, the wave without its room.
   Not proven: anything in a game.
   What the panels failed at: `set_artifacts_required` right after
   `set_game_type` uses the slots' array, which the control's first frame script
   makes (`mc_artifacts_progress_control_41`). The game has it by then: its
   `gotoAndStop` runs the new frame's scripts of every clip before it returns
   (0x7602B0). The converted panels' view ran only the clip's own, so a match's
   slots were missing until the first `set_game_progress` that differs. The view
   does what the game does now (`View::run_branch`), and both take the game's
   order.
   For the next parts: the countdown's clip has a box of 400 x 174 with a black
   of hardly any alpha, which goes under a row with it and lies over half the
   bar there; the death view darkens the whole screen by the seconds it reads at
   the end of `set_respawn_time`'s text, so the script ends that text with a full
   stop until HC4 is joined; a match's start is one step (`Step::AtOnce`), since
   between its calls the movie shows what no player sees.
3. **HM3, the rows.** Written 2026-12-30: 900 lines and 240 of tests, planned as
   1,300 / 850, nothing seen in a game. `modes/bar/rows.rs`, a part of the bar:
   `MatchBar` owns the row and the countdown and lays the row, the countdown and
   the respawn line out together (`Rows::lay`). `rows/units.rs`, `rows/hunt.rs`
   and `rows/field.rs` are one row a mode, made when the mode begins and removed
   with it; `rows/line.rs` is a line of text with a dark edge. The countdown is
   the same clip in both places (`Countdown::go`); the respawn line under a row
   is a text of the row's, in the bar's slot. The bar says where its visible
   parts end (`TeamsPicture::foot`) and where the match's time ends, for the
   wave (`Caption::end_in`). Times run in `MatchBar::frame`.
   Its smoke script ([hud_rows.rs](../../../client-ui/tests/hud_rows.rs)): 45
   frames equal to the panels' byte for byte at 1920 x 1080 over 560, 0, 800,
   360, a match of each mode with its countdown and its respawn line, one resize
   and back, and the change to another row and to none. The bar's test now
   compares types 5, 13 and 19 over their rows too. The markers' and the maps'
   tests are unchanged with the alert and the unit's face moved.
   One difference, in the engine plan: the box round the countdown's text.
   **Owed: the comparison.** Over the same region, each once, at 1920 x 1080 and
   with resizes to 1280 x 720 (halves are rounded there after a scale: a unit
   the viewed player is in, without a time, ends at 25.5) and 2560 x 1080:
   `research_update` with one, two and three units and back while an alert
   pulses, an alert that changes its kind, a whole pulse, a ring to its end, the
   viewer in the other team; `artefact_hunt_update` through every phase, a match
   that ends with the delivery, a wave that reaches 0 and starts over, a time
   that gets wider (the wave follows it a frame later), sudden death with
   unequal teams, a viewer without one; the fade and its black once HM4 is in;
   `catch_battery_update` with none to three that lie, one that returns, more
   and fewer; `set_pregame` and `set_respawn_time` with the clock between them:
   both at once, each alone, an empty one, a text wider than 400; the key; the
   longest language; a match of each of the three after each other; then
   `hud-rewrites`' script. Not proven: anything in a game.
   For HM4: the paragraph stands under the row too (`underTimer`): the box of
   `Rows::node`, hidden children counted.
4. **HM4, notices and Freeze Tag. Written 2026-12-30**, 430 lines, nothing
   seen in a game. `modes/notices.rs` owns the mode notice
   (`notices/paragraph.rs`), both short messages (`notices/board.rs`, one a
   slot), Freeze Tag's texts and its use line (`notices/words.rs`) and the
   round's black (`notices/black.rs`), all drawn from `Modes`. One function
   places the messages, top to bottom: each at its own height or under what is
   above it, at every telling, and when the notice reaches lower than it did
   then. A verdict that ends is told to no part: it fades by the clock.
   Freeze Tag's sound still waits at `Unwritten::Requests`.
   Proof (`tests/hud_notices.rs`): a smoke script of 40 steps at 1920 x 1080
   with one resize, equal to the panels byte for byte over the whole screen but
   the chat's box: the game's message alone, under the notice and larger at half
   the screen, the notice through the countdown and to its end, two popups and
   two verdicts, the game's message ending before Freeze Tag's, the black, the
   thaw's line, the next match, Blackout joined late. Nothing differs that the
   script reaches.
   Owed: the comparison. It should cover the freeze harness's whole timeline
   (`FreezeHudHarness.as`, `timeline` and `places`); `mode_notice` true, false,
   late and told twice, texts that come after the first `set_match_time`;
   Freeze Tag's message ending before the game's; all four modes' notices in the longest language; a message without an end; a
   message told in the frame it ends in, and the notice's last frame (the
   movie's frame runs before the clock of its step moves); the kits, the Tab
   list and the warning told over a message and under one (each telling raises
   its own); the black over the whole screen in Artifact Hunt, whose fade runs
   between two updates; 1280 x 720 and an ultrawide size; two breaks on purpose.
   With requests joined, also a viewed player who freezes: the panels ask for
   the sound there, so the smoke script never freezes one, and the line
   "Frozen (m:ss)" is held by a unit test alone (`hud/tests.rs`).
   The notice stands under `MatchBar::bottom`: the time, the countdown where it
   hangs and, since HM3, the mode's row with what it hides. That join was made
   at the merge and is in no script yet: it is the comparison's to show.
   For the other parts: the movie keeps a layout's offsets as whole numbers
   (`LayoutData.offsetH`, `offsetV` are `int`, cut towards zero at each write).
   A place worked out from a text's height loses its fraction there, a pixel in
   the picture.
5. **HM5, marks on the maps.** Written 2026-12-29: `hud/maps/marks.rs`, over
   hud-core's maps. Planned as 900 / 500. The maps keep nothing of a mode: they
   are handed the `Modes` whenever they draw. `Goal::of` is what a mode has on
   the ground, one more `Crowd` in `Map`; `Sign::of` is what it marks a player
   with, at most one thing; `Seen::dots` puts the sign on the dot and leaves out
   whom Faction Wars hides, and nothing else says who is on a map;
   `Seen::own_carries` is the arrow's ring. `Maps::mark` draws all of it anew at
   a mode's word (`Part::Marks`). A body of a crowd that can take another look
   where it stands says so (`Body::redraw`): a unit while it is taken, a dot
   that gets another sign. Any other change makes it anew, over the others.
   Its smoke script ([hud_marks.rs](../../../client-ui/tests/hud_marks.rs)): 48
   frames equal to the panels' byte for byte at 1920 x 1080 over the two maps'
   regions, a match of each of the five modes with Tab held and names on, and a
   resize and back. Unit tests hold who is marked, with what, for each viewer.
   The movie's second ring was seen in its picture (834 pixels) and is off it in
   the script. A mode's word that marks nothing must not move a match's new
   ground before the first tick: the script found that.
   **Owed: the comparison.** Over the two maps' regions, each once: a unit
   drawn between two ticks while the ground is turned, and units over one
   another; marks told while the corner map is hidden by its setting and while
   Tab is up, then shown; a name written under a ring, and one that goes up over
   a red mark and back down; a frozen ally who joins the squad, a squad's ally
   thawed; a carrier who dies; the view going over to the other team in Artifact
   Hunt and in Faction Wars; a match joined late in Catch the Artifact and in
   Faction Wars (everyone listed before the own player is); each mode's match
   after another's. Keep the viewed player's own dot off the movie's picture
   (`UNSEEN` in the smoke script), and no Catch the Artifact match right after
   another: both are differences in the engine plan. Not proven: anything in a
   game.
6. **HM6, the modes' Tab list.** 1,300 / 500. The ranking, the points column's
   other meanings, frozen names, names only, the faction headers, the chat's
   tabs in solo modes. Depends on HM1 and hud-core's Tab list, kits and chat.
   Compare: twenty rows with `catch_battery_held`, `arms_race_kills`,
   `freeze_tag_rows`, `srp_hud_options`, both factions' headers in the longest
   language; region the Tab list, from hud-core. Could go wrong: the movie's
   order for two teams is a numeric descending sort on four fields, not the
   solo ranking; ties keep an order that the screen must fix; the own faction
   comes from a kit's name, which may arrive after the teams.
7. **HM7, the forced interface.** 700 / 350. Written with the frame (HC2): one
   function from forced, Tab, kits and typing to the parts shown, and the key's
   refusal while forced. The bar's time alone is HM2's. Left: the chat's held
   lines (`Unwritten::HeldParts`), and the whole comparison.
   Depends on every hud-core part it keeps and on HM2, HM4, HM6: last of the
   drawing packages. Compare: `blackout-kits`' script, death and respawn with
   Tab held, typing with and without Tab, both sizes, the whole screen; clicks
   on the kits. Could go wrong: the panels' drawing order in the kept layer
   depends on the order parts were kept in; the time label leaves the bar
   there, which changes the bar's measured width; the screen effects and the
   black stay visible.
8. **HM8, whole matches and the end of the panels.** 0 / 600 of tests. One
   script a mode in the game's real order from `root.reset` to the next
   match's, each mode followed by each other. Then the mode classes go with
   the HUD's panels. Depends on all. Could go wrong: see below.

Differences from the movie, decided in HM1. The package that draws a part gives
its row to the engine plan's Differences:

- Catch the Artifact's state, held times, Arms Race's kills and Research's
  units survive `root.reset` in the movie and are drawn again at the next
  match of the same type until its first update. The screen drops them with
  the match. The maps' part has its row (HM5).
- After a solo mode the movie's gauges stay hidden in a Research match until
  its points first differ from the last ones sent (`FfaProgress.draw` hides
  them, `set_game_type(5)` does not show them). By reading. The screen shows
  them from the start.
- A mode's call in another mode switches the movie to that mode. The game
  always sends the type first, so the screen refuses it.
- `set_game_type` with a number outside the table leaves the movie on a dead
  frame or its last one. The screen refuses it.
- A mode's notice whose text the dictionary lacks never showed in the movie. The
  screen shows its key, as every missing text does. Every language has all four.

Not established:

- how each part looks in the game itself: no picture was made or compared;
- that a match has a new movie, in a running game: it is read in the code.
