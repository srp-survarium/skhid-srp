#!/usr/bin/env python3
"""make_pack.py: the content pack of the room acoustics (exe patch 266): 0.69d's room layers of the
steps, and the rooms' ambient beds.

usage: python3 -I make_pack.py --donor <folder> --live <folder> --out <packs folder>/room-acoustics-<version>

--donor  0.69d's files at their game paths (`vostok-port extract --db <0.69d resources.00-NN.db split>
         --path <path> --output <folder>/<path>`, with a porter that reads 0.69d's 16-byte configs):
         the four step room composites below and the 0.69d composites, collections, singles (.high.ogg,
         .high.rms, .raw_options) and sounds/spl presets they reach; and the nine maps'
         projects/<level>/day_tdm/client_project, for their beds. Every file read is pinned together:
         DONOR_SHA256 is the sha256 of the list of `<path>\t<sha256>` lines, sorted.
--live   players' 0.26g files at their game paths: game_materials/game.materials and material.pairs,
         and the sounds/composite files the run and sprint pairs name.
--out    the pack's folder (a new one): pack.json and files/, for `vostok-port pack` and the
         manifest's `pack` row (release/content.tsv).

Needs oggdec (vorbis-tools) and ffmpeg (with libvorbis and libsoxr) on PATH, for the pitched samples
(`nix-shell -p python3 ffmpeg vorbis-tools`).

A composite_sound item may carry `sound_environment = "<room>"`: with exe patch 266 it plays only
where the sound's room (the zone of a placed sound's source, the listener's for a hud sound; the maps'
zones are edit list room-acoustics-1.json's, make_edits.py) is that room, as in 0.69d. The pack:

- 0.69d's samples, collections and presets these layers and beds play, converted and named as every
  sound of the 0.69d port (sounds-069/port.py: under `v069d`, presets `v069d_<name>`, the pitch baked
  into the audio), so nothing live is replaced.
- the steps: the run and sprint pairs, first and third person (rooms.STEP_ROOTS), take the room
  layers of 0.69d's step/environment_<kind> (their files here), flattened (rooms.room_items: 0.69d
  nests them in each ground's step composite, which is not ported yet): a pair whose sound is a
  collection gets a new composite (rooms.step_composite) of that collection, untagged at 0-2000 m (it
  plays as before), and the room layers, which make_edits.py points the pair at. A pair's composite
  takes them in the edit list, not here: crouch-steps-1.json copies the walking composites for the
  crouch pairs after the packs, and its copies must stay without them (0.69d has no crouch room
  layer; their filenames would take its crouch/ prefix).
- the beds: the single sound each map's environment loops (rooms.bed).

The guns' rooms are not here: a gun plays its 0.69d item's own composites, which nest 0.69d's room
roots as they are (pack gun-sounds-069d, sounds-069/make_guns.py).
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
VERSION = '3'
DONOR_SHA256 = '88c14746dbba4d920bf4728567faf7924dcfd35b9b45b790ec677400f27f3f03'
ALWAYS = 2000


def composite_file(items):
    return rooms.serialize(rooms.typed({'composite_sound': {
        'use_master_layer_index': False, 'master_layer_index': 0, 'sound_items': items}}))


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
    per_root = {}

    def layers(root):
        if root not in per_root:
            per_root[root] = rooms.room_items(donor, root)
            for item in per_root[root]:
                pack.sound(item['resource_type'], item['_source'])
        return per_root[root]

    made = {}
    counts = collections.Counter()
    seen = set()
    for kind, sound_type, sound in sorted(rooms.step_pairs(live)):
        items = [rooms.as_item(i) for i in layers(rooms.STEP_ROOTS[kind])]
        if sound_type == rooms.RES_COMPOSITE:
            rooms.live_items(live, sound)
            if sound not in seen:
                seen.add(sound)
                counts[kind, 'composites (their room layers: the edit list)'] += 1
        elif sound_type == rooms.RES_COLLECTION:
            new = rooms.step_composite(kind, sound)
            if new not in made:
                own = {'enabled': True, 'filename': sound, 'max_distance': ALWAYS, 'min_distance': 0,
                       'resource_type': rooms.RES_COLLECTION, 'start_offset': 0, 'start_offset_max': 0}
                made[new] = composite_file([own] + items)
                pack.add(f'sounds/composite/{new}.composite_sound', made[new])
                counts[kind, 'new composites'] += 1
        else:
            raise SystemExit(f'{kind} {sound}: a step sound of resource type {sound_type}')
    for (kind, what), n in sorted(counts.items()):
        print(f'steps {kind} ({rooms.STEP_ROOTS[kind]}, {len(per_root[rooms.STEP_ROOTS[kind]])} room items): '
              f'{n} {what}')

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
    if DONOR_SHA256 and digest != DONOR_SHA256:
        sys.exit(f'the donor files read: sha256 {digest}, not the pinned {DONOR_SHA256}')
    pack.write(a.out)
    version = port.tools()
    print(f'pitch baked: {dict(sorted(pack.baked.items()))} ({version})')
    manifest = {
        'format_version': 1, 'id': PACK_ID, 'version': VERSION, 'target_build': '0.26g',
        'description': "0.69d's room acoustics for exe patch 266: new composites of the run and sprint step "
                       "collections with 0.69d's step room layers, tagged sound_environment; the layers' samples "
                       "and the rooms' ambient beds, at v069d paths",
        'operations': [{'op': 'add_file', 'path': p} for p in sorted(pack.files)],
        'notes': [f'made by srp-026g/scripts/room-acoustics/make_pack.py from 0.69d (donor files sha256 {digest}) '
                  f'and players\' 0.26g files (sha256 {live.digest()}); its files: sha256 {pack.digest()} '
                  f'(the list of <path>\\t<sha256>, sorted), {sum(pack.baked.values())} samples with their pitch '
                  f'baked in by {version}'],
    }
    (a.out / 'pack.json').write_text(json.dumps(manifest, indent=2) + '\n')
    size = sum(len(d) for d in pack.files.values())
    kinds = collections.Counter(p.rsplit('.', 1)[-1] for p in pack.files)
    print(f'{len(made)} new composites; {len(pack.presets)} presets ({sorted(pack.presets)})')
    print(f'{a.out}: {len(pack.files)} files ({dict(sorted(kinds.items()))}), {size} bytes; '
          f'donor sha256 {digest}; pack.json sha256 {port.sha256((a.out / "pack.json").read_bytes())}')


if __name__ == '__main__':
    main()
