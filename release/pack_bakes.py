"""release/pack-bakes' work: finished bakes into one content pack a map, and its row in release/content.tsv."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tempfile

STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
ROW = re.compile(r'pack\tbakes-([a-z0-9_]+)@(\d+)\t([0-9a-f]{64})\t')
# A weather that is a level of its own.
WEATHER = re.compile(r'_(evn|rain)$')
VERSION = re.compile(r'baked_ao/([^/]+)/[^/]+\.(?:aosurf|aogrid)')
# A map version's index (srp-026g/crates/ao-grid/src/surface.rs): its magic and format, and the names of its bundles.
INDEX, FORMAT = b'SRPAOSRF', 8
SUMS = 'sums.sha256'


class Problem(Exception):
    pass


def sha256(path):
    with open(path, 'rb') as file:
        return hashlib.file_digest(file, 'sha256').hexdigest()


def run(*command):
    done = subprocess.run([str(word) for word in command], capture_output=True, text=True)
    if done.returncode:
        raise Problem(f'{Path(command[0]).name}: {(done.stderr.strip() or done.stdout.strip())}')
    return done.stdout


def projects(paths):
    """The map versions a bake's files are of: `<level>/<weather>_<mode>`."""
    return sorted(found[1] for found in map(re.compile(r'baked_ao/([^/]+/[^/]+)\.aosurf').fullmatch, paths) if found)


def map_of(project):
    """The map whose pack a map version `<level>/<weather>_<mode>` goes into."""
    return WEATHER.sub('', project.split('/')[0])


def bundles_of(index):
    """The paths of the bundles an index names."""
    data = index.read_bytes()
    if data[:8] != INDEX or struct.unpack_from('<I', data, 8)[0] != FORMAT:
        raise Problem(f'{index.name} of what players have is no index of format {FORMAT}')
    count, = struct.unpack_from('<I', data, 72)
    return {f'baked_ao/store/{data[at:at + 16].hex()}.aobundle' for at in range(92, 92 + 20 * count, 20)}


def paths_of(folder):
    return sorted(path.relative_to(folder).as_posix() for path in folder.rglob('*') if path.is_file())


class Bake:
    """A bake that goes in: a folder, or an archive of one, unpacked where it is asked for."""

    def __init__(self, path, game_data):
        self.path, self.game_data = path, game_data
        self.paths = paths_of(path) if path.is_dir() else \
            [line.split('\t')[0] for line in run(game_data, 'files', '--db', path).splitlines()]
        self.projects = projects(self.paths)
        if not self.projects:
            raise Problem(f'{path}: no bake (baked_ao/<level>/<weather>_<mode>.aosurf)')

    def files(self, work):
        if self.path.is_dir():
            return self.path
        listing = work.with_suffix('.txt')
        listing.write_text(''.join(path + '\n' for path in self.paths))
        run(self.game_data, 'get', '--db', self.path, '--out', work, '--paths', listing)
        return work


def part(files, names, folder):
    """The map versions `names` of the bake in `files` as a folder of links."""
    store = folder / 'baked_ao/store'
    store.parent.mkdir(parents=True)
    store.symlink_to((files / 'baked_ao/store').resolve())
    for name in names:
        for kind in ('.aosurf', '.aogrid'):
            link = folder / 'baked_ao' / (name + kind)
            link.parent.mkdir(exist_ok=True)
            link.symlink_to((files / 'baked_ao' / (name + kind)).resolve())
    return folder


def rows_of(manifest):
    """{map: (version, the pack.json's sha256, the line's number)} of the bakes' rows, a map's last."""
    rows = {}
    for number, line in enumerate(manifest.read_text(encoding='utf-8').splitlines()):
        found = ROW.match(line)
        if found:
            rows[found[1]] = int(found[2]), found[3], number
    return rows


def write_row(manifest, name, row, released):
    """The map's row: in the place of the one it has, or, when it has none or that one is released, after the last pack's."""
    lines = manifest.read_text(encoding='utf-8').splitlines()
    known = rows_of(manifest).get(name)
    if known and known[:2] not in released.get(name, ()):
        lines[known[2]] = row
    else:
        packs = [number for number, line in enumerate(lines) if line.startswith('pack\t')]
        lines.insert(packs[-1] + 1 if packs else len(lines), row)
    manifest.write_text('\n'.join(lines) + '\n', encoding='utf-8')


def released_rows(manifest):
    """{map: [(version, the pack.json's sha256)]} of the last release's manifest."""
    rows = {}
    for found in filter(None, map(ROW.match, manifest.read_text(encoding='utf-8').splitlines())):
        rows.setdefault(found[1], []).append((int(found[2]), found[3]))
    return rows


class Players:
    """The files players have: the released archives, laid over one another."""

    def __init__(self, archives, game_data):
        self.game_data = game_data
        self.layers = ['--db', archives[0], *(word for archive in archives[1:] for word in ('--patch', archive))]
        self.paths = {line.split('\t')[0] for line in run(game_data, 'files', *self.layers).splitlines()}

    def get(self, paths, folder):
        listing = folder.with_suffix('.txt')
        listing.write_text(''.join(path + '\n' for path in sorted(paths)))
        run(self.game_data, 'get', *self.layers, '--out', folder, '--paths', listing)
        return folder

    def sums(self, paths, work):
        """{path: sha256} of those of `paths` players have."""
        there = [path for path in paths if path in self.paths]
        folder = self.get(there, work / 'same-paths') if there else None
        return {path: sha256(folder / path) for path in there}

    def bake(self, name, work):
        """The map's bake as players have it, a folder as its pack's files; None when they have none."""
        versions = [path for path in self.paths if (found := VERSION.fullmatch(path)) and map_of(found[1]) == name]
        if not versions:
            return None
        folder = self.get(versions, work / 'players')
        store = set().union(*(bundles_of(folder / path) for path in versions if path.endswith('.aosurf')))
        self.get(store, work / 'players-store')
        (work / 'players-store/baked_ao/store').rename(folder / 'baked_ao/store')
        return folder


def operation(path, players):
    """vostok-port refuses to add a path there is, be it the same bytes, and to replace one there is not."""
    if path in players:
        return {'op': 'replace_file', 'path': path, 'base_sha256': players[path]}
    return {'op': 'add_file', 'path': path}


def finished(packs, name, version, digest):
    """The files of a map's pack that is not released, held to its row."""
    folder = packs / f'bakes-{name}-{version}'
    if not (folder / 'pack.json').is_file():
        raise Problem(f'bakes-{name}@{version}, the map\'s row and not released yet, is not here: {folder}')
    if sha256(folder / 'pack.json') != digest:
        raise Problem(f'{folder}/pack.json is not the one release/content.tsv names')
    return folder / 'files'


def pack(name, sources, options, players, work):
    """One map: `sources` are [(a bake, its versions of the map)]. What came of it, a line."""
    now, released = rows_of(options.manifest).get(name), released_rows(options.released)
    seen, inputs = {}, []
    for number, (bake, names) in enumerate(sources):
        for one in names:
            if one in seen:
                raise Problem(f'{one} is in {seen[one]} and in {bake.path}: give the one that counts')
            seen[one] = bake.path
        inputs.append(part(bake.files(work / f'bake-{number}'), names, work / f'in-{number}'))
    # A released pack is what players have, so it is read from there; its folder is nobody's to keep.
    theirs, kept, before = players.bake(name, work), [], None
    if now:
        before = theirs if now[:2] in released.get(name, ()) else finished(options.packs, name, now[0], now[1])
        if not before:
            raise Problem(f'bakes-{name}@{now[0]} is released, but players have no bake of the map')
        kept = [one for one in projects(paths_of(before)) if one not in seen]
        if kept:
            inputs.append(part(before, kept, work / 'in-before'))
    version = now[0] + 1 if now else 1
    target = options.packs / f'bakes-{name}-{version}'
    if target.exists():
        raise Problem(f'{target} is there already, but release/content.tsv does not name it')
    # Beside its place, so that it is there whole or not at all.
    making = Path(tempfile.mkdtemp(prefix=f'.bakes-{name}-', dir=options.packs))
    try:
        files = making / 'files'
        run(options.bake_share, files, *(('--keep', theirs) if theirs else ()), *inputs)
        run(options.ao_bake, '--game', options.game, '--surfaces', options.surfaces, '--check', files)
        paths = paths_of(files)
        digests = {path: sha256(files / path) for path in paths}
        if before and all((before / path).is_file() and sha256(before / path) == digests[path] for path in paths):
            return f'bakes-{name}@{now[0]}: the same files, it stays'
        sums = ''.join(f'{digest}  files/{path}\n' for path, digest in digests.items())
        (making / SUMS).write_text(sums)
        have = players.sums(paths, work)
        size = sum((files / path).stat().st_size for path in paths)
        new = sum((files / path).stat().st_size for path in paths if have.get(path) != digests[path])
        spec = {'format_version': 1, 'id': f'bakes-{name}', 'version': str(version), 'target_build': '0.26g',
                'description': f'The baked shade of {name} (exe patch 446; srp-026g/docs/notes/baked-ao.md), made by '
                               f'release/pack-bakes. {SUMS}: {hashlib.sha256(sums.encode()).hexdigest()}',
                'base_db_sha256': STOCK_DB, 'operations': [operation(path, have) for path in paths]}
        (making / 'pack.json').write_text(json.dumps(spec, indent=2) + '\n')
        making.chmod(0o755)
        making.rename(target)
    finally:
        shutil.rmtree(making, ignore_errors=True)
    versions = len(projects(paths))
    write_row(options.manifest, name, f'pack\tbakes-{name}@{version}\t{sha256(target / "pack.json")}\t'
              f'the baked shade of {name}, {versions} map versions, {size / 1e6:.0f} MB (exe patch 446; release/pack-bakes)', released)
    return (f'bakes-{name}@{version}: {versions} map versions, {len(paths)} files, {size / 1e6:.1f} MB'
            + (f', {new / 1e6:.1f} of it new to players' if have else '')
            + (f'; {len(kept)} of them as they were in @{now[0]}' if kept else ''))


def main():
    parser = argparse.ArgumentParser()
    for option in ('game', 'surfaces', 'packs', 'manifest', 'released', 'ao-bake', 'bake-share', 'game-data'):
        parser.add_argument(f'--{option}', type=Path, required=True)
    parser.add_argument('--players', type=Path, action='append', required=True)
    parser.add_argument('bakes', type=Path, nargs='+')
    options = parser.parse_args()
    players = Players(options.players, options.game_data)
    maps, faults = {}, []
    for path in options.bakes:
        bake = Bake(path, options.game_data)
        for name in sorted(set(map(map_of, bake.projects))):
            maps.setdefault(name, []).append((bake, [one for one in bake.projects if map_of(one) == name]))
    for name, sources in sorted(maps.items()):
        with tempfile.TemporaryDirectory(prefix=f'.bakes-{name}-', dir=options.packs) as work:
            try:
                print(pack(name, sources, options, players, Path(work)), flush=True)
            except Problem as problem:
                faults.append(name)
                print(f'bakes-{name}: NOT PACKED: {problem}', flush=True)
    if faults:
        raise Problem(f'{len(faults)} of {len(maps)} maps not packed: {" ".join(faults)}')


if __name__ == '__main__':
    try:
        main()
    except Problem as problem:
        sys.exit(f'pack-bakes: {problem}')
