#!/usr/bin/env python3
"""Build the 0.69d footstep recordings, mixes, distance curves and room ambience for patch 266.

--donor contains the final retail sound resources, game_materials and the nine day_tdm projects.
--live contains the target game_materials before room-acoustics-1.json. Both use game paths.
--out is a new content pack folder. Pitch conversion needs oggdec and ffmpeg with libsoxr.
"""
import argparse
import collections
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rooms  # noqa: E402
import port  # noqa: E402  (sounds-069/port.py, on the path by rooms)

PACK_ID = 'room-acoustics'
VERSION = '4'
DONOR_SHA256 = 'ab49bd0b69fdb08cc86974dc6f9e91ba5b76bda7ab9d63a6af8792369d58d749'


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('--donor', required=True, type=Path)
    ap.add_argument('--live', required=True, type=Path)
    ap.add_argument('--out', required=True, type=Path)
    a = ap.parse_args()
    if a.out.exists():
        sys.exit(f'{a.out}: a new folder')
    donor, live = rooms.Files(a.donor), rooms.Files(a.live)
    pack = port.Port(donor)
    roots = {(row['collision_sound_type'], row['collision_sound'])
             for _, row in rooms.step_assignments(donor, live) if row['collision_sound']}
    for kind, sound in sorted(roots):
        pack.sound(kind, sound)

    beds = {}
    for level in rooms.LEVELS:
        envs, _ = rooms.environments(donor, level)
        for _, env, _ in envs:
            found = rooms.bed(donor, env)
            if found and found[0]:
                pack.single(found[0])
                beds[rooms.moved(found[0])] = found
    for path, (_, source, samples) in sorted(beds.items()):
        if len(path) > rooms.BED_PATH_MAX:
            sys.exit(f'{path}: a bed path over {rooms.BED_PATH_MAX} bytes')
        print(f'bed {path} (0.69d {source}{f", the first of {len(samples)}" if len(samples) > 1 else ""})')
    pack.finish()

    digest = donor.digest()
    if digest != DONOR_SHA256:
        sys.exit(f'the donor files read: sha256 {digest}, not the pinned {DONOR_SHA256}')
    # gun-sounds-069d already supplies this donor curve for both kinds of sound.
    if port.sha256(pack.files.pop('sounds/spl/v069d_close_range.spl')) != 'b015ac09c94230c9f6bc7cfe70b60484e58b7797c28ebf7886e3c949dfa8f3d3':
        sys.exit('close_range differs from the shared gun-sounds-069d preset')
    pack.write(a.out)
    version = port.tools()
    print(f'pitch baked: {dict(sorted(pack.baked.items()))} ({version})')
    manifest = {
        'format_version': 1, 'id': PACK_ID, 'version': VERSION, 'target_build': '0.26g',
        'description': "Retail 0.69d first- and third-person footsteps, their original room layers and room ambience",
        'requires': ['gun-sounds-069d'],
        'operations': [{'op': 'add_file', 'path': p} for p in sorted(pack.files)],
        'notes': [f'made by srp-026g/scripts/room-acoustics/make_pack.py from 0.69d (donor files sha256 {digest}) '
                  f'and players\' 0.26g files (sha256 {live.digest()}); its files: sha256 {pack.digest()} '
                  f'(the list of <path>\\t<sha256>, sorted), {sum(pack.baked.values())} samples with their pitch '
                  f'baked in by {version}'],
    }
    (a.out / 'pack.json').write_text(json.dumps(manifest, indent=2) + '\n')
    size = sum(len(d) for d in pack.files.values())
    kinds = collections.Counter(p.rsplit('.', 1)[-1] for p in pack.files)
    print(f'{len(roots)} distinct footstep sounds; {len(pack.presets)} presets ({sorted(pack.presets)})')
    print(f'{a.out}: {len(pack.files)} files ({dict(sorted(kinds.items()))}), {size} bytes; '
          f'donor sha256 {digest}; pack.json sha256 {port.sha256((a.out / "pack.json").read_bytes())}')


if __name__ == '__main__':
    main()
