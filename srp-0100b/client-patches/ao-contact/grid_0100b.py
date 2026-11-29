#!/usr/bin/env python3
"""0.100b's SSAO, stock and ao_contact, run from the shipped bytecode over a made-up room.

    python grid_0100b.py <stock 0.100b resources.db> <ao.sh bundle dir> <out dir>

No 0.100b client runs headless here (no camera script or replay path for that build), so this
runs the blobs themselves: the stock ssao_accumulation.ps/_0 and /_3, the bundle's
ssao_contact.ps, and the stock ssao_filter_upsample.ps after each (the temporal filter's spatial
part is the same nine taps), in dxbc_run.py, an interpreter of fxc's listings. The G-buffer is a
ray-cast room seen from 1.7 m (an uneven floor, walls, a ceiling, boxes, a pillar), 1248 x 720,
in the engine's target formats: $user$position R16_FLOAT linear depth, $user$normal
R10G10B10A2_UNORM view normals (Lambert azimuthal, decoded as skylight.ps decodes them), the
accumulator R16G16_FLOAT, the result R8G8_UNORM; the projection 90 degrees wide;
t_random_rotates is the db's engine/ssao_rotate; ao_parameters is level_03_day's (saturation 2,
radius scale 1.5).

It prints how much of a 3 x 3 and of a 2 x 2 tile the stock filter leaves on a flat wall, and
writes, in <out dir>: the occlusion as the lighting reads it (`ao-<case>.png`: the filtered x times
2.5, shown over 1.25 so the stock's brightening shows) and a lit frame (`frame-<case>.png`, 8-bit:
a textured albedo under sky light times the occlusion and a sun), for off (the pass cleared to
0.4), stock _0, stock _3 and contact. For each it prints the grid measure, of the frame and of the
occlusion alone: the power at the screen-fixed period-4 bins (the 15 bins (a W/4, b H/4) but the
mean, each with its 8 neighbours) per mille of the image's detail (its power at 1/16 cycle a pixel
and finer), the same for period 6 (the contact tile's 3 half-resolution pixels), the strongest
bin of each period over the median of the ring 3 bins around it, and the mean occlusion factor.
Needs numpy, dbgrab and fxc.sh (Wine); about 40 s.
"""
import hashlib
import os
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from dxbc_run import Program, Run  # noqa: E402

REPO = HERE.parents[2]
FXC = REPO / 'srp-026g' / 'shaders' / 'fxc.sh'
DBGRAB = Path(os.environ.get('DBGRAB', REPO / 'tools/re-kit/common/dbgrab/target/release/dbgrab'))
STOCK_DB = '160dc7180b3e89279570d087442c3ad867aa5fe25bb2bf7789a8f7aaea628409'
W, H = 1248, 720
HFOV = 90.0
SATURATION, RADIUS_SCALE = 2.0, 1.5


def winpath(p):
    return 'Z:' + str(p).replace('/', '\\')


def listing(blob, tmp):
    n = struct.unpack_from('<I', blob)[0]
    dxbc = tmp / 'x.dxbc'
    dxbc.write_bytes(blob[4 + 264 * n:])
    out = subprocess.run([str(FXC), '/nologo', '/dumpbin', winpath(dxbc)], capture_output=True, text=True, check=True)
    return Program(out.stdout)


def grab(db, needle, tmp):
    d = tmp / ('g' + hashlib.md5(needle.encode()).hexdigest())
    subprocess.run([str(DBGRAB), str(db), 'get', needle, str(d)], check=True, capture_output=True)
    files = sorted(d.iterdir())
    assert len(files) == 1, (needle, files)
    return files[0].read_bytes()


# ---- the scene -----------------------------------------------------------------------------------

RNG_LATTICE = np.random.default_rng(7).random((64, 64, 64))


def noise(p, scale):
    """Smooth value noise in [0, 1] over world positions (..., 3)."""
    q = p * scale
    i = np.floor(q).astype(int) % 64
    f = q - np.floor(q)
    f = f * f * (3 - 2 * f)
    out = 0
    for cx in (0, 1):
        for cy in (0, 1):
            for cz in (0, 1):
                w = (f[..., 0] if cx else 1 - f[..., 0]) * (f[..., 1] if cy else 1 - f[..., 1]) * \
                    (f[..., 2] if cz else 1 - f[..., 2])
                out = out + w * RNG_LATTICE[(i[..., 0] + cx) % 64, (i[..., 1] + cy) % 64, (i[..., 2] + cz) % 64]
    return out


def ground(x, z):
    """The floor: uneven ground, about 15 cm of bumps over a metre or two and 4 cm of rubble."""
    p = np.stack([x, np.full_like(x, 0.37), z], -1)
    return 0.15 * (noise(p, 0.7) - 0.5) + 0.04 * (noise(p, 3.1) - 0.5)


def scene():
    """Depth (view z) and view normals of a room with an uneven floor, and a world-space albedo."""
    tan_x = np.tan(np.radians(HFOV / 2))
    tan_y = tan_x * H / W
    x = (np.arange(W) + 0.5) / W * 2 - 1
    y = 1 - (np.arange(H) + 0.5) / H * 2
    dx, dy = np.meshgrid(x * tan_x, y * tan_y)
    d = np.stack([dx, dy, np.ones_like(dx)], -1)          # view rays, z = 1
    # camera: 1.7 m up, looking along +z and 12 degrees down; view -> world rotation
    pitch = np.radians(12)
    rot = np.array([[1, 0, 0], [0, np.cos(pitch), -np.sin(pitch)], [0, np.sin(pitch), np.cos(pitch)]])
    eye = np.array([0.3, 1.7, 0.0])
    wd = d @ rot.T
    best = np.full((H, W), np.inf)
    normal = np.zeros((H, W, 3))
    # planes: ceiling y=3.2, walls x=-2.5 / x=3, back z=14, behind z=-2
    planes = [((0, -1, 0), -3.2), ((1, 0, 0), -2.5), ((-1, 0, 0), -3.0), ((0, 0, -1), -30.0), ((0, 0, 1), -2.0)]
    for n, c in planes:
        n = np.array(n, float)
        den = wd @ n
        with np.errstate(all='ignore'):
            t = (c - eye @ n) / den
        hit = (den < 0) & (t > 0) & (t < best)
        best[hit], normal[hit] = t[hit], n
    # the floor, ray-marched up to the walls and bisected
    down = wd[..., 1] < 0
    ts = np.geomspace(0.3, 40, 240)
    lo = np.zeros((H, W))
    hi = np.full((H, W), np.inf)
    for a, b in zip(ts[:-1], ts[1:]):
        open_ = down & np.isinf(hi) & (b < best + 0.5)
        if not open_.any():
            continue
        pb = eye + wd[open_] * b
        below = pb[:, 1] < ground(pb[:, 0], pb[:, 2])
        idx = np.flatnonzero(open_)[below]
        lo.flat[idx], hi.flat[idx] = a, b
    found = np.isfinite(hi)
    a, b = lo[found], hi[found]
    dirs = wd[found]
    for _ in range(24):
        m = (a + b) / 2
        p = eye + dirs * m[:, None]
        below = p[:, 1] < ground(p[:, 0], p[:, 2])
        b = np.where(below, m, b)
        a = np.where(below, a, m)
    p = eye + dirs * b[:, None]
    e = 1e-3
    gx = (ground(p[:, 0] + e, p[:, 2]) - ground(p[:, 0] - e, p[:, 2])) / (2 * e)
    gz = (ground(p[:, 0], p[:, 2] + e) - ground(p[:, 0], p[:, 2] - e)) / (2 * e)
    fn = np.stack([-gx, np.ones_like(gx), -gz], -1)
    fn /= np.linalg.norm(fn, axis=-1, keepdims=True)
    closer = b < best[found]
    idx = np.flatnonzero(found)[closer]
    best.flat[idx] = b[closer]
    normal.reshape(-1, 3)[idx] = fn[closer]
    boxes = [((-2.5, -0.2, 4), (-1.3, 1.0, 5.5)), ((0.8, -0.2, 6.5), (2.0, 0.6, 7.3)),
             ((1.2, -0.2, 3.0), (1.6, 3.2, 3.4)), ((-0.6, -0.2, 9.0), (0.6, 1.4, 10.0)),
             ((2.2, -0.2, 9.5), (3.0, 2.0, 12.0)), ((-2.5, -0.2, 15), (-1.5, 2.5, 16.5)),
             ((0.5, -0.2, 19), (1.7, 0.9, 20.2)), ((-1.0, -0.2, 25), (0.2, 1.8, 26))]
    for lo_, hi_ in boxes:
        lo_, hi_ = np.array(lo_, float), np.array(hi_, float)
        with np.errstate(all='ignore'):
            t0, t1 = (lo_ - eye) / wd, (hi_ - eye) / wd
        tmin, tmax = np.minimum(t0, t1), np.maximum(t0, t1)
        near, far = tmin.max(-1), tmax.min(-1)
        hit = (near <= far) & (near > 0) & (near < best)
        axis = tmin.argmax(-1)
        sign = -np.sign(np.take_along_axis(wd, axis[..., None], -1)[..., 0])
        n = np.zeros((H, W, 3))
        np.put_along_axis(n, axis[..., None], sign[..., None], -1)
        best[hit], normal[hit] = near[hit], n[hit]
    world = eye + wd * best[..., None]
    depth = best                                            # view z (rays have z = 1)
    view_normal = normal @ rot                               # world -> view
    # albedo: plaster and ground noise in world space (the frame's own detail)
    albedo = 0.45 + 0.18 * noise(world, 1.3) + 0.06 * noise(world, 7.0) + 0.02 * noise(world, 31.0)
    sun = normal @ (np.array([0.35, 0.8, -0.45]) / np.linalg.norm([0.35, 0.8, -0.45]))
    return depth.astype(np.float32), view_normal.astype(np.float32), albedo.astype(np.float32), sun.astype(np.float32)


def encode_normal(n):
    """The inverse of the decode the shaders use: n = normalize(e g, -(1 - f/2)), e = enc 4 - 2."""
    m = np.stack([n[..., 0], n[..., 1], -n[..., 2]], -1)
    f = 2 * (1 - m[..., 2])
    g = np.sqrt(np.clip(1 - f / 4, 1e-6, None))
    e = m[..., :2] / g[..., None]
    enc = e / 4 + 0.5
    return np.concatenate([enc, np.zeros_like(enc)], -1).astype(np.float32)


# ---- the passes ----------------------------------------------------------------------------------

def projection():
    p = np.zeros((4, 4), np.float32)
    p[0, 0] = 1 / np.tan(np.radians(HFOV / 2))
    p[1, 1] = p[0, 0] * W / H
    near, far = 0.1, 1500.0
    p[2, 2], p[2, 3], p[3, 2] = far / (far - near), -near * far / (far - near), 1
    return p


def cbuffers():
    static = np.zeros((19, 4), np.float32)
    static[0:4] = projection()
    static[18] = (W, H, 1 / W, 1 / H)
    glob = np.zeros((3, 4), np.float32)
    glob[0] = (0.1, 1500, 10, 1 / 1500)
    glob[1] = (SATURATION, RADIUS_SCALE, 0, 0)
    return {'$Globals': glob, 'static_globals': static}


def pixels(w, h):
    x, y = np.meshgrid(np.arange(w) + 0.5, np.arange(h) + 0.5)
    pos = np.stack([x.ravel(), y.ravel(), np.full(x.size, 0.5), np.ones(x.size)], -1).astype(np.float32)
    tc = np.stack([pos[:, 0] / w, pos[:, 1] / h, np.zeros(x.size), np.zeros(x.size)], -1).astype(np.float32)
    return pos, tc


def accumulate(program, textures):
    w, h = W // 2, H // 2
    pos, tc = pixels(w, h)
    eye = np.zeros_like(tc)
    out = Run(program, w * h, {0: pos, 1: tc, 2: eye}, textures, cbuffers()).execute()[0]
    # $user$ssao_accumulator is R16G16_FLOAT
    out = out.reshape(h, w, 4)
    out[..., :2] = out[..., :2].astype(np.float16).astype(np.float32)
    out[..., 2:] = 0
    return out


def upsample(program, accumulator, position, raw=False):
    pos, tc = pixels(W, H)
    out = Run(program, W * H, {0: pos, 1: tc}, {'t_position': position, 't_ssao_accumulator': accumulator},
              cbuffers()).execute()[0][:, 0].reshape(H, W)
    # $user$ssao_accumulator_full_x is R8G8_UNORM
    return out if raw else np.round(np.clip(out, 0, 1) * 255) / 255


def filter_residue(program, period):
    """The stock filter over a flat wall 5 m away whose accumulator holds a pattern repeating every
    `period` half-resolution pixels in x and y: the largest departure of its output from the
    pattern's mean (in the occlusion's own units, the output times 2.5), before the 8-bit target."""
    rng = np.random.default_rng(period)
    tile = rng.random((period, period)).astype(np.float32)
    h, w = H // 2, W // 2
    acc = np.zeros((h, w, 4), np.float32)
    acc[..., 0] = (0.4 * (0.5 + 0.5 * np.tile(tile, (h // period, w // period)))).astype(np.float16)
    acc[..., 1] = 5.0
    position = np.zeros((H, W, 4), np.float32)
    position[..., 0] = 5.0
    out = upsample(program, acc, position, raw=True) * 2.5
    mean = (0.4 * (0.5 + 0.5 * tile.astype(np.float16).astype(np.float32))).mean() * 2.5
    return np.abs(out - mean).max(), 2.5 * 0.2 * (tile.max() - tile.min())


# ---- the measure and the pictures ----------------------------------------------------------------

def spectrum(img):
    return np.abs(np.fft.fft2(img - img.mean())) ** 2


def peaks(h, w, period):
    """The bins of a screen-fixed pattern repeating every `period` pixels (all but the mean)."""
    return [(round(b * h / period) % h, round(a * w / period) % w)
            for a in range(period) for b in range(period) if (a, b) != (0, 0)]


def grid(img, period):
    """Per mille of the image's detail (its power at 1/16 cycle a pixel and finer, either axis)
    that sits on the period's bins, each with its 8 neighbours."""
    f = spectrum(img)
    h, w = img.shape
    fy, fx = np.abs(np.fft.fftfreq(h))[:, None], np.abs(np.fft.fftfreq(w))[None, :]
    detail = np.maximum(fy, fx) >= 1 / 16
    picked = np.zeros_like(f, bool)
    for ky, kx in peaks(h, w, period):
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                picked[(ky + dy) % h, (kx + dx) % w] = True
    return 1000 * f[picked & detail].sum() / f[detail].sum()


def prominence(img, period):
    """The strongest of the period's bins over the median of the ring 3 bins around it."""
    f = spectrum(img)
    h, w = img.shape
    best = 0.0
    for ky, kx in peaks(h, w, period):
        ring = [f[(ky + dy) % h, (kx + dx) % w] for dy in range(-3, 4) for dx in range(-3, 4)
                if max(abs(dy), abs(dx)) == 3]
        best = max(best, f[ky, kx] / max(np.median(ring), 1e-30))
    return best


def png(path, img):
    img = np.clip(img, 0, 1)
    rgb = (np.repeat(img[..., None], 3, -1) if img.ndim == 2 else img)
    data = (rgb * 255 + 0.5).astype(np.uint8)
    raw = b''.join(b'\0' + row.tobytes() for row in data)
    h, w = data.shape[:2]

    def chunk(kind, body):
        return struct.pack('>I', len(body)) + kind + body + struct.pack('>I', zlib.crc32(kind + body) & 0xFFFFFFFF)
    path.write_bytes(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)) +
                     chunk(b'IDAT', zlib.compress(raw, 9)) + chunk(b'IEND', b''))


def main():
    if len(sys.argv) != 4:
        raise SystemExit(__doc__)
    db, bundle, out = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
    out.mkdir(parents=True, exist_ok=True)
    with open(db, 'rb') as fh:
        digest = hashlib.sha256()
        for chunk in iter(lambda: fh.read(1 << 24), b''):
            digest.update(chunk)
    if digest.hexdigest() != STOCK_DB:
        raise SystemExit('not the stock 0.100b resources.db')
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        stock = {q: listing(grab(db, f'ssao_accumulation.ps/_{q}', tmp), tmp) for q in (0, 3)}
        filt = listing(grab(db, 'ssao_filter_upsample.ps/', tmp), tmp)
        contact_path = next((bundle / 'overlay/shaders/sm_4_0/ssao_contact.ps').iterdir())
        contact = listing(contact_path.read_bytes(), tmp)
        dds = grab(db, 'textures/engine/ssao_rotate.dds', tmp)
    bgra = np.frombuffer(dds[128:128 + 64], np.uint8).reshape(4, 4, 4)
    rotate = (bgra[..., [2, 1, 0, 3]] / 255.0).astype(np.float32)
    depth, normal, albedo, sun = scene()
    position = np.zeros((H, W, 4), np.float32)
    position[..., 0] = depth.astype(np.float16)                  # $user$position: R16_FLOAT
    packed = np.round(encode_normal(normal) * 1023) / 1023         # $user$normal: R10G10B10A2_UNORM
    textures = {'t_position': position, 't_normal': packed.astype(np.float32), 't_random_rotates': rotate}
    for period in (3, 2):
        residue, swing = filter_residue(filt, period)
        print(f'ssao_filter_upsample.ps over a {period} x {period} tile: largest departure from its mean '
              f'{residue:.6f} (the tile swings {swing:.3f})')
    results = {'off': np.full((H, W), 1.0, np.float32)}
    for name, prog in (('stock_0', stock[0]), ('stock_3', stock[3]), ('contact', contact)):
        acc = accumulate(prog, textures)
        results[name] = upsample(filt, acc, position) * 2.5
    sky, sunlight = 0.55, 0.9
    print(f'{"case":8} {"frame p4":>9} {"frame p6":>9} {"ao p4":>8} {"ao p6":>8} {"peak p4":>8} {"peak p6":>8}'
          f' {"ao mean":>8}')
    for name, ao in results.items():
        lit = albedo * (sky * ao + sunlight * np.clip(sun, 0, None) * 0.5)
        frame = np.round(np.clip(lit, 0, 1) ** (1 / 2.2) * 255) / 255     # an 8-bit frame
        png(out / f'frame-{name}.png', frame)
        png(out / f'ao-{name}.png', np.clip(ao / 1.25, 0, 1))
        if name == 'off':
            print(f'{name:8} {grid(frame, 4):9.2f} {grid(frame, 6):9.2f} {"-":>8} {"-":>8} {"-":>8} {"-":>8}'
                  f' {ao.mean():8.3f}')
            continue
        print(f'{name:8} {grid(frame, 4):9.2f} {grid(frame, 6):9.2f} {grid(ao, 4):8.2f} {grid(ao, 6):8.2f}'
              f' {prominence(ao, 4):8.1f} {prominence(ao, 6):8.1f} {ao.mean():8.3f}')


if __name__ == '__main__':
    main()
