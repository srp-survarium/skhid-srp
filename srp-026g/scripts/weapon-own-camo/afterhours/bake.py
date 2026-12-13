"""Rebuild the approved After Hours maps from the plain materials and final mesh charts."""

import argparse
from pathlib import Path
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image
from scipy import ndimage as ndi

from collection import DESIGNS

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parents[1] / "weapon-icons"))
import renderer  # noqa: E402
from paint_maps import mix, project, unit, write_dds  # noqa: E402


def surfaces(modules, decals, model, materials):
    """Fit the entire silhouette to the 1600 by 680 artboard before grouping shared UVs."""
    root = Path("models/weapons/remodel_069") / model / (model + ".skinned_model")
    settings = renderer.config_strings((modules / root / "settings").read_bytes())
    grouped = {material: [] for material in materials}
    bounds = []
    for key, name in sorted(settings.items()):
        if not key.startswith("lod_hierrarchy.LOD0.surfaces."):
            continue
        material = settings[f"material_settings.{name}.material_name"]
        mesh = renderer.right_handed_mesh(renderer.mesh(decals / root / "render" / name / "converted_model"))
        bounds.append(mesh[0])
        if material in grouped:
            grouped[material].append(mesh)
    vertices = np.vstack(bounds)
    span = np.ptp(vertices, axis=0)
    scale = min(1504 / span[2], 639.2 / span[1])
    center = (vertices.min(0) + vertices.max(0)) / 2
    for material, parts in grouped.items():
        assert parts, material
        data = (modules / f"material_instances/{material}.material").read_bytes()
        config = renderer.config_strings(data)
        files = []
        for channel in ("diffuse", "roughness", "fresnel", "normal"):
            texture = config[f"material.g_stage.effect.texture_{channel}.value"]
            files.append(modules / f"textures/{texture}.dds")
        with Image.open(files[0]) as image:
            size = image.width
            assert size == image.height
        # The parts in one atlas use one index space. Keep the renderer's surface order.
        faces = []
        offset = 0
        for vertices, _, _, _, _, triangles in parts:
            faces.append(triangles.astype("i") + offset)
            offset += len(vertices)
        pos = (np.vstack([part[0] for part in parts]) - center) * scale
        pos = pos[:, [2, 1, 0]] * [1, -1, 1] + [800, 340, 0]
        normals = np.vstack([part[1] for part in parts])[:, [2, 1, 0]] * [1, -1, 1]
        uv = np.vstack([part[4] for part in parts])
        yield material, files, project(pos, normals, np.vstack(faces), uv, size)


def plates(n, work):
    subprocess.run(["node", HERE / (n + ".mjs")], cwd=work, check=True)
    for k in ["left", "right", "deck"] + (["reflection"] if n == "jackhammer" else []):
        subprocess.run(["resvg", "--zoom", "4", work / (k + ".svg"), work / (k + ".png")], check=True)


def bake(n, i, grid, files, work, out, stem):
    x, y, z, _, ny, nz, p, dist = grid.transpose(2, 0, 1)
    rng = np.random.default_rng(7633 + i)

    def noise(s):
        q = rng.standard_normal([d // s for d in x.shape], dtype="f")
        return ndi.zoom(q, s, order=3) if s != 1 else q

    a, b, c, d, e = map(noise, (1, 4, 16, 64, 128))
    cloud = 0.48 * c + 0.36 * d + 0.22 * e
    ink = np.zeros((*x.shape, 4), "f")
    jitter = 0.1 * a + 0.09 * b + 0.11 * c
    j2 = 0.13 * noise(1) + 0.14 * noise(4) + 0.09 * noise(16)

    def paint(m, plate, u=x, v=y):
        m = m & (dist < 10)
        if not m.any():
            return
        tex = np.array(Image.open(work / (plate + ".png")).convert("RGBA"))
        xx, yy = (u[m] + jitter[m]) * 4, (v[m] + j2[m]) * 4
        h, w = tex.shape[:2]
        t = np.zeros((len(xx), 4), "f")
        for su, sv in ((-0.58, -0.58), (0.58, -0.58), (-0.58, 0.58), (0.58, 0.58)):
            t += tex[(yy + sv).astype(int).clip(0, h - 1), (xx + su).astype(int).clip(0, w - 1)]
        ink[m] = t * 0.25

    facing = 0.28 + 0.72 * unit((abs(nz) - 0.04) * 1.6)
    # Component numbers are ranks in each atlas, fixed by the input decal pack.
    # The deck is a separate print across the top, aligned to the model's centre line; `center` is that
    # line across the gun in the right-handed frame (renderer.right_handed).
    if n == "rpk":
        center = 13.25
        surface = np.isin(p, [1, 2, 3, 4, 6, 10, 20, 23, 26]) if i == 0 else (p >= 0)
        deck = (p == 1) & (ny < -0.27) & (y < 154) if i == 0 else (p == 0) & (ny < -0.62) & (y < 215)
        focus = (p == 2) if i == 0 else (p == 0)
        facing[focus] = np.maximum(facing[focus], 0.74)
        if i == 0:
            surface &= (p != 4) | ((x < 1007) & (x > 957))
        if i == 1:
            facing[(x > 730) & (y < 167)] *= 0.78
    elif n == "jackhammer":
        center = 0
        surface = np.isin(p, [0, 1, 2, 3, 4, 9, 10, 13]) if i == 0 else p == 0
        deck = ((ny < -0.62) & (y < 240) & (x < 600) & surface) if i == 0 else p < 0
        focus = (p == 3) | (p == 4) | (p == 10) | (p == 13) if i == 0 else p == 0
        if i == 0:
            facing[focus] = 0.99
            facing[p == 1] = 0.78
    elif n == "kriss_vector":
        center = -7.6
        surface = [np.isin(p, [0, 2]), p == 0, np.isin(p, [0, 21, 22])][i]
        deck = surface & (ny < -0.63) & (y < 184) & (x > 184) & (x < 1028)
        focus = surface & (y > 193)
        if i == 1:
            facing[:] = 0.94
    else:
        raise ValueError(n)
    paint(surface & (z < center) & ~deck, "left")
    paint(surface & (z >= center) & ~deck, "right")
    paint(deck, "deck", x, z - center + 150)
    if n == "jackhammer" and i == 1:
        paint(surface, "reflection")
    facing[deck] = 1.0
    pigments = ink[:, :, :3]
    raw, sm, fm, normal = [
        np.array(Image.open(f).convert("RGBA" if j == 3 else "RGB"), dtype="f") for j, f in enumerate(files)
    ]
    r, g, blue = pigments.transpose(2, 0, 1)
    # Separate the highlights, gilt and enamel for the material response.
    pale = unit((g - 117) / 76) * unit((blue - 88) / 60)
    gilt = unit((r - g - 19) / 37) * unit((g - 86) / 58)
    enamel = unit((r - g - 48) / 52) * unit((136 - g) / 67)
    lum = raw.mean(2)
    edge = lum - ndi.gaussian_filter(lum, 2.1)
    chipping = unit((fm.mean(2) - 34) / 86)
    scratches = unit((abs(edge) - 8) / 22)
    wear = unit((1 - facing) * 0.45 + chipping * 0.54 + scratches * 0.55)
    holes = unit((0.32 * a + 0.39 * b + 0.34 * c + 0.13 * d + 0.68 * wear - 1.10) * 4)
    fade = unit((0.65 * abs(cloud) + 0.26 * b + wear * 0.64 - 0.70) * 1.24)
    coverage = unit(1.02 - 0.82 * holes - 0.66 * chipping - 0.53 * scratches - 0.58 * fade)
    coverage[focus] = 0.23 + 0.77 * coverage[focus]
    level = facing * coverage * (ink[:, :, 3] / 255.0)
    tint = (
        0.829
        + 0.071 * cloud
        + 0.034 * a
        + 0.019 * b
        + 0.004 * edge
        + 0.001 * lum
        + 0.044 * gilt
        + 0.03 * pale
    )
    if n == "jackhammer":
        tint -= 0.11 * unit(np.sin(1.9 * x + 0.86 * y + 0.9 * z) * np.sin(2 * y - 0.83 * x + z) - 0.24)
    visible = level[dist == 0]
    print(n, i, "coverage", round(float((visible > 0.4).mean()), 3), flush=True)
    color = mix(raw, pigments * tint[:, :, None], level)
    satin = mix(sm, 0.34 * sm + (38 + 26 * pale + 66 * gilt + 13 * enamel + 7 * cloud)[:, :, None], level)
    metal = mix(fm, 0.28 * fm + (7 + 15 * pale + 35 * gilt + 2 * cloud)[:, :, None], level)
    relief = ndi.gaussian_filter(level * (0.26 + 0.4 * pale + 0.75 * gilt + 0.35 * enamel), 0.95)
    dy, dx = np.gradient(relief)
    normal[:, :, 3] -= dx * 84 * (level > 0)
    normal[:, :, 1] -= dy * 84 * (level > 0)

    for f, suffix, values in zip(
        files, ("", "_smap", "_fmap", "_nmap"), (color, satin, metal, normal), strict=True
    ):
        write_dds(f, out / (stem + suffix + ".dds"), values)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("modules", type=Path)
    parser.add_argument("decals", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for model, (_, materials) in DESIGNS.items():
        with tempfile.TemporaryDirectory() as temp:
            work = Path(temp)
            plates(model, work)
            charts = surfaces(args.modules / "files", args.decals / "files", model, materials)
            for i, (material, files, grid) in enumerate(charts):
                bake(model, i, grid, files, work, args.out, materials[material])


if __name__ == "__main__":
    main()
