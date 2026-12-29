#!/usr/bin/env python3
"""weapon_camo.py: the `_aoac` textures that let a weapon wear an armour camouflage.

usage: python3 -I weapon_camo.py <bundle> <aoac .options> <out folder>
           [--textures <folder>] [--keep <list> | --skip <list>] [--pack <id>@<version>]
           [--previews <folder> --camo <camouflage .dds>] [--models <list>]

<bundle>        port-modules' bundle (../weapon-modules/make_pack.sh), or a weapon-modules pack seen
                as one (make_packs.sh): overlay/ the files at their game paths, modules-069d.json the
                record of the port (each gun's whole body and its bare one)
<aoac .options> a stock _aoac texture's .options, copied beside every mask
<out folder>    gets textures/<texture>_aoac.dds and .options for every texture a whole body draws;
                must not exist yet
--textures      game files at their game paths with the plain textures the bundle lacks (an earlier
                port's pack holds them: weapons-069's)
--keep, --skip  a file of game paths (textures/..._aoac.dds), one a line: only the masks it names,
                or all but those (the masks an earlier port's pack holds are that pack's)
--pack          the out folder is a content pack (release/content.tsv's kind `pack`): files/<path>
                and pack.json, an add_file for each
--models        a file of models (weapons/...), one a line, instead of the port's record: guns with
                no bare body, nothing of which a fit replaces (metro-weapons-camo; the bundle is then
                overlay/ alone)
--previews      also writes <texture>.png there: the plain texture, the mask and the texture as
                the game's bake makes it with --camo

Which texels are painted (docs/notes/weapon-camo.md, "Where the paint goes"): the whole gun. Bare
are only
- a part a fit replaces (a surface of the whole body that the bare body lacks: a muzzle device,
  detachable sights, a barrel nut, the Glock 17's barrel), as every fitted module is drawn plain;
  the gun's own parts of the kinds a weapon wears for its look (its handguard, pistol grip,
  magazine, stock: a module of modules_069/forends_handguards, pistolgrips, mags, buttstocks;
  docs/notes/weapon-parts.md) are such parts too and are painted, as the gun's own look;
- cartridges: a texture under weapons/ammo/ or of AMMO's, and the texels of the triangles on a cartridge's bone
  (the rounds seen in a magazine are on the magazine's bone and drawn with the same texels).
A texture is one mask for everything that draws it. Where a replaced part and the body use the
same texels, they are painted; a replaced part that shares a quarter of its texels with its gun's
body or more is painted whole, not in patches (the 9A-91's and the VSK-94's suppressor, drawn
with the texels of the receiver's cover). A texture several guns draw is painted wherever one of
them paints it.

The engine bakes a camouflage into a surface's textures (camouflage_decal_texture_type_baker_cook,
bake_decal_composition.ps) only when `<diffuse>_aoac.dds` loads beside the diffuse:
    c = lerp(diffuse, camo(uv * scale), 1 - aoac.G)       G: 1 bare, 0 painted
    c = overlay(c, aoac.B)                                B: 0.5 changes nothing
    c = c * aoac.R                                        R: 1 changes nothing
On a painted part B carries the plain texture's fine shading (scratches, edges) and R its broad
shading, so the camouflage keeps the part's wear and shape; elsewhere G is 1, B 0.5 and R 1: the
bake leaves the texture as it is. A texture with nothing painted gets such a mask too, so every
surface of a camouflaged weapon finds its `_aoac` (a surface without one fails to load).
"""
import hashlib
import io
import json
import os
import re
import struct
import sys
from multiprocessing import Pool

import numpy as np
from PIL import Image, ImageFilter
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

# the kinds of module (its folder under MODULES) of a gun's own parts that are its look: painted
WORN = {'forends_handguards', 'pistolgrips', 'mags', 'buttstocks'}
MODULES = 'models/weapons/modules_069'
AMMO = ('weapons/ammo/', 'weapons/metro/12x70', 'weapons/metro_hard/5x45')
# whole textures no paint goes on: the Metro guns' dials and the Helsing's string
UNPAINTED = ('weapons/metro_hard/tihar_panel_std', 'weapons/metro_hard/tihar_railgun_panel',
             'weapons/metro_hard/helsing_bowstring')
CARTRIDGE_BONE = re.compile(r'(bn_)?patron(_?\d+|2nd)?|cartridge|patron_lenta\d+|lenta_(in|out)')
BARE, PAINTED, CARTRIDGE = 1, 2, 3    # what uses a texel; of two, the greater has it
SHARED = 0.25       # a replaced part with this much of its texels the body's is painted with it
SHARED_SIZE = 512   # the raster that is measured on


def config_value(buf, path):
    """A value of a Vostok binary config (24-byte values, names by offset)."""
    off = 0
    for part in path.split('/'):
        data, _, _, t, cnt = struct.unpack_from('<QQIHH', buf, off)
        if t not in (3, 4):
            return None
        for i in range(cnt):
            c = data + 24 * i
            name_off = struct.unpack_from('<Q', buf, c + 8)[0]
            name = buf[name_off:buf.index(b'\0', name_off)].decode() if t == 3 else str(i)
            if name == part:
                off = c
                break
        else:
            return None
    data, _, _, t, cnt = struct.unpack_from('<QQIHH', buf, off)
    return buf[data:data + cnt - 1].decode() if t == 5 else None


def mesh(buf):
    """(uv[n,2], triangles[m,3], bone[n] or None) of a converted_model: a vertex chunk (3) of `count`
    vertices whose last 8 bytes are the UV as two floats, then the 16-bit index chunk (4). A skinned
    vertex (36 bytes) holds its one bone's number in the byte after the position."""
    kind, size, count = struct.unpack_from('<III', buf, 0)
    assert kind == 3 and (size - 4) % count == 0, 'no vertex chunk'
    stride = (size - 4) // count
    raw = np.frombuffer(buf, dtype=np.uint8, count=count * stride, offset=12).reshape(count, stride)
    uv = raw[:, stride - 8:].copy().view('<f4').reshape(count, 2).astype(np.float64)
    bone = raw[:, 12].astype(np.int64) if stride == 36 else None
    at = 12 + count * stride
    kind, _, indices = struct.unpack_from('<III', buf, at)
    assert kind == 4 and indices % 3 == 0, 'no index chunk'
    tris = np.frombuffer(buf, dtype='<u2', count=indices, offset=at + 12).reshape(-1, 3).astype(np.int64)
    return uv, tris, bone


def mesh_uv(buf):
    return mesh(buf)[:2]


def bone_names(buf):
    """The bones of a model's render/bind_pose in their numbers' order: a 16-bit count, then each
    bone's name and its 36 bytes of position, rotation and scale."""
    names, at = [], 2
    for _ in range(struct.unpack_from('<H', buf, 0)[0]):
        end = buf.index(b'\0', at)
        names.append(buf[at:end].decode())
        at = end + 37
    assert at == len(buf), 'bind_pose: not its layout'
    return names


def cartridge_triangles(tris, bone, names):
    """Which triangles are a cartridge's: every corner on a cartridge's bone."""
    if bone is None:
        return np.zeros(len(tris), dtype=bool)
    is_cartridge = np.array([bool(CARTRIDGE_BONE.fullmatch(n)) for n in names] + [False])
    return is_cartridge[np.minimum(bone, len(names))][tris].all(axis=1)


def raster(parts, size):
    """A raster [h,w] of what uses each texel (0 nothing, else BARE, PAINTED or CARTRIDGE) for
    `parts`, [(kind, its triangles' UV corners [t,3,2])]: where kinds meet, the greater has the texel
    (a painted triangle over a replaced part's, a cartridge's over a painted one)."""
    h, w = size
    out = np.zeros((h, w), dtype=np.uint8)
    # a part laid out whole UVs away (the TOZ-66's, u -6..11) samples the texture where its fraction
    # falls: move each triangle by the whole part of its centre
    tris = [(c - np.floor(c.mean(0)), kind) for kind, group in parts for c in group]
    # triangles inside 0..1 first; one that tiles past it (a barrel's repeated strip) only fills
    # texels nothing else uses, so it never takes a part's texels
    outside = lambda corners: float(np.maximum(0, np.abs(corners - 0.5) - 0.5).max()) > 1e-3
    tris.sort(key=lambda t: outside(t[0]))
    for corners, kind in tris:
        x = corners[:, 0] * w - 0.5
        y = corners[:, 1] * h - 0.5
        x0, x1 = max(int(np.floor(x.min())), -w * 4), int(np.ceil(x.max()))
        y0, y1 = max(int(np.floor(y.min())), -h * 4), int(np.ceil(y.max()))
        gx, gy = np.meshgrid(np.arange(x0, x1 + 1), np.arange(y0, y1 + 1))
        (ax, bx, cx), (ay, by, cy) = x, y
        den = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
        if abs(den) < 1e-12:
            continue
        l1 = ((by - cy) * (gx - cx) + (cx - bx) * (gy - cy)) / den
        l2 = ((cy - ay) * (gx - cx) + (ax - cx) * (gy - cy)) / den
        inside = (l1 >= -0.02) & (l2 >= -0.02) & (1 - l1 - l2 >= -0.02)
        px, py = gx[inside] % w, gy[inside] % h            # UVs past 0..1 wrap, as the sampler does
        if outside(corners):
            free = out[py, px] == 0
            px, py = px[free], py[free]
        out[py, px] = np.maximum(out[py, px], kind)
    return out


def load_rgb(buf):
    return np.asarray(Image.open(io.BytesIO(buf)).convert('RGB'), dtype=np.float32) / 255


def blur(a, r):
    img = Image.fromarray(np.clip(a * 255, 0, 255).astype(np.uint8))
    return np.asarray(img.filter(ImageFilter.GaussianBlur(r)), dtype=np.float32) / 255


def lum(c):
    return c @ np.array([0.299, 0.587, 0.114], dtype=np.float32)


def spread(used, steps):
    """The painted texels of raster()'s `used`, spread `steps` texels into the texels nothing uses
    around them (the bake samples across a part's edge at lower mips), never onto a bare part's or
    a cartridge's."""
    paint = used == PAINTED
    free = used == 0
    for _ in range(steps):
        near = paint.copy()
        for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0)):
            near |= np.roll(np.roll(paint, dy, 0), dx, 1)
        paint |= near & free
    return paint


def aoac(base, used, detail=4.0, ao=0.7):
    """The aoac texture [h,w,3] 0..1 for the plain texture and what uses its texels (raster())."""
    owner = spread(used, 6)
    soft = blur(owner.astype(np.float32), 1.0)
    L = lum(base)
    high = L - blur(L, 4)
    B = 0.5 + np.clip(detail * high, -0.5, 0.5) * soft
    broad = blur(L, 12)
    painted_l = broad[owner]
    ref = np.percentile(painted_l, 90) if painted_l.size else 1.0
    R = 1 - ao * np.clip(1 - broad / max(ref, 1e-3), 0, 1) * soft
    G = 1 - soft
    return np.stack([R, G, B], 2)


def bake(base, camo, a, scale):
    """What bake_decal_composition makes of the diffuse (the camouflage tiled `scale` times)."""
    h, w = base.shape[:2]
    ch, cw = camo.shape[:2]
    v, u = np.mgrid[0:h, 0:w].astype(np.float32)
    tile = camo[((v / h * scale) * ch).astype(int) % ch, ((u / w * scale) * cw).astype(int) % cw]
    paint = (1 - a[..., 1:2])
    c = base + (tile - base) * paint
    B = a[..., 2:3]
    c = np.where(c < 0.5, 2 * c * B, 1 - 2 * (1 - c) * (1 - B))
    return np.clip(c * a[..., 0:1], 0, 1)


# DXT1 (BC1) with mips, as the stock _aoac files: 4-colour blocks, endpoints the block's range
def bc1_blocks(img):
    h, w = img.shape[:2]
    px = (np.clip(img, 0, 1) * 255).reshape(h // 4, 4, w // 4, 4, 3).transpose(0, 2, 1, 3, 4).reshape(-1, 16, 3)
    lo, hi = px.min(axis=1), px.max(axis=1)

    def to565(c):
        c = np.clip(np.round(c), 0, 255).astype(np.int32)
        return ((c[:, 0] >> 3) << 11) | ((c[:, 1] >> 2) << 5) | (c[:, 2] >> 3)

    def from565(v):
        r, g, b = (v >> 11) & 31, (v >> 5) & 63, v & 31
        return np.stack([(r << 3) | (r >> 2), (g << 2) | (g >> 4), (b << 3) | (b >> 2)], 1).astype(np.float32)

    c0, c1 = to565(hi), to565(lo)
    swap = c0 < c1
    c0, c1 = np.where(swap, c1, c0), np.where(swap, c0, c1)
    same = c0 == c1
    e0, e1 = from565(c0), from565(c1)
    palette = np.stack([e0, e1, (2 * e0 + e1) / 3, (e0 + 2 * e1) / 3], 1)          # [n,4,3]
    dist = ((px[:, :, None, :] - palette[:, None, :, :]) ** 2).sum(-1)              # [n,16,4]
    idx = dist.argmin(-1).astype(np.uint32)
    idx[same] = 0
    bits = (idx << (2 * np.arange(16, dtype=np.uint32))).sum(1).astype(np.uint32)
    out = np.zeros((len(px), 2), dtype=np.uint32)
    out[:, 0] = c0.astype(np.uint32) | (c1.astype(np.uint32) << 16)
    out[:, 1] = bits
    return out.astype('<u4').tobytes()


def dds_dxt1(img):
    h, w = img.shape[:2]
    levels, body = [], b''
    level = img
    while True:
        body += bc1_blocks(level)
        levels.append(level.shape[:2])
        if min(level.shape[:2]) <= 4:
            break
        level = level.reshape(level.shape[0] // 2, 2, level.shape[1] // 2, 2, 3).mean(axis=(1, 3))
    # as the stock textures have it: flags 0xA100F, the "linear size" the bytes after the header,
    # which end with one byte after the last mip
    body += b'\0'
    header = struct.pack('<4sIIIIIII44sIIIIIIIIIIIII', b'DDS ', 124, 0xA100F, h, w, len(body), 0,
                         len(levels), bytes(44), 32, 4, 0x31545844, 0, 0, 0, 0, 0, 0x401008, 0, 0, 0, 0)
    return header + body


class Bundle:
    """The files of a bundle's overlay and the guns of its record, or those of `models`."""

    def __init__(self, root, textures, models=None):
        self.overlay = os.path.join(root, 'overlay')
        self.roots = [self.overlay] + ([textures] if textures else [])
        if models is not None:
            self.guns, self.module_kinds = [(model, model) for model in models], {}
            return
        record = json.load(open(os.path.join(root, 'modules-069d.json')))
        # The bodies of the weapons' own camouflages (the record's paints) take no camouflage.
        worn = {donor for _, donor in record['items'].values()}
        self.guns = [(gun['model'], gun['bare']) for name, gun in sorted(record['guns'].items()) if name in worn]
        modules = os.path.join(self.overlay, *MODULES.split('/'))
        self.module_kinds = {name.rsplit('.', 1)[0]: kind for kind in sorted(os.listdir(modules))
                             for name in os.listdir(os.path.join(modules, kind))}

    def read(self, game_path):
        for root in self.roots:
            path = os.path.join(root, *game_path.split('/'))
            if os.path.exists(path):
                return open(path, 'rb').read()
        raise FileNotFoundError(game_path)

    def surfaces(self, model):
        """The render surfaces of models/<model>.skinned_model (the ones with a converted_model)."""
        d = os.path.join(self.overlay, 'models', *(model + '.skinned_model/render').split('/'))
        return sorted(s for s in os.listdir(d) if os.path.exists(os.path.join(d, s, 'converted_model')))

    def module_kind(self, surface):
        """The kind of the module a whole body's surface is of: the body names a part's surface
        `<the module's model>_<its surface>`."""
        names = [name for name in self.module_kinds if surface.startswith(name + '_')]
        return self.module_kinds[max(names, key=len)] if names else None

    def textures(self):
        """{diffuse texture: raster()'s parts} over every gun's whole body."""
        out = {}
        for model, bare_model in self.guns:
            root = 'models/%s.skinned_model/' % model
            settings = self.read(root + 'settings')
            names = bone_names(self.read(root + 'render/bind_pose'))
            kept = set(self.surfaces(bare_model))
            body, replaced = {}, []
            for surface in self.surfaces(model):
                material = config_value(settings, 'material_settings/%s/material_name' % surface)
                if material is None:    # a surface its model's settings give no material: not drawn
                    continue
                texture = config_value(self.read('material_instances/%s.material' % material),
                                       'material/g_stage/effect/texture_diffuse/value')
                if texture is None:     # glass, not drawn into the G-buffer: nothing to paint
                    continue
                uv, tris, bone = mesh(self.read(root + 'render/%s/converted_model' % surface))
                corners = uv[tris]
                parts = out.setdefault(texture, {BARE: [], PAINTED: [], CARTRIDGE: []})
                if texture.startswith(AMMO) or texture in UNPAINTED:
                    parts[BARE].append(corners)
                elif surface not in kept and self.module_kind(surface) not in WORN:
                    replaced.append((texture, corners))
                else:
                    cartridge = cartridge_triangles(tris, bone, names)
                    parts[CARTRIDGE].append(corners[cartridge])
                    parts[PAINTED].append(corners[~cartridge])
                    body.setdefault(texture, []).append(corners[~cartridge])
            for texture, corners in replaced:
                size = (SHARED_SIZE, SHARED_SIZE)
                part = raster([(BARE, corners)], size) > 0
                shared = part & (raster([(PAINTED, np.concatenate(body[texture]))], size) > 0) if texture in body else part & False
                out[texture][PAINTED if shared.sum() >= SHARED * part.sum() else BARE].append(corners)
        return {texture: [(kind, np.concatenate(groups)) for kind, groups in sorted(parts.items()) if groups]
                for texture, parts in out.items()}


def make(job):
    """One texture's mask: (texture, the .dds, its painted share of the texels its guns use, a preview or None)."""
    texture, plain, parts, camo = job
    base = load_rgb(plain)
    used = raster(parts, base.shape[:2])
    a = aoac(base, used)
    preview = None
    if camo is not None:
        sm = lambda img: Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8)).resize((512, 512), Image.LANCZOS)
        preview = Image.new('RGB', (1536, 512))
        for k, img in enumerate([base, np.repeat((used == PAINTED)[..., None], 3, 2).astype(np.float32),
                                 bake(base, camo, a, 4.0)]):
            preview.paste(sm(img), (512 * k, 0))
    return texture, dds_dxt1(a), (used == PAINTED).sum() / max(1, (used > 0).sum()), preview


def main():
    args = sys.argv[1:]

    def option(name):
        if name not in args:
            return None
        i = args.index(name)
        value = args[i + 1]
        del args[i:i + 2]
        return value

    textures, keep, skip, pack = option('--textures'), option('--keep'), option('--skip'), option('--pack')
    previews, camo_path = option('--previews'), option('--camo')
    models = option('--models')
    models = open(models).read().split() if models else None
    if len(args) != 3 or (keep and skip) or bool(previews) != bool(camo_path) or (pack and '@' not in pack):
        sys.exit(__doc__)
    bundle, options, out = Bundle(args[0], textures, models), open(args[1], 'rb').read(), args[2]
    if os.path.exists(out):
        sys.exit('%s: already there' % out)
    listed = {line.strip() for line in open(keep or skip)} if keep or skip else set()
    camo = load_rgb(open(camo_path, 'rb').read()) if camo_path else None
    jobs = ((texture, bundle.read('textures/%s.dds' % texture), parts, camo)
            for texture, parts in sorted(bundle.textures().items())
            if not (keep or skip) or (('textures/%s_aoac.dds' % texture) in listed) == bool(keep))
    written = []
    with Pool() as pool:
        for texture, blob, share, preview in pool.imap(make, jobs):
            dst = os.path.join(out, *(['files'] if pack else []), 'textures', *('%s_aoac' % texture).split('/'))
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            open(dst + '.dds', 'wb').write(blob)
            open(dst + '.options', 'wb').write(options)
            written.append(texture + '_aoac')
            print('%-76s %5.1f%% painted' % (texture, 100 * share))
            if preview:
                os.makedirs(previews, exist_ok=True)
                preview.save(os.path.join(previews, texture.replace('/', '__') + '.png'))
    if pack:
        write_pack(out, pack, written)
    print('%d textures written to %s' % (len(written), out))


def write_pack(out, pack, written):
    """pack.json of the pack in `out`: each _aoac's .dds and .options added, in path order."""
    ident, version = pack.split('@', 1)
    paths = sorted('textures/%s%s' % (name, ext) for name in written for ext in ('.dds', '.options'))
    manifest = {'format_version': 1, 'id': ident, 'version': version, 'target_build': '0.26g',
                'description': 'weapon camouflage masks: the _aoac textures of srp-026g/scripts/weapon-camo, '
                               'so a weapon wears an armour camouflage (client patch 44)',
                'operations': [{'op': 'add_file', 'path': path} for path in paths]}
    open(os.path.join(out, 'pack.json'), 'w').write(json.dumps(manifest, indent=2) + '\n')
    pack_manifest.seal(out)
    print('pack %s: %d operations; pack.json sha256 %s' % (
        pack, len(paths), hashlib.sha256(open(os.path.join(out, 'pack.json'), 'rb').read()).hexdigest()))


if __name__ == '__main__':
    main()
