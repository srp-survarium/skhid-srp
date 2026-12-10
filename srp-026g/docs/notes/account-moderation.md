# Account moderation by the admin

The rules the code and the tests follow. Code: `session::v026g::moderation`
(the plan and the change), `GameAccounts::write_admin` and
`GameAccounts::admin_actions` (the write and the audit trail),
`servers/web-server/src/moderation.rs` (the page). Server-only: no exe or
content change, `REVISION` unchanged, no `simulation_changes` row. Needs a
server release before use.

## The two admin pages (2026-12-07)

The same forms, the same handlers, on two pages:

- **The server page**, `/<SRP_ADMIN_PATH>`, as before: `SRP_ADMIN_TOKEN` in
  the form, only from `SRP_ADMIN_IPS`, reached through the jump host.
  Anyone with server access acts there; `release/moderate` and release.sh
  use it. Its lines in the admin log say `Admin on the server page from
  <address>: …`.
- **`/admin`** on the site (nothing links to it), for the game accounts
  whose role is admin (`session::Role`, the `accounts.role` column, schema
  step 10). They sign in with their game login and password, checked
  against its hash as a game's sign-in is. A banned account, or one whose
  password a game has not set yet, is refused; a ban or the end of the role
  signs its open sessions out at their next request. A session is a random
  cookie (`HttpOnly`, `Secure`, `SameSite=Strict`, 12 hours, in memory: a
  restart signs everyone out), and every form carries the session's form
  token. Failed sign-ins: 5 of an address or of a name in a quarter of an
  hour lock it for the rest of it. Its lines in the admin log name the
  account: `Admin <login> (#<id>) from <address>: …`.
- **Admins:** made one, or a player again, only on the server page's
  Admins tab or with `release/moderate admin <name> on|off`. The last admin
  stays one.
- **What `/admin` may not do** (the owner, 2026-12-07): give or take money
  or items, change an account's level, experience or reputation (the
  Account tab), set the bots, make a new account, plan a maintenance, make
  or remove admins. The server page keeps all of them (`release/moderate
  add-account` goes through it). The page decides the
  forms it has (`PageAuth::has`): it shows none of those tabs, and a form of
  one sent to it is refused.
- **The account a form names** (the owner, 2026-12-07: every form alike;
  `Web::resolve_account`): ban, unban, mute, unmute, password, rename,
  kick, a player's page, the logs' filter and the server page's own tabs
  take it one way. `#178` is the account of that id; `178`, a user name or
  a name players see (the site's or the 0.26g character's, in any case) is
  every account it can mean. One is the account; several are refused,
  each listed with its id, never one guessed. Each answer names the
  account as `#178 Fasojib`. The page's own buttons send `#<id>`. The logs'
  filter shows the lines of the account it names, else the lines holding
  its text.
- **Tables:** short values (accounts, dates, addresses) keep to one line,
  notes and reasons break between words and take the width left; a table
  wider than a phone scrolls sideways.
- **VPN and hosting marks** (the owner, 2026-12-07): beside an address of a
  known VPN or hosting network, its name ("VPN: Mullvad", "hosting:
  Hetzner"): online, sign-ups, sign-ins, a player's page and addresses,
  bans, the password check, and `release/moderate who`/`joins`. Offline:
  `servers/web-server/networks/known.tsv` lists the networks by AS number
  (each checked against the AS name), `ranges.tsv` holds their address
  ranges, made by `networks/build` from iptoasn.com's public-domain table
  (about 860 KB, 23,000 ranges, built into the server; refreshed at each
  release). Home and mobile networks get no mark; nothing is guessed from
  other signs.
- **Countries** (the owner, 2026-12-07): beside each of those addresses its
  country's code, its name on hover ("UA"); for a VPN or hosting address,
  "VPN: Mullvad, exit in NL": the exit's country, not the player's. From
  DB-IP's IP to Country Lite (CC BY 4.0: IP geolocation by DB-IP,
  https://db-ip.com; credited here, not on the admin pages, the owner,
  2026-12-10), an IP-to-country table (iptoasn's
  country is the network owner's). `networks/build countries` makes
  `networks/countries.tsv` (about 12 MB, 711,000 ranges; not committed):
  `release.sh` fetches the image's in its preflight and the Dockerfile
  copies it in (`SRP_COUNTRIES`); a local
  server and `release/moderate` read the one in the folder. Without it no
  country is shown, and the server logs why. The names on hover are
  `networks/country-names.tsv` (English, committed).
- **Chat mutes:** the Mute tab lists those in force, the soonest to end
  first: the account, the end, the reason, who muted it and when (its row
  of the audit trail), an Unmute button (`unmute_id=#<id>`).
- **Forms:** the tabs as before, and: sign-ups open/close from the Bans tab
  too, a new account with an optional password, the Admins tab (the server
  page's).
- **A ban:** a note only admins see, and what the player sees in the game,
  chosen of the reasons the patched game shows (`ban_reason::BanReason`,
  `Ban::told`, schema step 11; default "Decision of the administration.").
  The note never reaches the player. A ban from before the choice keeps
  the reason its note's words name. `release/moderate ban --reason NOTE
  --player-reason <st_srp_ban_reason_* name>`.
- **`/admin`'s views:** Online (who is on the server, the matches; a player
  in a match can be taken out of it: the match server removes their game
  and gives their place up, as when they leave), Sign-ups, Sign-ins, Game
  logs, Admin log (newest first, 100 a page, a filter; the game logs a
  report a table, 30 a page, each entry in words with how many players of
  the log read have the same one: `game_log.rs`), and a player's page
  (account, ban and mute with buttons to lift them, addresses and the
  other accounts last seen on them, sign-ins, admin actions, game logs).
  The logs are srp's own files in `SRP_LOG_DIR`, the last 2 MiB of each.
- **Admin log:** every action of either page is a line of `logs/admin.log`
  (target `admin`), kept as srp's other logs are; the audit trail
  (`g26_admin_actions`) names the admin the same way.

## Live nickname changes (2026-11-12)

The **Rename** tab takes the account (`#<id>`, or a name only one account
has: see "The account a form names"), the new nickname and an admin-only
reason. It applies immediately without
charging, ending sessions or restarting the server. Account IDs, logins,
passwords, friends and progress stay unchanged. It also works for an account
that has not entered the 0.26g lobby yet.

The same action is available through the existing authenticated script transport:

```sh
release/moderate rename 777 Mamoru_777 --reason "duplicate nickname"
release/moderate rename 777 Mamoru_777 --reason "duplicate nickname" --dry-run
```

This command never resolves a nickname to an account and never edits SQLite.
Use `release/moderate who Mamoru` to inspect IDs first. `--dry-run` makes no
network request and displays no credentials. A rejected rename exits 1; a rename
applied in memory whose write failed or is pending exits 2 and reports that state.
An older server without this action is refused, not reported as success.

`SessionStore::admin_rename_026g` shares the paid-rename/registration namespace
lock and the same `Nickname` parsing and Cyrillic/Latin lookalike rules. It
also serializes first lobby entry through `SessionStore::sign_up_026g`, so
creating the game account cannot restore a name read before an admin rename. It
updates the shared account and its game copies, then attempts an immediate shared
account write. The panel writes the 0.26g copy with a `nickname` audit row (old
name, new name, reason and admin address). These are separate writes: each result
is reported, and the savers retry a busy/refused write. Startup reconciles the
game name from the shared account. `AccountChanged` updates the connected
player's cached name and base-info packet, refreshes friends (including friends
of offline accounts), and marks the squad display for refresh.

This capability needs a server deployment once. The existing collision cleanup
required before schema 8 still uses the stopped-server repair tool described in
`social.md`; subsequent admin renames run live. Automated tests cover auth,
exact-ID targeting, collisions, unchanged balances/credentials, persistence
failure/retry, live squad lookup, offline friend refresh and script outcomes.
No live deployment or in-game validation is implied by these tests.

## Money and items

- **Why (the owner, 2026-10-20):** "we need the ability to take away items
  in the admin panel"; for farmed money, "we need to calculate how much
  money pain and Fasojib farmed and take this silver out", and "the same
  for Mandalorienc, but he has gold instead". How much was farmed is worked
  out apart (from the logs and the results); these tabs take it out.
- **Where:** the 0.26g admin pages (the server page `/<SRP_ADMIN_PATH>`,
  or `/admin` for an admin signed in), tabs **Money** and **Take items**. The 0.21d page's
  Money tab is unchanged (at once, for testing).
- **The account:** as every form takes it (see "The account a form names"):
  `#<id>`, or an id, user name or name only one account has. Several
  accounts are listed, none loaded; one that has not signed in to 0.26g
  yet says so. The page shows user name, character name, account id
  (decimal and hex, as the logs write it) and whether its game is open.
- **Money:** a signed amount of silver (`generic_money`, the one currency since gold was
  removed on 2026-11-08). The balance never goes below 0 (nor past `u32::MAX`): a
  take of more than the account has takes what it has. The preview shows
  the balance before → after, the change really made, and the amount asked
  when that differs. A change that changes nothing (nothing left to take)
  is not offered.
- **Take items:** the account's items listed: name, dictionary id, item id,
  units of a stack or condition %, the kits wearing it (`kit 1*, slot 7`; `*`
  is the kit it plays), modifications and defects (id and name key), the
  cosmetics on it. Tick items; a stack takes the units typed, or all of it
  when empty (units past what it has are what it has). At most 32 items at
  once; all or nothing.
  - An item taken whole (a stack down to 0 too) leaves the inventory, and
    the kits follow as when it is sold (`Account::sync_kits`): it is taken
    off every kit wearing it, a stack's kit slot takes at most what is left,
    an upgrade whose cosmetic was taken is taken off the item it was on, and
    each kit changed gets a new revision. A cosmetic on a taken item stays in
    the inventory.
- **Two steps, no accidental change:** a request without `confirm=1` only
  shows the plan, with a one-time token (`money_plan` / `items_plan`: 16
  random bytes). srp keeps the token with the plan it was issued for (the
  account id and the account's state the plan was made from: balances, or
  each item's dictionary id, units/condition and units taken) for 10
  minutes. The Apply button sends the same fields, the token and
  `confirm=1`; a confirm uses the token up, applied or not. The change is
  planned again under the account's lock and made only when the token is
  good (issued, not used, not older than 10 minutes), its plan is the same,
  and a reason is given. So a reload of the confirm (even once the account
  is back as it was), an old preview, a change by the game between preview
  and confirm (silver spent, ammo used, an item sold), or fields changed
  after the preview change nothing: the page says so and shows the new
  preview. The preview's button comes first in the
  form, so Enter never applies. The page is POST only, as every admin
  action: the token never goes in a URL.
- **Live account, never the database by hand:** srp holds the accounts in
  memory and saves them; an edit of `srp.db` while it runs is written over.
  The change is made on the live `GameAccounts` account (the one the lobby
  and the matches change, under its lock), then:
  1. written at once on the admin request's thread: this account and its
     audit row in one transaction (both are kept or neither: a row never
     tells of a change the database does not have), and the audit rows
     waiting, nothing else (not the saver's whole pass). The saver holds
     the database for its pass, so the write waits for it 2 s at most
     (`RESET_WRITE_WAIT`); past that the saver, woken, writes it ("the
     database was busy"; the history is shown next time: a request waits
     once at most). If the database refuses, the page says "Error: the
     change stands in memory only" and the saver retries, the account and
     its rows together;
  2. then the account's open game is sent its account again
     (`Inbox::account_changed`, as after a purchase: inventory, account and
     kits, money, level and skills, reputations, quests, services), and its
     squad's view of it is compared again. An offline account sees it at
     its next sign-in. A match it plays now pays it as usual at the end.
  No other account is read for writing or changed.
- **Reason:** required (trimmed, at most 200 characters, control characters
  made spaces). Admin-only: the log, the audit trail and the admin page. It
  is never sent to the player.
- **Audit trail:** `g26_admin_actions` in `srp.db` (0.26g schema step 9):
  time, admin's address, account id, character name, `money` / `items`, the
  change, the reason, before and after. Rows are only added. The page shows
  the account's latest 8 with every preview. A store kept in memory
  (`SRP_DB=off`) keeps the log only.
- **Log** (`admin.log`): `Admin <who>: money of <name> ("<login>", account 0x…):
  silver -480000 (asked -500000); before …, after …; reason "…"`
  and `… items of <name> (…) taken: …`, at info; a write left to the saver
  is a warning, a refused one an error.
