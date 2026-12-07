#!/usr/bin/env python3
"""Version the weapon-modules pack with the files a newer porter makes differently, nothing else.

usage: pack_over.py --from <packs>/weapon-modules-<n> --bundle <port-modules bundle> --version <m> --note <text>
                    [--table | --keep-maps]

The bundle is port-modules' output (make_pack.sh step 2, or a quick port of some guns with --only)
from a porter whose change touches what every gun shares (a module's model or material), not the
table or the masks. Every file of the source pack that the bundle makes with other bytes is
replaced; a file the bundle makes that the pack lacks is added, unless a pack of
release/content.tsv has it with the same bytes (pack from-bundle leaves out what players have).
The modules table stays the pack's (a quick port's holds its guns alone; a change to the table is
make_pack.sh's), as do the camouflage masks (made after the port; ../weapon-camo/make_packs.sh
passes new masks alone as the bundle).
With --keep-maps a gloss or Fresnel map the pack has stays the pack's: a quick port of some guns makes
a metalness map two albedos share from the first of them it meets, another than a full port's (the
weapons' own camouflages on their plain guns' parts, ../weapon-own-camo/sidecar.py's PLAIN).
With --table the bundle is a full port that adds guns (the weapons' own camouflages' bodies,
../weapon-own-camo/paints-069d.json): its table and its record are the new version's, the files it
adds are added, and every file the pack has stays the pack's (its masks, its maps); a file of the
pack other than a gloss or Fresnel map that the bundle makes otherwise stops it, as the port was
meant to change none.
Writes <packs>/weapon-modules-<m>
(refused if it is there; the files that stay are hard links to the source's) with the source's
record of the port beside it (but for --table, the bundle's guns and paints laid over it), and prints its pack.json sha256 for release/content.tsv.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil

TABLE = Path('gameplay/weapon_modules.srpm')
ROOT = Path(__file__).resolve().parents[3]


def players_have(packs, path, data):
    """A pack of the manifest (other than weapon-modules) holds `path` with these bytes."""
    for line in (ROOT / 'release/content.tsv').read_text().splitlines():
        kind, _, rest = line.partition('\t')
        if kind != 'pack' or rest.startswith('weapon-modules@'):
            continue
        pack_id, version = rest.split('\t', 1)[0].split('@')
        f = packs / f'{pack_id}-{version}' / 'files' / path
        if f.is_file() and f.read_bytes() == data:
            return True
    return False


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--from', dest='src', type=Path, required=True)
    ap.add_argument('--bundle', type=Path, required=True)
    ap.add_argument('--version', required=True)
    ap.add_argument('--note', required=True)
    mode = ap.add_mutually_exclusive_group()
    mode.add_argument('--table', action='store_true')
    mode.add_argument('--keep-maps', action='store_true')
    args = ap.parse_args()
    pack = json.loads((args.src / 'pack.json').read_text())
    assert pack['id'] == 'weapon-modules', pack['id']
    dst = args.src.parent / f"{pack['id']}-{args.version}"
    assert not dst.exists(), f'{dst}: refusing to replace a pack'
    overlay = args.bundle / 'overlay'
    made = sorted(p.relative_to(overlay) for p in overlay.rglob('*') if p.is_file())
    have = {Path(op['path']) for op in pack['operations']}
    assert all(op['op'] == 'add_file' for op in pack['operations'])
    changed = [f for f in made if f in have and f != TABLE
               and (overlay / f).read_bytes() != (args.src / 'files' / f).read_bytes()]
    added = [f for f in made if f not in have and not players_have(args.src.parent, f, (overlay / f).read_bytes())]
    if args.table or args.keep_maps:
        # (A gloss or Fresnel map stays the pack's, as make_pack.sh --maps-from keeps them.)
        changed = [f for f in changed if not f.name.endswith(('_fmap.dds', '_smap.dds'))]
    if args.table:
        assert not changed, f'the port makes {len(changed)} files of the pack otherwise: {[str(f) for f in changed[:20]]}'
        if (overlay / TABLE).read_bytes() != (args.src / 'files' / TABLE).read_bytes():
            changed = [TABLE]
    assert changed or added, 'the bundle makes every file as the pack has it'
    shutil.copytree(args.src / 'files', dst / 'files', copy_function=os.link)
    for f in changed + added:
        target = dst / 'files' / f
        target.unlink(missing_ok=True)
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(overlay / f, target)
        print(('replaced ' if f in have else 'added ') + str(f))
    pack['version'] = args.version
    pack['description'] = f"{pack['description']}; @{args.version}: {args.note}"
    pack['operations'] = sorted(pack['operations'] + [{'op': 'add_file', 'path': str(f)} for f in added],
                                key=lambda op: op['path'])
    (dst / 'pack.json').write_text(json.dumps(pack, indent=2) + '\n')
    record = args.bundle / 'modules-069d.json' if args.table else args.src.parent / f"{args.src.name}.modules-069d.json"
    if record.is_file():
        shutil.copyfile(record, args.src.parent / f'{dst.name}.modules-069d.json')
    if not args.table and record.is_file() and (args.bundle / 'modules-069d.json').is_file():
        # The quick port's guns and paints laid over the source's record of them.
        merged, port = (json.loads(f.read_text()) for f in (record, args.bundle / 'modules-069d.json'))
        for key in ('guns', 'paints'):
            merged[key].update(port.get(key, {}))
        (args.src.parent / f'{dst.name}.modules-069d.json').write_text(json.dumps(merged, indent=2) + '\n')
    print(f"{pack['id']}@{args.version}\t{hashlib.sha256((dst / 'pack.json').read_bytes()).hexdigest()}"
          f"\t{len(changed)} files replaced, {len(added)} added; every other file the source's")


if __name__ == '__main__':
    main()
