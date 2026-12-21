#!/usr/bin/env python3
"""The bushes a sight line can cross that the bots' sight and the bullets do not see: `bot-foliage.json`.

    foliage_volumes.py SRP_GAME_DATA RESOURCES_DB OUT.json [PROJECT ...]

`SRP_GAME_DATA` is the `srp-game-data` binary (`cargo build -p resources-db --bin srp-game-data`); RESOURCES_DB is a
`resources.db`, or a game folder: its `resources.db` with every `resources.db.patch_<n>` there over it, as the game
mounts them. PROJECT is `level_01/day_2` and so on (default: every project the bots' maps are made of, the first column
of `crates/session/src/v026g/bot-projects.tsv`: a project left out is one whose bots see through its bushes). A bush is a
`render_visuals` placement of the project whose name says bush (`bush`, `kust`, `kruch`, `shrub`) and whose library has
no collision object in the same project that a bullet meets: it is drawn and nothing more (the bots' sight is the bullet
mesh), so a human cannot see through it and a bot does. Its volume is the box round the model's `hq_collision` hull (its
own simplified mesh; the LOD0 render mesh where it has none), through the placement's scale and rotation. A bush whose
collision object a bullet meets is in the sight tree already and is left out.

The maps ported from S.T.A.L.K.E.R. have no model a bush: their leaves are surfaces of the level's own chunks, and one
collision object a map (`srp/<level>_bushes`), met by a foot step and by no bullet, says which of them are bushes (the
leaves within 1.2 m of a floor: docs/notes/stalker-maps.md, "Bushes rustle"). Their volumes are the drawn leaves in each
`LEAF_CELL_M` square where that object has a leaf, a box each, from the square's lowest up to `LEAF_TOP_M` over it: a
standing body's height, under the crowns.

OUT.json (`bot-foliage.json`, read from the mapdata folder by the match server): {"version": 1, "projects": {"level_01/day_2": {"bushes": [{"lib", "p": [x, y, z] centre, "h": [x, y, z] half
extents along the model's axes after the scale, "r": [x, y, z] the placement's angles (mapdata::math::Rotation::from_angles)}]}}}.
Run with `python -I`.

    foliage_volumes.py [--grass] --into FILE SRP_GAME_DATA RESOURCES_DB OUT.json PROJECT ...

adds the projects to those of FILE, an earlier output: its entries stay as they are, in their order, and the new ones follow in
the order named. A project (for the grass, a level) that FILE lists already must come out the same, else nothing is written.

    foliage_volumes.py [--grass] --check FILE

fails unless FILE lists every project the bots' maps are made of (the grass file: every level of theirs), and names those it
lists as empty. Where some are missing it ends with status 3 and one line with their names and the command that adds them.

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
from math import ceil, cos, dist, floor, sin
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'gen-data-026g'))
import bincfg  # noqa: E402

BUSH = re.compile(r'bush|kust|kruch|shrub', re.I)
# A bullet's ray (group 16, mask 8) and a collision object meet when each group has a bit of the other's mask
# (mapdata::project::CollisionFilter::BULLET, the bots' sight mesh).
BULLET_GROUP, BULLET_MASK = 16, 8
# The rows of the bots' maps: the project whose files a map's bots read, then the variants that share them.
BOT_PROJECTS = Path(__file__).resolve().parents[2] / 'crates/session/src/v026g/bot-projects.tsv'
# The ported levels' foliage textures (the file name of texture_diffuse of a surface whose base material is `flora`):
# branches and needles, which hide a body, and bark, stumps and planks, which stand in the level's own collision.
LEAVES = {'trees_vetkagreen1', 'trees_vetkagreen3', 'trees_vetkagreen5', 'trees_vetkabig', 'trees_vetkasux2',
          'trees_sosna', 'trees_sosna_sux', 'trees_dub', 'trees_elka'}
WOOD = {'trees_bark_a_01', 'trees_bark_a_02', 'trees_bark_sosna_01', 'trees_bark_sosna_02', 'trees_bark_sux_mox',
        'trees_dub_bark', 'trees_spil', 'wood_collect'}
# The square a box holds the leaves of, how high over the lowest a box goes, and how far apart a triangle is sampled, m.
LEAF_CELL_M, LEAF_TOP_M, LEAF_SAMPLE_M = 1.0, 2.0, 0.25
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


def apply(r, v):
    return tuple(r[0][k] * v[0] + r[1][k] * v[1] + r[2][k] * v[2] for k in range(3))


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


def hull_box(vertices):
    """(min, max) of a `hq_collision/vertices` file: u32 type, u32 byte count, then xyz floats."""
    n = struct.unpack_from('<I', vertices, 4)[0] // 12
    pts = [struct.unpack_from('<3f', vertices, 8 + 12 * i) for i in range(n)]
    return tuple(min(p[k] for p in pts) for k in range(3)), tuple(max(p[k] for p in pts) for k in range(3))


def render_box(tool, db, lib):
    """(min, max) of the model's LOD0 render vertices (chunk 3 of each surface's `converted_model`: u32 count, then
    vertices of a stride whose first 12 bytes are xyz floats), for a model with no `hq_collision` hull."""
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


def triangles(points, indices):
    return [tuple(points[i] for i in indices[k:k + 3]) for k in range(0, len(indices), 3)]


def collision_triangles(vertices, indices):
    """The triangles of a `collision` mesh: its `vertices` and `indices` files, one chunk each (u32 kind, u32 bytes)."""
    n = struct.unpack_from('<I', vertices, 4)[0] // 12
    points = [struct.unpack_from('<3f', vertices, 8 + 12 * i) for i in range(n)]
    return triangles(points, struct.unpack_from(f"<{struct.unpack_from('<I', indices, 4)[0] // 4}I", indices, 8))


def drawn_triangles(data):
    """The triangles of a `converted_model`: chunk 3 (u32 count, the vertices, each begun by its place), chunk 4 (u32 count,
    u16 indices)."""
    kind, size, count = struct.unpack_from('<III', data)
    if kind != 3 or not count or (size - 4) % count:
        sys.exit('a drawn mesh with no vertices first')
    stride = (size - 4) // count
    points = [struct.unpack_from('<3f', data, 12 + stride * i) for i in range(count)]
    kind, _, count = struct.unpack_from('<III', data, 8 + size)
    if kind != 4:
        sys.exit('a drawn mesh with no indices after its vertices')
    return triangles(points, struct.unpack_from(f'<{count}H', data, 8 + size + 12))


def by_square(leaves):
    """Points of the triangles `leaves`, `LEAF_SAMPLE_M` apart at most, by the square they lie in."""
    squares = {}
    for a, b, c in leaves:
        n = max(1, ceil(max(dist(a, b), dist(b, c), dist(c, a)) / LEAF_SAMPLE_M))
        for i in range(n + 1):
            for j in range(n + 1 - i):
                p = tuple((i * a[k] + j * b[k] + (n - i - j) * c[k]) / n for k in range(3))
                squares.setdefault((floor(p[0] / LEAF_CELL_M), floor(p[2] / LEAF_CELL_M)), []).append(p)
    return squares


def drawn_leaves(tool, db, proj):
    """The triangles of the project's leaves: the LOD0 surfaces of `flora` material with a texture of `LEAVES`, of the models
    that stand at the origin (a ported level's chunks). A foliage texture on neither list stops the script by its name."""
    zero, one = (0.0, 0.0, 0.0), (1.0, 1.0, 1.0)
    chunks = {v['lib_name'] for v in proj.get('render_visuals', [])
              if (tuple(v['position']), tuple(v['rotation']), tuple(v.get('scale', one))) == (zero, zero, one)}
    settings = {path.removesuffix('/settings'): bincfg.parse(data)
                for path, data in get(tool, db, [f'models/{lib}.model/settings' for lib in sorted(chunks)]).items()}
    surfaces = [(model, surface, cfg['material_settings'].get(surface, {}).get('material_name'))
                for model, cfg in settings.items() for surface in cfg['lod_hierrarchy']['LOD0']['surfaces']]
    materials = get(tool, db, sorted({f'material_instances/{name}.material' for _, _, name in surfaces if name}))
    texture = {}  # material -> the texture of its leaves or wood, for the foliage materials
    for path, data in materials.items():
        material = bincfg.parse(data)['material']
        if material['instance']['base_material'] == 'flora':
            texture[path] = material['g_stage']['effect']['texture_diffuse']['value'].rsplit('/', 1)[-1]
    unknown = set(texture.values()) - LEAVES - WOOD
    if unknown:
        sys.exit(f'foliage textures {sorted(unknown)}: leaves (LEAVES) or wood (WOOD)?')
    meshes = [f'{model}/render/{surface}/converted_model' for model, surface, name in surfaces
              if texture.get(f'material_instances/{name}.material') in LEAVES]
    return [t for data in get(tool, db, meshes).values() for t in drawn_triangles(data)]


def leaf_boxes(tool, db, proj, model):
    """The volumes of the bushes that the collision object of `model` says (the module's documentation)."""
    base = f'models/{model}.model/collision/'
    mesh = get(tool, db, [base + 'vertices', base + 'indices'])
    lowest = {square: min(p[1] for p in points)
              for square, points in by_square(collision_triangles(mesh[base + 'vertices'], mesh[base + 'indices'])).items()}
    boxes = []
    for square, points in sorted(by_square(drawn_leaves(tool, db, proj)).items()):
        low = lowest.get(square)
        body = [p for p in points if low is not None and low - LEAF_SAMPLE_M <= p[1] <= low + LEAF_TOP_M]
        if body:
            lo, hi = (tuple(f(p[k] for p in body) for k in range(3)) for f in (min, max))
            boxes.append({'lib': model, 'p': [round((lo[k] + hi[k]) / 2, 3) for k in range(3)],
                          'h': [round((hi[k] - lo[k]) / 2, 3) for k in range(3)], 'r': [0.0, 0.0, 0.0]})
    if not boxes:
        sys.exit(f'{model}: its bushes have no drawn leaf')
    return boxes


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


def write(out, key, made, into):
    """OUT.json: the entries of the earlier output `into` (none: a new file), then those made that it lacks."""
    entries = json.loads(into.read_text(encoding='utf-8'))[key] if into else {}
    changed = [name for name in made if name in entries and entries[name] != made[name]]
    if changed:
        sys.exit(f'{into} lists {", ".join(changed)} otherwise than the data has it now: nothing written')
    entries.update(made)
    new = out.with_name(out.name + '.new')  # OUT.json may be `into` itself: never half of one
    new.write_text(json.dumps({'version': 1, key: entries}, separators=(',', ':')) + '\n', encoding='utf-8', newline='\n')
    new.replace(out)


def check(file, key):
    """Stops the script unless `file` lists what the bots' maps are made of: the projects of `bot-foliage.json` (`key` is
    `projects`), the levels of `bot-grass.json` (`levels`)."""
    listed = json.loads(file.read_text(encoding='utf-8'))[key]
    # Each name with the project that adds it: a level's grass is that of any of its projects.
    wanted = {p.split('/')[0] if key == 'levels' else p: p for p in reversed(bot_projects())}
    wanted = dict(sorted(wanted.items()))
    missing = [name for name in wanted if name not in listed]
    if missing:
        what, grass = ('grass', ' --grass') if key == 'levels' else ('bushes', '')
        print(f'{file} lacks {len(missing)} of the {len(wanted)} {key} of {BOT_PROJECTS.name} ({", ".join(missing)}): the bots '
              f'there see through the {what}. Add them: python3 -I srp-026g/scripts/foliage-volumes/{Path(__file__).name}{grass} --into {file} '
              f'<srp-game-data> <game folder> {file} {" ".join(wanted[name] for name in missing)}', file=sys.stderr)
        sys.exit(MISSING)
    empty = [name for name in wanted if not any(listed[name].values())]
    print(f'{file}: all {len(wanted)} {key} of {BOT_PROJECTS.name} are listed, {len(empty)} of them as empty: {", ".join(empty) or "none"}')


def main_grass(args, into):
    tool, db, out = args[0], args[1], Path(args[2])
    projects = args[3:] or bot_projects()
    heights = {}
    result = {}  # level -> cells: the .veg files are the level's, whatever the weather
    for project in projects:
        level = project.split('/')[0]
        cells = grass_cells(tool, db, project, heights)
        if result.setdefault(level, {'cells': cells})['cells'] != cells:
            sys.exit(f'{project}: its grass differs from the other projects of {level}')
    write(out, 'levels', result, into)


def main(args):
    grass = args[0] == '--grass'
    args = args[grass:]
    if args[0] == '--check':
        return check(Path(args[1]), 'levels' if grass else 'projects')
    into = Path(args[1]) if args[0] == '--into' else None
    args = args[2 if into else 0:]
    if into and not args[3:]:
        sys.exit('--into: name the projects to add')
    return (main_grass if grass else main_bushes)(args, into)


def main_bushes(args, into):
    tool, db, out = args[0], args[1], Path(args[2])
    projects = args[3:] or bot_projects()
    boxes = {}  # library -> (min, max) of the hull, or None
    result = {}
    for project in projects:
        raw = get(tool, db, [f'projects/{project}/client_project'])
        if not raw:
            sys.exit(f'{project}: no client_project in {db}')
        proj = bincfg.parse(raw[f'projects/{project}/client_project'])
        solid, passed = set(), set()  # the models a bullet meets, and the others with a collision object
        for o in proj.get('collision_objects', []):
            model = re.sub(r'#.*', '', o['lib_name']).replace('resources/models/', '').replace('.model/collision', '')
            meets = o['cgroup'] & BULLET_MASK and o['cmask'] & BULLET_GROUP
            (solid if meets else passed).add(model.replace('.model/walker_collision', ''))
        drawn = {v['lib_name'] for v in proj.get('render_visuals', [])}
        bushes, no_hull, solid_n = [], {}, 0
        # A bush object with no model drawn of its own: a ported level's, its leaves are the level's.
        for model in sorted(m for m in passed - solid - drawn if BUSH.search(m)):
            bushes += leaf_boxes(tool, db, proj, model)
        for v in proj.get('render_visuals', []):
            lib = v['lib_name']
            if not BUSH.search(lib):
                continue
            if lib in solid:
                solid_n += 1
                continue
            if lib not in boxes:
                files = get(tool, db, [f'models/{lib}.model/hq_collision/vertices'])
                boxes[lib] = hull_box(next(iter(files.values()))) if files else render_box(tool, db, lib)
            box = boxes[lib]
            if box is None:
                no_hull[lib] = no_hull.get(lib, 0) + 1
                continue
            lo, hi = box
            scale = v.get('scale', (1.0, 1.0, 1.0))
            centre = tuple((lo[k] + hi[k]) / 2 * scale[k] for k in range(3))
            half = tuple(abs((hi[k] - lo[k]) / 2 * scale[k]) for k in range(3))
            ang = v['rotation']
            at = apply(rotation(ang), centre)
            pos = v['position']
            bushes.append({'lib': lib, 'p': [round(pos[k] + at[k], 3) for k in range(3)],
                           'h': [round(h, 3) for h in half], 'r': [round(a, 4) for a in ang]})
        result[project] = {'bushes': bushes}
        print(f'{project}: {len(bushes)} drawn-only bush volumes, {solid_n} with a collision object a bullet meets (left out), '
              f'{sum(no_hull.values())} with no hull {no_hull or ""}', file=sys.stderr)
    write(out, 'projects', result, into)


if __name__ == '__main__':
    main(sys.argv[1:])
