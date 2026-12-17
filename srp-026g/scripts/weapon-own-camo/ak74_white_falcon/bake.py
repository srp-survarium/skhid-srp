"""Bake the two unmodified White Falcon plates onto the STK2 texture pages."""

import argparse
import ctypes as c
from pathlib import Path
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parents[1] / "weapon-icons"))
import paint_maps  # noqa: E402
import renderer  # noqa: E402

BASE = "ak74_tactical"
PATH = Path("models/weapons/remodel_069")
TEX = Path("textures/weapons") / BASE
PAGES = (1, 2, 3, 4, 6)


class Plate(c.Structure):
    _fields_ = [("pixels", c.c_void_p), ("width", c.c_int), ("height", c.c_int)]

    def __init__(self, path):
        data = np.asarray(Image.open(path).convert("RGB"))
        super().__init__(data.ctypes.data, data.shape[1], data.shape[0])
        self.data = data


def compile_maps(modules, assets, dest, pages):
    dest.mkdir(exist_ok=True, parents=True)
    story, wing = Plate(HERE / "frieze.png"), Plate(HERE / "wing.png")
    with tempfile.TemporaryDirectory() as work:
        lib = Path(work) / "material.so"
        subprocess.run(
            ["c++", "-std=c++17", "-O3", "-shared", "-fPIC", HERE / "lacquer.cpp", "-o", lib], check=True
        )
        bake = c.CDLL(str(lib)).project_lacquer
        grid_type = np.ctypeslib.ndpointer(np.float32, ndim=3, flags="C_CONTIGUOUS")
        map_type = np.ctypeslib.ndpointer(np.uint8, ndim=3, flags="C_CONTIGUOUS,WRITEABLE")
        bake.argtypes = [
            c.c_int,
            c.c_int,
            grid_type,
            map_type,
            map_type,
            map_type,
            c.POINTER(Plate),
            c.POINTER(Plate),
        ]
        bake.restype = None
        for n in pages:
            model = modules / PATH / BASE / (BASE + ".skinned_model")
            mesh = model / f"render/ak74_{n:02}_s/converted_model"
            pos, normals, _, _, uv, faces = renderer.right_handed_mesh(renderer.mesh(mesh))
            sources = [assets / TEX / f"{BASE}_{n:02}{suffix}.dds" for suffix in ("", "_smap", "_fmap")]
            maps = [np.array(Image.open(f).convert("RGB")) for f in sources]
            size = maps[0].shape[0]
            if not all(m.shape == (size, size, 3) for m in maps):
                raise ValueError(f"Inconsistent material dimensions for page {n}")
            grid = paint_maps.project(pos, normals, faces, uv, size)
            if n == 6:
                # The alternate shape occupies different islands of the same page.
                other = BASE + "_stock"
                mesh = (
                    modules
                    / PATH
                    / other
                    / (other + ".skinned_model")
                    / "render/ak74_06_s/converted_model"
                )
                pos, normals, _, _, uv, faces = renderer.right_handed_mesh(renderer.mesh(mesh))
                alt = paint_maps.project(pos, normals, faces, uv, size)
                alt[:, :, 6] += 100
                take = alt[:, :, 7] < grid[:, :, 7]
                grid[take] = alt[take]
            if grid.shape != (size, size, 8):
                raise ValueError(f"Unexpected UV grid shape {grid.shape}")
            bake(n, size * size, np.ascontiguousarray(grid), *maps, c.byref(story), c.byref(wing))
            for src, pixels in zip(sources, maps, strict=True):
                paint_maps.write_dds(src, dest / src.name, pixels)


def preview(modules, assets, maps, out, form):
    """Render from the compiled DDS assets, with unmodified game geometry and normals."""
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        for key, base in (("models", modules), ("material_instances", assets)):
            (root / key).symlink_to(base / key)
        (root / TEX).mkdir(parents=True)
        for file in (assets / TEX).glob("*.dds"):
            alt = maps / file.name
            (root / TEX / file.name).symlink_to(alt if alt.is_file() else file)
        parts = renderer.rifle_parts(root, PATH / form / (form + ".skinned_model"))
        for side, view in (("right", renderer.RIGHT), ("left", [[0, 0, -1], [0, 1, 0], [1, 0, 0]])):
            renderer.render(parts, view, (1910, 660), exposure=1.28, super_sample=2).save(
                out / f"{form}-{side}.png"
            )


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("packs", type=Path)
    cli.add_argument("output", type=Path)
    cli.add_argument("--pages", nargs="*", type=int, choices=PAGES, default=PAGES)
    cli.add_argument(
        "--preview",
        nargs="+",
        default=[],
        metavar="MODEL",
        help="render both sides of named variants, or 'all'",
    )
    args = cli.parse_args()
    modules = args.packs.resolve() / "weapon-modules-77/files"
    assets = args.packs.resolve() / "weapons-stk2-14/files"
    out = args.output.resolve()
    maps = out / "maps"
    forms = sorted(
        p.name for p in (modules / PATH).glob(BASE + "*") if (p / (p.name + ".skinned_model")).is_dir()
    )
    if not forms:
        cli.error(f"No {BASE} variants found in {modules}")
    selected = forms if args.preview == ["all"] else args.preview
    for form in selected:
        if form not in forms:
            cli.error(f"Unknown variant {form}")
    if args.pages:
        compile_maps(modules, assets, maps, args.pages)
    if selected:
        for n in PAGES:
            for suffix in ("", "_smap", "_fmap"):
                page = maps / f"{BASE}_{n:02}{suffix}.dds"
                if not page.is_file():
                    cli.error(f"Missing paint map {page}. Run a complete bake first.")
    for form in selected:
        preview(modules, assets, maps, out, form)
