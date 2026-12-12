"""Reproduce the three engravings on each of four models from the unpainted packs."""

import argparse
import dataclasses
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "weapon-icons"))
import renderer
from project import project

SCANS = {
    "beavers": (3, "0ba01e2aa7cee829f1f6f38402f70c1aab3212a41161fd10a680a7bb0aad271c"),
    "wolves": (5, "96575b9932e66c34be608fc4ec794772a022bc55e02918b97e5dcae9bec36b51"),
    "lynxes": (10, "4dd779bb6130d81051404fa72a42b82dbe2cbf3289d07f75317602e5167d5bc3"),
}
MODELS = ("socom16", "ash_12", "scar_h", "vssk")


def plates(scans, work):
    # librsvg resolves the clipped references relative to the SVG.
    (work / "notes").mkdir()
    for n, sha in SCANS.values():
        src = scans / f"Belarus-1992-Bill-{n}-Obverse.jpg"
        if hashlib.sha256(src.read_bytes()).hexdigest() != sha:
            raise ValueError(f"{src}: the outlines require the original scan")
        shutil.copyfile(src, work / "notes" / src.name)
        subprocess.run(["node", HERE / "engrave.js", str(n)], cwd=work, check=True)
        for side in ("near", "far", "recto", "verso", "crest"):
            file = work / f"{n}-{side}.svg"
            subprocess.run(["rsvg-convert", file, "-o", file.with_suffix(".png")], check=True)


def combine(parts):
    """The same material can cover multiple surfaces. Index connected components across them."""
    offset = 0
    faces = []
    for part in parts:
        faces.append(part.triangles.astype(int) + offset)
        offset += len(part.position)
    arrays = {k: np.vstack([getattr(part, k) for part in parts]) for k in ("position", "normal", "uv")}
    return dataclasses.replace(parts[0], **arrays, triangles=np.vstack(faces))


def materials(files, model):
    """Group surfaces by the exact material referenced in the settings."""
    root = Path(f"models/weapons/remodel_069/{model}/{model}.skinned_model")
    settings = renderer.config_strings((files / root / "settings").read_bytes())
    grouped = {}
    for part in renderer.right_handed(renderer.rifle_parts(files, root)):
        key = settings[f"material_settings.{part.name}.material_name"]
        if key.endswith("/scar_h_sight"):
            continue
        grouped.setdefault(key, []).append(part)
    for key, parts in grouped.items():
        mat = renderer.config_strings((files / f"material_instances/{key}.material").read_bytes())
        texture = mat["material.g_stage.effect.texture_diffuse.value"]
        # The SOCOM plate was drawn on the main surface, leaving its end dark.
        yield key, texture, parts[0] if model == "socom16" else combine(parts)


def bake(packs, scans, out, work):
    files = packs / "weapon-modules-34/files"
    subprocess.run(
        [
            "g++",
            "-std=c++20",
            "-O3",
            "-Wall",
            "-Wextra",
            "-fopenmp",
            HERE / "lacquer.cpp",
            "-lpng",
            "-o",
            work / "coat",
        ],
        check=True,
    )
    plates(scans, work)
    for model in MODELS:
        for _, texture, part in materials(files, model):
            name = Path(texture).name
            print(f"Painting {model} / {name}", flush=True)
            project(part, work)
            for animal, (n, _) in SCANS.items():
                dest = out / f"palesse_{model}_{animal}"
                dest.mkdir(parents=True, exist_ok=True)
                subprocess.run(
                    [work / "coat", str(n), name, files / "textures" / texture, dest / name],
                    cwd=work,
                    check=True,
                )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("packs", "scans", "out"):
        parser.add_argument("--" + arg, type=Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        bake(args.packs.resolve(), args.scans, args.out.resolve(), Path(work))
