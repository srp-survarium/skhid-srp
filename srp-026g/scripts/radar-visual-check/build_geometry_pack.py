#!/usr/bin/env python3
"""Build the Radar seam content pack from pinned published source meshes.

This creates a content pack for release/build-content, never a resources.db patch.
Only the listed vertex positions change: indices, vertex bases, UVs and every other vertex
retain their source bytes. A render mesh is a native static model (28-byte vertices); a
collision mesh's `vertices` is its own chunk 25 of 12-byte positions.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import tempfile
import sys

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

HERE = Path(__file__).resolve().parent


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def layout(path, raw):
    """(first vertex, stride, count, end of the vertices) of a render or collision mesh."""
    if path.endswith('/converted_model'):
        kind, size, count = struct.unpack_from('<III', raw)
        if kind != 3 or size != 4 + 28 * count:
            raise ValueError('expected native 28-byte static vertices')
        return 12, 28, count, 8 + size
    kind, size = struct.unpack_from('<II', raw)
    if not path.endswith('collision/vertices') or kind != 25 or size != len(raw) - 8 or size % 12:
        raise ValueError('expected a collision vertex chunk of 12-byte positions')
    return 8, 12, size // 12, len(raw)


def repair(raw, spec):
    if sha(raw) != spec['sha256']:
        raise ValueError(f"{spec['file']}: source mesh differs from reviewed input")
    first, stride, count, end = layout(spec['file'], raw)
    out = bytearray(raw)
    seen = set()
    for move in spec['moves']:
        index = move['index']
        if index in seen or not 0 <= index < count:
            raise ValueError('duplicate or out-of-range vertex')
        seen.add(index)
        at = first + stride * index
        if raw[at:at + 12] != struct.pack('<3f', *move['from']):
            raise ValueError(f'vertex {index}: unexpected source position')
        out[at:at + 12] = struct.pack('<3f', *move['to'])
    # Retain the original model bounds: neither seam repair reaches an extremum.
    before = [struct.unpack_from('<3f', raw, first + stride * i) for i in range(count)]
    after = [struct.unpack_from('<3f', out, first + stride * i) for i in range(count)]
    bounds = lambda points: [(min(p[a] for p in points), max(p[a] for p in points)) for a in range(3)]
    if bounds(before) != bounds(after):
        raise ValueError('repair requires an explicit bounding-box update')
    if out[end:] != raw[end:]:
        raise ValueError('index/chunk data changed')
    for i in range(count):
        at = first + stride * i
        if out[at + 12:at + stride] != raw[at + 12:at + stride]:
            raise ValueError('vertex basis or UV changed')
    return bytes(out)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--porter', type=Path, required=True)
    parser.add_argument('--patch22', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    recipe = json.loads((HERE / 'geometry.json').read_text())
    made, operations = {}, []
    with tempfile.TemporaryDirectory(prefix='radar-geometry-') as temp:
        for number, spec in enumerate(recipe['meshes']):
            source = Path(temp) / str(number)
            subprocess.run([str(args.porter), 'extract', '--db', str(args.patch22),
                            '--path', spec['file'], '--output', str(source)],
                           check=True, capture_output=True)
            raw = source.read_bytes()
            made[spec['file']] = repair(raw, spec)
            operations.append({'op': 'replace_file', 'path': spec['file'], 'base_sha256': sha(raw)})
    manifest = {'format_version': 1, 'id': 'radar-v011e-seams', 'version': '2',
                'target_build': '0.26g', 'operations': operations,
                'notes': [recipe['why'], 'Vertex positions only; scene placement is unchanged.']}
    args.out.mkdir(parents=True, exist_ok=False)
    for path, raw in made.items():
        dest = args.out / 'files' / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(raw)
    raw = (json.dumps(manifest, indent=2) + '\n').encode()
    (args.out / 'pack.json').write_bytes(raw)
    raw = pack_manifest.seal(args.out)
    print(f"radar-v011e-seams@{manifest['version']}: {len(made)} meshes; pack.json {sha(raw)}")


if __name__ == '__main__':
    main()
