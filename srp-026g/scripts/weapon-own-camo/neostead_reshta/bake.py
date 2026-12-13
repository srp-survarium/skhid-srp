"""Project the two sides and crown of Рэшта onto the original UVs."""

import argparse
import io
from pathlib import Path
import sys
import tempfile

import numpy as np
from PIL import Image
from scipy import ndimage as ndi
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components

import printwork

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "weapon-icons"))
import renderer  # noqa: E402

MODEL = "models/weapons/remodel_069/neostead/neostead.skinned_model"
TEXTURES = "textures/weapons/shotguns/neostead"


def xyz(body):
    """Design coordinates along the silhouette, down and across, in millimetres."""
    return body.position[:, [2, 1, 0]] * [1000, -1000, 1000] + [315, 180, 0]


def components(p):
    _, idx = np.unique(np.round(xyz(p), 3), axis=0, return_inverse=True)
    links = idx[p.triangles]
    graph = coo_matrix(
        (np.ones(links.size), (links.ravel(), np.roll(links, 1, 1).ravel())), shape=(idx.max() + 1,) * 2
    )
    _, c = connected_components(graph, directed=False)
    ci = c[idx]
    return np.argsort(np.argsort(-np.bincount(ci), kind="stable"))[ci]


def surface(p):
    """At each texel, store position, normal, mesh component, overlap and distance to the UV island."""
    side = p.diffuse.shape[0]
    pos = xyz(p)
    ci = components(p)
    # Resolve coincident islands in favour of the outer shell.
    faces = p.triangles
    order = np.argsort(np.abs(pos[faces, 2].mean(1)), kind="stable")
    result = np.zeros((side, side, 9), np.float32)
    result[:, :, 6] = -1
    V = np.column_stack([pos, p.normal[:, [2, 1, 0]] * [1, -1, 1]])
    for face in faces[order]:
        tri = p.uv[face] * side
        a, b, c = tri
        mat = np.array([a - c, b - c]).T
        if abs(np.linalg.det(mat)) < 1e-8:
            continue
        x0, y0 = np.floor(tri.min(0)).astype(int)
        x1, y1 = np.ceil(tri.max(0)).astype(int)
        i, j = np.mgrid[y0:y1, x0:x1].reshape(2, -1)
        w0, w1 = np.linalg.solve(mat, np.stack([j, i]) + 0.5 - c[:, None])
        w = np.stack([w0, w1, 1 - w0 - w1], 1)
        mask = w.min(1) >= -1.0e-6
        i, j = i[mask], j[mask]
        old = result[i, j]
        texel = w[mask] @ V[face]
        result[i, j, :6] = texel
        result[i, j, 6] = ci[face[0]]
        result[i, j, 7] = np.maximum(
            old[:, 7], (old[:, 6] >= 0) & (np.linalg.norm(old[:, :3] - texel[:, :3], axis=1) > 1)
        )
    dist, ix = ndi.distance_transform_edt(result[:, :, 6] < 0, return_indices=True)
    result = result[tuple(ix)]
    result[:, :, 8] = dist
    return result


def sat(x):
    return np.clip(x, 0, 1)


def step(a, b, t):
    v = sat((t - a) / (b - a))
    return v * v * (3 - 2 * v)


def mix(a, b, f):
    return a + (b - a) * f[..., None]


def grain(rng, sz):
    a = Image.fromarray(rng.normal(0, 1, (sz, sz)).astype("f"))
    return np.asarray(a.resize((2048, 2048), Image.Resampling.BICUBIC))


def plate(work, name, x, y):
    # Bilinear, premultiplied samples, with a small low-pass at texel density.
    im = Image.open(work / (name + ".png")).convert("RGBa")
    a = np.asarray(im.resize((im.width * 2 // 3, im.height * 2 // 3), Image.Resampling.LANCZOS))
    uv = np.array([y * 4 - 0.5, x * 4 - 0.5])
    return np.stack([ndi.map_coordinates(ch, uv, order=1) for ch in a.transpose(2, 0, 1)], 1).astype("f")


def dds(dst, array, original):
    data = bytearray(original.read_bytes())
    # Match the game's exact DXT1 level layout and preserve its trailing settings flag.
    assert data[84:88] == b"DXT1" and data[28] == 10
    src = Image.open(original).convert("RGB")
    image = Image.fromarray(np.clip(array + 0.5, 0, 255).astype("uint8"))
    at = 128
    for _ in range(data[28]):
        buf = io.BytesIO()
        image.save(buf, format="DDS", pixel_format="DXT1")
        blocks = np.frombuffer(buf.getvalue()[128:], np.uint8).reshape(-1, 8)
        out = np.frombuffer(data, np.uint8, count=blocks.size, offset=at).reshape(-1, 8)
        changed = (
            (np.asarray(image) != np.asarray(src))
            .reshape(image.height // 4, 4, image.width // 4, 4, 3)
            .any(axis=(1, 3, 4))
            .ravel()
        )
        out[changed] = blocks[changed]
        at += blocks.size
        size = (image.width // 2, image.height // 2)
        image = image.resize(size, Image.Resampling.LANCZOS)
        src = src.resize(size, Image.Resampling.LANCZOS)
    assert at + 1 == len(data)
    dst.write_bytes(data)


def paint(files, work, out):
    (p,) = renderer.right_handed(renderer.rifle_parts(files, Path(MODEL)))
    assert p.name == "neostead_s" and p.diffuse.shape[:2] == (2048, 2048)
    atlas = surface(p)
    # Paint only the five largest connected pieces. Bleed into the unused margin for mipmaps.
    mask = (atlas[:, :, 8] < 11) & (atlas[:, :, 6] < 5)
    x, y, z, _, ny, nz, piece, shared, _ = atlas[mask].T
    d = np.abs(z)
    # The upper and lower boundaries roll over to meet the separate crown design.
    front = piece == 4
    top = piece == 1
    bridge = piece == 3
    tube = piece == 2
    body = piece == 0
    side = step(3, 14, d)
    crown = step(-0.28, -0.85, ny) * step(104, 72, y)
    crown *= np.where(top, step(29, 25, y), 1.0)
    crown *= np.where(tube, 0.0, 1.0)
    side *= 1 - crown
    side *= np.where(top, step(9.1, 10.3, d) * step(0, 0.68, nz * np.sign(z)), 1)
    side *= np.where(tube, step(17, 23, d) * step(80, 85, y) * step(105, 100, y), 1)
    side *= np.where(front, step(114, 120, y) * 0.12 + 0.85, 1)
    side *= np.where(body, step(7, 11, x) * step(264, 246, y), 1)
    side *= np.where((y > 175) & (y < 200), step(175, 190, y), 1)
    # Continue the note borders over the two top-facing arcs past the join.
    stripes = tube & (-ny > 0.13) & (x > 286) & (x < 640)
    side *= np.where(bridge, step(13, 20, d), 1.0)
    ink = np.zeros((len(x), 4), "f")
    for section, name in [(z > 0, "hare"), (z <= 0, "squirrels")]:
        sel = section & (side > 0)
        ink[sel] = plate(work, name, x[sel], y[sel]) * side[sel, None]
    sel = crown > 0
    ink[sel] += plate(work, "crown", x[sel], z[sel] + 35) * crown[sel, None]
    for sign, colour in [(1, [116, 188, 153]), (-1, [208, 110, 75])]:
        for j in [0, 1]:
            arc = 21.8 - 1.6 * j + 0.67 * np.sin(x * 0.068)
            rule = sat(1.7 - abs(z * sign - arc) * 2.2) * stripes * step(0.23, 0.66, -ny)
            pattern = step(0.16, 0.3, np.cos(x * 0.023)) if j else 0.75
            ink = mix(ink, np.array(colour + [255], "f"), rule * pattern * 0.8)
    rng = np.random.default_rng(9074212)
    raw = p.diffuse[:, :, :3].astype("f")
    luma = raw.mean(2)
    # Preserve the M2's baked contact shadows, actual abrasions and mould lines.
    detail = (luma - ndi.gaussian_filter(luma, 2.4))[mask]
    albedo = luma[mask]
    spec = p.roughness[:, :, :3].astype("f")
    shine = spec[mask].mean(1)
    low = grain(rng, 77)[mask]
    mid = grain(rng, 360)[mask]
    fine = grain(rng, 1600)[mask]
    scuff = 0.65 * low + 0.65 * mid + 0.32 * fine
    graininess = 1 + 0.026 * low + 0.035 * mid + 0.048 * fine
    contact = step(128, 197, y) * body + step(104, 131, y) * front + step(48, 9, x)
    scratch = step(4, 26, detail) * 0.7 + step(-6, -24, detail) * 0.36
    abrasion = step(1.11 - contact * 0.42, 2.4, scuff) * (0.66 + contact * 0.16)
    wear = sat(0.96 - scratch - abrasion - 0.09 * contact)
    # Slightly warm dark floor, with the old camouflage showing through the stain.
    base = np.array([16.0, 44.0, 44.0], "f") + (albedo - 29)[:, None] * 0.44
    base += ((low + mid) * 1.6 + detail * 0.32)[:, None]
    base = mix(base, np.array([29, 39, 42], "f") + (albedo - 30)[:, None] * 0.48, step(270, 510, x) * 0.7)
    base = mix(base, np.array([21, 30, 31], "f") + (albedo - 27)[:, None] * 0.72, tube.astype("f"))
    coverage = (1 - 0.09 * shared) * np.where(tube, 0.46, 0.91) * step(1, 16, albedo)
    # Exclude original fittings, small stamped marks and the grip cap.
    fitting = (
        body
        & (
            ((x - 25) ** 2 + (y - 90) ** 2 < 9**2)
            | ((x - 314) ** 2 + (y - 164) ** 2 < 7.7**2)
            | ((abs(x - 389) < 9) & (abs(y - 155) < 5))
            | (x < 8)
        )
    ) | (front & (x > 656))
    polished = step(46, 111, shine)
    coverage *= np.where(fitting, 0.0, 1.0)
    # An unprinted black rim where the finish turns under.
    cap = front & ((x > 652) | (x < 426))
    raw[mask] = mix(raw[mask], albedo[:, None] * np.array([0.78, 0.93, 0.95], "f"), cap.astype("f"))
    colour = mix(raw[mask], base, coverage)
    ink_strength = (0.94 - 0.25 * polished) * wear * step(1, 13, albedo) * ~fitting
    ink_strength *= np.where(tube, 0.76, 1)
    ink_strength *= np.where(front, 0.99, 1)
    shadow = np.clip(0.99 + 0.004 * (albedo - 32) + detail * 0.004, 0.5, 1.12)
    alpha = sat(ink[:, 3] / 255 * ink_strength)
    result = colour * (1 - alpha[:, None]) + ink[:, :3] * (ink_strength * shadow * graininess)[:, None]
    raw[mask] = result
    # A thin clear coat. The uninked field remains matte and the woven
    # highlights are burnished. Leave moulded hardware and nmap detail alone.
    resin = step(56, 158, result.mean(1)) * alpha
    lacquer = shine * 0.76 + 15 + resin * 49 + np.clip(low * 6 + mid * 3, -12, 12)
    spec[mask] = mix(spec[mask], lacquer[:, None], sat(coverage * 0.31 + alpha * 0.88) * wear)
    out.mkdir(parents=True, exist_ok=True)
    dds(out / "reshtam2.dds", raw, files / TEXTURES / "neostead_camo.dds")
    dds(out / "reshtam2_smap.dds", spec, files / TEXTURES / "neostead_smap.dds")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("files", "scans", "out"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        printwork.render(args.scans, work)
        paint(args.files, work, args.out)
