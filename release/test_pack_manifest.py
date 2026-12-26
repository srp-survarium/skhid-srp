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
import build_content as build  # noqa: E402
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
        """build-content's check of the packs it lays, up to the composing."""
        rows = [('pack', 'door@1', pin, '', 'content.tsv:1')]
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            build.compose_packs(rows, [], [], 'vostok-port', pack.parent, None, None, None, None)
        return out.getvalue()

    def test_a_stale_folder_stops_the_laying(self):
        stale, new = self.make('old', leaf=b'old leaf'), self.make('new')
        pin = pack_manifest.sha256((new / 'pack.json').read_bytes())
        with self.assertRaisesRegex(build.Problem, 'door@1: .*pack.json has sha256'):
            self.lay(stale, pin)
        # the new pack.json over the old files
        shutil.copyfile(new / 'pack.json', stale / 'pack.json')
        with self.assertRaisesRegex(build.Problem, f'door@1 .*files/{LEAF} differs'):
            self.lay(stale, pin)

    def test_vostok_port_never_sees_the_list(self):
        pack = self.make('a')
        spec = pack_manifest.read_spec(pack)
        composer = build.Composer('vostok-port', [], [], '', [('door@1', '', '')], [pack], [spec],
                                  None, None, None, None)
        self.assertNotIn('files', json.loads(composer.run_manifest(0, None, {'door'})))
        part = json.loads(composer.run_manifest(0, [1], {'door'}))
        self.assertNotIn('files', part)
        self.assertEqual(part['operations'], [spec['operations'][1]])
        composer.specs = [pack_manifest.without_list(spec)]
        self.assertIsNone(composer.run_manifest(0, None, {'door'}))


if __name__ == '__main__':
    unittest.main()
