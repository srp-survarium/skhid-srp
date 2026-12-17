# Blackout

[Faction Wars](faction-wars.md) is a separate choice with supplied faction equipment and hidden teammate markers.

The owner (2026-10-24): "make a game with all ui disabled and players having color bands to
distinguish teams… this is the new battery mode". The owner's changes of 2026-10-25 and
2026-10-26 are in. Since 2026-10-28 it is a normal mode, with no server feature toggle.

- **No bands for now** (the owner, 2026-10-26: "bands are fine, but we will do release without
  them, instead player markers should still be visible"): the painted team bands are parked on
  branch `feat/blackout-bands` (the per-torso table `scripts/blackout-bands/bands.tsv`, its
  tools, the exe's part and srp's band in the profile), ready for later.

## The mode

- **Its own mode in the lobby:** "Protective device: blackout" (Захисний пристрій: блекаут, Защитное
  устройство: блэкаут, Schutzeinrichtung: Blackout, Urządzenie ochronne: blackout: as each language
  writes "Protective device: chargers"): a tick of the rooms' create window, a card of the vote, a
  row of the room and match lists. Listed with the protective device's kinds: plain, chargers,
  blackout, then team deathmatch and Research (the owner, 2026-10-26).
- **Always offered:** each plain battery map has a Blackout map of its own (below), in the
  match pool and the rooms' pool as every playable map.
- **With bots** all [36 map and weather choices](player_bots.md#shared-bot-maps)
  are eligible for public bot votes, private bot rooms and the Player vs Bots menu. The Blackout map id selects the player's usual Blackout HUD
  and rewards. Bots use the same project files, objectives and awareness as in Batteries.
- **Rules:** the plain battery mode (mode 2, "Protective device": batteries from the spawners,
  no chargers), on its maps; the battery rules unchanged. Not the chargers' mode (3).
- **Part of the standard pool** (the owner, 2026-10-25): in the create window's defaults, in every
  room Play makes; Play puts players into rooms that offer it; a room's maker may untick it.
- **In the vote, a mode of the pool like any other** (the owner, 2026-11-12: "blackout should be
  in general pool"; 2026-11-22: "all columns should draw from a general pool"): every card is
  drawn from the whole pool, Blackout and Free for All among its modes (`ffa.md`, "Where it is
  played"). Won, a Blackout card's match is Blackout.
  - **On one card of a vote at the most** (the owner, 2026-11-12: "Make it so blackout cannot be
    on two cards at the same time"), as Free for All (2026-11-22).
    - Since 2026-11-15 a case of "no mode repeats" (the owner: "the mode/map picks should come
      from pools", `rooms.md`, "Each card is drawn from pools"): a card's mode is drawn alike
      among the modes no card shows, so Blackout is on two cards only when the pool has no
      other mode left, and is the last mode to come again (with Free for All). Until then the cards were drawn with
      Blackout's maps as any other's, and a second Blackout card gave its place to a map of
      another mode.
    - While there is one: a pool that leaves nothing else to show (Blackout and free-for-alls
      alone, Blackout alone) keeps its Blackout cards, never a card fewer.
    - The mode is named in one place: `session::v026g::rooms::ONE_CARD_AT_MOST`.
  - From 2026-11-02 until then Blackout had the third card itself (the owner, 2026-11-02:
    "offers blackout in voting always as a third choice"), and Free for All from 2026-11-12 to
    2026-11-22.
- **Bots:** not offered (Play vs Bots lists its own maps).

## In the match

- **The teammates' markers, always** (the owner, 2026-10-31, release 40: "in hardcore mode let's
  show markers of teammates"; before, 2026-10-26, only while Tab was held): the marker over each
  teammate's head as a plain battery match shows it, the whole match, alive or dead, Tab or not.
  - **Enemies:** never a marker (the game's own rule, as in a plain match).
  - **Names:** part of the same marker, so as a plain match shows them: an Alt key held or the
    crosshair on the teammate; and, as before, every eligible teammate's while Tab is held. An
    enemy's name never.
  - **Still hidden:** the corner minimap (its teammates' dots too: the minimap is the hud's, not a
    marker), the match's objects' markers in the world (the batteries and the like, marked or
    not), Research markers, and everything else below. The Tab list's own map shows on Tab (below).
- **No interface:** the rest of what the hide-interface key (F9, patch 62) hides for the whole match, from its first
  frame: ammo, health, score, crosshair, minimap, kill feed, chat (but while typed in and on Tab), Tab list (but on Tab), the match clock (but on Tab), the
  kits and the death screen with its respawn timer.
- **One exception, the pre-match countdown** ("… 00:15"): shown while it runs, hidden with the
  rest when play starts. A localized Blackout explanation appears above the native countdown.
- **Introduction:** immediately show a localized **System:** chat explanation once in each
  account's first three Blackout matches, temporarily revealing chat for 20 seconds without
  opening the input. It explains batteries, the hidden HUD and hitmarkers, and Tab's controls.
  The allowance persists across logins; retries and reconnects do not spend it again in the
  same match. See [mode introductions](mode_introductions.md) for copy, protocol and checks.
  Superseded the same day by the HUD notice; the server side was removed on 2026-11-26, and the
  same day the HUD notice was limited to each account's first three Blackout matches again (exe
  patch 214, the lobby's count; never in a replay).
- **The use prompt and its progress, always** (the owner, 2026-11-02: "picking up artifact and
  refilling ammo should have ui in blackout"): the prompt at what the player can use (an artefact
  container, an ammo stash) and the bar filling while it is used (the search, the refill), as in a
  plain match. It is the one prompt of every use, so the battery's take and put, a dropped gun's
  pick-up and a teammate's held artefact show theirs too; the rest stays hidden (the quick-use
  slots the artefact goes to and the ammo count but on Tab).
- **Tab held:** the chat's history, the ammo (in the weapon and carried), the quick-use slots with their counts, the
  body's state (the doll: the body parts, bleeding, radiation, toxins; the owner, 2026-10-26), all
  teammates' names over their markers and the time left until the match ends (the hud's own match timer, in its normal place at the top of the
  screen, the rest of the bar hidden; the owner, 2026-10-26) and the Tab list with its map (below);
  hidden again when Tab is let go.
- **The Tab list on Tab** (the owner, 2026-11-09, so that players can mute people in this mode, and
  2026-11-11: "you can see your teammates when you press tab", "without scores though"; before,
  from 2026-10-25, Tab never showed the list): the list as a plain match shows it, where a
  plain match shows it, alive or dead:
  - **No score:** names only, as the Settings' "Hide player scores" shows them (no score, kills,
    deaths or rank columns, no column headers, sorted by clan then name), whatever that setting
    says; the team names stay. The list carries no team score (that is the bar at the top of the
    screen, which stays hidden but for the match's time left).
  - **The row menu:** as in any match (`tab-cursor-friends.md`, `chat-mute.md`): Ctrl with Tab
    held shows the cursor (that Ctrl does not crouch; the mouse look and the buttons stop while the
    cursor is shown, as in any match), a right-click on a player's row opens its menu ("Add to
    friends", "Hide chat", "Show chat as <muted>", "Unmute chat"). Dead, the kits' cursor is there
    already. Tab let go closes the menu and hides the cursor.
  - **Its map:** the Tab map as in a plain match: the teammates' dots and the enemies spotted, the
    map names with Alt (`tab-map-names.md`), and the batteries the team has marked (the game's
    own marks: spotted, dropped by a teammate; `spotting.md`). A marked battery is never shown in
    the world (the player icons movie hides every object's marker while forced, as before).
  - **The quests' tasks** beside the list (a plain match's Tab shows them when quest progress
    is on) stay hidden.
- **The chat** (the owner, 2026-10-26: "should be seen when typing and tab should show history"):
  while the player types (the chat key): the chat window with its recent lines and the input, as
  in a plain match, hidden again when the message is sent or cancelled; while Tab is held (alive or
  dead): the chat window with its history held on (its last lines, as the chat keeps them);
  otherwise hidden, and a new message does not pop up.
- **Tab held while dead** (the owner, 2026-10-26: "pressing tab when dying should show kits"): the
  kits, as a plain match shows them on the death screen and before the start, to pick by a click
  or 1 to 3 (shown chosen as in a plain match), the teammates' names (the markers are always
  shown), the time left and the Tab list under the kits (as the root draws them); hidden again
  when Tab is let go.
  Keys 1 to 3 pick a kit with or without Tab. A death or a respawn while Tab is held switches
  between the kits and the alive player's view immediately.
- **Keys while Tab is held** go on as with Tab up (a plain match's Tab list keeps the game world's
  own keys, the kits' and the chat's, while it is up, and the player's go on; Blackout's list does
  not): the kits' 1 to 3, the replay's keys. Ctrl is the list cursor's (above), as in a plain match.
- **The player on Tab, as in every mode** (the owner, 2026-11-11: "no need to stop movements right
  now", and shooting "should be like in other modes, since map now closes the shooting view"):
  nothing of the player's input is filtered. Moving, shooting, the medicine and the artefacts'
  quick use, grenades and Use (an artefact search, an ammo refill) work with Tab held as in a
  plain match. Before, from 2026-10-25, Tab held blocked every act but Use, and the moves after
  200 ms; on 2026-11-11 the medicine and artefacts were let through first, then the whole filter
  went.
- **Kept:** the screen effects (pain edges, blood, grenade flash), the Esc menu, the kit screen's
  cursor; keys 1 to 3 pick a kit.
- **The hide-interface key (F9) does nothing**; a replay's controls still toggle with it.
- **Esc works as in any match** (the owner, 2026-10-25: "so people could leave"): the Esc menu is
  the main menu movie (its leave_match, settings and exit_to_os callbacks, game_options
  0x1FF5D0) and its cursor its own movie; the forced hiding touches the hud and the markers'
  movies only, so the countdown, being
  alive, dead or holding Tab change nothing of it. After leaving, the next match is set again by
  its own static info and reset (shown and free unless it is Blackout too).
- **Points count twice** (the owner, 2026-10-25: "everything should give twice as much match
  points"): the results screen's score and every line's silver, experience and reputation of a
  Blackout match are twice a plain match's; the counts shown (kills, help) and the player's
  statistics and quests are as played; the team's points and the win are the match's.
- **The end:** the lobby and its results screen as always.
- **Replays and late joiners** see the match as it was (no interface but the teammates' markers, the use prompt and the Tab view).
- **Not a simulation change:** what is drawn only; no `simulation_changes.tsv` row.

## How

- **Its own maps (content):** a mode of its own maps, as every mode is: each playable battery
  config once more under `gameplay/game_modes/blackout/`, with `mode/srp_variant` "blackout"
  and the name `st_srp_mode_blackout`, and a `maps_dict` row each (ids 219 to 248; the edit list
  `scripts/content-edit/blackout-mode-1.json`). The client loads one as the battery map it
  copies (the same rules and project). The maps that came later take theirs by the same rule in
  their own lists: School and Tarakanovsky Fort v0.21 9 and 10 (`v021d-school-fort-modes-1`),
  School v0.21 evening and rain 719–720 and Chemical Plant v0.21 day, evening and rain
  721–723 (`v021d-school-chemical-blackout-1`),
  School (v0.69) 547, Cologne (v0.69) 549 and Vostok Radar Station (v0.69) 551 (`v069d-school-cologne-modes-1`, after every list:
  its rows `add_entry` after the dictionary's last, so no other list's row count moves).
- **One mode a map (srp):** `maps::GameMode` is read from the config once
  (`GameMode::of_config`: the rules of `mode.mode` or a variant of srp's, `maps::VARIANTS`; an
  unknown variant, or one on other rules, stops the server). The lobby, the match server, the
  results and replays know a Blackout match by its map's id alone (`maps::MatchMap`). In the
  lobby its maps are mode 6 (`GameMode::lobby_number`) of the rooms' pool, cards and rows, and of
  `SRP_MATCH_MODES`; with that unset they are in the match pool as every playable map.
- **A new variant** of a mode's rules: a row of `maps::VARIANTS` (and its `GameMode`), and its
  configs by an edit list. New rules (a `mode.mode` of their own) still need the exe's support,
  as Research's did (patch 53).
- **Rewards (srp):** the match server's result carries `GameMode::Blackout`; the rewards' score
  and each line's pay are times `rewards::BLACKOUT_FACTOR` (2) before rounding; nothing in the match
  computes otherwise (the hud's score is hidden).
- **Static info:** tag 2 (one byte, 1) of srp's block after the squads, written for a Blackout
  map's options and only for them (`static_info::MatchOptions` carries the `MatchMap`; read back,
  the entry and the map's mode must agree); a late joiner's static info keeps it.
- **Exe, patch 65:** the Rust module `patches::blackout` (`client-patches/rust/patches/src/
  blackout.rs`, its hooks `blackout.toml`; `client_patch.md` 3.58, `rust_patches.md`), five
  `lohook`s at sites of its own (`sites_026g.tsv`), no other patch touched:
  - `static_info.options_read` (0x27B92D) and `replay.options_read` (0x1F0971), after the two
    calls of `match_options::deserialize` (the 0xE4's and a replay's chunk 1): srp's block is read
    from the reader's cursor (where the options end), the options keep the mark (+57870h) and the
    patch the match's flag;
  - `player_icons.update_start` (0x23AA10, each frame): the hud movie told
    `root.force_interface_hidden(flag)` and the player icons `root.force_interface_hidden(flag)`,
    each at a change of the movie (the game world's own) or of the state, and again at the next
    frame while a movie does not take it (Tab's state is not told: the markers do not depend on it);
  - `keyboard.tab_state` (0x25CD2C): Tab's state; in a Blackout match the key goes on as with Tab
    up (bl cleared: the game's Tab test at 0x25CD39 no longer sends it to the function's end, so
    patch 58's kit keys at 0x25CD41 get it); show_player_list (0x2384C0) is called before it with
    the byte the game stored (0x25CD34), so the hud's list flag (+0BAh), the list's rows' updates
    in update_ui (0x23B421) and patch 86's Ctrl cursor (`tab_cursor.rs`, no Blackout case since
    2026-11-09) are a plain match's;
  - `player_names.visibility` (0x1F2F10): while Tab is held, show all eligible teammate
    names as with Alt. Keep the native enemy/spectator decisions and earlier visibility checks;
    releasing Tab restores the native Alt/crosshair decision.
  - no input hook: since 2026-11-11 `input_builder.end` (0x2421B0) is patch 78's (the carry
    chord, then patch 85's pickup), which had run there through this patch's handler.
  - **Beside the other patches:** patch 63 (team damage, #370) reads srp's block at
    `match_options::deserialize`'s end (0x1F0F30), Research's markers (#367) wrap update_ui's call
    of update_player_icons (0x23B207), patch 62 (F9) keeps its reset (0x234AE8) and key: each owns
    another site, so they land beside Blackout unchanged (each site has one owner; none is a
    chain). The forced interface's F9 lock and its reset are the movies' (below).
- **The Tab list's feed:** nothing of patch 65. The rows: initialize_match's list and
  `list_update_player` (update_ui, while +0BAh is set). The map's objects: update_ui calls
  game_world_ui::update_minimap_objects (0x238530; `abi.tsv`) whenever the checksum of the hud
  state (+24h..+2D8h) changes, whatever the interface shows, and it gives `root.update_objects`
  each object's id, type and place, a marked lying battery as "artifact" (the batteries with no
  carrier whose team mask holds the player's team, `player_bots_behaviour.md`); the hud movie
  gives it to the corner minimap and the Tab map alike (`HUD.update_objects`). The players:
  update_minimap_players (0x239420). The world's battery markers are the player icons movie's
  (ids from 37), hidden while forced.
- **The hud movie:** `force_interface_hidden` hides the root as F9 does; what it keeps is
  `ForcedView`'s (`survarium/controls/ForcedView.as`: the parts by the forced state, Tab held and the
  chat typed in, `focus_chat`; the chat kept while typed in or on Tab, its history held on for Tab):
  the countdown
  (`pregameInfo`) and the use prompt with its progress (`contextInfo`, `root.set_context`: the game's
  only prompt, 0x23A560 the hint of what is in reach, 0x23A430 `st_using_progress_message` with the
  use's progress, both from 0x246F50 each frame) in a layer over it (`KeptLayer`: the layer takes no mouse, its parts do, so the
  kits are clicked there; the first build made the whole layer mouse-blind, the owner's
  2026-10-26 "I cannot switch between profiles"), placed as the root (and still placed by the hud's own
  layout there, `Layout.manage`: centred as in any match, at every resolution and interface
  scale, also when kept before the layout's first pass at the match's start); while forced, the
  game's Tab (`show_player_list`) moves the match's time left (the label `set_match_time` writes
  for the mode, `matchTime`), the Tab list (`player_list`, with its map and `PlayerRowMenu`;
  `namesOnly` while forced, `HUD.showScores`), who is talking in voice chat (`voiceSpeakers`, patch
  66: shown only on Tab while forced; the owner, 2026-11-11) and, alive, the ammo (`ammoInd`) and the quick-use
  slots or, while the game shows the kits (`show_profiles_selector`: the death screen, before the
  start), the kits (`_profilePanel`, over the list) into that layer and back (`keptOnTab`: what it
  kept is given back as it was). Forced, `hide_interface` (F9, patch 62; a match's reset) does
  nothing: the interface stays forced until the exe tells the movie otherwise (a match without
  Blackout: `force_interface_hidden(false)` at its first frame, which puts every kept part back).
- **The player icons' movie:** forced (`force_interface_hidden`), it hides the match's objects'
  icons (ids from 37, `HUDIconLayer.FIRST_OBJECT`: the game gives a player's icon his index and its
  objects' from 25h) and keeps the players' as in a plain match (the teammates'; an enemy's never,
  `HUDIconLayer.canShow` with the game's `set_enemy_icon_ids`); forced, `hide_interface` (F9, a
  match's reset) does nothing.
- **Checks in Ruffle:** `scripts/blackout-kits/check.sh <hud.swf> <player_icons.swf>`: the hud's kit
  panel and body doll in its `KeptLayer` (a kit key, a real click), the Tab list kept with either
  view where it was (the kits over it, names only, a right-click on a row opening its menu there,
  its map drawing a marked battery) and given back with Tab up, the use prompt kept there with its
  progress and given back when unforced, the player icons movie told each
  state: the teammate's marker shown, forced or not, the enemy's never, the object's not while
  forced (and F9 doing nothing while forced).
- **The lobby movie:** `GameMode.BLACKOUT`, its names; the create window ticks the modes the pool
  offers; a mode's colour on the vote card from one table.
- **With the interface levels** (`feat/interface-level`, its own patch 64): Blackout's telling the
  hud becomes the Disabled level once both are merged, its countdown and Tab view kept.
- **Not played yet** (the Tab list, 2026-11-09): the list's place and look over the hidden root at
  real resolutions and interface scales, the right-click through Scaleform on the kept list, a mute
  sent from a Blackout match, and the Tab map's marked batteries in a real match. Nor the player's
  input on Tab left as in every mode (2026-11-11).

## Open for the owner

- The name; the bands (parked, `feat/blackout-bands`).
- Saved room settings: a mode is in unless its maker left it out, so settings kept before Blackout
  have it ticked, as the defaults do; no schema step is needed.
- A game without patch 65 would show the interface: refuse it by revision before a
  release (`SRP_MIN_PATCH_REVISION`).
- Ships with its content patch: a game without `blackout-mode-1.json`'s maps_dict rows cannot
  load maps 219 to 248 ("Wrong map config"), and a server on game data without them offers no
  Blackout. Both are the same release.
