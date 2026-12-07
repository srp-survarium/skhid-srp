#!/usr/bin/env python3
"""render_paints.py: the wiki's pictures of the weapons' own camouflages, each the weapon in that
paint as the site's weapon pictures draw a weapon (servers/web-server/wiki/icons/paints/<item>.webp).

    python3 -I render_paints.py --bodies <files>[:<files>...] --record <weapon-modules record>
                                --stock <resources.db> --patches <dir> --dbgrab <dbgrab>
                                [--list release/patches.tsv] [--jobs <n>] --out <servers/web-server/wiki/icons>
                                [--lobby <folder>]
    (NumPy and Pillow: nix-shell -p 'python3.withPackages(p: [p.numpy p.pillow])')

The paints are scripts/weapon-own-camo's rows that make an item (camouflages.tsv less held.tsv, its
make_pack.py's own rows()); the site lists the camouflages the game data pairs with a weapon, the
same set once the packs ship. Writes paints/ anew (a held paint has no picture) and files.rs.

--bodies and --record are make_pack.py's: the packs with the guns' bodies (weapon-modules, weapons-069)
and the weapon-modules build record (each gun's body). The stock resources.db with the patches of
release/patches.tsv over it (scripts/released-game) gives each weapon's config, its lobby idle clip
(the first `item/stand/3rd_view/idle` its config names) and its rig's skeleton.

A picture is drawn as scripts/weapon-icons draws a weapon's lobby icon (renderer.py: orthographic,
the right side, its light rig, 171x83 with the soft shadow, a rifle 171x73 and a pistol 114x55), the
body held in its item idle clip, as the game draws a held weapon (a bind pose leaves magazines and
spare parts where the rig binds them: the A-545's two 20 cm below the gun), and lit at the exposure
that draws the weapon's own plain body as bright as its picture on the site (items/<weapon>.webp),
so a paint is as light or dark as it is beside the plain gun.

--lobby writes the same pictures as the lobby's camouflage icons, <name>.<side>.png for each of
make_pack.py's SHEETS (the camouflage atlases' square cells, 72 and 140): the site's picture drawn
anew, centred: in the 72 px square the gun's middle filling it (SQUARE_ZOOM), in the 140 px cell
the whole site frame inside the 105 px circle the window's slot shows of it; a pistol as much
smaller as on the site; make_pack.py --icons packs them.
"""
import argparse
import json
import math
import os
import struct
import subprocess
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
SRP = HERE.parents[1]
for folder in ("weapon-icons", "weapon-own-camo", "content-edit", "released-game"):
    sys.path.insert(0, str(SRP / "scripts" / folder))
import content_edit as ce  # noqa: E402
import make_pack  # noqa: E402
import renderer  # noqa: E402
from released import LIST, archives, offered  # noqa: E402

PISTOL = 17
CANVAS = (171, 83)
DICTIONARY = "gameplay/db_static_dictionaries"
WEAPONS = "gameplay/items/weapons/"
SKELETONS = "animations/skeletons/weapons/"
IDLE = "/item/stand/3rd_view/idle"


def raw_name(path):
    return path.replace("/", "__")


def grab(dbgrab, game, wanted, raw):
    """Every file under each of `wanted` into `raw`, the stock db first, each patch over it."""
    raw.mkdir(parents=True, exist_ok=True)
    for archive in game:
        for what in wanted:
            subprocess.run([dbgrab, str(archive), "get", what, str(raw)], check=True, capture_output=True)


def items(raw):
    """{items_dict name: (cfg_name, item_category)}."""
    rows = {}
    for path, _, value in ce.walk(bytearray((raw / raw_name(DICTIONARY)).read_bytes())):
        row, _, key = path.partition("]/")
        if row.startswith("/items_dict[") and key in ("name", "cfg_name", "item_category"):
            rows.setdefault(row, {})[key] = value
    return {row["name"].decode(): (row["cfg_name"].decode(), row["item_category"]) for row in rows.values()}


def idle_clip(config):
    """The first item idle clip a weapon's config names, its game path."""
    for _, kind, value in ce.walk(bytearray(config)):
        if kind == ce.T_STR and value.endswith(IDLE.encode()):
            return value.decode().removeprefix("resources/")
    raise ValueError("no item idle clip")


# --- the pose -----------------------------------------------------------------------------------

def euler(angles):
    """The engine's rotation of three angles, as weapon-icons/magazine_pose.py reads them."""
    x, y, z = angles
    sx, sy, sz = np.sin([x, y, z])
    cx, cy, cz = np.cos([x, y, z])
    return np.array([[cy * cz, -cy * sz, sy],
                     [sy * sx * cz + cx * sz, -sx * sy * sz + cx * cz, -sx * cy],
                     [-cx * sy * cz + sx * sz, cx * sy * sz + sx * cz, cx * cy]])


def bind_pose(data):
    """[(bone, origin, rotation)] of a body's render/bind_pose, in the model's space, by index."""
    at, out = 2, []
    for _ in range(struct.unpack_from("<H", data)[0]):
        end = data.index(0, at)
        values = struct.unpack_from("<9f", data, end + 1)
        out.append((data[at:end].decode(), np.array(values[:3]), euler(values[3:6])))
        at = end + 37
    return out


def parents(skeleton):
    """{bone: its parent} of a rig's skeleton (a config: each bone a table of its children)."""
    out = {}
    for path, kind, _ in ce.walk(bytearray(skeleton)):
        names = path.split("/")[1:]
        if kind == ce.T_NAMED and len(names) >= 2:
            out[names[-1]] = names[-2]
    return out


def clip_at_start(spline, names):
    """{bone: (translation, rotation with scale)} of a clip at its first knot, parent-relative."""
    names = renderer.config_strings(names)
    names = [names[f"bones_names.{i}"] for i in range(len(names))]
    bones, events, _ = struct.unpack_from("<HBB", spline)
    if bones != len(names):
        raise ValueError("clip: bone count")
    at, out = 4 + bones * 0x48 + events * 0x10, {}
    for name in names:
        channels = []
        for _ in range(9):
            count, = struct.unpack_from("<I", spline, at)
            channels.append(struct.unpack_from("<f", spline, at + 8)[0])
            at += 4 + count * 8
        out[name] = (np.array(channels[:3]), np.diag(channels[6:9]) @ euler(channels[3:6]))
    if at != len(spline):
        raise ValueError("clip: trailing bytes")
    return out


def bone_frames(bind, parent_of, clip):
    """Each bound bone's (origin, rotation) in the model's space in `clip`: its clip's place over its
    parent's, a bone the clip leaves out at its bind place."""
    binds = {name: (origin, rotation) for name, origin, rotation in bind}
    frames = {}

    def frame(name):
        if name not in frames:
            if name in clip:
                t, r = clip[name]
                parent = parent_of.get(name)
                pt, pr = frame(parent) if parent else (np.zeros(3), np.eye(3))
                frames[name] = (t @ pr + pt, r @ pr)
            elif name in binds:
                frames[name] = binds[name]
            else:
                frames[name] = (np.zeros(3), np.eye(3))
        return frames[name]

    return [frame(name) for name, _, _ in bind]


def skins(data):
    """Each vertex's four bones and weights of a converted model (36: one bone; 40, 44, 48: two,
    three or four, all but the last weight stored)."""
    _, size, count = struct.unpack_from("<III", data)
    stride = (size - 4) // count
    raw = np.frombuffer(data, np.uint8, count * stride, 12).reshape(count, stride)
    bones = raw[:, 12:16].astype(int)
    stored = {36: 0, 40: 1, 44: 2, 48: 3}[stride]
    weights = np.zeros((count, 4))
    if stored:
        weights[:, :stored] = raw[:, 16:16 + 4 * stored].copy().view("<f4").reshape(count, stored)
        weights[:, stored] = 1 - weights[:, :stored].sum(1)
    else:
        weights[:, 0] = 1
    return bones, weights


def pose(parts, skin_of, bind, frames):
    """The parts held in the clip, the gun's main bone (the most vertices') kept where it binds, so
    the body is framed as its bind pose and only the parts the clip moves move; the triangles of a
    part the clip shrinks to nothing (a spare magazine) dropped."""
    moves = []
    for (_, origin, rotation), (t, r) in zip(bind, frames):
        moves.append((origin, rotation.T @ r, t))
    counts = np.zeros(len(bind))
    for part in parts:
        bones, weights = skin_of[part.name]
        np.add.at(counts, bones[:, 0], weights[:, 0])
    main = int(counts.argmax())
    origin, turn, target = moves[main]
    back_turn = turn.T  # undoes the main bone's move
    for part in parts:
        bones, weights = skin_of[part.name]
        position = np.zeros_like(part.position)
        vectors = {attr: np.zeros_like(getattr(part, attr)) for attr in ("normal", "tangent", "bitangent")}
        size = np.zeros(len(position))
        for k in range(4):
            w = weights[:, k:k + 1]
            for bone in np.unique(bones[:, k]):
                at = bones[:, k] == bone
                o, m, t = moves[bone]
                position[at] += w[at] * ((part.position[at] - o) @ m + t)
                for attr in vectors:
                    vectors[attr][at] += w[at] * (getattr(part, attr)[at] @ m)
                size[at] += w[at, 0] * abs(np.linalg.det(m)) ** (1 / 3)
        part.position = (position - target) @ back_turn + origin
        for attr, value in vectors.items():
            value = value @ back_turn
            setattr(part, attr, value / np.maximum(np.linalg.norm(value, axis=1, keepdims=True), 1e-9))
        shown = size > 1e-3
        part.triangles = part.triangles[shown[part.triangles].all(1)]
    return [part for part in parts if len(part.triangles)]


# --- the body -----------------------------------------------------------------------------------

MAPS = ("texture_diffuse", "texture_normal", "texture_fresnel", "texture_roughness")


class Files:
    """A body's files: the packs' (make_pack.Bodies), else the released game's as grab() wrote them
    (the stock textures a body shares with its gun)."""

    def __init__(self, roots, raw):
        self.packs, self.raw = make_pack.Bodies(roots), Path(raw)

    def file(self, relative):
        try:
            return self.packs.file(relative)
        except FileNotFoundError:
            path = self.raw / raw_name(relative)
            if not path.is_file():
                raise
            return path


def surfaces(files, model):
    """[(surface, its material's settings)] of a body's first level of detail."""
    root = f"models/{model}.skinned_model"
    settings = renderer.config_strings(files.file(f"{root}/settings").read_bytes())
    out = []
    for key, surface in sorted((k, v) for k, v in settings.items() if k.startswith("lod_hierrarchy.LOD0.surfaces.")):
        if surface.startswith("shell"):
            continue  # a pump's loose shell, which its clips keep out of sight (renderer.rifle_parts)
        out.append((surface, renderer.config_strings(files.file(
            f"material_instances/{settings[f'material_settings.{surface}.material_name']}.material").read_bytes())))
    return out


def textures(material):
    return [f"textures/{material['material.g_stage.effect.' + key + '.value']}.dds" for key in MAPS]


def body(bodies, game, model, clip):
    """The body's first level of detail held in `clip` (renderer.Surface each)."""
    root = f"models/{model}.skinned_model"
    parts, skin_of = [], {}
    for surface, material in surfaces(bodies, model):
        mesh = bodies.file(f"{root}/render/{surface}/converted_model")
        pos, normal, tangent, bitangent, uv, idx = renderer.mesh(mesh)

        def texture(key):
            name = material["material.g_stage.effect." + key + ".value"]
            return np.asarray(Image.open(bodies.file(f"textures/{name}.dds")).convert("RGBA"))

        parts.append(renderer.Surface(surface, pos, normal, tangent, bitangent, uv, idx,
                                      texture("texture_diffuse"), texture("texture_normal"),
                                      texture("texture_fresnel"), texture("texture_roughness")))
        skin_of[surface] = skins(mesh.read_bytes())
    bind = bind_pose(bodies.file(f"{root}/render/bind_pose").read_bytes())
    skeleton = renderer.config_strings(bodies.file(f"{root}/skeleton").read_bytes())["skeleton"]
    parent_of = parents(game(skeleton.removeprefix("resources/") + ".skeleton"))
    frames = bone_frames(bind, parent_of, clip_at_start(game(clip + ".b-spline"), game(clip + ".bones_names")))
    return pose(parts, skin_of, bind, frames)


def picture(parts, size, exposure, frame=CANVAS, across=CANVAS[0]):
    """The site's picture, or the same in another frame (a lobby cell), the site's frame `across`
    wide: the gun's box and its shadow scaled so, centred."""
    scale = across / CANVAS[0]
    size = (round(size[0] * scale), round(size[1] * scale))
    icon = renderer.render(parts, renderer.RIGHT, size, exposure=exposure)
    canvas = Image.new("RGBA", frame)
    canvas.paste(icon, ((frame[0] - size[0]) // 2, (frame[1] - round(4 * scale) - size[1]) // 2))
    return renderer.with_shadow(canvas, offset=(max(1, round(2 * scale)), max(1, round(3 * scale))),
                                blur=2.5 * scale)


# A square cell shown whole (the lists' 72 px tiles, which draw an icon at its own size): the site's
# frame this many times the cell's side wide, so the gun's middle (the receiver and magazine, where
# the paint shows most) fills the square and its muzzle and stock are cut off; across the square
# whole, a rifle was 72 px of a tile a weapon's 171 px icon fills (the owner, 2026-12-07: "icon too
# small").
SQUARE_ZOOM = 2.0


def lobby_width(side, circle):
    """The width the site's frame takes in a lobby cell: SQUARE_ZOOM times a square's side, or the
    width whose frame fits inside the circle the cell shows in."""
    return round(side * SQUARE_ZOOM) if circle is None else math.floor(circle * CANVAS[0] / math.hypot(*CANVAS))


def matched(parts, size, target):
    """The exposure that draws `parts` as bright as `target` (mean luma of the opaque pixels),
    measured on the finished picture as weapon-icons/render_icons.py's matched_icon."""
    exposure = 1.0
    for _ in range(8):
        actual = renderer.mean_luma(np.asarray(picture(parts, size, exposure)))
        if abs(actual - target) <= 1.0:
            return exposure
        exposure *= (target / max(actual, 1e-6)) ** 2.2
    raise ValueError(f"exposure did not converge: {target:.2f}, drawn {actual:.2f}")


def draw(job):
    name, paint, plain, clip, pistol, reference, roots, raw = job
    bodies = Files(roots, raw)
    game = lambda path: (Path(raw) / raw_name(path)).read_bytes()  # noqa: E731
    size = (114, 55) if pistol else (171, 73)
    target = renderer.mean_luma(np.asarray(Image.open(reference).convert("RGBA")))
    exposure = matched(body(bodies, game, plain, clip), size, target)
    parts = body(bodies, game, paint, clip)
    cells = {side: picture(parts, size, exposure, (side, side), lobby_width(side, circle))
             for _, side, circle in make_pack.SHEETS}
    return name, exposure, picture(parts, size, exposure), cells


def files_rs(out):
    """The icons' list for the server's include (src/icons.rs), as build_icons.py writes it."""
    paths = sorted(path.relative_to(out).as_posix() for path in out.rglob("*.webp"))
    (out / "files.rs").write_text(
        "// Built by srp-026g/scripts/wiki/build_icons.py; do not edit. The wiki's icons.\n"
        "files! {\n" + "".join(f'    "{path}" => "image/webp",\n' for path in paths) + "}\n")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--bodies", required=True)
    ap.add_argument("--record", required=True, type=Path)
    ap.add_argument("--stock", required=True)
    ap.add_argument("--patches", required=True)
    ap.add_argument("--list", default=str(LIST))
    ap.add_argument("--dbgrab", required=True)
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--out", required=True, type=Path)
    ap.add_argument("--lobby", type=Path)
    args = ap.parse_args()
    record = json.loads(args.record.read_text())
    donor_of = {live: donor for live, (_, donor) in record["items"].items()}
    roots = args.bodies.split(":")
    paints = make_pack.rows()
    game = archives(args.stock, offered(args.list), args.patches)
    with tempfile.TemporaryDirectory() as work:
        raw = Path(work)
        grab(args.dbgrab, game, [DICTIONARY, WEAPONS, SKELETONS], raw)
        dictionary = items(raw)
        jobs, clips = [], set()
        for row in paints:
            cfg_name, category = dictionary[row["weapon"]]
            clip = idle_clip((raw / raw_name(cfg_name)).read_bytes())
            clips.add(clip)
            reference = args.out / "items" / f"{row['weapon']}.webp"
            if not reference.is_file():
                sys.exit(f"{row['name']}: no picture of {row['weapon']} on the site ({reference})")
            jobs.append((row["name"], record["guns"][row["body"]]["model"],
                         record["guns"][donor_of[row["weapon"]]]["model"], clip, category == PISTOL,
                         str(reference), roots, str(raw)))
        # The maps no pack has, by their folders (a call a folder, not a file).
        files = Files(roots, raw)
        missing = set()
        for job in jobs:
            for model in job[1:3]:
                for _, material in surfaces(files, model):
                    for texture in textures(material):
                        try:
                            files.file(texture)
                        except FileNotFoundError:
                            missing.add(texture.rsplit("/", 1)[0] + "/")
        grab(args.dbgrab, game, sorted(clips) + sorted(missing), raw)
        out = args.out / "paints"
        drawn, cells = {}, {}
        with ProcessPoolExecutor(args.jobs) as pool:
            for name, exposure, image, lobby in pool.map(draw, jobs):
                drawn[name], cells[name] = image, lobby
                print(f"{name}: exposure {exposure:.2f}", flush=True)
    for old in out.glob("*.webp") if out.is_dir() else []:
        old.unlink()
    out.mkdir(parents=True, exist_ok=True)
    for name, image in sorted(drawn.items()):
        image.save(out / f"{name}.webp", "WEBP", lossless=True, quality=100, method=6, exact=True)
    files_rs(args.out)
    print(f"{out}: {len(drawn)} pictures")
    if args.lobby:
        args.lobby.mkdir(parents=True, exist_ok=True)
        for name, lobby in sorted(cells.items()):
            for side, image in lobby.items():
                image.save(args.lobby / f"{name}.{side}.png")
        print(f"{args.lobby}: {len(cells)} icons a cell size")


if __name__ == "__main__":
    os.environ.setdefault("OMP_NUM_THREADS", "1")
    main()
