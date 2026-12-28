"""release/build's rules: what players have is never made again, what is new works on it (build.py, players_data.py)."""
import contextlib
import io
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
import zlib

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'srp-026g/scripts/content-edit'), str(HERE.parent / 'tools/actionscript')]
import build
import flash_tree
from players_data import Data, Problem, Released, content_edit, edits_dir, read_manifest, sha256
import swf
from test_content_edit import cells_of, config, table, value, weapon

ITEM, GUN = 'gameplay/items/hat.options', 'gameplay/items/weapons/wpn_{}.options'
# As vostok-port pack patch: each pack's files into --out-dir; it says what it was asked.
VOSTOK = '''import json, shutil, sys
from pathlib import Path
args = sys.argv[1:]
out, packs = Path(args[args.index('--out-dir') + 1]), [Path(args[n + 1]) for n, a in enumerate(args) if a == '--pack']
for pack in packs:
    spec = json.loads((pack / 'pack.json').read_text())
    if 'base_db_sha256' in spec or set(spec['requires']) - {json.loads((p / 'pack.json').read_text())['id'] for p in packs}:
        sys.exit('asks for what is not given')
    for operation in spec['operations']:
        target = out / operation['path']
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(pack / 'files' / operation['path'], target)
print('patched')
'''


class Players(Data):
    """Players' files out of a dict."""

    def __init__(self, files, work):
        self.archives, self.work, self.count, self.made, self.why = ['base'], work, 0, {}, {}
        self.files, self.live = files, {path: len(data) for path, data in files.items()}

    def extract(self, paths, folder):
        for path in paths:
            (folder / path).parent.mkdir(parents=True, exist_ok=True)
            (folder / path).write_bytes(self.files[path])


class Build(unittest.TestCase):
    """Revision 42 is out: pack hat@1, hat-1.json over it, and a table of two guns."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.top = Path(folder.name)
        self.tree, self.packs = self.top / 'tree', self.top / 'packs'
        self.edits = edits_dir(self.tree)
        self.edits.mkdir(parents=True)
        for program in edits_dir(HERE.parent).glob('*.py'):
            (self.edits / program.name).symlink_to(program)
        (self.tree / '.gitignore').write_text('*.py\n')
        (self.top / 'vostok.py').write_text(VOSTOK)
        self.list('hat-1.json', cost=(1, 2))
        self.table(a='0.5', b='0.4')
        self.rows = {'pack': [('hat@1', 'a' * 64)], 'edit': [('hat-1.json', '-'), ('weapon-stats.tsv', '-')]}
        self.live = {ITEM: bytes(config({'cost': 2, 'weight': 3})), GUN.format('a'): bytes(weapon(0.5, '50')),
                     GUN.format('b'): bytes(weapon(0.4, '40')), GUN.format('late'): bytes(weapon(0.9, '90'))}
        self.manifest()
        for command in ('init -q', 'add -A', '-c user.name=t -c user.email=t@t commit -qm out', 'tag 026g-rev42'):
            subprocess.run(['git', '-C', self.tree, *command.split()], check=True)

    def list(self, name, file=ITEM, **values):
        (self.edits / name).write_text(json.dumps({'_about': 'a test', 'set': [
            {'file': file, 'path': key, 'from': was, 'to': to} for key, (was, to) in values.items()]}))

    def table(self, **damages):
        (self.edits / 'weapon-stats.tsv').write_text(table({f'wpn_{gun}': cells_of(damage) for gun, damage in damages.items()}))

    def manifest(self):
        path = self.tree / 'release/content.tsv'
        path.parent.mkdir(exist_ok=True)
        path.write_text(''.join(f'{kind}\t{name}\t{source}\twhat {name} is\n' for kind in ('pack', 'edit')
                                for name, source in self.rows[kind]))

    def pack(self, name, files, **more):
        ident, version = name.split('@')
        folder = self.packs / name.replace('@', '-')
        for path, data in files.items():
            (folder / 'files' / path).parent.mkdir(parents=True, exist_ok=True)
            (folder / 'files' / path).write_bytes(data)
        manifest = json.dumps({'id': ident, 'version': version, **more,
                               'operations': [{'op': 'add_file', 'path': path} for path in files]}).encode()
        (folder / 'pack.json').write_bytes(manifest)
        self.rows['pack'].append((name, sha256(manifest)))

    def build(self):
        """What the release after 42 makes: ({path: bytes}, the changes)."""
        self.manifest()
        work = Path(tempfile.mkdtemp(dir=self.top))
        vostok = self.top / 'vostok-port'
        vostok.write_text(f'#!/bin/sh\nexec {sys.executable} -I {self.top / "vostok.py"} "$@"\n')
        vostok.chmod(0o755)
        args = SimpleNamespace(tree=self.tree, packs=self.packs, vostok_port=vostok, released=42, out=work)
        with contextlib.redirect_stdout(io.StringIO()):
            released, rows = Released(self.tree, 42), read_manifest(self.tree)
            new, data = released.new_rows(rows), Players(self.live, work)
            build.compose([row for row in new if row[0] == 'pack'], data, args)
            build.edit_lists([row for row in new if row[0] == 'edit'], data, args)
            build.tables(data, released, args)
            build.write(data, rows, args)
        return {path: data.bytes(path) for path in data.made}, (work / 'changes.tsv').read_text(), data

    def test_nothing_changed_makes_nothing_and_needs_no_pack(self):
        made, changes, _ = self.build()
        self.assertEqual((made, len(changes.splitlines())), ({}, 1))

    def test_a_new_list_and_a_new_pack_work_on_players_files(self):
        self.pack('scarf@1', {'gameplay/items/scarf.options': bytes(config({'cost': 5}))}, requires=['hat'], base_db_sha256='0' * 64)
        self.list('hat-2.json', cost=(2, 4))
        self.list('scarf-1.json', 'gameplay/items/scarf.options', cost=(5, 6))
        self.rows['edit'] += [('hat-2.json', '-'), ('scarf-1.json', '-')]
        made, changes, _ = self.build()
        self.assertEqual(sorted(made), [ITEM, 'gameplay/items/scarf.options'])
        self.assertEqual([value(bytearray(made[ITEM]), key) for key in ('cost', 'weight')], [4, 3])
        self.assertEqual(value(bytearray(made['gameplay/items/scarf.options']), 'cost'), 6)
        self.assertIn(f'{ITEM}\tchanged\t', changes)
        self.assertIn('\tpack scarf@1, then edit scarf-1.json\n', changes)

    def test_a_packs_file_is_linked_never_copied(self):
        self.pack('scarf@1', {'textures/scarf.dds': b'picture'})
        _, _, data = self.build()
        self.assertTrue((data.work / 'patch/textures/scarf.dds').samefile(self.packs / 'scarf-1/files/textures/scarf.dds'))

    def test_a_released_row_that_changed_stops_and_says_what_to_do(self):
        self.list('hat-1.json', cost=(1, 9))
        with self.assertRaisesRegex(Problem, 'edit hat-1.json has changed. Players have it since revision 42 or before.*'
                                             'put the change in a new edit at the end'):
            self.build()
        self.list('hat-1.json', cost=(1, 2))
        self.rows['pack'][0] = ('hat@1', 'b' * 64)
        with self.assertRaisesRegex(Problem, 'pack hat@1 is no longer a row as it was'):
            self.build()

    def test_a_released_lists_note_may_change(self):
        text = (self.edits / 'hat-1.json').read_text()
        (self.edits / 'hat-1.json').write_text(text.replace('a test', 'said better'))
        self.assertEqual(self.build()[0], {})

    def test_a_new_row_above_released_ones_stops(self):
        self.list('hat-2.json', cost=(2, 4))
        self.rows['edit'].insert(0, ('hat-2.json', '-'))
        with self.assertRaisesRegex(Problem, 'edit hat-2.json is new and stands above released rows'):
            self.build()

    def test_the_first_row_of_a_kind_stands_above_nothing(self):
        released = Released(self.tree, 42)
        released.rows = [row for row in released.rows if row[0] != 'pack']
        self.assertEqual([row[1] for row in released.new_rows(read_manifest(self.tree))], ['hat@1'])

    def test_a_new_pack_must_be_here_and_the_one_named(self):
        self.pack('scarf@1', {'textures/scarf.dds': b'picture'})
        (self.packs / 'scarf-1/pack.json').write_text('{"id": "scarf", "version": "1", "operations": []}')
        with self.assertRaisesRegex(Problem, 'pack scarf@1: .*is another one'):
            self.build()
        (self.packs / 'scarf-1/pack.json').unlink()
        with self.assertRaisesRegex(Problem, 'pack scarf@1: no .*scarf-1/pack.json'):
            self.build()

    def test_a_tables_changed_row_alone_is_written(self):
        # wpn_late is a gun players have without a row: a whole table over players' files would refuse it.
        self.live['gameplay/static_game_parameters.options'] = bytes(config({'ui_properties': [
            {'prop_id': prop, 'comparable': True} for prop in (133, 137, 172, 171)]}))
        self.table(a='0.5', b='0.6')
        made, _, _ = self.build()
        guns = {path for path in made if '/weapons/' in path}
        self.assertEqual(guns, {GUN.format('b')})
        self.assertEqual(content_edit().cell_text(bytearray(made[GUN.format('b')]), content_edit().find(
            bytearray(made[GUN.format('b')]), 'parameters/bullet_damage')), '0.6')
        self.table(a='0.5')
        with self.assertRaisesRegex(Problem, 'row wpn_b is taken out'):
            self.build()


class IconSheets(unittest.TestCase):
    def movie(self, pixels, **sheets):
        tags = [(swf.DEFINE_BITS_LOSSLESS2, swf.tag(swf.DEFINE_BITS_LOSSLESS2, struct.pack('<HBHH', cid, 5, 1, 1) + zlib.compress(
            pixels[name]))) for name, cid in sheets.items()]
        return swf.join(b'FWS\x0a' + bytes(9), [*tags, (swf.SYMBOL_CLASS, swf.symbol_class([(c, n) for n, c in sheets.items()])),
                                                (swf.END, swf.tag(swf.END, b''))])

    def pixels(self, movie):
        _, tags = swf.split(movie)
        named = dict(swf.symbol_classes(tags))
        return {named[struct.unpack_from('<H', swf.payload(raw))[0]]: zlib.decompress(swf.payload(raw)[7:])
                for kind, raw in tags if kind == swf.DEFINE_BITS_LOSSLESS2}

    def test_the_packs_sheets_are_the_players_and_the_trees_own_stay(self):
        weapons, own = flash_tree.PACK_SHEETS[1], 'LobbyMenu_ModifierIcons'
        built = self.movie({weapons: b'none', own: b'tree'}, **{weapons: 3, own: 4})
        players = self.movie({weapons: b'guns', own: b'old!'}, **{own: 7, weapons: 9})
        self.assertEqual(self.pixels(flash_tree.with_pack_sheets(built, players)), {weapons: b'guns', own: b'tree'})


if __name__ == '__main__':
    unittest.main()
