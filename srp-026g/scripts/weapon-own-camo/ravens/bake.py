"""Project six side drawings to the original material islands and write diffuse and gloss maps."""

import argparse
import io
from pathlib import Path
import struct
import subprocess
import sys

import numpy as np
from PIL import Image
from scipy import ndimage as ndi

import plates

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "weapon-icons"))
import renderer  # noqa: E402

# Model, plate and end of paint in design coordinates.
DESIGNS = (
    ("ak_12", plates.roots, 1081),
    ("scar_h", plates.twins, 1136),
    ("svd", plates.cloth, 1067),
    ("svu_a", plates.ember, 1024),
    ("pkp_pecheneg", plates.ferry, 944),
    ("vssk", plates.tide, 1550),
)


def bounds(parts):
    pts = np.concatenate([q.position[np.unique(q.triangles)] for q in parts])
    return (pts.max(0) + pts.min(0)) / 2, min(
        0.94 * np.array([1600, 680]) / np.ptp(pts, axis=0)[[2, 1]]
    )


def group(parts):
    return {
        name: [p for p in parts if p.maps[0] == name]
        for name in dict.fromkeys(p.maps[0] for p in parts)
    }


def atlas(surfs, mid, scale):
    """Project the design into each UV island, with a ten pixel gutter for mipmaps."""
    h, w = surfs[0].diffuse.shape[:2]
    canvas = np.zeros((h, w, 3), np.float32)
    for p in surfs:
        data = ((p.position - mid) * [scale, -scale, scale] + [mid[0] * scale, 340, 800])[
            :, [2, 1, 0]
        ]
        for tri in p.triangles[np.argsort(abs(p.normal[p.triangles, 0].mean(1)), kind="stable")]:
            a, b, c = p.uv[tri] * [w, h]
            mat = np.array([a - c, b - c]).T
            if abs(np.linalg.det(mat)) < 1e-8:
                continue
            x0, y0 = np.floor(np.minimum.reduce([a, b, c])).astype(int)
            x1, y1 = np.ceil(np.maximum.reduce([a, b, c])).astype(int)
            iy, ix = np.mgrid[y0:y1, x0:x1]
            f, g = np.linalg.inv(mat) @ (np.vstack([ix.ravel(), iy.ravel()]) + 0.5 - c[:, None])
            mask = (f >= 0) & (g >= 0) & (f + g <= 1)
            i, j = iy.ravel()[mask] % h, ix.ravel()[mask] % w
            f, g = f[mask], g[mask]
            canvas[i, j] = np.stack([f, g, 1.0 - f - g], 1) @ data[tri]
    empty = canvas[:, :, 0] == 0
    dist, idx = ndi.distance_transform_edt(empty, return_indices=True)
    fill = empty & (dist < 10)
    canvas[fill] = canvas[tuple(idx[:, fill])]
    return canvas


def clip(x):
    return np.clip(x, 0, 1)


def mix(a, b, x):
    return a + (b - a) * x[..., None]


def write_dds(src, dest, values):
    dest.parent.mkdir(parents=True, exist_ok=True)
    # Native textures have 10 levels ending at 4x4 and a game flag after the last block.
    # Preserve the header and trailer, even the original blocks outside the affected area.
    data = bytearray(src.read_bytes())
    fourcc = data[84:88].decode()
    bs = {"DXT1": 8, "DXT5": 16}[fourcc]
    mode = "RGB" if bs == 8 else "RGBA"
    old = Image.open(io.BytesIO(data)).convert(mode)
    new = Image.fromarray(np.rint(values).clip(0, 255).astype("uint8"))
    assert new.mode == mode and old.size == new.size
    offset = 128
    for _ in range(struct.unpack_from("<I", data, 28)[0]):
        encoded = io.BytesIO()
        new.save(encoded, format="DDS", pixel_format=fourcc)
        blocks = np.frombuffer(encoded.getvalue(), np.uint8, offset=128).reshape(-1, bs)
        keep = (
            np.all(np.asarray(new) == np.asarray(old), axis=2)
            .reshape(new.height // 4, 4, new.width // 4, 4)
            .all((1, 3))
            .ravel()
        )
        original = np.frombuffer(data, np.uint8, count=blocks.size, offset=offset).reshape(-1, bs)
        original[~keep] = blocks[~keep]
        offset += blocks.size
        size = (new.width // 2, new.height // 2)
        new = new.resize(size, Image.Resampling.LANCZOS)
        old = old.resize(size, Image.Resampling.LANCZOS)
    assert offset == len(data) - 1, (offset, len(data))
    dest.write_bytes(data)


def render(files, p, coords, plate, folder, limit):
    k = p.maps[0]

    use = (coords[:, :, 0] > 0) & (coords[:, :, 0] < limit + 22)
    if not use.any():
        return
    rng = np.random.default_rng(551)
    x, y = coords[use, :2].T
    X = (x * 3).astype("i").clip(1, 4798)
    Y = (y * 3).astype("i").clip(1, 2038)
    ink = sum(plate[Y + v, X + u].astype("f") for u, v in [(0, 0), (0, 1), (1, 0), (1, 1)]) * 0.25

    def original(i):
        return files / "textures" / (p.maps[i] + ".dds")

    raw = np.array(Image.open(original(0)).convert("RGB"), dtype="f")
    base = raw[use]
    L = raw.mean(2)
    light = L[use]
    detail = light - ndi.gaussian_filter(L, 2.1)[use]
    h, w = use.shape

    def grit(octave):
        a = rng.standard_normal((h // octave, w // octave), dtype="f")
        return (a if octave == 1 else ndi.zoom(a, octave, order=1))[use]

    grain = grit(1)
    mottle = grit(4)
    cloud = grit(32)
    rough = 0.40 * grain + 0.39 * mottle + 0.27 * cloud
    chip = clip((rough + 0.013 * np.maximum(detail, 0) - 1.04) * 3.2)
    contact = clip((y - 374) / 115) + 0.4 * clip((x - 1090) / 200)
    a = clip(
        0.973
        - 0.085 * contact
        + 0.044 * cloud
        - 0.87 * chip
        - 0.63 * clip((detail - 13) / 30)
        - 0.54 * clip((light - 104) / 65)
    )
    a *= clip((limit + 14 - x) / 31) * ink[:, 3] / 255
    a *= 0.48 + 0.52 * clip((light - 1) / 17)
    al = ink[:, :3]
    tint = clip(0.85 + 0.044 * rough + 0.037 * cloud + 0.0051 * detail + 0.0015 * (light - 45))
    pigment = al * tint[:, None] + (grain * 3.1 + cloud * 2.7 + 0.35 * detail)[:, None]
    raw[use] = mix(base, pigment, a)
    write_dds(original(0), folder / "textures" / (k + ".dds"), raw)
    del raw
    sheen = np.array(Image.open(original(1)).convert("RGB"), dtype="f")
    gold = clip((al[:, 0] - al[:, 2]) / 102) * clip((al[:, 1] - 80) / 52)
    sheen[use] = mix(
        sheen[use], sheen[use] * 0.52 + (29 + 6 * mottle + 31 * gold + al[:, 1] * 0.047)[:, None], a
    )
    write_dds(original(1), folder / "textures" / (k + "_smap.dds"), sheen)


def materials(files, model):
    path = Path("models/weapons/remodel_069") / model / (model + ".skinned_model")
    conf = renderer.config_strings((files / path / "settings").read_bytes())
    parts = renderer.right_handed(renderer.rifle_parts(files, path))
    for p in parts:
        p.material = conf[f"material_settings.{p.name}.material_name"]
        data = renderer.config_strings(
            (files / "material_instances" / (p.material + ".material")).read_bytes()
        )
        p.maps = [
            data[f"material.g_stage.effect.texture_{channel}.value"]
            for channel in ("diffuse", "roughness")
        ]
    return parts


def bake(files, out):
    for model, draw, limit in DESIGNS:
        print(model, flush=True)
        folder = out / model
        folder.mkdir(exist_ok=True, parents=True)
        plates.paint(draw, folder / "art.svg")
        subprocess.run(
            ["resvg", "--zoom", "3", folder / "art.svg", folder / "plate.png"], check=True
        )
        plate = np.array(Image.open(folder / "plate.png").convert("RGBA"))
        parts = materials(files, model)
        mid, scale = bounds(parts)
        for surfs in group(parts).values():
            render(files, surfs[0], atlas(surfs, mid, scale), plate, folder, limit)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", type=Path, help="Input weapon-modules pack's files directory")
    parser.add_argument("out", type=Path, help="Work directory for maps and plates")
    args = parser.parse_args()
    bake(args.files, args.out)
