# Game night

Players gather on a planned evening; Discord holds the plan and the sign-ups,
the game says it in chat. Asked for on Discord, 2026-12-29 (a date to gather,
a calendar to sign up in); the owner's rules of the same day.

## Discord (the bot, `srp-survarium/discord-bot`)

- **Planning:** a moderator creates one of Discord's own events. Its dialog
  takes the time in the moderator's time zone.
- **Signing up**, either way, a person counts once:
  - a click on the event voice channel in the sidebar: the bot puts the person
    out at once, signs them up and confirms with a mention in that channel's
    chat;
  - "Interested" on the event.
- **Time:** never a clock's time in a text everyone reads, since the players
  are in every time zone. The bot's activity and the event channel's name
  count down ("in 5 h"); the exact time is Discord's to show in each reader's
  zone (the event, the bot's confirmation).
- **Shown:** the bot's activity (`Game night in 5 h 20 min · 12 signed up ·
  14 online`), and the event channel's name next to the counters
  (`📅 in 5 h · 12 signed up`, `📅 no event planned`).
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
