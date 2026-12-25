# Match history, the stats page (`/stats`) and its API (`/api/history/...`)

What survarium.pro showed of players, matches and clans, kept by srp itself and served as JSON by
`servers/web-server` for the site's stats page. The history is written in
`crates/session/src/v026g/persist/history.rs`; the page and the endpoints are
`servers/web-server/src/history.rs`.

## The page

- `/stats` is a tab of the site's own, beside Home and Wiki (the owner, 2026-11-20: "stats are
  not part of wiki"), in the wiki's look: a frame the web server gives, which
  `servers/web-server/stats/history.js` fills from the API when it is viewed.
- The address says what it shows: `?id=<account>` (a player: its matches, or with `&tab=weapons`
  its weapons, with `&tab=equipment` its kits as the game's player information window shows
  them, with `&tab=skills` its skills), `?match=<number>`, `?clan=<tag>`, else the
  leaderboards (`?board=players|clans|best|latest|maps|modes&by=<key>`), under the day's leaders (five
  lists of five: kills, assists, score, wins, hours; they open up to 20 or 50 each by the buttons
  at their heading, `&leaders=20|50`, the owner, 2026-11-20) and the all-time totals. Each view is drawn once empty in
  its final shape, then with its data, so nothing moves while it loads; match lists grow by
  "Older matches" (`before=`). A list of players or clans, and a player's matches and weapons,
  sort by a click on a column's heading (the owner, 2026-11-20; a player's matches 2026-11-29:
  "cannot sort by hs% or others"), largest first, and smallest first on a second click
  (`&order=asc`); a sort keeps as many pages open ("More players", "More matches"); the players'
  list has no Level.
- A player's page says the account's id first in Overall (the owner, 2026-11-20), then its
  earlier names (the owner, 2026-11-20: "we also need name history"): those it left (fifty at most; the last five shown, the rest behind a `+N` button), the
  last left first, each with its day on a hover; `?player=` finds a player by a name it left
  while nobody has that name now.
- Every link to a player is by the account's id (the owner, 2026-11-22: a name "can always
  change", "while his id cannot"). `?player=<name>` (the search, an older link) still finds the
  player, and the address becomes the id's once the page has it.
- A player's Skills tab (the owner, 2026-11-22: "the ability to see for players which skills
  they have chosen"): the wiki's skill trees (`/wiki/skills`, the same markup and script) with
  the player's ranks filled, the lobby's locks as that build has them, each branch's points in
  its heading, the tooltip's "Current value" of the ranks taken. Nothing in it can be changed.
  Anyone sees anyone's. The build is the saved one (`g26_skills`) of the active loadout
  (`skill-loadouts.md`), so a change shows after the server's next save of the account.
- A player's (and a clan's) "In matches" panel has Kills/min and Experience/min after K/D (the
  owner, 2026-11-26: "important stuff: kills/minute and experience/minute"). A minute there is
  the player's own time in its counted public matches and in the matches against bots its totals
  count (below) (`played_ms`, the sum of its stays in each: from coming in to leaving or the end),
  not the matches' length and not the time between them;
  a clan's is its members' time added up. Kills/min is the totals' kills by it (two decimals,
  as the Weapons list's, whose minute is a weapon's time in the hands). Experience/min is the
  experience those matches paid for the play (`experience` below: no daily bonus) by the time of
  the matches that kept it alone. Each is `—` without a minute to divide by (an Experience/min
  of a player all of whose matches came before migration 25).
- A match's teams (a free-for-all's one list) come by place and sort in the page by a click on
  a heading, each team alone; they have no Level and no Captures (the owner, 2026-11-20).
- The tables keep to few numbers (the owner, 2026-11-20): the average score, never the total;
  headshots as their share of the kills (HS %); no batteries or artefacts (a profile's own panel
  has them).
- A player's Weapons list has a row a weapon its games counted (below): kills, K/D (by the
  deaths with it in the hands), HS %, accuracy, the kills' average distance, kills through
  cover and by a ricochet, hours in the hands; most kills first, and by any column on a click on its heading (`&by=`), each
  with its icon. A row leads to the weapon's
  card in the wiki.
- A match line shows the weapons of the kits it used (each kit in full, with the kit's own kills
  and accuracy, on hover). A free-for-all is one list by place. A click anywhere on a row
  opens what the row is of: the match, the player or the clan; a favourite weapon or armour
  piece, its card in the wiki. A map's name leads to the map in the wiki's Maps page. A match's
  two teams are in the Maps page's colours. A match with a replay has one Download: pressed, the
  replay is prepared if it has to be, and its file then downloads by itself.
- The Maps and Modes boards (`?board=maps`, `?board=modes`; the owner, 2026-11-26: "add in stats
  maps and modes: which winrate on each map side, how often which modes are played and which are
  most popular"), over a period of their own (`&period=day|week|month`, else all time: the last 24
  hours, 7 days, 30 days). They count the counted public matches, as the totals do.
  - Maps: one table, its columns fixed (what opens moves none), a row a map, the maps in the order
    of the rooms' create window (the owner, 2026-11-26: "sorted in the same order they are sorted
    in room creation"; `maps::in_room_order` over the lobby's pool and experimental maps, the one
    rule the lobby's room list uses), the maps it does not list after it by build and level. The boards
    show what the server offers (`MapMode::is_playable`). A map it does not offer (taken out of the
    game data: Training Camp's Team Deathmatch 212 and Freeze Tag 450 at revision 76; or retired, its
    config kept and its project gone: the 0.69 maps at revision 96) is on neither board by map, nor
    in the Maps board's total (the owner, 2026-12-05: "i'd rather it didn't display them at all";
    2026-12-13, of the retired ones: "sure"; `plays::Atlas::on_maps`); a mode's matches, share and
    trend on the Modes board are still all of its matches. A mode it offers no map of (one srp no
    longer knows too) has no row on either board, and its matches are in neither's total nor in the
    shares (`plays::Atlas::of_modes`). A map is its level (`match_making_params.map_id`, as the
    create window has it): every ported version its own map, "Rudnya (v0.69)" apart from Rudnya
    (the owner: "those are separate maps with separate balancing"; the rooms' vote still takes a
    map's versions as one, `maps::Place`). A map's row is its team matches, the free-for-alls
    left out (the owner: "a map just shows general team 1 vs team 2"): their count, average
    length and sides, a soft bar (the owner: "blue and red lines are a bit too strong": the
    teams' colours at 60%, the draws a neutral grey, 6 px) of team 1's wins from the left and
    team 2's from the right, the draws (and any match of no known end) between, over each one's
    share and count in full colour. The game names the sides Team 1 and Team 2 on every map (no
    factions). For more, its *Modes (n)* opens each mode played on it (a free-for-all's too, with
    no bar) in the create window's order, with its own, and a mode's *Weathers (n)* its weathers
    (each map id: day, evening, rain); everything closed at first, the maps close together.
  - Modes and weathers are named by the site's own words (`launcher::lobby_mode_name`, the
    weathers' `weather` context): the game's texts the rooms name them by
    (`client-patches/localization`, `st_srp_mode_*`, `st_srp_weather_*`), held equal to them in
    every language by a test, so a name never hangs on the game data having it (the owner,
    2026-11-26: the preview said "mode 2"). A mode srp no longer knows is "Mode N".
  - The stats count every free-for-all (plain, the Racket, the Saloon, the Roulette's bands) as one
    Free for all (the owner, 2026-11-26), its variants under it behind its *Variants (n)* (the
    Roulette's bands one): on the Modes board each with its matches, share and trend; under a map
    each with its weathers. The map + mode pairs take them as one. The match lists still name a
    match by its own mode. Modes come in the
    create window's order (`RoomsCreate.as`'s `MODE_ORDER`, which a test reads: the protective
    device's three kinds together, Blackout with them; then Team Deathmatch, Research, Freeze Tag,
    the free-for-all, Artifact Hunt; its variants plain first, then by their lobby numbers).
  - Modes: each mode as the lobby calls it with its matches, its share of all of them, its popularity's rank (`#`) and its trend, in that
    order; the trend is
    the period's hours (a day), days (7 or 30) or weeks (all time: the last 26, from Mondays, UTC),
    a column each as tall as its share of the mode's busiest. Then the ten most played map + mode
    pairs (a map's weathers one pair, its ported versions apart), each leading to the map in the
    Maps page.
  - A map's picture is never stretched (the owner, 2026-11-26): it covers a box of its own shape
    (16:9) at every width; the check holds it, on a phone too.
- `scripts/stats/check_history.mjs` exercises it in an isolated Firefox over the site's own
  endpoints: the preview (`cargo test -p web-server serve_wiki_preview -- --ignored --nocapture`,
  port 24583) keeps a made-up history (`history::tests::preview`); the script serves it again on
  port 24584 with each answer 300 ms late. `node scripts/stats/check_history.mjs
  http://127.0.0.1:24583 9457`.

## Owner's rules

- The stats are part of our own site (skhid.link), not the old survarium.pro stack.
- Every finished match is kept in `srp.db`, private rooms and matches against bots too; only public
  matches are ever served, counted in totals, or shown in a list. The one exception is the Speedruns
  page (the owner, 2026-12-07: a speedrun leaderboard of the matches played with bots): its runs
  of matches against bots, Play vs Bots' and rooms made with bots (below).
- The server's bots (account 0) and test bots (`SRP_BOT_ACCOUNTS`) are never kept.
- Bots are not in the players' stats (the owner, 2026-12-14: "bots should almost not exist in
  stats"): every number of a player, clan, top list or board is of counted public matches, and a
  match against bots is never public nor a public one with a bot counted. Not of them: a card's
  `level` and `experience` (the account's own) and the Speedruns page (the bot runs).
- But people playing each other in a match with bots are represented (the owner, 2026-12-14): of
  a public match against the server's bots, the totals count what its humans did to each other
  alone, a human's kills of humans (with their headshots, melee and grenade kills) and deaths at a
  human's hand, with its time in the match (`g26_match_humans`, below; who killed whom is the
  games' own record, `kd-balance.md`, "What a match counts"), and the match itself for a human who
  fought one there (a "mixed match", `mixed_matches`; the owner, 2026-12-14: those matches did not
  count "even though people there play against people too"). Never its wins, losses, score,
  assists or experience, which its bots shaped (none is kept of humans alone), nor any of its bots'
  kills and deaths. So the Matches, K/D, HS %, Kills/min, the matches and kills top lists, the days
  and the day's leaders (kills, hours) have them; the win rate and the average score are of the
  counted public matches, and their boards need 5 of them, the K/D's and HS %'s 5 matches of
  either. A match against bots of before this, and a room with a PIN's, count nothing.
- Never served: login names, addresses, bans or their reasons, the hidden matchmaking rating
  (`g26_balance`). There is no visible rating since 2026-12-08 (below, "The rating").
- Only players with at least one public match, or a match against bots that their totals count,
  are ever named: most in-game names are still the
  login (`v026g/names.rs`), so an account that never played one is answered as no account (`404`
  for its card by id or name, left out of its clan's members), and counting ids lists no logins.
- Banned accounts are left out of the top lists and the best scores.
- Every request is cheap (one vCPU runs the game too): indexed lookups, results of at most 50 rows
  (`player/days`: up to 90 days; a clan card's members: up to 105), totals kept up to date when a
  match is recorded, never added up per request. Four requests read at once, the rest wait. The
  Maps and Modes boards are added up from the matches' rows (two `GROUP BY`s of a few hundred
  rows at most; the period's matches by `g26_matches_by_end`, all time's every match), and kept
  by `MatchHistory::plays` until a match is written: an ask while none was is the newest
  match's id and the kept answer (no scan of the matches on every view).

## What is kept

- `g26_matches`: one row a finished match: its own number (`id`, counting up; the match server's id
  is kept beside it, it is random and repeats across restarts), its `replay_id` (that id with the
  UTC second the match was made, `rec026g_20261014-023456_000000ab`: its recording's file stem
  whether it was recorded or not, so a match stays told apart across restarts), when it ended
  (Unix seconds), how long it lasted, map, mode (as the lobby calls it, `LobbyMode`: a
  free-for-all's twist, Racket or a Saloon, is one of its own), match level, the kind (`public`, `private`,
  `vs_bots`, `mission`: a mission's is served nowhere and counted in no total, top list or bot run; its
  rows are its players, none of its people), the winner (`team0`, `team1`, `draw`, `unknown`, or `most_kills` for a free-for-all,
  which no team wins) and the two teams' points.
- A public match's eligibility, set when it is written (`history::Eligibility`): `counted`, or why
  not: `with_bots` (a bot played; it moved no balance rating either), `few_players` (fewer than 2 accounts
  in it, leavers and late joiners counted; the owner, 2026-12-04: "count all matches with at least 2
  ppl, just not bot matches"; it was 6 until then. The `few_players` matches of 2 to 5 accounts
  written before are counted again once, at srp's first start with it, `g26_meta`
  `few_players_recounted` (`history::recount_few_players`): neither the play time without the
  warm-up nor whether a snapshot was trusted is kept, so the longer of the match's length and its
  longest line must be 5 minutes or more, and a line must have a score, kill or death; a match
  that falls short stays `few_players`. Counted, it is added to the totals as a new one is),
  `short` (under 5 minutes of play, the warm-up left out), `no_result` (no snapshot of it was
  trusted: it has no winner and no numbers, and the rewards paid for none). Every public match is
  served; only counted ones go into totals, favourites, days, top lists and best scores. A player
  whose public matches all did not count is still named, with totals of zeros.
- `g26_match_players`: one row a player who was in the match (finished or left): team, place in
  its team by score (from 1; of a free-for-all, where each is its own team, among everyone by
  kills), its roster place (`seat`), clan at the time,
  score, kills, deaths, the counters below, how long it was in the match (`played_ms`: the
  match server's `time_in_match_ms`, its stays added up, in match time), what the match
  was for it (`outcome`), and the `experience` the match paid it (migration 25).
- A line's `experience` is the rewards' `Reward::played_experience`: the screen's three rows and
  the items' bonus, without the daily bonus's second pay of the rows (`rewards.rs`; a per-minute
  rate measures the play, not the day's first three victories), and not the quests' or the
  levels' pay. A line written before migration 25 has none (NULL): it cannot be worked out
  again, as the items' bonus of the kits then, the experience rate then (`SRP_EXPERIENCE_RATE`
  and its changes) and whether the match was one of the day's first three victories are not kept.
  The totals keep `experience` and `experience_played_ms` (the time of the lines that have
  it) beside `played_ms`, so the rate leaves those lines out rather than diluting them. The
  card's `experience` is the account's whole (`exp_total`: its start, every match of every kind,
  an administrator's changes), not this.
- A line's `outcome` is said once, when the match is settled (`rewards`):
  `won` for one who stayed to the end on the winning team (in a free-for-all: with the most
  kills), `lost` for everyone else of a match that had a winner (one who left lost whatever its
  team did), `neither` for a draw or a match without a known winner. Totals keep wins and losses;
  the rest of the matches were neither.
- `g26_match_humans`: of a match against bots, one row a player who killed a human in it or died
  at a human's hand: those kills (headshots, melee and grenade kills of them) and deaths alone
  (`level_stats::AgainstHumans`). Matches of before it have none.
- `g26_player_totals`, `g26_clan_totals`: the counted public matches added up, at record time, and
  the rows of `g26_match_humans` with their lines' `played_ms`, each a mixed match (`mixed_matches`,
  no win or score). A match counts once for a clan if at least one member played in it, a mixed
  one if one fought a human in it (its clan at the time): a win
  if members won it and none lost it, a loss if members lost it and none won it (members on both
  sides: neither). Score,
  kills, deaths and the counters are its members' rows added up, so a clan's `score_avg` is its
  members' score per match together, and its counted matches are those of `matches?clan=` with `eligibility: counted`.
- Counters (game events, `docs/notes/results.md` §9 and `snapshot_rules.md` §3.1): assists (1),
  headshots (15), grenade kills (25), melee kills (13), batteries put into a container (20),
  artefacts (5: every artefact taken from an anomaly, the results' explorer count and Vostok's old
  `use_artefact`; not exe patch 80's empty-slot bonus, event 16; `artefact-score.md`), and in
  Research the captures (6, a share of a capture in hundredths, served as a number with two
  decimals), shots (22, bullets fired) and hits (23, bullets that hit). Each is summed over the
  kits. Only a match with a trusted snapshot has counters; score, kills and deaths are the
  scoreboard's.
- `g26_match_kits`: one row a kit a player used in a match: its place among the account's three
  kits (0..2, the counters' kit) and that kit's own kills (0), headshots (15), shots and hits.
  `g26_match_kit_items`: what each held, by profile slot: the weapons (slots 7 and 10) and the
  armour (0..6), as items_dict ids; ammo and the pockets are not kept. Names come from the game
  data only when served.
- A kit is used when one of its counters is above 0 in the trusted snapshot (the rule the match's
  wear uses to call a kit worn); a player with none (no trusted snapshot, or nothing done) used
  the kit its account plays, the one the match took. What a kit held is the account's kit as the
  match ended, read before the match is settled. The snapshot's kit in use (`Supplies::kit`) is
  not read: its place is LIKELY only, and a kit that fired, killed or died shows in the counters.
- `g26_player_items`: by player and item, the counted public matches in which a kit the player
  used held the item (once a match however many kits held it), with its kind (`weapon` or
  `armour`, by its slot). No kills or shots by item: the game counts those by kit, and a kit's
  numbers given to each of its items would read as the item's own. In a twist's match (Racket,
  Saloon) the kits were not the accounts' own: a kit is kept with its counters and no items.
- `g26_match_weapons` (migration 20): one row a weapon a player's games counted something of in
  the match (exe patch 165, `kill_weapon.md`; the match result's `PlayerResult::weapons`, from
  the trusted snapshot), by items_dict id: kills, and of them those by a headshot, by a bullet
  that had pierced something (`wall_kills`) and by one that had bounced (`ricochet_kills`);
  deaths with it in the hands; shots and hits (a pellet each); `damage` (the pain its hits took
  off enemies, in ten-thousandths of a pain pool); the kills' distances added up and the longest
  (decimetres); `held_ms`, the time it was in the hands of the player alive. Dict id 0 is what
  the games counted under no weapon (a hit with no bullet, a death or the time with nothing of
  the inventory in the hands): kept, never served. A match of before the patch, or one with no
  trusted snapshot, has no rows. Unlike a kit's items, a twist's match has them: they are the
  weapons that were used.
- `g26_player_weapons`: those rows of the counted public matches added up by player and weapon,
  with the matches that had a row of it; the longest kill is the longest of them.
- `g26_account_names`: a name an account left and when (`until`), written by a trigger of
  `g26_accounts` on every change of `name`, whoever made it (a rename in the lobby, an
  administrator's). The names of before migration 22 are not known. The site says none that an
  administrator took from the account (the audit trail's `nickname` rows): it was taken for a
  reason.
- Not kept, as survarium.pro had them: artefact kills (0.26g has none), clan rating (clans have
  none), skills.
- What happened inside a match (kills in time order) and the game's own lists (Watch, Replays)
  are #1537's, on top of this.
- Each match says where it comes from (`source`, migration 27): `live`, written by srp at its end,
  or `recording`, made again later from its recording (below). A line keeps its match's end
  (`ended_at`) for the order of a player's and a clan's matches.
- A match's play (migration 33, `history::Play`; the Speedruns page's): `played_ms`, from the
  countdown's end to the match's end (the match server's `played_ms`; `duration_ms` counts the
  warm-up), `match_end` (`mode_rule`, `time_limit` or `deserted`), `team_size` (the most roster
  places a team had, bots too), `revision` (the server's `SRP_MIN_PATCH_REVISION`, which the release
  sets to its own; NULL on a server of no release) and `gear_level` (the highest equipment level of
  its players, `Results::match_gear`; NULL after a restart). A line's `whole`: in the match from
  play's start to its end, never away (not left, there at the end, its stays as long as play). A
  match of before the migration has them only from its recording ("Bot runs of before migration
  33", below).

## Favourite weapon (the lobby's Players page)

The owner, 2026-12-08: "rethink the rating; remove it", and in its place on the Players page "just
number of games with most favourite weapon, sorted by this". Then, 2026-12-14: "let's change from
top weapon in matches in leaderboards to highest weapon kills".

- The favourite is the weapon a player killed the most with in its matches that ended in the last
  30 days (`g26_match_weapons.kills`, exe patch 165), its kills of the weapons of every match added
  up; a tie is the weapon of the latest of them. Its number is those kills. A player with no kill
  there has no favourite: an empty cell, and the end of the list.
- Only counted public matches count, as for the site's favourites. No bot is in one, so every kill
  counted is of a human. A match with bots is not: its weapons' kills are of bots and humans
  together, and nothing keeps by weapon which were of humans.
- Kept by srp in memory (`favourite::FavouriteWeapons`, in `GameAccounts`): read from the history
  once at its start (`MatchHistory::held_since`: one query over the window's counted matches), and
  added to as each match is settled (`Results::settle`, before the history is written). A
  player's favourite is worked out when its matches change, and again only when one of them has
  left the window at a read; a request reads what is kept.
- The Players page (`GameAccounts::ranking`): every account but the test bots, the most kills
  first, those with none last, ties by account id; a row's place is its place in that order. Its
  wire is `lobby.md` §2.16; the movie shows the weapon's icon and the number (`PlayerRanking.as`).
- The launcher's page lists its first ten with a favourite: name, clan, level, the weapon's name
  and the number (`GameAccounts::board`).

## Retired copies in the history

A copy no longer in the game (`survarium::v026g::retired_items`: the premium and golden weapons and
armour, the SV-1367 Dusk, the MP7A1 and its Legend, the Snow-20 pieces) is its plain item on every account since its load. The owner,
2026-12-10: the history counts it so too ("only Vychlop exists, which means it should be properly
combined").

- Once in the database's life, at srp's start before the history is read
  (`history::retired_to_plain`, marked `history_retired_made_plain` in `g26_meta` at revision 91,
  and `history_retired_made_plain_2` for the Snow-20 pieces retired after it), every row of a
  copy is made its plain item's, as if the match had been played with it: its weapon counters added
  to the plain item's of the same match and player (the longest kill the longer), its kits' items
  renamed, and the totals (`g26_player_weapons`, `g26_player_items`) added to the plain item's, a
  match that had both counting once. The favourite weapon, a player's weapons and favourite
  equipment, and a match's kits read the result. Recordings are not touched.
- A new match names no copy: an owned one is made plain at the account's load, nothing gives one
  (shop, bundle, drop, reward; the admin's give gives the plain item), and Roulette deals no copy.
- The dry run: `cargo run --release -p session --example retired-items -- <srp.db>
  <server-game-data.db>` (on a copy) prints, per copy, its matches and rows. A copy retired later
  needs a new mark.

## The rating

The visible rating (0.21d's Elo at a tenth of its scale, from 100, moved by a won or lost match)
was removed on 2026-12-08 (the owner: "the rating itself should be removed: from the website, from
the game, from the server and from match calculations").

- No match moves it; nothing shows it: not the lobby (the Players page, the results screen's
  rating score, a match's notice), not the site (a player's card, its matches, the top players,
  a clan's members), not the launcher's page. The results screen's rating before and after
  (`97`) are sent as 0.
- srp's matchmaking level has no rating step (`matchmaking.md` §1); it never added anything in
  practice (a step needs 10 001).
- Kept, never read: `g26_accounts.rating` and `rating_before` (each account's last; 0 for an
  account made since, as the gold and premium columns), and `g26_match_players.rating` (each line's
  rating after, of the matches until then; NULL since). No schema step drops them.
- Not the rating, and unchanged: what the sides of a match are made with (each player's K/D at the
  match's equipment level, `level_stats`, `kd-balance.md`) and the hidden balance rating
  (`g26_balance`, `Account::balance`, in the log's "sides" lines).
- The 0.21d game account's rating (the shared `accounts` table's) is the 0.21d model's: 0.26g never
  moved or showed it.

## Matches of before the history

The history began with revision 68 (2026-11-20 16:57 UTC). The matches of before it that a kept
recording gives (`*.srprec`, `SRP_RECORD_DIR`: every match of six players or more then; of two or more since 2026-12-04) are made again
from it, the owner's go of 2026-11-27 ("can we collect older stats too?"), and added to srp.db once,
marked `recording`.

- What exists (2026-11-27): the recordings of 14 Oct 09:04 to 18 Oct 04:16 UTC (all of them: the
  live host's backup of 2026-10-18 on the jump host), and of 25 Oct and 2 to 17 Nov kept off the live
  host by the corpora of `private/` (2 to 4 Nov nearly every match, the days after a part). The live
  host keeps three days of recordings (`SRP_RECORD_MAX_MB`): 18 Oct to 1 Nov and 18 to 20 Nov are
  gone. An archive of those used is on the owner's external drive.
- `srp-history-backfill extract` reads each recording with one server game data (the kits of the
  match options are read with it): the header, the result note, and the world srp trusted last (the
  upload of the result's `trusted_snapshot_ms`). That world must say every place's kills and
  deaths as the result does, or the match is left out; a free-for-all's counters may be ahead of its
  standing by two (its standing is its first terminal world's, kept through the closing delay,
  `game.rs::observe`). The games of before exe patch 92 wrote a battery's record without its
  progress and held steps (`snapshot::BatteryRecords::BeforePatch92`): read so only here, never by a
  live match.
- `srp-history-backfill bundle` makes each match as srp's settlement had it (`MatchResult`, its
  latest place of an account that came back, `rewards::Judged`) and writes it by the code srp writes
  a match with (`rewards::history_record`, `GameRepository::record_match`), into a copy of srp.db.
  Its eligibility, outcome, places, totals by player, clan and item are srp's own by that. The
  bundle holds those rows and what they added to the totals.
- `scripts/history-backfill/apply.py` adds the bundle to srp.db at a release, with srp stopped (the
  release's one-off scripts): a dry run first, on the newest copy, whose numbers the owner sees. It
  never touches the accounts, the balance, `level_stats`, `map_plays`, rewards or
  quests: those took the matches when they were played. `--undo` takes them out again.
- Left out: a match of a room with a PIN (its report says so; a recording does not), one against
  the server's bots, a free-for-all from revision 59 (2026-11-14 15:39 UTC; its twist, Racket or
  Saloon, is not recorded), a recording that stopped before the match's end.
- What a line lacks: its experience (`null`: the pay of then is not kept);
  weapons (no game of before exe patch 165, 2026-11-22, counted them). A kit is the one the match
  gave (the options), not the account's as the match ended; a player that did nothing has no kit
  (srp kept the kit it played); where the options do not read with today's game data (their srp block
  of then), a kit has no items and a line no clan.
- The check against srp itself: the recordings of 94 matches srp wrote live, made again into a copy
  whose history was emptied, compared by `scripts/history-backfill/compare_live.py`: 1223 lines,
  every number equal (score, kills, deaths, every counter, place, seat, presence, outcome, time); 70
  lines without their clan (the 12 matches whose options did not read); 1995 kits with their
  counters equal, 1653 of the 1776 with items the same items; 5 free-for-alls of a twist (left out).

## Bot runs of before migration 33

A match against the bots written before migration 33 is given its play once from its recording (the
owner, 2026-12-07: "backfill past bot matches ... if not hard"): `srp-history-backfill plays`. A
recording of a match against the bots is kept for one human (`record.rs`); its result note is the
match server's result as srp settled it (`game.rs::result_note`; srp copies it field for field,
`srp::v026g::match_result`), so its play and every line's `whole` are made by srp's own code
(`rewards::play_of`, `rewards::whole`), nothing estimated. Its revision is that of the srp that made
it: the last live srp start at or before its header's `began_unix_ms`
(`scripts/history-backfill/srp_starts.tsv`, from srp's start copies of srp.db). Its `gear_level` stays
NULL (`Results::match_gear` was never recorded).

- Left out, each counted: no recording kept (the live host keeps the newest 5 GB,
  `SRP_RECORD_MAX_MB`: on 2026-12-07 the matches made from 3 Dec 16:29 UTC on, 652 of the 4713 bot
  matches since 20 Nov); a recording that does not read or has no result note (a server stopped
  mid-match); one that disagrees with srp.db (its duration, or a line's account, team or kills);
  play never began; made before revision 73's start.
- Idempotent: it writes only a match still without its play (`played_ms` NULL), so a second run
  writes nothing. Without `--apply` it only reads (srp running or not) and prints the counts by
  revision, how many are runs, why the others are left out, and a sample.
- At the release that ships migration 33 (revision 88), after the swap, on the live host (the image
  has the tool; `<volume>` is srp26's data volume, `srp26_srp26-data`):

  ```sh
  docker run --rm -v <volume>:/srv/srp/data --entrypoint srp-history-backfill srp-026g:latest \
      plays --db /srv/srp/data/srp.db --recordings /srv/srp/data/recordings
  ```

  shows its numbers; then, with the owner's go for a second short stop (the release skill's one-off
  step), `docker compose stop srp26`, the same command with `--apply` (it copies srp.db to
  `backups/srp-<unix>-before-bot-plays.db` first), `docker compose start srp26`. The Speedruns page
  reads the runs at its start.

## The API

- `GET` only, JSON, no sign-in; on the 0.26g site only. `lang=en|uk` names maps and modes.
- `400 {"error":"bad request"}` for a bad parameter, `404 {"error":"not found"}` for an unknown or
  non-public one (a list of an unknown player is `200` with no matches), `503 {"error":"no history"}`
  when srp keeps no database (`SRP_DB=off`), `500 {"error":"failed"}` when its read fails (logged).
- No settings of its own: it reads the `srp.db` srp writes.
- Every list of matches is in the order they ended, newest first (`ended_at`, the number breaking a
  tie): a match of before the history written later (below) has a higher number than the matches
  after it, and is listed among them by its end. Paging is by a match: `before=<id>` gives the
  matches that ended before the match `id` (a number of no match: before the latest match numbered
  under it); `next` is the value for the next page after a full one, `null` after a shorter one (a
  full last page is followed by an empty one). `limit` is 1..50 (default 15). A player's matches
  page by `after=` instead (below).

Common objects:

- A player: `{"id":1042,"name":"Sheep","clan":{"id":7,"tag":"SKH"}}` (`clan` is `null` without
  one; the current clan, registered ones only).
- Totals: `{"matches":120,"mixed_matches":8,"wins":64,"losses":52,"kills":900,"deaths":700,"assists":210,
  "score":30500,"headshots":180,"grenade_kills":12,"melee_kills":3,"batteries":40,"captures":5.5,
  "artefacts":25,"shots":52000,"hits":15600,"accuracy":0.3,"kd":1.29,"win_rate":0.533,
  "score_avg":254.2,"played_s":93600,"kills_per_minute":0.58,"experience":180000,
  "experience_per_minute":115.4}`. `matches`: every match, `mixed_matches` of them against bots
  (mixed: their fights among humans alone, no win, loss or score). `kd` = kills / deaths (deaths 0
  counts as 1), two decimals; `win_rate` 0..1, three decimals, and `score_avg`, one decimal, of the
  counted public matches (`matches` - `mixed_matches`), `null` without one; `accuracy` = hits /
  shots (0 with no shot), 0..1, three decimals. The counted public matches less `wins` and
  `losses` were draws or had no known winner. `played_s`:
  seconds in those matches, the players' own (each line's stays). `kills_per_minute`: kills by
  them, two decimals. `experience`: what those matches paid for the play (a line's
  `experience`), of the lines that have it; `experience_per_minute`: that by those lines' time
  alone, one decimal. Both rates are `null` without a millisecond to divide by.
- A match: `{"id":5531,"replay_id":"rec026g_20261103-115320_5e1a09c3","ended_at":1793500000,"duration_s":845,"map_id":3,"map":"Vostok",
  "map_key":"level_03","mode":"Protective device","rules":2,"level":12,"winner":0,"team_points":[5,3],"players":12,
  "eligibility":"counted"}`. `winner` is 0 or 1, `"draw"`, `"free_for_all"` (no team wins one:
  its lines' `outcome` says who did) or `null` when not known. `map`, `map_key` (the map's
  key in the wiki's Maps page, its project's folder) and `map_icon` (the address of the map's
  picture as the rooms draw it, by its level and weather: `servers/web-server/src/icons.rs`,
  its configs' loading screen, cut by the lobby's table `LoadingPictures.tsv`, which the rooms read too) are `null` for a map the
  game data no longer has; `mode` is the text the rooms name the mode by ("FFA: Racket"), `rules` its rules' number
  (the Maps page's mode: the page links a map as `/wiki/maps#<map_key>/<rules>`).
- A player's line of a match: `"team":0,"place":1,"outcome":"won","left":false,
  "score":310,"kills":14,"deaths":6,"kd":2.33,"assists":4,"headshots":3,"grenade_kills":1,
  "melee_kills":0,"batteries":2,"captures":0,"artefacts":1,"shots":420,"hits":130,
  "accuracy":0.31,"kits":[...]`. `outcome` is `"won"`, `"lost"` or `"neither"`; a line has its
  `played_s` and `experience` too (`null` before migration 25).
- A kit of a line (`kits`, the kits the player used, by place): `{"kit":0,"kills":12,
  "headshots":3,"shots":380,"hits":120,"accuracy":0.316,"weapons":[{"slot":7,"id":155,
  "key":"ak_74m","name":"AK-74M"},{"slot":10,"id":60,"name":"TT-33"}],"armour":[{"slot":0,"id":301,
  "name":"Helmet"}]}`. `kit` is its place among the player's three kits (0..2); the counters are
  the kit's, not a weapon's; `weapons` and `armour` are by slot, `id` the items_dict id, `name`
  the game data's in `lang` (`null` for an item it no longer has). A match with no trusted
  snapshot has its kit with counters 0.
- An item of `player/equipment`: `{"id":155,"key":"ak_74m","name":"AK-74M","icon":"/wiki/icons/items/ak_74m.webp?v=…","matches":40}`: the
  counted public matches in which a kit the player used held it. `key` is its items_dict name
  (`null`, as `name`, for an item the game data no longer has): the page links a favourite to its
  card in the wiki by it (`/wiki/weapons#wpn_<key>`, `/wiki/equipment#<key>`).
  `icon` is the address of its lobby icon (`null` without one), in every item of the API; the
  page draws it left of a favourite's name.

### `GET /api/history/player?name=<name>` or `?id=<id>`

A player's card. `name` is the in-game name, exact (Latin letters in any case), or, with no
player of that name now, one a player left (the last to leave it). `names`: the names
it left (fifty at most), the last left first, each with `until` (UTC seconds). `skills`: the
skills it has points in, `[skill id, points]` each, in the order it took them. `404` for an
account without a public match, as for no account.

```json
{"player":{"id":1042,"name":"Sheep","clan":{"id":7,"tag":"SKH"}},
 "names":[{"name":"Baran","until":1795000000}],
 "level":34,"experience":1234567,"skills":[[101,5],[102,3],[201,3]],
 "totals":{"matches":120,"wins":64,"losses":52,"kills":900,"deaths":700,"assists":210,"score":30500,
           "headshots":180,"grenade_kills":12,"melee_kills":3,"batteries":40,"captures":5.5,
           "artefacts":25,"shots":52000,"hits":15600,"accuracy":0.3,"kd":1.29,"win_rate":0.533,
           "score_avg":254.2}}
```

### `GET /api/history/player/matches?id=<id>&by=<key>&order=<desc|asc>&after=<n>&limit=<n>`

A player's public matches: the match, the player's line and its kits; the largest `by` first, or
the smallest with `order=asc`, at most `limit` (1..50, default 15) after the first `after`
(0..10000). `by`: `ended` (the default: the newest first, as every list of matches), `level`,
`place`, `score`, `kills`, `deaths`, `kd`, `accuracy`, `assists`, `headshot_rate`; ties
newest first. A match without a value (no shot for `accuracy`, no kill for `headshot_rate`) comes
last either way. `next` is the `after` of the next page after a full one,
`null` after a shorter one. By their end the matches are read off the player's index; by another
key all its lines are sorted (one player's: a few hundred).

```json
{"matches":[{"id":5531,"replay_id":"rec026g_20261103-115320_5e1a09c3","ended_at":1793500000,"duration_s":845,"map_id":3,"map":"Vostok","map_key":"level_03",
             "mode":"Protective device","rules":2,"level":12,"winner":0,"team_points":[5,3],"players":12,
             "eligibility":"counted","team":0,"place":1,"outcome":"won","left":false,"score":310,"kills":14,
             "deaths":6,"kd":2.33,"assists":4,"headshots":3,"grenade_kills":1,"melee_kills":0,
             "batteries":2,"captures":0,"artefacts":1,"shots":420,"hits":130,"accuracy":0.31,
             "kits":[{"kit":0,"kills":12,"headshots":3,"shots":380,"hits":120,"accuracy":0.316,
                      "weapons":[{"slot":7,"id":155,"name":"AK-74M"}],
                      "armour":[{"slot":0,"id":301,"name":"Helmet"}]},
                     {"kit":2,"kills":2,"headshots":0,"shots":40,"hits":10,"accuracy":0.25,
                      "weapons":[{"slot":7,"id":170,"name":"SVD"}],"armour":[]}]}],
 "by":"ended","order":"desc","next":15}
```

### `GET /api/history/player/equipment?id=<id>&limit=<n>`

A player's favourite equipment: its most used weapons and armour of its counted public matches, each list
by matches, most first (ties: the higher id first), at most `limit` (1..50, default 10). Kept up
to date when a match is recorded (`g26_player_items`). An account without a public match has
both lists empty, as an unknown one.

```json
{"weapons":[{"id":155,"name":"AK-74M","matches":40}],
 "armour":[{"id":301,"name":"Helmet","matches":52}]}
```

### `GET /api/history/player/kits?id=<id>`

A player's kits now: what the lobby's "Information about the player" window shows of anyone
([player_gear.md](player_gear.md)), from the same source, the account made into the lobby's
account body (`wire::account_body`, the game's `93`); the page's Equipment tab
(`web-server/src/kits.rs`). Only for a player the site shows (one with a public match; 404
otherwise). Each kit: `name` (`null`: the page names it by its place), `level` (the game's
equipment level, `matchmaking::kit_level`), `weapons` (each with its `ammo`), `armour` (each
with its slot's `label`, the lobby's word), `pockets` and `ammo` (the four slots after the
pockets; each with its `count`). An item: `id`, `key`, `name` and `icon` as in
`player/equipment`; `custom_name`, the name its owner gave it (always `null` until the
account keeps one; `kits.rs` `custom_name` is where it is read); `level` (`null` for none);
`wiki` (`weapons`, `equipment` or `null`); `modules` (a weapon's kit unpacked from the game's
records, any item's camouflage and decals: `label`, `name`, `icon`); `bonuses` (what it comes
with, then what it rolled: `icon`, `name`, `value` as the lobby prints them, and `tone`,
`best` gold, `gain` green or `loss` red, by the lobby's rule, [max-bonus.md](max-bonus.md);
the site's reading of it is `modifiers::tone`). Nothing else of the account: no other
inventory, no item ids.

```json
{"kits":[{"name":"Night raid","level":10,
  "weapons":[{"item":{"id":3,"key":"ak_74m","name":"AK-74M","custom_name":null,"icon":"…","level":10,"wiki":"weapons",
     "modules":[{"label":"Optics","name":"PSO-1 optical sight, x4","icon":null}],
     "bonuses":[{"icon":"…","name":"Damage","value":"+5%","tone":"best"}]},
   "ammo":[{"item":{…},"count":120}]}],
  "armour":[{"label":"Helmet","item":{…}}],"pockets":[{"item":{…},"count":1}],"ammo":[]}]}
```

### `GET /api/history/player/weapons?id=<id>&by=<key>&order=<desc|asc>&limit=<n>`

What a player did with each weapon in its counted public matches, as its games counted it
(`g26_player_weapons`): the weapons it fired or killed with (a grenade or a trap that killed is
one), the largest `by` first, or the smallest with `order=asc` (ties: more kills, more shots,
then the lower id), at most `limit`
(1..50, default 50). `by`: `kills` (the default), `kd`, `kills_per_minute`, `headshot_rate`, `accuracy`,
`kill_distance` (the average), `wall_kills`, `wall_kill_rate` (through-wall kills divided by kills), `ricochet_kills`, `held`; a weapon without a kill
(a shot, time in the hands) comes last by a ratio of them, either way. `id`, `key`, `name` and `icon` are the item's, as in `player/equipment`. `deaths` are the player's
with it in the hands, and `kd` is by them; `kills_per_minute` is by the time in the hands,
two decimals (`null` never held); `damage` is in enemies' whole pain pools;
`kill_distance_m` is the kills' average (`null` without a kill), `longest_kill_m` the longest;
`held_s` the time in the hands. An account whose games counted none has an empty list, as an
unknown one.

```json
{"by":"kills","order":"desc","weapons":[{"id":155,"key":"ak_74m","name":"AK-74M","matches":40,"kills":310,"deaths":190,
             "kd":1.63,"kills_per_minute":0.87,"headshots":62,"wall_kills":14,"ricochet_kills":2,"shots":9800,"hits":2900,
             "accuracy":0.296,"damage":402.5,"kill_distance_m":31.3,"longest_kill_m":84.5,
             "held_s":21400}]}
```

### `GET /api/history/player/days?id=<id>&days=<n>`

A player's counted public and mixed matches added up by day (UTC), oldest first, days without a match
left out.
`days` is 1..90 (default 30).

```json
{"days":[{"day":"2026-10-31","matches":6,"wins":4,"losses":2,"kills":50,"deaths":31,"assists":9,
          "score":1700,"headshots":11,"grenade_kills":1,"melee_kills":0,"batteries":3,"captures":0,
          "artefacts":2,"shots":2400,"hits":700,"accuracy":0.292,"kd":1.61,"win_rate":0.667,
          "score_avg":283.3}]}
```

### `GET /api/history/matches?before=<match>&limit=<n>&clan=<clan id>`

The latest public matches, newest first; with `clan`, those a member of that clan played in.

```json
{"matches":[{"id":5531,"replay_id":"rec026g_20261103-115320_5e1a09c3","ended_at":1793500000,"duration_s":845,"map_id":3,"map":"Vostok","map_key":"level_03",
             "mode":"Protective device","rules":2,"level":12,"winner":0,"team_points":[5,3],"players":12,
             "eligibility":"counted"}],
 "next":5530}
```

### `GET /api/history/match?id=<match>`

A public match and every player's line with its kits, by team, then place.

```json
{"match":{"id":5531,"replay_id":"rec026g_20261103-115320_5e1a09c3","ended_at":1793500000,"duration_s":845,"map_id":3,"map":"Vostok","map_key":"level_03",
          "mode":"Protective device","rules":2,"level":12,"winner":0,"team_points":[5,3],"players":12,
          "eligibility":"counted"},
 "players":[{"player":{"id":1042,"name":"Sheep","clan":null},"level":34,
             "team":0,"place":1,"outcome":"won","left":false,"score":310,"kills":14,
             "deaths":6,"kd":2.33,"assists":4,"headshots":3,"grenade_kills":1,"melee_kills":0,
             "batteries":2,"captures":0,"artefacts":1,"shots":420,"hits":130,"accuracy":0.31,
             "kits":[{"kit":0,"kills":14,"headshots":3,"shots":420,"hits":130,"accuracy":0.31,
                      "weapons":[{"slot":7,"id":155,"name":"AK-74M"}],
                      "armour":[{"slot":0,"id":301,"name":"Helmet"}]}]}]}
```

`replay` (in the answer, beside `match` and `players`): whether the match has a replay to ask
for, one made or a recording kept to make it from.

### `GET /api/history/replay?id=<match>`

A visitor asks for a public match's replay (`docs/notes/replay_watch.md`: the same desk the
lobby's "Watch replay" asks, `Replays::ask_for_site`). Nobody is signed in, so any public match
may be asked for (the owner, 2026-11-20; a player's own was a courtesy already), and nothing is
kept of the ask: the page asks again every two seconds while the answer is `preparing`.

- `{"status":"preparing","place":1}`: its recording is being converted (`place` in the line; the
  first ask for a kept recording queues it, one conversion at a time, 20 waiting at most).
- `{"status":"ready","url":"/replays/<token>","size":5120000,"sha256":"..."}`: the file is the
  game's own replay (`.sur`), which the updater opens. The token is the site's one of that match,
  its visitors' together for ten minutes; 16 such matches at most at a time, then `busy`.
- `{"status":"incompatible"}`: recorded by games older than the oldest replayable revision (the
  visitor is taken to run the newest game). `gone`, `not_recorded`, `failed`, `busy`, `off`: as
  the lobby's (`replays::Status`).
- An address may ask 40 times a minute; past that, `429 {"error":"too many"}`.
- `404` for an unknown or non-public match.

### `GET /api/history/top?by=<key>&order=<desc|asc>&after=<n>&limit=<n>`

The top players by their totals. `by`: `matches`, `wins`, `win_rate`, `kills`, `kd`,
`score_avg`, `headshot_rate`, `wall_kill_rate`, `accuracy` (default `matches`); `order`: `desc` (the largest first,
the default) or `asc`, here and in `clans`; `limit` 1..50 (default 50); `after`: how many
players of the list come before the page (0..10000, default 0), and `more` says whether one
follows it (the page's "More players", the owner, 2026-11-20). The
ratios `score_avg`, `win_rate` and `wall_kill_rate` list only the players with at least 5 counted
public matches (`SCORE_AVG_MIN_MATCHES`; the owner, 2026-11-20: it was 20), `kd` and
`headshot_rate` those with 5 counted or mixed. Players with a counted public or mixed match only;
`matches` sorts by every match. `accuracy` lists only the players with at least 1000 shots in their counted public
matches (`ACCURACY_MIN_SHOTS`; a few lucky shots do not top it), best first; ties by account.
A player's `wall_kill_rate` divides through-wall kills by all kills counted in the weapon records.
It is null when those records contain no kills and sorts last in either direction.

```json
{"by":"kills","order":"desc","after":0,"more":false,
 "players":[{"player":{"id":1042,"name":"Sheep","clan":{"id":7,"tag":"SKH"}},"level":34,
             "wall_kill_rate":0.14,"totals":{"matches":120,"wins":64,"losses":52,"kills":900,"deaths":700,
             "assists":210,"score":30500,"headshots":180,"grenade_kills":12,"melee_kills":3,
             "batteries":40,"captures":5.5,"artefacts":25,"shots":52000,"hits":15600,
             "accuracy":0.3,"kd":1.29,"win_rate":0.533,"score_avg":254.2}}]}
```

### `GET /api/history/best?period=<hour|day>`

The 20 best single-match scores of counted public matches that ended in the period (default `day`), banned
accounts left out.

```json
{"period":"day",
 "rows":[{"player":{"id":1042,"name":"Sheep","clan":null},"match":5531,"ended_at":1793500000,
          "level":12,"map":"Vostok","map_key":"level_03","mode":"Protective device","rules":2,"score":420,"kills":20,"deaths":3}]}
```

### `GET /api/history/today?limit=<n>`

The day's leaders: the players' counted public and mixed matches that ended since midnight (UTC,
`since`) added up as their totals add them (a mixed match its kills of humans and its time), the
`limit` (1..50, default 5) with the most of each (ties: the older account; nobody with none),
banned accounts left out. A day's lines are read (its matches by their end, each one's players and
fights).

```json
{"since":1793491200,
 "leaders":{"kills":[{"player":{"id":1042,"name":"Sheep","clan":null},"value":64}],
            "assists":[],"score":[],"wins":[],"played_s":[]}}
```

### `GET /api/history/totals`

Everything counted, added up: the players with a counted public or mixed match, those matches, and
those players' totals together.

```json
{"players":812,"matches":5120,"kills":415000,"assists":96000,"shots":21400000,"hits":5560000,
 "accuracy":0.26,"played_s":41000000}
```

### `GET /api/history/clans?by=<key>&order=<desc|asc>&limit=<n>`

Registered clans by their totals. `by`: `matches` (default), `level` (by experience), `members`
(accepted), `wins`, `kills`, or the ratios `win_rate`, `kd`, `score_avg`, `headshot_rate`, which
list only the clans with at least 5 matches, counted public ones for `win_rate` and `score_avg`
(`SCORE_AVG_MIN_MATCHES`, as the players');
ties by clan id; `limit` 1..50 (default 50).

```json
{"by":"matches",
 "clans":[{"id":7,"name":"Skhid","tag":"SKH","level":5,"members":18,
           "totals":{"matches":400,"wins":230,"losses":150,"kills":3100,"deaths":2500,"assists":700,
           "score":98000,"headshots":610,"grenade_kills":40,"melee_kills":9,"batteries":150,
           "captures":12.25,"artefacts":90,"shots":180000,"hits":52000,"accuracy":0.289,
           "kd":1.24,"win_rate":0.575,"score_avg":245}}]}
```

### `GET /api/history/maps?period=<day|week|month|all>`

The counted public matches of the period (default `all`; `day`: the 24 hours to the current
one's end, `week`/`month`: the 7 or 30 UTC days to today's) by map (its level: every ported
version its own), in the rooms' create window's order. A map's `matches`, `duration_s` and `sides`
are its team matches' (no free-for-all: `sides` `null` without one); `modes`: each mode played
on it, every free-for-all one, in the window's mode order, each with its own and its weathers
(map ids), day, evening, rain; the free-for-all's `versions`: its variants, each with its own and
its weathers. `duration_s`: the matches' average length. `sides`: how the team matches ended, `wins`
team 1's and team 2's, as `team_points` (`win_rates`, `draw_rate`: shares of them, three
decimals; `unknown`: a match no trusted snapshot told the end of); `null` for a free-for-all.
`map_key` of a mode: its first weather's. `weather`: the rooms' word, `null` without one. A map
the server does not offer (retired, or out of the game data) and a mode it offers no map of:
left out, their matches in no row and not in `matches`.

```json
{"period":"all","matches":120,
 "maps":[{"map":"Rudnya","map_key":"level_01","map_icon":"/wiki/icons/maps/1_1.webp?v=…","matches":36,"duration_s":845,
          "sides":{"wins":[17,15],"draws":4,"unknown":0,"win_rates":[0.472,0.417],"draw_rate":0.111},
          "modes":[{"mode":"Protective device","mode_url":"/wiki/modes?lang=en#protective-device","rules":2,"map_key":"level_01",
                    "matches":30,"duration_s":860,
                    "sides":{"wins":[14,12],"draws":4,"unknown":0,"win_rates":[0.467,0.4],"draw_rate":0.133},
                    "weathers":[{"map_id":3,"weather":"day","map_key":"level_01","map_icon":"…",
                                 "matches":20,"duration_s":850,"sides":{…}}]}]}]}
```

### `GET /api/history/modes?period=<day|week|month|all>`

The counted public matches of the period by mode (every free-for-all one, its variants in its
`versions`, each with its matches, share, average length and trend), in the create
window's order, each with its popularity's `rank` (1: the most played; ties: that order), its
`share` of them all (three decimals), average length and `trend`: its matches in
each step of `steps` (each step's start, Unix seconds; `step`: `hour` for a day, `day` for 7 or
30 days, `week` for all time, the last 26). Only the modes the server offers a map of: `matches`
is the matches of the modes listed, and the shares are of them. `pairs`: the ten most played
map + mode pairs, of the maps the server offers (a mode's `matches`, `share` and `trend` count
its matches on a map it no longer offers too).

```json
{"period":"week","matches":60,"step":"day","steps":[1793059200,…],
 "modes":[{"mode":"Team Deathmatch","mode_url":"…","rules":4,"rank":1,"matches":24,"share":0.4,"duration_s":840,"trend":[2,5,3,4,3,4,3]}],
 "pairs":[{"map":"Rudnya","map_key":"level_01","map_icon":"…","mode":"Team Deathmatch","mode_url":"…","rules":4,"matches":9,"share":0.15}]}
```

### `GET /api/history/bot-runs?runners=<solo|team>&revision=<n>&team_size=<n>`

The Speedruns page (`/speedruns`, a tab of the site's own beside Stats, the owner, 2026-12-07: off the
stats page; `history/runs.rs`, drawn by the stats' script; its address keeps `by=kills`, `map=`,
`runners=team`, `size=`, `revision=`). A run is a match against the server's bots (`vs_bots`:
Play vs Bots, or a room made with bots) with its play kept, that came to its own end
(`mode_rule` or `time_limit`; not deserted or stalled; a server stop settles nothing), whose
humans were all on one side and all `whole`: one human a solo run, two or more a team run. Its
time is `played_ms` and its kills are the humans' total. Each level and mode has one board.
All weathers count together before ranking. Ported versions retain their own levels. Boards follow
the bot menu order, then any other playable maps with qualifying runs. Retired maps have no board.
`map_id` identifies the preferred weather (day first). Links to any of the board's `map_ids` open
the same list. Each run shows side, team size, party, revision and equipment level. `fastest`: the runs their side won,
the shortest first (ties: the earlier); `kills`: every run, a loss too, the most first (ties: the
shorter, then the earlier). Each lists a player's (a group's: the same accounts in any order) best
run once, 20 at most, of the revision and team size asked (all by default; nothing resets at a
release). Banned players' runs are left out. `revisions` are those of all runs; `team_sizes` every size a match against bots can have (the game data's `pvb/sizes`, Play vs Bots' and rooms' with bots) and any other a run was of.
Read from `MatchHistory::bot_runs` (every bot match with its play, kept until a match is written).

```json
{"runners":"solo","revision":null,"team_size":null,"revisions":[88,87],"team_sizes":[6,8],
 "maps":[{"map_id":61,"map_ids":[61,63,65],"map":"Rudnya","map_key":"level_01","map_icon":"…","mode":"Protective device",
          "mode_url":"…","rules":2,
          "fastest":[{"players":[{"id":1042,"name":"Sheep","clan":null}],"time_ms":312400,"kills":31,
                      "won":true,"side":0,"team_size":6,"party":1,"revision":88,"gear_level":12,
                      "ended_at":1793500000}],
          "kills":[…]}]}
```

### `GET /api/history/clan?id=<clan>` or `?tag=<tag>`

A registered clan: its totals and its members with a public match, each with their own totals (all
their counted public matches), commander first, then by score. `members` counts every member, listed or
not; `leader` is `null` when the commander has no public match.

```json
{"clan":{"id":7,"name":"Skhid","tag":"SKH","level":5,"members":18,
         "leader":{"id":1042,"name":"Sheep","clan":{"id":7,"tag":"SKH"}}},
 "totals":{"matches":400,"wins":230,"losses":150,"kills":3100,"deaths":2500,"assists":700,
           "score":98000,"headshots":610,"grenade_kills":40,"melee_kills":9,"batteries":150,
           "captures":12.25,"artefacts":90,"shots":180000,"hits":52000,"accuracy":0.289,
           "kd":1.24,"win_rate":0.575,"score_avg":245},
 "members":[{"player":{"id":1042,"name":"Sheep","clan":{"id":7,"tag":"SKH"}},"commander":true,
             "level":34,"totals":{"matches":120,"wins":64,"losses":52,"kills":900,
             "deaths":700,"assists":210,"score":30500,"headshots":180,"grenade_kills":12,
             "melee_kills":3,"batteries":40,"captures":5.5,"artefacts":25,"shots":52000,
             "hits":15600,"accuracy":0.3,"kd":1.29,"win_rate":0.533,"score_avg":254.2}}]}
```
