#!/usr/bin/env python3
"""Measure the visible weapon meshes for the two inspection views.

python3 -I balance.py --game <game folder> [--get <srp-game-data>] [--write]
python3 -I balance.py --check

Read the original game and its mounted layers with srp-game-data get. The result
is an edit of the dictionary, never a game archive. A new model can ship without
measurements. The client then falls back to the original framing for that gun.
"""
import argparse
import collections
import json
import math
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "research-mode"))
import bcw

EDIT = HERE.parent / "content-edit/weapon-centres-1.json"
DICTIONARY = "gameplay/db_static_dictionaries"
MODULES = "gameplay/weapon_modules.srpm"
GUN = {8, 13, 14, 15, 16, 17}
# SRPM v5, crates/weapon-modules/src/table.rs. Read the actual bodies, stock
# parts, all carriers and both shapes of a folding part, including paints.
HEADER = struct.Struct("<4sH14I")
WIDTHS = (84, 51, 50, 3, 5, 3, 2, 29, 23, 49, 49, 1, 768, 1)


def module_models(data, weights):
    magic, version, *sizes = HEADER.unpack_from(data)
    if (magic, version) != (b"SRPM", 5) or sum(a*b for a, b in zip(WIDTHS, sizes)) + HEADER.size != len(data):
        raise ValueError("expected an SRPM v5 table")
    strings = data[-sizes[-1]:]

    def text(at):
        start, length = struct.unpack_from("<IH", data, at)
        if not length:
            return ""
        if start + length >= len(strings) or strings[start + length]:
            raise ValueError("bad model name")
        return strings[start:start+length].decode("ascii")

    bodies = {text(HEADER.size + 84*i + 28) for i in range(sizes[0])}
    parts = collections.defaultdict(set)
    first = HEADER.size + sum(a*b for a, b in zip(WIDTHS[:7], sizes[:7]))
    for i in range(sizes[7]):
        at = first + i*29
        item, role = struct.unpack_from("<HB", data, at)
        for path in (text(at + 3), text(at + 9)):
            if not path:
                continue
            masses = parts[path]
            # Other roles (stock, carrier, look) can have a local id which
            # happens to coincide with an unrelated inventory entry.
            if role in (0, 1, 2, 5) and weights.get(item, 0) > 0:
                masses.add(weights[item])
            if len(masses) > 1:
                raise ValueError(f"{path}: conflicting fitted weights")
    if not all(bodies) or bodies & parts.keys():
        raise ValueError("missing or ambiguous body")
    return bodies, {path: next(iter(masses), None) for path, masses in parts.items()}


def triangles(data, skinned):
    """The indexed triangles in bind space. Duplicated UV vertices add no weight."""
    kind, size, count = struct.unpack_from("<III", data)
    stride = 36 if skinned else 28
    if kind != 3 or not count or size != 4 + stride * count:
        raise ValueError("bad vertex chunk")
    points = list(struct.iter_unpack("<fff24x" if skinned else "<fff16x", data[12:8+size]))
    at = 8 + size
    kind, size, count = struct.unpack_from("<III", data, at)
    if kind != 4 or count % 3 or size != 4 + 2 * count or at + 8 + size > len(data):
        raise ValueError("bad triangle chunk")
    for a, b, c in struct.iter_unpack("<3H", data[at+12:at+8+size]):
        yield points[a], points[b], points[c]


def measure(faces):
    """Uniform shell, since the mesh has no density or wall thickness.
    Area-weighted centres don't move when an artist tessellates one end more.
    """
    total = x = y = z = 0.0
    low, high = [math.inf] * 3, [-math.inf] * 3
    for a, b, c in faces:
        u, v, w = b[0]-a[0], b[1]-a[1], b[2]-a[2]
        i, j, k = c[0]-a[0], c[1]-a[1], c[2]-a[2]
        area = math.hypot(v*k-w*j, w*i-u*k, u*j-v*i) * 0.5
        if not area:
            continue
        total += area
        x += (a[0]+b[0]+c[0]) * area
        y += (a[1]+b[1]+c[1]) * area
        z += (a[2]+b[2]+c[2]) * area
        for axis in range(3):
            low[axis] = min(low[axis], a[axis], b[axis], c[axis])
            high[axis] = max(high[axis], a[axis], b[axis], c[axis])
    if not total > 0:
        raise ValueError("model has no surface")
    centre = [value / (3*total) for value in (x, y, z)]
    return dict(centre=rounded(centre), lo=rounded(low), hi=rounded(high), area=float(f"{total:.7g}"))


def rounded(values):
    return [round(v, 5) or 0.0 for v in values]


def sample(get):
    src = get("data", [DICTIONARY, MODULES])
    items = [r for r in bcw.load(src / DICTIONARY)["items_dict"] if r["item_category"] in GUN | {22}]
    configs = get("items", [r["cfg_name"] for r in items])
    weapons, weights = {}, {}
    for item in items:
        cfg = bcw.load(configs / item["cfg_name"])
        key = item["dict_id"]
        weights[key] = round(cfg["parameters"]["weight"], 5)
        if item["item_category"] in GUN:
            weapons[key] = cfg["object"]["model"]
    bodies, parts = module_models((src / MODULES).read_bytes(), weights)
    skinned = set(weapons.values()) | bodies
    paths = {name: "models/" + name + (".skinned_model" if name in skinned else ".model")
             for name in skinned | parts.keys()}
    settings = get("settings", [f"{path}/settings" for path in paths.values()])
    # Only surfaces the renderer actually draws at the highest detail.
    files = {name: [f"{path}/render/{surface}/converted_model"
                    for surface in bcw.load(settings / path / "settings")["lod_hierrarchy"]["LOD0"]["surfaces"]]
             for name, path in paths.items()}
    models = get("geometry", [f for group in files.values() for f in group])
    geometry = {}
    for name in sorted(files):
        try:
            geometry[name] = measure(face for path in files[name]
                                     for face in triangles((models / path).read_bytes(), name in skinned))
        except (IndexError, ValueError, struct.error) as error:
            raise ValueError(f"{name}: {error}") from error
    rows = [dict(gun=key, weight=weights[key], **geometry[name]) for key, name in sorted(weapons.items())]
    for name in sorted(bodies | parts.keys()):
        row = dict(model=name, **geometry[name])
        if parts.get(name):
            row["weight"] = parts[name]
        rows.append(row)
    return rows


def read_game(game, program):
    layers = ["--db", game / "resources.db"]
    for n in range(1, 256):
        patch = game / f"resources.db.patch_{n}"
        if patch.is_file():
            layers.extend(["--patch", patch])
    with tempfile.TemporaryDirectory() as work:
        def get(folder, paths):
            dest = Path(work) / folder
            names = Path(work) / "paths"
            names.write_text("".join(p + "\n" for p in sorted(set(paths))))
            subprocess.run([program, "get", *layers, "--paths", names, "--out", dest], check=True)
            return dest
        return sample(get)


def encode(rows):
    previous = None
    for row in rows:
        key = (0, row["gun"]) if "gun" in row else (1, row["model"])
        if previous is not None and key <= previous:
            raise ValueError(f"duplicate or unsorted measurement {key}")
        previous = key
        if key[0] == 0:
            valid = 0 < key[1] < 65536 and "weight" in row and "model" not in row
        else:
            valid = 0 < len(key[1].encode("ascii")) <= 128 and "\0" not in key[1]
        if not valid or not 0 < row.get("weight", 1) <= 100 or not 0 < row["area"] <= 100:
            raise ValueError(f"bad key, weight or area in {key}")
        for lo, p, hi in zip(row["lo"], row["centre"], row["hi"], strict=True):
            if not -4 <= lo <= p <= hi <= 4:
                raise ValueError(f"centre outside the mesh for {key}")
        if len(row["centre"]) != 3:
            raise ValueError(f"bad point for {key}")
    if not rows:
        raise ValueError("no measurements")
    lines = ",\n".join("   " + json.dumps(row, allow_nan=False, separators=(",", ":")) for row in rows)
    return ('{\n "_about": "Weapon inspection in the lobby and at the range. LOD0 surface measurements in metres, '
            'listed weights in kg. See scripts/weapon-modules/balance.py.",\n'
            ' "add_value": [{"files":["gameplay/db_static_dictionaries"],"table":"","key":"srp_weapon_centres",'
            '"vectors":true,"value":[\n' + lines + '\n ]}]\n}\n')


def check():
    # A thin triangle at the end affects the result by its area, independent
    # of whether its larger neighbour is drawn as one triangle or two.
    a, b, c, d = (0, 0, 0), (0, 2, 0), (0, 0, 2), (0, 1, 0)
    small = ((0, 0, 3), (0, 1, 3), (0, 0, 4))
    body = measure([(a, b, c), small])
    assert body == measure([(a, d, c), (d, b, c), small, (a, a, b)])
    assert body["centre"] == [0.0, 0.6, 1.2] and body["area"] == 2.5


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--game", type=Path)
    source.add_argument("--check", action="store_true")
    parser.add_argument("--get", default="srp-game-data")
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    check()
    if args.check and args.write:
        parser.error("--write requires --game")
    rows = read_game(args.game, args.get) if args.game else json.loads(EDIT.read_text())["add_value"][0]["value"]
    expected = encode(rows)
    if args.write:
        EDIT.write_text(expected)
    elif expected != EDIT.read_text():
        sys.exit(f"{EDIT.name} needs regeneration")
    guns = sum("gun" in row for row in rows)
    print(f"{EDIT.name}: {guns} weapons, {len(rows)-guns} body and attachment models")
