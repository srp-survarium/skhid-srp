# The mission panel (hud movie)

What a mission tells a player on the match screen: what people say. The hud owns one `MissionPanel`
(`HUD.mission`, `flash/hud/src/survarium/mission/`). It knows no mission: it shows what the match server's
lines say.

## The lines

The game hands the panel each line that the match server sends this player, in the server's order:
`mission_line(line)` on the movie's root. The panel's own lines go back the same way:
`ExternalInterface.call("srp_mission_line", line)`. The chat has no part in it.

```text
<kind> <field> <field>...|<text>
```

The text is in the player's language, its numbers filled in, and runs to the line's end.

| Line | Means |
|---|---|
| `M\|` | This match is a mission. The server's first line; the panel answers `L <language>` (`st_srp_hud_language`: two letters), and the server then tells it all the player should see, in that language |
| `S <seconds> <emblem> <how>\|<name>\|<words>` | Somebody speaks: his faction's emblem, how his words reach this player, his name, his words, for so long. A caption shows the name and the words |

A number has at most six digits. A line of an unknown kind, or with a field out of its domain, is taken and
shows nothing, so a newer server can send more than this movie knows.

## What shows

- **A speaker's words** stand low in the middle, two lines at most by the mission checker's limits; a newer
  one replaces the older; over the chat's lines while the player types.
- **Team Deathmatch's bars and clock** are off the screen from `M` on (`HUD.hideMatchProgress`): a
  mission is played in that mode and has neither its score nor its time.

A new match (`HUD.reset`) empties the panel.

## The test

`tools/check mission-panel` runs `scripts/mission-panel/check.sh` in Ruffle: `lines.txt` holds the lines and
what must show after each. What Ruffle cannot tell is how the game's Scaleform sets the letters.
