# Flash movies from ActionScript source

The game's Flash movies are committed ActionScript source trees,
`srp-026g/flash/<movie>/src` (`srp-026g/flash/README.md`). A movie is built
like any ActionScript project: one compiler run over its whole tree.

```sh
python3 tools/actionscript/flash_tree.py build srp-026g/flash/<movie> <original.swf> <new movie.swf>
python3 tools/actionscript/flash_tree.py original srp-026g/flash/<movie> <archive> <original.swf>
```

- `build` compiles every file of `src/` in one `compc` run of Apache Flex
  4.16.1 (strict, optimized, no debug information, the original's SWF
  version) against the Flash Player API only: every class the movie uses is
  in the tree. The compiled code (a DoABC tag per script, lazily initialized,
  as the original's) goes into the original movie in place of all of the
  original's code, where that code began. Everything else (graphics, fonts,
  sounds, exports, SymbolClass bindings) is the original's. About 5 seconds
  for the lobby. compc lays the code out by where the source lies, so every
  tree is compiled from one place (`/tmp/srp-flash-build/<movie>`, one build
  at a time): the same tree gives the same bytes from any checkout.
- A bitmap the original lacks is `bitmaps/<class>.png` beside `src/` (8-bit RGBA or RGB):
  the build adds it as a DefineBitsLossless2 of a new character id before the code, bound
  to `<class>` by a SymbolClass after it; `<class>` is a `BitmapData` of the tree, as the
  original's own bitmaps are (the hud's `hudItems`), made with `new <class>()`.
  A picture (a render, a capture) is `bitmaps/<class>.jpg` instead, a baseline JPEG: the
  build adds the file whole as a DefineBitsJPEG2, as compact as the game's own map renders
  (JPEG, DefineBits); a progressive JPEG is refused (Flash does not read it).
  A movie's bitmaps are decoded when it loads and stay so for its life (the lobby's and the
  main menu's for the whole game): a picture shown only now and then is `pictures/<class>.jpg`
  (or `.png`, `.jpg` with `.alpha.png`) instead. The build makes `<class>` a class holding a movie
  of its own that shows it (`MOVIE`, base64; `WIDTH`, `HEIGHT`), which the movie decodes while it
  shows it (`Loader.loadBytes`, then `unloadAndStop`): the main menu's Weapon view, the lobby's
  loading screen (`survarium.Picture`). A picture of the name of one of the original's bitmaps
  takes its place: the build leaves that bitmap, its binding and its export out (the lobby's map pictures).
- A bitmap of the original that no class binds is bound to a class of the tree by a row of
  `bindings.tsv` beside `src/` (`class character`, tab-separated, `#` comments): the build adds the
  binding to the SymbolClass of `bitmaps/`; `<class>` is a `BitmapData` of the tree, made with
  `new <class>()`: the original's own pixels, not a copy. A character that is no bitmap or is bound
  already, or a class the original binds, fails the build. The lobby's skills tabs' emblems
  (`SkillTreeEmblem3` to `5`), which a set's skill points show.
- A character the original places wrongly is a row of `placements.tsv` beside `src/`
  (`sprite frame depth from to`, tab-separated, `#` comments): in that DefineSprite's frame (from 1)
  the PlaceObject2 at that depth places `to` where the original places `from`; `to` `-` places
  nothing (that PlaceObject2 is left out). A row that matches no such placement, or names a character
  the movie lacks, fails the build. The lobby's skills tabs: the selected icon's fifth frame placed a
  campfire, not the leaf; its item panel: the stock Fix button (srp has no repair) is placed nowhere.
- An icon in an empty cell of one of the original's atlases is a row of `cells.tsv` beside `src/`
  (`class side cell png`, tab-separated, `#` comments; the PNG 8-bit RGBA, `side` x `side`): the
  build draws it into the 32-bit bitmap the original binds to `class`, cut as the movie's
  `IconContainer(.., side, side, .., true)` cuts it (column-major), under the bitmap's own character
  id. A cell outside the bitmap or not empty fails the build. The lobby's modifiers atlas
  (`LobbyMenu_ModifierIcons`, a modification's `ui_desc.icon`) has srp's armour roll icons so; the
  wiki's icons take them from the built movie.
- **Sheets.** A small copy of another movie's icon sheet is `movie.json`'s `sheets`, `{"<class>":
  {"movie": "<its path>", "bitmap": "<the sheet's class there>", "cell": [w, h], "gap": <under a cell>,
  "to": [w, h]}}`: each cell scaled to `to`, in the same columns and rows, so the same row and column find
  an item's icon. `<class>` is a `BitmapData` of the tree. The hud's kit panel has the lobby's weapons,
  equipment and consumables so. `build` leaves it empty: the packs draw icons into the lobby's sheets, so
  release/build-content and tools/test-patch draw it after them (`with_sheets`), of the lobby movie they made;
  `sheets <movie dir> <movie.swf> <folder> <out.swf>` does by hand, `<folder>` holding the other movies at
  their paths. It is decoded for the movie's life, as a bitmap of `bitmaps/`.
- **Fonts.** A font the original embeds with fewer glyphs than its texts need is a row of
  `glyphs.tsv` beside `src/` (`font style from`, tab-separated, `#` comments; `glyphs.py`): every
  font of that name and style in the movie takes each glyph of `glyphs.TEXT` it lacks (what our
  texts may hold: the dictionaries' letters, Latin-1, Latin Extended-A, the Cyrillic of
  Windows-1251 with Ґ ґ, dashes, quotes and the ellipsis) from the copy of the same font with the
  most glyphs in the original of the tree `from` (the movie's own, or another tree's): the same
  font the game embeds, so the same look; the glyphs, their advances, bounds and alignment zones
  are copied, sorted into the font's code table. Another tree's original is found by its sha256 in
  `--originals` (default `~/.cache/skhid-checks/originals`, where `tools/checks/movie.sh` keeps
  them; `flash_tree.py donors <movie dir>` lists those it needs; release/build-content and
  tools/test-patch take them from the archives). A donor that is another font (other metrics, or
  another advance for a glyph both have), lacks a glyph, or a font a static text names (its
  glyphs are indices) fail the build. Scaleform logs a letter a field's font lacks as missing at
  every layout. `srp-026g/scripts/font-glyphs/check.py` (the `font-glyphs` check) proves every font
  a text field shows has `glyphs.TEXT`, and that `glyphs.TEXT` holds every dictionary letter.
- **Tables.** Data the movie's code reads, which other tools read too (the
  lobby's shop filters, which the wiki's icons take), is a table
  `tables/<package path>/<Class>.tsv` beside `src/`: the build writes the
  class `<Class>` into the copy of `src/` it compiles (a table naming a class
  `src/` has is refused). Tab-separated, `#` lines comments; the header is
  `list`, then `<field>:<type>` a column (`int`, `String`, or a qualified
  class whose static constant the cell names, compiled as `Class.NAME`). Each
  list is `public static const <list>:Array` of `{field: value}` rows, in the
  file's order. Other tools read it with `flash_tree.read_table`.
- **Data.** What the movie shows that the game's data holds (a modification's value) is
  not written in the tree: `movie.json`'s `data`, `{"<package path>/<Class>": "<a table of the
  repository>"}`, makes the build write each such table as the class `<Class>`, one
  `public static const <column>:Object` a column but the first, the cells (texts) by the first
  column's. The lobby reads `scripts/content-edit/modifications.tsv` so
  (`survarium.data.ModificationValues`): the movie and the game read one file. build-content
  keys the movie's cache by those tables too.
- **Made data.** A table the movie needs that the repository's own files give (the lobby's muzzle
  devices' and grips' slots and stats of `scripts/weapon-modules`, the golden copies and other forms
  of `scripts/content-edit/items.tsv`) is not kept in the tree either: `movie.json`'s `made`,
  `{"<package path>/<Class>": "<a script of the repository>"}`, runs `python3 -I <script> <Class>`
  at every build, which prints the table as `tables/` has them. build-content keys the movie's cache
  by what they print.
- **Derived data.** What the movie shows of the game data it ships with (the lobby's: what each item
  can roll, which only the server's rule over the built game data says; the weapons' second sights,
  which the modules table the packs ship says) is `movie.json`'s `derived`,
  `{"<package path>/<Class>": [<columns>]}` (a table as `data`'s) or
  `{"<package path>/<Class>": {"<list>": ["<field>:<type>", ...]}}` (a table as `tables/`' with those
  lists, each a constant even empty): `build --derived <folder>` writes each of
  `<folder>/<Class>.tsv` (those columns); without `--derived`, empty (a build for a check, or a
  harness's own folder).
  release/build-content makes the folder after its packs and edit lists (`srp-lobby-tables`) and
  puts the code built with it into the movie (`recoded`, what the packs drew kept); tools/test-patch
  of the setup's game.
- The build checks what the movie needs to load: every ABC block parses, and
  every class a SymbolClass tag binds is defined, once.
- `original` cuts the original movie (the one whose graphics the build keeps)
  from the archive `movie.json` names.
- `graphics <movie dir> <original.swf> <out.swf>` is the movie `build` makes without its code
  (one DoABC tag marks its place), and `code <drawn.swf> <built.swf> <out.swf>` puts the code of
  `build`'s movie into it: `code` of `graphics` and `build`'s movie is `build`'s movie, byte for
  byte. A content pack draws into a movie's graphics (vostok-port's lobby icons), so
  release/build-content composes the packs over `graphics` and puts the code in after: a code
  edit leaves the packs' runs as the cache has them.
- Whether a movie works is checked in the game: the build proves that it
  compiles and defines its classes, not what Scaleform does with them.

## Tools

`private/actionscript/tools.json` (ignored by git) names a JDK and the Flex SDK:

```json
{
  "java": "/path/to/jdk/bin/java",
  "flex": "/path/to/apache-flex-sdk-4.16.1-bin"
}
```

[Apache Flex 4.16.1](https://flex.apache.org/download-binaries.html)
(`apache-flex-sdk-4.16.1-bin.tar.gz`, sha256
`17fda7ac8d3e476cad3127f345455ef316acfb87c6f4322e5897bd8d9b09388e`) needs the
Flash Player API at `<flex>/frameworks/libs/player/32.0/playerglobal.swc` (the
one JPEXS FFDec ships as `flashlib/playerglobal32_0.swc`), and `target-player`
32.0 in its `frameworks/flex-config.xml`. The player API is a compiler
dependency only: the movie keeps the original's SWF version, and a player API
newer than Scaleform's is not supported in the game.

## Tests

```sh
python3 -m unittest discover -s tools/actionscript
# With a real compc build of a small tree:
SRP_AS_TOOLS=/absolute/path/to/private/actionscript/tools.json python3 -m unittest discover -s tools/actionscript
```

### Research UI

The Research UI regression harness is `tests/ResearchUiHarness.as`. Put the newly
built movies beside its output as `hud.swf` and `player_icons.swf`, then compile:

```sh
java -jar "$FLEX/lib/mxmlc.jar" +flexlib="$FLEX/frameworks" \
  -library-path= -external-library-path="$FLEX/frameworks/libs/player/32.0/playerglobal.swc" \
  -static-link-runtime-shared-libraries=true -debug=false -optimize=true -omit-trace-statements=false \
  -output="$OUT/ResearchUiHarness.swf" tools/actionscript/tests/ResearchUiHarness.as
```

Run the SWF with Ruffle's filesystem access enabled (use a private virtual display for
automation). It traces `RESEARCH UI PASS` or `RESEARCH UI FAIL`. It checks the absent
caption, 24/34 px sizing, steady capture icons, translucent fill, hide-interface key, contested and enemy-capture pulses
at 30/144 FPS, independent HUD visibility, repeated aim packets and fade reversal.
It also checks countdown spacing and restoration of other modes' timer styles.
Enemy warnings cover both team orientations, friendly-owned and neutral units,
neutralisation with the defender's progress, contested priority, completion, legacy
packets, repeated updates, and offscreen/removed animation cleanup.
The `ResearchAlert.as` implementation and warning bitmap are identical in both movie
trees. The editable warning artwork is `art/ResearchWarning.svg`; render it to transparent
54 x 53 RGBA at its natural size (the approved preview uses browser SVG/canvas rendering),
then copy those same PNG bytes to both `bitmaps/ResearchWarning.png` files.
The spacing regression includes hidden capture timers; centering is checked before
resize with different initial positions and scaled, translated parents.
Death/respawn transitions check immediate full-width text, late native label
validation, animation frames, and removal of the Research field on mode exit.
This exercises the controls; the game's Scaleform integration still needs a playtest.

### Minimap

`tests/MinimapHarness.as` checks the hud's minimap icons (`survarium.controls.Minimap`).
Put the newly built hud movie beside its output as `hud.swf`, compile it as above
(`-output="$OUT/MinimapHarness.swf" tools/actionscript/tests/MinimapHarness.as`) and run it
the same way. It traces `MINIMAP PASS` or `MINIMAP FAIL`. A team-0 game that joined late
gets its ally's data before its own team (update_local_player waits for its first spawn):
the ally's icon is the enemy's until the team comes, then the ally's. It also checks an
enemy, an ally taking and dropping the battery, an enemy carrier, a player that leaves,
and a team-1 game.

### Tab map names

`tests/TabMapNamesHarness.as` checks the names on the Tab map (`srp-026g/docs/notes/tab-map-names.md`)
with the hud movie's own Tab list (`SrvPlayerList`, its map) and corner minimap, fed as `HUD.as`
feeds them (the hud's root does not run outside the game). Put the newly built hud movie beside
its output as `hud.swf`, compile and run it as above. It traces `NAMES ... ok` lines and
`NAMES RESULT pass` or `NAMES RESULT fail: ...`: no names without Alt; with Alt each other
player's icon its place's name centred over it, the own icon and a place with no row none, the
corner minimap none; the names following their icons over 100 updates with the same text fields;
Alt let go and held again; a player lost from sight, one spotted, an ally taking the battery, the
rows made again; and Blackout (the list kept hidden): none on screen.

### Enemies in a replay

`tests/ReplayEnemiesHarness.as` checks the player icons movie's part of exe patch 135
(`srp-026g/docs/notes/replay-map.md`) with the movie's own root, fed as the game feeds it. Put the
newly built `player_icons.swf` beside its output, compile and run it as above. It traces
`ENEMIES ... ok` lines and `ENEMIES RESULT pass` or `ENEMIES RESULT fail: ...`: in a live match
(`srp_show_enemies(false)`) an ally's marker shows and an enemy's never; in a replay
(`srp_show_enemies(true)`, before the enemy list, and the list sent again) the enemy's marker shows,
its name red and shown after the marker's delay; told before the root's frame 1 made its layer, the
layer takes it. `TabMapNamesHarness.as` checks the Tab map's enemy names red, allies' white.

### Weapon upgrade window

`srp-026g/scripts/weapon-kit/check.sh <lobby_menu.swf> [work dir]` checks the lobby's weapon upgrade window with the weapon kit (two decal slots, the kit's records, a drop shown at once, every language's texts fitting) and prints `WEAPONKIT RESULT pass` or `WEAPONKIT RESULT fail: ...`.

### Face picker

`srp-026g/scripts/face-picker/check.sh <lobby_menu.swf> [work dir] [atlas.png]` checks the player panel's FACE button and the faces' window (`docs/notes/face-choice.md`: hidden until srp answers and with one face, the LOBBY button's size and look left of it, every language's word fitting on the button, the title and the cards, the window of the lobby window's kind in the middle as a modal, a card a face with srp's framed gold, a press choosing at once and closing with the last pick kept while a choice is asked, a refusal, fewer faces, the equipment atlas's cells as portraits and the number without one; an `atlas.png` given, such as the faces pack's `LobbyMenu_EquipmentIcons`, shows the real portraits) and prints `FACE RESULT pass` or `FACE RESULT fail: ...`.

### Item search

`srp-026g/scripts/item-search/check.sh <lobby_menu.swf> [work dir]` checks the item lists' search (`docs/notes/item-search.md`: the "+" words in the inventory and the shop, every language's hint on one line in the box and its and the tip's examples finding what they name, the tip on the empty box only) and prints `ITEMSEARCH RESULT pass` or `ITEMSEARCH RESULT fail: ...`.

## History

Until 2026-10-21 the trees were proven to recompile revision 24 byte for byte
(per-class compiler settings, reconstruction diffs, an exact layout linker),
and a change was compiled class by class into revision 24's code. The owner,
2026-10-21: "we don't need anything for decomp matching now". That machinery
is in git history, before the one-run build.
