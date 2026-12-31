# Rooms

The rules the code and the tests follow, the owner's of 2026-10-16 to 10-19. Code: the wire
`survarium::v026g::lobby::rooms`, the model `session::v026g::rooms`, the lobby
`lobby-server/src/v026g/rooms.rs`, the movie's window `flash/lobby_menu/src/survarium/rooms` (`RoomsWindow`
and its views `RoomsList`, `RoomsCreate`, `RoomsRoom`; `RoomsWire`, `RoomsText`, `RoomsLook`) and its
parts in the game's classes (`TopMenu`'s tab, `StatusPanel`'s Play, `LobbyMenu`'s Esc and results,
`BottomPanel`, `PlayerRanking`) ([lobby-source.md](lobby-source.md)). Contract: `lobby.md` §2.16.3.

- **Only way to PvP:** every PvP match is a room's. The old queue, its level search, the
  Matches tab and its JOIN, the skewed map draw and PvP server bots are gone. Play vs Bots
  and clan-team matches stay (clan matches: a uniform random map, no bots).
- **Public rooms** (2026-12-13). With PvB enabled, ready maps and capacity
  for eight per side, the lobby keeps Level 6, Level 10 and Level 15 open
  alongside FFA-only. The level is the maximum equipment level for entry.
  These four rooms survive an empty roster. Servers without bot support keep
  the on-demand PvP rooms at caps 10 and 15.
  - PLAY picks the eligible room with the most human members and room for
    the party. Ties favor the lower cap, then the lower room key. A squad
    uses its higher gear level. Bots never increase a room's priority.
  - If PLAY would enter an empty room, a saved loadout can unlock another
    option. The popup shows the busiest alternative's cap and human count.
    The player can enter the empty room with current gear, switch and enter,
    or switch and queue if the alternative is full. Without a suitable saved
    preset the same prompt offers a return to the lobby to change gear. A commander's switch must
    also leave the room accessible to their squadmate. See [presets](presets.md).
  - When all compatible rooms are full, PLAY uses the shortest queue in the
    party's own bracket and keeps its place on a repeated press.
  - Three ready players waiting across that bracket's queues open another room
    (owner 2026-11-14: a public room's Queue counts as Play does);
    up to 16 transfer together, oldest first. This repeats with demand: no fixed
    three-plus-one limit. The rooms table's `rooms_most` still applies;
    at that limit, or if creation fails, everyone keeps waiting.
  - Only Play's waiters are routed again on a changed loadout. Disconnected games, restarted games not yet told their queue, and unplayable
    loadouts do not count. A changed equipment bracket is routed again.
  - An overflow room disappears when its last member and waiter leave.
- **The lobby's own room, "FFA-only"** (the owner's of 2026-12-01: "one always open room on
  lvl 15 which is just ffa everywhere", "it should be named FFA-only and should be join
  only"; `Host::Lobby`, `Rooms::stand`, the lobby's `room_stand`):
  - One, always there: made at the lobby's first tick with nobody in it, and it stays when
    its last member leaves and when its last waiter does; its chat goes with its members (who
    comes into it empty reads none of theirs). Its name in the list is "FFA-only" (a player's room has its
    maker's), the same in every language.
  - Open, no PIN, max level 15 (`level_most`); otherwise as a room Play makes: 8 v 8 places
    (16 players), from 2 players, the 15 s vote and the 30 s wait, paid as any open room.
  - Its pool is the match pool's Free for All maps alone, every map and weather. Its vote has 8
    cards, every free-for-all version once (the owner's of 2026-12-08: "can we make the FFA room
    give 8 options for map voting", "so all FFA modes are always there"), in the wiki's order
    (its Modes page, `twist::versions_in_order`: plain, Arms Race, Catch the Battery, Racket,
    Roulette, Pistols, Saloon, Saloon (Winchester)), each on a map of the pool that plays it
    (Station Racket alone, Catch the Battery and Arms Race only
    where the map has its own), drawn map first, then weather, no map on two cards
    (`twist::deal_each`). A version no map of the pool plays has no card. This
    room shares the two-row layout with normal public rooms.
  - Join and Queue are available from the list. PLAY excludes FFA-only.
    Its waiters remain in its own queue and do not open overflow rooms.
  - No "Switch: max 10" out of it (that is from one public room to another).
  - A maintenance near: disbanded with the other rooms (after its match, if one is played);
    it is made again by the restart, or at once if the maintenance does not come.
  - No Free for All map in the match pool (`SRP_MATCH_MODES`, `SRP_MATCH_MAPS`): no such room.
  - It counts as one of the rooms (`rooms_most`, the site's room count), and leaving it
    frees no room's place: with the most rooms there, its only member makes no other.
- **Public bot and PvP ballots** (`Host::Level` and `Host::Overflow`)
  - Each vote draws up to four bot maps with ready files, of every mode in the bots' table
    (`session::v026g::pvb::BOT_PLAYS`; a Free for All card draws its version after its map),
    followed by up to four maps for humans from the whole pool. The row
    of the chosen card (`session::v026g::rooms::Row`) determines whether bots play.
    Each eligible map and weather may appear on both rows of one ballot, once
    per row. A map whose bot files are unavailable remains eligible for PvP.
    Each row puts Protective Device first, then Team Deathmatch, Blackout
    and Faction Wars when drawn. Other modes follow in a fixed order.
    The server orders the cards after drawing the maps and before counting
    votes. The FFA-only room keeps its own order.
    The top row has “PvP” labels. The lower row has gold “With bots” labels. A short pool
    leaves gaps in its own row. The next ballot uses the same split.
    Each [Faction Wars](faction-wars.md#the-draw) card shows the two
    participating factions' emblems in team order. They stay on that card
    until the ballot ends. The card index sent when voting stays the same.
  - A player or lone squad must vote for bots. An empty vote, a human lead
    or a tie across both rows waits for opponents. Choosing bots starts a
    5 s countdown, however the player came in (the owner's of 2026-12-14:
    "if you are alone in a room and vote for a bot map countdown should be
    5 seconds, not 60"; `LONE_COUNTDOWN`). Another player coming during it
    starts the room's full countdown from then; the room down to one
    player or squad again has 5 s left at the most. Losing the required
    opposition stops the countdown without clearing any votes. With
    opponents, all cards can win.
  - A PvP win requires two opposing players and pays normal rewards. A bot
    win uses the PvB match limits and rewards even if humans fill all
    the starting places.
  - After an AFK kick the player can join an existing room again, from the
    list or through Play (#4222). Join match and the automatic countdown
    take a fresh place if the round admits late arrivals. The PvB cooldown
    applies only to starting solo PvB and creating a new bot room.
  - Play fills the level rooms where the server's bots may play a public
    round (online, Player vs Bots on, a match at once, their size a side, a map of
    the pool whose bots' files are ready), else the brackets: never by which
    rooms are there. The room tick alone makes the permanent rooms.
  - A bot round is 8 v 8 from its start to its end: the size a room with bots
    starts with in the create window (`pvb/default_size`, the one source of
    both). Bots fill each side to it, and each newcomer takes one bot's place:
    four in a match at most, the 20 places it has less the 16 it starts with. A
    human who leaves is replaced by a bot again ("With bots", below), and a new
    bot's place is one of the 20. A squad's second goes beside the first, in a
    bot's place if their side has no other. Until 2026-12-23 a round started 5 v 5 and grew to
    8 v 8, for ten newcomers; so few come that full teams from the start are
    worth more (more than 5 people in 49 of 2,321 bot matches of 14 days).
    A joining player gets a fresh roster index. The server waits
    until the newcomer has caught up and a bot can leave safely. It keeps
    objective carriers and living bots that cannot respawn.
  - A card where every player is alone (a free-for-all of any version) has no
    sides to fill: bots fill the match to Free for All's own size, players in
    all (`pvb/ffa_default_size`), in every room with bots, whatever the room's size a
    side (`Room::bot_fill`). Members past it play too, with no bot. For each human
    who comes a bot leaves: the lowest by the mode's own count, never the
    leader or the objective's holder (`late_join/retire.rs`); with none free
    to leave, the human plays beside them (a bot leaves later, once one may,
    while `SRP_BOT_REFILL_S` is on). Once the leader has two thirds of
    the goal nobody comes in any more (reason 9, "Late joins"). The window
    and the list count such a match's players in all ("10 players").
  - A round has 20 roster indices including departed players, retired bots,
    new bots' places (dropped ones too) and failed reservations. Once used, an
    index stays used through the end of the map; only the bot that had it comes
    back to it. Further arrivals queue for the next vote. The room list
    appends the number of bots and the queue flag to mixed rows. The room
    header appends the bot count and the number of bot cards. Member
    indices still refer to humans.
- **Making one:** players may create private rooms only, with a 4-digit PIN (required
  for a room of players alone, optional with bots: "With bots", below) and a chosen map/mode pool. No team-size, minimum, max-level or countdown
  controls. The server refuses a public CREATE request (code 16), including from
  older movies, without changing the player's current room or queue.
  - **The window** (New room; since 2026-12-23, `RoomsCreate.as`), from top to bottom on the left:
    - **Bots**: No bots, or a team size the bots fill (the server's sizes, the pool's header).
    - **PIN**, its hint beside it saying whether it is needed.
    - **Modes**: a box each, "Only" (its tip "Play only this mode", at the button's right) for one
      alone, All and None.
      One the bots do not play is greyed in its place with bots, and ticked again without them.
      Free for all with bots says how many play it in all and has its **version** under it: any
      (each card draws one) or one for every free-for-all of the room, the create's last field. Its
      list closes on a choice or on any other press, which still does what it is on.
    - On the right **the maps**, a row each: its box takes all its pictures, "Only" leaves this map
      alone in all its weathers, a picture is the map in a weather, a weather's head takes its
      column. The hour before the rain has the
      rain's place (no map has both). A map none of the chosen modes is played on is greyed and
      out of the count, `MAPS: 3 / 46`. Over four, the line "The vote draws 4 cards from these."
    - **Create**, and with bots **Play now**: the room is made and its match started at once
      (the create, then Start as soon as the room's state is in). What the room still needs, or
      why the server refused it, is said beside the buttons, which are greyed until then. Why a
      match did not start is said in the room's banner. The server tells a reason once; it stays
      8 s over the states that follow, or until the next press. Before the server's list of
      maps is in there is nothing to choose or press, and "Checking…" is said there.
    - Pressed in a room, or in a room's queue, New room leaves neither: the server takes the
      player out of them once the create is made (`Rooms::create_with_pool`, after its checks),
      so a refused one leaves them where they were.
    - It opens as the player's last room (below); without one with bots at the server's first
      size, so that Play now is one click.
    - The match settings' **Player vs Bots** (under PvP, `MatchMakingSettings.as`) opens it too,
      always with bots: as the last room when that had bots, else as without one. It is greyed,
      the reason in its tip, for whom no room can be made (a squad's soldier, a maintenance near)
      and while the server plays no match with bots (none of its maps is theirs).
    - **Presses.** The game gives some presses to the window's content instead of the control under the
      pointer. Seen in the game: the create window's maps took no press while they had only listeners
      of their own and the footer was drawn after them (its scroll bar, made the same way, was not
      tried); in revision 114, drawn after the footer, the same kind of rows did. So the drawing order
      is the LIKELY cause, not a proven one (the footer does not lie over the rows the box shows), and
      the window relies on neither: the footer is drawn before the maps, and every control is made
      pressable in one place, `Presses`, which hears the content. A control acts as the button goes
      down, whoever got the press, and the click that ends the press is kept from what the press drew
      anew under the pointer. A row scrolled out of its box takes none. Ruffle gives every press to the
      control, so `RoomsHarness.checkPresses` sends the events itself, to the content and to the
      control, and refuses a control with a mouse listener of its own; which of the two the game does
      only the game shows.
    - **Rows** (all three views): what stands side by side stands on one row by what is seen of it. A
      field's text sits low in it, the lower the bigger the font, so a text is placed by its capital
      letters (`Letters`; `RoomsLook.rowText`, `textBeside`): their middle on the row's, or their foot
      on the foot of the bigger text beside it. A box beside a text has an even height, so that both
      have a whole middle. New room's left side is three heads (Bots, PIN, Modes), each over its rows,
      all from one x. `scripts/rooms-start/RowMeasure.as` measures the letters as drawn, in every view
      and language of the window's check: more than half a unit off the row fails it.
    - **Server and window meet in a check:** `scripts/rooms-start/server_rows.tsv` holds the rows
      the server writes for the window (the pool, the last room, a room and why no match started,
      the list) and a create it reads. A test of `survarium` holds the file to the writers, and
      `scripts/rooms-start/check.sh` has the window read it. A row changed on one side alone
      fails one of the two.
  - **One request** (the owner's of 2026-11-20: "a single very fast request"): Create sends
    the PIN, With bots and the pool's entries at once (the game's player search carries the
    text, `lobby.md` §2.16.3) and the room comes with its answer, about half a second later
    (the game's lobby tick, then the round trip); 4 to 8 s before, a request a step.
  - **The STALKER maps last** (the owner's of 2026-11-15: "also when creating private
    rooms, stalker maps should be at the bottom of the list"): the window lists the maps in
    the order of the server's pool (`Core::room_entries`, the match pool then the
    experimental maps), the STALKER maps of every mode (projects `v010b_*`,
    `MapMode::is_stalker`) after every other, each part in its order. A saved window keeps
    its tiles by map and weather, not by place: the order changes none of them.
  - **Remembered** (the owner's of 2026-10-20: "when you set up your room with the specific
    levels, specific maps and game modes is for it to persist next time"): a room made by
    hand is its maker's next create window, kept with the account in srp.db (restarts,
    reinstalls, other PCs): team size, players to start, max level, time to start, the
    map/weather tiles, the modes and the PIN, pretyped in its field (the owner's of
    2026-11-19; settings kept before then have none: the field empty). A room Play made
    keeps nothing. Nothing kept: the defaults (8 v 8, from 1 v 1,
    any max level, 30 s, every mode, the pool without the experimental maps).
  - Fitted when asked: a map or mode no longer offered is dropped; one added later is in
    (an experimental one out); the max level never below the maker's gear; other values
    within today's ranges; nothing of the pool left: the default pool.
  - **Preloaded** (the owner's of 2026-10-25: the window was drawn first and the settings
    applied after; "slick and fast"): the movie asks for them as the lobby comes up (after
    the pool), at every lobby sign-in and whenever the gear level changes, and keeps the
    last answer; New room opens already filled and no answer redraws it. A room made from
    the window (Back pressed meanwhile too) updates that copy as the server keeps it. A
    sign-in to another account in the same game drops the copy at once. None yet (not
    answered so far): the window opens with the defaults and stays so until it is opened
    again.
  - No button puts the defaults back (the owner's of 2026-10-20: "no need for that").
  - **A PIN: no rewards** (the owner's of 2026-10-20: "let's remove rewards for private (pin)
    games"; players farmed silver in 1 v 1 PIN rooms): every match of a room with a PIN pays
    nobody in it anything, late joiners too. No experience, silver (the match's or a quest's),
    reputation, quest progress, daily bonus, drop (silver's dict 214 too) or balance
    rating; its results screen takes no drop card (refused and logged: "private match"). It
    takes nothing either (srp's choice: nothing paid, nothing charged): no wear, no ammo or
    consumables used, no autobuy or auto-repair after it. The results screen still opens with
    the match's numbers (winner, rows, scores) and nothing paid. Its map still counts as
    played (feeds nothing now). The lobby knows it when it makes the match (a PIN is the
    room's for its whole life) and tells the match server (`MatchKind::PrivateRoom`); the result
    carries it to the rewards (`rewards::MatchResult::paid_as`), which log once
    "Match …: private room, no rewards". Rooms without a PIN, clan matches and Play vs Bots
    pay as before. The site's room rules say so; no in-game text (it needs the lobby movie,
    parked).
  - **A PIN: the collision view** (the owner's of 2026-11-28: "collision fill only works in
    private lobbies", then the line view too): every match of a room with a PIN, with bots or
    without (a room with bots and no PIN does not), tells its games so (the static info's private room entry, `MatchKind::pin_room`), and
    only there (and in replays) does the console's `collision` draw anything (`collision-view.md`).
  - **Flying around the map** uses the same PIN entry, in live matches only. After spawning
    in first person, open the console with `~`, enter `demorecord` and close the console.
    Look with the mouse. Hold the left or right mouse button to fly forward or backward,
    A/D to strafe and W/S to climb or descend. Hold Ctrl for speed, Shift for slow movement
    or Alt for fine aim. Esc returns to the player. F9 toggles the interface independently.
  - **Playing back a flight.** Each new flight records its camera movement in memory.
    Enter `demo_play` with no arguments to replay the latest path at its original speed.
    You can do this during the flight or after returning to your player. Press Esc to
    interrupt playback. At the end you return to your player automatically. You can
    replay the same path again until you record a new one or leave the match.
    Only the camera moves during playback. The live match continues.
    The character stays in the match and can be killed. Flying gives the character no input,
    so the [bot match inactivity limits](anti-afk.md) still apply.
- **Play:** follows the bracket and scaling rules above, with no old search screen.
  A room's running match is joined through the existing late-join flow. A player
  with a seat in a match goes back to it.
- **Members:** stay in their room from match to match until they press Leave, the owner
  kicks them (only in a private room; they may not come back), the room is disbanded,
  or their game is gone for good.
- **However they came in, members are alike** (the owner's of 2026-10-31: who came by Play
  stays in the room after the match, "like we did at the beginning", "then there is a single
  pass in code"): Play only picks, makes or queues for the room (above); after that a member
  by Play is a member as one that joined. When the room's match ends every member is back in
  the room for its next vote. This replaces the rule of 2026-10-20 (#254: who came by Play
  left after its match). An overflow room with no members or queue is gone.
- **Lost (game crashed, killed, link silent; or started anew):** the place is kept for about 90 s (the link's
  30 s + the session's 60 s), the member shown grey (`away`); within it the room's own way in
  goes back to the same seat, state kept, as Play does (Play stays usable while their row says
  they play the match): see Late joins. After
  it the place is lost: they may join again as a new member. A game quit from its menu leaves
  the room at once.
  - **Started anew** (the owner's of 2026-10-20: "i was in that weird state where the game was
    not in a room, but i got thrown into a match regardless (twice)"): a new sign-in keeps the
    place, but the room seats it in no match (nor sends it "match found"), and shows it grey,
    until its new game is told the room: its movie asks where it is (at once, again every 2 s
    until answered, then every 5 s outside a room), or it presses Play or Join match. Then it
    plays as any member; one who comes while the match is played sees the room 15 s first. A
    seat it had in the room's match stays its own: it goes back to it after the 15 s, or at
    once by Join match or Play. A new game not told within 90 s of its sign-in loses the place.
- **Leave match (its own word, 0xE0; the owner's of 2026-10-19):** takes the player out of
  its room as Leave does (not kicked; it may join again). It is the only way to leave a match
  on purpose (the owner's of 2026-11-01: "someone can leave on purpose only through leave
  match button in menu", "and that should just kick the player out of the room"): its seat
  is given up at once, so the room's 15 s never take it back, whichever of its words, the
  lobby's or the match's, comes first. Any other way back to the lobby (a crash, a game
  started anew, a dropped link) keeps the member and its seat (Late joins). Joining again while that match is
  played puts it into the same match as a late join (15 s or "Join match") as a new place,
  fresh (new index, zero stats), never its old one; only an account's latest place in a match
  counts (results, rewards, quests, map plays), the place it left for nothing.
- **After a match (the owner's of 2026-10-20):** the results screen opens over the room's
  window: closing the results shows the room, not the lobby. A player in no room sees the
  lobby after them, as before. The movie has the room of its last state when the results
  come, and opens the window under them (`LobbyMenu.showRoomUnderResults`).
- **The results stay until the player closes them:** any change of the top menu's tab closes
  them (the game's rule, `LobbyMenu.closeVS`), so while they are up the rooms window opens,
  hides and draws under them without touching the tab (`RoomsWindow.show`), and the tab
  follows it as they close (`RoomsWindow.resultsClosed`). Live 2026-10-30: one let in from a
  room's queue as that room's match ended (and its results sent) had them closed by the
  window opening (`scripts/results-stay/check.sh`).
- **Map voting.** Normal public rooms draw up to eight choices (`PUBLIC_CARDS`).
  Private rooms, including rooms with bots regardless of PIN, draw up to four
  (`PRIVATE_CARDS`). A smaller pool offers each distinct map ID once. The same
  rules apply when the next ballot opens during a match.
  The lobby shows five to eight options in two rows of up to four. Each picture
  shows the mode and vote count at the top and the map name and weather at the
  bottom. A gold frame and check mark identify the player's vote. Shorter ballots
  use one row unless they have separate bot and PvP choices. A mixed room's PvP
  row is the first, its BOTS row the second (the owner's of 2026-12-14: "pvp is
  more dominant"); the server still sends the bot cards first, the header's
  bot-card count telling the movie where they end (`RoomsRoom.ballot`).
- **Public match countdown.** Once enough eligible players have joined, the
  countdown runs for 15 s plus the room's wait (5 s for a player or squad alone
  on a bot card, above). After a match, players get an
  extra 10 s to return from the results screen. Even a full room waits the entire
  time. Players can change their vote until the match starts. The card with the
  most votes wins. Ties and empty votes are resolved at random. Dropping below
  the minimum stops the countdown. Mixed rooms recheck readiness when
  equipment changes. If the
  match cannot start, the countdown restarts, full (a lone player's too), and the
  room keeps its votes. Every member is told why, once, with its next state (since 2026-12-23; the
  codes 9 and 18 to 22, `lobby.md`): a maintenance near, as many matches with bots as the server
  allows, the bots without that map, too few who can play (an owner alone whose kit can not), or no
  match made at the match server. A private room's owner has it as the answer to its Start.
  - **Each card is drawn from pools: mode, then map, then weather** (the owner's of 2026-11-15:
    "the mode/map picks should come from pools, that means if research was chosen, it cannot be
    chosen again", "that means no map repeats", "no mode repeats"; earlier that day: "make 3 new
    stalker maps 3 times as likely in FFA", "the pick should be first map, then weather", after
    the revision 59 restart had played Training Camp twice in about 35 free-for-alls): every
    card, server's and private rooms alike. Its mode alike among the pool's modes no card shows,
    then its map (its place, below) alike among that mode's maps no card shows, then
    its weather alike among that map's ids of that mode. A drawn mode and a drawn map leave for
    the next cards: no mode and no map twice on a vote while the pool has others. A map of one
    weather (the STALKER maps, London, the ports) comes as often as a levels 1-8 map of three
    (before 2026-11-15, every id alike: a third as often). A pool with too few (a private room's
    maker ticked one mode or few maps) draws the shown ones again once no other is left (a shown
    mode on a map no card shows first, below), until the ballot is full or all distinct IDs are used (`rooms::Left`).
  - **Every version of a map is one map** (the owner's of 2026-11-26: "Rudnya maps of different
    versions all count like a single Rudnya", "for example stock Rudnya and the ported Rudnya";
    players had been given three Rudnyas to choose from; then of every map). A card's map is its
    place, `survarium::v026g::maps::Place`, read from the game data: the project folder of its
    config (`match_making_params.map_name`), `level_MM` or a build's name and `level_MM`
    (`v069d_level_01`, `v021d_level_01`: Rudnya; `v011e_level_03`, `v021d_level_03`: Vostok;
    `v011e_level_04`, `v021d_level_04`: Chemical Plant; `v021d_level_02`, `_05`, `_06`: School,
    Fort, Mamayev Kurgan; `v044a_level_09` and the native-named London (v0.32): London), the
    same rule artefact-hunt-maps@3 places a version's Artifact Hunt by. A map that is no version
    of a level (the STALKER maps, `v010b_*`) is its own. Its weathers, lighting and every mode
    copy (Free for All, Blackout, Artifact Hunt, Freeze Tag, Research) share its project folder, so
    no table names them: a map a patch adds is placed as soon as its data is there. A card's
    mode is drawn among the modes that still have a map no card shows (of those, the modes no
    card shows): an ordinary mode comes again before a map does, so one Rudnya while the pool has
    other maps (until 2026-11-26 a mode no card showed came first, even on a shown map); Free for
    All or Blackout come again only when nothing else is left.
    What still tells the versions apart, on purpose: the create window's tiles (a level and a
    weather: a maker picks which Rudnyas its pool holds), the cards' and the list's names and
    renders, and the per-account `g26_map_plays` counts (by `map_id`: what was played).
  - **Every card from the whole pool** (the owner's of 2026-11-22: "all columns should draw from
    a general pool", "first choose ffa, then its version"): Free for All is one mode of the
    pool like any other, on any card, as likely as each other mode; a card that drew it then
    draws its twist (below). From 2026-11-12 to then the third card was always a free-for-all
    ("ffa should be a third pane always"), and Blackout had that card from 2026-11-02
    (`ffa.md`, "Where it is played").
  - **A free-for-all card's twist** (`ffa.md`, "Twists"): an open room's (the server's) card, and since
    2026-12-22 a private room's with bots, draws "FFA: Racket", "FFA: Roulette" (one of its bands,
    not shown: `ffa-roulette.md`), "FFA: Pistols" (`ffa-pistols.md`), "FFA: Saloon (Winchester)", "FFA: Saloon" (the Colt alone), "FFA:
    Catch the Battery" (`catch-the-battery.md`: the card then plays that mode's map of its level and
    weather), "FFA: Arms Race" (`arms-race.md`, the same way) or none by the shares (since 2026-12-26
    Arms Race 35, Catch the Battery 35, Racket 7.5, Roulette 7.5, plain 7.5, Pistols 2.5, the Saloons
    2.5 and 2.5: `ffa.md`, "Twists"; Racket 20, Roulette 20, Catch the Battery 20, Pistols 10, the
    Saloons 5 and 5, plain 20 from 2026-12-02, the owner: "it has more or less the same % other
    common ffa modes have", the numbers mine; Racket 30, Roulette 25, Pistols 10, the Saloons 5 and
    5, plain 25 from 2026-11-27; 30 / 30 / 5 / 5 / 30 from 2026-11-22; the two Saloons by their own
    names since 2026-11-15, "so people know what they get and can vote based on this"); a private
    room's of players alone is always plain Free for all, and the create window has no twist tick (the owner's of
    2026-11-15: "we can also remove from private lobbies FFA: Saloon and FFA: Racket"; ticks from
    2026-11-14 to then). A window saved with them loads, the twists' modes left out.
    **No two free-for-all cards of a vote play the same** (the owner, 2026-12-01: "same "twist"
    should never repeat, every single FFA should be different"): the plain mode once, each twist and Catch the Battery once, Saloon of either
    variation one, Roulette of any band one. A card draws by the shares of what the others have left it; the
    card whose map plays the fewest draws first (Station's Racket),
    so each has one left. Only a room with fewer to play than free-for-all cards plays one
    again (below level 5 there is no Roulette or Pistols: four, three on a map without a Catch
    the Battery map).
    The lobby's own room deals every version once instead, both Saloons each (`twist::deal_each`,
    "The lobby's own room", above).
  - **A retired map** (Military Warehouses since 2026-12-26; its configs' `srp_retired`, `stalker-maps.md`,
    "Military Warehouses retired") is no map of any pool: no vote, no create window (its row is not sent), no
    room with bots. Settings kept with it load without it; if it was all they had, the window has the default
    pool (`room_settings::form`).
  - **A map played with a twist only** (Military Warehouses until it was retired, none now; the owner, 2026-11-22: "military
    warehouses should not be playable on general ffa, only ffa: racket and other variants";
    `ffa.md`, "Twists"): its config's `srp_twists_only`, which holds in a room whose cards are
    dealt versions (`Door::deals_versions`): an open room, and a private one with bots. A
    card there on it draws a twist alone, by the twists' shares (the map drawn first, as
    any). A private room of players alone may hold it as any map and plays it plain, as its every free-for-all
    (the owner, 2026-11-27: "when creating private room… this is because we removed FFA from
    them, which is fine for pub lobbies, not for private ones"): the create window lists it and
    a private room's pool keeps it. From 2026-11-22 to 2026-11-27 no private room had it.
  - **The pool the movie is sent** (`S1;M`) lists every entry a private room may hold, each `offered` 1,
    then the maps no create window lists, `offered` 0: Catch the Battery's and Arms Race's own, which a
    Free for All card draws in a room that deals versions. The movie names
    and draws every card, room and match by it (from 2026-11-22 to 2026-11-27 Military Warehouses
    was left out, and a card on it was empty: no picture, name or mode; the owner, 2026-11-27:
    "they don't get an icon in room voting").
  - **Free for All and Blackout are each on one card at the most** (the owner's of 2026-11-12:
    "Make it so blackout cannot be on two cards at the same time"; of 2026-11-22: "there can
    only be one ffa (or none)", plain or with any twist). A case of no mode repeats (above): a
    mode comes again only when the pool has no other, these two the last of those; a pool with
    nothing else keeps them, never a card fewer (`blackout.md`; `rooms::ONE_CARD_AT_MOST` names
    the modes).
- **The match starts at the room's minimum** (the owner's of 2026-10-20: "threshold is 2
  players though, not 4"; "just let people play, since rules are in rooms"; live, room 5209
  sat in "Awaiting other players" with 2 of 5): the game itself waits for 80 % of the
  match's places; the server starts it with who is in once that can't come (places given up
  by Leave match) or 30 s after the first player is in, if the room's minimum is in with
  one a side. A started countdown runs on whoever leaves. `match.md` §34.
  - The room never makes a match of fewer than its minimum: a member whose game can't
    play in it (an older game started anew) counts for nothing.
  - Fewer than the minimum, or nobody of a side, in or still able to come (everyone left
    too): the match is called off before its countdown, as one that could not be made
    (the vote and the wait again, whole); nothing of it counts (no results, pay,
    quest, wear); its players see the results screen's spinner until they close it.
- **A private room is started by its owner** (the owner's of 2026-10-26: "in private lobbies
  it should be possible to start the game 1vs0"; then no "from N v N", no countdown, no team
  size). Private is a room with a PIN, or one with bots (with a PIN or without, since
  2026-12-07).
  - No team size and no players to start: it takes the most a match has, 20 (10 v 10, every
    map and mode).
  - No countdown: it waits however many are in. Its owner (its maker, or the member who came
    first after it left) has Start beside Leave; the others read "Waiting for the creator to
    start." Start makes the match at once with whoever can play, 1 v 0 too, on the vote's
    winner at that point. Start ends the vote on up to four cards.
  - **Started alone, it plays at once** (the owner's of 2026-12-06: "awaiting match in 1vs0
    should not happen at all if possible"): a match made for one place has no 20 s
    "Awaiting match start" before play (exe patch 310 and the server's copy of the time
    rule: `modes_maps.md` §10). In every mode; a match of two places or more, bots
    included, counts down as before. A member who comes later joins the match in play, as
    into any match in play: its clock and score go on, there is no second start (to begin
    together with the countdown, Start with everyone in the room).
  - **Its owner arranges the teams** (the owner's of 2026-10-26: "the owner should be able to
    arrange both teams (even 1 vs 10), there should be a button to move the player into any
    team"): the room shows its members in two columns, Team 1 and Team 2. Its owner has a
    button on each member, itself too (» on Team 1, « on Team 2), that moves it to the other
    team; any split, 1 v 0 or 1 v 10 to 10 v 10, a team 10 at most. Members choose nothing:
    a newcomer comes on the team with fewer (Team 1 of two alike), the owner moves it.
  - How it looks (the owner's of 2026-10-26, after the first try: "not very good with
    sizing"): the open room's grid of 4 columns of 5 rows, its left half Team 1 and its right
    half Team 2 (a rule between), each filled down then across, "TEAM 1  3 / 10" over it;
    a team's free places on one dim line ("7 open"), not a row each; the move and the kick
    small boxes inside their member's row, each in its own column (the owner's own row has
    the move only). The vote's cards are 20 lower for that line. Renders of it at 1920x1080
    and 1280x720: `scripts/rooms-start/shots.sh`.
  - Start plays the arrangement exactly: no sides drawn, no balance. A squad split by it
    plays as a squad on each team where two or more of it are.
  - The arrangement stays from match to match; a member who leaves is out of it.
  - A member who missed the Start (its game away or started anew, a late join that failed)
    goes in late on the team its owner put it on while that team has fewer than 10 in the
    match, else on the other; its team in the arrangement stays (the review of #527: a 1 v 3
    whose member came 15 s late had become 2 v 2). A newcomer who joins with the PIN during
    the match goes to the side with fewer players, as in any room, and is on that team in
    the arrangement after, while it has fewer than 10 there. No team ever has more than 10.
  - The server refuses (does nothing) a move of anyone but the owner, in an open room, while
    the room plays its match, onto a team of 10, or from an older list (`2 060 020 000`,
    `lobby.md`). The state tells the teams in its `A;<sides>` row.
  - The server refuses (does nothing) a Start of anyone but the owner, in an open room, while
    the room plays its match, or with a maintenance near (`2 060 000 041`, `lobby.md`).
  - After the match it waits for its owner's Start again: no vote or countdown of its own, so
    a lone member left idle plays no match after match.
  - The match server is told a minimum of 1 (`MatchSetup::room_minimum`): no side needs a
    player; called off only with nobody in it (`match.md` §34).
  - It pays nothing, as every PIN room's match ("A PIN: no rewards", above).
  - Its info line and banner say no size a side (the banner: members / 20); the list never did.
  - **No max level** (the owner's of 2026-10-26: "private room shouldn't have max level
    too"): whoever has the PIN joins with any equipment (its maker too), by Join, its queue or
    a friend's menu; no join offers a loadout for its gear (only one whose kit can't play,
    as anywhere); nobody is marked red or taken out of it for equipment; no "Switch room"
    out of it. The room's info line and the facts beside the list
    show no max level (the server tells 0). On the server a private room's settings have no
    max level at all (`rooms::Door::Private`).
  - **With bots** (the owner's of 2026-11-05: "private room should receive a with bots
    toggle", "the room doesn't show bots", "when you enter the game, whoever is in which team
    replaces bots"):
    - The create window's first choice ("Making one", above). With bots the modes and maps they
      play none of are greyed and out of the maps' count; without them they are as they were.
    - With Player vs Bots enabled (`SRP_PVB`), bots play what `session::v026g::pvb::BOT_PLAYS` lists, on
      the maps with ready bot files ([player_bots.md](player_bots.md#shared-bot-maps)): Batteries, Timed
      Batteries, Team Deathmatch, Blackout, Faction Wars and Research in each supported weather, Free for
      All (`ffa.md`, "With the server's bots") and, by day alone, Artifact Hunt (`artefact_hunt.md`, "srp").
      The server filters the selected pool to eligible maps and refuses an empty result (code 8).
    - **A PIN or none** (the owner's of 2026-12-07: "allow with bots rooms without pins"): two
      facts apart on the server (`rooms::Door::Private { pin, players }`) and on the wire
      (`RoomKind { entry, players }`). With bots the PIN field may stay empty: Create then makes
      a room anyone joins from the list with
      no PIN, its Join as an open room's (a friend's menu, its queue too). Still a private room:
      its owner starts it, arranges its teams and may kick; no max level.
    - The room shows no bots: its list, teams, moves and Start are a private room's. Its info
      line says "BOT" for one without a PIN, "BOT · PIN" for one with (the owner's of 2026-12-07:
      "BOT * PIN or just BOT"), where a PIN room's says "PIN". The list has them in parts
      ("The list's table", below).
    - **The list's order** (the owner's of 2026-12-06 and 2026-12-07: "properly sorted BOT comes
      first, so others could join in when there is free space"): open rooms of Level 3, of
      Level 2, of Level 1, FFA-only, other open rooms, BOT, BOT · PIN, PIN, each by key
      (`ListGroup`).
    - Its team size is its maker's (since 2026-11-29; 8 v 8 for all of them from 2026-11-05):
      the window's first row has the sizes Play vs Bots offers (`pvb/sizes`: 6 v 6 and 8 v 8;
      10 v 10 too until 2026-12-23: its match gives all its 20 places at the start and takes
      no newcomer), at first `pvb/default_size` (8) or that of the maker's last room; the
      pool's header tells them (`S1;M;<total>;<page>;<sizes>;<first>;<taking newcomers>;<free
      for all>`) and the create carries the one chosen
      (`S1C;B<PIN>;<pool>;<size>[;<version>]`); any other is refused (code 8). A team takes that many
      members at most (the room's size: 8 v 8 is 16 members, "TEAM 1 k / 8"), and Start
      fills each team with bots up to it, the members on it in bots' places (8 v 8, 5 members
      split 3 v 2: 5 and 6 bots).
    - **A newcomer takes a bot's place while the match is played** (teams since 2026-12-23,
      free-for-alls since 2026-12-22), as in the public rooms and by the same rule: the room's
      fill (`Room::bot_fill`), which the lobby places newcomers by and hands the match server
      with the match (`MatchSetup::bot_fill`). Which bot leaves,
      and when, is the public rooms' (above): never an objective's carrier nor a living bot of
      a team without respawns, and only once the newcomer has caught up.
      - The team: a member the owner put on a team goes there while a bot of it can leave or a
        place is open, else to the other; one who came during the match goes beside its squad
        mate, else to the team with fewer people. The owner's arrangement stays for the next
        match; only one who came during this one is listed on the team it played on.
      - A match has 20 places and never gives one twice: 8 newcomers in 6 v 6, 4 in 8 v 8, fewer
        once new bots have taken places. The next one is let into the room, told the match has
        reached its player limit (`J;-1;7`), and takes a bot's place at the next Start.
      - Its bots wait for their map before they enter, however long it loads, as in a public
        round.
    - **A player who leaves is replaced by a bot** (every room's match with bots, the public
      rounds too, of teams or every player alone; the mechanics: `match.md` §39). A side short of
      its fill gets a bot again.
      - When: at once after the player's own Leave or a removal as idle. A player whose link was
        lost or game broke, or who never came in, is waited for `SRP_BOT_REFILL_S` (30 s) first;
        a game connected within that gets the wait once more from then. A newcomer whose entry
        failed is not waited for.
      - Which bot: one that left for a human comes back to its own place, the longest out first,
        in the kit it left in and with its Arms Race gun, and takes no new place. With none of
        the side's out, the match asks for a new bot and the lobby gives it a new place of the
        20, leaving `SRP_BOT_REFILL_KEEP` places (2) for newcomers, or one for each member who
        waits outside the match, if they are more.
      - No bot comes with 30 s or less left, in Free for All once the leader has two thirds of
        the goal, or into a team that respawns no more. A new bot is asked for only while the
        match would take a newcomer ("Why it cannot go in now", below), and added only while no
        member can go in (a player comes first) and no maintenance is near.
      - A player who comes back after a bot came for them enters as before; the side is then one
        over, and a bot leaves as soon as one safely can.
      - `SRP_BOT_REFILL_S` = `0` or `off`: none of this, no bot comes into a running match.
    - Its free-for-all is a public one's: filled to Free for All's own size and not to the teams'
      (the teams stay the owner's for the next match of two).
    - Its matches count towards `SRP_PVB_MAX_MATCHES` with Play vs Bots', from their start, one
      that starts full of players too (while `SRP_BOT_REFILL_S` is on: a bot may yet come, so it
      holds the bots' map); at that many Start
      makes no match and says so with the two numbers (code 18; until 2026-12-23 the log alone did),
      as it says why for every other reason (next).
    - It pays as Player vs Bots with the [common rates](equipment-levels.md).
      Quests and the daily bonus count in it for each player who played it to its end, as in
      Player vs Bots, one who came into a running match after 3 minutes in it
      (`player_bots.md` section 8); it moves no balance rating. Its
      results screen takes a drop card (`drop_cards.md`). The kind decides, not its bots: a
      room its members fill has none and still moves no balance rating (the owner's of 2026-11-29:
      "play vs bots is always its enum"). With more than one player in it, the match server
      holds its pay to the farm caps of any match (repeated kills, objectives;
      `reward_caps.rs`); Play vs Bots alone has none. Whoever was in the match counts, however
      short: the caps then hold for everyone's whole match, the time before too. One who was
      given a place and never came in does not (since 2026-12-23; the public rooms alike).
      The match server's stall rule of Play
      vs Bots (its one player uploads no world) does not apply to it then either: the others
      upload.
    - **Its free-for-all's version** may be chosen (since 2026-12-23; the create's last field):
      every free-for-all card of the room plays it then, on the maps that have it, ballot after
      ballot (`rooms::Versions::Chosen`). With none chosen each card is dealt one, no two alike.
    - **It is its maker's next create window** like a room without bots (since 2026-12-23; until
      then it kept nothing): one room is kept, the last made by hand, with its size and version
      if it had bots (`room_settings.rs`). A map or mode the bots do not play counts as left out
      by nobody.
  - Open rooms and Play keep their size, players to start, max level and countdown.
- **The chosen room beside the list** (the owner's of 2026-10-29: it flipped between two layouts):
  one layout through the vote. Before the vote, and while no card leads alone (the server then
  sends map 0), the map's render keeps its place empty and "Map chosen by vote" takes the map's
  line; its members are always in two columns.
- **The room's own view** (the owner's of 2026-10-29): a vote card's mode tag is as wide as its
  name; no hint line beside "Vote for the next map", and none in the bar while it votes (the
  owner's of 2026-10-30: there only a kit or gear warning); while its match is played, the bar says
  the map and mode it is played on (the state's `L` row) under the join hint.
- **Who plays:** a member whose kit can't play (no weapon, too little ammo) or whose
  equipment is over an open room's max level is marked red, counts for nothing, and is taken out of the
  room when the match starts without it (code 13 / 12); it may rejoin.
- **Sides:** drawn at the start, as even as can be (every split by the same count), squads
  together. A squad alone is no match (the owner's of 2026-10-31: a pair is never played
  against itself): an open room whose only members who can play are one squad waits, as
  with one player, until a third can play (`squads.md`).
- **Squads** (of two, the owner's of 2026-10-31): Play and Join take the mate along, a room
  with one place queues the pair, the late join keeps it on one side, and the room's lists
  mark each pair: `squads.md`.
- **Late joins:** a member who comes during the room's match (by Play, Join, its queue or a
  switch) sees the room first: who is in it and at what levels, to switch or make its own;
  it goes into the match 15 s later, or at once with "Join match". It goes in on the
  side with fewer players in the match; of two alike in that, on the side it played on in
  that match before (it left, or its game was gone for good); then on the weaker one (the
  owner's of 2026-10-19: players, then the previous team, then the balance; after a 4 v 8
  by strength), from its countdown on (the first seconds too) until 30 s (`LOAD_MARGIN`) are
  left of it; one who comes later waits in the same room and plays its next match.
  - **One with a seat in the match** (its game started anew, or back from the match it
    closed; the owner's of 2026-11-01: "player should just be able to rejoin through the
    room"): the same 15 s and Join match take it back to its own seat, as Play does, whatever
    the match takes now (none of the reasons below holds it). Live, rev40: such a member saw
    no Join match, only the late-join hint, and got in by Play alone.
- **A side's places in a match being played** (the owner's of 2026-10-31: "we never fully
  delete players"): the side the joiner goes to must stay within the room's size counting
  its players in the match **and** the places kept for players who are not in it now (a game
  that broke: its seat is kept and Play takes it back there, `Matchmaking::held_places`)
  while they are still members of the room; once the room lets them go (their game gone past
  its ~90 s, or Leave) their place is free. A place given up (left by its own word, a
  failed join) does not count. A bot that comes in for such a player (**A player who leaves**,
  above) does not free the place: it stays theirs. The side with fewer players full that way,
  the other one; both full: it waits ("The match is full."). The roster's 20 places, never used twice, are the match server's
  own limit ("player limit"). Until then a joiner could fill a side a player came back to,
  past the room's size.
- **What the list says of a room's places:** `free`, those a join takes ("7 open"; a private
  room's seats, whatever its match still takes), and since 2026-12-23 `to play` beside it, how
  many would play if they came now (`Room::places_to_play`): while a match is played no more than
  its roster has left (20 less the places given, new bots' among them, less the members not in
  the match, who each hold one), before it every free seat. A private room with `free` places
  and none `to play` lets players in for its next match.
- **An open room whose match has no place left** (the owner's of 2026-11-22: "people shouldn't
  be able to enter such rooms", "instead they should be in queue", "so that other one can be
  created for them"): while its match is played an open room has no more free places than its
  match's roster has left (20 less the places given, new bots' among them, less its members not
  in the match, who each hold one). With none it is full to Play, Join, Switch and its queue's turn: Play takes
  another room or queues, Join puts the player in its queue, and three waiting open a room
  (**Play**, above). The match over, its places are the room's size again and its queue
  comes in. A private room is entered as before (nobody opens another one for its players).
  - Not yet: the list still shows such a room with its members' count and "Join" (the movie
    reads full from the count); the press queues.
- **A late join that fails** (its game did not come, left, or did not catch up; the match
  server lets it go, `Matchmaking::join_failed`): the member waits in its room again, with
  its `J` row, and goes in 15 s later as a new place (live, 2026-10-19, room 2168: it stayed
  marked in the match and waited out all of it).
- **Why it cannot go in now** (the owner's of 2026-10-20: players see why): the window's
  banner shows one line instead of the 15 s (`J;-1;<why>`, `lobby.md` §2.16.3); once the match
  takes players again the seconds are back, and one whose 15 s are over goes in at once.
  - another joiner on its way in (one at a time), or a new bot's place being installed (20 s at
    most): "Another player is joining the match; you go in after." (1)
  - a game of the match loading (at its start, as long as it takes; one that came again,
    30 s at most: `match.md` §33):
    "A player's game is loading; joining opens in a moment." (2)
  - 30 s or less left: "Under 30 s left: you'll play the next match." (3)
  - the side it would go to full (the room's size): "The match is full." (4)
  - all 20 lifetime roster places used, even if players have left: "This match has reached its
    player limit. You'll join the next match." (7). The newcomer remains a room member and
    plays its next match; the public room's separate capacity is still 16 members. Since
    2026-11-22 only in a private room, or in an open one after a late join that failed took
    its member's place (an open room with no place left is not entered, above).
  - a maintenance within 30 min: "Server maintenance soon: no new joins." (5)
  - the match ending (its mode's rule, its result): "The match is ending: you'll play the next one." (6)
  - no game of the match can give a joiner a world now: their last worlds were refused by the
    match server's check (`match.md` §36), until one passes again, or they kept newcomers out
    by not installing their places (`match.md` §33), until another game comes: "The match can't take
    players now. You'll join the next match." (8, since 2026-11-07). The member stays in its
    room and plays its next match, as for 7; it goes in sooner if an upload passes first.
  - a match with bots where every player is alone, its leader at two thirds of the goal (20 of 30
    kills): "The match is nearly decided. You'll join the next match." (9, since 2026-12-22). For the
    rest of the match; players alone, without bots, come in as ever.
  - its own kit or gear unfit: the red mark's text, as before a match (no seconds either).
- **In the match (Tab list), to do:** a lost player's row stays grey for the 90 s; one who
  left to the lobby, or is lost past the 90 s, has its row removed; coming back after the
  90 s is a new person (a new place, fresh state).
- **Switch to a lower max level** offers a populated room with a lower
  cap and space for the party, busiest first. One click joins it.
- **Queue:** a full room offers "Queue": from no room only, one queue at a time, PIN asked
  up front. The first who still may come is put in when a place frees (straight into a
  running match); its place shown in the window and the Rooms tab ("Queue 2"). Joining or
  making a room, Play, Leave queue or its game going take it out; a room gone takes its
  queue.
  - For the selected room whose queue the player is in, the footer's "Queue" becomes
    "Leave queue", enabled even if the kit cannot play. Cancellation restores the usual
    Join/Queue action. Above the list there is only the queue position and room name,
    with no second Leave queue button.
- **Maintenance:** within 30 min of one, no vote or match starts and no room is made; a room
  not playing is disbanded at once, one playing after its match (code 9 to its members and
  queue).
- **Browsing rooms from a room** (the owner's of 2026-10-22: "it should be possible to browse
  rooms while being in the rooms yourself ... you still stay in the room, but you can look at
  other rooms, if you exit rooms and enter them again you end up in your room, you cannot join
  room you are already in, but you can join other rooms"):
  - A member's window has two tabs at its top, in place of its title: My room (the room's
    view, as before) and All rooms (the list). In no room: the list, no tabs, as before.
  - All rooms is the list as anyone sees it; the member stays in its room meanwhile.
  - Its own room is in the list, its name in the Rooms tab's yellow; Join is off for it.
  - Join on another room: out of its own, as Leave, and into that one; the window shows My
    room again, the new one's. A full room: Join is off (a queue is from no room only).
  - A join refused (a wrong PIN, its gear over the max level, a full room, kicked) leaves it
    in its room, said in the list as outside a room (the state's `code`, `lobby.md` §2.16.3).
  - New room from it: made as from no room, out of the old one.
  - The window, closed and opened again, shows My room.
- **Kit presets** (the owner's of 2026-10-23): a join from the list or Play may first offer one of
  the player's kit presets, "Enter anyway" / "Exit" or "Switch and enter" (it makes that preset active) ([presets.md](presets.md)).
  A full room's Queue offers what its Join would, "Queue" in place of "Enter anyway"
  (the owner's of 2026-11-01).
  Play that would queue offers the other bracket's room with a place in the same way, with
  "Queue" for its first button (the owner's of 2026-10-30; presets.md, "Play that would queue").
- **Joining from the list:** the Join button, a double-click on a room, or Enter with one chosen
  (Up and Down choose the room above or below)
  (Queue for a full room; the PIN typed first for a private one).
- **Joining a friend's room** (the owner's of 2026-10-20: "it should also be possible to rmb
  on friend and join his room, if he is in a room"): a friend's right-click menu has "Join
  room" while that friend is a member of a room ("Queue for room" when it is full); not while
  the friend only waits in a room's queue, not for the player's own room. It joins as the
  list's Join: the Rooms window opens on the list with that room chosen; a PIN room focuses
  its PIN field (typed, then Join); a running match is the usual late join (the room first).
  Only friends see a friend's room (the lobby answers from the asker's own friend list).
- **Chat:** stays over the Rooms window.
- **Room chat** (the owner's of 2026-10-20: "each room has its own chat", "and you should be
  able to type in one", "there should be to the right of [General Chat] [Room Chat]"):
  - Tabs read [General Chat] [Room Chat]: the room's tab right after General, only while in
    a room ("Room Chat", uk "Чат кімнати", ru "Чат комнаты", de "Raum-Chat", pl "Czat
    pokoju"; 84 px at most in the tab's 108 px text field).
  - What a member types in it reaches its room's members, shown with its name as in the
    other channels; another room's members, its queue and players in no room never see it.
  - Members only: a room's queue is not in it; whoever is put in from the queue is.
  - Entering the room any way (make, join, Play, the queue, Switch room, a late join) puts a
    member in it; leaving, a kick, a switch, the room gone (disbanded, nobody left) take it
    out. A switch shows the new room's chat.
  - A newcomer's tab gets the room's last 100 lines, said in the room and in its matches
    together, in order (the owner's of 2026-12-05: "100 msgs in room (room + matches)";
    kept with the room; nothing outlives it), each with the time it was said (`social.md`
    §9.6).
  - Who joined or left is not said (the owner's of 2026-11-06).
  - In a match the tab is sent no line as it is said (the match chat is its own); after it,
    the tab is given the room's last lines again, what was said during the match among them.
  - A match's chat shows only that match's lines (the owner's of 2026-12-05, replacing the
    room's last lines at the start of 2026-11-06: "they should only be shown if they are from
    the current match", "otherwise they are misdirected, since they might be very old"; "only
    room preserves messages to see what people were discussing at some point"). Nothing of
    the room's own chat or of an earlier match goes into it: each line is kept where it was
    said (the room, or a match and its room), and a match gives only its own. Its hud is
    given the match's last 10 lines (as many as its log shows), in every tab, as players'
    lines: at the start, to a late joiner and to a rejoiner whose game started anew alike.
    An ignored player's are left out, and none with "Hide chat in match" checked.
  - The match's all-chat (the owner's of 2026-11-06: "show history across the previous
    match of messages to all"): a member's line to all in its room's match is kept in the
    room's chat too, so the tab shows it after the match. Team lines are not kept, nor
    another match's (one against bots). A member in the lobby meanwhile (one who came
    during the match) sees it as it is said.
  - Moderation is the other channels': the lobby's flood limit, an ignored player's lines
    not shown, the game's length limit and its censor.
  - Wire: `social.md` §9.8, `lobby.md` §2.16.3 (2 060 000 030).
- **In a room it shows** (the owner's of 2026-10-19: players did not know they were in one):
  the top bar's Rooms tab, label and icon, is yellow while the player is in a room; the
  Play button reads "Leave room" (in the case of the game's own Play label) in red and takes
  the player out of the room, except when its row says it plays the room's match while it
  is in the lobby (its game started anew): then it is Play, back to its seat. The switch to
  a lower max level ("Switch room") is the game's normal button, untinted (the owner's of
  2026-10-21: neither the whole button yellow nor its art tinted looked good).
- **In a room's queue it shows the same way** (the owner's of 2026-10-20): the Rooms tab is
  yellow; Play reads "Leave queue" in red and takes the player out of the queue.
- **Window:** Rooms replaces Map in the top bar ("rooms" in every language; its own icon; locked with Clan and
  Ranking while the lobby loads); the window fills the Character + Inventory area, the
  inventory's header and close button; × and Esc hide it; opening another lobby window hides
  it. The bottom bar's Matches tab is hidden.
- **Sounds:** the game's click on every control; its alert (6) once a vote, 10 s before the
  match starts (the vote's last seconds; the vote runs until the start, 2026-10-19), also with
  the window hidden (not the match start's 15).
- **Site:** the launcher shows rooms and players in rooms; `/api/stats` has `rooms`,
  `in_rooms`, `queued` (in room queues).
- **The list's table** (since 2026-12-23, `RoomsList.as`): three parts, each under its head: open
  rooms, rooms with bots, rooms with a PIN (with bots or without). Its columns: the name; the next map and its weather
  over the mode; the size (`8 vs 8`, `10 players` where each is alone, `up to 20` in a room of players alone) over
  who fills it (`bots fill free places`, `with bots`, `no bots`); the players over what a newcomer
  finds; the level; the state. A newcomer finds `4 open` (the row's last field, how many would play if they came
  now), or in gold `joins next match` where the room still has seats and its match takes nobody.
  Each header and cell has its column's width in every language (the font a size or two smaller where
  the text is long); a long name is cut with "…". The side panel shows the
  map and weather on one line, the mode under them; a card's mode tag widens for a long mode
  name and its map name runs up to the votes. `scripts/rooms-start/check.sh` checks, in every
  language, the list, a room in each phase and hint, and the create window: no text cut by
  its field, no two on one line meeting (`ROOMS OVERLAP` lines), 5% of the width to spare.
- **The list's side panel: who is in the room** (the owner's of 2026-10-20: "down there is
  enough space for a list of players", "below state"; "it should also show a player level in
  room people list preview"; "make sure we properly handle long names"):
  - Below State: the chosen room's members, each with its equipment level (the room view's)
    in a column of its own, then its name. Grey while its game is gone (`away`), red with the
    red mark when its kit or gear cannot play, white for the player itself, gold in the room's
    match. Never who plays on which side, in any mode or state (the owner's of 2026-11-13:
    "it should always be like at voting", "just what players are in the game"): the server
    tells no side (the row's side field is always 0), and while the room plays, its players
    are where they are at its vote, those in the match gold.
  - Up to 20, in two columns in the room's order. Rows share the space (12 to 22 high, the
    font 12 to 14); the map's render is made up to 60 lower for a full room; nothing goes
    past the panel.
  - **Long names** (up to 63 bytes, Cyrillic and other wide letters): the list gets them whole;
    a name too wide for its place is cut by its width in the panel's own font and ends with
    "…" (the game's bold Calibri has it); the level is never covered. The room view's names
    the same way, its "(owner)" kept whole; the state's rows cut a name past 32 bytes and end
    it with "…". No hover with the full name (the movie's lists have no tooltips).
  - **"(owner)" only in a private room** (the owner, 2026-11-15: "we should also remove from
    public lobbies (which can now only be created from PLAY) the (owner) tag", "since there are
    no room owners right now"): the room view names its creator in a room with a PIN alone.
  - Anyone may ask, of any room, a room with a PIN too: names are no secret (a PIN keeps
    the door, not the names). Asked when a room is chosen, then every 3 s, whatever else the
    window polls (in a room or a queue too). In the room's window the movie asks for its own
    room's, for the whole names of a right-click there.
  - **Friends and clan:** not marked. The owner's: only "in exactly the same way it would
    have been done before rooms by original developers", and the original game marks no
    friend or clan member in any of its player lists (the results list: the player yellow
    0xF1E545, its squad green 0xB3EA97, the enemy squad's icon red; the squad list: the
    leader yellow; the friends and clan lists, the rankings and the lobby chat: no friend or
    clan colour; a clan shows only as its "[tag] " before a name in chat and in the friends
    list). Sources: the 0.26g movie's `PlayerListRenderer.updateData`,
    `SquadListRender`, `FriendListRender.updateText`, `ClanListRenderer`,
    `RankingItemRenderer`, `LobbyChat.get_styled_text`, `Colors`; `VictoryScreen.showContextMenu`
    hard-codes "not a friend".
- **A player's equipment from the rooms' lists** (the owner's of 2026-10-20: "after match in
  match overview you can rmb to see the players equipments", wanted in the rooms' lists too):
  a right-click on a member, in the list's side panel or in the room's window, opens the game's
  right-click menu with "Show player's information" and the game's own window with its kits,
  as the Rankings do (`player_gear.md`). The results screen itself opens that window on a
  double-click (its right-click menu has no such item). Any member, online or not. Only a
  member of a room now is answered by account (`GEAR_BY_ACCOUNT`): an account in no room
  gives nothing, so account ids cannot be walked for anyone's kits. A place of the room's
  window from an older list (a member came or went since) gives nothing. The window's title is
  the whole name (from the room's member rows), not the state's cut one.
- **Player actions in rooms and rankings:** the same menu also offers Add/Remove friend,
  the two chat mute entries ([chat-mute.md](chat-mute.md)), Send message, and Invite to squad
  when the local player leads a squad with space and the target is not already in it. Your own
  entry only offers information. The room UI harness checks the menu.
- **Deferred:**
  - **The list's counts** (the owner's of 2026-10-18: after rooms are solid): "Full · N in
    queue" on a full room, and totals in the list's header ("12 rooms · 87 players · 9
    waiting").
  - **A countdown in the last 10 s before a room's match** (the owner's of 2026-10-20, waiting
    for the owner's pick of a sound):
    - "for the last 10 seconds, can we have some count down timer", rising in pitch; "we need
      sounds from game, not something random". The candidate: 0.46's `ui_sounds/countdown_start`
      (its UI sound 20, 4.25 s of ticks; the owner: "we can most likely use that"). Mixes of
      game sounds were made to listen to (pips, rising pips or clicks, with or without
      `countdown_start` and a chime).
    - The owner: "if we don't have chime at the end, we should have it when match starts to
      load". The game plays the chime (UI sound 15, `match_selection_complete`) in
      `LobbyMenu.set_mm_sync_state`, from `lobby_menu::set_match_making_status` (0x2252D0) on
      0x85 status 1 place 0 ("match found"). The lobby sends that to a room's players too when
      their match is seated (`play.rs` `queue_status`, `waiting(0, 0, now)`), so it LIKELY
      still plays with rooms (the owner: "it used to play on search, not sure this happens
      still with rooms"): to check in the game.
    - How: the new sounds into `gameplay/ui_sounds` (ids 19 and up) by a content edit; the rooms
      window plays them by id (`sound_play`), driven from one end time each frame; a big 10...1
      over the lobby; stopped at once when the vote stops.
