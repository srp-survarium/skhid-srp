# Game localization (0.26g)

All twelve native game dictionaries live here as UTF-8 TSVs: English, Ukrainian,
Russian, German, Polish, Serbian Latin, Czech, Hungarian, Finnish, Belarusian
(Cyrillic, standard orthography), Croatian and Brazilian Portuguese. Every file
has the same 3,054 keys, sorted by full key name. These are the build sources,
including unchanged weapon names and key labels; there are no separate keep lists
or per-language dictionary patches. The engine's `original` dictionary is built
from `russian.tsv`.

## Edit text or add an item

1. Edit the appropriate `<language>.tsv`. For a new item, add its name and description
   keys to **every** TSV, in key order, and use those keys in the item's config.
2. Preserve placeholders (`{USE}`, `{SCOPE_NEXT}`, `{mode/parameters/score}`, `%s`, `%d`, etc.) and
   markup; a number of the game data is a placeholder ("Numbers from the game data"). Review every
   translation when the English meaning changes; format checks cannot detect stale wording.
3. From the repository root, run this single command (Python 3, no dependencies or game assets):

   ```sh
   python3 srp-026g/client-patches/check_localization_026g.py
   ```

The first row is `key<TAB>text`. Each following row contains the **full** key,
a literal tab, and its text. The only escapes are `\n` (newline), `\r`, `\t`,
and `\\` (literal backslash). Do not trim leading/trailing spaces in text.
Quotes are literal text, not TSV quoting. Empty text is permitted only for the
four unused `st_turn_*_action` control labels. Duplicate keys, unregistered or
missing languages, missing/extra keys, empty translations, malformed UTF-8,
NULs, changed placeholders/markup, Cyrillic in a Latin language, Russian or
Ukrainian letters (и, щ, ъ, ї, є, ґ) in Belarusian, and text exceeding the native
511-byte limit fail the check. Every dictionary is also compiled and decoded to
verify it round-trips exactly. Unchanged text is informational: model names and
keycaps can legitimately match English.

The same command checks the Flash menus' text keys (below), content edit key
references, and the final catalog build step. Regression tests for the checker and
build integration run with:

```sh
python3 -m unittest discover -s srp-026g/client-patches -p test_localization.py
```

## Numbers from the game data

A text never writes out a number the game data holds (a magazine's size, a heal, a bonus, a mode's
goal): a retune would leave it wrong. Where the item's card shows the number, the text leaves it out
(weapons' magazines, ammo packs, medkits' heals, equipment's built-in bonuses). Elsewhere the text
names it and the content build writes it in (`localization_026g.VALUE`, `fill_values`):

- `{mode/parameters/score}`: the number at that path of every gameplay config (`gameplay/**.options`)
  naming the text's key (an item's `ui_desc/text_descriptions`, a mode's `mode/ui/description`, an
  artefact's `data/pickup_hint`); `{st_mode_13_description:mode/parameters/score}`: of the configs
  naming that key (for a text no config names, as `st_map_hint_13_3`).
- `{a/b|c/d}`: each path holds it too. ` %` after the paths writes a fraction as a percent (0.05 and
  -0.05: `5`), ` 1-%` a multiplier's change (0.95: `5`); the text has the `%` and says which way.
- `{skills_table/541/1}`: a value of the skills table (`crates/skills-table/skills.tsv`, the
  [notes](../../docs/notes/skills-table.md)), skill 541 at rank 1; with ` %` or ` 1-%` as above.
- No config naming the key, a config without the path, or two numbers stop the build.
- The sentence gives the number no grammar of its own ("Artifacts to win: {…}", "by {…}%"): Slavic
  plurals change with it. Every language keeps the same placeholders (the check).

A number only the code knows (Freeze Tag's 5 rounds, 2 m and 4 s) is not in a text.

## Flash menus' own texts

srp's own menu texts (the rooms, the Matches window, Player vs Bots, the replay
prompt, loadouts, the reroll rule, the search box, the login hint,
the weapon cards' details, the weight tooltip) are dictionary keys like any other text:
`st_srp_<menu>_<name>` (`st_srp_rooms_*`, `st_srp_matches_*`, `st_srp_pvb_*`,
`st_srp_replay_*`, `st_srp_loadout_*`, `st_srp_login_*`,
`st_srp_weapon_*`, `st_srp_weight_*`; a value with its unit `st_srp_unit_*`, as the
stock cards write it: `%1$ss`, `%1$sс`; maps, modes and weathers `st_srp_map_*`,
`st_srp_mode_*`, `st_srp_weather_*`). No movie holds language text, and adding or
changing a language never touches an `.as` file.

- **How a movie gets them.** The exe hands the lobby, login and match hud movies their
  texts through `set_localization_data`, by the movie's table of
  `localization/flash_movies_localizations.options` (UI key to dictionary key). The
  content compile (`localization-1.json`) adds every `st_srp_` key to the lobby's and the
  login's tables under its own name, and only the `st_srp_hud_*` keys to the hud's
  (`FLASH_MOVIES`, `flash_rows` in `localization_026g.py`; the hud is given its texts at
  every match start): a new key needs no mapping of its own. The hud's LocalizationData
  has `getName` only: no values.
- **In ActionScript:** `LocalizationData.getName("st_srp_rooms_join")`, or
  `LocalizationData.format("st_srp_rooms_switch_who", name, players)` for a text
  with values. Write the key in full in the source: the check finds it there.
- **Values** are `%1$s`, `%2$s`, ... in the text, in any order a language needs; every
  language keeps the same ones. Never `{name}`: the game's localizer (0x1FEF90) drops
  any `{...}` that is not an action's key from the texts it hands a movie.
- **Keys** are never written out ("press Y", "(E)"): a text names the action, and the game's
  localizer puts in the key the player has bound to it, in his language (exe patch 212,
  `../README.md` "Keys in texts"): `{USE}`, `{SCOPE_NEXT}`, `{HIDE_INTERFACE}`, in capitals,
  the actions `KEY_ACTIONS` in `localization_026g.py` lists (add one there, with its default
  key, to name it). An action with no key becomes `st_srp_key_unbound`'s text ("unbound"), so
  write the key where that reads well too: after the action's Settings name, in brackets
  (`press "Switch sight" ({SCOPE_NEXT})`, `Pick up ({USE})`). Movies get the texts with the keys
  in, again whenever the bindings change. A key the game does not let the player bind (Tab's
  list, Alt, Shift in the lobby's cards) stays written out.
- **The check** fails a key a movie names that the dictionaries lack, an `st_srp_` key
  named by another movie (it is not given srp's texts), any text with braces but a key
  of `KEY_ACTIONS`, and a text naming a key whose dictionary lacks its default key's or
  `st_srp_key_unbound`'s text. With a compiled resource tree it also fails an `st_srp_` key that the lobby's
  or the login's mapping does not map to itself.
- **Fit and terms.** A label, header or button text fits its place on one line wherever the
  English does; prefer a shorter natural wording to an abbreviation, and name things with the
  stock dictionary's own words of that language (recoil, sway, energy/stamina, reload...). The
  weapon card's and the rooms' Ruffle checks measure every language
  (`scripts/weapon-details/`, `scripts/rooms-start/`; their `OVERFLOW`/`OVERLAP` lines).
- The main menu's Language choice (`SrpLanguage.as`) gets its two texts from the exe's
  answer, which reads them from the dictionary (patch 79).
- The inventory search's item-kind words (`InventoryList.SEARCH_KINDS`) are not shown
  text: the words of every language match whatever the game's language, so they stay
  a word list in the code.

## Content build

`release/content.tsv` ends with `scripts/content-edit/localization-1.json`.
It compiles **all** dictionaries from these TSVs through
`build_localization_026g.py`, after the content packs and gameplay/UI edits.
Dictionary text previously held in edit lists has moved here. Add future
text here as well; keep gameplay values and UI key mappings in their edit lists.

The compiler rejects missing translations and any source dictionary key absent
from the TSV catalog, so a new content pack cannot silently lose its text.
A content pack that changes the text of an existing key needs the same change
here: the final compile writes the TSV text over the pack's.
It also requires every native Flash UI mapping key to exist. Binary dictionaries
use the engine's CRC key order, while TSVs use readable alphabetical order.
Build with `release/build-content` as usual; never assemble a resource patch manually.

To additionally audit extracted compiled resources (a directory tree, dbgrab's
flat filenames, or UTF-8 JSON `{"strings": {...}}` dictionaries):

```sh
python3 srp-026g/client-patches/check_localization_026g.py /path/to/extracted-resources
python3 srp-026g/client-patches/check_localization_026g.py --json
```

Include `localization/flash_movies_localizations.options` to check UI references;
its absence is reported. All registered languages are required by default;
`--require LANGUAGE` selects an explicit subset for a resource audit.
`--catalog` and `--flash-source` select alternate source directories.
Exit codes: 0 clean, 1 coverage/content defects, 2 invalid input.

Croatian is translated from the English catalog, including the original item
and faction names and descriptions; Serbian-specific jokes and Easter eggs
are not carried over. Model identifiers, keycaps and units stay as written in
English. Native-speaker review and an in-game layout pass are still needed.

Brazilian Portuguese is retail 0.69d0's own dictionary (`localization/portuguese`) for every key
whose English or Russian text is the same there (about half of the keys, the stock game's), and
translated from the English for the rest (the later keys and srp's own) with that dictionary's
words. Both Portuguese Windows locales select it. Native-speaker review and an in-game layout
pass are still needed.

The migration preserves the existing translations and the reviewed Serbian wording.
It fills the two missing Polish and two missing Ukrainian entries, repairs the
German `st_reach_level` closing tag and English quest text's invalid encoding,
and supplies the nine stock UI keys previously absent from English.
The source still contains unfinished item descriptions (`ОПИСАНИЕ НЕ ГОТОВО!!!`);
the added languages translate these as unavailable-description notices.
Key coverage does not mean those descriptions have been authored.

## Select or add a language

Players choose the language in the game's Settings (Gameplay, Language), which
lists every registered language by its own name and keeps the choice in user.cfg;
it applies at the next start (exe patch 79, `../../docs/notes/language-option.md`).
`-localization=czech` on the command line (or `LANGUAGE=czech` in
`play_skhid.bat` / `localization=czech` in `play_skhid.sh`) starts the game in it
and saves it as the choice. The overlay builder accepts `--localization=czech`
and the other resource names (the scripts' default; none by default). The
launcher's dropdown offers the same languages; its own UI has five translations
and uses English for the others. Website and launcher UI translations are separate.

To add a language, register its resource name, own name, Windows locale rule and two-letter
code in `LANGUAGES` in `localization_026g.py` (and in `CYRILLIC` for a Cyrillic one; the
builds make the exe's and the launcher's tables from it), add its
complete TSV here (with every `st_srp_` text, the Settings' two
`st_srp_language_option` and `st_srp_language_restart` among them). For most languages the Windows rule is a primary language id; for a language
sharing one with another, use a tuple of exact LANGIDs instead. Exact matches
win over primary fallbacks. Croatian is `croatian`, `Hrvatski`,
`(0x041A, 0x101A)`, `hr`: both Croatian Windows locales select it, while Serbian
and Bosnian keep the Serbian fallback. An existing saved choice always wins.
Regenerate the launcher table too and reassemble its `.bin` (see `../launcher/README.md`).
No Flash source changes. The content compiler
creates its resource directory automatically. Existing languages retain their
support files; new languages inherit English EULA and profanity data, which
are support resources, not translated text.

The rebuilt lobby's runtime check gives the movie every language's texts as the exe
does (`../../scripts/localization-check/harness_text.py`, from these TSVs) and checks
its lookups by number (maps, modes, weathers, room codes), the room's chat lines, every
text's placeholders, the room chat tab's width and the embedded Calibri's glyphs of
every srp text (run it under `nix-shell -p python3`):

```sh
srp-026g/scripts/localization-check/check.sh /path/to/lobby_menu.swf
```

It uses the existing Java/Flex configuration and Nix's Ruffle on a private virtual
display. It does not start the game or connect to a server. Some legacy font
subsets have fewer glyphs; this does not verify every game screen. Native-speaker
review and an in-game layout pass remain useful. Nickname/clan character
restrictions and numeric chat/tutorial language codes are separate from dictionary
selection and are unchanged.

Letters: every font a text field of the hud, lobby, login, main menu, replay or player icons movie
shows has every letter of the dictionaries (`tools/actionscript/glyphs.py` `TEXT`; the movies'
`glyphs.tsv` give a font what it lacks, the `font-glyphs` check proves it). A translation with a
letter TEXT has not fails that check: add the letter to TEXT (the fonts take it from their donors),
or write it with one TEXT has (the minus sign U+2212 is `-`).

Text encoding: the dictionaries are UTF-8 (the stock Russian and Ukrainian ones
too), read by the engine as bytes and drawn by Scaleform, so Belarusian ў/Ў
(U+045E/U+040E) needs nothing special. Every embedded font of the lobby, login,
main menu, HUD and replay movies that has Cyrillic also has ў/Ў and і/І. At
start-up (0xE3C10) the exe sets the C runtime's collation to the system code page
(`setlocale(LC_COLLATE, ".ACP")`), then the whole C locale only for
original/russian (1251), english (1252) and polish (1250). Belarusian, like
Ukrainian and the added languages, keeps the "C" character types, which leave
UTF-8 bytes alone.
