# A player's equipment from the Rankings (and the rooms' lists)

The rules the code follows. Code: `LobbyMenu` (`showPlayerInfoMenu`, the ask in flight, and
`takePlayerInfo` first in `fill_victory_screen_player`) and `PlayerRanking` (`onPlayerRightClick`) in
`flash/lobby_menu/src` ([lobby-source.md](lobby-source.md)); the lobby's
`servers/lobby-server/src/v026g/gear.rs`; the wire `lobby::GEAR_BY_PLACE`. The owner's rules,
2026-10-20: "after match in match overview you can rmb to see the players equipments", "you
should be able to go to rankings and rmb to do the same", "for every single player".

- **What the results screen does (the game's own, unchanged):** a **double-click** on a row
  ("Double click to show information", `show_player_info_hint`) asks for that player's kits
  (`victory_screen_request_player_data` → `3D 00 <row> <match>`); the answer (`93`) opens the
  game's "Information about the player:" window (`player_info`, its kits and items, a tab a
  kit). Its right-click menu has Add to friends, Add to ignore, Report and Compliment, no
  equipment item (`VictoryScreen.showContextMenu`). srp answers the double-click for players of
  a match it keeps (`rewards.rs` `player_details`, the kits as the match left them).
- **Rankings:** a right-click on any row (Top 100 and My place, any page, the player's own row,
  the own place under the list) opens the game's right-click menu (as the results screen's) with
  one item, the game's own "Show player's information" (`show_player_info_button_hint`, every
  language). It opens the same window as the results screen, with that player's name.
- **Every player:** online or not, never signed in since a restart, with no match ever, the
  asker itself: the server answers from the account as it is now (srp.db, kept in memory).
  Kits as they are now, not as some match left them.
- **Which player:** the request names the row's place (`3D 00 <GEAR_BY_PLACE> <place>`, as the
  History's "Watch replay" names its match). The server keeps, for each player's session, its last
  8 ranking pages as sent (the first place, the account of each row): a place is the account the
  newest kept page with it showed there, however the ranking moved since, so a tab the movie
  keeps (Top 100 while "My place" was asked, or the other way) is what it showed. The own place
  under the list is the asker itself (kept as a page of one row when the page opens). A place no
  kept page has (rows of the sign-in's pushes): the ranking's now.
- **Which answer:** a `93` carries nothing of the player it is about, so the movie has one ask
  in flight at a time: an ask made meanwhile waits, the answer to the older one is then dropped
  and the newest goes; an ask not answered in 3 s (no such place) is given up. While the results
  screen shows, every `93` is its own (the screen is modal; an ask of ours from before it opened
  is given up).
- **Nothing to show** (no such place or account): no answer, no window (the game has no "nothing
  to show" message for `93`).
- **The rooms' lists** use the same menu and window (`LobbyMenu.showPlayerInfoMenu`; `rooms.md`): a member of the Rooms list's side panel by its account (`GEAR_BY_ACCOUNT`; only a member of a room now is answered), a member of the asker's own room by its place and the state's serial (`GEAR_IN_ROOM`).
- **Older movies:** never ask. An older server does not answer (no window opens).
- **Release:** a lobby movie (resources.db patch) and the server; the server first. The Skills
  button adds the dictionaries (`st_srp_points_spent`).
- **The site** shows the same window's contents on a player's page (the stats page's Equipment
  tab, `GET /api/history/player/kits`, [match_history.md](match_history.md)): made from the same
  account body (`wire::account_body`), for a player the site shows (one with a public match).

## The player's skills

The owner, 2026-12-06: "ppl skills can go into the game" (the site's player page has a Skills tab).

- **What it shows:** the window gets a **Skills** button left of Close (the two centred where Close
  was; `st_srp_skills`). It opens that player's skills window beside the information window, the
  two in the middle of the screen as one: the lobby movie's own skills window (`CharWindow`,
  `CharWindow.othersWindow`) on the tree the exe gave the own one, with that player's ranks, the
  points per skill, its tabs, the branches' progress and the excluded skills' red locks as the own
  window draws them, and "Points spent" (`st_srp_points_spent`, every language) with their sum where
  the own window shows the points left. Read only: no Confirm, Cancel or reset, and no click spends
  or takes back (the window calls the exe for nothing). Its close button or the Skills button again
  hides it; closing the information window closes both.
- **No builds' row** (the owner, 2026-12-07: "no need to show skill builds at all when checking
  other players"): the window has none of the own window's builds' row (`skill-loadouts.md`), its
  tree where the stock window has it (`CharWindow.makeBuildBar` makes nothing for it). The own
  builds (`SkillBuilds`) are the viewer's: the window neither reads them nor listens to them. Until
  2026-12-07 it drew the viewer's builds there and its clicks were the viewer's own (a tab chose the
  viewer's build, the picker named the viewer's build: both requests act on the asker, as they must
  for the own window), and it took the own window's `SkillBuilds.changed` (the owner's test: "I can
  change other player skill icon").
- **Which build:** the account's skills as they are now (`Account::skills`), the set its own skills
  window gets (`8C`) and the site's Skills tab reads (`g26_skills`): the build in effect. Also for a
  results screen's row (its kits as the match left them, its skills as they are now); a bot's row
  has none, and its window no Skills button.
- **The wire:** right before each `93` of a player's kits (Rankings, the rooms' lists, the room's
  window, a results screen's row), srp sends a `91`: the header `G1;<n>` at 2 097 600 000
  (`lobby::PLAYER_SKILLS_PLACE`; srp's own, a `3B` there is not answered), `n` the skills with
  points, then `<skill>.<points>,...` at the next places, as many to a row as its 63 bytes hold
  (`lobby::player_skills`). A `93` names nobody, so the movie gives the rows to the next `93` it
  takes (`PlayerSkills`, from `PlayerRanking.fillPlayers`, claimed in
  `LobbyMenu.fill_victory_screen_player`; the results screen keeps them with the row's kits).
- **Read once, at the boundary:** a header of another version, a count the rows do not have, an
  entry that is not two numbers, 0 points or a skill twice gives nothing; ranks of a skill this
  tree has not, or more points than the skill takes, give no window (`othersWindow` returns none):
  the button is not shown rather than a wrong tree.
- **Older movies and servers:** an older movie takes the rows as the removed "matches now" window's
  and draws nothing; an older server sends none, and the window has no Skills button.
- **Skill loadouts (#3328):** `Account::skills()` is the active loadout's build. The information
  window shows the account's kits now, which are the active loadout's, so that build's ranks are
  the ones sent (`gear.rs` `send_skills_of`).
- Checks: `cargo:survarium` (`a_players_skills_are_a_header_and_rows_of_ranks`), `cargo:lobby-server`
  (`gear_tests::a_players_skills_come_right_before_its_kits`; a results screen's row in
  `core_tests`), the Ruffle harness `player-skills` (`scripts/player-skills/`; no builds' row, no
  picker, no build chosen, no request, the own window's listener kept).
