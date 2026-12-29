"""What must hold of the files a release makes, with players' files under them: release/build.py runs
every check of `CHECKS` before it packs anything. What players have already passed them when it was
released, so each looks at what this release makes (`data.made`) and reads the rest only where a made
file goes together with it. A check prints one line, or raises Problem after a line a fault."""
from collections import defaultdict
import importlib.util
import json
import math
import multiprocessing
import os
from pathlib import Path
import struct
import sys

import content_type_check as types
from players_data import Problem, content_edit, edits_dir

ROOT = Path(__file__).resolve().parent.parent
SCRIPTS = ROOT / 'srp-026g' / 'scripts'
SIMULATION_CHANGES = 'srp-026g/crates/session/src/v026g/simulation_changes.tsv'
WORKERS = min(8, os.cpu_count() or 1)

# A new key whose type players' configs do not have at its place, or a number that turns between int
# and float where they never mix them, each with the proof that its reader takes it:
# {(file, structural path) or (file, own path, type name): reason}, {(file, own path): reason}.
TYPE_ALLOWLIST = {}
TYPE_CHANGES = {}


def script(name, path):
    """A module of srp-026g/scripts by its file."""
    spec = importlib.util.spec_from_file_location(name, str(path))
    module = sys.modules[name] = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def stop(word, faults, what):
    if faults:
        print()
        for fault in faults:
            print(f'{word}: {fault}')
        raise Problem(f'{len(faults)} {what}: nothing is built')


def is_project(path):
    return path.startswith('projects/') and path.endswith('/client_project')


def config_types(files):
    """{structural path: its types} of some of players' configs (a worker of value_types)."""
    return types.checked_corpus(content_edit().walk, {path: file.read_bytes() for path, file in files})[0]


def file_types(job):
    """A made file's type faults (a worker of value_types)."""
    path, new, old, corpus, keys = job
    return types.checked_file(content_edit().walk, old, new, path, corpus, TYPE_ALLOWLIST, keys, TYPE_CHANGES)


def value_types(data, tree, rows):
    """A key players' version of a config has keeps its value's type, a new key has a type players'
    configs of its kind have at that place, and every config reads (content_type_check.py). Research's
    first pack (#297) wrote vectors as tables, which the game reads raw: scrambled levels."""
    made = sorted(path for path in data.made if types.is_config_path(path) or path.startswith('gameplay/'))
    if not made:
        return
    keys = types.list_keys(json.loads((edits_dir(tree) / name).read_text(encoding='utf-8'))
                           for kind, name, *_ in rows if kind == 'edit' and name.endswith('.json'))
    kinds = tuple({'/client_project'} & {'/' + path.rsplit('/', 1)[-1] for path in made}) + \
        tuple(suffix for suffix in types.CONFIG_SUFFIXES if suffix != '/client_project'
              and any(path.endswith(suffix) for path in made))
    known = sorted(path for path in data.live if path.endswith(kinds))
    folder = data.work / 'types'
    data.extract(known, folder)
    parts = [[(path, folder / path) for path in known[n::WORKERS * 4]] for n in range(WORKERS * 4)]
    corpus = {}
    with multiprocessing.get_context('fork').Pool(WORKERS) as pool:
        for part in pool.imap_unordered(config_types, parts):
            for path, found in part.items():
                corpus.setdefault(path, set()).update(found)
        before = data.players([path for path in made if path in data.live])
        faults = [fault for each in pool.imap(file_types, ((path, data.bytes(path), before.get(path), corpus, keys.get(path))
                                                           for path in made), chunksize=1)
                  for fault in [each['made'], *each['types']] if fault]
    stop('TYPE', faults, 'value(s) of a type their reader may not take (content_checks.py TYPE_ALLOWLIST: a new one, with the proof)')
    print(f'value types: {len(made)} configs keep the type of every key players have')


def modifiers(buf):
    """{a modification's id: its modifiers}: a value that is a table reads as "(a table)" in stats_moved."""
    ce = content_edit()
    return {ce.cell_text(buf, ce.find(buf, 'id', entry)): ce.walk(buf, ce.find(buf, 'modifiers', entry))
            for entry in ce.children(buf, ce.find(buf, 'modifications'))}


TABLE = {}      # one table's rows and configs, for stats' workers: a category holds functions, which no pipe carries


def row_faults(row):
    """(the faults, the match values that move) of the configs of one row of TABLE."""
    ce, category, columns, places = content_edit(), TABLE['category'], TABLE['columns'], TABLE['targets'][row]
    faults = ce.stats_problems(category, columns, {row: TABLE['cells'][row]}, {row: places}, TABLE['new'],
                               TABLE['name']) if row in TABLE['cells'] else []
    if '#' in str(category['configs']):             # entries of one config: stats asks for all of them at once
        return faults, []
    old, new = ({path: TABLE[of][path] for path, _ in places if path in TABLE[of] and path in TABLE['made']}
                for of in ('old', 'new'))
    return faults, ce.stats_moved(category, columns, old, new)


def stats(data, tree, rows):
    """Each made config a table of content_edit.STATS describes is its row and its card says its numbers;
    a value a match computes with needs the `next` row of SIMULATION_CHANGES, for replays."""
    ce = content_edit()
    faults, moved = [], []
    for name, category in ce.STATS.items():
        known = ce.stats_paths(category, data)
        made = {path for path in known if path in data.made}
        if not made:
            continue
        table = edits_dir(tree) / f'{name}.tsv'
        _, columns, cells = ce.read_stats(str(table)) if table.is_file() else (None, category.get('columns', {}), {})
        inside = '#' in str(category['configs'])
        new = {path: bytearray(data.bytes(path)) for path in made}
        old = {path: bytearray(b) for path, b in data.players(sorted(made & data.live.keys())).items()}
        targets, had = (ce.stats_targets(category, of) for of in ((new, old) if inside else (dict.fromkeys(known), old)))
        if not inside:                          # a row's other files say which of its columns they have
            targets = {row: places for row, places in targets.items() if any(path in made for path, _ in places)}
            rest = {path for places in targets.values() for path, _ in places} - made
            new |= {path: bytearray(b) for path, b in data.players(sorted(rest)).items()}
        if table.is_file():
            faults += [f'{ce.stats_label(category, row)}: no row in {table.name}'
                       for row in targets if row not in cells and row not in had]
        TABLE.update(name=table.name, category=category, columns=columns, cells=cells, targets=targets, old=old, new=new, made=made)
        with multiprocessing.get_context('fork').Pool(WORKERS) as pool:
            for found, changed in pool.imap(row_faults, list(targets), chunksize=1 + len(targets) // 200):
                faults += found
                moved += changed
        if inside:
            moved += ce.stats_moved(category, columns, old, new)
        if category.get('cards'):
            faults += [f'{path}: card line {prop} ' + ('missing' if text is None else f'says {text!r}')
                       + (', its config has no such key' if want is None else f', its config {want!r}')
                       for path in sorted(made)
                       for prop, text, want in ce.card_differences(new[path], category['cards'], category.get('card_order'))]
        if name == 'modifications' and ce.MODIFICATIONS in old:
            was, now = modifiers(old[ce.MODIFICATIONS]), modifiers(new[ce.MODIFICATIONS])
            moved += [f'modification {row} modifiers' for row in sorted(was.keys() & now.keys()) if was[row] != now[row]]
        print(f'{name}: {len(made)} made config(s) as their table and cards say')
    stop('STATS', faults, 'config(s) that are not their table or card')
    for line in moved:
        print(f'  match value: {line}')
    changes = Path(tree) / SIMULATION_CHANGES
    if moved and not any(line.startswith('next\t') for line in changes.read_text(encoding='utf-8').splitlines()):
        raise Problem(f'{len(moved)} value(s) a match computes with change, and {SIMULATION_CHANGES} has no `next` row')


def lamps(data, *_):
    """A made project's breakable-lamp bindings name its own objects (make_edits.py check_built)."""
    made = sorted(filter(is_project, data.made))
    if made:
        lamp = script('lamp_edits', SCRIPTS / 'breakable-lamps' / 'make_edits.py')
        stop('LAMPS', [fault for path in made for fault in lamp.check_built(path, bytearray(data.bytes(path)))],
             'lamp binding(s) that name no object of their map')
        print(f'lamps: every binding of {len(made)} projects names its own model or light')


KEEPER_EDIT = 'artefact-keeper-1.json'
KEEPER_POOL = 'srp/artefact_keeper/pool'


def keeper(data, tree, _):
    """Every map project has the whole hidden pool of the Keeper of the Artifacts, as KEEPER_EDIT's: a map
    without it gives Keepers nothing. All of them, also those this release leaves alone: the pool has grown
    before, and a list that names maps forgets the copies of them."""
    maps = sorted(path for path in filter(is_project, data) if not path.startswith('projects/lobby_scene/'))
    edits = edits_dir(tree) / KEEPER_EDIT
    if maps and edits.is_file():
        listed = json.loads(edits.read_text(encoding='utf-8'))['append_entry'][0]['value']['artefacts']
        want = [(a['dict_id'], a['count']) for a in listed]
        pools = {path: keeper_pool(buf) for at in range(0, len(maps), 32) for path, buf in data.read(maps[at:at + 32]).items()}
        stop('KEEPER', [f'{path}: ' + (f'no {KEEPER_POOL}' if pool is None else f'a pool of {pool}, not {want}')
                        for path, pool in pools.items() if pool != want],
             'map project(s) without the whole Keeper pool (scripts/artefact-keeper/make_edit.py makes the list)')
        print(f'keeper: each of {len(maps)} map projects has its whole pool')


def item_cards(data, *_):
    """Every item config that is made, or that the made dictionary names and players' did not, has each
    of CARD_KEYS when it has ui_desc (item_card_problems)."""
    ce = content_edit()

    def configs(buf):
        return {ce.value_of(buf, ce.find(buf, 'cfg_name', item)) for item in ce.children(buf, ce.find(buf, 'items_dict'))}

    if ce.DICTIONARY not in data:
        return
    named = configs(data.read([ce.DICTIONARY])[ce.DICTIONARY])
    new = named - configs(data.players([ce.DICTIONARY])[ce.DICTIONARY]) if ce.DICTIONARY in data.made else set()
    look = sorted((new | named & data.made.keys()) & set(data))
    stop('CARD', [f'{path}: named by the items dictionary and in no file' for path in sorted(new - set(data))]
         + [fault for path, buf in data.read(look).items() for fault in item_card_problems(path, bytearray(buf))],
         'item config(s) without what every client reads of an item at its start (an access violation there)')
    print(f'item cards: {len(look)} new or changed item configs have {", ".join(CARD_KEYS)}')


def walkers(data, *_):
    """A made project has what the battery rule reads unchecked (walker_twin_problems)."""
    made = sorted(filter(is_project, data.made))
    stop('WALKER', [fault for path in made for fault in walker_twin_problems(path, bytearray(data.bytes(path)))],
         'battery place(s) or walker twin(s) missing, which crash the client')


def project_names(data, *_):
    """A made mode config names a project the client can load (project_name_problems)."""
    made = sorted(path for path in data.made if path.startswith('gameplay/game_modes/') and path.endswith('.options'))
    stop('PROJECT NAME', [fault for path in made for fault in project_name_problems(path, bytearray(data.bytes(path)))],
         'mode config(s) whose project name the client cuts, and crashes')


def clothing(data, *_):
    """A made boot's shaft reaches the trousers of its class, by the stock game's boots (check_boot_classes.py)."""
    check = script('check_boot_classes', SCRIPTS / 'clothing-fit' / 'check_boot_classes.py')
    boots = data.read(sorted(path for path in data if check.is_boot(path)))
    models = check.model_paths(boots)
    if not data.made.keys() & {*boots, *models}:
        return
    try:
        rows = check.against(check.STOCK_FLOORS, check.Resources(boots | data.read([p for p in models if p in data])))
    except (ValueError, KeyError) as error:
        raise Problem(f'clothing fit: {error}') from error
    stop('CLOTHING', [f"{row['path']}: {row['class']} shaft ends at {min(row['shaft_top_m']):.3f} m, its class begins at "
                      f"{row['native_class_min_m']:.3f} m" for row in rows if row['status'] != 'ok'],
         'boot(s) lower than their trousers class')
    print(f'clothing fit: {len(rows)} boot shafts cover their trousers class')


GRASS_MAX = 120_000


def memory(data, *_):
    """What a changed map loads fits: its grass at most GRASS_MAX instances (0.26g's grass cook takes 16
    bytes of stack each on a 2 MiB thread, 0x12A820) and GRASS_WORLD_MAX bytes, a made project and the
    dictionary at most CONFIG_MAX, but for MEMORY_KNOWN, which may not grow."""
    def is_grass(path):
        return path.startswith('projects/') and path.endswith('.veg') and '/vegetation/' in path

    def folder(path):
        return path.rsplit('/vegetation/', 1)[0]

    maps = {folder(path) for path in data.made if is_grass(path)}
    layers = defaultdict(list)
    for path, layer in data.read(sorted(path for path in data if is_grass(path) and folder(path) in maps)).items():
        layers[folder(path)].append(grass_cells(path, layer))
    faults = [f'{at}: {count} grass instances, over {GRASS_MAX}' for at, each in layers.items()
              if (count := sum(n for n, _ in each)) > GRASS_MAX]
    sizes = {at: (grass_world_bytes(each), GRASS_WORLD_MAX) for at, each in layers.items()}
    sizes |= {path: (data.size(path), CONFIG_MAX) for path in data.made
              if is_project(path) or path == content_edit().DICTIONARY}
    stop('MEMORY', faults + memory_problems(sizes, MEMORY_KNOWN), 'file(s) over the memory a map may take')
    if sizes:
        name, (most, _) = max(sizes.items(), key=lambda item: item[1][0])
        print(f'memory: {len(sizes)} projects, dictionaries and grass worlds within their bounds (most: {name}, {most} bytes)')


def memory_problems(sizes, known):
    """The faults of {name: (bytes, bound)}: over its bound, and over what `known` allows it."""
    return [f'{name}: {size} bytes, over ' + (f'the {known[name][0]} MEMORY_KNOWN allows' if name in known else f'its bound {bound}')
            for name, (size, bound) in sorted(sizes.items()) if size > max(bound, known.get(name, (0,))[0])]


def mesh_check(data, *_):
    """No surface of the models that the release adds is too large for the game to load (mesh_size.py)."""
    mesh_size = script('mesh_size', Path(__file__).resolve().parent / 'mesh_size.py')
    problems = mesh_size.problems({p: data.bytes(p) for p in data.made if p.endswith(mesh_size.SURFACE_FILE)})
    stop('MESH', problems, 'model surface(s) too large for the game to load')
    print('meshes: every added model surface fits')


def clip_check(data, tree, _):
    """Every clip list that the tree's exe asks for is among the files players will have, and so is every clip
    it names (clip_files.py): a mission's game gives the match up over one that is missing."""
    clip_files = script('clip_files', Path(__file__).resolve().parent / 'clip_files.py')
    source = Path(tree) / clip_files.LISTS_SOURCE
    if not source.is_file():
        return
    lists = clip_files.exe_lists(source.read_text(encoding='utf-8'))
    have = set(data)
    loaded = data.read([p for p in lists if p in have])
    problems = clip_files.problems(lists, loaded, have)
    named = set().union(*(clip_files.named_clips(loaded[p]) for p in loaded))
    curves = [f'{clip}.b-spline' for pair in clip_files.twin_pairs(named) for clip in pair]
    curves = [p for p in dict.fromkeys(curves) if p in have]
    blobs = data.read(curves)
    problems += clip_files.twin_problems(named, blobs, content_edit().clip_parse)
    stop('CLIPS', problems, 'clip(s) or clip list(s) of the exe missing or unfit')
    print(f"clips: every animation of the exe's {len(lists)} clip lists has its files")


CHECKS = (value_types, stats, lamps, keeper, item_cards, walkers, project_names, clothing, memory, mesh_check, clip_check)


def keeper_pool(buf):
    """The artefacts of a client_project's hidden Keeper pool ([(dict_id, count)]), or None without one."""
    ce = content_edit()
    for entry in ce.children(buf, ce.find(buf, 'client_objects')):
        if ce.matches(buf, entry, {'full_name': KEEPER_POOL}):
            return [(ce.entry_value(buf, a, 'dict_id'), ce.entry_value(buf, a, 'count'))
                    for a in ce.children(buf, ce.find(buf, 'artefacts', entry))]
    return None


# What fill_items_dictionary_impl (0x286410) reads of every dictionary item whose config has ui_desc,
# at the client's start (the lobby movie's items): each by binary_config_value::operator[]
# (0xF6B10), which finds a key by its CRC and compares the name it lands on without checking that
# it landed inside the table. A key the table lacks reads past it: an access violation at 0xF6BC2
# in every client, fitted or not (a muzzle device item without props_list, 2026-11-21).
CARD_KEYS = ('ui_desc/text_descriptions/name', 'ui_desc/text_descriptions/description', 'ui_desc/icon',
             'ui_desc/props_list')


def item_card_problems(path, buf):
    """The CARD_KEYS a dictionary item's config with a ui_desc lacks."""
    ce = content_edit()

    def has(key):
        try:
            ce.find(buf, key)
        except KeyError:
            return False
        return True

    if not has('ui_desc'):
        return []
    return [f'{path}: has ui_desc and no {key}' for key in CARD_KEYS if not has(key)]


def walker_twin_problems(path, buf):
    """A project's temporary collision objects with same_walker_collision whose `walker_<name>` the
    project does not have: 0.26g's battery rule (0x3153B0) looks the twin up for each one a battery
    place attaches (0x3156EC, 0x31595C) and uses it unchecked, so a missing one crashes the client
    when the mode starts (London (v0.42)'s mode 3, 2026-11-21). The same rule reads each battery
    place's attached_objects/collision_geometries unchecked (0x3155FB-0x315610): a place without the
    list crashed London (v0.42)'s mode 3 too."""
    ce = content_edit()

    def value(item, key):
        try:
            data, _, _, kind, count = ce.rec(buf, ce.find(buf, key, item))
        except KeyError:
            return None
        return bytes(buf[data:data + count - 1]).decode('utf-8', 'replace') if kind == ce.T_STR else data != 0

    def items(path):
        try:
            return ce.children(buf, ce.find(buf, path))
        except KeyError:
            return []

    problems = [f'{path}: battery place {value(place, "name")} has no attached_objects/collision_geometries'
                for place in items('server_objects/victory_item_spawn_points')
                if value(place, 'attached_objects/collision_geometries') is None]
    entries = [(value(item, 'name'), value(item, 'same_walker_collision')) for item in items('temporary_collision_objects')]
    names = {name for name, _ in entries}
    return problems + [f'{path}: {name} has same_walker_collision and the project no walker_{name}'
                       for name, twin in entries if twin is True and f'walker_{name}' not in names]


# The longest project name (a mode config's match_making_params/map_name) the client loads: it cuts
# a longer one to 31 characters, finds no project and crashes loading the map (create_game_objects
# 0x22C11E, a null project config; Training Camp's v010b_cs_training_camp/day_teams, 2026-11-22).
PROJECT_NAME_MAX = 31


def project_name_problems(path, buf):
    """The mode config's project name, when it is longer than the client takes."""
    ce = content_edit()
    try:
        data, _, _, kind, count = ce.rec(buf, ce.find(buf, 'mode/match_making_params/map_name'))
    except KeyError:
        return []
    name = bytes(buf[data:data + count - 1]).decode('utf-8', 'replace') if kind == ce.T_STR else ''
    return [f'{path}: map_name {name} is {len(name)} characters, over {PROJECT_NAME_MAX}: the client cuts it '
            'and crashes loading the map'] if len(name) > PROJECT_NAME_MAX else []


# The client's unmanaged arena (the resources' "unmanaged" doug_lea heap) holds, while a map is
# loaded, its grass world as one block and every binary config the game read, whole: the bytes
# content_edit.py's appends leave behind that no record reaches (config_compact.py) included. A
# full arena, or one without a hole as big as the block it is asked for, ends the game
# (out_of_memory_with_crash 0xE4D70; memory-profile.md). The owner's Fire Station loads reached
# 240.6 MiB of it in memory.log, other maps about 210 MiB.
#
# The grass world (grass_world, made by the grass cook from all of a project folder's .veg layers
# at once) is cells x 0x40C0 + instances x 0x84 + layers x 0x24 + 0x20C bytes, a cell being a
# layer's (one model's) 16 m square: floor(x / 16), floor(z / 16) (0.0625 at 0xA2D9B0; the cell
# key {model, z, x}, 0x12BA40 / 0x12BA80). Stalker Maps 2@5's Fire Station: 14 layers, 120,000
# instances, 3,690 cells, 77,006,468 bytes, the profile's 77,006,472 (its 8-byte rounding).
GRASS_WORLD_MAX = 32 << 20      # one map's grass block
CONFIG_MAX = 12 << 20           # one binary config a map's load reads (a project, the dictionary);
                                # the largest but the known: v011e_level_03/day_5, 10.6 MiB (7.2 dead)
# What is over its bound and known, each at most its bytes here (it may not grow), with why.
MEMORY_KNOWN = {
    'projects/v010b_cs_mp_firestation': (77_006_468,
        "Fire Station's grass (Stalker Maps 2@5, patch 62): no grass of it lies beyond the draw "
        'distance (High: 150 m patch centres, 49 instances beyond 162 m of walkable ground), so '
        'none goes without a visible cut (the owner, 2026-11-27); a smaller cell block in the exe is '
        'the fix'),
    'projects/v010b_cs_mp_military_1': (45_335_016,
        "Dark Valley's grass (patch 57): all of it within 49 m of walkable ground"),
    'projects/v010b_cs_mp_bath': (40_472_928,
        "Bath's grass (patch 57): none beyond 116 m of walkable ground"),
}


def grass_cells(path, data):
    """A .veg layer's (instances, cells): its positions (chunk 0x58, float3 each) and the distinct
    16 m squares they fall in."""
    at = 0
    while at + 8 <= len(data):
        tag, size = int.from_bytes(data[at:at + 4], 'little'), int.from_bytes(data[at + 4:at + 8], 'little')
        if tag == 0x58:
            if size % 12:
                raise Problem(f'{path}: positions of {size} bytes, not float3s')
            cells = {(math.floor(x * 0.0625), math.floor(z * 0.0625))
                     for x, _, z in struct.iter_unpack('<3f', data[at + 8:at + 8 + size])}
            return size // 12, len(cells)
        at += 8 + size
    raise Problem(f'{path}: a vegetation layer without positions')


def grass_world_bytes(layers):
    """The grass world's block for these layers' (instances, cells); 0 without grass."""
    layers = [(n, c) for n, c in layers if n]
    if not layers:
        return 0
    return sum(c * 0x40C0 + n * 0x84 + 0x24 for n, c in layers) + 0x20C
