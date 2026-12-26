#!/usr/bin/env python3
"""make.py: Freeze Tag and Artifact Hunt on every map a team mode is played on (the owner,
2026-11-21: "make sure freeze tag is playable on all non FFA-only maps", "let's add artifact hunt
to all other non FFA-only maps too"; docs/notes/freeze-tag.md and artefact_hunt.md, "Maps"), and
Catch the Artifact on every Free for all map (docs/notes/catch-the-battery.md), and Arms Race on every Free for all map (docs/notes/arms-race.md).

usage: python3 -I make.py --base <folder> --mapdata <folder> [--write <content-edit folder>]
           [--pack <packs>/artefact-hunt-maps-<v>]
       python3 -I make.py --catch-battery --base <folder> --mapdata <folder> [--write <content-edit folder>]
       python3 -I make.py --arms-race --base <folder> [--write <content-edit folder>]
       python3 -I make.py --faction-wars --base <folder> [--write <content-edit folder>]

--faction-wars uses the dictionary and Blackout configs after all Blackout edits.
It writes the Faction Wars list and records its lobby mode (21) in ids.tsv.

--base   the files as a build of release/content.tsv without these lists and their pack leaves them, at their game
         paths (`srp-game-data get` of a build of the manifest): gameplay/db_static_dictionaries, the
         maps' configs, their Team Deathmatch projects and the stock levels' Artifact Hunt projects.
--mapdata the `<project>.mapdata` files of the Team Deathmatch projects of the maps Artifact Hunt lacks
         (`mapdata-dump --db <stock> --patch ... --project v021d_level_01/day_4 ...`): their floors.
--write  writes freeze-tag-maps-1.json and artefact-hunt-maps-1.json there, and the new maps' ids to ids.tsv.
--pack   writes the pack of Artifact Hunt's new configs (a new folder).

A team map is a level and weather that maps_dict gives a config of mode 2 to 5 whose project the data
has, but a STALKER port's (a v010b_ project: Free for All's maps alone, and Training Camp, whose Team
Deathmatch and Freeze Tag are training-camp-teams-1's, on its Free for All points). For each:

- Freeze Tag (mode 12), when it has none: a copy of the map's Team Deathmatch config, as
  freeze-tag-1.json makes Rudnya's (its project and team spawns, mode 12, the mode's icon and names,
  no ticket rule), under gameplay/game_modes/freeze/, its maps_dict row of ids.tsv.
- Artifact Hunt (mode 13), when it has none, from the Artifact Hunt of the stock level the map is a
  version of (its project vNNNx_level_MM; artefact-hunt-1's, 0.46c2's points, which 0.69d has the same;
  the owner, 2026-11-23, of the battery spawners and containers taken before: "not where batteries
  are", "there should be spawns for them in original data somewhere"): the artefact's spawn points
  and the two bases' boxes in the map's frame (frame_offset: Mamayev Kurgan v0.21 lies 7.277 m lower),
  each checked on the map's floors (floors.py, make_pack's fit report): a box's foot on the floor
  under it, a point or box that does not fit there at the nearest place it does, said. A base is the
  stock maps' box (item/storage_device/box_atlant8c, its render visual and collision as
  artefact-hunt-1's projects have them; the owner, 2026-11-23: "you should use exactly the same prop
  for storing artifact"), its use shape the box itself. A map no stock level's Artifact Hunt fits
  (none now) gets none. The project is a copy of the map's Team Deathmatch project with
  the box (its respawn points, but one a box stands on; each team's base checked to be on its own
  team's side); the config, in the pack, has the stock Artifact Hunt config's rules,
  parameters, announcer and item and the map's own ui. Its maps_dict row of ids.tsv.
  A map whose Artifact Hunt plays a project other than its Team Deathmatch project's `_ah` copy
  (London: artefact-hunt-1 copied level_09's, London plays v0.32's) gets the same, named after
  its project, and its maps_dict row is pointed at it (its id kept).

ids.tsv (level, weather, mode, id, the config it was given for) keeps every id these lists ever gave:
rooms, drafts and recordings name a map by it, so it never moves. A map it has keeps its id; a new one
takes the next id of its mode past the mode's highest there (FT_FIRST_ID, AH_FIRST_ID for the first),
over any id taken (any row of ids.tsv, the base's maps_dict, another edit list's maps_dict rows): Freeze
Tag past 449 goes on at 451 (450 is Training Camp's), Artifact Hunt past 399 at Freeze Tag's next free.
A map that is gone keeps its row, its id given to no other.

Both lists run after artefact-hunt-1.json and before client-dictionary-1.json, as Freeze Tag's and
Artifact Hunt's own. Their maps_dict rows go after the dictionary's last row (artefact-hunt-1's), each
after the one before (add_entry: no row count to keep in step when a pack adds rows).

--catch-battery writes catch-the-battery-maps-1.json alone (no pack), from a --base that has every Free
for All and Artifact Hunt list of release/content.tsv applied and not this one, and the --mapdata of each
Free for All project (`mapdata-dump --project level_01/day_8 ...`):

- Catch the Artifact (mode 19; Catch the Battery until revision 81), on every map maps_dict gives a Free
  for All config (mode 8) whose project the data has, in its weathers, the maps played with a twist only
  too (a mode-19 map has no twist): a copy of the Free for All config under
  gameplay/game_modes/catch_battery/ (the same file name), playing its Free for All project unchanged:
  mode 19, ui.icon 11 (SrvGameModeIcons frame 12), the mode's names (st_mode_19_name,
  st_mode_19_description), the rule's CTB_PARAMETERS in place of the kill target (kills_to_win), no
  srp_twists_only, its rule classes CTB_RULES; its maps_dict row of ids.tsv (CTB_FIRST_ID for the
  first). Free for All's own configs and projects are not touched. Its rows go after the dictionary's
  last row.
- The artefact: mode.catch_battery.item {model, particle_idle, carrier_particle, carrier_particle_fp,
  usable_radius, drop_lift}, Artifact Hunt's own (AH_TEMPLATE's mode.artefact_hunt.item: the pack
  artefact-hunt's assets, named, never copied).
- Where it appears: mode.catch_battery.spawners[] {position}, 1 to CTB_MAX_SPAWNERS, the artefact's
  origin where it lies (it lies still there, upright, as Artifact Hunt's): every place the game puts
  one, no fallback at run time.
  - A map with Artifact Hunt (the same level and weather, else the same level's day; its project in the
    same level folder, frame_offset none against the Free for All project): Artifact Hunt's own spawn
    points (the pack's fitted ones, 0.46c2's on the stock levels, the stock level's on the ports).
  - Else (the STALKER ports): places by Free for All's own points, OFFSET_M from one in eight ways, on
    the floor it stands on (the item's drop_lift over it), at least APART_M from every Free for All
    point, one a point at most, spread SPREAD_M apart, at most CTB_PLACES.
  - Never the battery search spawners. Artifact Hunt took them on the ported maps once
    (artefact-hunt-maps@1 and @2, revision 72, each spawner's spawned_item lifted by drop_lift) and some
    could not be taken (the owner, 2026-11-23: "not where batteries are"). A battery is a rigid body: put
    at its spawner it falls, rolls and settles, and the native use takes it by its own use shape from
    wherever it came to rest. The artefact does none of that: it lies exactly at the point, and the take
    needs the view ray into its 0.3 m sphere within 2 m of the eye with the level clear before it. So a
    spawner point in the air, inside a crate, shelf or wall, under a slab or in an anomaly is a battery
    place and no artefact place. The proof below over every battery spawner of the 13 ported maps' battery
    search projects (their item's point lifted by drop_lift, on the same levels' Free for All floors,
    revision 81, 2026-12-03): 50 of 538 refused, 25 EMBEDDED (in or against a shelf, crate or wall the
    battery falls out of), 20 IN A KILLING ZONE (Vostok's antenna corridors and electric anomaly, School's
    fruit cloud: a battery is carried out of it, the artefact must be taken in it), 5 OUT OF REACH (London:
    no free stand whose eye's line reaches it within 2 m); 6 to 8 a map on Vostok (v0.21, v0.11, v0.69),
    School v0.21, London (v0.32, v0.42), 5 on Chemical Plant v0.21. On the stock levels' battery search
    projects 12 of 314.
- Every place passes pickup.py's proof (`Map.refusal`: on the map, in no killing zone, lying on a
  surface, not embedded, in reach of a free stand's eye at both eye heights of a pose with a clear line)
  and lies at least APART_M from every Free for All spawn point (a body spawned there would stand on
  it). An Artifact Hunt point that fails goes to the nearest place within NUDGE_M that passes (said),
  else it is left out (said); a map left with no place stops the build with its map, the coordinates
  and the reasons.
"""
import argparse
import copy
import hashlib
import importlib.util
import json
import math
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'research-mode'))
sys.path.insert(0, str(HERE.parent / 'artefact-hunt'))
sys.path.insert(0, str(HERE))
import bcw  # noqa: E402
import pickup  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

_spec = importlib.util.spec_from_file_location('ah_make_pack', HERE.parent / 'artefact-hunt' / 'make_pack.py')
ah = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ah)
research = ah.research

FT_EDITS, AH_EDITS = 'freeze-tag-maps-1.json', 'artefact-hunt-maps-1.json'
CTB_EDITS = 'catch-the-battery-maps-1.json'
AR_EDITS = 'arms-race-maps-1.json'
FW_EDITS = 'faction-wars-maps-1.json'
FW_MODE = 21
PACK_ID, VERSION = 'artefact-hunt-maps', '7'
FT_MODE, AH_MODE, TDM, FFA, CTB_MODE = 12, 13, 4, 8, 19
AR_MODE = 20
# Arms Race (docs/notes/arms-race.md): its loading-screen icon (SrvGameModeIcons frame 13); its gather
# cook's batteries, one a place (the rule's battery rung); its rule classes, Catch the Artifact's 482
# (the exe hands it to Arms Race by the options' entry 11; the server's are
# survarium::v026g::arms_race::RULE_CLASSES, and it refuses data whose differ).
AR_ICON = 12
AR_PARAMETERS = {'victory_items_count': 20}
AR_RULES = [93, 91, 482, 94]
FT_ICON = 4
# Catch the Artifact's loading-screen icon (SrvGameModeIcons frame 12).
CTB_ICON = 11
# Its rule's parameters (docs/notes/catch-the-battery.md, "The exe"): the artefacts (the most a
# match plays), the held seconds that win, one artefact for every this many players begun, the
# seconds an artefact nobody carries lies before it appears elsewhere. The server's
# reading of them is survarium::v026g::catch_battery::Params.
CTB_PARAMETERS = {'victory_items_count': 1, 'seconds_to_win': 180, 'players_per_battery': 6, 'return_after_s': 60}
# Its rule classes, in the world's order: the time rule, the respawn rule, the mode's rule (class
# 482), the kd stats. The one place they are set for its configs; the server's are
# survarium::v026g::catch_battery::RULE_CLASSES, and it refuses data whose differ.
CTB_RULES = [93, 91, 482, 94]
# The most places a Catch the Artifact config lists (catch_battery_rule's bound), and the most the
# places made by Free for All's points come to.
CTB_MAX_SPAWNERS, CTB_PLACES = 64, 16
# The places made by Free for All's points (a map without Artifact Hunt): OFFSET_M from a point, at
# least APART_M from every point (every place: a body spawned there would stand on it), SPREAD_M apart;
# an Artifact Hunt point that fails the proof moves at most NUDGE_M.
OFFSET_M, APART_M, SPREAD_M, NUDGE_M = (2.5, 3.5), 1.5, 12.0, 1.0
# The item keys a Catch the Artifact config takes of Artifact Hunt's (patch 270 reads them).
CTB_ITEM = ('model', 'particle_idle', 'carrier_particle', 'carrier_particle_fp', 'usable_radius', 'drop_lift')
# The first ids of a mode ids.tsv has none of: past Artifact Hunt's 300-326, over a byte (exe patch
# 154); Freeze Tag's apart, with room for Artifact Hunt's to grow; Catch the Artifact's past every id
# taken on 2026-12-01 (552, Vostok Radar Station v0.69's Free for All).
AH_FIRST_ID, FT_FIRST_ID, CTB_FIRST_ID, AR_FIRST_ID = 327, 400, 600, 650
IDS = HERE / 'ids.tsv'
IDS_HEADER = ('# The maps_dict id of each (level, weather, mode) these lists ever gave, never moved nor given again\n'
              '# (make.py appends a new map\'s; a map that is gone keeps its row). Tabs: level weather mode id config\n')
EDITS_DIR = HERE.parent / 'content-edit'
# The stock Artifact Hunt config the new ones take the mode's values of.
AH_TEMPLATE = 'artefact_hunt/level_01_day_ah.options'
# A ported map's project names the level it is a version of: the donor's own level number, the same place
# in every build (v021d_level_03 and v011e_level_03 are Vostok, v069d_level_01 Rudnya, v044a_level_09 London;
# an early build's weather has a folder of its own: v011w_level_03_evn).
PORTED = re.compile(r'^v[0-9]{3}[a-z]_(level_[0-9]{2})(?:_evn|_rain)?/')
# frame_offset: the share of the stock map's models that must stand at one offset in the ported map
# (the fewest of the maps, Fort v0.21: 40 %), and the size of the cells the offsets are counted in (m).
FRAME_SHARE, FRAME_CELL = 0.3, 0.05
MODES_DIR = 'gameplay/game_modes/'
# The STALKER ports' projects: no team map of these lists (Training Camp's are training-camp-teams-1's).
STALKER = 'v010b_'


def load(base, path):
    return bcw.loads((base / path).read_bytes())


def project_file(project):
    return f'projects/{project}/client_project'


def team_maps(base):
    """{(level, weather): {mode: (id, cfg, config)}} of the maps_dict configs whose project the data
    has, the STALKER ports' left out; mode is mode.mode, Blackout's variant left out (its own copy of
    a battery config)."""
    maps = {}
    dictionary = load(base, 'gameplay/db_static_dictionaries')['maps_dict']
    for entry in dictionary:
        path = base / (MODES_DIR + entry['cfg_mode_name'])
        if not path.exists():
            continue
        mode = bcw.loads(path.read_bytes())['mode']
        making = mode.get('match_making_params', {})
        project = making.get('map_name', '')
        if 'srp_variant' in mode or project.startswith(STALKER) or not (base / project_file(project)).exists():
            continue
        key = (making['map_id'], making['map_weather_id'])
        maps.setdefault(key, {})[mode['mode']] = (entry['id'], entry['cfg_mode_name'], mode)
    team = {key: modes for key, modes in maps.items() if set(modes) & {2, 3, 4, 5}}
    return dictionary, team


def order(key):
    """A map's place: by level, its weathers day, evening, rain (then the others)."""
    level, weather = key
    return (level, {1: 0, 3: 1, 2: 2}.get(weather, weather))


class Ids:
    """ids.tsv: the kept ids, and the next free id of a mode for a new map."""

    def __init__(self, taken):
        self.rows = []
        if IDS.exists():
            for line in IDS.read_text(encoding='utf-8').splitlines():
                if line and not line.startswith('#'):
                    level, weather, mode, map_id, cfg = line.split('\t')
                    self.rows.append((int(level), int(weather), int(mode), int(map_id), cfg))
        self.kept = {row[:3]: row[3] for row in self.rows}
        mine = [row[3] for row in self.rows]
        if len(self.kept) != len(mine) or len(set(mine)) != len(mine) or taken & set(mine):
            sys.exit(f'{IDS}: a map twice, an id twice, or ids maps_dict or another list has: {sorted(taken & set(mine))}')
        self.used = taken | set(mine)
        self.new = []

    def of(self, key, mode, cfg):
        if (*key, mode) in self.kept:
            return self.kept[(*key, mode)]
        mine = [row[3] for row in self.rows if row[2] == mode]
        map_id = max(mine) + 1 if mine else {FT_MODE: FT_FIRST_ID, AH_MODE: AH_FIRST_ID, CTB_MODE: CTB_FIRST_ID,
                                            AR_MODE: AR_FIRST_ID, FW_MODE: 719}[mode]
        while map_id in self.used:
            map_id += 1
        row = (*key, mode, map_id, cfg)
        self.rows.append(row)
        self.new.append(row)
        self.kept[row[:3]] = map_id
        self.used.add(map_id)
        return map_id

    def write(self):
        IDS.write_text(IDS_HEADER + ''.join('\t'.join(map(str, row)) + '\n' for row in self.rows), encoding='utf-8')


def listed_ids():
    """The maps_dict ids the other edit lists give."""
    ids = set()
    for path in EDITS_DIR.glob('*.json'):
        if path.name in (FT_EDITS, AH_EDITS, CTB_EDITS, AR_EDITS, FW_EDITS):
            continue
        for ops in json.loads(path.read_text(encoding='utf-8')).values():
            for op in ops if isinstance(ops, list) else []:
                if isinstance(op, dict) and op.get('list') == 'maps_dict' and 'id' in op.get('values', {}):
                    ids.add(op['values']['id'])
    return ids


def spans(ids):
    """400-449, 451: the ids as runs."""
    out = []
    for map_id in sorted(ids):
        if out and out[-1][1] == map_id - 1:
            out[-1][1] = map_id
        else:
            out.append([map_id, map_id])
    return ', '.join(str(a) if a == b else f'{a}-{b}' for a, b in out)


def dictionary_rows(edits, anchor, rows):
    """maps_dict rows of `rows`, the first after the row of id `anchor`, each made like it."""
    for map_id, cfg, _ in rows:
        edits['add_entry'].append({'files': 'gameplay/db_static_dictionaries', 'list': 'maps_dict',
                                   'after': {'id': anchor}, 'like': {'id': anchor}, 'expected_files': 1,
                                   'values': {'cfg_mode_name': cfg, 'id': map_id}})
        anchor = map_id


# ---- Freeze Tag ----------------------------------------------------------------------------

def freeze_edits(team, anchor, ids):
    edits = {'_about': '', 'copy': [], 'set': [], 'remove_item': [], 'replace_string': [], 'add_entry': []}
    rows = []
    for key in sorted(team, key=order):
        modes = team[key]
        if FT_MODE in modes:
            continue
        if TDM not in modes:
            sys.exit(f'level {key[0]} weather {key[1]}: a team map without a Team Deathmatch config')
        _, cfg, tdm = modes[TDM]
        if tdm['rules'] != [93, 91, 90, 94] or tdm['ui']['icon'] != 2:
            sys.exit(f'{cfg}: not the Team Deathmatch config freeze-tag-1 copies')
        name = cfg.rsplit('/', 1)[-1]
        target = f'{MODES_DIR}freeze/{name}'
        edits['copy'].append({'files': MODES_DIR + cfg, 'from': MODES_DIR + cfg.rsplit(name, 1)[0],
                              'to': f'{MODES_DIR}freeze/'})
        edits['set'] += [{'file': target, 'path': 'mode/mode', 'from': TDM, 'to': FT_MODE},
                         {'file': target, 'path': 'mode/ui/icon', 'from': 2, 'to': FT_ICON}]
        edits['remove_item'].append({'file': target, 'path': 'mode/rules', 'value': 90, 'expected_count': 1})
        edits['replace_string'] += [{'files': target, 'from': 'st_mode_04_name', 'to': 'st_mode_12_name'},
                                    {'files': target, 'from': 'st_mode_04_description', 'to': 'st_mode_12_description'}]
        rows.append((ids.of(key, FT_MODE, f'freeze/{name}'), f'freeze/{name}', tdm['match_making_params']['map_name']))
    dictionary_rows(edits, anchor, rows)
    edits['_about'] = (
        f'Freeze Tag (mode 12, docs/notes/freeze-tag.md) on every team map but Rudnya day (freeze-tag-1.json), '
        f'{len(rows)} maps in their weathers: each a copy of the map\'s Team Deathmatch config under '
        'gameplay/game_modes/freeze/, as freeze-tag-1 makes Rudnya\'s (its project and team spawns, mode 12, '
        f'ui.icon 4, no ticket rule), maps_dict {spans(r[0] for r in rows)}. Generated by '
        'scripts/mode-maps/make.py, after artefact-hunt-1.json (its rows after that list\'s last).')
    return edits, rows


# ---- Catch the Artifact --------------------------------------------------------------------

def free_for_alls(base, dictionary):
    """{(level, weather): (cfg, mode)} of the maps_dict configs of Free for All (mode 8) whose project the
    data has."""
    maps = {}
    for entry in dictionary:
        path = base / (MODES_DIR + entry['cfg_mode_name'])
        if not path.exists():
            continue
        mode = bcw.loads(path.read_bytes())['mode']
        making = mode.get('match_making_params', {})
        if mode['mode'] != FFA or not (base / project_file(making.get('map_name', ''))).exists():
            continue
        key = (making['map_id'], making['map_weather_id'])
        if key in maps:
            sys.exit(f"level {key[0]} weather {key[1]}: two Free for All configs, {maps[key][0]} and {entry['cfg_mode_name']}")
        maps[key] = (entry['cfg_mode_name'], mode)
    return maps


def hunts(team):
    """{(level, weather): (cfg, mode)} of the Artifact Hunt configs (mode 13) whose project the data has."""
    return {key: modes[AH_MODE][1:] for key, modes in team.items() if AH_MODE in modes}


def hunt_points(base, hunted, key, project):
    """The Artifact Hunt spawn points of the level and weather `key` (else of the level's day) when its
    project lies in the Free for All project's level folder and the same frame: (cfg, points), or None."""
    for at in (key, (key[0], 1)):
        if at not in hunted:
            continue
        cfg, mode = hunted[at]
        theirs = mode['match_making_params']['map_name']
        if theirs.split('/')[0] != project.split('/')[0]:
            continue
        offset = frame_offset(load(base, project_file(theirs)), load(base, project_file(project)))
        if offset != (0.0, 0.0, 0.0):
            sys.exit(f'{project}: its Artifact Hunt project {theirs} is not in its frame ({offset})')
        return cfg, [tuple(spawner['position']) for spawner in mode['artefact_hunt']['spawners']]
    return None


def rules_edits(target, have, want):
    """set, remove_item and append_item edits that make the rule list `have` `want`: each item both
    have that differs set in place, `have`'s past `want`'s length out, `want`'s past `have`'s in."""
    path = 'mode/rules'
    sets = [{'file': target, 'path': f'{path}[{at}]', 'from': old, 'to': new}
            for at, (old, new) in enumerate(zip(have, want)) if old != new]
    return (sets, [{'file': target, 'path': path, 'value': value} for value in have[len(want):]],
            [{'file': target, 'path': path, 'value': value} for value in want[len(have):]])


def proven(place, check, radius, apart):
    """Why `place` is no artefact place (pickup.py's proof, and at least `apart` from every Free for All
    spawn point), or None."""
    wrong, _ = check.refusal(place, radius)
    if wrong is None and check.nearest_spawn(place) < apart:
        wrong = f'ON A SPAWN: {check.nearest_spawn(place):.2f} m from a Free for All spawn point (at least {apart})'
    return wrong


def ground_at(world, x, z, near, within):
    """The walker ground in the column (x, z) nearest the height `near`, within `within`, or None."""
    heights = [h for h, ground, walker in world.column(x, z) if ground and walker and abs(h - near) <= within]
    return min(heights, key=lambda h: abs(h - near)) if heights else None


def nudged(check, point, radius, lift):
    """The nearest place within NUDGE_M of an Artifact Hunt point that passes, on the floor under it with
    the point's own lift over its floor (else the item's drop_lift), or None."""
    world = check.world
    floor = ground_at(world, point[0], point[2], point[1], 0.6)
    over = point[1] - floor if floor is not None and 0 <= point[1] - floor <= 0.5 else lift
    for ring in [0.1 * n for n in range(1, int(NUDGE_M / 0.1) + 1)]:
        for n in range(16):
            x, z = point[0] + ring * math.cos(n * math.pi / 8), point[2] + ring * math.sin(n * math.pi / 8)
            h = ground_at(world, x, z, point[1] - over, 0.6)
            if h is None:
                continue
            place = tuple(ah.f32(v) for v in (x, h + over, z))
            if proven(place, check, radius, APART_M) is None:
                return place
    return None


def offset_places(check, radius, lift):
    """Places by Free for All's points (a map without Artifact Hunt): for each point in its order, the
    first of eight ways OFFSET_M from it that passes, on the floor nearest the point's, lift over it;
    kept SPREAD_M from the places kept before, at most CTB_PLACES."""
    kept = []
    for spawn in check.spawns:
        if len(kept) >= CTB_PLACES:
            break
        for distance in OFFSET_M:
            found = None
            for n in range(8):
                x, z = spawn[0] + distance * math.cos(n * math.pi / 4), spawn[2] + distance * math.sin(n * math.pi / 4)
                h = ground_at(check.world, x, z, spawn[1], 0.6)
                if h is None:
                    continue
                place = tuple(ah.f32(v) for v in (x, h + lift, z))
                if all(math.dist(place, other) >= SPREAD_M for other in kept) and proven(place, check, radius, APART_M) is None:
                    found = place
                    break
            if found:
                kept.append(found)
                break
    return kept


def artefact_places(base, hunted, key, project, mapdata, radius, lift, said):
    """The places of one map, each proven (pickup.py): (source, places, refused)."""
    path = mapdata / (project.replace('/', '_') + '.mapdata')
    if not path.exists():
        sys.exit(f'--mapdata: no {path.name} (mapdata-dump --project {project})')
    floors = ah.floors.load(path)
    hunt = hunt_points(base, hunted, key, project)
    candidates = hunt[1] if hunt else []
    spawns = [s[0] for s in floors['spawns'] if s[2] == 2]
    # The world holds the models near every candidate and Free for All's points (the offset places).
    check = pickup.Map(floors, candidates)
    places, refused = [], 0
    if hunt:
        source = f'Artifact Hunt {hunt[0]}'
        for index, point in enumerate(candidates):
            point = tuple(ah.f32(v) for v in point)
            wrong = proven(point, check, radius, APART_M)
            if wrong is None:
                places.append(point)
                continue
            refused += 1
            moved = nudged(check, point, radius, lift)
            if moved:
                said.append(f'{project}: Artifact Hunt point {index} {ah.spot(point)}: {wrong}; at {ah.spot(moved)}, '
                            f'{math.dist(point, moved):.2f} m away')
                places.append(moved)
            else:
                said.append(f'{project}: Artifact Hunt point {index} {ah.spot(point)}: {wrong}; left out (nothing within '
                            f'{NUDGE_M} m passes)')
    else:
        source = f"Free for All's points ({len(spawns)})"
        places = offset_places(check, radius, lift)
    if not places or len(places) > CTB_MAX_SPAWNERS:
        sys.exit(f'{project}: {len(places)} artefact places that pass the proof (1 to {CTB_MAX_SPAWNERS}): '
                 + '; '.join(said[-8:]))
    return source, places, refused


def catch_artifact_edits(base, free, hunted, item, anchor, ids, mapdata):
    edits = {'_about': '', 'copy': [], 'set': [], 'remove_key': [], 'add_value': [], 'replace_string': [],
             'remove_item': [], 'append_item': [], 'add_entry': []}
    rows, placed, said = [], [], []
    radius, lift = item['usable_radius'], item['drop_lift']
    for key in sorted(free, key=order):
        cfg, mode = free[key]
        name = cfg.rsplit('/', 1)[-1]
        target = f'{MODES_DIR}catch_battery/{name}'
        parameters, ui = mode['parameters'], mode['ui']
        if (ui.get('icon') != 5 or ui.get('mode_name') != 'st_mode_08_name' or 'kills_to_win' not in parameters
                or set(parameters) & set(CTB_PARAMETERS)):
            sys.exit(f'{cfg}: not the Free for All config this list copies (icon 5, its names, kills_to_win, '
                     'none of the rule\'s parameters)')
        edits['copy'].append({'files': MODES_DIR + cfg, 'from': MODES_DIR + cfg.rsplit(name, 1)[0],
                              'to': f'{MODES_DIR}catch_battery/'})
        edits['set'] += [{'file': target, 'path': 'mode/mode', 'from': FFA, 'to': CTB_MODE},
                         {'file': target, 'path': 'mode/ui/icon', 'from': 5, 'to': CTB_ICON}]
        # The kill target out, the rule's parameters in its place.
        gone = ['mode/parameters/kills_to_win'] + (['mode/srp_twists_only'] if 'srp_twists_only' in mode else [])
        edits['remove_key'].append({'files': target, 'keys': gone})
        edits['add_value'] += [{'files': [target], 'table': 'mode/parameters', 'key': key, 'value': value}
                               for key, value in CTB_PARAMETERS.items()]
        project = mode['match_making_params']['map_name']
        source, places, refused = artefact_places(base, hunted, key, project, mapdata, radius, lift, said)
        edits['add_value'].append({'files': [target], 'table': 'mode', 'key': 'catch_battery',
                                   'value': {'spawners': [{'position': list(place)} for place in places],
                                             'item': dict(item)}, 'vectors': True})
        placed.append((name, project, source, len(places), refused))
        edits['replace_string'] += [{'files': target, 'from': 'st_mode_08_name', 'to': 'st_mode_19_name'},
                                    {'files': target, 'from': 'st_mode_08_description', 'to': 'st_mode_19_description'}]
        sets, out, into = rules_edits(target, mode['rules'], CTB_RULES)
        edits['set'] += sets
        edits['remove_item'] += out
        edits['append_item'] += into
        rows.append((ids.of(key, CTB_MODE, f'catch_battery/{name}'), f'catch_battery/{name}', project))
    dictionary_rows(edits, anchor, rows)
    hunted_maps = sum(1 for p in placed if p[2].startswith('Artifact Hunt'))
    edits['_about'] = (
        f'Catch the Artifact (mode 19, docs/notes/catch-the-battery.md; Catch the Battery until revision 81) on '
        f'every Free for All map, {len(rows)} maps in their weathers: each a copy of the map\'s Free for All config '
        'under gameplay/game_modes/catch_battery/, playing its Free for All project unchanged (mode 19, ui.icon '
        f'{CTB_ICON}, st_mode_19_name and st_mode_19_description, the rule\'s parameters '
        + ', '.join(f'{key} {value}' for key, value in CTB_PARAMETERS.items())
        + f' in place of kills_to_win, no srp_twists_only, rules {CTB_RULES} with the rule\'s class 482), '
        f'maps_dict {spans(r[0] for r in rows)}. mode.catch_battery.item is Artifact Hunt\'s artefact (its model, '
        'idle particle, carrier glow, use radius and drop lift: the pack artefact-hunt\'s); '
        'mode.catch_battery.spawners[] {position} where it lies: on the '
        f'{hunted_maps} maps with Artifact Hunt its spawn points, on the other {len(placed) - hunted_maps} places '
        f'by Free for All\'s points; never the battery search spawners; each proven to be taken there '
        '(scripts/mode-maps/pickup.py). Free for All\'s own configs and projects untouched. Generated by '
        'scripts/mode-maps/make.py --catch-battery, after every list that makes or edits a Free for All or an '
        'Artifact Hunt config (its rows after the dictionary\'s last).')
    return edits, rows, placed, said


# ---- Faction Wars -------------------------------------------------------------------------

def faction_wars_edits(base, dictionary, ids):
    """Keep Blackout's rules, timings, loading icon and project for each map and weather."""
    source = MODES_DIR + 'blackout/'
    target = MODES_DIR + 'faction_wars/'
    rows = []
    for entry in dictionary:
        cfg = entry['cfg_mode_name']
        if not cfg.startswith('blackout/'):
            continue
        mode = load(base, MODES_DIR + cfg)['mode']
        if mode['mode'] != 2 or mode['srp_variant'] != 'blackout':
            sys.exit(f'{cfg}: expected Blackout')
        making = mode['match_making_params']
        rows.append(((making['map_id'], making['map_weather_id']), cfg.split('/', 1)[1]))
    if not rows or len(set(key for key, _ in rows)) != len(rows):
        sys.exit('Expected one Blackout config per map and weather')
    edits = {'_about': 'Protective device: Faction Wars. Generated by scripts/mode-maps/make.py --faction-wars.',
             'copy': [], 'replace_string': [], 'append_entry': []}
    for key, name in sorted(rows, key=lambda row: order(row[0])):
        cfg = 'faction_wars/' + name
        edits['copy'].append({'files': source + name, 'from': source, 'to': target})
        edits['append_entry'].append({'file': 'gameplay/db_static_dictionaries', 'list': 'maps_dict',
                                      'unique_key': 'id', 'value': {'cfg_mode_name': cfg, 'id': ids.of(key, FW_MODE, cfg)}})
    for old, new in [('blackout', 'faction_wars'), ('st_srp_mode_blackout', 'st_srp_mode_faction_wars'),
                     ('st_mode_02_description', 'st_srp_faction_wars_description')]:
        edits['replace_string'].append({'files': target + '*', 'from': old, 'to': new})
    return edits


# ---- Arms Race ----------------------------------------------------------------------------

def arms_race_edits(free, anchor, ids):
    """Arms Race on every Free for All map: a copy of its config under game_modes/arms_race/, mode 20, its
    icon and names, the gather cook's batteries in place of the kill target, the rule classes AR_RULES."""
    edits = {'_about': '', 'copy': [], 'set': [], 'remove_key': [], 'add_value': [], 'replace_string': [],
             'remove_item': [], 'append_item': [], 'add_entry': []}
    rows = []
    for key in sorted(free, key=order):
        cfg, mode = free[key]
        name = cfg.rsplit('/', 1)[-1]
        target = f'{MODES_DIR}arms_race/{name}'
        parameters, ui = mode['parameters'], mode['ui']
        if (ui.get('icon') != 5 or ui.get('mode_name') != 'st_mode_08_name' or 'kills_to_win' not in parameters
                or set(parameters) & set(AR_PARAMETERS)):
            sys.exit(f'{cfg}: not the Free for All config this list copies (icon 5, its names, kills_to_win, '
                     'no victory_items_count)')
        edits['copy'].append({'files': MODES_DIR + cfg, 'from': MODES_DIR + cfg.rsplit(name, 1)[0],
                              'to': f'{MODES_DIR}arms_race/'})
        edits['set'] += [{'file': target, 'path': 'mode/mode', 'from': FFA, 'to': AR_MODE},
                         {'file': target, 'path': 'mode/ui/icon', 'from': 5, 'to': AR_ICON}]
        gone = ['mode/parameters/kills_to_win'] + (['mode/srp_twists_only'] if 'srp_twists_only' in mode else [])
        edits['remove_key'].append({'files': target, 'keys': gone})
        edits['add_value'] += [{'files': [target], 'table': 'mode/parameters', 'key': key, 'value': value}
                               for key, value in AR_PARAMETERS.items()]
        edits['replace_string'] += [{'files': target, 'from': 'st_mode_08_name', 'to': 'st_mode_20_name'},
                                    {'files': target, 'from': 'st_mode_08_description', 'to': 'st_mode_20_description'}]
        sets, out, into = rules_edits(target, mode['rules'], AR_RULES)
        edits['set'] += sets
        edits['remove_item'] += out
        edits['append_item'] += into
        rows.append((ids.of(key, AR_MODE, f'arms_race/{name}'), f'arms_race/{name}', mode['match_making_params']['map_name']))
    dictionary_rows(edits, anchor, rows)
    edits['_about'] = (
        f'Arms Race (mode 20, docs/notes/arms-race.md) on every Free for All map, {len(rows)} maps in their '
        'weathers: each a copy of the map\'s Free for All config under gameplay/game_modes/arms_race/, playing '
        f'its Free for All project unchanged (mode 20, ui.icon {AR_ICON}, st_mode_20_name and st_mode_20_description, '
        + ', '.join(f'{key} {value}' for key, value in AR_PARAMETERS.items())
        + f' (one battery a place) in place of kills_to_win, no srp_twists_only, rules {AR_RULES}: Catch the '
        f'Artifact\'s class 482, which the exe hands to Arms Race by the options\' entry 11), maps_dict '
        f'{spans(r[0] for r in rows)}. Free for All\'s own configs and projects untouched. Generated by '
        'scripts/mode-maps/make.py --arms-race, after every list that makes or edits a Free for All config '
        '(its rows after the dictionary\'s last).')
    return edits, rows


# ---- Artifact Hunt -------------------------------------------------------------------------

def stock_hunt(team, source):
    """(project, mode) of the stock level's Artifact Hunt (artefact-hunt-1's) in the weather of the ported
    map's project `source` (PORTED), or None."""
    match = PORTED.match(source)
    if not match:
        return None
    project = f"{match[1]}/{source.split('/')[1].rsplit('_', 1)[0]}_ah"
    found = [modes[AH_MODE][2] for modes in team.values()
             if AH_MODE in modes and modes[AH_MODE][2]['match_making_params']['map_name'] == project]
    return (project, found[0]) if found else None


def models(project):
    """{a render visual's model name (its last part): its places}."""
    out = {}
    for entry in project['render_visuals']:
        name = (entry.get('visual_name') or entry['lib_name']).removeprefix('resources/models/').split('.model')[0]
        out.setdefault(name.rsplit('/', 1)[-1], []).append(entry['position'])
    return out


def frame_offset(stock, ported):
    """Where the stock map's frame lies in the ported map's: the offset (x, y, z) most of the stock map's
    models stand at in the ported map under the same name (Mamayev Kurgan v0.21 is the stock one 7.277 m
    lower, the others are in the same frame: a mean offset under half a cell is none), or None
    when fewer than FRAME_SHARE of them agree (not the same map)."""
    theirs, ours = models(stock), models(ported)
    votes = {}
    for name, places in theirs.items():
        for p in places:
            for q in ours.get(name, []):
                cell = tuple(round((q[i] - p[i]) / FRAME_CELL) for i in range(3))
                votes.setdefault(cell, []).append([q[i] - p[i] for i in range(3)])
    if not votes:
        return None
    agree = max(votes.values(), key=len)
    if len(agree) < FRAME_SHARE * sum(len(places) for places in theirs.values()):
        return None
    mean = [sum(d[i] for d in agree) / len(agree) for i in range(3)]
    return tuple(round(v, 3) if abs(v) >= FRAME_CELL / 2 else 0.0 for v in mean)


def base_at(team, foot, rotation, box):
    """A team's base: the stock maps' box (the owner, 2026-11-23: "you should use exactly the same prop
    for storing artifact"), its foot at `foot`, turned `rotation`; its use shape the box itself, as large
    as make_pack's fit report takes it (BOX_HALF, BOX_HEIGHT)."""
    visual, solids = box
    place = {'position': foot, 'rotation': rotation, 'scale': (1.0, 1.0, 1.0)}
    axes = research.rotation(rotation)
    centre = tuple(ah.f32(v) for v in (foot[0], foot[1] + ah.BOX_HEIGHT / 2, foot[2]))
    return {'team': team, 'position': centre, 'model': {'model_name': ah.BOX, **place},
            'props': [dict(visual, **place)], 'solids': [dict(solid, **place) for solid in solids],
            'shapes': [{'type': 1, 'position': centre, 'axis_x': tuple(ah.f32(v) for v in axes[0]),
                        'axis_y': tuple(ah.f32(v) for v in axes[1]), 'axis_z': tuple(ah.f32(v) for v in axes[2]),
                        'half': tuple(ah.f32(v) for v in (ah.BOX_HALF[0], ah.BOX_HEIGHT / 2, ah.BOX_HALF[1]))}]}


def box_place(world, at, rotation, where, said):
    """A box's foot on the ported map: on the highest floor under it (make_pack's fit rule), or, where
    the box does not fit there (box_fit: a wall through it, no floor), at the nearest place it fits
    within 10 m, said."""
    def snapped(point):
        top = ah.foot_floor(world, point, rotation)
        return point if top is None else (point[0], ah.f32(top), point[2])
    foot = snapped(at)
    wrong = ah.box_fit(world, foot, rotation)
    if wrong is None:
        return foot
    near = world.place(foot, reach=10.0, clear=0.7, low=0.75, high=1.0, flat=0.6)
    moved = near and snapped(tuple(ah.f32(v) for v in near[1]))
    if not moved or ah.box_fit(world, moved, rotation):
        sys.exit(f'{where}: the base at {ah.spot(at)}: {wrong}; no place within 10 m fits the box')
    said.append(f'{where}: the base at {ah.spot(at)}: {wrong}; at the nearest place it fits, {ah.spot(moved)}, '
                f'{math.dist(at, moved):.2f} m away')
    return moved


def original_data(stock, stock_project, offset, world, box, tdm, where, said):
    """The artefact's spawn points and the two bases of the stock level's Artifact Hunt (artefact-hunt-1:
    0.46c2's, and 0.69d's the same) on the ported map, moved by `offset` (frame_offset), each checked on
    the ported map's floors (floors.py): a base's box as box_place puts it, a spawn point that does not
    fit (lying_fit, in a box) at the fit report's nearest fitting place (make_pack's proposal)."""
    hunt = stock['artefact_hunt']
    boxes = [e for e in stock_project['render_visuals'] if e.get('visual_name') == ah.BOX]
    bases = []
    for base in hunt['bases']:
        entry = min(boxes, key=lambda e: math.dist(e['position'], base['position']))
        if math.dist(entry['position'], base['position']) > 3:
            sys.exit(f"{where}: the stock project has no box within 3 m of team {base['team']}'s base")
        rotation = tuple(entry['rotation'])
        at = tuple(ah.f32(entry['position'][i] + offset[i]) for i in range(3))
        bases.append(base_at(base['team'], box_place(world, at, rotation, where, said), rotation, box))
    check_sides(bases, tdm, where)
    boxed = [{'team': b['team'], 'box': {'position': b['model']['position'], 'rotation': b['model']['rotation']}}
             for b in bases]
    spawners = []
    for index, spawner in enumerate(hunt['spawners']):
        at = tuple(ah.f32(spawner['position'][i] + offset[i]) for i in range(3))
        team = ah.in_box(at, boxed, 0.0, 0.0, -0.05)
        wrong = f"in team {team}'s box" if team is not None else ah.lying_fit(world, at)
        if wrong:
            text, place = ah.proposal(world, 'spawner', at)
            if place is None:
                sys.exit(f'{where}: artefact spawn point {index} at {ah.spot(at)}: {wrong}; {text}')
            said.append(f'{where}: artefact spawn point {index} at {ah.spot(at)}: {wrong}; at the {text}')
            at = tuple(ah.f32(v) for v in place)
        spawners.append({'position': at, 'rotation': tuple(spawner['rotation'])})
    return {'spawners': spawners, 'bases': bases}


def check_sides(bases, tdm, where):
    """The project's spawns are Team Deathmatch's: each team's base on its own side of them."""
    sides = []
    for team in (0, 1):
        points = [p['position'] for p in tdm['server_objects']['respawn_points'] if p['team'] == team]
        sides.append([sum(p[i] for p in points) / len(points) for i in range(3)])
    if [b['team'] for b in bases] != [0, 1] or math.dist(bases[0]['position'], bases[1]['position']) < 1:
        sys.exit(f'{where}: not two bases, one a team, a metre apart')
    for base in bases:
        own, other = (math.dist(base['position'], sides[t]) for t in (base['team'], 1 - base['team']))
        if own >= other:
            sys.exit(f"{where}: team {base['team']}'s base is nearer the other team's spawns")


def stock_box(base):
    """The artefact's box as the stock maps' Artifact Hunt projects have it (artefact-hunt-1): its render
    visual and its collision objects, of level_01's day project."""
    project = load(base, project_file('level_01/day_ah'))
    visual = next(e for e in project['render_visuals'] if e.get('visual_name') == ah.BOX)
    solids = [e for e in project['collision_objects'] if e['lib_name'].startswith(f'resources/models/{ah.BOX}.model/')
              and math.dist(e['position'], visual['position']) < 1e-3]
    if len(solids) != 2:
        sys.exit(f'level_01/day_ah: the box {ah.BOX} without its two collision objects')
    return visual, solids


def under_boxes(data, spawns):
    """The Team Deathmatch respawn points a base's box stands on (within a body's radius of its
    footprint, up to its top): a body spawned there would be in the box (Rudnya v0.69's point 387 is
    where its Batteries container stands). Their full names."""
    out = []
    for point in spawns:
        for base in data['bases']:
            at, axes = base['model']['position'], research.rotation(base['model']['rotation'])
            offset = [point['position'][i] - at[i] for i in range(3)]
            u, w = (sum(offset[i] * axes[k][i] for i in range(3)) for k in (0, 2))
            if (abs(u) < ah.BOX_HALF[0] + ah.floors.RADIUS and abs(w) < ah.BOX_HALF[1] + ah.floors.RADIUS
                    and -1.0 < offset[1] < ah.BOX_HEIGHT):
                out.append(point['full_name'])
    return out


def like_of(entries, entry, keys, where):
    """An entry of the project to make a new one like, no other the same in `keys`, and the values
    to set: one with `entry`'s keys, else (the ports' render visuals have no `visual_name`, the game
    draws `lib_name`) one with them but a `visual_name` that is `entry`'s `lib_name`."""
    values = {k: (ah.vector(v) if isinstance(v, tuple) else v) for k, v in entry.items()}
    same = [e for e in entries if set(e) == set(entry)]
    if not same and entry.get('visual_name') == entry.get('lib_name'):
        same = [e for e in entries if set(e) == set(entry) - {'visual_name'}]
        values.pop('visual_name')
    keys = tuple(k for k in keys if k in values)
    return ah.unique(same, keys, where), values


def hunt_project_edits(edits, source, target, tdm, data, where):
    file = project_file(target)
    edits['copy'].append({'files': project_file(source), 'from': f'projects/{source}/', 'to': f'projects/{target}/'})
    name = 'visual_name' if all('visual_name' in e for e in tdm['render_visuals']) else 'lib_name'
    last_visual, _ = ah.last(tdm['render_visuals'], (name, 'position', 'rotation', 'scale'), where)
    last_solid, _ = ah.last(tdm['collision_objects'], ('lib_name', 'position', 'rotation', 'cgroup', 'cmask'), where)
    appended = {}

    def append(section, entry):
        # A project whose every entry carries keys the new one has not (0.11e's own projects, pack
        # v011e-radar-weather: each render visual its `sectors`) has no entry to make it like: the
        # new one is appended as it is, without the portal sectors a copy of another would bind it to.
        values = {k: (ah.vector(v) if isinstance(v, tuple) else v) for k, v in entry.items()}
        count = len(tdm[section]) + sum(1 for e in edits['add_entry'] if e['files'] == file and e['list'] == section)
        edits.setdefault('append_entry', []).append({'file': file, 'list': section, 'expected_count': count
                                                     + appended.get(section, 0), 'unique_key': None,
                                                     'vectors': True, 'value': values})
        appended[section] = appended.get(section, 0) + 1

    def keyed(entries, entry):
        return any(set(e) == set(entry) or (entry.get('visual_name') == entry.get('lib_name')
                                            and set(e) == set(entry) - {'visual_name'}) for e in entries)

    for base in data['bases']:
        for entry in base['props']:
            if not keyed(tdm['render_visuals'], entry):
                append('render_visuals', entry)
                continue
            like, values = like_of(tdm['render_visuals'], entry, ('visual_name', 'lib_name', 'position'), where)
            edits['add_entry'].append({'files': file, 'list': 'render_visuals', 'after': last_visual,
                                       'expected_files': 1, 'like': like, 'values': values})
        for entry in base['solids']:
            solids = [e for e in tdm['collision_objects'] if '#' not in e['lib_name']]
            if not keyed(solids, entry):
                append('collision_objects', entry)
                continue
            like, values = like_of(solids, entry, ('lib_name', 'position', 'cgroup', 'cmask'), where)
            edits['add_entry'].append({'files': file, 'list': 'collision_objects', 'after': last_solid,
                                       'expected_files': 1, 'like': like, 'values': values})


def hunt_config(template, tdm, name, project, data):
    config = copy.deepcopy(template)
    mode = config['mode']
    mode['name'] = name
    mode['ui'].update({key: tdm['ui'][key] for key in ('loading_music', 'loading_screen_id', 'map_name')})
    mode['match_making_params'].update({key: tdm['match_making_params'][key] for key in ('map_weather_id', 'map_id')})
    mode['match_making_params']['map_name'] = project
    mode['artefact_hunt']['spawners'] = [dict(s) for s in data['spawners']]
    mode['artefact_hunt']['bases'] = [{'team': b['team'], 'position': b['position'], 'shapes': b['shapes']}
                                      for b in data['bases']]
    return config


def hunt(base, team, anchor, ids, mapdata):
    edits = {'_about': '', 'copy': [], 'add_entry': [], 'remove_entry': [], 'replace_string': [], 'add_value': []}
    template = load(base, MODES_DIR + AH_TEMPLATE)
    files, rows, moved, said = {}, [], [], []
    box = stock_box(base)
    for key in sorted(team, key=order):
        modes = team[key]
        _, tdm_cfg, tdm = modes[TDM]
        source = tdm['match_making_params']['map_name']
        if not source.endswith('_4'):
            sys.exit(f'{tdm_cfg}: its project {source} is no <weather>_4')
        target = source[:-2] + '_ah'
        name = tdm_cfg.rsplit('/', 1)[-1][:-len('_4.options')] + '_ah'
        old = None
        if AH_MODE in modes:
            old_id, old_cfg, old_mode = modes[AH_MODE]
            if old_mode['match_making_params']['map_name'] == target:
                continue
            # A map whose Team Deathmatch project changed since its Artifact Hunt was made (London,
            # now v0.32's): its id plays a new config on the new project.
            old = (old_id, old_cfg)
            name = target.replace('/', '_')
        tdm_project = load(base, project_file(source))
        stock = stock_hunt(team, source)
        offset = stock and frame_offset(load(base, project_file(stock[0])), tdm_project)
        if not offset:
            said.append(f'{tdm_cfg}: no stock level\'s Artifact Hunt in its frame, no Artifact Hunt')
            continue
        path = mapdata / (source.replace('/', '_') + '.mapdata')
        if not path.exists():
            sys.exit(f'--mapdata: no {path.name} (mapdata-dump --project {source})')
        floors = ah.floors.load(path)
        hunt_data = stock[1]['artefact_hunt']
        world = ah.floors.World(floors, [tuple(p['position'][i] + offset[i] for i in range(3))
                                         for p in hunt_data['spawners'] + hunt_data['bases']]
                                + [s[0] for s in floors['spawns']])
        data = original_data(stock[1], load(base, project_file(stock[0])), offset, world, box, tdm_project, target, said)
        boxed = under_boxes(data, tdm_project['server_objects']['respawn_points'])
        for full_name in boxed:
            edits['remove_entry'].append({'file': project_file(target), 'list': 'server_objects/respawn_points',
                                          'where': {'full_name': full_name}})
            said.append(f'{target}: the respawn point {full_name} is under a base\'s box: taken out')
        config = hunt_config(template, tdm, name, target, data)
        research.check_config_types(config, template, target)
        files[f'{MODES_DIR}artefact_hunt/{name}.options'] = bcw.dump(config)
        hunt_project_edits(edits, source, target, tdm_project, data, target)
        cfg = f'artefact_hunt/{name}.options'
        if 'srp_build' in tdm:
            # The map's build as its Team Deathmatch config says it (modes.tsv's `build`): a ported
            # prefix no build of srp's is named by (v032a, v044a: the Londons) needs it, else the
            # server refuses the game data (survarium maps::Build::of).
            edits['add_value'].append({'files': [MODES_DIR + cfg], 'table': 'mode', 'key': 'srp_build',
                                       'value': tdm['srp_build']})
        if old:
            edits['replace_string'].append({'files': 'gameplay/db_static_dictionaries', 'from': old[1], 'to': cfg})
            moved.append((old[0], cfg, target))
        else:
            rows.append((ids.of(key, AH_MODE, cfg), cfg, target))
        said.append(f'{(old or rows[-1])[0]} {name}: project {target} of {source}, the points of {stock[0]}'
                    + (f' moved by {offset}' if any(offset) else '') + (f' (was {old[1]})' if old else '') + ': '
                    f"{len(data['spawners'])} artefact spawn points; bases "
                    + '; '.join(f"team {b['team']} {ah.spot(b['model']['position'])}" for b in data['bases']))
    dictionary_rows(edits, anchor, rows)
    edits['_about'] = (
        f'Artifact Hunt (mode 13, docs/notes/artefact_hunt.md, "Maps") on the {len(rows)} team maps artefact-hunt-1 '
        'has not, each a version of a stock level (its project vNNNx_level_MM): the artefact\'s spawn points and '
        'the two bases of that level\'s Artifact Hunt (artefact-hunt-1\'s, 0.46c2\'s; 0.69d has the same), in the '
        'map\'s frame, each checked on its floors: projects/<level>/<weather>_ah/, a copy of the map\'s Team '
        'Deathmatch project with the two bases\' box (its model, collision and walker collision); '
        f'maps_dict {spans(r[0] for r in rows)} for the configs of the pack {PACK_ID}'
        + (f'; and the same for the maps whose Team Deathmatch project is no longer the one artefact-hunt-1 copied '
           f'(London, v0.32\'s now): their ids ' + ', '.join(str(m[0]) for m in moved) + ' play the pack\'s configs '
           'of the new projects' if moved else '')
        + '; a config of a map whose Team Deathmatch config names its build (srp_build: the Londons, v032 and '
        'v042) names it too'
        + f'. Generated by scripts/mode-maps/make.py, after {FT_EDITS} (its rows after that list\'s last).')
    return edits, files, rows, moved, said


def dump_edits(edits, path):
    path.write_text(json.dumps(edits, ensure_ascii=False, separators=(',', ':')).replace('},{', '},\n{') + '\n',
                    encoding='utf-8')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--base', type=Path, required=True)
    parser.add_argument('--write', type=Path)
    parser.add_argument('--pack', type=Path)
    parser.add_argument('--mapdata', type=Path)
    parser.add_argument('--catch-battery', action='store_true')
    parser.add_argument('--arms-race', action='store_true')
    parser.add_argument('--faction-wars', action='store_true')
    args = parser.parse_args()
    if args.faction_wars:
        dictionary = load(args.base, 'gameplay/db_static_dictionaries')['maps_dict']
        taken = {entry['id'] for entry in dictionary}
        other = {row[3] for row in Ids(set()).rows if row[2] != FW_MODE}
        ids = Ids((taken | listed_ids()) - other)
        edits = faction_wars_edits(args.base, dictionary, ids)
        print(f"Faction Wars on {len(edits['copy'])} maps")
        if args.write:
            ids.write()
            dump_edits(edits, args.write / FW_EDITS)
        return
    if args.arms_race:
        dictionary = load(args.base, 'gameplay/db_static_dictionaries')['maps_dict']
        taken = {entry['id'] for entry in dictionary}
        # Its base has the other lists of ids.tsv applied: their rows are in it.
        ids = Ids((taken | listed_ids()) - {row[3] for row in Ids(set()).rows if row[2] != AR_MODE})
        race, rows = arms_race_edits(free_for_alls(args.base, dictionary), dictionary[-1]['id'], ids)
        new = [row[0] for row in rows]
        if taken & set(new) or len(set(new)) != len(new):
            sys.exit(f'maps_dict ids taken or twice: {sorted(taken & set(new))}')
        print(f'Arms Race {len(rows)} maps:')
        print('\n'.join(f'  {map_id} {cfg} ({project})' for map_id, cfg, project in rows))
        if args.write:
            ids.write()
            dump_edits(race, args.write / AR_EDITS)
        return
    dictionary, team = team_maps(args.base)
    taken = {entry['id'] for entry in dictionary}
    last = dictionary[-1]['id']
    if args.catch_battery:
        if args.mapdata is None:
            sys.exit('--mapdata: needed for the proof of the artefact places')
        # Its base has Freeze Tag's and Artifact Hunt's lists applied: their rows of ids.tsv are in it.
        ids = Ids((taken | listed_ids()) - {row[3] for row in Ids(set()).rows if row[2] != CTB_MODE})
        template = load(args.base, MODES_DIR + AH_TEMPLATE)['mode']['artefact_hunt']['item']
        item = {key: template[key] for key in CTB_ITEM}
        ctb, ctb_rows, placed, said = catch_artifact_edits(args.base, free_for_alls(args.base, dictionary),
                                                           hunts(team), item, last, ids, args.mapdata)
        new = [row[0] for row in ctb_rows]
        if taken & set(new) or len(set(new)) != len(new):
            sys.exit(f'maps_dict ids taken or twice: {sorted(taken & set(new))}')
        print(f'Catch the Artifact {len(ctb_rows)} maps:')
        print('\n'.join(f'  {map_id} {cfg} ({project})' for map_id, cfg, project in ctb_rows))
        print('places (map, project, source, places, Artifact Hunt points refused by the proof):')
        print('\n'.join(f'  {name}: {count} of {source} on {project}, {refused} refused'
                        for name, project, source, count, refused in placed))
        print('\n'.join('  ' + line for line in said))
        if args.write:
            ids.write()
            dump_edits(ctb, args.write / CTB_EDITS)
        return
    if args.mapdata is None:
        sys.exit('--mapdata: needed for Artifact Hunt')
    ids = Ids(taken | listed_ids())
    ft, ft_rows = freeze_edits(team, last, ids)
    ah_edits, files, ah_rows, ah_moved, said = hunt(args.base, team, ft_rows[-1][0] if ft_rows else last, ids,
                                                       args.mapdata)
    new = [row[0] for row in ft_rows + ah_rows]
    if taken & set(new) or len(set(new)) != len(new):
        sys.exit(f'maps_dict ids taken or twice: {sorted(taken & set(new))}, {len(new) - len(set(new))} twice')
    print(f'{len(team)} team maps; Freeze Tag {len(ft_rows)} new:')
    print('\n'.join(f'  {map_id} {cfg} ({project})' for map_id, cfg, project in ft_rows))
    print(f'Artifact Hunt {len(ah_rows)} new, {len(ah_moved)} moved to a new project:')
    print('\n'.join('  ' + line for line in said))
    print(f'ids.tsv: {len(ids.new)} new: ' + ', '.join(f'{row[3]} {row[4]}' for row in ids.new))
    if args.write:
        ids.write()
        dump_edits(ft, args.write / FT_EDITS)
        dump_edits(ah_edits, args.write / AH_EDITS)
    if args.pack:
        if args.pack.exists():
            sys.exit(f'{args.pack}: already there')
        pack = {
            'format_version': 1, 'id': PACK_ID, 'version': VERSION, 'target_build': '0.26g',
            'description': f'Artifact Hunt (mode 13) on the {len(ah_rows)} team maps 0.46c2 did not have it on '
                           f'(maps {spans(r[0] for r in ah_rows)})'
                           + (f' and on the new projects of maps ' + ', '.join(str(m[0]) for m in ah_moved)
                              + ' (their Team Deathmatch project changed)' if ah_moved else '')
                           + ', each a version of a stock level, with that level\'s spawn points and bases (artefact-hunt-1\'s, '
                           f'0.46c2\'s) in its frame: their configs (maps_dict rows and projects: {AH_EDITS})',
            'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
            'notes': ['made by srp-026g/scripts/mode-maps/make.py from a build of the manifest before it'] + said,
        }
        for path, data in files.items():
            target = args.pack / 'files' / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        (args.pack / 'pack.json').write_text(json.dumps(pack, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
        pack_manifest.seal(args.pack)
        digest = hashlib.sha256((args.pack / 'pack.json').read_bytes()).hexdigest()
        print(f'manifest row:\npack\t{PACK_ID}@{VERSION}\t{digest}\t{pack["description"]}')


if __name__ == '__main__':
    main()
