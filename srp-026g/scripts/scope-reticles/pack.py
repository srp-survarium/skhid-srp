#!/usr/bin/env python3
"""Layer the original reticle pack's patterns over the current module pack.

python3 -I pack.py <packs>/weapon-modules-51 53
python3 -I pack.py <packs>/weapon-modules-53 59 --smooth  (rustc on PATH and Python with NumPy and Pillow)
python3 -I pack.py <packs>/weapon-modules-59 64 --texture-options
Only the standalone patterns, atlas and material come from @12. Keep each existing
surface in the mounted archives but give the old emitters zero area.
"""
import argparse
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from edit import PATTERNS, rows
sys.path.insert(0, str(HERE.parent / 'research-mode'))
import bcw

MODELS = 'models/weapons/modules_069/collimators'
DOT = 'render/collimator_glowing_dot_s/converted_model'


def without_dot(path):
    """The renderer enumerates every mounted surface, even ones left
    out of a newer pack. Removing a material from settings while its
    surface is still mounted defeats the whole model's material lookup.
    Keep the vertex data and bounds. Each triangle now indexes vertex
    zero three times, so it emits no pixels.
    """
    data = path.read_bytes()
    kind, size, vertices = struct.unpack_from('<3I', data)
    if kind != 3 or not vertices or size != 4 + 28 * vertices:
        raise ValueError(f'{path}: expected a static vertex chunk')
    at = 8 + size
    kind, size, indices = struct.unpack_from('<3I', data, at)
    if kind != 4 or not indices or indices % 3 or size != 4 + 2 * indices or at + 8 + size > len(data):
        raise ValueError(f'{path}: expected a triangle chunk')
    return data[:at + 12] + bytes(2 * indices) + data[at + 8 + size:]


def make(base, version):
    original = base.parent / 'weapon-modules-12' / 'files'
    with tempfile.TemporaryDirectory() as work:
        overlay = Path(work) / 'overlay'
        for kind in ('models', 'textures', 'material_instances'):
            folder = original / kind / 'weapons/reticles_069'
            for path in folder.rglob('*'):
                if path.is_file():
                    dest = overlay / path.relative_to(original)
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    data = path.read_bytes()
                    dest.write_bytes(texture_options(data) if path.suffix == '.options' else data)
        assert {p.stem for p in (overlay / 'models/weapons/reticles_069').glob('*.model')} == PATTERNS
        targets = sorted((base / 'files' / MODELS).glob('*/*_aim.model/' + DOT))
        assert len(targets) == len(rows())
        for path in targets:
            dest = overlay / path.relative_to(base / 'files')
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(without_dot(path))
        subprocess.run([sys.executable, '-I', HERE.parent / 'weapon-modules/pack_over.py',
                        '--from', base, '--bundle', work, '--version', version,
                        '--note', 'the ten selectable reticles from @12, all ten fixed emitters suppressed'],
                       check=True)


# (old centre, new centre, half extents) in units of the 1024-wide source.
# The UVs span 512 of these units at four texels per unit. Give the
# standalone dot and the tick's dot their own padded tile. At 64 pixels
# across the atlas the dot's quad now covers 10.6 texels instead of 2.6.
DOT_SCALE = 4
TILES = {
    'dot': ((128, 128), (336, 432), (48, 48)),
    'ncstar_bullseye': ((128, 128), (128, 128), (128, 128)),
    'ncstar_cross': ((512, 384), (128, 384), (128, 128)),
    'ncstar_starburst': ((640, 128), (320, 72), (64, 64)),
    'eotech_ring': ((384, 128), (448, 72), (64, 64)),
    'eotech_xr308': ((320, 320), (320, 256), (55, 120)),
    'cobra_cross': ((832, 15.5), (448, 176), (55, 48)),
    'cobra_tick': ((832, 129), (448, 272), (31, 30)),
    'dppro_triangle': ((928, 32), (448, 352), (12, 20)),
}
QUADS = {'cobra_tick_dot': ('cobra_tick', 'dot')}
ATLAS = Path('textures/weapons/reticles_069/collimator_reticles.dds')


def texture_options(data):
    """Re-encode the donor's 16-byte config records in the 0.26g layout."""
    if not bcw.is_compact(data):
        return data
    tree = bcw.read(data)
    encoded = bcw.write(tree)
    # Named children sort by the target format's CRC. Compare by key.
    def fields(root):
        kind, children, count = root
        if kind != bcw.NAMED or count != 1 or children[0][0] != b'options':
            raise ValueError('expected a texture options table')
        kind, values, count = children[0][1]
        if kind != bcw.NAMED or len(dict(values)) != count:
            raise ValueError('invalid texture option keys')
        return dict(values)
    if bcw.is_compact(encoded) or fields(bcw.read(encoded)) != fields(tree):
        raise ValueError('texture options changed during conversion')
    return encoded


def convert_options(base, version):
    """Upgrade an existing pack without regenerating the atlas or models."""
    with tempfile.TemporaryDirectory() as work:
        path = ATLAS.with_suffix('.options')
        dest = Path(work) / 'overlay' / path
        dest.parent.mkdir(parents=True)
        dest.write_bytes(texture_options((base / 'files' / path).read_bytes()))
        subprocess.run([sys.executable, '-I', HERE.parent / 'weapon-modules/pack_over.py',
                        '--from', base, '--bundle', work, '--version', version,
                        '--note', 'reticle atlas texture options in the 0.26g binary format'],
                       check=True)


def remap(name, data):
    """Move the half-float UVs only. Keep the positions, pivots, normals and indices."""
    quads = QUADS.get(name, (name,))
    count = 4 * len(quads)
    if struct.unpack_from('<3I', data) != (3, 4 + 28 * count, count):
        raise ValueError(f'{name}: unexpected reticle vertices')
    out = bytearray(data)
    for i in range(count):
        tile = quads[i // 4]
        old, new, _ = TILES[tile]
        scale = DOT_SCALE if tile == 'dot' else 1
        at = 12 + i * 28 + 24
        uv = struct.unpack_from('<ee', data, at)
        moved = [((v * 1024 - src) * scale + dst) / 512 for v, src, dst in zip(uv, old, new)]
        if any(v < -0.00001 or v > 1.00001 for v in moved):
            raise ValueError(f'{name}: outside atlas at {moved}')
        struct.pack_into('<ee', out, at, *moved)
    return out


def smooth(base, version):
    """Rebuild the masks and their mip chain, keeping all other @53 assets."""
    with tempfile.TemporaryDirectory() as work:
        overlay = Path(work) / 'overlay'
        src = base / 'files'
        for name in sorted(PATTERNS):
            model = Path(f'models/weapons/reticles_069/{name}.model/render/reticle_s/converted_model')
            (overlay / model).parent.mkdir(parents=True, exist_ok=True)
            (overlay / model).write_bytes(remap(name, (src / model).read_bytes()))
        (overlay / ATLAS).parent.mkdir(parents=True, exist_ok=True)
        generator = Path(work) / 'atlas'
        subprocess.run(['rustc', '--edition=2024', '-O', HERE / 'atlas.rs', '-o', generator], check=True)
        layout = ''.join(f'{name} {x} {y} {w} {h} {DOT_SCALE if name == "dot" else 1}\n'
                         for name, (_, (x, y), (w, h)) in TILES.items())
        subprocess.run([generator, src / ATLAS, overlay / ATLAS], input=layout, text=True, check=True)
        subprocess.run([sys.executable, '-I', HERE.parent / 'weapon-modules/pack_over.py',
                        '--from', base, '--bundle', work, '--version', version,
                        '--note', 'filtered selectable marks with a separate padded dot tile'],
                       check=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('base', type=Path)
    parser.add_argument('version')
    operation = parser.add_mutually_exclusive_group()
    operation.add_argument('--smooth', dest='build', action='store_const', const=smooth)
    operation.add_argument('--texture-options', dest='build', action='store_const', const=convert_options)
    parser.set_defaults(build=make)
    args = parser.parse_args()
    args.build(args.base, args.version)
