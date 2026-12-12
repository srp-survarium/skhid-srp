"""Ariadne. Bake the painted ceramic design onto the r93 Survarium UVs."""

import io
import struct
import subprocess
import numpy as np
from PIL import Image
from scipy import ndimage as ndi
from mesh import BASE, HERE, MAPS, WORK, OUT, raster, SUFFIXES


def clamp(x):
    return np.clip(x, 0, 1)


def mix(a, b, t):
    return a + (b - a) * t[..., None]


def emboss(x):
    return ndi.gaussian_filter(x, 1.05)


def plate(name, x, y):
    # Oversample vector artwork, then integrate four samples at the atlas texel.
    path = WORK / (name + ".png")
    subprocess.run(["resvg", "--zoom", "3", HERE / (name + ".svg"), path], check=True)
    pixels = np.asarray(Image.open(path).convert("RGBA"))
    h, w = pixels.shape[:2]
    total = np.zeros((*x.shape, 4), np.float32)
    for dx in [-0.7, 0.7]:
        for dy in [-0.7, 0.7]:
            rgb = pixels[
                (y * 3 + dy).astype(int).clip(0, h - 1), (x * 3 + dx).astype(int).clip(0, w - 1)
            ].astype("f")
            total[:, :, :3] += rgb[:, :, :3] * rgb[:, :, 3:]
            total[:, :, 3] += rgb[:, :, 3]
    total[:, :, :3] /= np.maximum(total[:, :, 3:], 1.0)
    total[:, :, 3] *= 1.0 / 1020
    return total


def write_dds(suffix, values):
    # Native textures have 10 levels ending at 4x4 and a game flag after the last block.
    # Preserve the header and trailer, even the original blocks outside the affected area.
    name = f"ash_12{suffix}.dds"
    dest = OUT / "textures" / name
    data = bytearray((BASE / MAPS / name).read_bytes())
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
    print(name, f"{offset - 128:,} bytes in blocks", flush=True)


def build():
    raster()
    (OUT / "textures").mkdir(exist_ok=True)

    def material(suffix):
        with Image.open(BASE / MAPS / ("ash_12" + suffix + ".dds")) as src:
            return np.array(src, dtype="f")

    x, y, z, nx, ny, nz, dist, hits = np.load(WORK / "atlas.npy", mmap_mode="r").transpose(2, 0, 1)
    color, gloss, fresnel = [material(s)[:, :, :3] for s in SUFFIXES[:3]]
    normal = material("_nmap")
    lum = color.mean(2)
    height, width = lum.shape
    rng = np.random.default_rng(814)

    def grain(scale):
        noise = rng.standard_normal((height // scale, width // scale), dtype=np.float32)
        return ndi.zoom(noise, scale, order=3) if scale > 1 else noise

    grain1, grain4, grain16, grain64 = [grain(s) for s in (1, 4, 16, 64)]
    clouds = 0.6 * grain64 + 0.4 * grain16 + 0.15 * grain4
    # Keep untouched rubber and hardware. Measure wear from the source material,
    # including the rubbed-through F0, along with mottled pigment loss at three scales.
    edge = lum - ndi.gaussian_filter(lum, 3.0)
    hot = clamp((fresnel.mean(2) - 12) / 40)
    scuff = clamp((np.abs(edge) - 4) / 19)
    mask = (dist < 12) & (z > 151) & (z < 1368) & (y > 179)
    mask &= ~(
        ((z - 957) ** 2 + (y - 277) ** 2 < 21**2)
        | ((z > 782) & (z < 858) & (y > 262) & (y < 297) & (np.abs(x) > 46))
    )
    mask &= ~((z > 250) & (z < 345) & (y > 300) & (y < 345) & (np.abs(x) > 45))
    mask &= ~((z > 973) & (y > 326))
    # Retain the inset about the centre, where the model's alternate part abuts the cover.
    mask &= ~((y < 197) & (z > 640) & (abs(x) < 36))
    # Art on the two flanks shares a common datum. The ribbon rolls over the
    # spine at z=206. Top and side overlap only where the ribbon runs straight.
    ink = plate("frieze", z, y)
    crown = plate("crown", z, x + 50)
    roof = (y <= 190) & (z < 637) & (np.abs(x) < 44)
    ink[roof] = crown[roof]
    del crown
    # The arch and the high crown are visible where the side drawing disappears.
    arch = (z > 638) & (z < 1112) & (y < 186) & (dist < 10) & (y > 75)
    stripe = z + 0.25 * (y - 90) - 881
    accents = arch & ((abs(stripe) < 6) | ((stripe > 9) & (stripe < 12)) | ((stripe < -10) & (stripe > -14)))
    ink[accents] = [167, 66, 38, 0.78]
    strand = arch & (abs(stripe) < 6)
    ink[strand] = [151, 48, 31, 0.91]
    back = arch & (z < 660) & (nz < -0.65)
    stars = plate("stars", 25 - x, y - 70)
    ink[back] = stars[back]
    del stars
    mask |= arch
    mask &= ~np.load(WORK / "isolate.npy")
    # Atmospheric blue-green slip washes into the original soot-black finish.
    soot = clamp(0.65 + 0.16 * clouds + 0.15 * np.sin(z / 130 + y / 87))
    ground = np.array([20, 43, 47], dtype="f") + (0.65 * (lum - 20) + 2.5 * clouds)[:, :, None]
    ground[arch] *= 0.73
    contact = clamp(
        np.exp(-(((z - 780) / 67) ** 2) - ((y - 450) / 66) ** 2)
        + 0.7 * np.exp(-(((z - 480) / 150) ** 2) - ((y - 560) / 43) ** 2)
        + 0.6 * np.exp(-(((z - 318) / 130) ** 2) - ((y - 190) / 23) ** 2)
    )
    chips = clamp(
        (0.36 * grain1 + 0.43 * grain4 + 0.3 * grain16 + 0.21 * grain64 + contact * 0.43 - 1.05) * 3
    )
    wear = mask * clamp(0.97 - 0.7 * hot - 0.58 * scuff - 0.85 * chips - 0.18 * contact + 0.06 * clouds)
    # Larger worn spots fade into the small flecks. Keep the centre of the eyes.
    abrasion = clamp((abs(clouds) * 0.34 + hot * 0.5 + contact * 0.38 + grain4 * 0.09 - 0.48) * 1.3)
    wear *= 1.0 - 0.7 * abrasion
    # Rubbed corners along the lower edge and front, fading into the game material.
    wear *= clamp((z - 151) / 8 + 0.5)
    wear *= clamp((1368 - z) / 95 + 0.24 + clouds * 0.1)
    wear *= clamp((624 - 0.34 * (z - 446) - y) / 40 + 0.32 + 0.1 * clouds)
    albedo = mix(color, ground, wear * soot)
    sides = clamp((abs(nx) - 0.13) * 2.5)
    alpha = ink[:, :, 3] * wear
    alpha *= np.where(arch | roof | (z > 990) | ((y < 204) & (z < 640)), 1.0, 0.22 + 0.78 * sides)
    alpha *= np.where(z > 955, clamp((1368 - z) * 0.01 + 0.12 * clouds), 1.0)
    pigment = ink[:, :, :3]
    ochre = clamp((pigment[:, :, 1] - 105) / 77) * clamp((pigment[:, :, 0] - pigment[:, :, 2]) / 60)
    cord = clamp((pigment[:, :, 0] - pigment[:, :, 1] - 70) / 55)
    tint = 0.78 + 0.12 * clouds + 0.045 * grain1 + 0.004 * edge + 0.002 * (lum - 27)
    tint *= 1.0 - 0.06 * ochre
    tint *= 0.94 + 0.07 * cord
    albedo = mix(albedo, pigment * tint[:, :, None], alpha)
    # Thicker pigment in the two small surviving eyes.
    eyes = (y > 381) & (y < 397) & (abs(abs(z - 505) - 54) < 14) & (pigment[:, :, 0] > 210)
    albedo[eyes] = pigment[eyes] * 0.86
    # Satin earths, smoother burnished ochre. Preserve the native chipped areas.
    sheen = mix(gloss, (gloss * 0.57 + 29 + (17 * ochre + 23 * cord + clouds * 7)[:, :, None]), alpha)
    foil = mix(fresnel, (fresnel * 0.42 + 5 + (17 * ochre + 3 * cord)[:, :, None]), alpha)
    # Tangent-space relief of the thick cord and scratched slip in DXT5nm.
    film = emboss(alpha * (0.24 + 0.3 * ochre + 0.74 * cord))
    dy, dx = np.gradient(film)
    normal[:, :, 3] -= dx * 58
    normal[:, :, 1] -= dy * 58
    print(
        "Luma percentiles (10 50 80 90 95 99)",
        np.round(np.percentile(albedo.mean(2)[hits != 0], [10, 50, 80, 90, 95, 99])),
        flush=True,
    )
    for suffix, data in zip(SUFFIXES, [albedo, sheen, foil, normal]):
        write_dds(suffix, data)


if __name__ == "__main__":
    build()
