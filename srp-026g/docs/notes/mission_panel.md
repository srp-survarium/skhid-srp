# The mission panel (hud movie)

What a mission tells a player on the match screen: the goal's line, its pin on the maps, its clock, hints,
what people say and the talks one has with them. The hud owns one `MissionPanel` (`HUD.mission`,
`flash/hud/src/survarium/mission/`). It knows no mission: it shows what the match server's lines say.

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
| `G <task> <seconds or -> <pin> [c or h]\|<text>` | The present goal: the task's number, what is left on its clock, where its pin stands, and for a goal whose thing no pin shows how it is looked for: `c` somewhere in a circle on the map, `h` by the hint on its task's page (said small under the line). An empty text: there is no goal now |
| `H <seconds>\|<text>` | A hint, for so long |
| `I <pin> <pin>...\|<label>\|<label>...` | The pins that the story has set beside the goal's, all of them: where each stands (as in `G`, with `^` before one that stands in the world too: the marker's `in-world=#true`) and what it is called, at most eight. `I -\|`: none. Told when anything of it changes |
| `O <x>,<z>,<radius>[,<y>] ...\|<label>\|<label>...` | The circles in which things are to be searched for, all of them, at most eight: each one's middle and radius in centimetres (with optional elevation `y`), followed by each circle's label (empty for an unnamed stash). `O -\|`: none. Told when they change, and to a panel that says its language if there is any. |
| `K <task> <state> <flags> <done> <of>\|<name>\|<asks>` | One task of the mission, for Tab's page: its number (as in `G`), state (0 open, 1 done, 2 failed), flags (1 optional, 2 lost the mission), how much of how much is done (`0 0`: not counted), its name, and what it asks (may be empty). Told when a row first shows or changes, and all rows again after `L`; a task is never taken away |
| `U <kind> <seconds or ->\|<text>` | What stands beside the crosshair for this player now, until the next such line: `talk`, `wait`, `follow`, `lead`, `take`, `give`, `open`, `close`, `untie`, `repair`, `locked` in the panel's own words, the text being the name of the named friend whom it is at ("Hawk: Wait here (E)", empty for anything else); `own` with the mission's words and `needs` with the name of what is missing as the text. The seconds are how long the use key is held for it. `U - -\|`: nothing |
| `E breaking <x>,<y>,<z> <height>\|<name>\|<words>` | A man works at a thing that is to be guarded, which stands there (centimetres): the line with the dart says his name and the mission's words for it (`under-attack` of the target; empty: the panel's own for an attack) for as long as this stands. `E breaking -\|`: nobody does. `<height>`: `u` the place is a floor or more above this player, `d` below, `-` neither |
| `E calling <x>,<y>,<z> <height>\|<name>\|<words>` | A man calls for help by radio: the same, standing while he does (`E calling -\|` once the call is made, stopped or he is dead). The words as above; empty: the panel's own, "is calling for help!". Told at the moment, to the players and at the place of the short `calling-help` line, in its stead |
| `W <waits or comes> <friend> <by> <call or ->\|<name>` | The friend at that place waits, or comes, by the word of the player at place `by` (`you`: this one); `call`: this player can call them. `W - - - -\|`: no such friend. Shown in a row under a top minimap, else in the top left corner, with the call key's line while this player can call: held for their hold time (`mission_call(ms)`, `0` at the release) it says `C <friend>` |
| `F <friends> <neutrals> <behind> <near>\|` | The places in the match of the mission's named friends, of its named people who are neither enemy nor mate, of the friends who were left behind for this player and of those near him, each a list by commas (`-`: none). The panel tells the game (`ExternalInterface.call("srp_mission_friends", <a bit for each friend's place>, <a bit for each neutral's>, <behind>, <near>, <the place of the friend who waits>)`), patch 612 (`mission_friends.rs`) tells the player icons movie (`root.mission_friends`), and that movie draws their names in the panel's letters. A friend's name shows only when the player needs it: he lies (`mission_mate`), he was left behind (farther than the mission's `left-behind`, 25 m if it says none, and until he is 3 m nearer again), or he is near (10 m) and the player looks at him; with the two bars over one who waits. While the use key is at him, his name stands with what the key does beside the crosshair (`U`), and he is not near; a neutral's in light blue, when the game shows a name. The game marks no man of another team who is not spotted, so patch 612 lets a neutral's marker through at `render_name`'s test (`player_names.enemy_spotted`), and the movie does not count them among the enemies |
| `L <kind>\|<line>` | The small line about a thing with lives, in the panel player's language: `w` a man works at it (red, the seconds in the line run down as it is told anew), `c` what is left of it ("The relay: 2 / 3"). `L -\|`: nothing is wrong. A work goes before a hint in the small line's place, a hint before a count |
| `N <seconds> <state>\|` | What is left of the mission's time. It runs down by itself (`r`) or stands (`s`) until the next such line |
| `S <seconds> <emblem> <how>\|<name>\|<words>` | Somebody speaks: his faction's emblem (not shown), how his words reach this player, his name, his words, for so long. `n`: the player hears the man himself; `r`: by radio; `v`: a voice with no body, and the name is empty; `q`: the player hears the man himself, who speaks in a low voice: the words are smaller; `e` and `f`: as `n` and `r` for an enemy, whose name is in the enemies' red |
| `T <talk> <emblem>\|<name>` | A talk is open: its number, the emblem of the speaker's faction (`scavengers`, `black_market`, `renaissance`, `border`, `-`: none), his name. `T -\|` ends it |
| `S - <emblem> <page> <pages>\|<name>\|<words>` | The open talk's own words. They stay until the next ones, which take the brief and the answers away; words of several pages say which this is |
| `Q\|<question>` | The question that the next words answer |
| `A <row> <kind> <rows> [*]\|<answer>` | One row of the list of answers and how many rows it has. Kind: `y` takes the job on, starts or moves the mission; `w` any other; `g` a question asked already, which no key picks; `r` one asked already that can be asked again. `*`: the mark begins here |
| `B <row> <rows> <word>\|<text>` | One row of the brief behind its grey word: `where`, `who`, `time`, `pay`. For the last two the text may be the number alone (minutes, silver), and the panel words it. |
| `Z <x>,<z>\|` | The place that the brief's small map shows, in centimetres. It comes with the brief's rows and goes with them |
| `V w <here> <of> <without> <away>\|` | The squad\'s vote under the open talk waits: `here` of `of` players are near. `<without>`: who may now start it without those who are not near: `-` nobody, the room owner\'s place, or `*` any of those near (the owner is one of the away). `<away>`: their places |
| `V o <left> <whole> <decides> <voters>\|` | The vote runs, `left` of `whole` tenths of a second. `decides`: the place of who decides between two, and a tie between more |
| `V x <answer>\|` | The vote is over and this answer of the list won it |
| `V p <answer> <places>\|` | Who picked this answer, in the order of picking (`-`: nobody) |
| `V a <pin>\|` | The squad waits for this player, who is not near: said in the goal\'s place, with the pin |
| `V -\|` | There is no vote, and nobody waits for this player |
| `C <place>\|<question>` | A talk inside a short scene (`docs/notes/scene-talk.md`): the player at this place (`*` behind it: the reader) asked this question. It is his caption in the lower bar, his name small over it (none where nobody knows it), until the answer's first line takes its place; the list is off the screen meanwhile |
| `C w <places>\|` | The reader has pressed the talk's "done" answer, and these have not yet: said small and grey in the lower bar while nobody speaks |
| `C -\|` | Nothing is said of who asked or who is awaited |
| `X <wanted> <of> <mine>\|` | A short scene runs: `wanted` of `of` players want to skip it, `mine` 1 where this one is among them. `X -\|`: there is nothing to skip any more |
| `J r <row> <rows> <word>\|<text>` | One row of the card that asks whether the squad is ready, as a `B` row. The rows come before the line that shows the card |
| `J w <ready> <of>\|<step>` | The card shows, `step` its title: `ready` of `of` players are (`-`: nobody), each named as in a `V` line |
| `J c <ready> <of> <left>\|<step>` | The same while the count to setting out runs, with `left` tenths of a second. `J -\|`: there is no card |
| `D <note> <done>\|<name>\|<words>` | A note that the squad has found: its number in the mission, `1` once the task that it belongs to is done, its name, what it says. `D <note> -\|`: it has been taken back (a restart) |
| `R <note> <who>\|` | The note told just before was found now: by this player (`own`) or by a mate (`mate`) |
| `Y \|<name>\|<name>...` | The keys that the squad holds and still needs (`Y \|`: none) |

A point written `!<x>,<y>,<z>` is at a thing with lives at which a man works: its pin is red, larger and pulses on the
maps. The world has no sign of it: the line with the dart tells it (`E breaking`).
A pin is `-` (none), `<x>,<y>,<z>` in whole centimetres of the map, or `@<place>`: it stands on the person
with that place in the match and goes with him, as long as the game lists him on this player's minimap: his
own side always, an enemy only while he is spotted. The maps need x and z.

The rows of a list come in their order, row 1 first, and it shows when it is whole.

The panel tells the server a pick in an open talk: `P <talk> <row>`, or row 0 for "go on" while there are
pages to read. For 300 ms after new words or a new list no key picks, so that a key pressed twice does not
answer what the player has not seen. After a pick no key picks until something new comes: the message loses
none. The server decides what a pick does.

In a short scene the panel tells `X` when the use key has been held for 1 s: this player wants to skip it.

While the card shows and no count runs, a press of the use key tells `J 1`, this player is ready, or `J 0`, he
is not after all. A prompt at the crosshair has the key first. Who is ready reads that the
others are waited for, with the key to cancel small beside it; once the count runs a press says nothing and no
key shows. The card stands low in the middle on the ground of a
talk, the player at large: a talk, a scene, Tab's list or his own fall covers it. The server counts more than half
of those who live and are in the match, and after 90 s from the first of them whoever is ready. The mission's time
limit, and the time the players read, count from the end of the count.

A place in a `V` line is a player's place in the match, with a star after the reader's own; lists have commas
between. Where the reader may vote without the others, the list of answers gets one row more on the panel,
and the panel tells a pick of it as the row after the last answer.

A number has at most six digits. A line of an unknown kind, or with a field out of its domain, is taken and
shows nothing, so a newer server can send more than this movie knows.

## What shows

- **The goal** stands at the top in the middle for 8 s. The same goal told again (for a new pin or a new
  time) does not show anew.
- **While Tab is held** the mission has a page of its own (`MissionTab`): the tasks on the left, the Tab
  list's map in the middle, the players' own side on the right. The other side's rows do not show: they
  would name the people of the mission's story. In a mission the page places the Tab list, in a match the
  hud's layout does. Under the players stands what is left of the mission's time.
- **The page's left column** (`MissionTaskColumn`): the present task's name (its row's, else the goal's line)
  and what it asks; then the other tasks with the game's check boxes: the open ones in the mission's order,
  the failed ones (crossed), and the done ones, the last done first. "optional" and a count ("1 / 3") stand
  at a row's end, dimmed with a task that has ended. Every optional and every counted task keeps its own row,
  whatever its state. Where the rows would leave the page's ground, first the done tasks of the mission's own fold
  into one row, the longest done first ("8 more done"), then the column takes the ground's free height (down to the
  corner minimap on a narrow screen), and last the rows stand closer. The mission checker refuses a mission whose
  page cannot hold them so.
- **The panel's clock** is `MissionNow`: the movie's own, and in the check one that counts frames.
- **The mission's time** shows nowhere else, but the panel warns in a hint's place when five minutes are left
  and when one is.
- **Its pin** stays on the minimap and on Tab's map; out of the minimap it stands at its edge.
- **In the world** stands one pin, the goal's. What the story has set beside it stands on the corner minimap and on
  Tab's map, on Tab's with its name where the name has room (`MissionMapLabels`); a marker that its author gave
  `in-world=#true` stands in the world too, in white with its name under the metres. While Alt is held (exe patch 82's
  `show_map_names`), with neither Tab held nor a short scene running, the map-only side pins and search circles stand
  in the world too with their short names (truncated to 72 UTF-8 bytes to fit `mission_pin.rs`), and releasing Alt
  hides them again. A place that is the goal's has no second pin.
- **The pin in the world** is drawn by the player icons movie (`MissionMarker`), which is drawn as often as the
  game itself: in the hud movie a pin would tremble while the player turns. The hud says where it stands:
  `ExternalInterface.call("srp_mission_pin", slot, label, ...)` with nothing more, x, y and z in metres, or a
  person's place; slot 0 is the goal's, without a label.
  `root.mission_pin(slot, x, y, metres, aims)` of the player icons movie shows it at that pixel, always with its
  metres and faded while the player aims; with the slot alone it goes. `root.mission_pin_label(slot, label)`
  says what it is called, `root.mission_pin_unit` the word for metres. Exe patch 602 does what lies between:
  every frame it finds each place on the screen, 2 m over the point or the person's feet, and tells the player
  icons movie what has changed.
- **Words in the world never lie over one another.** The player icons movie moves the pins' words and the names out
  of one another's way (`MissionArrangement`, which measures; `MarkerLayout`, which places): a fallen mate's name
  first, then the goal's metres, the other pins' words, the mission's other names, then the rest. A name stands 4 px
  clear of all its arrow reaches as it moves and no farther than about 24 px from the arrow; with no free place that
  near, the less important words make way: the name is not shown until one is free again. The pins' pictures, the arrows over men and
  the hud's words stay where they are; the hud says where its words stand (`srp_mission_keep`: the screen's width and
  height, then x, y, width and height of each box; patch 602 tells `root.mission_keep_clear`). Words go home, or
  nearer, only once that place has been free for 400 ms, and a move takes a fraction of a second. While no pin shows
  and no name is the mission's, nothing is moved, so other matches are as they were.
- **Tab** draws no words of the world (names, distances, the key's prompt): the hud tells `srp_mission_keep` a screen
  of no size while the sheet is open.
- **The chat's lines** share no place with the captions or the line with the dart: the captions keep the place they
  have over an open chat until the last line has faded, then slide down; the rows stand over the captions.
- **Its clock** stands where the match clock does, runs down by itself and stays at 0:00.
- **A hint** stands small under the goal, or alone in its place.
- **A thing's line** takes the same small place, for as long as something is wrong with the thing.
- **A speaker's words** stand low in the middle, two lines at most by the mission checker's limits; a newer
  one replaces the older; over the chat's lines while the player types.
- **A line by radio** has a sign of waves before the name and "by radio" behind it; a voice with no body has
  "Radio" for a name.
- **The line with the dart** takes one of these at a time, by one table of ranks (`MissionRanks`), the highest first:
  1. a grenade near the player (`grenade`);
  2. a mate is down (the game's `mission_mate`);
  3. a man breaks a thing to be guarded (`breaking`, stands while he works);
  4. a man calls for help by radio (`calling`, stands while he calls; `calling-help`, its time);
  5. `alarm`;
  6. `attacking`, `falling-back`, `holding`;
  7. `noticed`, `searching`, `calmed`.

  A higher rank takes the line at once; a lower one never cuts a higher one short. Of one rank the newer takes it,
  once the first has shown for 1.5 s (a grenade at once). What was held back: 2, 3 and 4 come, or come back, while they
  are still true; an alarm waits 3 s at most; ranks 6 and 7 are dropped, never told late. A second row shows in one
  case only, a standing 3 while a mate's fall is told (the fall in the lower row). What no longer holds goes at once.
  The dart belongs to its row, with a small mark where the place is above or below.
- **What an enemy does** (`E <kind> <x>,<y>,<z>|<name>`, the place in centimetres; the kinds alarm, grenade,
  noticed, searching, calmed) stands in one line over the captions:
  a dart to where he was, which turns as the player turns, his name in the kill list's red and what he does.
  An alarm and a grenade are bigger and stay 3.6 s, the others 2.6 s, and never take a bigger one's place. Not in
  a talk.
- **A talk** stands low in the middle on the soft ground of the goal and the captions, as high as its words:
  emblem, name and faction, the question, his words, the brief, the answers, the keys. Nothing shows before his
  first words, and no answers before the last page. The crosshair, the ammunition and the quick slots are away
  meanwhile, and the chat stands over the talk, beginning at the left edge of its words, its lines no wider than
  380, rows rising as they are needed; the line being typed goes on. A talk ends also with the match, and when
  the server asks for the language anew (a game that came back).
- **A prompt** stands where the game's own do (`HUD.refresh_context`), over them, with the key the player has
  bound to "use" ("Talk (E)"). While the key is held for a use that takes time, the game's progress bar runs
  in its place; let go, or with another prompt, it begins anew. The server decides when the use is done.
- **Give and take with a friend** (a step `pair` of which a player is one of the two): the friend turns to whoever
  is near, and at him the prompt is "Take" or "Give", in place of any other use there; a talk that asked for the
  step leaves the screen until it is done. Whoever presses first is the one; he turns to that player and makes his
  half of the pair's motion, the player's own body plays nothing. Broken off before the motion's mark (the player
  fires, is hurt, falls, leaves or walks off; the friend is hurt or worried) it can be pressed again. At the
  mark, or at the step's `timeout`, the story goes on. A motion that has begun by the timeout goes on past it.
- **A note** that the player found opens at the left side ("Note", its name, its words, "E close"). The use key
  closes it, and so do a hit, a shot, a talk and a fall; it is away while Tab is held. Mates read "Note found" and
  "Hold Tab to read it" in the goal's place for 5 s.
- **Notes in Tab**: from the first note on, their names stand in the right column under the time left, "Task"
  first, then the notes, the newest first and those whose task is done last, grey. The open one stands in the
  left column in the task's place. A white dot says "not read": read is open for a second, for each player by
  himself. Tab opens on a note found since the last Tab, else on the task. Up to 8 notes stand on one page,
  more on pages of 7 under "Task".
- **The keys that the squad holds** stand under the time left ("You have").
- **The vote** stands in the talk. The words at its foot say who is waited for or who decides; a thin bar above
  the answers runs down while the vote is open; who picked an answer is named beside it, the reader in white and
  the others in the squad's green; the answer that won stays lit and the rest fade. The row that starts the vote
  without the absent stands apart under a rule. Whoever is waited for reads "Your squad is waiting for you" in
  the goal's place, with the pin.
- **The keys** (exe patch 603): the movie tells the game what takes keys, each with 1 or 0 by
  `ExternalInterface.call`: `srp_mission_talk` (a talk is open), `srp_mission_list` (its list of answers stands with
  a row that can be picked; kept until new words come), `srp_mission_page` (Tab shows notes) and
  `srp_mission_card` (the finder's note is open). While a talk is open the wheel moves the mark
  (`root.mission_talk_turn(rows)`), the keys 1 to 6 pick (`mission_talk_pick(row)`) and the use key takes the
  marked answer (`mission_use(held)`), and none of them, nor any key bound to a weapon, a grenade or an item,
  reaches the game. While Tab shows notes the wheel turns their list (`mission_note_turn(rows)`) and 1 to 6 open
  a row of the page (`mission_note_pick(row)`); every other key is the game's. Over the finder's note the use key
  only closes it, and a shot stays the game's and is told (`mission_shot()`). With none of the three every key is
  the game's, and the use key is told to the movie too, for a prompt's hold. A key belongs to the panel or the
  game from its press to its release, by what was open at the press. A side button bound to "use" or a weapon counts, and so does what a key makes by its hold (patch 258): the
  talk judges each action of such a key as it is queued, not the key at its press, so one pressed in a talk and
  let go after it still does its tap. While the list takes choices the arrows up and down move the mark as the
  wheel does (`mission_talk_turn`, round the list's ends) and Enter or the numpad's takes the marked answer
  (`mission_talk_confirm()`, never "go on"), once a press: held, they do not repeat.
- **The chat** (patch 603 at `chat.open_key`, 0x25CF18, the one place where a key opens it): in a list Enter only
  chooses; while a scene runs or fades no key opens it (Enter, the numpad's, a bound key), and a line being typed
  when a scene starts is closed with nothing sent (patch 616, `chat_handler::focus(false)`, what Esc does). The
  game opens the chat at a press alone, so a key held across the list or the scene opens nothing until pressed
  anew. Lines from others arrive as ever. Outside missions nothing changes.
- **Players' names**: the hud movie gets names only with the Tab list, which the game makes before anybody has
  entered and again only while Tab shows. In a mission the exe therefore tells each player's name by the place
  (`mission_player(place, name)`, patch 600); a caption keeps the name of a player who has left, and one whose
  name nobody knows shows without a name part.

## A short scene

Exe patch 616 tells both movies `mission_scene(on, black)`: `on` 1 while the players are held for a scene or for
the squad's restart, `black` 0 to 1. While it is on, nothing of the match shows: the hud movie hides its root and
takes the screen effects, the death screen's eyes, the round's fade and the kept lines off the stage; the player
icons movie hides its markers and names. The panel's scene layer draws the black.

The server's `X` line says that the hold is a scene: two bars of 14 % of the height each, the caption (`S`) in the
lower one, and at its right end "Hold E to skip" with a bar under it while the key is held; with mates the count.
The bars stay until the game has given the picture back. A hold with no `X` line, the restart, is black alone. A
key held from before the scene counts for nothing: only a new press does.

A talk of the scene's own (a list of questions, a question to all) stands at the left of the picture between the
bars: from 7 % of the width, 38 % wide, its last row clear over the lower bar. Long rows wrap and push it up, the
names of who picked go under an answer that leaves them no room, and its ground ends before the lower bar. Its keys
stand in the lower bar where the line to skip is not, so only one "E" shows. The scene's cameras keep the speaker
at about two thirds of the width. A talk outside a scene stands low in the middle, as without this.

In a scene what the speaker says is its caption and nothing else: a reply, and also the words that a question to all
stands on, which stay as the caption while its answers are open and are not on the sheet.

## The squad's fallen

The game tells them, not the server's lines: it knows each frame whom its player looks at. Each call of the hud
movie's root is made on a change only, and once with its empty value at a match's start and end; places are the
players' (0 to 19).

| Call | What |
|---|---|
| `mission_down(ms, whole)` | the player lies, `ms` left of the `whole` that a fallen player has (told each new second); -1: he does not; -2: he lies and, the fight over, nothing kills him any more |
| `mission_help(place, medkit)` | he could help that place up, -1 nobody; `medkit`: 0 neither has one, 1 the fallen player's would be taken, 2 his own |
| `mission_helping(place, part)` | he helps or is helped: the other's place, 0 to 1 of the 5 s; -1 and 0 when it breaks off or ends |
| `mission_giving_up(part)` | 0 to 1 of the 1 s he holds the key that gives up |
| `mission_mate(place, ms)` | a mate lies, `ms` left (told each new second), 0 with no clock; -1: up, dead or gone |

The player icons movie gets `mission_mate` too, and once `mission_seconds_unit(word)`.

- **The fallen player** reads where captions stand, on the soft shade: "You are down: 24 s", a thin bar that runs
  down and "Hold K to give up" (the key bound to `commit_suicide`), with a bar while he holds it. Somebody helping
  stands over it in the squad's green ("Marta is helping you"); how far the help is, only the helper sees. Once his seconds are over while he is helped: "If the help stops, you die." The crosshair, the
  ammunition and the quick slots are away, no use is offered, a talk ends, and captions stand over these words.
- **A mate's fall** is told once, large, with a dart ("Rook is down!"). While he lies his name is orange on the
  Tab rows and the maps, where his dot blinks slowly (never gone), so that the colour is not all that tells him
  apart; over his head stand his name and seconds (the name alone once they are over).
- **Helping up**: "Help Rook (E)", ", your medkit" where it would take the helper's, or "No medkit"; while he
  helps, the "Progress" bar, and his gun's parts of the screen are away.

The top of the screen is the panel's alone: in a mission's mode (`HUD.GAME_MODE_MISSION`) the match's
progress does not show, neither a score nor the match's clock. A new match (`HUD.reset`) empties the panel.

## The test

`tools/check mission-panel` runs `scripts/mission-panel/check.sh` in Ruffle: `lines.txt` and `notes.txt` hold the lines and
what must show after each; every line the match server's telling writes for a whole mission
(`crates/mission-run/src/tell/tests/whole.txt`) must tell the panel something. What Ruffle cannot tell is how the game's
Scaleform sets the letters. `mission-pin` shows the pin in the player icons movie, `mission-pin-native` runs
patch 602, `mission-keys-native` patch 603.
