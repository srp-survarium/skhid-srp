"""release/pack_bakes.py with stand-ins for bake-share, ao-bake and srp-game-data: which map versions go into which pack,
what a second bake keeps of the first, and that nothing is left behind by a bake that is refused."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

PROGRAM = Path(__file__).resolve().with_name('pack_bakes.py')
# bake-share <out> [--keep <folder>] <in>...: every version's files, its index with a head that names the one bundle; that is
# what all of them hold. Of --keep it writes which bundles the folder has.
SHARE = '''#!{python}
import hashlib, struct, sys
from pathlib import Path
words = sys.argv[1:]
out = Path(words.pop(0))
if words[0] == '--keep':
    kept = sorted(file.name for file in (Path(words[1]) / 'baked_ao/store').iterdir())
    (Path(__file__).parent / 'kept').write_text(' '.join(kept))
    del words[:2]
files = {{}}
for one in map(Path, words):
    assert (one / 'baked_ao/store').is_dir()
    for file in (one / 'baked_ao').glob('*/*.ao[sg]*'):
        data = file.read_bytes()
        files[file.relative_to(one)] = data[112:] if data.startswith(b'SRPAOSRF') else data
bundle = b''.join(files[path] for path in sorted(files))
name = hashlib.sha256(bundle).digest()[:16]
head = b'SRPAOSRF' + struct.pack('<I60xII12x', 8, 1, 0) + name + struct.pack('<I', len(bundle))
for path, data in files.items():
    (out / path).parent.mkdir(parents=True, exist_ok=True)
    (out / path).write_bytes((head if path.suffix == '.aosurf' else b'') + data)
(out / 'baked_ao/store').mkdir()
(out / 'baked_ao/store' / (name.hex() + '.aobundle')).write_bytes(bundle)
'''
# ao-bake --game <g> --surfaces <s> --check <files>: refuses a file that says it is of another model.
CHECK = '''#!{python}
import sys
from pathlib import Path
assert sys.argv[1::2] == ['--game', '--surfaces', '--check']
bad = [file.name for file in Path(sys.argv[6]).rglob('*.aosurf') if b'other' in file.read_bytes()]
if bad:
    sys.exit('not the models that were baked: ' + ' '.join(bad))
'''
# srp-game-data files|get --db <archive> [--patch <archive>]... [--out <folder> --paths <list>]: an archive is a file that
# holds a folder's path; a later one's files lie over the earlier ones'.
DATA = '''#!{python}
import shutil, sys
from pathlib import Path
words = dict(zip(sys.argv[-4::2], sys.argv[-3::2]))
files = {{}}
for kind, archive in zip(sys.argv[2::2], sys.argv[3::2]):
    if kind in ('--db', '--patch'):
        folder = Path(Path(archive).read_text())
        files.update((file.relative_to(folder).as_posix(), file) for file in folder.rglob('*') if file.is_file())
if sys.argv[1] == 'files':
    print(''.join(f'{{path}}\\t1\\t00000000\\tresources.db.patch_1\\n' for path in files), end='')
else:
    for path in Path(words['--paths']).read_text().split():
        to = Path(words['--out']) / path
        to.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(files[path], to)
'''
HEAD = '# a header\npack\tolder@1\t' + 'a' * 64 + '\tan older pack\nedit\tlist.json\t-\tan edit list\n'


class PackBakes(unittest.TestCase):
    def setUp(self):
        self.top = Path(tempfile.mkdtemp(prefix='pack-bakes-'))
        self.addCleanup(shutil.rmtree, self.top)
        self.packs, self.manifest = self.top / 'packs', self.top / 'content.tsv'
        self.packs.mkdir()
        self.manifest.write_text(HEAD)
        self.released = self.top / 'released.tsv'
        self.released.write_text(HEAD)
        self.players = [self.archive('resources.db', self.top / 'nothing')]
        for name, body in (('bake-share', SHARE), ('ao-bake', CHECK), ('srp-game-data', DATA)):
            (self.top / name).write_text(body.format(python=sys.executable))
            (self.top / name).chmod(0o755)

    def archive(self, name, folder):
        (self.top / name).write_text(str(folder))
        return self.top / name

    def operations(self, pack):
        spec = json.loads((self.packs / pack / 'pack.json').read_text())
        return {one['path']: (one['op'], one.get('base_sha256')) for one in spec['operations']}

    def bake(self, name, versions):
        """A folder of a bake: {'level/day_4': what its files hold}."""
        folder = self.top / name
        (folder / 'baked_ao/store').mkdir(parents=True)
        (folder / 'baked_ao/store/raw.aobundle').write_text('raw')
        for version, text in versions.items():
            for kind in ('aosurf', 'aogrid'):
                file = folder / f'baked_ao/{version}.{kind}'
                file.parent.mkdir(exist_ok=True)
                file.write_text(f'{kind} {text}')
        return folder

    def run_it(self, *bakes):
        done = subprocess.run(
            [sys.executable, '-I', PROGRAM, '--game', self.top, '--surfaces', self.top, '--packs', self.packs,
             '--manifest', self.manifest, '--released', self.released,
             *(word for archive in self.players for word in ('--players', archive)), '--ao-bake', self.top / 'ao-bake', '--bake-share', self.top / 'bake-share',
             '--game-data', self.top / 'srp-game-data', *bakes], capture_output=True, text=True)
        left = [path.name for path in self.packs.iterdir() if path.name.startswith('.')]
        self.assertEqual(left, [], 'nothing half made stays')
        return done.returncode, done.stdout + done.stderr

    def rows(self):
        lines = [line.split('\t') for line in self.manifest.read_text().splitlines()]
        return {line[1]: line[2] for line in lines if line[0] == 'pack' and line[1].startswith('bakes-')}

    def versions(self, pack):
        return sorted(path.stem for path in (self.packs / pack / 'files').rglob('*.aosurf'))

    def test_a_pack_a_map_with_its_weathers_and_a_row_each_after_the_packs(self):
        bake = self.bake('raw', {'radar/day_4': 'a', 'radar_evn/evening_4': 'b', 'fort/day_4': 'c'})
        code, said = self.run_it(bake)
        self.assertEqual(code, 0, said)
        self.assertEqual(sorted(self.rows()), ['bakes-fort@1', 'bakes-radar@1'])
        self.assertEqual(self.versions('bakes-radar-1'), ['day_4', 'evening_4'])
        kinds = [line.split('\t')[0] for line in self.manifest.read_text().splitlines()]
        self.assertEqual(kinds, ['# a header', 'pack', 'pack', 'pack', 'edit'])
        folder = self.packs / 'bakes-fort-1'
        manifest = (folder / 'pack.json').read_bytes()
        self.assertEqual(self.rows()['bakes-fort@1'], hashlib.sha256(manifest).hexdigest())
        sums = (folder / 'sums.sha256').read_bytes()
        self.assertIn(hashlib.sha256(sums).hexdigest(), json.loads(manifest)['description'])
        subprocess.run(['sha256sum', '--quiet', '-c', 'sums.sha256'], cwd=folder, check=True)

    def test_one_version_baked_again_keeps_the_others_and_an_unchanged_map_its_pack(self):
        self.run_it(self.bake('first', {'fort/day_4': 'a', 'fort/day_8': 'b', 'radar/day_4': 'c'}))
        before = self.manifest.read_text()
        code, said = self.run_it(self.bake('same', {'radar/day_4': 'c'}))
        self.assertEqual((code, self.manifest.read_text()), (0, before), said)
        self.assertIn('bakes-radar@1: the same files, it stays', said)
        code, said = self.run_it(self.bake('again', {'fort/day_8': 'new'}))
        self.assertEqual(code, 0, said)
        self.assertEqual(sorted(self.rows()), ['bakes-fort@2', 'bakes-radar@1'])
        files = self.packs / 'bakes-fort-2/files/baked_ao/fort'
        self.assertEqual([(files / f'{one}.aosurf').read_bytes()[112:] for one in ('day_4', 'day_8')],
                         [b'aosurf a', b'aosurf new'])
        self.assertTrue((self.packs / 'bakes-fort-1').is_dir(), 'an earlier pack is never touched')

    def test_an_archive_goes_in_as_a_folder_does(self):
        archive = self.archive('resources.db.patch_1', self.bake('raw', {'fort/day_4': 'a', 'radar/day_4': 'b'}))
        code, said = self.run_it(archive)
        self.assertEqual(code, 0, said)
        self.assertEqual(self.versions('bakes-radar-1'), ['day_4'])

    def test_a_path_players_have_is_replaced_and_any_other_added(self):
        self.run_it(self.bake('first', {'fort/day_4': 'a', 'fort/day_8': 'b'}))
        old, = (self.packs / 'bakes-fort-1/files/baked_ao/store').iterdir()
        self.assertEqual({op for op, _ in self.operations('bakes-fort-1').values()}, {'add_file'})
        # It is released, and over it a patch with other bytes at one path: players have the last archive's.
        first = self.packs / 'bakes-fort-1/files'
        later = self.top / 'later'
        (later / 'baked_ao/fort').mkdir(parents=True)
        (later / 'baked_ao/fort/day_8.aogrid').write_text('aogrid later')
        self.players += [self.archive('resources.db.patch_2', first), self.archive('resources.db.patch_3', later)]
        code, said = self.run_it(self.bake('again', {'fort/day_4': 'new', 'fort/evening_4': 'c'}))
        self.assertEqual(code, 0, said)
        sha = {file: hashlib.sha256((folder / 'baked_ao/fort' / file).read_bytes()).hexdigest() for folder, file in (
            (first, 'day_4.aosurf'), (first, 'day_4.aogrid'), (first, 'day_8.aosurf'), (later, 'day_8.aogrid'))}
        operations = self.operations('bakes-fort-2')
        bundle, = [path for path in operations if path.startswith('baked_ao/store/')]
        self.assertEqual(operations, {
            **{f'baked_ao/fort/{file}': ('replace_file', digest) for file, digest in sha.items()},
            'baked_ao/fort/evening_4.aosurf': ('add_file', None), 'baked_ao/fort/evening_4.aogrid': ('add_file', None),
            bundle: ('add_file', None)})
        self.assertEqual((self.top / 'kept').read_text(), old.name, 'the bundles players have are offered to be kept')

    def test_a_released_pack_is_read_from_players_files_and_its_folder_not_needed(self):
        self.run_it(self.bake('first', {'fort/day_4': 'a', 'fort_rain/rain_4': 'b', 'radar/day_4': 'c'}))
        shutil.copy(self.manifest, self.released)
        for name in ('fort', 'radar'):
            shutil.move(self.packs / f'bakes-{name}-1/files', self.top / f'players-{name}')
            shutil.rmtree(self.packs / f'bakes-{name}-1')
        self.players += [self.archive('resources.db.patch_2', self.top / 'players-fort'),
                         self.archive('resources.db.patch_3', self.top / 'players-radar')]
        code, said = self.run_it(self.bake('same', {'fort/day_4': 'a'}))
        self.assertEqual(code, 0, said)
        self.assertIn('bakes-fort@1: the same files, it stays', said)
        code, said = self.run_it(self.bake('again', {'fort/day_4': 'new'}))
        self.assertEqual(code, 0, said)
        self.assertEqual(self.versions('bakes-fort-2'), ['day_4', 'rain_4'], 'the rain is players\', no other map\'s')
        files = self.packs / 'bakes-fort-2/files/baked_ao'
        self.assertEqual((files / 'fort_rain/rain_4.aosurf').read_bytes()[112:], b'aosurf b')
        self.assertFalse((files / 'radar').exists())
        self.assertIn('new to players', said)
        # The second is not released: its folder is what the third needs.
        shutil.rmtree(self.packs / 'bakes-fort-2')
        code, said = self.run_it(self.bake('third', {'fort/day_4': 'newer'}))
        self.assertNotEqual(code, 0)
        self.assertIn('not released yet, is not here', said)

    def test_an_unchanged_file_is_replaced_by_its_own_bytes(self):
        bake = self.bake('raw', {'fort/day_4': 'a'})
        self.run_it(bake)
        released = self.top / 'released'
        shutil.move(self.packs / 'bakes-fort-1/files', released)
        shutil.rmtree(self.packs / 'bakes-fort-1')
        self.manifest.write_text(HEAD)
        self.players.append(self.archive('resources.db.patch_2', released))
        code, said = self.run_it(bake)
        self.assertEqual(code, 0, said)
        operations = self.operations('bakes-fort-1')
        self.assertTrue(any(path.startswith('baked_ao/store/') for path in operations))
        self.assertEqual(operations, {path: ('replace_file', hashlib.sha256((released / path).read_bytes()).hexdigest())
                                      for path in operations})

    def test_a_released_row_stays_and_one_that_is_not_gives_its_place(self):
        self.run_it(self.bake('first', {'fort/day_4': 'a'}))
        row = next(line for line in self.manifest.read_text().splitlines() if 'bakes-fort@1' in line)
        self.released.write_text(HEAD + row + '\n')
        self.players.append(self.archive('resources.db.patch_2', self.packs / 'bakes-fort-1/files'))
        self.manifest.write_text(self.manifest.read_text().replace('edit\t', 'pack\tnewer@1\t' + 'b' * 64 + '\ta later pack\nedit\t'))
        self.run_it(self.bake('second', {'fort/day_4': 'b'}))
        names = lambda: [line.split('\t')[1] for line in self.manifest.read_text().splitlines()[1:]]
        self.assertEqual(names(), ['older@1', 'bakes-fort@1', 'newer@1', 'bakes-fort@2', 'list.json'])
        self.assertIn(row, self.manifest.read_text().splitlines(), 'the released row, to the letter')
        code, said = self.run_it(self.bake('third', {'fort/day_4': 'c'}))
        self.assertEqual(code, 0, said)
        self.assertEqual(names(), ['older@1', 'bakes-fort@1', 'newer@1', 'bakes-fort@3', 'list.json'])

    def test_a_bake_of_other_models_is_refused_and_the_other_maps_go_on(self):
        code, said = self.run_it(self.bake('raw', {'fort/day_4': 'other', 'radar/day_4': 'b'}))
        self.assertNotEqual(code, 0)
        self.assertIn('bakes-fort: NOT PACKED: ao-bake: not the models that were baked: day_4.aosurf', said)
        self.assertEqual(list(self.rows()), ['bakes-radar@1'])
        self.assertFalse((self.packs / 'bakes-fort-1').exists())

    def test_what_nobody_can_mean_is_refused(self):
        a, b = self.bake('a', {'fort/day_4': 'a'}), self.bake('b', {'fort/day_4': 'b'})
        self.assertIn('give the one that counts', self.run_it(a, b)[1])
        self.assertIn('no bake', self.run_it(self.bake('none', {}))[1])
        self.run_it(a)
        shutil.rmtree(self.packs / 'bakes-fort-1')
        code, said = self.run_it(b)
        self.assertNotEqual(code, 0)
        self.assertIn('not released yet, is not here', said)


if __name__ == '__main__':
    unittest.main()
