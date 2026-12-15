#!/usr/bin/env python3
"""Layer the original reticle pack's patterns over the current module pack.

python3 -I pack.py <packs>/weapon-modules-51 53
Only the standalone patterns, atlas and material come from @12. Keep each existing
surface in the mounted archives but give the old emitters zero area.
"""
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from edit import PATTERNS, rows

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
                    dest.write_bytes(path.read_bytes())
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


if __name__ == '__main__':
    make(Path(sys.argv[1]), sys.argv[2])
