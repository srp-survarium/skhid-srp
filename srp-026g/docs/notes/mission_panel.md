# The mission panel (hud movie)

What a mission tells a player on the match screen: what people say. The hud owns one `MissionPanel`
(`HUD.mission`, `flash/hud/src/survarium/mission/`). It knows no mission: it shows what the match server's
hidden lines say.

## The lines

A hidden line is a chat line from "System" in the room's channel (10) that begins with `#m:`
(`RoomHistory.fromServer`). The panel takes it before the room's history does, and it never reaches the
chat. A player's line, or one in another channel, is not taken.

```text
#m:<kind> <field> <field>...|<text>
```

The text is in the player's language, its numbers filled in, and runs to the line's end.

| Line | Means |
|---|---|
| `#m:M\|` | This match is a mission. The server's first line; the panel answers `#m:L <language>` (`st_srp_hud_language`: two letters), so that the server knows which language to write |
| `#m:S <seconds> <emblem>\|<name>\|<words>` | Somebody speaks: his faction's emblem (`-`: none; a caption has only the name), his name, his words, for so long |

A line of an unknown kind, or with a field out of its domain, is taken and shows nothing, so a newer
server can send more than this movie knows.

## What shows

- **A speaker's words** stand low in the middle, two lines at most by the mission checker's limits; a newer
  one replaces the older; over the chat's lines while the player types.
- **Team Deathmatch's bars and clock** are off the screen from `M` on (`HUD.hideMatchProgress`): a
  mission is played in that mode and has neither its score nor its time.

A new match (`HUD.reset`) empties the panel.

## The test

`tools/check mission-panel` runs `scripts/mission-panel/check.sh` in Ruffle: `lines.txt` holds the lines and
what must show after each. What Ruffle cannot tell is how the game's Scaleform sets the letters.
