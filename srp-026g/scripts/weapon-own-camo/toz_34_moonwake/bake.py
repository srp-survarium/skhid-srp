"""Fit the moon and both banks to the original LOD0, then bake the game's four maps."""
import io
import struct
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter

HERE = Path(__file__).resolve().parent


def surface_samples(mesh, size):
    """Barycentric reconstruction in the UV atlas. Mirrored islands share the side design."""
    for tri in mesh.triangles:
        uv = mesh.uv[tri] * size
        lower = np.floor(uv.min(0)).astype(int)
        upper = np.ceil(uv.max(0)).astype(int)
        x, y = np.meshgrid(np.arange(lower[0], upper[0]) + .5,
                           np.arange(lower[1], upper[1]) + .5)
        a, b, c = uv
        u, v = a - c, b - c
        det = u[0] * v[1] - u[1] * v[0]
        if abs(det) < 1e-8:
            continue
        w1 = ((x - c[0]) * v[1] - (y - c[1]) * v[0]) / det
        w2 = (u[0] * (y - c[1]) - u[1] * (x - c[0])) / det
        inside = (w1 >= 0) & (w2 >= 0) & (w1 + w2 <= 1)
        if not inside.any():
            continue
        bary = np.column_stack([w1[inside], w2[inside], 1 - w1[inside] - w2[inside]])
        texels = (y[inside].astype(int) % size, x[inside].astype(int) % size)
        yield texels, (bary @ mesh.position[tri]).T, (bary @ mesh.normal[tri]).T


def upper_bank(across, along, height, normal_y):
    """Narrow gold banks meeting on the upper surface, and a crescent at their source."""
    distance = np.clip((along - 442) / 794, 0, 1)
    envelope = np.sin(np.pi * distance) ** .42
    width = 3.2 + 5.2 * np.sin(np.pi * (1.6 * distance + .1)) ** 2
    width += 1.8 * np.cos(distance * np.pi * 4)
    line = np.clip(1.45 - abs(abs(across) - width) / .86, 0, 1)
    stroke = line * envelope * np.clip(normal_y * 2, 0, 1) * (height > 49)
    outer = np.hypot(across, along - 491)
    inner = np.hypot(across, along - 493.4)
    crescent = np.clip(5.3 - outer, 0, 1) * np.clip(inner - 3.8, 0, 1)
    return np.maximum(stroke, crescent * (height > 58) * (normal_y > .4))


def bake(mesh, artwork):
    size = mesh.diffuse.shape[0]
    paint = np.zeros_like(mesh.diffuse)
    glow = np.zeros((size, size, 3), np.uint8)
    used = np.zeros((size, size), bool)
    center = (mesh.position.max(0) + mesh.position.min(0)) / 2
    scale = 1222 / np.ptp(mesh.position[:, 2])
    for uv, (x, y, z), (nx, ny, _) in surface_samples(mesh, size):
        used[uv] = True
        along = 650 + (z - center[2]) * scale
        down = 180 - (y - center[1]) * scale
        side = artwork[(down * 4).astype(int), (along * 4).astype(int)].copy()
        side[:, 3] = side[:, 3] * np.clip((abs(nx) - .18) / .43, 0, 1)
        top = upper_bank(x * 1000, along, y * 1000, ny)
        crown = (top * 230 > side[:, 3])
        side[crown, :3] = [202, 180, 122]
        side[crown, 3] = 230 * top[crown]
        rgb = side[:, :3].astype(float)
        brass = (rgb[:, 0] > rgb[:, 2] + 24) & (rgb[:, 0] > 137)
        silver = (rgb[:, 1] > 121) & (rgb[:, 2] > rgb[:, 0] + 8)
        moon = np.hypot(along - 158, down - 181) < 47
        eye = np.hypot(along - 211, down - 139) < 5
        water = .29 + .27 * np.sin((along - 50) / 86) ** 4
        strength = np.where(moon, .68, water)
        strength[eye] = 1.
        strength[crown] = .66
        strength *= (brass | silver) * side[:, 3] / 255.
        light = strength[:, None] * [143, 222, 255]
        light[moon | eye] = strength[moon | eye, None] * [249, 218, 147]
        # Only the face owning the highest coverage writes shared texels.
        wins = side[:, 3] > paint[uv][:, 3]
        chosen = tuple(axis[wins] for axis in uv)
        paint[chosen] = side[wins]
        glow[chosen] = light[wins]

    distance, nearest = distance_transform_edt(~used, return_indices=True)
    edge = (~used) & (distance < 11)
    for layer in (paint, glow):
        layer[edge] = layer[nearest[0][edge], nearest[1][edge]]
    return paint, glow


def finish(mesh, paint, glow):
    base = mesh.diffuse[:, :, :3].astype('f4')
    luma = base @ np.array([.30, .59, .11], 'f4')
    wood = np.clip((base[:, :, 0] - base[:, :, 2] - 4) / 21, 0, 1)
    # Oxblood in the low grain, blued steel at the high points. Preserve the worn edges.
    tone = np.array([.68, .87, 1.10], 'f4') + wood[:, :, None] * np.array([.65, -.22, -.31], 'f4')
    stain = .19 * base + .81 * luma[:, :, None] * tone + [1, 2, 4]
    grain = luma - gaussian_filter(luma, 2)
    abrasion = np.clip((grain - 9) / 26, 0, 1)
    incisions = np.clip((24 - luma) / 17, 0, .7)
    noise = np.random.default_rng(34).normal(size=luma.shape).astype('f4')
    pitting = np.clip((gaussian_filter(noise, .85) - .47) * 2.8, 0, 1)
    wear = np.clip(.75 * abrasion + .5 * pitting + .56 * incisions, 0, 1)
    alpha = paint[:, :, 3].astype('f4') / 255 * (1 - wear)
    ink = paint[:, :, :3].astype('f4')
    gold = (ink[:, :, 0] - ink[:, :, 2] > 23) & (ink[:, :, 0] > 129)
    # Only the warm metal takes the hard specular. Ink over wood keeps its grain.
    brightness = np.clip(.76 + (luma - 34) / 185 + grain / 164 + noise * .035, .39, 1.09)
    color = ink * brightness[:, :, None]
    fresnel = np.where(gold[:, :, None], [108, 73, 34], [18, 26, 29])
    smooth = np.where(gold, 196, 99) + grain * .5
    maps = [('', stain, color, .96), ('_fmap', mesh.fresnel[:, :, :3], fresnel, .87),
            ('_smap', mesh.roughness[:, :, :3], smooth[:, :, None], .71)]
    for suffix, old, layer, opacity in maps:
        amount = alpha[:, :, None] * opacity
        texture = np.clip(old * (1 - amount) + layer * amount, 0, 255)
        yield suffix, Image.fromarray(texture.astype('u1'))
    lit = glow * (1 - wear[:, :, None])
    yield '_emission', Image.fromarray(lit.astype('u1'))


def dds(image, original):
    """Replace all ten DXT1 levels, keeping the native header and trailing flag."""
    source = original.read_bytes()
    levels, = struct.unpack_from('<I', source, 28)
    assert source[84:88] == b'DXT1' and levels == 10
    assert image.size == Image.open(original).size
    data = bytearray(source[:128])
    for _ in range(levels):
        encoded = io.BytesIO()
        image.save(encoded, format='DDS', pixel_format='DXT1')
        data.extend(encoded.getvalue()[128:])
        image = image.resize((image.width // 2, image.height // 2), Image.Resampling.LANCZOS)
    assert len(data) + 1 == len(source)
    return data + source[-1:]


def make_maps(mesh, original, maps, resvg):
    png = maps.parent / 'river.png'
    subprocess.run([resvg, '-z', '4', HERE / 'river.svg', png], check=True)
    design = np.array(Image.open(png).convert('RGBA'))
    for suffix, image in finish(mesh, *bake(mesh, design)):
        template = '' if suffix == '_emission' else suffix
        Path(f'{maps}{suffix}.dds').write_bytes(dds(image, Path(f'{original}{template}.dds')))
