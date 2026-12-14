# Freeze Tag

The initial mode uses two teams and a best-of-nine match: first to five
round wins (the owner, 2026-11-21: "let's make it 5 rounds win"; it was
three). No artifact rescue in this version (owner, 2026-11-17).

- A lethal hit freezes the player where they were hit. Movement, weapons
  and interactions stop; the ordinary death teardown and ragdoll do not run.
- While frozen, the camera uses the existing pre-match orbit and mouse-wheel
  zoom around that body. Thaw restores the previous first/third-person mode.
- A living teammate within 2 metres (the owner, 2026-11-21: "closer a bit";
  it was 3), with a clear static-world ray between
  their bodies, thaws them after 4 seconds (the owner, 2026-11-22;
  it was 3). Extra teammates do not accelerate it. While nobody thaws him
  (the last one out of reach or sight, frozen or gone, or his place left),
  the progress falls at the rate it rises, down to 0, and a teammate back
  beside him thaws him from where it is (the owner, 2026-12-04: "when you
  get out of the unfreeze zone the progress shouldn't restart, it should
  start going down with the same speed"; it reset to 0). The fall is the
  record's progress, every step, so every game, a late joiner and a replay
  compute the same. The frozen player's bar shows it falling; a rescuer
  sees the bar only within reach, so not the fall.
- Thaw restores health in place and clears input. It preserves equipment
  and ammunition. Frozen teammates cannot thaw each other.
- A thaw is credited as a kill (the owner, 2026-11-21: "kill rn is fine"):
  every fighting teammate within reach of the body (2 m, clear sight: the
  thaw's own test) at the step it thaws counts score event 14, one each
  (`Actions::Play::thawers`; the patch's `World::credit_thaw`, in its kit's
  cell, the scoreboard told, at the rule's tick in every game alike). 14 is
  the silent kill's number, which 0.26g counts nowhere. It is not event 0:
  a record's kills must add up to its weapons' (patch 165, the world
  check), and the Tab list's K/D is the kd rule's, which a thaw leaves as
  it is. srp weighs it as a kill in mode 12 (`static_info::
  FREEZE_TAG_WEIGHTS`: the scoreboard's 10) and pays it as one, in the
  results' kills line (`rewards`: `SRP_KILL`); quests' kills are the kd
  rule's and do not count it.
- A frozen player thaws by himself 120 s after his freeze (`AUTO_THAW_MS`),
  a stop gap (the owner, 2026-11-22: "2 min unthaw is good for now as a stop
  gap"), unless the round ends first: the same thaw as a teammate's
  (`Actions::Play::thawed`, his glow and camera with it), crediting nobody.
  The clock runs only while his body is in the world (a place that left
  stays frozen), and a teammate's progress is apart from it. His prompt
  shows the time left ("Frozen (1:42)").
- The freezer's kill is his always (the owner, 2026-11-22: "credit for
  freezing is given always"): the kd rule counts it at the lethal hit, and
  no thaw, a teammate's or the auto-thaw, takes it back or changes it.
- A team's last one fighting, every teammate of his frozen and two of
  them at least, while a round is in play, is on the other team's minimap
  and Tab map (the owner, 2026-11-22: "last member is always shown on the
  map") from 15 s after his team was down to him, until a teammate of his is
  thawed or the round ends (the owner, 2026-11-26: "the last person should
  only be seen after 15 seconds, with a clear timer visible for everyone").
  So only in a team of three or more (its players in the rule state,
  fighting or frozen): nobody is shown by it in 1 v 1, 2 v 1 (either side)
  or 2 v 2 (the owner, 2026-11-22: "when 1vs1 we see each other on the
  map, bad", "2vs1 should also not show", and asked whether the
  two-player side's last one stays hidden too: "yes").
  - **The 15 s** count from the step his team was down to him, which the
    rule keeps (`FreezeTag::last_since`, version 4; the owner chose the exact
    count, 2026-11-26): the step a team goes from two fighting or more to one
    with two frozen at least. A teammate who leaves is no longer fighting
    (his place stays frozen), so his leave is that step; a frozen arrival
    that makes the second frozen teammate is that step too, so the whole
    15 s are always counted down. A thaw (he is no longer last), his freeze
    and the round's end clear it; the next time the team is down to one
    counts afresh. The same in every game, a late joiner's and a resynced
    one's too: it is in the world.
  - **A popup, for everyone** (both teams, a spectator and a replay
    following a player; the owner, 2026-11-26: "no need for it to be a timer,
    it should be a small popup for a few seconds"): when his team goes down to
    him, Freeze Tag's notice (`HUD.freeze_tag_reveal`; "The notices' place"
    below), "Last enemy revealed in 15 s" for the other team,
    "You are revealed in 15 s" for him and "Your last teammate is revealed in
    15 s" for his frozen teammates; the seconds left at that moment, rounded
    (a late joiner's or a resynced game's real number); no countdown after
    it. When he is revealed, "... revealed on the map". Each is fully shown
    for 4 s between the stock fades (0.5 s in, 0.5 s out); one told again
    while shown is refreshed (a full 4 s from then, no fade from nothing).
    Both sides down to one in the same frame: both lines. (#2671's first
    version counted down under the timer.)
  - **Its time is the hud's clock** (`ShortMessage`; the owner, 2026-11-27:
    "freeze messages like you are revealed disappear almost immediately",
    "the same is true for FFA end message (victory or loss)"). #2673's popup
    was the shared message (`set_parameterized_message`, contextInfo3) whose
    whole life was its clip's timeline: fade in, stop at frame 15, a timeout
    plays "hide", and frame 30's script takes the clip off the display list.
    The next message put it back and started it with `gotoAndPlay(0)`, a frame
    that does not exist; Scaleform 4.2's gotoAndPlay (0x760120) makes a
    number n the frame index n-1, so 0 is 0xFFFFFFFF, never the current
    frame, and always gets a goto (where its sprite's GotoFrame takes it is
    not read). Both reports are a match's second message or later in that
    clip: "revealed" after the count's popup, Free for All's verdict after its
    welcome. Ruffle shows them their whole time (frame 1), and patch 160 calls
    the hud once a frame with nothing that hides or replaces the message, so
    the cut is the game's alone. Now every short message (Freeze Tag's popup,
    and the shared one for every caller: welcomes, ends, Artifact Hunt's cues,
    the Onyx hint) stays on the display list held at frame 15 and fades by its
    alpha from the time it was told; no frame script runs again and no timeout
    ends it.
  - **The notices' place** (the owner, 2026-11-27: "last enemy revealed are a
    bit too low, the message should be high", "just like with batteries",
    "check it for other messages too"). The game's own notices all come
    through show_parametrized_message 0x2375C0, and every caller in the exe
    but one passes 21h, 14h: the text 33 large, its first line 20% down the
    screen, centred (the battery's in Protective device and Blackout,
    `st_on_spawn_victory_item`, `st_bring_item_to_base`,
    `st_on_enemy_theft_item`; a team match's end, the welcomes, the resupply,
    the Onyx hint; the odd one is `st_time_was_resynchronized` at 0x27C1DB, 66 large at 50%).
    The exe patches' (Free for All's welcome and verdict, Artifact Hunt's
    taken, delivered and results, Research's welcome) pass the same
    (`vostok::Movie::show_message`). Freeze Tag's notices take that place and
    size too, in a copy of the message of their own (`HUD.freezeNotice`): the
    reveal's popups (#2673's were 22 at 30%, under the mode notice) and the
    round's and the match's result ("Round won. Next round in 3 s.",
    "Victory — five rounds won."), which were the use widget's line; a result
    is held while its status lasts, its seconds following, and fades with the
    round's fade. The use widget keeps what is the player's own state, with
    its bar: frozen and the auto-thaw's time, thawing a teammate, the help
    line, the round's countdown beside the kits. The mode notice (under the
    timer) and Artifact Hunt's row (its waves, the restart, sudden death, "You
    carry the artifact") stay where they are: they are the mode's standing
    state, not an event. While both are shown, Freeze Tag's notice goes under
    the game's message (an Onyx hint over a reveal), and while the mode notice
    is shown, both go under it (at a match's start: Blackout's battery
    messages, a reveal); neither moves up while shown.
  - The game's own spotted-enemy path: `minimap.enemy_spotted`
    (update_minimap_players' test of an enemy's spotted time, 0x239505) lists
    his dot as a spotted enemy's, as Artifact Hunt's carrier and a replay's
    enemies, from the rule state and the match's time, the same in every
    game, nothing simulated. No marker over his head. His dot is a red mark
    on the Tab map at any distance and on the corner minimap within its
    circle ("The last fighter's mark" below): a listed enemy's own icon draws
    nothing.
- Freezing the entire opposing team awards one round. Simultaneous wipes
  award neither team a point and replay the round. A place that left stays
  frozen, so a team whose players all left counts as frozen.
- A team frozen whole while the other team has nobody (a 1 v 0 private
  room, or the other side all left) draws: no point, the round replayed, so
  a player alone farms nothing and still gets a new round (the owner,
  2026-11-22: alone in a room he stayed frozen, no round came). Nobody
  entered on either side: nothing ends.
- **A round's end and the next round,** the same in Artifact Hunt and Freeze Tag by one code
  (`artefact_hunt_rule::Restart`, the exe's `round_countdown::respawn_tick`; the owner,
  2026-11-23: "I expect the round to end exactly in the same manner in both"):
  1. 3 s (`time_before_new_round`): play goes on, nobody respawns; the hud counts them down.
  2. If that was the match point, the match ends here (the rule's end, which the match server
     takes as it is).
  3. 1 s: the screen fades; at its end every player, alive or dead, respawns at his team's spawns
     (a round start: a life of everyone), every Sponge cloud ended first (sponge.md).
  4. 5 s (`round_countdown_time`): everyone stands at his team's spawns, his input held: the match
     start's countdown (the warmup camera, patch 31's kits; a kit switch is a life).
  5. The next round.
  A player who enters in any of them spawns at his entry (freeze-tag.md, "No place out of the
  world"); before the fade's end, it respawns him with everyone.
- In Freeze Tag's 3 s the frozen stay frozen and held, everyone else moves on, shoots and uses
  his items (the owner, 2026-11-22: "when one team in freeze tag wins a round it shouldn't stop
  moving", "only frozen people do"); no thaw progresses and no auto-thaw clock runs. A drawn
  round restarts the same way, with no point. The match point is a fifth round win.
- The existing match time limit still applies. When it ends the match, in any phase, the team
  with more round wins wins it, even ones draw (the owner, 2026-11-26: "when the timer ends, the
  team with the most points wins"): `FreezeTag::leader`, which the game writes as the
  statistics' leader (`m_winner_team`, 2 when even) every step as every mode's rule keeps its
  leader, the hud shows as the match won, lost or drawn, and the match server takes as the
  match's winner (`Decoded::standing`). A team at five leads, so a match won is its win too.
- A player who enters while a round is in play (the rule's Playing: a late arrival, a player
  who comes back, in a place new to the match or not) spawns frozen at his team's points, for a
  teammate or the auto-thaw to thaw: the spawn's end (`courier.spawned`, 0x316EAB, after the new
  kit is inserted and its health reset) makes the body lethal, so the hold has it from its first
  input and tick and the rule's next step freezes it. On a team with nobody in it too, which
  then has entered with nobody fighting, so the other team wins the round (the owner,
  2026-11-26: as intended). Not before play (the rule is not stepped in the match start's
  countdown), nor in a round's 3 s, fade and countdown or after the match: an arrival then moves
  on as the others not frozen, and the round's respawns and the countdown's kit switches start
  as they are. "No place out of the world" below says why the entry itself always runs.
- The HUD reuses the stock TDM score bars (full at `WINS`, which the patch
  passes to `freeze_tag_score`; their native source, the hud state's team
  points +90h/+92h, which no Freeze Tag rule fills and nothing clears at a
  new match, the patch writes from the rule every frame, so the last match's
  score no longer shows: the owner, 2026-11-22, "freeze tag counter doesn't
  reset after prev game"), collection progress (its bar the progress
  of `THAW_MS`, which the patch passes to `freeze_tag_update`; a round's 3 s its line, the fade
  and the countdown Artifact Hunt's `RoundFade` and "Awaiting match start" with the time left)
  widget and blocked-hit UI sound. Its texts are `st_srp_hud_freeze_*`: the
  content compile gives the hud movie only `st_srp_hud_*` keys. A frozen player's name over his head
  keeps his name and is drawn ice blue (the owner, 2026-11-21: "his name
  should be of 'frozen' color, not just read frozen"), his arrow under it
  too, and a frozen teammate is ice blue on the minimap and the Tab map
  (the owner, 2026-11-22: "your teammates should be blue when frozen", "it
  should also be on map/mini map and game ui"); each gets its own colour
  back on thaw ("The frozen name" below). A rescuer sees progress only for a reachable frozen
  teammate. The frozen player's prompt is "Frozen" and the auto-thaw's time left
  ("Frozen (1:42)"), with the
  thaw's bar under it while a teammate thaws him, no percentage (the owner,
  2026-11-21: "just frozen text is fine"); the rescuer's sentence and bar as
  before. Freeze Tag's bar is 120 px long (`HUD.FREEZE_BAR_WIDTH`, about the
  native use's "Progress: 100%"), not its text's width: the native prompts
  keep theirs (the owner: "unthawing progress line is a bit too long").
- A frozen body glows: the Spring artefact's activation glow in ice blue,
  fainter (the owner, 2026-11-21: "effect can be anomalous artifact spring
  activation but of slightly different hue and less intense"), shrinking as a
  teammate thaws him ("The frozen glow" below).

The first authored map is Rudnya day, using its existing TDM project and
team spawns. `freeze-tag-1.json` makes its config and fills unused map-dictionary
slot 114. Its `ui.icon` is 4: the loading screen's mode icon is Freeze Tag's own
(the owner, 2026-11-21: "freeze tag has tdm icon"), the lobby movie's
`SrvGameModeIcons` frame 5 (`GameModeIconFreezeTag`: a snowflake in the frozen
name's ice blue on Artifact Hunt's round badge, frame 4), where it showed Team
Deathmatch's skull; the loading screen is the only place the lobby draws a
mode's icon. Mode 12 is separate from FFA variations 9–11 and from Artifact
Hunt's 13. Native rules are 93, 91, 94: time, respawn, and kill counters; no
TDM ticket rule. The options carry `SRPX`, tag 6 (4 is the wide map id, 5 the
faces), length 1, version 1, among the block's other entries. Both client and
server understand it.

Every other team map has it too (the owner, 2026-11-21: "make sure freeze tag
is playable on all non FFA-only maps"): each level and weather maps_dict gives
a battery, Team Deathmatch or Research config, 53 more, each config made as
Rudnya's from the map's own Team Deathmatch config (`freeze/<its name>`), maps
400-449 and 451-453 (`freeze-tag-maps-1.json`, made by `scripts/mode-maps/make.py`, which keeps each
map's id in `ids.tsv` beside it: a new map's is the next free one, an id never moves; the
list: `artefact_hunt.md` "Maps"). Free for All's maps alone (the STALKER maps)
have none. Training Camp has its own (maps_dict 450, `training-camp-teams-1.json`,
which `make.py` leaves to it), made the same way from its Team Deathmatch config,
on a project whose team spawns are Free for All's 47 points for both teams
(`stalker-ffa.md`, "Team Deathmatch and Freeze Tag at the Free for All points").

## State and native lifecycle

`srp-validate::world::freeze` owns the deterministic transition and codec.
The rule saves 201 bytes after the native respawn state: version (4), phase
(0 play, 1 the 3 s after a round, 2 the fade, 3 the countdown, 4 the match
over), two scores, the ended round (1 or 2 a team's, 3 a draw; the match's
winner once over), a time (u32: the restart part's deadline, the match's end;
0 in play), the round starts (u16: the fades' ends after the match's first, a
double wipe's replay too), each place's kit switches in a round's countdown
(u16 x20), then twenty seven-byte player records (waiting/fighting/frozen
with team, thaw time (u16), auto-thaw time left (u32, 1 ms to 120 s, a frozen
record's only)), then each team's down-to-one step (a tag, 0 none or 1, and
a u32 world time, 0 with none; the first team's first). The round starts and the kit switches are
`artefact_hunt_rule::Lives`, Artifact Hunt's own. The parser checks the
closed domains, roster extent (no record nor kit switch past the match's
places), phase/score agreement (a team at five only in its last round's 3 s
or over), the ended round against the records (unchanged from the round's
end to the fade's end; every record waiting in the countdown) and the round
starts against the rounds ended: every one ended (a win in the scores, or a
draw) was restarted but the one whose fade has not ended and the match's
last, so the draws they leave are not negative, and one at least in a
draw's restart. Against the world's time (the timelimit's, `rules::
freeze_tag_fault`): a restart part's deadline is after it by its whole
length at most, the match's end at it or before, a down-to-one step at it or
before. A down-to-one step is there exactly while its team is down to one.
Version 3 (191 bytes, no down-to-one steps) is read, with none: a team down to
one gets its step at the next step. A world's rule is found from the respawn
block's end (`FreezeTag::read_back`): version 3's length first (a version 4
rule's byte there is its round starts' high byte, never 3 in a match), then
version 4's; the game reads the version byte first and then the rest
(`freeze_tag::load_rule`). Version 2 (revision 71's 5 s pause and its
Restarting) is not read: its worlds are the rule before this one. Rollback and late join restore progress, round score and the
counts.

The match server pays lives by it: `MatchResult::round_starts` (the field
and its use in `rewards.rs` as Artifact Hunt's branch adds them) is the
last trusted world's count (`Game::round_starts`), and `autobuy::used`
counts each round start as a life of every player, so a match of restarts
charges the kits' reloads.

The three native hooks are declared in `sites_026g.tsv`:

- `2DAA60` (`freeze.player_tick`), `base_player::tick`: a frozen player's
  clock advances, the gun in hand's too (its `m_last_tick_time` +5A4h: its
  first tick after a thaw stepped the whole freeze at once, and the recoil's
  spring, 0x331A50, pinned the kick of a shot fired before the freeze at -1
  for seconds: the view moved by itself after a thaw, the owner 2026-11-22), but the deferred death callback and tick are skipped
  through the native `ret 4` at `2DAB69`. Lethal hits already set
  `pending_death` (+33Dh), which also prevents further damage in `hit_impl`.
- `2D86E0` (`carry.input`, patch 78's site, order 0 before its handler at 1):
  `set_input`'s entry. A held body's input leaves through the function's own
  `ret 8` at `2D8A0C` (exit `held`): nothing of the player changes, the
  native "nothing new". Patch 78's take and use never see it.
- `316826` (`respawn.tick`, order 0; Artifact Hunt's handler is 1), after
  the respawn tick's prologue and patch 31's kit-change jump, before the tick
  reads any place's time: Artifact Hunt's path
  (`round_countdown::respawn_tick`, with the rule as it stood before this
  step): in a round's countdown patch 31's kit switch where the player
  stands (`FreezeTag::kit_switched`, a life); the places
  `FreezeTag::voided` names lose their native time: every frozen or lethal
  body, whose death queued a respawn (the hud showed it as "respawn in 8
  seconds": the owner, 2026-11-22), so only a round's start spawns one; then
  `FreezeTag::spawning`: the 3 s and the fade hold a place due, the fade's
  end makes every place with a current player due at this step, and the
  tick's own `31697F..3169BE` takes each out and spawns it. A frozen body
  without a free point at that step is not tried again: the native 50 ms
  retry (`3169D8`) is voided with the other lethal bodies' times, so it stays
  where it is, frozen, and starts the new round frozen (a teammate or the
  auto-thaw thaws it); it takes a team with more players than free points at
  that step, which the mode's maps are not meant to have (the owner,
  2026-11-23: "it is fine since we don't support too little spawns"). No void or
  hold touches an entering place (`RespawnTick::void`, `hold_due`): its entry
  spawn runs in every phase. Then the rule's step. No synthetic deaths.

The typed `vostok::freeze` boundary uses generated fields and engine calls.
Thaw calls the same `damage_model::reset` (`2E5290`, EDI receiver, stack time,
`ret 4`) as native spawn at `2DAD32..39`, then clears pending death/actions
and requests animation selection. The line-of-sight test uses the existing
physics ray (group 24h, mask 2), chest to chest.

`tools/check freeze-native` exercises installed hooks and round scheduling
under Unicorn. Shared-rule tests cover the thaw, its fall with nobody thawing, wall/enemy refusal,
disconnects, draws, 3–0 and 3–2 finishes, codec rejection, rollback during
intermission and the schedule of each phase. Server tests cover map rules,
mode registration and the native rule envelope. `tools/check` also selects
the world corpus/drift and existing world-roundtrip checks.

The presentation hook after the simulation step borrows the native warmup
camera with `game_world::switch_to_warmup_camera` (`1F8190`). The existing
input handler, `process_warmup_mode`, camera view, collision and zoom limits
are reused. It restores `switch_to_player_camera` (`1F8200`) on thaw or match
end and clears pending input on both transitions. It owns no pregame,
spectator or replay camera, and retains only an identity and previous mode;
camera state does not enter the world format.

## No place out of the world

The crash of 2026-11-22 (revision 69, every game of the match at the same
step: the owner's Wine dump and a Windows player's report, the same stack):
place 7 left at 124 900 ms and came back into its place at 144 000 ms, in
the pause. The pause cancelled its entry spawn (`CancelAll`; in play
`CancelFrozen` did the same for a frozen place that came back), so the place
was in the match with its player out of the world. 0.26g never has that
across a saved world: an entry spawns at its entry's step, a death keeps its
body in the world. Every world load (`game_world_core::deserialize`) puts
every active place's current player into the world, one already there with
link 0 (0x2D2D51: `player::insert(0)`, +33Fh 1 only: no models, no player
effect +F540h, no tick lists; its time stays the loaded world's, 146 950
in the dump). The restart's native removal (vtable +24h with 1) then
removed a model not in the scene (`remove_model`'s `m_in_scene` assert) and
stopped the null effect: `game_effect_player::stop` read 0 at 0x2DE36D. The
respawn rule's leave handler (0x316BE0: time -1, then the current player out
with 1, unasked) reads it the same, with no load at all, if such a place
leaves again.

So an entry is never cancelled or held: the respawn tick both modes share
(`vostok::artefact_hunt::RespawnTick`, through `round_countdown::respawn_tick`)
leaves a place whose current player is out of the world
(`RespawnTick::entering`) to the native tick, which spawns it at its entry:
neither `hold_due` nor `void` touches it. Every game, every load and every leave then sees each
place of the match in the world, as the stock game does.

## The frozen name and the frozen glow

**The name.** The player icons movie (`flash/player_icons`, HUDMarker and
HUDIconLayer) draws a frozen place's name (the marker's `textField`) and his
arrow under it (the icon's parts named `renderer`, which the game's colour
paints) in `HUDMarker.FROZEN_COLOR`, ice blue, while the place's bit is set in
`root.freeze_tag_markers(mask)` (sent each frame by `freeze_tag::on_hud`, 0
when another mode follows). The marker keeps the colour the movie and the game
give the name and the arrow (its own, the team's by `render_name`'s `rgb` or
`set_player_color`) and puts it back exactly on thaw, the newest one if the game
set another while frozen; a name set while frozen stays blue (names are plain
text), and so does an arrow of another frame (`type`); a marker made while its
place is frozen is blue from the start. The native label is the game's, never
written over. An enemy's marker shows only in a replay (and as Artifact Hunt's
carrier): there a frozen enemy's name was already blue, and his arrow follows
his name.

**The hud.** `freeze_tag::on_hud` sends the same mask to the hud movie,
`root.freeze_tag_rows(mask)` (the name is the first use's; the exe is
unchanged), which the hud reads once into a `FrozenPlaces`
(`survarium.modes.FrozenPlaces`: the places and `COLOR`, the same ice blue as
the icons movie's; `freeze-names` checks they are equal) and gives the Tab list
and both maps; each asks it whether a place is frozen.

- The Tab list (the owner, 2026-11-22: "frozen players should also be colored
  blue when tabbing"): `PlayerList.frozen` draws the name of the row whose id is
  a frozen place in the blue, either team's; the row is drawn again from its
  data on thaw, so it has its own colour back.
- The minimap and the Tab map (the owner, 2026-11-22: "your teammates should be
  blue when frozen", "it should also be on map/mini map and game ui"): a frozen
  teammate's dot (`Minimap`, the players of `update_players` whose team is the
  local player's, himself excepted) has its glyph in the blue, as the squad's
  dots have theirs green (the upper of the frame's two parts named `renderer`,
  `MinimapObjectPlayer.frozen`), a squad mate's and a battery carrier's too (the
  carrier keeps his mark), and his name on the Tab map (Alt) in the blue; the
  glyph's own colour (white, the squad's green) comes back on thaw. An enemy's
  dot (shown only by the spotted rules) is as it is. A Tab map held (the list
  closed) draws it with its next update when it shows again.

The hud clears the mask at a new match (`reset`, which also drops the last
match's players from the maps) and another mode (`set_game_type`).
`tools/check freeze-names` (`scripts/freeze-tag-hud`) checks both movies in
Ruffle at 1920x1080 and 1280x720.

Not blue: the kill feed, the voice chat's speakers and the chat. Each line of
them is an event or a message with a name and a side from the exe, no place
(`on_player_killed` 0x237C70; `srp_voice_talking`): a frozen state there would
need the exe to send the place, or names matched to the Tab list's rows, and
the kill feed's victim is the one just frozen anyway.

**The last fighter's mark.** The owner (2026-11-26), over many live matches:
some players saw the enemy team's last fighter on the map and others did not;
"only the UI map when tabbing doesn't have a red mark". The cause: the exe lists
him (update_minimap_players 0x239420: in the world +33Fh, alive +33Ch, another
team, then `minimap.enemy_spotted` 0x239505, whose hook `freeze_tag::on_enemy`
takes the shown exit 0x23951B; his position from +118h's vtable +28h), and the
hud makes his dot (`PlayerRed`) on both maps, but `PlayerRed` draws nothing:
its symbol (sprite 6) has twelve frames and nothing placed in any, in the stock
0.26g hud (resources.db) as in patch 22's, where `PlayerBlue` (sprite 52) has its
glyph in each. The game's developers shipped it so; no Skhid change emptied it
and no note of the owner's asks for it. So no listed enemy, spotted or not, had
a dot on either map; a player saw where he was only by his red name on the Tab
map, with Alt held or "Names on map" on (`PlayerRed.nameColor`, patches 82 and
83). Nothing else hides him: the listing tests only the place in the world and
alive, his team and the hook (no team count of the exe's own, no phase test),
and the rule's count is the rule state's (fighting or frozen; a place that left
stays frozen, so it counts), in play only. The Tab map (`MineMinimapTab`, sprite
478) has no mask: a dot shows at any distance. The corner minimap (`SrvMinimap`,
sprite 899) clips its map and players to a circle (its `minimap` sprite 896's
mask at depth 1); only objectives (`MinimapObjectBasix`) are pinned to its edge
at 105 px (`Minimap.update_objects`).

- `freeze_tag::on_hud` finds each frame of a Freeze Tag match the places
  revealed at the match's time (`FreezeTag::revealed`: 15 s after the step his
  team was down to him) and keeps them for that frame's listing (on_enemy);
  from the viewer's entry on, with the other calls, it tells the hud
  `root.freeze_tag_revealed(mask)` (bit n: place n, both teams', whoever is
  viewed), which the hud reads into a `RevealedPlaces`, and the countdown,
  `root.freeze_tag_reveal(own, ownLeft, enemy, enemyLeft)` (whose: 1 the
  viewer, 2 his last teammate, 3 the enemy's last one; the ms left, 0
  revealed, sent 3 s after that), from which `RevealNotice` makes the popups:
  one when a side starts counting or is revealed (its phase changes), none in
  the frames between; a new match and another mode forget the sides.
- `HUD.showRevealed` gives the places to the Tab map, and to the corner
  minimap while `HUD.REVEALED_ON_MINIMAP` (the owner, 2026-11-26: "minimap can
  show too"; the one switch, false for the Tab map alone). `Minimap` marks the
  dot of a listed enemy (another team than the local player's) whose place is
  in it: `MinimapObjectPlayer.revealed`, a `RevealedMark` under it, a red dot
  (0xFF0000, the game's enemy red) 12 px across with a dark edge; his name
  (Alt) over it, red. On the corner minimap it shows within the circle and is
  clipped beyond it, as every dot there. A teammate's place in the mask is never
  marked, a spotted enemy keeps his empty icon, the mark goes at mask 0 (a thaw,
  the round's end), another mode and a new match. A Tab map held marks him when
  it shows again.
- Checks: `cargo:srp-validate` (the step's transitions: down to one, the 15 s,
  a thaw, his freeze and the round's end, a leave, a frozen arrival; the
  version 4 bytes and version 3's read). `freeze-native` (Unicorn): the step
  saved in the world (and loaded again), every viewer's reveal told (him, a
  frozen teammate, the other team), no listing at 0x239505 and no mask before
  15 s, both from 15 s, the notice's 3 s, a thaw ending it, a team of two never.
  `freeze-names` (Ruffle, both sizes): his dot listed draws nothing until
  revealed; revealed, a red mark at least 8 px on the screen and red there on
  the Tab map far from the local player and near him, on the corner minimap
  (red near him); a teammate's bit and a listed enemy not revealed unmarked;
  his name over the mark; revealed while the Tab list is closed, marked when
  it shows; none after mask 0, in another mode and a new match; in every
  language the mode notice under the timer and the reveal's popups: one with
  the seconds then, rounded (a late join's 7), unchanged by the next frames'
  times, both sides' lines at once, "revealed" for the side revealed, the
  sides forgotten in another mode and a new match; and a timeline at the
  exe's cadence (on_hud's five calls every 40 ms): the count's popup, then
  the revealed one (told again at 8 s), and the shared message's welcome
  then Free for All's verdict (its second message), each fully shown between
  its fades, the refresh with no dip, each gone after its fade, the shared
  clip never off the display list, the reveal's popup and the shared message
  never over one another; then, at 1920x1080, 1280x720 and 2560x1440, the
  battery's message and Freeze Tag's notices (the reveal, the reveal with the
  mode notice, the round's result, the match's, a reveal under an Onyx hint):
  the same top and size as the battery's, on the screen, clear of the timer
  and score bar, the kill feed and the mode notice, each shot
  (freeze-<notice>-<size>.png).

**The mode notice.** A Freeze Tag match shows how the mode works under the
match timer, as Blackout's (`ModeNotice`, `mode_introductions.md` "HUD notice
follow-up"): through the countdown and 10 s after play starts, 10 s from
readiness for a late joiner, begun by `set_game_type(12)` at every match start
(Blackout's unforce no longer resets another mode's notice: `ModeNotice.cancel`).
Only in each account's first three Freeze Tag matches, never in a replay (exe patch 214,
`mode_introductions.md` "Each account's first three matches of a mode").
Its text, `st_srp_hud_freeze_start` in the twelve dictionaries, English:

> Freeze Tag
> A lethal hit freezes. Freeze the whole enemy team to win the round.
> Stand within 2 m of a frozen teammate for 4 s to thaw them; alone, they thaw after 2 min.
> First team to 5 round wins takes the match; at the time limit, the team ahead wins.

**The frozen glow.** `fx/artifacts/human_frozen` (content pack
`freeze-tag-glow`, `scripts/freeze-tag-glow/make_pack.py`): the stock Spring
glow `fx/artifacts/human_spring` with its three blue materials drawn with ice
copies (`fx/artifacts/<name>_ice`, constant_emissive (0.62, 0.88, 1.0) x
0.6), every emitter's rate and maximum x0.6 and its point light ice blue at
half its intensity: the owner's pick of the previews' variants ("a is good",
2026-11-21). Spring's own files are unchanged.

It covers the whole body (the owner, 2026-11-23: "just make the glow cover the
whole body, not just legs"). Almost every emitter of the Spring glow is
body-shaped (an animated domain: points on chosen bones), and the engine takes
those bones from the skeleton the play is given. The first build played it with
two empty attachments, so every such emitter started at the matrix's origin and
the glow was a small light at the feet. It is now played as the effects'
presenter plays a living player's Spring glow (`particle_game_effect_presenter::
play_effect` 0x2AC290): with the frozen player's hit model (+498h, the
`collision::animated_object`) and his model (+F290h, the
`render::skeleton_model_instance` that `particle_engine::get_bone_matrix` reads)
as `scene_renderer::play_particle_system`'s (0x22660) last two arguments (the
0.21d PDB's signature). The play holds them, and a later move changes only the
matrix, so each place's glow remembers the player object it was played on and is
played again on another one (`GLOWING`). `tools/check freeze-native` checks the
play's attachments, the move and the removal.

The thaw shrinks it (the owner: "would be nice if the glow was reducing as the
player was unfrozen", "so others could deem the freeze state by look"; of the
first build's four strengths swapped a quarter at a time: "it just disappears a
few times without becoming smaller"). One system plays; every frame its
instance's matrix is the body's with its axes scaled by 1 - 0.85 x progress /
the thaw time (`THAW_MS`, 4 s) about a point 0.9 m over the feet, so 15 % at
the thaw, and growing back as the progress falls. Swapping systems blinked: `remove_particle_system_instance`
(0x229D0) drops an instance's particles at once and the next starts empty.
What a scaled matrix does (0.10b source, `particle_emitter_instance`,
`v_particle_sprite`/`particle_vertex_input.h`; 0.26g forwards the matrix
unchanged, `update_particle_system_instance` 0x22B30): an emitter in the
instance's space (all of this glow's but `distortion`) places every particle,
spawned and alive, through the matrix each frame, so the cloud's spread and
motion scale at once; a world-space emitter (`distortion`) takes it only at a
particle's birth. A sprite's size is added after the matrix (view-aligned,
`input.size`), so the sprites keep their size, and the point light keeps its
intensity: the glow gathers to the body's middle rather than dims. On his
bones, a particle is born on the body at whatever the scale; whether the cloud
still gathers to the middle through the thaw is to be seen in a match. The
pack's `human_frozen_70`, `_40` and `_15` and their materials are no longer
played (to drop from the pack in its next version).

Each game draws it for itself, never in the simulation: an effect added to a
body's simulated effect list at the first tick after a game loaded it enters
each game's world at another tick (Artifact Hunt's carrier glow desynced so,
2026-11-21). After the simulation's move (`game_world.after_move`, the
frame hook, order 6) the game plays, moves (`update_particle_system_instance`
0x22B30, on the body's simulated transform, scaled as above) and stops one instance a place in
the world's scene, from the world's rule state: every frozen body of a match in
play, at its progress's size, so every game, a rollback and a late join
show the same. It stops at the thaw, the round's restart and the match's end. The match's
end (`game_world.finish`, on_finish_match 0x1F96F0, before its unload) and its scene left
(`game_world.deactivate`, order 4) take every instance this game played out of the scene, through
the scene renderer alone (the unload clears the world's match pointer, 0x1F8B64, before the
switch to the lobby), and close the glow until a Freeze Tag match's options open it again: so no
body of a match is stopped or moved in the next one's scene, a scene missing at the exit too.
Each of the 20 places has an instance of
its own (a scene plays an instance once): 20 systems in one query at the
first frame of a Freeze Tag match. The frozen player's camera is the orbit
around his own body, so he sees the same particles; there is no first-person
twin.

## With Artifact Hunt

The owner: Freeze Tag "will be similar to artihunt with
respawns". Artifact Hunt (mode 13, patch 171, `artefact_hunt.md`
"Respawns") also respawns everyone, the living too, at a round's start
through the same tick, and holds respawns while a round ends. The two share
two sites, each handler acting only in its own mode (Freeze Tag's from the
options' tag 6, Artifact Hunt's from its rule of the world):

- `respawn.tick` (0x316826): one row (named for the respawn rule, not for
  one mode; it was `freeze.rule_tick`), Freeze Tag's handler order 0,
  Artifact Hunt's order 1.
- `carry.input` (0x2D86E0) with its exit `held@0x2D8A0C`: Freeze Tag's
  handler order 0, patch 78's order 1 (which asks Artifact Hunt first).

Taken from Artifact Hunt, and why:

- **Held, then everyone due at once** (Artifact Hunt's `Spawning`): what falls due in a round's
  3 s and its fade is held, the fade's end makes every present place due at the step, the native
  tick removing and spawning them; a frozen or lethal body's own native time is void in every phase
  (`FreezeTag::voided`), so no respawn countdown shows for it. Neither holds an entry ("No place
  out of the world").
- **The input at set_input's entry.** Freeze Tag dropped a held body's input
  at 0x2D86EE, after patch 78's handler at the entry, which still took an
  artefact (from the ground or a teammate's kit) on a frozen player's Use.
  At the entry, before patch 78, with Artifact Hunt's `held` exit, nothing
  of a held input is applied; the separate `freeze.input` site is gone.
- **A round's end and start** (since 2026-11-23, the owner: "is this exactly the same code that
  runs for arthunt?", "consistency is paramount"): Artifact Hunt's restart, one machine
  (`artefact_hunt_rule::Restart`: its parts, its transition, what it says of the spawns, the
  input hold and the round's countdown; `Lives`: the round starts and the countdown's kit
  switches) and one exe path (`round_countdown::respawn_tick` over `RespawnTick`'s
  `switch_kit`, `void`, `hold_due`, `everyone_now`; `round_countdown::set` for the core's
  time state 4, which the client time rule's camera test reads as the match start's countdown:
  everyone's warmup camera, whose input holds, and patch 31's kits). Freeze Tag keeps what is its
  own: what decides a round, the frozen (held, their native respawns void), the thaw.

Freeze Tag's own pause before it (5 s in which only the frozen saw the countdown, then the
restart at once, the round waiting for every spawn; the final win ending the match at once and
the server 2 s after it) is gone: the 3 s, the fade and the countdown are Artifact Hunt's for
everyone, and the match ends at its rule's end as Artifact Hunt's. A frozen body that gets no
free spawn point at the round start is not tried again: it starts the new round frozen where it
was (above, `respawn.tick`).

## Validation

`tools/check freeze-native` (Unicorn), for the match lifecycle (#2627): the glow of two frozen
bodies taken out of the scene once at the match's end and at its scene left with the core
detached, none with no scene, and the next Freeze Tag match's scene given no stop or move of the
last one's bodies, its first freeze a fresh play; an arrival in a round in play (a place new to
the match) held at once, frozen at the next step and thawed by a teammate, an arrival on an empty
team frozen and the other team's round; a spawn before play, in a countdown, in the 3 s after a
round, after the match and in another mode left as it is; the time limit's win, loss and draw on
the hud and the statistics' leader by round wins. Not played in a game.

Played by the owner in three local tests on 2026-11-21 (three windows,
Rudnya day; the matches record into the world corpus):

- Test 1: the hud showed raw keys (`#st_freeze_*`: the hud movie gets only
  `st_srp_hud_*`), the thaw reach was too far (3 m, now 2), the glow blinked
  out in steps (now one system, shrinking), three wins were too few (now
  five), and a third win did not end the match (the server took the
  standing through the batteries' plausibility test; now its own arm).
- Test 2: the TDM icon on the loading screen (now its own), the thaw bar the
  sentence's width (now 120 px), the frozen player's text (now "Frozen");
  the pause was a frozen wait (now the match start's countdown, with the
  kits); a thaw now counts as a kill.
- Test 3: "respawn in 8 seconds" counted in the pause and after the final
  win (the last freeze's death respawn; now every time is cancelled there),
  and the end came 3 s after the final win (then 2 s; since 2026-11-23 the
  rule's own end, "With Artifact Hunt" above).

Open:

- The last one fighting sometimes not on the other team's map, his body seen (the owner, 2026-11-26):
  not explained yet. The sync log (`SKHID_SYNC_LOG=on`, patch 210, sync-log.md "The last one fighting
  on the map") writes, once a second, whether the minimap tested and listed him; one match of an
  affected player with it says which step drops him.
- A frozen player who leaves and comes back, and one who enters in the
  pause: not played yet with the entry fix ("No place out of the world").
- A late joiner's lives count the match's round starts, those before he
  came in too (the result has the match's count, not his), as in Artifact
  Hunt: his ceiling counts lives he did not have (what he is charged is
  still what his stacks lost, under it).
- Auto-thaw after 2 minutes, a stop gap (the owner, 2026-11-22). Planned
  instead: when a team is down to its last unfrozen player, a 1-minute
  timer starts (not in 1 v 1 or 2 v 1); its outcome still to design.

### 2026-11-21, after the merge of main and the alignment

`tools/check` on the branch (51 checks selected): pass for freeze-native
(every case above, the pause's hold and the post-match hold included; the
ordinary match's input through patch 78's chained handler), the client
crate's tests (465) and Clippy, cargo:srp-validate, survarium, session,
match-server, lobby-server, web-server and the rest, the quick content
build (`freeze-tag-1.json`: 2 files edited, the config new, the dictionary
changed), localization, world-drift and every other exe check but those
below. The failures are main's, the same on other branches the same day:

- world-check: 48,148 of 49,508 worlds pass, 1,360 refused (object fields,
  FFA respawn-point counts), the counts of main's; no world of mode 12 yet;
- ffa-native: the world-roundtrip cases pass (fresh A, fresh B, resync), its
  coverage audit names four unlisted codec sites (`252B48`, `2AC8A6`,
  `310224`, `33A51B`; #2337);
- cargo:srp: the Player vs Bots end-to-end test's status rows (17, not 25;
  #2335);
- vostok-layout (day 2's existing object; #2338), vostok-anomalies (the
  Vostok modes edit; #2339), stalker-maps (cargo outside the dev shell;
  #2336), v021d-weather (breakable-lamps-1 over a 0.21 evening project),
  localization-harness (Calibri has no ∞).

The round starts (69 bytes, the pay of lives) ran the same set again: the
same passes and the same failures of main's, and the new tests pass
(srp-validate's count and its domain, session's lives, survarium's decode,
freeze-native's restart, rollback and replay counts).

### 2026-11-17

The shared rule/codec tests, installed native hooks, generated engine ABI,
client tests and Clippy passed. The manifest content build and stock HUD/lobby
Ruffle regression checks passed. Game/server validator comparison agreed on
all 5,775 sampled worlds and their mutated copies (20 batches).
The camera checks execute the native warmup/player switches, preserve
orbit across frames, clear input at transitions, restore on thaw/match end,
re-enter after rollback, and reuse the existing seven native zoom/pitch-limit
cases. They also cover a late join already in orbit and third-person restore.

The broader checks were not clean then: the badge-price assertion,
player-comment migration (`shop_owned` missing), PvB map-count assertion
and infinity-glyph localization check failed. The full corpus check
accepted 45,697 of 46,578 worlds and refused 881 for object fields or FFA
spawn-point counts; it left 2,386 unchecked. These rules were not relaxed.
The Vostok content-preservation assertion failed for an existing day-2
object. The world-roundtrip cases themselves passed, but its coverage audit
reported three unlisted weapon codec sites (`252B48`, `310224`, `33A51B`).

An uninstalled local test build of that date is in this worktree's
`private/freeze-tag/` (base a08445576, content `patch_64`): stale since the
merge of main on 2026-11-21. A local match needs a new build.

## Thaw after rollback (December 2, 2026)

In match `0x1c3e7172` place 5's frozen animation was byte-identical in the
294650 and 299650 ms uploads. At 299650 the rescue had accumulated 3450 of
4000 ms. By 300250 both exact captures had place 5 fighting. Across the two
worlds only that player's animation and the four bytes of horizontal speed
differed (1.2848529 vs 2.463458). Four clients were resynced from that tick.

The held tick skips the animation. Snapshot capture (0x395A90) expresses the
tree's clocks relative to its actual time. Restore (0x395B50, called at
0x2DB7EE) anchors the same pose to the loaded player's time. A client that
loaded during the freeze therefore had a newer animation clock than one that
played straight through. On the first tick after thaw they could advance a
different amount from the same pose.

At thaw the client moves the tree's clock and its nodes' clocks to the thaw
time using the native operation in `skip_time_if_needed` (0x3916B9..0x3916D2).
It preserves pose, event offsets and transitions without evaluating an elapsed
freeze as movement. The headless `freeze-native` check exercises the thaw
hook with two equivalent frozen poses at different clock origins and checks
the resulting tree and active event times.

Offscreen playback used the match's 299650 ms upload and recorded inputs.
A read-only trace of player 5 in otherwise identical builds showed the rescue
completed at 300200. With inputs on time, both builds produced the majority
world's speed `0x3fa4760f` at 300250. Presenting player 4's 300200 input at
300330 made the native client roll back across the thaw. The old build then
produced `0x401da94c`, exactly the divergent live world's speed. The fixed
build kept `0x3fa4760f`. Rewinding from 300050 and 299850 gave two more
speeds on the old build and the same majority value each time on the fix.
The injected delivery time exercises the receiver's rollback. In the actual
recording, the server saw the first acknowledgment of player 4's 300200 input
at 300273 from the majority representative and at 300330 from the divergent
representative. The exact time their games applied the input is unknown.

Earlier in this match, player 3 thawed at 112100 and the server resynced
that player from 112200. Playing the 109600 upload and rolling back across
this thaw also changed the old client's speed at 112200 (from `0x3eeadeaf`
to `0x3e6844ac`). The patched client retained `0x3eeadeaf`. No pair of
live worlds was captured at 112200 to compare with these values.

The recording's clock-start note puts the two compared clients' acknowledgments
of the 300250 input 72 and 186 ms after its timestamp. The earlier estimate
used scheduled roster changes and was 318 ms high. At 231550 a separate split
affected player 10. Its saved world still held player 6's previous input
rotation (40522 at 231500, 0 at 231550). All eight copies carrying both
players' changed aim went unacknowledged. The server observed player 10
acknowledging sequence 112 throughout the rollback window. Its first
advancing acknowledgment arrived 1024 ms after the input timestamp. At
302800 player 10 had a similar gap. The first acknowledgment of any copy of
player 9's input arrived at 303884, 1084 ms after its timestamp. That tick
has no pair of live worlds to identify which input first differed.
