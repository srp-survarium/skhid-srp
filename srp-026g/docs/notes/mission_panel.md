# The mission panel (hud movie)

What a mission tells a player on the match screen: the goal's line, its pin on the maps, its clock, hints
and what people say. The hud owns one `MissionPanel` (`HUD.mission`, `flash/hud/src/survarium/mission/`). It
knows no mission: it shows what the match server's lines say.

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
| `M\|` | The server's first line in a mission; the panel answers `L <language>` (`st_srp_hud_language`: two letters), and the server then tells it all the player should see, in that language |
| `G <task> <seconds or -> <pin>\|<text>` | The present goal: the task's number, what is left on its clock, where its pin stands. An empty text: there is no goal now |
| `H <seconds>\|<text>` | A hint, for so long |
| `S <seconds> <emblem> <how>\|<name>\|<words>` | Somebody speaks: his faction's emblem, how his words reach this player, his name, his words, for so long. A caption shows the name and the words |

A pin is `-` (none), `<x>,<y>,<z>` in whole centimetres of the map, or `@<place>`: it stands on the
person with that place in the match and goes with him, as long as the game lists him on this player's
minimap: his own side always, an enemy only while he is spotted. The maps need x and z.

A number has at most six digits. A line of an unknown kind, or with a field out of its domain, is taken and
shows nothing, so a newer server can send more than this movie knows.

## What shows

- **The goal** stands at the top in the middle for 8 s, then again while Tab is held. The same goal told
  again (for a new pin or a new time) does not show anew.
- **Its pin** stays on the minimap and on Tab's map; out of the minimap it stands at its edge.
- **Its clock** stands where the match clock does, runs down by itself and stays at 0:00.
- **A hint** stands small under the goal, or alone in its place.
- **A speaker's words** stand low in the middle, two lines at most by the mission checker's limits; a newer
  one replaces the older; over the chat's lines while the player types.

A new match (`HUD.reset`) empties the panel.

## The test

`tools/check mission-panel` runs `scripts/mission-panel/check.sh` in Ruffle: `lines.txt` holds the lines and
what must show after each. What Ruffle cannot tell is how the game's Scaleform sets the letters.
