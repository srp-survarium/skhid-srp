#!/usr/bin/env python3
"""The content pack v021d-goo-fog: Chemical Plant v0.21's anomaly liquid fogged once.

    make_goo_fog.py <v021d-forward-fog-5 pack folder> <new pack folder>

The liquid (ported/v021d/anomaly/new_material) is drawn in three passes, each of which mixes the
fog colour in, as 0.21d's own programs do: by 30 m in rain the three layers leave the heap white
(docs/notes/chemical-v021.md). The owner, 2026-12-06, of the liquid drawn with one layer: "this one
is good". The pack holds the two programs the liquid's glow and probe-light passes run, as
v021d-forward-fog@5 makes them, under family names of their own, with the fog colour 0 in Chemical
Plant's three scenes (the mov of the scene's Rayleigh colour, its w the infinite height multiplier,
left as it is): the passes are still dimmed by the fog, and the light pass lays its colour on.
v021d-chemical-goo-fog-1.json names the two families in the material (srp_pixel_shader, exe patch
221); shaders/masks lists no define for them, so each is one program, 67 underscores.
Nothing else draws with them.
"""
import hashlib
import json
import math
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'weapon-decal-uv'))
from dxbc_checksum import checksum  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

PERMUTATION = '_' * 67
# Chemical Plant's scene markers (mie_fog_base_height): day, rain, evening.
MARKERS = (-32287.0, -32289.0, -32291.0)
INFINITE = struct.pack('<I', 0x7F800000)
# family, the liquid's program of it in v021d-forward-fog@5, that file's sha256, the new family, its sha256
PROGRAMS = (
    ('forward_base.ps', '______0________2_010__1________0_0__________0___1__0_0_0________0__',
     '64545a518f44e3b58fe226e1371d8bb930ea3fb8d9762e0ed4b03b9798471209',
     'forward_base_goo_v021d.ps', 'e705b27d4c4c4bed4dc718dbbc2dae96594238a7fc43720324aa2815e539879b'),
    ('forward_probe_lighting.ps', '_____11_0___001__01___1________0_0______________1__0_0__________0__',
     '72515ea3c6841d28c92b928238a320884ee596e534ecaf50a3c6b3c51cd3b9bd',
     'forward_probe_lighting_goo_v021d.ps', 'dad928f1fb2b45f9d24520c702319cf7d4e3012cacb030f962ada5e83e85eca4'),
)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def without_fog_colour(blob):
    """The program with the fog colour of Chemical Plant's three scenes 0."""
    records = struct.unpack_from('<I', blob)[0]
    start = 4 + 264 * records
    container = bytearray(blob[start:])
    if container[:4] != b'DXBC' or bytes(container[4:20]) != checksum(bytes(container)):
        raise SystemExit('not a blob of include records and a DXBC container')
    for marker in MARKERS:
        wanted = struct.pack('<f', marker)
        if container.count(wanted) != 1:
            raise SystemExit(f'scene {marker:.0f}: its guard is not there exactly once')
        guard = container.index(wanted)
        # eq <marker>, if_nz, then mov rN.xyzw, l(r, g, b, +inf): the colour is the three floats before +inf
        w = container.index(INFINITE, guard)
        if not 16 <= w - guard <= 64 or (w - guard) % 4:
            raise SystemExit(f"scene {marker:.0f}: no colour right after its guard")
        colour = struct.unpack_from('<3f', container, w - 12)
        if not all(math.isfinite(c) and 0.1 < c < 10 for c in colour):
            raise SystemExit(f'scene {marker:.0f}: {colour} is not a Rayleigh colour')
        struct.pack_into('<3f', container, w - 12, 0.0, 0.0, 0.0)
    container[4:20] = checksum(bytes(container))
    return blob[:start] + bytes(container)


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    source, out = Path(sys.argv[1]), Path(sys.argv[2])
    if out.exists():
        raise SystemExit(f'{out} is there already; never overwritten')
    spec = json.loads((source / 'pack.json').read_text())
    if (spec['id'], spec['version']) != ('v021d-forward-fog', '5'):
        raise SystemExit(f'{source}: not v021d-forward-fog@5')
    made = []
    for family, key, source_sha, new_family, new_sha in PROGRAMS:
        blob = (source / 'files/shaders/sm_4_0' / family / key).read_bytes()
        if sha256(blob) != source_sha:
            raise SystemExit(f'{family}/{key}: not the pinned program')
        program = without_fog_colour(blob)
        if sha256(program) != new_sha:
            raise SystemExit(f'{new_family}: made {sha256(program)}, not the pinned program')
        made.append((f'shaders/sm_4_0/{new_family}/{PERMUTATION}', program))
    for path, program in made:
        target = out / 'files' / path
        target.parent.mkdir(parents=True)
        target.write_bytes(program)
    pack = {
        'format_version': 1,
        'id': 'v021d-goo-fog',
        'version': '1',
        'target_build': '0.26g',
        'description': "Chemical Plant v0.21's anomaly liquid fogged once: the two programs its glow and probe-light passes "
                       'run (v021d-forward-fog@5\'s forward_base.ps and forward_probe_lighting.ps of its switches, static '
                       'meshes) as families of their own, forward_base_goo_v021d.ps and forward_probe_lighting_goo_v021d.ps, '
                       "one program each, with the fog colour 0 in Chemical Plant's three scenes; named by the liquid's "
                       'material alone (v021d-chemical-goo-fog-1.json, exe patch 221); built by skhid-srp '
                       'srp-026g/scripts/v021d-weather/make_goo_fog.py',
        'requires': ['v021d-forward-fog'],
        'base_db_sha256': spec['base_db_sha256'],
        'operations': [{'op': 'add_file', 'path': path} for path, _ in made],
    }
    (out / 'pack.json').write_text(json.dumps(pack, indent=2) + '\n')
    pack_manifest.seal(out)
    print(f"v021d-goo-fog@1 in {out}: pack.json sha256 {sha256((out / 'pack.json').read_bytes())}")


if __name__ == '__main__':
    main()
