# Language in Settings

The owner (2026-10-29): a Language choice in the game's Settings, every registered language by its
own name; "explicit flag simply sets the current language, it can later be changed in settings";
"why registry? I feel user.cfg suits better". Exe patch 79 (`client-patches/rust/patches/src/language.rs`),
the main menu movie (`flash/main_menu/src/SrpLanguage.as`).

## The choice

- **Where:** Settings, Gameplay tab, the bottom panel, centred: the label "Language:" (styled as
  the tab's option labels), a list of every registered language by its own name (English,
  Українська, Русский, Deutsch, Polski, Srpski, Čeština, Magyar, Suomi, Беларуская, Hrvatski, Português), the saved one selected
  (in Ruffle: `../images/language-option.png`).
- **The panel's old options are hidden:** "Enable seeding", "Limit upload speed" (the old launcher's
  torrent) and "Enable statistics collection" (nothing in the 0.26g exe reads it). Hidden, not
  removed: the exe binds the gameplay options by their index in the movie's `_element_map`.
- **Apply saves a pick**, as any option of the tab: a pick enables Apply and Cancel; Apply sends it
  to the exe, which writes user.cfg at once (not only when the game closes); Cancel, or leaving the
  tab or Settings without Apply, puts the saved language back.
- **Applies after restart:** the Settings window's "Applies after restart." left of Apply (on every tab,
  shared with the Graphics settings read at the start: dxvk-option.md) shows while the saved language
  is not the running one. No live switch: the engine reads its language once, before the dictionary, the
  Flash texts, the swear filter and the chat language load.
- **Stored in user.cfg** (`game\user\user.cfg`), as the console variable `localization`
  (`localization czech`): the engine's own saved string variable, saved and read as every other
  setting is. A line the engine does not know (an older game) is ignored.

## At start

The language, once, before the dictionary loads:

1. `-localization=<name>` on the command line, when it is a registered language: it is the language
   **and** it is saved as the choice (Settings can change it afterwards);
2. else the saved choice (user.cfg), when it is a registered language;
3. else the language of the player's Windows user locale when it is registered, else English (the
   owner, 2026-10-29: "set user.cfg with a current user locale if it is not set before the engine
   starts; if they have different locale -- they will get english one"): `GetUserDefaultLCID`,
   matched first by an exact LANGID where registered, then by primary language
   (any country or script: German of Austria is German). Croatian locales
   `0x041A` (Croatia) and `0x101A` (Bosnia and Herzegovina) select Croatian.
   Serbian and Bosnian still use the Serbian fallback for shared primary `0x1A`.
   The launcher follows the same rules; previously saved choices are preserved.

- Only registered languages are taken (`LANGUAGES` in `client-patches/localization_026g.py`); any
  other name (a typo, the engine's `original`) is passed over to the next source.
- **The launcher's menu is this choice** (the owner, 2026-10-29, after a player's game started in
  Polish, his Windows' language, while his launcher was in Russian): it lists every registered
  language and writes this same `localization` line of user.cfg; at its start it shows the line's
  language, else rule 3's. One store, user.cfg: the launcher's own registry value (`HKCU\Software\Vostok
  Games\Survarium`, `language`) is no longer read or written (`client-patches/launcher/README.md`,
  patch 14).
- **The user locale, not the UI language.** The owner said locale; the game imports
  `GetUserDefaultLCID` (kernel32), and no `GetUserDefaultUILanguage`, which would need a looked-up
  function the engine-function library has no kind for. On Windows the two differ only when the
  Region format is not the display language (an English Windows set to Russian formats starts in
  Russian). Under Wine both are the Unix locale's LC_MESSAGES as glibc resolves it (`LC_ALL`, else
  `LC_MESSAGES`, else `LANG`; `LANGUAGE` is not read; Wine's `ntdll/unix/env.c` `init_locale`). A
  locale the system has not generated makes glibc answer `C`: then only an `LC_ALL` value is still
  taken, else English. `LANG=ru_RU.UTF-8 bash play_skhid.sh` starts a new player in Russian.
- The resolved language is saved as the choice: the next start without a flag starts in it.
- The C locale (code page) is set as a start with that flag sets it (core::preinitialize's table).

## The start paths

- **Launcher (PLAY):** passes no `-localization=`. Its language menu writes the choice to user.cfg
  before the game starts; the game reads it there (rule 2).
- **Watch replay** (`updater_skhid.exe replay`): no `-localization=`; the replay plays in the game's
  saved language.
- **`play_skhid.sh` / `play_skhid.bat`:** pass no language; a hand-typed `-localization=` on a
  command line is still rule 1.

## One list

- The languages, their resource names, their own names, their Windows locale rules and their
  two-letter codes are `LANGUAGES` in `client-patches/localization_026g.py`. The builds generate the
  exe's table (`client-patches/languages_026g.rs`, every link of the arena) and the launcher's
  (`launcher_languages_026g.inc`, assembled into the launcher by `patch_launcher_026g.py`); neither is
  committed.
- The movie lists what the exe answers (`root.srp_language`): label, note, saved, running, then each
  language's name and own name. No list in the movie.
- A new language: its `LANGUAGES` row (with its own name, primary id or tuple of exact LANGIDs, and code), its complete TSV (the two Settings texts
  `st_srp_language_option`, `st_srp_language_restart` included).

## Known limits

- The crash reporter's log transcoding still guesses the code page from the command line
  (`client/bugtrap/src/logs.rs`): without a flag it assumes cp1251. Only non-UTF-8 log lines (audio
  device names) of a player whose language has another code page are affected.
- Checked: Unicorn (`check_language_026g.py`), Rust tests, the movie in Ruffle
  (`scripts/language-option/check.sh`). Not yet run in the game. The test for rule 3: a prefix
  whose user.cfg has no `localization` line, started
  with `LANG=ru_RU.UTF-8` (a generated locale), comes up in Russian and its user.cfg then says
  `localization russian`; again with `LANG=ja_JP.UTF-8` and the line removed, English.
