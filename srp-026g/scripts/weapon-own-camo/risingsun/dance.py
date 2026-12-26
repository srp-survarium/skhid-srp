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
from shaders import POSE_SHEET, POSE_SIZE, POSE_TILE, POSE_BORDER  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[4] / 'release'))
import pack_manifest  # noqa: E402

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


def pose_blocks(frames, neutral):
    """Keep the original BC1 blocks. Store only tiles changed by at least one pose."""
    side = POSE_SIZE // 4
    tile = POSE_TILE // 4
    edge = POSE_BORDER // 4
    stride = tile + 2 * edge
    grid = (side + tile - 1) // tile
    origin = (side - grid) // 2

    def colours(dds):
        if dds[84:88] != b'DXT1' or struct.unpack_from('<II', dds, 12) != (POSE_SIZE, POSE_SIZE):
            raise ValueError('Expected native 2K colour maps')
        blocks = np.frombuffer(dds, '<u8', count=side**2, offset=128).reshape(side, side)
        if np.any((blocks & 65535) < ((blocks >> 16) & 65535)):
            raise ValueError('Transparent BC1 mode in an opaque pose')
        return blocks

    poses = np.stack([colours(frame) for frame in frames])
    changed = (poses != colours(neutral)).any(axis=0)
    pad = grid * tile - side
    occupied = np.pad(changed, ((0, pad), (0, pad))).reshape(grid, tile, grid, tile).any(axis=(1, 3))
    # A directory block per source tile in the middle of the four quadrants.
    # R and B are five-bit slot coordinates, G is the presence bit.
    # Only the corner facing the centre of the sheet is reserved in each
    # quadrant. The slot coordinates are mirrored when addressing the right
    # or bottom quadrant, so every pose has the same 988 available slots.
    slots = [(y, x) for y in range(32) for x in range(32) if y < 26 or x < 26]
    if occupied.sum() > len(slots):
        raise ValueError(f'Crab poses need {occupied.sum()} slots, have {len(slots)}')
    packed = np.zeros((side, side), '<u8')
    padded = np.pad(poses, ((0, 0), (edge, edge + pad), (edge, edge + pad)), mode='wrap')
    for (row, col), (y, x) in zip(np.argwhere(occupied), slots):
        colour = (x << 11) | (63 << 5) | y
        packed[origin + row, origin + col] = colour | (colour << 16)
        sy, sx = row * tile, col * tile
        for i in range(4):
            ty = (63 - y if i >= 2 else y) * stride
            tx = (63 - x if i % 2 else x) * stride
            packed[ty:ty+stride, tx:tx+stride] = padded[i, sy:sy+stride, sx:sx+stride]
    return packed


def sheet(frames, neutral, original):
    """A native-size sRGB sheet. Alpha remains the original linear Fresnel field."""
    header = bytearray(original[:128])
    header[84:88] = b'DXT5'
    tiles = pose_blocks(frames, neutral)
    # Downsample the padded tiles for filtered reads. A black directory in
    # every smaller mip keeps the resting art until the top mip is resident.
    colour = Image.open(io.BytesIO(neutral[:128] + tiles.tobytes())).convert('RGB')
    blocks = bytearray()
    position = 128
    for level in range(struct.unpack_from('<I', header, 28)[0]):
        side = POSE_SIZE >> level
        small_header = bytearray(original[:128])
        struct.pack_into('<II', small_header, 12, side, side)
        struct.pack_into('<I', small_header, 28, 1)
        end = position + side * side // 2
        alpha = Image.open(io.BytesIO(small_header + original[position:end])).getchannel('G')
        position = end
        rgba = colour.convert('RGBA')
        rgba.putalpha(alpha)
        buf = io.BytesIO()
        rgba.save(buf, format='DDS', pixel_format='DXT5')
        packed = np.frombuffer(buf.getbuffer(), np.uint8, offset=128).reshape(side//4, side//4, 16)
        if level == 0:
            packed[:, :, 8:] = tiles.view(np.uint8).reshape(side//4, side//4, 8)
        else:
            lo = max(0, (side * 13 // 32 - 1) // 4)
            packed[lo:side//4-lo, lo:side//4-lo, 8:] = 0
        blocks.extend(packed.tobytes())
        colour = colour.resize((side//2, side//2), Image.Resampling.BOX)
    assert position == len(original) - 1
    struct.pack_into('<I', header, 20, len(blocks)+1)
    return bytes(header + blocks + neutral[-1:])


def run(args, work):
    src = args.packs / 'weapon-modules-49'
    files = src / 'files'
    old_uv = args.packs / 'weapon-decal-uv-32'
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
    base = files / f'textures/{PAINT}.dds'
    options = painted.bcw.loads(base.with_suffix('.options').read_bytes())
    options['options']['format'] = 'DXT5'
    added = {f'textures/{PAINT}_fmap.dds': sheet(frames, base.read_bytes(), source.read_bytes()),
             f'textures/{PAINT}_fmap.options': painted.bcw.dump(options)}
    inputs = decal_uv.shader_sources(args.game_data, ['--db', args.stock], [args.packs / 'london-v042-7'], work)
    programs = {}
    for path, (_, original) in inputs.items():
        if '/gbuffer_pass.ps/' in path and (old_uv / 'files' / path).exists():
            programs[path] = decal_uv.FAMILIES['gbuffer_pass.ps'](original.read_bytes())
    assert len(programs) == 184
    note = 'Five More Minutes sparse crab poses (scripts/weapon-own-camo/risingsun/dance.py)'
    mods, uv = work / 'weapon-modules-50', work / 'weapon-decal-uv-33'
    record = json.loads(src.with_suffix('.modules-069d.json').read_text())
    record['files'] += len(added)
    record_path = mods.with_suffix('.modules-069d.json')
    record_path.write_text(json.dumps(record, indent=2) + '\n')
    for target, pack in [(mods, painted.advance(src, mods, added, {src_mat: new_mat}, note)),
                         (uv, painted.advance(old_uv, uv, {}, programs, note))]:
        path = target / 'pack.json'
        path.write_text(json.dumps(pack, indent=2) + '\n')
        pack_manifest.seal(target)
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
