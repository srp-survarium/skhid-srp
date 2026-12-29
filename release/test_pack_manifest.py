"""A content pack's file list (pack_manifest.py), and what it stops when the content is laid."""
import contextlib
import io
import json
from pathlib import Path
import shutil
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from types import SimpleNamespace
import build  # noqa: E402
import pack_manifest  # noqa: E402

LEAF = 'models/props/door/leaf.model/settings'
FRAME = 'models/props/door/frame.model/settings'


class PackLists(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)

    def make(self, folder, leaf=b'new leaf', seal=True):
        """A pack door@1 as a maker writes it."""
        pack = self.root / folder / 'door-1'
        paths = [LEAF, FRAME]
        for path, data in zip(paths, (leaf, b'frame')):
            (pack / 'files' / path).parent.mkdir(parents=True, exist_ok=True)
            (pack / 'files' / path).write_bytes(data)
        spec = {'format_version': 1, 'id': 'door', 'version': '1', 'target_build': '0.26g',
                'operations': [{'op': 'add_file', 'path': path} for path in paths]}
        (pack / 'pack.json').write_text(json.dumps(spec, indent=2) + '\n', newline='\r\n')
        if seal:
            pack_manifest.seal(pack)
        return pack

    def differences(self, pack):
        return pack_manifest.differences(pack, pack_manifest.read_spec(pack))

    def test_the_same_files_give_the_same_bytes(self):
        first, second = self.make('a'), self.make('b')
        data = (first / 'pack.json').read_bytes()
        self.assertEqual(data, (second / 'pack.json').read_bytes())
        self.assertNotIn(b'\r', data)
        self.assertEqual(data, pack_manifest.seal(first))
        rows = json.loads(data)['files']
        self.assertEqual([row['path'] for row in rows], [f'files/{FRAME}', f'files/{LEAF}'])
        self.assertEqual(rows[0]['size'], len(b'frame'))
        self.assertEqual(rows[0]['sha256'], pack_manifest.sha256(b'frame'))

    def test_another_leaf_is_another_pack_json(self):
        old, new = self.make('old', leaf=b'old leaf'), self.make('new')
        self.assertNotEqual((old / 'pack.json').read_bytes(), (new / 'pack.json').read_bytes())
        self.assertEqual(pack_manifest.plain((old / 'pack.json').read_bytes()),
                         pack_manifest.plain((new / 'pack.json').read_bytes()))

    def test_missing_extra_and_different_files_are_named(self):
        pack = self.make('a')
        self.assertEqual(self.differences(pack), [])
        (pack / 'files' / LEAF).write_bytes(b'old leaf')
        (pack / 'files' / FRAME).unlink()
        (pack / 'files/left.txt').write_bytes(b'')
        self.assertEqual(self.differences(pack), [
            f'pack door@1 ({pack}): files/left.txt is extra, not in the pack\'s list',
            f'pack door@1 ({pack}): files/{FRAME} is missing',
            f'pack door@1 ({pack}): files/{LEAF} differs from the pack\'s list'])

    def test_a_released_pack_has_no_list_and_is_taken_as_it_is(self):
        pack = self.make('a', seal=False)
        self.assertIsNone(self.differences(pack))
        self.assertFalse(pack_manifest.verify(pack))

    def test_a_pack_built_again_is_the_released_one_without_its_list(self):
        pack = self.make('a', seal=False)
        released = (pack / 'pack.json').read_bytes().replace(b'\r\n', b'\n')
        pack_manifest.seal(pack)
        self.assertNotEqual((pack / 'pack.json').read_bytes(), released)
        self.assertTrue(pack_manifest.known_as((pack / 'pack.json').read_bytes(), pack_manifest.sha256(released)))
        pack_manifest.unlist(pack)
        self.assertEqual((pack / 'pack.json').read_bytes(), released)

    def lay(self, pack, pin):
        """release/build's check of the packs it lays, up to invoking vostok-port."""
        rows = [('pack', 'door@1', pin, '', 'content.tsv:1')]
        work = self.root / 'work'
        shutil.rmtree(work, ignore_errors=True)
        (work / 'packs').mkdir(parents=True)
        data = SimpleNamespace(archives=['base.db'], work=work, put=lambda *a: None)
        args = SimpleNamespace(packs=str(pack.parent), vostok_port='false')
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            build.compose(rows, data, args)
        return out.getvalue()

    def test_a_stale_folder_stops_the_laying(self):
        stale, new = self.make('old', leaf=b'old leaf'), self.make('new')
        pin = pack_manifest.sha256((new / 'pack.json').read_bytes())
        with self.assertRaisesRegex(build.Problem, r'door@1: .*pack\.json is another one'):
            self.lay(stale, pin)
        # the new pack.json over the old files
        shutil.copyfile(new / 'pack.json', stale / 'pack.json')
        with self.assertRaisesRegex(build.Problem, f'door@1.*files/{LEAF} differs'):
            self.lay(stale, pin)

    def test_vostok_port_never_sees_the_list(self):
        pack = self.make('a')
        pin = pack_manifest.sha256((pack / 'pack.json').read_bytes())
        with self.assertRaises(build.Problem):
            self.lay(pack, pin)
        written = json.loads((self.root / 'work/packs/door-1/pack.json').read_text(encoding='utf-8'))
        self.assertNotIn('files', written)
        self.assertNotIn('base_db_sha256', written)
        self.assertEqual(written['operations'], pack_manifest.read_spec(pack)['operations'])


if __name__ == '__main__':
    unittest.main()
