# Damage calculator

A single-page shooter-vs-target damage calculator for 0.26g, in every language of the site's. The website serves it at `/wiki/calculator`, a section of the wiki (`srp-026g/servers/web-server/src/damage.rs`, spec in `docs/notes/damage_calculator.md`). It covers:

- every weapon, ammo and armour piece, and every body part and distance; but no gun players can come by nowhere, nor the rounds it alone fires (`scripts/released-game/hidden_items.py`, the server's own rule)
- a shot sequence: shots one after another at the parts picked (each its distance), the target's pools after each
- weapon and armour modifications (bonuses only)
- a wall in front of the target (the game's materials)
- Onyx (passive and active), and drugs (the anesthetic)
- recovery: regeneration and medicines with the Larkspurs, the Rations, the gear's regeneration bonuses and the medical skills, in any mix

The rules follow the client's hit code: its functions are named in re-kit (`tools/re-kit/v026g/`: `bullet::bullet`, `bullet::compute_damage_speed`, `bullet::try_pierce`, `body_part_parameters::hit_by_type`, `player_params_modifiers_container::apply_modifier`), and `srp-026g/docs/notes/` records the parts: `pierce_line.md` (damage, penetration, walls), `armour-params.md` (protection and coverage), `alt-weapon-stats.md` (modifications), `artefacts.md`, `regeneration-booster.md` and `medical-skills.md` (recovery).

## Files

- `dump_json.py`: decodes raw configs to JSON.
- `gen_calc_data.py`: builds `calc-data.json` from the JSON configs.
- `engine.js`: the hit pipeline. Pure functions; also runs under node (`test_sequence.js`: the shot sequence's pain math).
- `rules.js`: modifications, Onyx and drugs.
- `hud.js`, `hud.css`: the game-styled rows and cards (the lobby's bonus rows: icon, label with its card, a button per grade), shared with the wiki's simulators.
- `state.js`: what the page keeps in the browser (`localStorage` `srp-dmg`), read back once into a state the page can draw: a weapon, piece or bonus a release retired, or a value not of its kind, gives way to the first visit's (`test_state.js`).
- `ui.js`: the page logic.
- `template.html`: the page shell.
- `build_page.py`: inlines everything into one HTML file, or with `--site` writes the website's copy into `srp-026g/servers/web-server/damage/`.
- `assets/`:
  - `doll/`: the HUD doll, `hud.swf` sprite 119, split into hit locations by the bones in `base_character_full.skinned_model/hit_targets`.
  - `tools/`: regenerates the doll and the lobby item icons from `resources.db`.
  - `fonts/`: PT Sans, PT Sans Narrow and PT Mono (SIL OFL, `OFL-PT.txt`) and Carlito Bold, subset to Latin and Cyrillic. The website serves them itself: its Content-Security-Policy allows no outside font.

## Build

The page follows the game as Skhid's players have it: the stock `resources.db` with exactly the patches of `release/patches.tsv` over it, each checked by its sha256.

The recovery skills' icons are the skills page's (`srp-026g/servers/web-server/skills/icons/`, built by `srp-026g/scripts/skills-tab/build.py`): `release/build-site` builds the skills before the calculator's last run.

A live release builds it, with the Maps tab: when main's `built-from.tsv` names other patches than the release offers (a release with `--resources` always), `release/release.sh` rebuilds both pages in its preflight, before the go, with `release/build-site` (about 2 minutes, from `$SKHID_STOCK_DB` and the patches, cached in `~/.cache/skhid-release/patches/`). The server's source carries them, and the release's record commits them with the list. A failed rebuild stops the release before players see anything. For a local preview, `release/build-site --tree . [--with <resources.db.patch_<n>>]` runs the same steps on your checkout (it reads the owner's `private/release/release.env`).

Without that file, one command does every step of this page, after the Maps tab's build (`srp-026g/scripts/maps-tab/README.md`, which gives the maps' names, order and minimaps):

```
nix shell nixpkgs#jdk21 -c <python with pillow and numpy> -I srp-026g/scripts/damage-calc/build_site.py \
  --stock "$SKHID_STOCK_DB" --patches <folder with the list's patches> \
  --dbgrab tools/re-kit/common/dbgrab/target/release/dbgrab --ffdec <ffdec-cli.jar>
# a patch not in the list yet: add --with <its resources.db.patch_<n>>
```

It extracts `gameplay/`, `game_materials/game.materials` (the walls), every language's texts and `lobby_menu.swf` (newest archive wins), then runs `dump_json.py`, `gen_calc_data.py`, the icons (FFDec, `assets/tools/build_icons.py`) and `build_page.py --site` into `srp-026g/servers/web-server/damage/`, and writes `built-from.tsv` there. On main the patches in `built-from.tsv` are exactly the offered ones: the web-server test `the_site_pages_are_built_from_the_offered_patches` fails a PR otherwise. `python -I build_page.py calc-data.json damage-calc.html icons/icons 22` still makes one standalone file.

The server binary includes `srp-026g/servers/web-server/damage/`: a content patch reaches it through the release's rebuild, and a PR that changes the page's code commits its own (`release/build-site --tree .`, or the command above). The page names each file it loads with `?v=<its hash>`.

The item dictionary (`gameplay/db_static_dictionaries`) decides which items exist: a patch can leave a retired config behind (the one-piece Duty suit in the back slot). Items are keyed by their config's file name, or by the dictionary's name where file names clash (the exo pieces are all `duty_exo_026` / `freedom_exo_026`, one per slot).

The standalone page loads `maps/<key>.webp` from beside itself. `assets/maps/maps.json` holds each map's pixel↔world affine (from the HUD minimap frame), a 64×64 ground-height grid, and how the scale was checked. `assets/hud-doll/` holds the HUD doll's bitmaps and placement. Without an icons dir the page has no item pictures.

Text: the site's words (`servers/web-server/words/`, `scripts/site-texts/README.md`): `T("…")`, `Tc`, `Tf` in `ui.js` and `rules.js`, which the server gives the page as `page-words`, and `data-t` on the template's own text, which `build_page.py --site` makes the page's places (`damage.texts.json`). Item, map and modification names come from the game's localization in every language (`name_<code>`, `label_<code>`). The page's language is the document's (the website sets it); the standalone page is English.
