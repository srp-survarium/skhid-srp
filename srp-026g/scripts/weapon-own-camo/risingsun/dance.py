"""Reproject the four leaning poses of Five More Minutes and update the material and draw programs."""
import argparse
import hashlib
import io
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image

from project import HERE, bake
sys.path.insert(0, str(HERE.parent))
import painted  # noqa: E402

# The decal builder and the camouflage builder are both called make_pack.py.
# Load the former by its path, without changing the icon renderer's imports.
import importlib.util
spec = importlib.util.spec_from_file_location('decal_uv', HERE.parents[1] / 'weapon-decal-uv/make_pack.py')
decal_uv = importlib.util.module_from_spec(spec)
spec.loader.exec_module(decal_uv)
from shaders import POSE_SHEET  # noqa: E402

ORIGINAL = 'weapons/assault/ash_12/ash_12'
PAINT = 'weapons/assault/ash_12/nap_12'
# Positions in the source illustration. Neighbours lean in opposite directions.
SHELLS = {
    '131 350': 1, '509 499': -1, '574 479': 1, '-3 100': -1,
    '685 244': 1, '809 250': -1, '960 236': 1, '1098 241': -1,
    '690 138': -1, '776 138': 1, '864 138': -1,
}


def turn(svg, degrees):
    for point, sign in SHELLS.items():
        anchor = f'<g transform="translate({point}) rotate('
        if svg.count(anchor) != 1:
            raise ValueError(f'Crab anchor at {point} changed')
        motion = f'translate(0 {10 - abs(degrees)*.12}) rotate({sign*degrees}) translate(0 -10)'
        svg = svg.replace(anchor, f'<g transform="translate({point}) {motion} rotate(')
    return svg


def poses(files, work):
    parts = bake.materials(files, 'ash_12')
    group = bake.group(parts)[ORIGINAL]
    coords = bake.atlas(group, *bake.bounds(parts))
    svg = (HERE / 'rush.svg').read_text().replace('href="waking.png"', f'href="{HERE / "waking.png"}"')
    for angle in (0., -14., -7., 7., 14.):
        plate = work / 'frame.svg'
        plate.write_text(turn(svg, angle) if angle else svg)
        subprocess.run(['resvg', '--zoom', '3', plate, work / 'frame.png'], check=True)
        bake.render(files, group[0], coords, np.asarray(Image.open(work / 'frame.png').convert('RGBA')), work, 1356)
        data = (work / f'textures/{ORIGINAL}.dds').read_bytes()
        if angle:
            yield data
        elif data != (files / f'textures/{PAINT}.dds').read_bytes():
            raise ValueError('Neutral projection differs from the selected plate')


def sheet(frames, original):
    """BC3 alpha is the full original Fresnel field. Each RGB quadrant holds one 2K pose."""
    header = bytearray(original[:128])
    assert struct.unpack_from('<II', header, 12) == (2048, 2048) and header[84:88] == b'DXT1'
    assert len(frames) == 4 and all(frame[84:88] == b'DXT1' for frame in frames)
    size = 4096
    mips = size.bit_length() - 2
    struct.pack_into('<II', header, 12, size, size)
    struct.pack_into('<I', header, 28, mips)
    header[84:88] = b'DXT5'
    alpha = Image.open(io.BytesIO(original)).getchannel('G').resize((size, size), Image.Resampling.BILINEAR)
    blocks = bytearray()
    position = 128
    for level in range(mips):
        side = size >> level
        rgba = Image.new('RGBA', (side, side))
        rgba.putalpha(alpha)
        if side == 4:
            # One last block shared by the four quadrants.
            rgba.paste(Image.open(io.BytesIO(frames[0])).convert('RGB').resize((4, 4)), (0, 0))
            rgba.putalpha(alpha)
        buf = io.BytesIO()
        rgba.save(buf, format='DDS', pixel_format='DXT5')
        packed = np.frombuffer(buf.getbuffer(), np.uint8, offset=128).reshape(side//4, side//4, 16)
        if side > 4:
            n = side // 8
            for i, frame in enumerate(frames):
                x, y = i % 2 * n, i // 2 * n
                tile = np.frombuffer(frame, np.uint8, count=n*n*8, offset=position).reshape(n, n, 8)
                # Opaque BC1 uses the same colour block as BC3.
                endpoints = tile.view('<u2')
                if np.any(endpoints[..., 0] < endpoints[..., 1]):
                    raise ValueError('Transparent BC1 mode in an opaque pose')
                packed[y:y+n, x:x+n, 8:] = tile
            position += n*n*8
        blocks.extend(packed.tobytes())
        alpha = alpha.resize((side//2, side//2), Image.Resampling.BOX)
    assert all(position == len(frame)-1 for frame in frames)
    struct.pack_into('<I', header, 20, len(blocks)+1)
    return bytes(header + blocks + original[-1:])


def run(args, work):
    src = args.packs / 'weapon-modules-46'
    files = src / 'files'
    old_uv = args.packs / 'weapon-decal-uv-29'
    src_mat = f'material_instances/{PAINT}.material'
    config = painted.bcw.loads((files / src_mat).read_bytes())
    effect = config['material']['g_stage']['effect']
    assert effect['texture_fresnel']['value'] == ORIGINAL + '_fmap'
    assert effect['constant_fresnel_min']['value'] == 0
    effect['texture_fresnel']['value'] = PAINT + '_fmap'
    effect['constant_fresnel_min']['value'] = POSE_SHEET
    new_mat = painted.bcw.dump(config)
    assert painted.bcw.loads(new_mat)['material']['g_stage']['effect']['constant_fresnel_min']['value'] == POSE_SHEET
    source = files / f'textures/{ORIGINAL}_fmap.dds'
    frames = list(poses(files, work))
    added = {f'textures/{PAINT}_fmap.dds': sheet(frames, source.read_bytes()),
             f'textures/{PAINT}_fmap.options': source.with_suffix('.options').read_bytes()}
    inputs = decal_uv.shader_sources(args.game_data, ['--db', args.stock], [args.packs / 'london-v042-7'], work)
    programs = {}
    for path, (_, original) in inputs.items():
        if '/gbuffer_pass.ps/' in path and (old_uv / 'files' / path).exists():
            programs[path] = decal_uv.FAMILIES['gbuffer_pass.ps'](original.read_bytes())
    assert len(programs) == 184
    note = 'Five More Minutes crab poses (scripts/weapon-own-camo/risingsun/dance.py)'
    mods, uv = work / 'weapon-modules-47', work / 'weapon-decal-uv-30'
    record = json.loads(src.with_suffix('.modules-069d.json').read_text())
    record['files'] += len(added)
    record_path = mods.with_suffix('.modules-069d.json')
    record_path.write_text(json.dumps(record, indent=2) + '\n')
    for target, pack in [(mods, painted.advance(src, mods, added, {src_mat: new_mat}, note)),
                         (uv, painted.advance(old_uv, uv, {}, programs, note))]:
        path = target / 'pack.json'
        path.write_text(json.dumps(pack, indent=2) + '\n')
        print(target.name, hashlib.sha256(path.read_bytes()).hexdigest())
    for entry in (mods, record_path, uv):
        if (args.packs / entry.name).exists():
            raise FileExistsError(entry.name)
    for entry in (mods, record_path, uv):
        entry.rename(args.packs / entry.name)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('packs', 'stock', 'game-data'):
        parser.add_argument('--' + name, type=Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(dir=args.packs) as tmp:
        run(args, Path(tmp))
