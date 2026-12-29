# Game night

Players gather at one hour every day; the Discord bot holds the hour and the
sign-ups, the game says it in chat. Asked for on Discord, 2026-12-29 (a date to gather,
a calendar to sign up in); the owner's rules of the same day.

## Discord (the bot, `srp-survarium/discord-bot`)

- **When:** every day at 19:00 Polish time (the hour most players are on:
  the match history of 2026-10-14..12-29), for an hour. The bot holds it
  itself; nobody plans it. One of Discord's own events, if a moderator makes
  one, is shown the same way.
- **Signing up:** a click on the event voice channel in the sidebar: the bot
  puts the person out at once, signs them up for the running game night, else
  the next, and confirms with a mention in that channel's chat. ("Interested"
  on a Discord event counts too.)
- **A person counts once**, by their Discord account: a changed name is not a
  second sign-up.
- **Reset:** when the hour is over the sign-ups are forgotten; the next day's
  game night starts with nobody.
- **Time:** never a clock's time in a text everyone reads, since the players
  are in every time zone. The bot's status and the event channel's name
  count down by the hour (`in 4 h`, `in 1 h`, `in <30 min`, `now`); the exact
  time is Discord's to show in each reader's zone (the bot's confirmation).
- **Shown:** the bot's status, short (`in 5 h · 12 signed up · 14 online ·
  2 matches`: no event name, no queued count), and the event channel's name
  (`📅 in 5 h · 12 signed up`).
- **The channel's name changes only when the hour or the count does:** Discord
  allows a channel few renames, and they are kept for sign-ups, which show at
  once (two changes are five minutes apart at the least; sign-ups in between
  show together).
- **Which event:** the running one, else the one that starts first.

## Server

- The bot tells the page after every listing of Discord's events (30 s):
  `POST /api/game-night`, a form with `token` and `state=none`,
  `state=running&signed_up=N` or `state=scheduled&start=<Unix seconds>&signed_up=N`
  (`session::v026g::game_night::GameNight::parse`).
- `SRP_GAME_NIGHT_TOKEN` is the bot's `EVENTS_PUBLISH_TOKEN`. Not set: the
  address is "not found". A wrong token: `403`, not logged.
- Kept in memory. A night not told again for 5 minutes is forgotten
  (`game_night::STANDS`): nothing says that the bot stopped. A restart forgets
  it until the bot's next word.

## Game

- **Who, when:** a game started anew, once, at its first chat subscription
  (`4F`, right after the lobby sign-in: it says the game's language). Not a
  game that connected again, not players already in the lobby when the night
  is told.
- **What:** one line from "System" in the general chat, to that game alone, in
  its language: `Game night in 5 h 20 min. Signed up: 12. Sign up in Discord.`
  From the start on: `Game night is on now. Signed up: 12.`
- **No night standing:** nothing.
- **Exe:** unchanged. Replays, matches: untouched.
