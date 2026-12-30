# Lobby, the social side: the screen's interface and parts

Chat, friends, squad and invites, clans, the Players page, a player's
information, rooms, the search and loading panels, and the message boxes of
`lobby_menu`. The movie's whole list of calls is the lobby-frame note's. This
note says which of them feed these parts.

Read 2026-12-29 from the ActionScript, the converted panels, the 0.26g
executable (addresses are its VAs, base 0x10000), the patches, the server's
row writers and the art of a built `lobby_menu.swf`. Nothing was run. The
rooms' rows and rules were read again, against the server's writers, when
their model was written (`src/native/lobby_menu/rooms`, SO1).

Paths: `flash/` is `srp-026g/flash/lobby_menu/src/survarium/`, `panels/` is
`srp-026g/client-ui/panels/src/lobby_menu/`. Line ranges are inclusive.

Three facts shape everything below:

- **Rooms have no call of their own.** All their data comes as rows of
  `root.ranking_set_data`, told apart by the first row's `place`. All their
  requests go out as `request_players_range(start, count)`, but a create,
  which is `find_players(text)`.
- **The stock executable makes every call here.** No patch calls a social
  path. Patches only hook around two of them (patch 58 drops lines of the
  match chat, the timing patch logs `ranking_set_data`).
- **There are no voice controls in the lobby movie.** They are the HUD's and
  the main menu's.

## Calls in

### Chat

The executable's `chat_handler` drives the lobby's movie and the HUD's with
the same code. Its byte +0Dh is 0 while the movie is the lobby's.

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.chat` (read), then its member `send_function` (set) | a function object | 0x209493, `chat_handler::set_mode` | Binds sending. The host answers the read and turns the set into `Connection::Chat`; the movie then calls `skhidChat` |
| `root.set_channels` | Array of 10 `{id: uint, color: String}` | 0x208313 | The colour style of each channel: 2 `Red`, 8 `Green`, all others `White`. The first is id 0, no channel |
| `root.add_tab` | `{name: String, closable: Bool, channel_to_send: uint, id: uint, save_history: Bool, icon: uint, channels: Array of uint}` | 0x209A39, `add_new_tab` | A chat window (hidden) and its tab in the bottom bar. `icon` is not read. A known id is ignored |
| `root.remove_tab` | uint id | 0x209FC3 private, 0x20A09A squad, 0x20A171 clan, 0x20A241 clan team (0x209529 and 0x20957A are the HUD's) | Removes window and tab |
| `root.focus_tab` | uint id | 0x209D0E, 0x209E6E: a private talk is opened or found | Selects the tab, shows its window. Right after it the game gives the chat the keys by itself |
| `root.focus_chat` | Bool | 0x209B91 with `false`. The `true` calls (0x209D6A, 0x209EC9, 0x28C0C7, 0x28C889) are skipped while the movie is the lobby's | Takes the keys from the chat: at Esc, and as the answer to every `chat_enter_cancel` (0x28C91F) |
| `root.add_chat_message` | `{name, abbr, type: uint, color: String, tab_id: uint, text}`; `color` only with the player's own name (`Yellow`), the clan's news (`Blue`) and its message of the day (`Green`), which come on channel 3 in a name of the game's words; `tab_id` on channel 4, always | 0x2091AC, `add_message` | One line |
| `root.set_local_player` | String | 0x209AFA | The own name, whose lines are gold |
| `root.finish_typing_message` | none | 0x208940: Enter (binding 45h) or keypad Enter while the chat has the keys | Sends the active window's input |
| `root.next_tab`, `root.previous_tab` | none | 0x20890D, 0x2088E5: binding 46h (Tab), with left Shift back, not with left Alt | The next or previous tab, wrapping |
| `root.active_tab_id` | none, returns uint | 0x208A35 (a private line is sent), 0x208F36 (its echo) | The host asks it as `Query::ActiveTab` |
| `root.is_typing` | none, returns Bool | 0x26CFBB, the lobby's keys | The host asks it as `Query::Typing`, after it finishes pending layout |

Tab ids: 0 squad (channel 8), 1 general (channels 1, 4, 2), 2 clan (3),
5 clan team (9), 6 and up a private talk each (channel 4, no `channels`,
closable). 1,000,000 is the room's, which the movie adds itself. What a tab
shows is a constant of the executable (0xA74A1C, 0xA74A98 to 0xA74AB8; the
squad's is channel 8 alone in the lobby). The game gives a tab again without
looking whether it is there (the lobby's after a match, the clan's at each word
of the clan), and takes away the squad's when there is none.

`root.add_chat_recent` (0x20936C) is sent for each line in the lobby. The
movie never had it. `ui/exchange.rs` answers it with nothing. A screen must
accept and ignore it.

### Friends, squad, invites

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.set_friends_list` | Array of `{id: uint, abbr, name, icon: int, status: uint}`; status 0 lobby, 1 match or range, 2 offline: our server has no other | 0x28B8AB, at `A3 07` and `A3 09` | The list, the online count on the bottom button, the status dots of private talks, every "is a friend" question |
| `root.set_ignored_list` | Array of `{id: uint, name, icon: int}` | 0x28BB89, `A3 08` | The ignored list. Bit 31 of `id` marks "muted, shown as a placeholder" |
| `root.fill_players_search` | Array of `{id: uint, name, abbr}` | 0x28BE82, `A3 06` | The result of the last search, for whichever search box asked |
| `root.add_important_message` | see below | 0x2264AC, 0x226777, 0x226B0E, 0x226D1E, 0x2270B9, 0x2767C3 | A friend request, an invite, or a notification |
| `root.remove_important_message` | uint id | 0x28C616, the first thing an answer to it does | Takes the request or invite away. An answer to one that is gone does nothing more |
| `root.set_squad_player` | uint index, String name, uint id, Bool ready | 0x227C50 | A place of the squad, the leader's 0. The movie's 5th and 6th parameters are never sent |
| `root.set_squad_player_type` | uint index, uint type, uint weapon item id | 0x222530, 0x22313B | A member's level arrow and gun picture. The index is not the place: 0 is the player's own, sent only while it leads (0x2223CC), 1 its mate's, 2 that of a mate who left before the answer |
| `root.remove_squad_player` | uint index, 0 to 2 | 0x2278FE, 0x22794F, 0x2279A0 | Empties a place. Sent three times before each refill |
| `root.set_squad_commander_mode` | Bool | 0x227A03, 0x221BF6 | Who may invite and, for rooms, who may choose. In a refill between the empty places and the members; `true` too without a squad |
| `root.show_squad` | Bool | 0x22780C | Nothing: the function is empty |
| `root.show_friends_toggle` | none | 0x26CD67, the friends key (F) | Opens or closes the friends list, unless a box or a typing item list is up |

`add_important_message` by `type`. The first five carry `sender_name` and
`message_body` made by the executable, not the server's raw text.

| Type | Fields besides `type` | Goes to |
| ---: | --- | --- |
| 0 | `id`, `sender_name`, `message_body` | The friends list, as a request row |
| 1 | the same | The invite list: squad |
| 3, 4 | the same | The invite list: clan, clan team |
| 2 | `id`, `level`, `faction_id`, `sender_name`, `message_body` | Notification and unlock box (not this lane) |
| 6 | `nickname`, `level`, `reward`, `reward_type` | Notification (not this lane) |
| 8 | `skill_level`, `reward_type`, `reward_id`, `reward_amount` | Notification and level box (not this lane) |
| 7 | nothing else | Premium activated: the server never causes it. The movie would list an invite without a name |

### Clans

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.set_clan_window_state` | uint 0 to 4 | 0x2A1063 | 0 no clan, 1 founding, 2 agreed to a founding, 3 member, 4 commander. The first call of every word on the clan (below). Chooses the window's half; the tag before the own name in the top bar |
| `root.set_clan_name` | String name, String tag | 0x2A1158 | Titles, both inputs, the top bar's tag |
| `root.set_clan_players_list` | founding: Array of `{name, status: uint 0 accepted, 1 refused, 2 waiting}`; clan: Array of `{name, id: uint, rank: String, default_rank: Bool, level: uint, status: String, online: Bool}` | 0x2A03A5, 0x2A083B | The invited, or the members. Which of the two shapes it is follows the window's state |
| `root.set_clan_progress` | 5 uint: minimum, maximum, current, most members, level | 0x2A15C7 | The level, its bar and tip, the member count. Not sent when a member comes or goes, so the movie's count stood still then |
| `root.set_clan_manage_permissions` | `{invite_permission, kick_permission, change_rank_permission, daily_message_permission, battle_commander_permission}`, Bools | 0x2A141A | The own rights: which buttons are on |
| `root.set_clan_ranks` | Array of `{name, the five permissions, default: Bool, id: uint}`, Bool free slots | 0x2A0E7E | The ranks, the highest first. `id` is the place in the list (0x2A0DDA). A default rank's name is the tail of a text key |
| `root.set_clan_daily_message` | String | 0x2A1648 | The daily message |
| `root.set_clan_reservation_enabled` | Bool | 0x2A10C6 | "Reserve" on: the last answers on both names were good. The game keeps an answer while the name is typed on |
| `root.set_clan_creation_enabled` | Bool | 0x2A0FFC | "Register" on: paid, and as many accepted as are needed |
| `root.set_clan_registration_paid` | Bool | 0x2A0EF7 | Paid: the payment row off |
| `root.set_clan_creation_money_collected` | uint | 0x2A0F2E | Paid so far |
| `root.set_clan_creation_cost` | uint | 0x2250C9 | The price |
| `root.set_clan_ready_players` | uint accepted, uint needed | 0x2A0958 | "n/m" over the invited |
| `root.handle_clan_name_validation`, `root.handle_clan_abbreviation_validation` | Bool, String asked, String reason | 0x2A008B, 0x2A018B | Stops the spinner. The reason is meant to show, and cannot (below) |
| `root.fill_clan_team` | Array of `{name, status: uint 0 commander, 1 line-up, 2 reserve, 3 applications, ready: Bool}` | 0x2A18AE | The clan team |
| `root.show_clan_match_window` | Bool in the call, no parameter in the movie | 0x2A1921, from an accepted team invite (0x28C799), before the server has answered | Chooses the clan match and opens the team window |

What each message of the server becomes (`read_clan_info`, 0x271FD0), in this
order and without a frame in between:

| Word | Calls |
| --- | --- |
| No clan: as the window opens, and when one ends | state 0, empty name, ready players, empty list, not paid, 0 collected, empty daily message, "Register" off. The game forgets both names it checked, so the form starts over |
| A registration, whole at every change | state 1 or 2, those asked with the founder, ready players, paid, collected, "Register", name |
| The whole clan: to who comes to it, at a new leader, a new level, a window opened | state 3 or 4, members, ranks, the own rights, progress, name |
| Its members: one came, went, changed rank, came on or went off | state, members, rights |
| Its ranks. The members follow when one was made or removed | ranks, rights |
| The daily message, the team | one call each |

To who is in no clan the server says nothing at the sign-in: the window is locked
until it has asked. A refusal is a box without an id (`84 49`, 0x21DD6F) and names
no request.

### Players page, a player's information, rooms

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.ranking_set_data` | Array of `{place: uint, nickname: String, ranking: uint, ranking_diff: int}` | 0x22744F, `fill_players_rating_page` | A page of players, or one of ten kinds of answers (below) |
| `root.ranking_set_player` | one such object | 0x227681 | The own place |
| `root.ranking_set_players_total_count` | uint | 0x227730 | The count of players |
| `root.fill_victory_screen_player` | Array of kits `{name, level, state, item_slots, artifact_slots, items}` | 0x29ED17 | The answer to the one information ask in flight; else the results screen's |
| `root.set_account_name` | String | 0x223895 | The own name, and for rooms a sign-in: the create form is asked again, another account's is dropped |
| `root.set_equipment_level` | uint | stock | For rooms the own level: the form is asked again |
| `root.set_play_button_enabled` | Bool | 0x21FB0C | For rooms the start signal: polls begin at the first one. Play is the rooms' Leave while in a room or a queue |
| `root.show_victory_screen` | none | stock | For rooms: the match is over, the room's window opens under the results |

`ranking` is the kills with the favourite weapon, and
`ranking - ranking_diff` its item id. It is no rating.

The rows of `ranking_set_data` by the first row's `place`:

| `place` | What | Owner |
| --- | --- | --- |
| 2,060,000,000 to 2,079,999,999 | Rooms | this lane |
| 2,097,600,000 | A player's skills (`G1`), right before its kits | this lane |
| 2,085,000,000 | The shooting range | another lane |
| 2,090,000,000 to 2,090,000,099 | Presets and why Play is off | another lane; rooms and Play read it |
| 2,094,000,000 to 2,094,000,002 | Names of items and loadouts | another lane; the information window reads it |
| 2,096,000,000 | "Hide owned" | another lane |
| 2,097,000,000 to 2,097,000,099 | Faces | another lane |
| 2,097,500,000 and 2,097,500,001 | Answers to a shown guess, reroll previews | another lane |
| 2,200,000,000 | A replay's download, `R1;` | another lane |
| anywhere else from 2,000,000,000 | Nothing: the server answers no other address | nobody |
| below | A page of players | this lane |

An empty Array is a page too: the answer to a range past the end.

The rooms' rows, `S1;<kind>;...` split at `;` (the contract is `lobby.md`
2.16.3, the writers are `crates/survarium/src/v026g/lobby/rooms.rs`). The
places of an answer count up from the start it was asked at, and each kind has
one start:

| Kind | Rows after the head | Answer to |
| --- | --- | --- |
| `L` | one per listed room, 14 fields | the list |
| `R` | in this order `X`, `C` cards, `P` members, `A` teams, `B` bots, `S` squads, `J` join, `W` switch, `L` last match, `Z` own players. `L` is always there, `A` in every private room and in no other, `X` with the codes 18, 20 and 22 alone | the state, in a room |
| `N` | `X`, as above | the state, in no room |
| `M` | one per map of the pool, 8 fields | a pool page |
| `F` | `E;<chunk>;<bits>` | the last room made |
| `G` | two per member | who is in a room; at 2,060,300,000 whichever room was asked |
| `O` | none | whether a loadout is offered |
| `K` | none | a PIN was taken |
| `B` | none | map bits were taken. Only older movies ask: the screen refuses it |
| `Y` | one per friend in a room | the friends' rooms |

The server puts `_` for a `;` in the names of `P`, `W` and `L`, and cuts them
at 32 bytes with a `…` at the end. Only a name of `G` is whole and holds what
it likes: it has a row of its own.

### Search, loading, boxes

| Path | Arguments | Sent by | Effect |
| --- | --- | --- | --- |
| `root.show_match_making` | Bool | 0x220700 | Shows or hides the search panel. Not shown to a room's member, nor for 5 to 10 s after a rooms request |
| `root.set_mm_sync_state` | String; or String, uint | 0x225345 (match found); 0x22545D (squad not ready) | The panel's text instead of the search; a found match locks the inventory and closes the box up |
| `root.set_mm_current_time` | uint seconds | 0x2254BB | The clock |
| `root.set_mm_search_properties` | Array of 20 `{level, value}` | 0x225644 | Three columns by equipment level |
| `root.set_mm_search_range` | 2 uint | 0x225744 | The lit columns |
| `root.allow_match_making_settings` | Bool | 0x220760 | Turns the panel under Play on or off |
| `root.set_loading_level` | uint picture id | 0x2204E6 | The loading screen with the map's picture; closes windows and boxes |
| `root.set_mm_level` | String map, String mode, uint icon | 0x2205E2 | Its titles and mode icon |
| `root.set_mm_description` | String | 0x220645 | Its hint |
| `root.set_mm_percent` | uint | 0x2209CB | Its bar |
| `root.show_loading_screen` | Bool | 0x2203D0 | Shows it, or lets its picture go |
| `root.show_system_message` | Number id, String type, String text (an object for `quest_message`) | 18 sites, 0x21DAE2 to 0x2A2AF4 | A box. The executable sends three types: `debug` (text and OK), `ask_system_message` (OK and Cancel, answered by id), `quest_message` (a notification) |
| `root.has_active_window`, `root.close_active_window`, `root.get_mouse_over`, `root.set_localization_data` | | | The frame's. Every window here takes part in the first two |

Ids answered by `ask_system_message`: 215 and 218 leave, disband or cancel a
clan, 216 promote to commander, 219 expel a member.

In the old movie, never called (social ones only):

- Chat: `show_chat`, `set_mode`, `clear_channel`, `start_message`.
- Squad: `add_squad_invite` (so the bottom bar's invites are always empty).
- Clans: `set_clan_players_required`, `handle_daily_message_validation`,
  `checkbox_tournament_match_clicked` (the executable has the name only as a
  callback).
- Search and loading: `set_mm_average_time`, `set_mm_place`, `set_mm_progress`,
  `set_mm_mode`, `set_mm_players`, `set_mm_status`, `add_mm_player`,
  `remove_mm_player`, `apply_mm_players`, `switch_mm_to_def`,
  `switch_mm_to_loading`.
- Boxes and names: `close_system_message`, `set_change_name_properties`,
  `name_change_answer`, `set_admin_message`, `show_player_info` (the movie's
  own use only).

## Calls out

Arguments are as the host checks them (`src/game/lobby.rs`, `METHODS`, and
`src/game.rs` for `skhidChat`). Everything but `skhidChat` is a notice without
an answer.

| Name | Arguments | When |
| --- | --- | --- |
| `skhidChat` | String text, uint channel, and for channel 4 the uint tab id; returns Bool | A line is sent. `true` empties the input. Channels 1, 3, 4 to 10. In the movie it is `send_function(input, channel)` |
| `chat_enter_start`, `chat_enter_cancel` | none | The input or the history of a chat window takes or loses the keys. The game then sends all keys to the chat handler, or stops. The game ignores a repeated one (0x209B56). A missing cancel leaves the keys with the chat |
| `chat_tab_close` | uint tab id | The cross of a private talk. The game answers with `remove_tab`. For a talk it has not it copies from behind its list and crashes (0x209F60): never twice |
| `start_friend_message` | String name | "Send message" in any menu. The game answers with `add_tab` and `focus_tab` |
| `add_friend` | uint id | A found player's menu |
| `add_friend_name` | String | Chat's, Players', rooms' and the results' menus |
| `remove_friend` | uint id | Friend's row, Players' and rooms' menus |
| `add_ignore`, `remove_ignored` | uint id | Friend's or found player's row; ignored row |
| `add_ignore_name` | String | Chat's and the results' menus |
| `find_players` | String | A name of 3 letters or more in a search box; `S1C;...` makes a room |
| `comment_about_user` | String name, uint kind, uint value | A claim: kind 1, value 1 to 4. A compliment, from the results: kind 2, value 1 to 3. Mute: kind 254, value 0 off, 1 hidden, 2 placeholder |
| `invite_to_squad` | String name | Menus and the squad's search |
| `remove_from_squad` | uint id | Squad row, commander only |
| `leave_squad`, `disband_squad` | none | Squad row |
| `important_message_read` | uint id, uint answer (0 accept, 1 decline), uint type | A friend request's or an invite's buttons. Esc and Hide send nothing |
| `clan_window_opened`, `clan_members_tab_opened`, `clan_team_window_opened` | none | Opened: the game asks for fresh data |
| `subsystem_activated` | String `Clan` or `Rating` | The window opened by the player |
| `request_clan_name_validation`, `request_clan_abbreviation_validation` | String | Every change of the input |
| `reserve_clan_name` | String, String | Reserve. Dropped without a word while the player waits for a match (0x273150), as are paying, registering and inviting |
| `buy_clan_registration` | uint amount | Pay |
| `create_clan`, `cancel_clan_registration`, `leave_clan`, `disband_clan` | none | Their buttons |
| `invite_player_to_clan` | String | Create's button, manage's search, friend's menu |
| `rank_up_member`, `rank_down_member` | uint id | Manage |
| `kick_member` | uint id, String name | Manage |
| `clan_create_rank` | String | Enter or a click elsewhere after typing a new rank. The game sends no empty name |
| `clan_remove_rank` | uint index in the list, which is the rank's id | Settings |
| `update_invite_permission`, `update_kick_permission`, `update_change_rank_permission`, `update_daily_message_permission`, `update_battle_commander_permission` | uint rank id, Bool | A right's check box |
| `update_daily_message` | String, 250 letters at most, of which the server keeps 245 | Enter in the message. The game sends no empty one (0x2A2537), so none can be taken away |
| `create_clan_team`, `request_to_join_clan_team`, `leave_clan_team`, `disband_clan_team`, `oust_commander` | none | Team window |
| `invite_player_to_clan_team`, `remove_team_member`, `set_another_clan_team_commander` | String name | Team window |
| `change_status_clan_team_member` | String name, uint role 1 or 2 | Team window |
| `checkbox_tournament_match_clicked` | Bool | PvP or clan match chosen under Play |
| `clan_match_closed` | none | The team window closed |
| `request_players_range` | uint start, uint count | A page of players; every rooms request (table below) |
| `victory_screen_request_player_data` | uint how, uint who | "Show player's information". How: 0xFFFFFF03 a place of the ranking, 0xFFFFFF02 an account, 0xFFFFFF04 a place of the own room with its serial |
| `system_message_clicked` | uint id, Bool | A box of the game answered |
| `system_message_ok_clicked` | uint id | A box's OK |
| `set_mouse_cursor` | uint | Over a chat window: 7 move, 8 and 9 resize, 1 arrow |
| `sound_play` | uint | 0 click, 1 hover, 4 key, 8 delete, 5 a private line in another tab, 6 an important message and the vote's last 10 s, 13 a box, 15 match found, 16 squad panel |

Sent by the movie and unknown to the executable, so without effect:
`ask_join_game`, `cancel_player_clan_ivite`, `hide_chat_button`,
`leave_queue`, `announce_ok_clicked`, `subsystem_deactivated`. The host's
table still lists them. A screen drops them.

Requests of rooms, all `request_players_range`, from 2,060,000,000:

| Offset | What |
| --- | --- |
| 0, count 32 | The list |
| 1 | The state |
| 2, 6, 7, 8 | Leave, Play, leave the queue, join the match |
| 9 | The last room made |
| 10 + page, count 255 | The pool |
| 30 | The room's chat is up: its last lines |
| 40 | The friends' rooms |
| 41 | Start |
| 50 + card | A vote |
| 100 + place + 20 × (serial mod 495) | Turn a member out |
| 10,000 + PIN | The PIN for the next join |
| 20,000 + place + 20 × (serial mod 495) | Move a member to the other team |
| 100,000 + key | Join |
| 200,000 + key | Queue |
| 300,000 + key | A room's members |
| 400,000 + key (0 for Play) | Is a loadout offered |
| 500,000 + 100,000 × (preset - 1) + key | Put the preset on, then join or queue |

A create is `find_players("S1C;<P or B><PIN>;<hex of picked maps>[;<size>[;<version>]]")`.

## Parts

Regions are for 1920 x 1080, where the lobby's scale is 1. They follow from
the layout code and the art's bounds and were not measured on a frame. Below
an aspect of 1.85 the scale is width / 1920, above it height / 1080.

| Part | Region (x, y, w, h) |
| --- | --- |
| Friends | 55, 611, 280, 414 |
| Squad | -5, 171, 94, up to 214 (its search 280 wide at its right) |
| Invites | under the squad, 103 wide |
| Chat window | 550 wide, about 510 high, its corner 40 and 70 from the bottom right, 30 up and left for each next one |
| Chat tabs | bottom 45 pixels, from x 218 |
| Clan | 1228, 123, 580, 902 |
| Clan team | centred, 336 wide, over the bottom bar |
| Players | 551, 159, 817, 761 |
| Rooms | 112, 135, 1705, 900 |
| Loading | the whole stage |
| Search | under Play, 227 x 151 |

### Chat window

Shows one tab's lines, its name, a status dot for a private talk, an input,
a cross for a private talk, and Hide. It can be moved and resized.

- ActionScript: `chat/Chat.as` 1-595 (lines, tabs, styles, name links),
  `chat/LobbyChat.as` 1-1050 (windows, focus, menu), `chat/LobbyChatTab.as`
  1-679 (one window), `controls/SrvTextInput.as` 1-143, `controls/FixedTextDots.as`
  1-82, `SrvChatTab.as`.
- Rust: `panels/chat.rs` 3-1052, 1053-3101, 3102-4546; skin
  `panels/symbols.rs` 29072-29249.
- In: every chat call, `set_friends_list` (dots, and a talk's input is off
  while the friend is offline), `set_loading_level` (the chat goes on top).
- Out: `skhidChat`, `chat_enter_start`, `chat_enter_cancel`, `chat_tab_close`,
  `set_mouse_cursor`, `sound_play`, the name menu's calls.
- Art: `SrvChatTab` with `TextInputSkinnedChat`, `ChatTextArea`,
  `FixedTextInChatTab`, `CloseButtonDef`, `HideButtonDef`,
  `button_resize_chat` (twice, one mirrored), `status_indicator` (frames
  `online`, `offline`), `SrvScrollBarSkinned`, unnamed sprites `back`,
  `dragger0`, `dragger1`, `enterArrow`, `icon`.

What players rely on:

- A line is `HH:MM:SS [tag] name: text`, each piece in its style. The own
  name is gold and bold, an unknown name light grey, tags `[admin]` and `[VG]`
  have colours of their own.
- Channels 11 and 12 are kept lines of 1 and 10: their text starts with an age
  in seconds, and the line shows the time it was said. One without an age is
  dropped.
- A window keeps 180 rows: over that, a line goes for each row too many, and a
  line can have several. A new line scrolls to the end only if the reader
  was there.
- A name is a link that carries a number, never the name. The last 2,048
  senders are kept.
- Left click on a name puts `name, ` into that window's input. Right click
  opens the menu. The menu follows the button of its own click. The own name
  does nothing, nor the "System" of channel 2.
- A line comes with a sound only in a talk whose window has not the focus.
- A window chosen by its tab, the Tab key or the game begins with an empty input.
- Minimum 350 x 210, maximum 900 wide. Heights snap to whole lines of
  `(ceil(15 / scale) + 2) x 1.207`.
- The window stays inside the stage while dragged. The top 50 units drag it.

Dead: `tabs_group_id` and modes (the game never sends a group), the text kept
in `_messages` (written, never read, grows without end), `updated`,
`bool_save_history`, `setMode`, `clearTabs`, `srartMessage`, `onClose` with
`hide_chat_button`, the four menu functions of `LobbyChatTab`, submit on key
code 150 (no key gives it).

### Chat tabs in the bottom bar

One tab for each window, two arrows when they do not fit, a blink for a line
in a hidden window.

- ActionScript: `controls/ButtonBarBottom.as` 1-279, `buttons/BottomTab.as`
  1-233, `buttons/ButtonBlink.as` 1-33, and of `controls/BottomPanel.as` lines
  263-444 and 1650-1692.
- Rust: `panels/controls.rs` 3142-3702 and 3-3141, `panels/buttons.rs` 3-328,
  368-418; skin `panels/symbols.rs` 1756-1874.
- In: `add_tab`, `remove_tab`, `focus_tab`, `next_tab`, `previous_tab`.
- Art: `SrvButtonBarBottom`, `ButtonChatTabBottom` (102 frames, `blink` from
  81), `ButtonBottomInviteArrow`.

Rules: tabs by id, the room's right after the general one. A press on a tab
shows a hidden window, raises one that is covered, hides one on top. "On top"
is decided as the button goes down, by what is really drawn over the window
(`placeOf`, `shownOver`). A new tab grows from 82 to 146 wide, 25 a frame.
A press in the inventory puts all chat windows under it.

Dead: `BottomPanel.as` 210-261 and 446-1638 with the "matches now" tab and
window (still built, hidden at once), `barInvites`, `addIvite`,
`removeInvite`, `debugLine`, `BottomTab.stepClose`. The rooms window is made
from inside this dead code (`createMatchesTab`).

### Friends

Friends by status with a heading each, requests with two buttons on top, a
filter for offline ones, a switch to the ignored, a search that filters while
typing and asks the server on Enter.

- ActionScript: `friends/FriendsMenu.as` 1-727, `friends/FriendListRender.as`
  1-475, `buttons/ButtonFriends.as` 1-64, the open and close rules in
  `LobbyMenu.as` 3232-3293 and 5036-5042.
- Rust: `panels/friends.rs` 1033-2257, 132-961; `panels/buttons.rs` 805-923;
  skins `panels/symbols.rs` 30521-30742, 30847-31013.
- In: `set_friends_list`, `set_ignored_list`, `fill_players_search`,
  `add_important_message` (0), `remove_important_message`,
  `show_friends_toggle`.
- Out: `find_players`, `important_message_read`, the menu's calls.
- Art: `SrvFriendsMenuReskin`, `SrvScrollingListSoftDynamFr`,
  `SrvFriendListRender` (rows 27, a request 54), `FilterOnlineButtonDef`,
  `FilterIgnoreButtonDef`, `SrvTextInputShared`, `BtnCancelSearchFr`,
  `LoadingIndicatorFr`, `SrvFriendsStatusIndicator` (`online`, `ingame`,
  `offline`, `invite`), `SvButton2SmallFr`, `ArrowButtonFLRS`,
  `SrvButtonFriends`.

A friend's menu also asks which friends are in a room and adds "Join room" or
"Queue for room" while the menu is still the same one.

Dead: `ask_join_game`, `btn_ignore`, `titul_tx`, `status_tx` (always empty),
`friendsTab`, `btn_friend`, `labelTextField`, the sprite's `btnSettings`,
which no code uses, `onLostEnter`, `searchInput`, `keyDownHandler`.

### Squad and invites

The two places of the squad with name, level arrow, gun, star and ready mark.
A handle slides the panel out. A click on the free place opens a search. Under
it the invites, each a strip that opens its box.

- ActionScript: `friends/SquadList.as` 1-368, `friends/SquadListRender.as`
  1-171, `friends/SquadInviteList.as` 1-144, `buttons/ButtonNotification.as`
  1-87, `messages/MessageAskInvite.as` 1-94.
- Rust: `panels/friends.rs` 2521-3252, 3253-3544, 2258-2520;
  `panels/buttons.rs` 1004-1136; `panels/messages.rs` 1640-1820; skins
  `panels/symbols.rs` 35857-35984, 35985-36168, 6138-6264, 26167-26223,
  32444-32711.
- In: the squad calls, `add_important_message` (1, 3, 4),
  `remove_important_message`.
- Out: `invite_to_squad`, `leave_squad`, `disband_squad`,
  `remove_from_squad`, `start_friend_message`, `important_message_read`,
  `sound_play` 16.
- Art: `SrvSquadPanel`, `SrvSquadSideRenderer` (empty states from frame 81),
  `starSquadIcon`, `ObjectIcon` (324 frames, by weapon icon),
  `side_fla.MarkerGreen_35`, `SidePanelHideButton`, `InviteListContainer`,
  `ScrollingList2`, `SquadInviteButtonRenderer`, `SrvMessageInvited`.

The panel's y is set by the quests' side panel (`QuestWindow.as` 498-507:
its y + 48). Whether the box can accept depends on squad, team and clan state
at the click.

Dead: a third place, `tipArea` (not in the art), the lock but for the clan team.

### Player search box

One control used four times: squad, clan invite while founding, clan invite
while managing, clan team.

- ActionScript: `controls/PlayerSearchComponent.as` 1-343,
  `friends/FriendListRenderS.as` 1-53.
- Rust: `panels/controls.rs` 33900-34488, `panels/friends.rs` 962-1032; skins
  `panels/symbols.rs` 33773-34259.
- Out: `find_players`.
- Art: `SrvPlayerSearchComponentSQ`, `SrvPlayerSearchComponentClan`,
  `SrvPlayerSearchComponentClanOld`, `SrvFriendListRenderSlotSearch`,
  `SrvScrollingListSD`, `SrvScrollingListSearchCl`,
  `SrvScrollingListSearchTournament`; in the squad's alone `btnFilter`
  (`FilterOnlineButtonDef`) and `btnClose`.

It shows the friends (the clan's members but the player for a team), filtered by
the text, and ten rows at most. The squad's leaves out who is offline until its
switch is pressed. Enter or the glass asks the server. In the movie the answer
went to whatever dispatched last (`LobbyMenu.onRequestPlayers`): the box that
asked, or the row of a friend or a mate whose "Send message" was chosen since, or
whose request was answered, where it was lost.

State done, `lobby_menu/player_search/`:

- `asked::Searches` is the one owner of who asked. A part's search goes through
  it (`Event::Ask`, with a typed `Asker`), and each `fill_players_search` comes
  back as `Found { by, players }` for that asker alone. The server answers every
  search, in their order, so the askers wait in a queue. One that has asked again
  gets the last answer only; a new sign-in empties the queue.
- `field::Field` is one box: `Field::squad()`, `founding()`, `clan()`, `team()`.
  `rows(friends, membership)` is what it offers, `search()` the three states of
  the friends list's `Search`, `None` while it is closed. A row pressed closes it
  and is `Action::Invite`, for the part whose box it is, which knows whether it
  still may; the founder's goes into the field, and its button invites.
- The friends list keeps its own field. The shell gives its `Search` to `Searches`
  and the answer back as `Message::Found`. The Players window searches nothing.

### A player's menu

The same menu is written six times with small differences: friend's row, chat
name, squad row, Players and rooms rows, team row, results row. Its state is
written once (SO8, `src/native/lobby_menu/player_menu.rs`).

- ActionScript: `controls/SrvContextMenu.as` 1-339, `controls/ContextList.as`
  1-116, `friends/ChatMute.as` 1-58, `friends/FriendListRender.as` 243-368 and
  418-473, `chat/LobbyChat.as` 892-1011, `LobbyMenu.as` 5312-5362,
  `friends/SquadListRender.as` 127-169, `clan/TournamentWindow.as` 325-378,
  `controls/VictoryScreen.as` 344-453.
- Rust: `panels/controls.rs` 38226-38906, 4255-4447; `panels/friends.rs` 3-131
  and 488-953; `panels/chat.rs` 2773-3013; `panels/symbols.rs` 21110-21214.
- Art: `ContextMenuLobby`, `SrvContextList`, `ButtonBarContext`,
  `SvButtonHint`, `ContextPattern`.

| Who | Entries, in order |
| --- | --- |
| Friend, in the lobby or a match | Message, remove, ignore (if not), claim (4), squad, clan, room |
| Friend, offline | Remove, ignore (if not), claim, clan, room |
| Friend request | Message, clan |
| Found player | Add (if none), ignore (if not), squad, clan; a friend: room |
| Ignored | Remove from ignored |
| Chat name, not the own | Add (if none), ignore (always), message (not in a private talk), squad, claim |
| Players, rooms | Information; for others: add or remove, two of the three mute choices, message, squad |
| Squad | Oneself: disband or leave. The other: message, then disband and remove, or leave |
| Team | The commander, to anyone who looks: oust. To the commander: line-up to reserve, reserve to line-up, both remove; an application to reserve |
| Results, not oneself | Add, ignore (both always), claim, compliment (3) |

No entry is ever grey: what cannot be done is left out, and without an entry
no menu opens. Squad is offered to who is in none: a squad has two places
(`squads.rs`), so nobody who leads one has a free one. Clan is offered to a
founder or a member with the right. `ClanWindow.isInClan` always answers no,
so members are offered it too. Players are looked up by name. The friends list
puts the friend's own row, and so its menu, in place of the first friend found
(`FriendsMenu.as` 330-376); the screen does so for each.

The room is asked for as the menu opens and comes to its end, if the kits can
play. A friend's row stays lit while its menu is open.

The request's name has the clan's tag before it (`[VG] name`), and "Message"
and "Clan" send it so. The server knows no such name: a line said in that talk
is answered with "Player not found." Read, not run, and kept as it is: whether
the tag is to be cut off is open.

Dead: `ManageClanWindow.onMouseItemClick` (never bound, always empty).

### Players page

The top 100 and the 100 around the own place, the own place, the count of
players, each player's favourite weapon.

- ActionScript: `controls/PlayerRanking.as` 1-493,
  `controls/RankingItemRenderer.as` 1-158, `controls/FavouriteWeapon.as` 1-23.
- Rust: `panels/controls.rs` 32921-33899, `panels/controls/favourite.rs` 1-294;
  skins `panels/symbols.rs` 33635-33772, 34910-35057.
- In: the three `ranking_*` calls. Out: `request_players_range`,
  `subsystem_activated("Rating")`, the menu's calls.
- Art: `SrvPlayerRanking`, `plyerlist`, `SrvRankingRenderer`,
  `SrvRankingRendererPlayer`, `SvButtonWide2`, `CloseButtonDef`, `SrvScrollBar`,
  the weapon icon sheet.

Pages: 0 to 100 at each opening; around the own place 20 rows and 5 more on
each side, asked again after more than 3 rows of scrolling, only for rows not
held. An answer has no start, so the movie matched rows to asks in order
(`_requestList`).

State done: it is `F-P9`'s, `lobby-frame.md`, "9. Players (rankings)".

Dead: `btnClanRank` (hidden), `moveSing`, `txRankingMoved`, all of the rating.
`PlayerList` and `PlayerListRenderer` belong to the results screen.

### A player's information

A box with a player's kits, a tab each, and a Skills button that opens the
read-only skill tree beside it.

- ActionScript: the ask in flight in `LobbyMenu.as` 5364-5466 and 3612-3623,
  `messages/MessagePlayerInfo.as` 1-142, `player/ProfileSelector.as` 1-130,
  `controls/PlayerProfileBase.as` 1-152.
- Rust: `panels/symbols.rs` 21110-21381, `panels/messages.rs` 5646-5936,
  `panels/player.rs` 12284-12534, `panels/controls.rs` 32734-32920.
- In: `fill_victory_screen_player`, the `G1` rows, the item names' rows.
  Out: `victory_screen_request_player_data`.
- Art: `SrvMessagePlayerProfile`, `SrvBasePlayerProfile`, `SrvBasePaperDoll`,
  `SrvProfileSelector`, `SrvPlayerProfileTab`, `SelectedTabGlowPs`.

One ask at a time, 3 s to answer. A newer ask waits and makes the older
answer void. In the movie every answer was the results' while they were up, and
they asked without waiting for the one before.

State done: `player_info/state.rs`, `apply(Event, now) -> Vec<Action>`.

- `Event::Ask` takes the `Who` of `player_menu::Chosen::Information`, from any
  place, the results too. An ask that nobody wants any more, because of a newer
  one or because the results opened or closed (`Event::Results`), is waited for all
  the same: its answer could not be told from the next one's.
- `window()` is `Closed`, `Waiting(who)`, for which the old window drew nothing,
  or `Shown(information)`: the name, the kits with the one whose tab is lit
  (`kit()`), the owner's names of things (`name_in(slot)`), and `skills`. `N2` and
  `G1` come before their kits and go with them, also when those are dropped.
- `skills` is `None` for a bot. `Ranks::board(trees)` is `Skills::board_of`, and
  without one there is no Skills button. `beside` says whether their window stands
  there, `branch` its tab.
- A player without a kit opens no window. It plays the dialogs' sound as it opens;
  that it is one of their queue is the shell's.

Dead: `showLocalPlayer`.

### Rooms

The window with the list, a room, making a room, and the loadout offer over
them. It is drawn by code, not by the timeline.

| Piece | ActionScript (`rooms/`) | Rust (`panels/rooms.rs`) |
| --- | --- | --- |
| Window, polls, answers, offer, the chat tab, Play as Leave | `RoomsWindow.as` 1-1660 | 10569-13350, `rooms/requests.rs` 1-276, `rooms/offer.rs` 1-201 |
| Rows and requests | `RoomsWire.as` 1-189 | 13351-13735 |
| List and the chosen room | `RoomsList.as` 1-642 | 3731-5743 |
| Making one | `RoomsCreate.as` 1-959 | 1007-3730 |
| A room: banner, vote, players | `RoomsRoom.as` 1-695 | 7638-10306 |
| Look: texts, buttons, scrolled box, inputs, map pictures | `RoomsLook.as` 1-760 | 5744-7637 |
| Texts by number | `RoomsText.as` 1-118 | 10307-10568 |
| Presses | `Presses.as` 1-142 | 687-963 |
| Letters on a row | `Letters.as` 1-44 | 498-594 |
| Map pictures by level and weather | `MapPictures.as` 1-49 | 595-686 |
| Under the results | `RoomLayers.as` 1-20 | 964-1006 |

`CardWindow.as` (rooms.rs 8-497) is the lobby's and the faces' windows'. It
uses the rooms' look.

- In: rooms rows, `set_play_button_enabled`, `set_account_name`,
  `set_equipment_level`, `show_victory_screen`, presets rows (may I play, may
  I make a room), the top menu's tab.
- Out: the requests above, `find_players`, `sound_play` 0 and 6, the menu's
  calls. It calls the movie's own `add_tab` and `remove_tab` for its chat.
- Art: `SrvButtonSkinned`, `SrvButtonSkinnedRed`, `SquareVloseBtnChIL`,
  `check_checked`, `check_unchecked`, `ButtonChatTabBottom` (only for its
  font), `top_fla.topFactionIcons_80`; bitmaps the movie's build adds:
  `Level<n>_<weather>Tile`, `SquadIcon1` to `SquadIcon5`. Tables: `Modes.tsv`,
  `Maps`, `LoadingPictures`.

Rules that are easy to lose:

- A state never read before opens its room's window. A vanished room goes back
  to the list.
- A refusal is told once by the server and shown until the next press, or the
  first state 8 s or more after it. The window's own word (a PIN of other than
  4 digits) stays until the server has one.
- The view is redrawn only when something shown changed. Times are written
  into the cells in place. A redraw keeps the PIN's text, focus and selection.
- A press acts as the button goes down. The click that ends it is swallowed
  when the press changed the picture. A row outside the scrolled box takes no
  press.
- Up, Down and Enter work in the list, not while another text box has the keys.
  A second press within 450 ms joins.
- A chosen map weather is a tile; a tile with none of the chosen modes counts
  as out but stays ticked.
- Teams, moves and kicks name a member by place and the state's serial.
- The window hides when one of seven other windows opens, and stays under the
  results.
- The converted panels already send joins, PINs and offers through the typed
  controller. They differ from the ActionScript there on purpose: the PIN
  field is emptied when another room is chosen, a late answer to an old
  click does nothing, another account closes the window, and Enter or a second
  press on the room one queues for leaves its queue, as its button says. The
  panels are the reference. "Queue for room" in the menu of a friend whose
  room one queues for already leaves that queue too, which nobody decided.
- The first member of a public room comes with the owner's flag. It has no say
  there, and its tag is not shown.

Dead: the countdown phase (1), not sent since 2026-10-19: its banner text, the
"next map" mark and the dimming of the other cards (the screen refuses the
phase and a next map other than 0); `RoomsLook.headButton` and
the drawn check box (fallbacks for missing art); the large kick button
(`onKick`; a private room always has teams); `_steps`, `next`, `settle` in the
ActionScript.

### Clan: founding

Name and tag with a check while typing, reserve, pay in parts, invite, register.

- ActionScript: `clan/ClanWindow.as` 1-137, `clan/CreateClanWindow.as` 1-467,
  `buttons/ClanInviteRenderer.as` 1-67, `controls/NumericStepperSrv.as` 1-149.
- Rust: `panels/clan.rs` 3-185, 186-1244; `panels/buttons.rs` 2859-2988; skins
  `panels/symbols.rs` 3865-4138, 29460-29524, 29684-29856.
- Art: `SrvClanWindow`, `CreateClanWindow`, `SrvButtonPay`,
  `SrvTextInputSharedCl`, `OptionStepperSrvBig3`, `CoinsIcon2`,
  `DefaultScrollingListCl`, `SrvClanInviteRenderer`, `LoadingWheelsShared`,
  `BackBlack`.

Dead: the cross on an invited player (`cancelable` is never sent),
`handle...Validation`'s reason: the art's box (sprite 423, one frame) has
`textFieldNotification` and no `textField`, so the handler fails before it
shows the box. The panels keep that failure. `textFieldPaid` is always empty.

### Clan: members and settings

- ActionScript: `clan/ManageClanWindow.as` 1-564, `controls/ClanListRenderer.as`
  1-64, `buttons/ButtonClanRank.as` 1-38.
- Rust: `panels/clan.rs` 1245-2557; `panels/controls.rs` 3916-4048;
  `panels/buttons.rs` 419-463; skins `panels/symbols.rs` 21994-22255,
  29525-29683; `panels/panel_clan_fla.rs`.
- Art: `ManageClanWindow`, `panel_clan_fla.clanManagePanel_36`,
  `panel_clan_fla.clanSettingspanel_41`, `DefaultButtonBar`, `SrvButtonTab`,
  `ChatTextAreaClan`, `BtnChangeDailyMessage`, `ClanPanelPlayerProgress`,
  `HintButton`, `SrvButtonSkinnedCl`, `SrvClanListRenderer`,
  `DefaultScrollingListPLayerList`, `BtnClanRank`, `CheckBoxSharedCl`.

The chosen member is kept by id when the list comes again. A new rank is
shown as a last row while it is typed and sent on Enter or when the input
loses the keys. Rank 0's rights are never editable.

Dead: renaming a rank (`btnChangeName` is hidden). `leaveClan` calls
`disband_clan` and then once more with no name; the second call does nothing.

### Clan team

- ActionScript: `clan/TournamentWindow.as` 1-518,
  `controls/ClanTeamListRenderer.as` 1-72, `LobbyMenu.as` 2036-2134.
- Rust: `panels/clan.rs` 2558-3542, `panels/controls.rs` 4049-4254,
  `panels/symbols.rs` 14924-15101 and skins 29684-29856, 38193-38344.
- Art: `TournamentManagment`, `SrvScrollingListSoftDynam`,
  `SrvClanTeamListRenderer`, `btnFavoritePlayer`, `btMovePlayer`,
  `btMovePlayerUp`, `SvButtonChrome`, `ButtonRestoreWindowSv`.

A clan-team match cannot be started from this movie, as far as the code
shows: `StatusPanel.playRooms` answers every press of Play once the rooms
window exists, so `play_button_clicked` is never sent, and the server refuses
a room to a team's member (code 11). The window can still be opened by a
clan's member. Decide first whether it is ported.

### Match settings, search panel, loading screen

- ActionScript: `gsearch/MatchMakingSettings.as` 1-289,
  `gsearch/LobbyGameSearch.as` 1-332, `gsearch/LobbyGameLoad.as` 1-235.
- Rust: `panels/gsearch.rs` 1171-1880, 502-1170, 3-501.
- Art: `SrvTopMatchSelection`, `top_fla.pvpGameSection_37`,
  `top_fla.clanGame_43`, `top_fla.freeGameSection_33`,
  `top_fla.trainingGame_44` (twice: the bots' line is made of it),
  `RadioSharedTop`, `CheckBoxSkinnedIcon`; `LobbyGameSearchPrepare`,
  `ColumnSearchProgress`; `SrvLobbyGameLoad`, `SrvGameModeIcons`,
  `LoadingTop`, `LoadingBottom`, `PlayerStateIndicatorProgress_mm`, the map
  pictures.

Live: "Player vs Bots" (opens New room with bots), PvP or clan match, the
loading screen with a free-for-all's own icon, and the search panel with its
"match found" text for a match outside rooms (the shooting range).

Dead: the check boxes under PvP and clan, training, PvE; the panel's clock,
range and columns, which only a waiting clan team would see (none can wait:
`lobby-frame.md`, 3); `label_status`, every
`*_mm_player*`, `setPlace`, `leave_queue`.

### Message boxes

`panels/messages.rs` holds 25 classes. The host of all is `controls/Message.as`
1-364 (`panels/controls.rs` 25967-26617, and a second copy in
`panels/src/common/controls.rs` 580-1186), the Esc order `controls/Modals.as`
1-121, the pop-ups `controls/Transient.as` 1-283.

| Box | Rust lines | Opened by | Lane |
| --- | --- | --- | --- |
| `debug`, `ok` (MessageBox) | 2290-2459, 5464-5645 | the game; refusals | this |
| `ask_system_message` | 596-656 | the game | this |
| `apply` | 161-595 | leave the team, quit, buy, range, replays | this (the box), others use it |
| `invite` | 1640-1820 | an invite | this |
| `player_info` | 5646-5936 | an information answer | this |
| `rename` | 6132-6411 | kits, items, loadouts | this (the box) |
| `change_name` | 4252-4704 | the top bar | lobby-frame |
| `anno` | 76-160 | the top bar's message | nobody: `set_status_message` is never called |
| `message_unlock_rank`, `message_unlock_level`, `daily_reward`, `quest_message` | 4931-5107, 5937-6060, 4020-4251, 6061-6131 | notifications | their lanes |
| `ask`, `askr`, `asks`, `upgrade_item`, craft window | 657-1639, 1821-1886, 1887-2186, 6412-7500, 2460-3727 | shop and inventory | their lanes |
| `char`, `exit`, `noclose`, `craft`, `no_faction`, `message_unlock`, `sync` | 3728-4019, 4705-4930, 5108-5366 | nobody in these forms | dead |

The queue is one with the frame's: its rules, its state and how the parts ask for
a box are in [lobby-frame](lobby-frame.md#5-dialogs) (F-P4).

One box shows at a time, others wait, a forced one hides the current. It opens
and closes in 0.1 s from 0.9 of its size. The results screen hides them all
and gives them back. Backspace as Cancel is dead (`!stage.focus is TextField`
is always false).

## Controls

Counts are places in the parts above, counted by hand from the art and the
code. Those over 12 are approximate.

| Control | Uses | Behaviour relied on |
| --- | ---: | --- |
| Button | 70 | States `up`, `over`, `down`, `disabled`, half also `selected_*`; click 0 and hover 1 sounds; label centred, stretched art (x and y apart); Enter presses a focused one; an icon or number inside; a red one |
| Toggle button | 4 | Offline filter (friends, squad search), ignored, squad handle |
| Tab bar | 4 | Chat tabs with overflow arrows, blink and index -1; two fixed tabs (clan, players); kit tabs with a glow |
| Check box | 5 | Clan rights, disabled looks; rooms draw their own from two bitmaps (modes, weathers, maps) |
| Radio | 5 | Sections under Play |
| List | 12 | Below |
| Scroll bar | 12 | Two skins; arrows, track press by a page, drag, hidden or disabled when all fits; plus the rooms' own slim one (2) |
| Text input | 9 | Hint text while empty and unfocused, length limits (120, 30, 6, 15), a sound per key, Tab, disabled look, selection, clipboard |
| Digits input | 2 | The PIN: 4 digits, caret at the end on a press, kept over redraws |
| Text area | 2 | Chat history: styled spans, links with the mouse button, selectable, append and cut at the top, stay or follow; daily message: editable, Enter sends, Shift+Enter breaks |
| Number stepper | 1 | Payment, 0 to what is left or owned, steps of 1,000, typed too |
| Progress | 1 | Clan level |
| Drop-down | 1 | The free-for-all's version, drawn by code, opens up |
| Tooltip | 18 | After a delay at the pointer, kept on the stage; `SrvProfileTipRenderer`, `SrvTextHintRenderer`; over a disabled button; beside a control |
| Context menu | 6 | Sub-menu, an entry added while open, closes with its owner, a press outside, the wheel and Esc |
| Window, box | 5, 3 | Esc order, one transient at a time, raised on opening |
| Drag | 3 | Move a chat window, resize it by two corners, thumbs |
| Timeline | 9 | Seven 33-frame spinners, the tab's blink, the invite's icon |
| Tween | 14 | Hint: 1.5 s wait, 0.3 s; squad slide 0.2 s (75 units); invite strip 0.2 s after 0.2 s; list 500 ms strong ease-out; boxes 0.1 s |

The lists, so one typed list can serve them:

| List | Rows | Height | Kind |
| --- | --- | --- | --- |
| Friends | headings, friends, requests | 27 and 54, gap 2 | mixed heights, smooth, keeps its place on a refill |
| Search results (4) | players | 27 | smooth, grows to 10 rows, then scrolls |
| Clan invited, members | | 34, 32 | smooth, one chosen |
| Clan team | headings, members | 25 | smooth, row buttons on hover |
| Clan ranks | | 38 (43 apart) | fixed, sized to its rows |
| Squad | places, empty too | 83 | fixed |
| Invites | strips | 40 | smooth, newest first, the bar slides in |
| Players | up to 100 with gaps | 23 | plain, 20 rows shown, tells where it stands |

Smooth means: the wheel moves one row, over 500 ms, in twentieths of a row, and
ends on a whole row.

Layout: anchors to the stage in lobby units (left, right, centre, top, bottom,
with offsets), positions rounded to whole screen pixels, menus, tips and boxes
drawn at max(1, scale). Rooms use a 1280 x 720 design scaled as a whole.

The scene cannot do these yet: fields made by code with a font of the art, text
measures (width, lines, capital height, cutting with dots), styled spans and
links, stretching x and y apart (`Scene::scale` is one number), masks, picture
crops (`cover`), colour transforms with multipliers, gradient fills, a shadow
filter, order among children other than on top, pointer, keys, focus.

## Typed state that exists

`client-ui/src/native/lobby_menu/rooms/` is the rooms' window without its
picture (SO1):

| File | What |
| --- | --- |
| `message.rs` | `Answer::parse(rows)`: every answer as one closed set, strict (SO2). The router's `Message::Rooms` holds it |
| `action.rs` | `Action`, the calls out: an `Ask`, by where its answer begins, or a `NewRoom`, with the one `call()` of both. `Seat`, by which a member of the own room is named, also to `player_info` |
| `terms.rs` | Caps on a grade (`ids::Grade`), modes, versions, weathers, a room's kind, phase, seats and their counts |
| `list.rs`, `own.rs`, `members.rs`, `pool.rs` | The rooms listed and the friends', the player's own with its vote, the members, the maps |
| `refusal.rs` | The server's codes and how long one is said |
| `barred.rs` | `Loadouts::of(list)`, what the presets rows say of going into a room, and `Reason`, a line of the grey buttons' tip |
| `form.rs` | The create window: `Form` (the settings against the pool), `Change`, and the `NewRoom` it makes or what is `Missing` of it |
| `event.rs` | `Event` (`Answer`, `Lobby`, `Input`, `Clock`) and `Action`, what the window wants done: a `Call` of the game, or something of the lobby around it |
| `state.rs`, `state/player.rs` | `Rooms::apply(event, now) -> Vec<Action>` |
| `state/shown.rs` | What the picture reads: the page, the buttons with why they are grey, the words of the tab, Play and the banner |

A join, Play or a create that takes several answers is `Requests` of
`client-ui/model/src/rooms.rs`, and the polls are its `Schedule` (1, 2, 3 and
5 s, members every 3 s, the double press). The panels use the same code. It is
generic over what a room is made with: an object of the view there, the typed
`Settings` in the screen. PINs, and what holds one, are never written out by
`Debug`.

How the picture's packages plug in:

- `Rooms` goes into the lobby's screen, which hands it `Event::Answer` with
  what `Message::Rooms` holds, `Event::Lobby` for the calls of the table above,
  and `Event::Clock` whenever its clock moves. An `Action::Call` it answers with
  is the lobby's `Action::Rooms` as it is.
- `Action::Menu(Who)` of a right click goes into `player_menu::Who::Listed` as it
  is. Its `kits` is the action of `player_info` that asks for that player's.
- `Loadouts::of` makes `Loadouts` of the presets rows, the squad's part `Squad`.
  Until the first is told every button is grey. With no list for 10 s the movie
  took the kits as ready (`REASONS_FALLBACK_MS`): the loadouts' part, which asks
  for the list, has to tell `Loadouts::Ready` then.
- `Rooms::reasons()` are the lines of the tip of every button that is
  `Light::Blocked`: Play, Join and New room.
- A control maps to one `Input`. A press on what the window draws itself gives
  `Action::Click`; the game's own buttons and the typed digits make their own
  sounds. The drop-down of versions keeps for itself whether it is open.
- `Action::Second` is when the old window rewrote its times and the tab. Writing
  them more often is right too, but not the panels' frame.
- `Action::Opened` and `Closed` light the top menu's tab, but under the results
  (`resultsUp`), where it follows as they close. The keys of the list go to
  whoever is on top: the state does not know of the results.

`player_menu.rs` beside it is the menu of a right click on a player (SO8):

- `entries(&Who, &Standing) -> Vec<Entry>`. `Who` is whom it is on, with what the
  place clicked knows. `Standing` is what the lobby knows, the same for every
  place: the own name, the states `Friends` and `Squad` themselves, and the right
  to ask into a clan, whose part has no state yet.
- `chosen(Choice) -> Chosen`: a call of the game, or for the shell a player's
  information or a friend's room (the rooms' `Input::JoinFriend`). A `Choice`
  holds whom it is about. An `Entry` that opens a list (claims, compliments) is
  no `Choice` and cannot be chosen.
- `Menu` is the one that is open. As it opens the shell gives the rooms what it
  `asks`, and their `Action::Friends` to the menu open then (`told`). That finds
  its own friend in the answer, so no room of another gets into it.

`friends/state.rs`, `squad/state.rs` and `invitations/state.rs` are the friends
list, the squad and what others ask (SO11, SO13), each one `apply(Event) ->
Vec<Action>` with the lobby's own `Action`:

- `Friends` holds the two lists the server sends, the window's switches and its
  search. `rows(requests)` is what the window lists, with the headings, and
  `Row::who()` whom a right click is on. `online()` is the number on the bottom
  bar's button; `named` and `muted` look a player up by the name, for the chat,
  the ranking and the rooms.
- `Invitations` holds the friend requests and the invites: they share one space of
  ids and one way to answer. The friends window and the bottom bar take
  `requests()`, the strip `invites()`. `may_accept` is whether the box's button is
  lit.
- `Squad` is none or a pair. `members()` is the panel's two rows, `None` its one
  free place; `who(seat)` a right click; `in_rooms()` what the rooms are told
  (`Lobby::Squad`). The calls of a menu or a search go through `Event::Ask`, which
  drops what the squad no longer allows.
- What the player does to a friend, an ignored one or a member is the menu's
  `Choice`. It changes nothing here until the server's next list or squad.
- An answer to a search does not say whose it is. `player_search::asked` knows, and
  the shell gives it to that part alone. `Friends` takes one only while it has
  asked.
- No invitation runs out, in the game or in our server, and of one the player
  sent nothing comes back but the longer list or the squad. So neither is a state.
- The room a friend is in is no status: one in a match is in its room too, the
  server tells it only when asked, and not of the player's own room. The menu that
  asks keeps it.

`players/`, `player_search/` and `player_info/` are the Players page, the search
for a player and a player's information (SO14, SO12, SO15): their parts above.

Of boxes there is what passes between them and the game (`dialogs/message.rs` and
`dialogs/action.rs`, package `F-S1`), and no state.
`model/src/lib.rs` has nothing else for these parts.

`clan/` is the player's place in a clan (SO16, SO17), `state::Membership`, one
`apply(Event) -> Vec<Action>`:

- `Place` is one of: nothing told yet, in none with the `Form`, the names sent to
  be reserved, a `Founding`, `In` a `Clan`. A `Clan`'s `post` is a member's or its
  leader's, and only a leader has `Settings`. Who loses the lead loses them.
- An `Input` is any press. `may(&input)` says whether its button is lit and if not
  why, a `Refusal`. It is the one place that knows, and `apply` asks it too. The
  rules are the server's (`crates/session/src/v026g/clans.rs`); `Office::may` is
  what one rank may do to another.
- `missing()` is what Reserve or Register waits for, `payable(owned)` the
  stepper's end. The game's own words on both buttons and "paid" say the same.
- What is typed or ticked is an `Edit` beside the clan's own: the daily message,
  the rights and the new rank's name. `Confirm` sends all that are open, `Cancel`
  drops them. A confirmed one is shown until the server's next word on it, or its
  refusal (`Event::Notice`, any box without an id).
- `roster` is in the server's order. The movie never sorted or filtered it, but
  for the search of the team, which leaves the player out (`others`).
- An invite that came is a box of the invites. The clan says only `may_join()`. Of
  one the player sent nothing comes back, but the row of a founder's list.
- Nobody applies to a clan in 0.26g. Applications are to its team (`team`): `Place`
  takes one, `Remove` turns it down, which the movie never offered.

`chat/` is the chat (SO9, SO10):

- `Chat::apply(event, now) -> Vec<Action>`. `Event` is a call of the game, the
  rooms' `ChatOpened(room)` and `ChatClosed`, the game's answer to a line sent,
  or an `Input`. `now` is the player's clock, `Moment::now()`.
- `Place` names a tab and is the order of the bar. `Kind` is what a tab is of,
  with what only that has: a talk its number and with whom, a room its key.
- `Line::runs(zone)` gives a line's pieces, a `Text` or another player's `Name`,
  each with its `Style`. They are letters: nothing reads markup in them.
- What is typed is the state's: `Input::Typed` at each edit, `Tab::typed` to
  show after `Action::Write`. Enter comes from the game and sends it.
- The calls for the keys are made in one place, by what of a window has the
  focus before and after an event. The view says where the focus is
  (`Input::Focus`, `Leave`) and moves it on `Action::Type` and `Release`.
- An `Action::Call` of a `Say` is answered with `Event::Answered` before the
  next event. The game's echo of the line comes before the answer.
- `src/native/chat.rs` has the channels, the game's colours and their looks for
  this chat and the match's (HC9).

## Tests that exist

In `client-ui/tests/movies.rs`:

| Function | Lines | Script |
| --- | --- | --- |
| `lobby_rooms` | 1138-1320 | In `mounted_movies`: open Rooms, a pool of 13 maps, make a room (PIN by keys, All, None), start, leave, a list, a PIN join with foreign and doubled answers, Esc |
| `room_pin_press` | 4120-4315 | Presses on the PIN over list refreshes, Enter, the offer: exit, switch, late answers |
| `scrolling_chat` | 1323-1437 | In `mounted_movies`: tab removed and added, 20 kept lines, wheel, stay and follow, a name's menu by right and left click |
| `chat_tabs`, `lobby_chat` | 1077-1104, 1440-1510 | Tabs as the game builds them, typing, sending, a private line's tab |
| `reflow` | 3213-3257 | 1024 x 768, 1920 x 1080, 2560 x 1080, 1280 x 720 |

No test touches the friends list, the squad, invites, clans, the Players page, a
player's information, the loading screen or a game's box.

`tests/support/compare.rs` runs one script on the panels and on the screen in
work, over a region, and stops at the first different answer, call or pixel.

Other scripts and data:

- `model/src/rooms/tests.rs`: 7 tests of the requests; `schedule.rs`: 2.
- `src/native/lobby_menu/rooms`: 63 tests, every parser on the rows of
  `server_rows.tsv` and of the server's own tests, `lobby_rooms` and
  `room_pin_press` step by step without a picture. The rows those two feed the
  panels are an older server's (a list row of 12 fields, a map of 7, a state
  without its last match): the screen refuses them, so the scripts need today's
  rows before they run on both.
- `src/native/lobby_menu`, `friends`, `squad` and `invitations`: 11 tests of their
  states and 4 of their parsers. The squad is told by the game's own order of
  calls.
- `src/native/lobby_menu/players`, `player_search` and `player_info`: 9, 5 and 5
  tests of their states, against the server's answers in its order, through the
  router; 2 of their parsers.
- `src/native/lobby_menu/clan`: 25 tests of its state, through the router, with the
  game's own order of calls; 3 of its parser.
- `src/native/lobby_menu/chat`: 20 tests, the calls as the executable writes
  them and the sessions of `lobby_chat` and `scripts/chat-names` without a
  picture.
- `scripts/rooms-start/server_rows.tsv`: 93 rows the server really writes
  (pool, form, state in and out of a room with codes 0 and 18 to 22, list, a
  create). A test of the `survarium` crate holds it to the writers.
- `scripts/rooms-start/RoomsHarness.as` (2,812 lines): every view, language and
  menu. `scripts/chat-names`, `scripts/players-favourite-weapon`,
  `scripts/player-skills`, `scripts/results-stay`: the other parts' cases.

## Work packages

In order. "AS" is lines to read, "Rust" the estimate to write, tests apart.
Each package ends with its script equal to the panels in its region.

| Id | Covers | Depends on | AS | Rust |
| --- | --- | --- | ---: | ---: |
| SO1 | Done: rooms model, rows to types, state, refusals, form, pool | none | 1,000 | 3,900 |
| SO2 | Done, with `F-S1`: the answers of `ranking_set_data` as one closed set, `native/lobby_menu/ranking.rs`, the rooms' as SO1's types | SO1 | 200 | 250 |
| SO3 | Rooms look: rows of text, footer, scrolled box, PIN, map pictures, presses | button, digits input, scene text and pictures | 1,000 | 900 |
| SO4 | Rooms window and list, offer, tab and Play states | SO1, SO3, window order | 1,900 | 1,300 |
| SO5 | A room: banner, vote, players, teams | SO3, SO4 | 700 | 800 |
| SO6 | Making a room | SO3, SO4, tooltip | 960 | 900 |
| SO7 | Boxes: the queue of boxes, text boxes, rename. State done, with `F-P4`. Open: their look, buttons and field | button, text input, window order | 1,300 | 800 |
| SO8 | A player's menu. State done: one function from who and state to entries, and the calls out. Open: its look, and the control it is shown in (`F-P10`) | context menu | 900 | 600 |
| SO9 | Chat: lines, styles, names, one window. State done: a line's pieces, a window's lines and what is typed in it. Open: the window, its text area and input | text area, text input, SO8 | 1,900 | 1,300 |
| SO10 | Chat: tabs, focus, order, the room's tab. State done: the tabs, which is chosen, the keys. Open: the bar, and which window is covered | SO9, tab bar | 1,400 | 900 |
| SO11 | Friends. State done. Open: the window and its list | list, SO8, SO12 | 1,300 | 800 |
| SO12 | Player search box, and who asked last. State done. Open: the box and its list | list, text input | 400 | 200 |
| SO13 | Squad and invites. State done. Open: the panel, the strip and the box | SO7, SO8, SO12 | 900 | 700 |
| SO14 | Players page, the same as `F-P9`. State done. Open: the window, its tabs and list | SO2, SO8, list, tab bar, weapon icons | 700 | 400 |
| SO15 | A player's information. State done. Open: the window | SO7, the paper doll and skill tree of the kit and character lanes | 600 | 250 |
| SO16 | Clan: founding. State done. Open: the window, its list and inputs | SO12, stepper, list | 900 | 600 |
| SO17 | Clan: members and settings. State done, the team's too. Open: the window, its lists and inputs | SO12, text area, check box, tab bar | 700 | 700 |
| SO18 | Loading screen and search panel. The panel's state done (`F-P2`) | scene pictures | 570 | 350 |
| SO19 | Match settings, their state done (`F-P2`); the clan team if it is kept | SO7, SO8, SO12, radio | 950 | 700 |

How to compare, and what can go wrong:

- **SO1.** Done, by unit tests alone. Pool pages come in any order and count
  only together, and only if they are of one pool.
- **SO2.** Done, by unit tests alone. Each answer of `server_rows.tsv` goes as
  the game's call through the router and comes out as the rooms' type of its
  kind; the other parts' answers are fed there once each, and a plain page. Each
  has its own address, so no order matters. SO1's sessions are fed the same way,
  and every request and new room goes through the host's own gate for calls.
- **SO3.** Compare through SO4. The text's baseline rule (`Letters`) uses Calibri
  Bold's numbers. The fitting loop changes the font size a point at a time with
  5 percent to spare; a different measure moves whole columns.
- **SO4.** `ranking_set_data` with `L`, `N`, `O`, `G`, `Y`; arrows, Enter, wheel;
  region Rooms, then the top bar. Six things run every frame in the panels
  (tab lock, other windows, order, Play, the vote's alert, chat tab): as events
  they must not come a frame late. The list's redraw must keep a press that is
  down.
- **SO5.** `R` states with 0 to 8 cards, mixed and not, teams, own players,
  squads, codes; a clock step per second. A second row of cards changes the
  roster's height rule.
- **SO6.** `M` then `F`, every control, both sizes. Settings by map and weather,
  not by index. The window opened before the pool takes the defaults when it
  comes. Back does not cancel a create.
- **SO7.** State done, with `F-P4`, by unit tests alone. `show_system_message` with
  the three types, Esc, Enter on key up, two boxes at once, results open over a
  box. A box that is removed without an answer answers nothing: `cleanUp` is the
  first listener of the removal and takes `onRemoved` and the data away, and the
  game ignores a No anyway. Owed: the comparison, the script of `F-P4` in
  `lobby-frame.md`.
- **SO8.** State done, by unit tests alone: a table of every place against what
  changes its entries, read from the ActionScript, each entry's call, and a
  friend's room told to a menu that replaced another. Owed: the comparison, once
  the menu is drawn, as `tests/lobby_player_menu.rs`:
  - `set_account_name`, `set_local_player`; `set_friends_list` with the statuses
    0, 1 and 2 and `set_ignored_list` with one hidden, one masked and one of the
    friends; a friend request; `fill_players_search` with a stranger, a friend
    and an ignored one. A right click on each row, the ignored's too.
  - The same friend with no squad, as leader and as soldier of one
    (`set_squad_commander_mode`, `set_squad_player`), as founder, and as member
    with and without the right (`set_clan_window_state`,
    `set_clan_manage_permissions`).
  - A name in the general chat, in a private talk and the own; a stranger, a
    friend, an ignored one and oneself on the Players page; both places of the
    squad, as leader and as soldier; the results' and, if it is kept, the team's
    rows.
  - Each entry pressed once, the claims' and compliments' too, for its call.
  - Presses near the four edges, with a claim's list open at the right one.
  - A menu on one friend, replaced by one on another before the answer `S1;Y`
    that has both in a room: the entry joins the second's, and a second answer
    adds nothing.
  - Not in it: the two rows of the Differences.
- **SO9.** State done, by unit tests alone. Owed: the comparison, once the window
  is drawn, as `tests/lobby_chat.rs`: `set_channels`, `set_local_player` and
  `add_tab` as the executable writes them (`chat_tabs` gives a talk a channel,
  which it has not); a line of each channel; the own, `admin`'s, `VG`'s and a
  clan's; the clan's news and message of the day, which has rows; 200 lines of
  one row; long names, markup in names, tags and texts; kept lines; wheel, drag,
  resize; a click of each button on a name; a line sent and one refused.
  Not in it: the rows of the Differences, and the calls `chat_enter_cancel` and
  `chat_enter_start` between two texts of the chat, which the movie makes and the
  state does not (it makes the start after every `focus_tab`, the movie only when
  something had the focus; the game has done it itself). A stage resize empties every window's history and puts it back
  in its corner today; the state keeps the lines: ask the owner whether they go.
  The largest height is worked out from 900, not 570.
- **SO10.** State done, by unit tests alone. Owed: the comparison, in the same
  script: a press and click on a tab with its window hidden, covered, on top;
  `next_tab` and `previous_tab` at both ends; a talk opened from a menu, a line
  into it hidden and up, its cross; the room's tab with a room entered, changed
  and left; more tabs than fit. "Covered" (`Seen`) depends on every other part's
  picture, so the comparison is final only with the whole lobby. The results
  scroll every window to its end as they open: that is the shell's to tell the
  windows.
- **SO11.** State done, by unit tests alone. Decided: players found stay until the
  search ends, and a text narrows whatever is listed. A row of a found or an
  ignored player has the grey dot. Owed: the comparison, once the window is drawn,
  as `tests/lobby_friends.rs`:
  - `set_friends_list` with the statuses 0, 1 and 2, tags and none, names in
    capitals, small letters and Cyrillic, then 30 friends, wheel and drag; the
    same list again with one status changed, scrolled to the middle.
  - Two requests (`add_important_message` type 0), one accepted, one declined,
    each followed by `remove_important_message`; the numbers on the bottom bar.
  - `set_ignored_list` with one hidden and one masked; both switches, there and
    back, without a text.
  - A text that some friends and every request match; 2 letters and Enter;
    3 and Enter, the answer with a stranger and one friend, the cross.
  - F, the bar's button and the cross of the window.
  - Not in it: the three rows of the Differences.
- **SO12.** State done, by unit tests alone. Owed: the comparison, once the box is
  drawn, as `tests/lobby_player_search.rs`:
  - `set_friends_list` with the statuses 0, 1 and 2 and more than ten friends. The
    squad's box by its free place, the switch both ways, the wheel.
  - A text by keys that some friends match, then none; 2 letters and Enter; 3 and
    Enter, the answer with a tag and without one, an empty answer, the cross.
  - A row pressed, for its call; the box closed by its cross, Esc and the place.
  - The founder's (`set_clan_window_state` 1): a name typed, one picked, its button;
    the keys lost and back with the field empty.
  - The clan's and the team's by their buttons, one invite each.
  - Not in it: the rows of the Differences.
- **SO13.** State done, by unit tests alone, with the game's calls in the order of
  0x2277C0. The movie looked once, as the box of an invite opened, whether it can
  be accepted; `may_accept` answers at any time. The strip drew a clan's invite
  with the squad's icon from its second drawing on. Owed: the comparison, once the
  panel is drawn, as `tests/lobby_squad.rs`:
  - No squad: three `remove_squad_player`, `set_squad_commander_mode(true)`. A
    press on the free place opens the search and closes it.
  - The same with two `set_squad_player`, as leader: the mate not ready, then
    ready; `set_squad_player_type` 0 and 1 before and after a refill, with a gun
    and without; the squad ended.
  - As soldier (`false`), with no `set_squad_player_type` in the script so far.
  - Each member's menu, as leader and as soldier.
  - The slide, both ways, with its sound.
  - 1 to 12 invites of the three kinds; a box opened from the strip, put away,
    opened again, accepted and declined, each followed by
    `remove_important_message`; a squad's box with a squad there already.
  - Not in it: the two rows of the Differences.
- **SO14.** State done, by unit tests alone. Owed: the comparison, `F-P9`'s script.
- **SO15.** State done, by unit tests alone. Open: the movie kept the kits of a
  report's player with the report and showed them again without an ask; the state
  asks each time. Owed: the comparison, once the window is drawn, as
  `tests/lobby_player_info.rs`; it needs the kit panel and the skill window:
  - Asked from a row of the Players page, a member of a listed room and a mate of
    the own; the names, the skills and three kits as the server sends them
    (`fill_victory_screen_player`), one kit incomplete.
  - Each kit's tab; the Skills button, two trees' tabs, its cross, the button
    again; Close, Enter and Esc.
  - An answer without `G1`, and one with a skill the tree has not: no button.
  - Two asks before an answer, then two answers; an ask without one, and another
    after 3 s.
  - From a row of the results, and their closing over it.
  - Not in it: the row of the Differences.
- **SO16.** State done, by unit tests alone. Decide whether the reason of a refused
  name is shown at last: `Check::Bad` has it. Owed: the comparison, once the window
  is drawn, as `tests/lobby_clan_founding.rs`:
  - The window opened before any word (locked), then `set_clan_creation_cost` and
    the calls of "no clan" in the order above.
  - Both names typed by keys, each change answered: too short, taken, good; an
    answer about an older text; Reserve pressed.
  - A registration as its founder: 0, 40,000 and 50,000 of 50,000 paid, 1 to 12
    asked with the three answers, 4 and 5 of 5 ready; the stepper typed into, with
    more and with less silver than is due (`set_account_money`); Pay, Invite from
    the search, Register, Cancel, each for its call.
  - The same as one who agreed (state 2), with Leave.
  - Not in it: Reserve pressed or drawn between the answers on two names.
- **SO17.** State done, by unit tests alone. The old window had no Confirm: a check
  box sends its `Toggle` and `Confirm` together, Enter is the Confirm of the
  message, Enter or a click elsewhere that of a new rank's name. Owed: the
  comparison, once the window is drawn, as `tests/lobby_clan.rs`:
  - The whole clan as a member and as its leader, with 1, 4, 30 and 105 members,
    some offline; wheel and drag; a member chosen, then lists with that one moved
    and gone.
  - Rank up, rank down, kick, invite and leave as leader and as deputy, for their
    calls; the rights with each of the five off.
  - The settings with 4 and 10 ranks: each check box of a default and of an own
    rank, a new rank by keys, one removed, then the server's ranks and members.
  - The message by keys: Enter, Shift+Enter, a click elsewhere, another's message.
  - A new leader told while the settings are open, then no clan.
  - Not in it: the rows of the Differences.
- **SO18.** `set_loading_level` for each picture, percent, resize to 21:9; the
  picture must be let go when hidden. The chat stays over it.
- **SO19.** Radio and team calls with each role. If the clan team is dropped, its
  invites (type 4) and `show_clan_match_window` still arrive and need an answer.

Unknown:

- Whether players use clans or the clan team enough to port SO16, SO17 and SO19
  first or last: the owner's word.
- What the game does in the lobby after `root.close_active_window` when a chat
  input has the keys (both sides end the typing): read, not run.
- The regions above, until a frame of the panels is taken.
