#!/usr/bin/env python3
"""Compile the inputs to resource-porter's 0.26g lighting and forward fog adapters.

    lighting_inputs.py <stock.db> <donor.db> <new directory> [recorded.tsv ...]

By default build the source list of three-maps-021-lighting@29 and
v021d-forward-fog@5. For a different stack, pass the input lists recorded by
the generators. They name the expected DXBC digests and resource paths.
Aliases can reuse a stock compilation irrespective of their include records.
The archives supply the permutation registries. No program is extracted.
"""
import argparse
from collections import defaultdict
import hashlib
from pathlib import Path
import re
import sys

from recover import Db, Fxc, HERE, family_profile, layered
from stock_schedule import finish


def requirements(files):
    requests = defaultdict(set)
    for path in files:
        for index, line in enumerate(path.read_text().splitlines(), 1):
            match = re.fullmatch(r'([0-9a-f]{64})\tshaders/sm_4_0/([\w.]+)/([\w]+)', line)
            if not match:
                sys.exit(f'{path}:{index}: expected a DXBC sha256 and shader path')
            digest, family, key = match.groups()
            requests[digest].add((family, key))
    if not requests:
        sys.exit('no shader inputs recorded')
    return requests


def baseline(sources):
    selections = defaultdict(set)
    for line in (HERE / 'lighting-inputs.tsv').read_text().splitlines():
        if line.startswith('#'):
            continue
        name, family, key = line.split('\t')
        db, _ = sources[name]
        keys = db.families[family] if key == '*' else [key]
        selections[name].update((family, k) for k in keys)
    return selections


def flags(name, db, family, key):
    # A caller's list supplies hints. Only filenames known to the registry
    # are eligible. Patch 14 adds a scrolling slot to the native mask.
    if name == 'scroll':
        if family != 'forward_base.ps':
            return None
        mask = set(db.masks[family]) | {'CONFIG_USE_UV_SCROLLING'}
        readings = db.registry.readings(key, mask)
        if len(readings) == 1 and dict(readings[0])['CONFIG_USE_UV_SCROLLING'] == '1':
            return readings[0]
    elif key in db.families.get(family, ()):
        return db.registry.defines(family, key)
    return None


def rebuild(stock, donor, lists, out, jobs):
    fxc = Fxc(jobs)
    root = HERE / 'stock/sm_4_0'
    native = Db(stock)
    sources = {
        'native': (native, root),
        'donor': (Db(donor), layered(HERE / 'stock-021d/sm_4_0', root)),
        'scroll': (native, layered(HERE / 'patch-14/sm_4_0', root)),
    }
    requests = requirements(lists) if lists else None
    plan = baseline(sources) if requests is None else None
    written = set()
    for name, (db, folder) in sources.items():
        if requests is None:
            pairs = plan[name]
        else:
            pairs = {pair for digest in requests.keys() - written for pair in requests[digest]}
        wanted, inputs = [], []
        for family, key in sorted(pairs):
            defines = flags(name, db, family, key)
            if defines is None:
                if requests is None:
                    sys.exit(f'unknown {name} shader {family}/{key}')
                continue
            inputs.append((folder / family, family_profile(family), defines))
            wanted.append((family, key))
        count = len(written)
        for (family, key), (built, errors) in zip(wanted, fxc.map(inputs), strict=True):
            if built is None:
                sys.exit(f'{name} {family}/{key}: {errors[-1000:]}')
            code = finish(built) if name == 'native' else built.data
            digest = hashlib.sha256(code).hexdigest()
            if digest not in written and (requests is None or digest in requests):
                (out / f'{digest}.dxbc').write_bytes(code)
                written.add(digest)
        print(f'{name}: {len(wanted)} permutations, {len(written) - count} distinct new inputs',
              flush=True)
    print(f'{len(written)} distinct compiled programs')
    if requests is not None and (missing := requests.keys() - written):
        for digest in sorted(missing)[:10]:
            family, key = min(requests[digest])
            print(f'missing {digest} {family}/{key}', file=sys.stderr)
        sys.exit(f'{len(missing)} lighting inputs have no matching source build')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('donor', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('lists', nargs='*', type=Path)
    parser.add_argument('-j', '--jobs', type=int, default=4)
    args = parser.parse_args()
    args.output.mkdir()
    rebuild(args.stock, args.donor, args.lists, args.output, args.jobs)


if __name__ == '__main__':
    main()
