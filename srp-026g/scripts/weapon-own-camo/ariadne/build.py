"""Add the hand-painted ASh-12 to the three donor packs. See docs/notes/weapon-camo.md."""

import argparse
import hashlib
import json
import os
from pathlib import Path
from PIL import Image
import numpy as np
import shutil
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
SCRIPTS = HERE.parents[1]
sys.path.insert(0, str(SCRIPTS / "wiki"))
import render_paints as art
from render_paints import make_pack as camo

sys.path.insert(0, str(HERE.parent))
import painted  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[4] / 'release'))
import pack_manifest  # noqa: E402

MODEL = "models/weapons/remodel_069/ash_12/"
MATERIAL = "weapons/assault/ash_12/"
TABLE = "gameplay/weapon_modules.srpm"
ROW = next(row for row in camo.rows() if row["name"] == "camo_own_ash_12_ariadne")
BODY = ROW["body"]
ICONS = SCRIPTS.parent / "servers/web-server/wiki/icons"


def alias(table, base, painted):
    """SRPM v4, crates/weapon-modules/src/table.rs. Append one skin with the original spans and a new bare model string.
    Offsets in all sections are relative to their own section. No existing record moves within it.
    """
    header = struct.Struct("<4sH14I")
    magic, version, *counts = header.unpack_from(table)
    if (magic, version) != (b"SRPM", 4):
        raise ValueError("Expected SRPM v4")
    end = header.size + counts[0] * 84
    records = [table[i : i + 84] for i in range(header.size, end, 84)]
    ids = [struct.unpack_from("<H", r)[0] for r in records]
    if ROW["id"] in ids:
        raise ValueError("Ariadne already present")
    index = ids.index(base)
    record = bytearray(records[index])
    start, size = struct.unpack_from("<IH", record, 28)
    original = table[len(table) - counts[-1] + start :][:size]
    if (
        original != b"weapons/remodel_069/ash_12/ash_12_bare"
        or struct.unpack_from("<H", record, 6)[0] != index
    ):
        raise ValueError("Unexpected base appearance")
    struct.pack_into("<H", record, 0, ROW["id"])
    name = painted.encode()
    struct.pack_into("<IH", record, 28, counts[-1], len(name))
    counts[0] += 1
    counts[-1] += len(name) + 1
    return (
        header.pack(magic, version, *counts) + table[header.size : end] + record + table[end:] + name + b"\0"
    )


def advance(src, dst, added, replacements):
    """Hard-link the unchanged contents. Each new or changed path is written to a fresh inode."""
    pack = json.loads((src / "pack.json").read_text())
    ops = {op["path"]: op for op in pack["operations"]}
    if added.keys() & ops.keys() or not replacements.keys() <= ops.keys():
        raise ValueError("Unexpected pack inputs")

    def transfer(a, b):
        rel = Path(a).relative_to(src / "files").as_posix()
        if rel not in replacements:
            os.link(a, b)

    shutil.copytree(src / "files", dst / "files", copy_function=transfer)
    for path, data in (added | replacements).items():
        target = dst / "files" / path
        target.parent.mkdir(parents=True, exist_ok=True)
        with target.open("xb") as f:
            f.write(data)
        if path not in ops:
            ops[path] = {"op": "add_file", "path": path}
    pack["version"] = dst.name.rsplit("-", 1)[1]
    pack["description"] += " + ASh-12 Ariadne"
    pack["operations"] = [ops[p] for p in sorted(ops)]
    return pack


def versioned(packs, mods, uv, work):
    src = packs / "weapon-modules-32"
    decals = packs / "weapon-decal-uv-16"
    record = json.loads(src.with_suffix(".modules-069d.json").read_text())
    item, plain = record["items"][ROW["weapon"]]
    if plain != "ash_12":
        raise ValueError(plain)
    material = f"material_instances/{MATERIAL}ash_12.material"

    # The six-character basename preserves all binary config string offsets.
    def painted(data):
        return data.replace((MATERIAL + "ash_12\0").encode(), (MATERIAL + "thread\0").encode())

    def new_path(p):
        return p.replace(MODEL + "ash_12", MODEL.replace("ash_12", BODY) + BODY)

    added = {}
    for path in sorted((src / "files" / MODEL).rglob("*")):
        if path.is_file():
            rel = path.relative_to(src / "files").as_posix()
            added[new_path(rel)] = (
                painted(path.read_bytes()) if path.name == "settings" else path.read_bytes()
            )
    mat = (src / "files" / material).read_bytes()
    if mat.count((MATERIAL + "ash_12").encode()) != 4:
        raise ValueError("Unexpected ASh-12 material channels")
    added[material.replace("ash_12.material", "thread.material")] = mat.replace(
        (MATERIAL + "ash_12").encode(), (MATERIAL + "thread").encode()
    )
    for suffix in ("", "_nmap", "_smap", "_fmap", "_aoac"):
        for ext in (".dds", ".options"):
            source = src / "files" / "textures" / MATERIAL / ("ash_12" + suffix + ext)
            if ext == ".dds" and suffix != "_aoac":
                source = work / "textures" / source.name
            added["textures/" + MATERIAL + "thread" + suffix + ext] = source.read_bytes()
    gun = record["guns"][plain].copy()
    for key in ("model", "bare"):
        gun[key] = gun[key].replace(plain, BODY)
    record["guns"][BODY] = gun
    record["paints"][ROW["name"]] = [ROW["id"], BODY]
    table = alias((src / "files" / TABLE).read_bytes(), item, gun["bare"])
    record["table_bytes"] = len(table)
    record["files"] += len(added)
    mods.with_suffix(".modules-069d.json").write_text(json.dumps(record, indent=2) + "\n")
    module_pack = advance(src, mods, added, {TABLE: table})
    (mods / "pack.json").write_text(json.dumps(module_pack, indent=2) + "\n")
    # Identical surfaces use the exact same independent decal coordinates.
    pairs = {
        new_path(op["path"]): op
        for op in json.loads((decals / "pack.json").read_text())["operations"]
        if op["path"].startswith(MODEL)
    }
    if not pairs:
        raise ValueError("Missing ASh-12 decal charts")
    added = {p: (decals / "files" / op["path"]).read_bytes() for p, op in pairs.items()}
    uv_pack = advance(decals, uv, added, {})
    for op in uv_pack["operations"]:
        path = op["path"]
        if path in pairs:
            op.update(pairs[path], path=path)
            if hashlib.sha256((mods / "files" / path).read_bytes()).hexdigest() != op["base_sha256"]:
                raise ValueError(path)
    (uv / "pack.json").write_text(json.dumps(uv_pack, indent=2) + "\n")
    for model in ("model", "bare"):
        parts = art.renderer.rifle_parts(mods / "files", f"models/{gun[model]}.skinned_model")
        expected = np.asarray(Image.open(work / "textures/ash_12.dds").convert("RGBA"))
        if not all(np.array_equal(p.diffuse, expected) for p in parts):
            raise ValueError("Unpainted surface")
    return gun["model"]


def icons_and_items(args, work, mods, out, model):
    template = "gameplay/items/upgrades/camouflages/premium/camo_new_year.options"
    clip = "animations/single/weapons/ash_12/item/stand/3rd_view/idle"
    raw = work / "raw"
    subprocess.run(
        [
            args.game_data,
            "get",
            "--db",
            args.stock,
            "--out",
            raw,
            template,
            clip + ".b-spline",
            clip + ".bones_names",
            "animations/skeletons/weapons/ash_12/ash_12.skeleton",
        ],
        check=True,
    )
    for f in list(raw.rglob("*")):
        if f.is_file() and f.relative_to(raw).as_posix() != template:
            f.rename(raw / art.raw_name(f.relative_to(raw).as_posix()))
    roots = [mods / "files"]
    name, _, picture, cells = art.draw(
        (
            ROW["name"],
            model,
            "weapons/remodel_069/ash_12/ash_12",
            clip,
            False,
            ICONS / "items/ash_12.webp",
            roots,
            raw,
        )
    )
    picture.save(ICONS / "paints" / f"{name}.webp", "WEBP", lossless=True, quality=100, method=6, exact=True)
    art.files_rs(ICONS)
    old = args.packs / "weapon-own-camo-12"
    lobby = work / "lobby"
    lobby.mkdir()
    for row in camo.rows():
        i, j = camo.icon_cell(row["id"])
        for sheet, size in camo.SHEETS:
            target = lobby / f"{row['name']}.{size}.png"
            if row == ROW:
                cells[size].save(target)
            else:
                shutil.copyfile(old / f"icons/{sheet}/r{i:02}c{j:02}.png", target)
    subprocess.run(
        [
            sys.executable,
            HERE.parent / "make_pack.py",
            "--template",
            raw / template,
            "--icons",
            lobby,
            "--record",
            mods.with_suffix(".modules-069d.json"),
            "--out",
            out,
        ],
        check=True,
    )
    for f in old.rglob("*"):
        if (
            f.is_file()
            and f.name != "pack.json"
            and f.read_bytes() != (out / f.relative_to(old)).read_bytes()
        ):
            raise ValueError(f"Unrelated paint changed: {f}")


def bake(args, work):
    """work/textures/ash_12{,_nmap,_smap,_fmap}.dds: the paint's maps (bake.py)."""
    base = work / "base"
    src = args.packs / "weapon-modules-32/files"
    for folder in (MODEL, "textures/" + MATERIAL, "material_instances/" + MATERIAL):
        shutil.copytree(src / folder, base / folder)
    shutil.copytree(args.packs / "weapon-decal-uv-16/files" / MODEL, base / MODEL, dirs_exist_ok=True)
    subprocess.run(
        [sys.executable, HERE / "bake.py"], env=dict(os.environ, ARIADNE_WORK=str(work)), check=True
    )


def build(args, work):
    mods, uv, out = [
        args.packs / name for name in ("weapon-modules-33", "weapon-decal-uv-17", "weapon-own-camo-13")
    ]
    for target in (mods, uv, out, mods.with_suffix(".modules-069d.json")):
        if target.exists():
            raise FileExistsError(target)
    bake(args, work)
    model = versioned(args.packs, mods, uv, work)
    icons_and_items(args, work, mods, out, model)
    for pack in (mods, uv, out):
        pack_manifest.seal(pack)
        print(pack.name, hashlib.sha256((pack / "pack.json").read_bytes()).hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--packs", required=True, type=Path)
    parser.add_argument("--stock", required=True, type=Path)
    parser.add_argument("--game-data", default="srp-game-data")
    painted.options(parser)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        if args.retune:
            bake(args, Path(work))
            version, bundle = args.retune
            maps = painted.Material("thread", Path(work) / "textures/ash_12", ("", "_nmap", "_smap", "_fmap"))
            painted.retune(args.packs / f"weapon-modules-{version}/files", [(ROW, {MATERIAL + "ash_12": maps})], Path(bundle))
        else:
            build(args, Path(work))
