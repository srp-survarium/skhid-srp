#!/usr/bin/env python3
"""What hides a man on the bots' maps and is in no bullet mesh: the leaves of the plants, `bot-leaves.bin`, and the grass,
`bot-grass.json`.

    foliage_volumes.py SRP_GAME_DATA RESOURCES_DB OUT.bin [PROJECT ...]

`SRP_GAME_DATA` is the `srp-game-data` binary (`cargo build -p resources-db --bin srp-game-data`); RESOURCES_DB is a
`resources.db`, or a game folder: its `resources.db` with every `resources.db.patch_<n>` there over it, as the game
mounts them. PROJECT is `level_01/day_2` and so on (default: every project the bots' maps are made of, the first column
of `crates/session/src/v026g/bot-projects.tsv`: a map whose project is left out is not played against bots). The leaves are
those of every plant the project draws, trees too (`leaf_cells.py`, which says what counts and needs numpy).

OUT.bin (`bot-leaves.bin`, read from the mapdata folder by the match server, `bots/leaves.rs`), little endian: `SRPLEAVE`, u32
version 1, u32 projects, u32 maps; a project each: u16 bytes of its name, the name, u32 which map it has (projects whose plants
stand alike share one); a map each: u32 bytes packed, u32 bytes unpacked; then the maps, each packed with zlib
(`leaf_cells.packed` says what is in one). Run with `python -I`.

    foliage_volumes.py [--grass] --into FILE SRP_GAME_DATA RESOURCES_DB OUT PROJECT ...

adds the projects to those of FILE, an earlier output: its entries stay as they are, in their order, and the new ones follow in
the order named. A project (for the grass, a level) that FILE lists already must come out the same, else nothing is written.

    foliage_volumes.py [--grass] --check FILE [SRP_GAME_DATA RESOURCES_DB]

fails unless FILE lists every project the bots' maps are made of (the grass file: every level of theirs), and names those it
lists as empty. Where some are missing it ends with status 3 and one line with their names and the command that adds them.
With the game's data it also makes them anew, and fails where FILE has other plants than that data: it names those projects.

    foliage_volumes.py --grass SRP_GAME_DATA RESOURCES_DB OUT.json [PROJECT ...]

writes the second file, `bot-grass.json`: the grass a sight line can cross. The map's `vegetation` object lists layers, each
a `.veg` file (a chunk stream: id 0x58 holds u32 sizes of float3 instance positions, ground height included; the model,
yaw and scale of each blade are the client's own random draws) and the models it draws. Only layers whose models stand at
least `GRASS_MIN_M` high are kept (a lower grass hides nobody). OUT.json: {"version": 1, "levels": {"level_01":
{"cells": [[x, z, ground_y, height_cm, clumps]]}}}: the grass is the level's, whatever the weather (the extractor stops if
two projects of a level differ); per 1 m cell (x, z the cell's floor indices), the mean ground height of
its instances, the mean height of the tallest layer in it (model height times the layer's scale, cm) and the number of
instances of the kept layers."""
import json
import re
import struct
import subprocess
import sys
import tempfile
import zlib
from math import cos, sin
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parents[1] / 'gen-data-026g'), str(Path(__file__).resolve().parent)]
import bincfg  # noqa: E402

BUSH = re.compile(r'bush|kust|kruch|shrub', re.I)
# A bullet's ray (group 16, mask 8) and a collision object meet when each group has a bit of the other's mask
# (mapdata::project::CollisionFilter::BULLET, the bots' sight mesh).
BULLET_GROUP, BULLET_MASK = 16, 8
# The rows of the bots' maps: the project whose files a map's bots read, then the variants that share them.
BOT_PROJECTS = Path(__file__).resolve().parents[2] / 'crates/session/src/v026g/bot-projects.tsv'
# The maps ported from S.T.A.L.K.E.R. draw their trees and bushes as part of the level. The foliage pictures of those chunks (the
# file name of texture_diffuse): branches and needles, and bark, stumps and planks, which stand in the level's own collision.
LEAVES = {'trees_vetkagreen1', 'trees_vetkagreen3', 'trees_vetkagreen5', 'trees_vetkabig', 'trees_vetkasux2',
          'trees_vetkasux1_v', 'trees_sosna', 'trees_sosna_sux', 'trees_sosna_low', 'trees_sosna_sux_low', 'trees_dub',
          'trees_elka', 'trees_elka_sux', 'trees_orex', 'trees_a_bush'}
WOOD = {'trees_bark_a_01', 'trees_bark_a_02', 'trees_bark_sosna_01', 'trees_bark_sosna_02', 'trees_bark_sux_mox',
        'trees_dub_bark', 'trees_byaka1', 'trees_spil', 'wood_collect'}
MAGIC, VERSION = b'SRPLEAVE', 1
GRASS_MIN_M = 0.6
# `--check`'s exit status when projects are missing: another one says that the file could not be checked.
MISSING = 3


def rotation(a):
    """mapdata::math::Rotation::from_angles: rows i, j, k."""
    xs, xc = sin(a[0]), cos(a[0])
    ys, yc = sin(a[1]), cos(a[1])
    zs, zc = sin(a[2]), cos(a[2])
    return [(yc * zc, -yc * zs, ys),
            (ys * xs * zc + xc * zs, -xs * ys * zs + xc * zc, -xs * yc),
            (-xc * ys * zc + xs * zs, xc * ys * zs + xs * zc, xc * yc)]


FILES = {}  # db -> the archive paths it holds


def layers(db):
    """The tool's arguments for `db`: a resources.db, or a game folder's with its patches over it (n from 1 to 255)."""
    folder = Path(db)
    if not folder.is_dir():
        return ['--db', db]
    patches = [folder / f'resources.db.patch_{n}' for n in range(1, 256)]
    return ['--db', str(folder / 'resources.db'), *(a for p in patches if p.is_file() for a in ('--patch', str(p)))]


def bot_projects():
    """The projects whose files the bots read, by name."""
    rows = BOT_PROJECTS.read_text(encoding='utf-8').splitlines()
    return sorted(row.split('\t', 1)[0] for row in rows if row and not row.startswith('#'))


def files_of(tool, db):
    if db not in FILES:
        listing = subprocess.run([tool, 'files', *layers(db)], check=True, capture_output=True, text=True).stdout
        FILES[db] = {line.split('	', 1)[0] for line in listing.splitlines()}
    return FILES[db]


def get(tool, db, paths):
    """The archive files `paths` that exist, as {path: bytes}."""
    want = [p for p in paths if p in files_of(tool, db)]
    out = {}
    if want:
        with tempfile.TemporaryDirectory() as tmp:
            dest = Path(tmp) / 'out'
            (Path(tmp) / 'paths').write_text('\n'.join(want) + '\n', encoding='utf-8', newline='\n')
            subprocess.run([tool, 'get', *layers(db), '--out', str(dest), '--paths', str(Path(tmp) / 'paths')],
                           check=True, capture_output=True)
            for p in want:
                out[p] = (dest / p).read_bytes()
    return out


def render_box(tool, db, lib):
    """(min, max) of the model's LOD0 render vertices (chunk 3 of each surface's `converted_model`: u32 count, then
    vertices of a stride whose first 12 bytes are xyz floats)."""
    settings = get(tool, db, [f'models/{lib}.model/settings'])
    if not settings:
        return None
    cfg = bincfg.parse(next(iter(settings.values())))
    surfaces = cfg.get('lod_hierrarchy', {}).get('LOD0', {}).get('surfaces', [])
    pts = []
    for data in get(tool, db, [f'models/{lib}.model/render/{s}/converted_model' for s in surfaces]).values():
        chunk, at = None, 0
        while at < len(data):
            kind, size = struct.unpack_from('<II', data, at)
            if kind == 3:
                chunk = data[at + 8:at + 8 + size]
            at += 8 + size
        if chunk is None:
            continue
        count = struct.unpack_from('<I', chunk)[0]
        stride = (len(chunk) - 4) // count if count else 0
        pts += [struct.unpack_from('<3f', chunk, 4 + stride * i) for i in range(count)]
    if not pts:
        return None
    return tuple(min(p[k] for p in pts) for k in range(3)), tuple(max(p[k] for p in pts) for k in range(3))


def veg_positions(data):
    """The float3 instance positions of a `.veg` chunk stream (chunk 0x58)."""
    at = 0
    while at + 8 <= len(data):
        kind, size = struct.unpack_from('<II', data, at)
        if kind == 0x58:
            return [struct.unpack_from('<3f', data, at + 8 + 12 * k) for k in range(size // 12)]
        at += 8 + size
    return []


def grass_cells(tool, db, project, heights):
    """The project's `bot-grass.json` cells; `heights` caches model -> LOD0 height."""
    level = project.split('/')[0]
    raw = get(tool, db, [f'projects/{project}/client_project'])
    if not raw:
        sys.exit(f'{project}: no client_project in {db}')
    proj = bincfg.parse(raw[f'projects/{project}/client_project'])
    cells = {}  # (x, z) -> [sum of ground y, clumps, tallest layer m]
    kept = dropped = 0
    for obj in proj.get('client_objects', []):
        if obj.get('game_object_type') != 'vegetation':
            continue
        for layer in obj['layers']:
            height = 0.0
            for m in layer.get('model_def') or [{'name': n, 'scale': 1} for n in layer.get('models', [])]:
                name = m['name'].rstrip()
                if name not in heights:
                    box = render_box(tool, db, name)
                    heights[name] = box[1][1] if box else 0.0
                height = max(height, heights[name] * m['scale'])
            path = f"projects/{level}/{layer['filename']}"
            data = get(tool, db, [path]).get(path)
            if not data:
                continue
            points = veg_positions(data)
            if height < GRASS_MIN_M:
                dropped += len(points)
                continue
            kept += len(points)
            for x, y, z in points:
                cell = cells.setdefault((int(x // 1), int(z // 1)), [0.0, 0, 0.0])
                cell[0] += y
                cell[1] += 1
                cell[2] = max(cell[2], height)
    rows = [[x, z, round(c[0] / c[1], 2), round(c[2] * 100), c[1]] for (x, z), c in sorted(cells.items())]
    print(f'{project}: {kept} grass instances of layers {GRASS_MIN_M} m or taller in {len(rows)} cells, '
          f'{dropped} lower ones left out', file=sys.stderr)
    return rows


def joined(entries, made, into):
    """The entries of the earlier output `into`, then those made that it lacks."""
    changed = [name for name in made if name in entries and entries[name] != made[name]]
    if changed:
        sys.exit(f'{into} lists {", ".join(changed)} otherwise than the data has it now: nothing written')
    return entries | made


def put(out, data):
    """The whole of OUT at once: it may be the file it adds to, never half of one."""
    new = out.with_name(out.name + '.new')
    new.write_bytes(data)
    new.replace(out)


def read_grass(file):
    """{level: its grass} of a `bot-grass.json`."""
    return json.loads(file.read_text(encoding='utf-8'))['levels']


def write_grass(out, made, into):
    """`bot-grass.json`: the levels of the earlier output `into` (none: a new file), then those made that it lacks."""
    levels = joined(read_grass(into) if into else {}, made, into)
    put(out, (json.dumps({'version': 1, 'levels': levels}, separators=(',', ':')) + '\n').encode('utf-8'))


def read_leaves(data):
    """{project: its map's bytes, unpacked} of a `bot-leaves.bin`, in its order; projects that share a map share the bytes."""
    if data[:8] != MAGIC or struct.unpack_from('<I', data, 8)[0] != VERSION:
        sys.exit(f'not a bot-leaves.bin of version {VERSION}')
    projects, maps = struct.unpack_from('<II', data, 12)
    at, which = 20, {}
    for _ in range(projects):
        size = struct.unpack_from('<H', data, at)[0]
        which[data[at + 2:at + 2 + size].decode('utf-8')] = struct.unpack_from('<I', data, at + 2 + size)[0]
        at += 6 + size
    sizes = [struct.unpack_from('<II', data, at + 8 * k) for k in range(maps)]
    at, cells = at + 8 * maps, []
    for size, whole in sizes:
        cells.append(zlib.decompress(data[at:at + size]))
        if len(cells[-1]) != whole:
            sys.exit(f'bot-leaves.bin: a map of {len(cells[-1])} bytes, not {whole}')
        at += size
    if at != len(data):
        sys.exit(f'bot-leaves.bin: {len(data)} bytes, its maps end at {at}')
    return {name: cells[k] for name, k in which.items()}


def write_leaves(out, made, into):
    """`bot-leaves.bin`: the projects of the earlier output `into` (none: a new file), then those made that it lacks."""
    projects = joined(read_leaves(into.read_bytes()) if into else {}, made, into)
    maps, names = {}, b''
    for name, cells in projects.items():
        names += struct.pack('<H', len(name.encode())) + name.encode() + struct.pack('<I', maps.setdefault(cells, len(maps)))
    blocks = [zlib.compress(cells, 9) for cells in maps]
    sizes = b''.join(struct.pack('<II', len(block), len(cells)) for block, cells in zip(blocks, maps))
    put(out, MAGIC + struct.pack('<III', VERSION, len(projects), len(maps)) + names + sizes + b''.join(blocks))


def cells_of(cells):
    """How many cells with leaves a map's bytes hold."""
    return struct.unpack_from('<I', cells, 4)[0]


def check(file, grass, data=()):
    """Stops the script unless `file` lists what the bots' maps are made of: the projects of `bot-leaves.bin`, the levels of
    `bot-grass.json` (`grass`); and, with `data` (SRP_GAME_DATA, RESOURCES_DB), as that data has them."""
    if grass:
        key, option, lacking = 'levels', ' --grass', 'the bots there see through the grass'
        entries = read_grass(file)
        listed = {name: len(level['cells']) for name, level in entries.items()}
    else:
        key, option, lacking = 'projects', '', 'these maps are not offered against bots'
        entries = read_leaves(file.read_bytes())
        listed = {name: cells_of(cells) for name, cells in entries.items()}
    # Each name with the project that adds it: a level's grass is that of any of its projects.
    wanted = {p.split('/')[0] if grass else p: p for p in reversed(bot_projects())}
    wanted = dict(sorted(wanted.items()))
    missing = [name for name in wanted if name not in listed]
    if missing:
        print(f'{file} lacks {len(missing)} of the {len(wanted)} {key} of {BOT_PROJECTS.name} ({", ".join(missing)}): '
              f'{lacking}. Add them: python3 -I srp-026g/scripts/foliage-volumes/{Path(__file__).name}{option} --into {file} '
              f'<srp-game-data> <game folder> {file} {" ".join(wanted[name] for name in missing)}', file=sys.stderr)
        sys.exit(MISSING)
    empty = [name for name in wanted if not listed[name]]
    print(f'{file}: all {len(wanted)} {key} of {BOT_PROJECTS.name} are listed, {len(empty)} of them as empty: {", ".join(empty) or "none"}')
    if data:
        made = (made_grass if grass else made_leaves)(*data, bot_projects())
        changed = [name for name in made if made[name] != entries[name]]
        if changed:
            sys.exit(f'{file}: {len(changed)} of {len(made)} are not as {data[1]} has them, make them again: {", ".join(changed)}')
        print(f'{file}: all {len(made)} are as {data[1]} has them')


def made_grass(tool, db, projects):
    heights = {}
    result = {}  # level -> cells: the .veg files are the level's, whatever the weather
    for project in projects:
        level = project.split('/')[0]
        cells = grass_cells(tool, db, project, heights)
        if result.setdefault(level, {'cells': cells})['cells'] != cells:
            sys.exit(f'{project}: its grass differs from the other projects of {level}')
    return result


def bullet_met(proj):
    """The models of the project a bullet meets, and the others with a collision object."""
    solid, passed = set(), set()
    for o in proj.get('collision_objects', []):
        model = re.sub(r'#.*', '', o['lib_name']).replace('resources/models/', '').replace('.model/collision', '')
        meets = o['cgroup'] & BULLET_MASK and o['cmask'] & BULLET_GROUP
        (solid if meets else passed).add(model.replace('.model/walker_collision', ''))
    return solid, passed - solid


def leaf_material(data):
    """(the picture, the alpha its leaves end at) of a `.material` whose surface is cut from a flora picture; else `None`."""
    material = bincfg.parse(data)['material']
    stage = material.get('g_stage') or next((d for d in material.values() if isinstance(d, dict) and 'effect' in d), None)
    if not stage:
        return None

    def value(name, unset):
        entry = stage['effect'].get(name)
        return entry.get('value', unset) if isinstance(entry, dict) else unset

    picture = value('texture_diffuse', '')
    flora = material['instance']['base_material'] in ('flora', 'grass') or 'flora' in picture
    return (picture, float(value('alpha_ref', 0.5))) if flora and value('use_alpha_test', False) else None


class Placed:
    """What the projects draw, and what of it can have leaves."""

    def __init__(self, raw):
        self.rows = {}  # project -> [(model, place, angles, scale)], as the project lists them
        self.bushes, self.walls = set(), set()  # (project, model) of the bushes no bullet meets; the models of those one does
        self.ported = set()  # models that are chunks of a ported level
        for project, data in raw.items():
            proj = bincfg.parse(data)
            solid, passed = bullet_met(proj)
            visuals = proj.get('render_visuals', [])
            self.rows[project] = [(v['lib_name'], tuple(v['position']), tuple(v['rotation']), tuple(v.get('scale', (1.0, 1.0, 1.0))))
                                  for v in visuals]
            drawn = {row[0] for row in self.rows[project]}
            bushes = {model for model in drawn if BUSH.search(model)}
            self.walls |= bushes & solid
            self.bushes |= {(project, model) for model in bushes - solid}
            # A bush object with no model drawn of its own: a ported level's, whose chunks stand at the origin.
            if any(BUSH.search(model) for model in passed - drawn):
                self.ported |= {model for model, at, angles, _ in self.rows[project] if not any(at) and not any(angles)}

    def models(self):
        return sorted({row[0] for rows in self.rows.values() for row in rows})


def leaf_models(tool, db, placed):
    """{model: (the surfaces that are leaves, those and its wood, the share its leaves count)} of the models with leaves, of
    `leaf_cells.Surface`."""
    import leaf_cells
    settings = {path[len('models/'):-len('.model/settings')]: bincfg.parse(data)
                for path, data in get(tool, db, [f'models/{m}.model/settings' for m in placed.models()]).items()}
    materials = {}  # model -> {surface: its material's name}
    for model, cfg in settings.items():
        surfaces = (cfg.get('lod_hierrarchy', {}).get('LOD0') or {}).get('surfaces', [])
        named = {s: (cfg['material_settings'].get(s) or {}).get('material_name') for s in surfaces}
        materials[model] = {s: name for s, name in named.items() if name}
    paths = sorted({f'material_instances/{name}.material' for named in materials.values() for name in named.values()})
    leaf = {path[len('material_instances/'):-len('.material')]: leaf_material(data) for path, data in get(tool, db, paths).items()}
    leaf = {name: found for name, found in leaf.items() if found}
    unknown = set()
    for model in placed.ported & materials.keys():
        pictures = {name: leaf[name][0].rsplit('/', 1)[-1] for name in materials[model].values() if name in leaf}
        unknown |= set(pictures.values()) - LEAVES - WOOD
        materials[model] = {s: name for s, name in materials[model].items() if pictures.get(name) not in WOOD}
    if unknown:
        sys.exit(f'foliage textures {sorted(unknown)}: leaves (LEAVES) or wood (WOOD)?')
    wooded = {model for _, model in placed.bushes}
    wanted = {model: [(s, name) for s, name in named.items() if name in leaf or model in wooded]
              for model, named in materials.items() if any(name in leaf for name in named.values())}
    meshes = get(tool, db, [f'models/{m}.model/render/{s}/converted_model' for m, rows in wanted.items() for s, _ in rows])
    pictures = get(tool, db, sorted({f'textures/{leaf[name][0]}.dds' for rows in wanted.values() for _, name in rows if name in leaf}))
    pictures = {path[len('textures/'):-len('.dds')]: leaf_cells.Picture(data) for path, data in pictures.items()}
    walls = get(tool, db, [f'models/{m}.model/collision/vertices' for m in sorted(placed.walls & wanted.keys())])
    models = {}
    for model, rows in wanted.items():
        leaves, whole = [], []
        for surface, name in rows:
            mesh = meshes.get(f'models/{model}.model/render/{surface}/converted_model')
            if not mesh or not leaf_cells.has_vertices(mesh):
                continue
            if name in leaf:
                picture, ref = leaf[name]
                leaves.append(leaf_cells.Surface(mesh, pictures[picture], ref))
                whole.append(leaves[-1])
            else:
                whole.append(leaf_cells.Surface(mesh))
        wall = walls.get(f'models/{model}.model/collision/vertices')
        if leaves:
            models[model] = leaves, whole, leaf_cells.WALL_SHARE if wall and leaf_cells.walled(leaves, wall) else 1.0
    return models


def made_leaves(tool, db, projects):
    import leaf_cells
    raw = {path[len('projects/'):-len('/client_project')]: data
           for path, data in get(tool, db, [f'projects/{p}/client_project' for p in projects]).items()}
    absent = [p for p in projects if p not in raw]
    if absent:
        sys.exit(f'{", ".join(absent)}: no client_project in {db}')
    placed = Placed(raw)
    models = leaf_models(tool, db, placed)
    made, plants = {}, {}
    for project in projects:
        cells = []
        for row in placed.rows[project]:
            model, at, angles, scale = row
            if model not in models:
                continue
            wood = (project, model) in placed.bushes
            if (row, wood) not in plants:
                leaves, whole, share = models[model]
                plants[row, wood] = leaf_cells.cells(whole if wood else leaves, rotation(angles), scale, at, share)
            cells.append(plants[row, wood])
        made[project] = leaf_cells.packed(cells)
        print(f'{project}: the leaves of {len(cells)} plants in {cells_of(made[project])} cells', file=sys.stderr)
    return made


def main(args):
    grass = args[0] == '--grass'
    args = args[grass:]
    if args[0] == '--check':
        return check(Path(args[1]), grass, args[2:4])
    into = Path(args[1]) if args[0] == '--into' else None
    args = args[2 if into else 0:]
    if into and not args[3:]:
        sys.exit('--into: name the projects to add')
    tool, db, out = args[0], args[1], Path(args[2])
    make, write = (made_grass, write_grass) if grass else (made_leaves, write_leaves)
    write(out, make(tool, db, args[3:] or bot_projects()), into)


if __name__ == '__main__':
    main(sys.argv[1:])
