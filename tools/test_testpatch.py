"""tools/testpatch.py's choices, without a game or srp-game-data."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import testpatch  # noqa: E402


class TestPatchTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def pack(self, version, ops):
        folder = self.root / f'p-{version}'
        folder.mkdir()
        (folder / 'pack.json').write_text(json.dumps({'id': 'p', 'version': str(version), 'operations': ops}))
        return folder

    def test_only_what_differs_is_packed_and_what_edit_lists_lay_on_is_left_out(self):
        lines = ['same a/x resources.db', 'differs a/y resources.db.patch_5', 'new b/z',
                 'differs gameplay/g resources.db server', 'new projects/p/client_project server']
        packed, left = testpatch.chosen(lines, {'projects/p/client_project': ['maps.tsv']})
        self.assertEqual(packed, [('a/y', False), ('b/z', False), ('gameplay/g', True)])
        self.assertEqual(left, [('projects/p/client_project', ['maps.tsv'])])

    def test_a_trees_bitmaps_replace_the_setups_own(self):
        # an earlier test's movie binds A (character 5) and B (6); the tree's A takes the place of its own
        sys.path.insert(0, str(Path(__file__).resolve().parent / 'actionscript'))
        import flash_tree
        import swf
        header = b'FWS\x0a' + b'\0' * 4 + b'\x00' + b'\x00\x18\x01\x00'
        jpeg = lambda cid: swf.tag(swf.DEFINE_BITS_JPEG2, bytes([cid, 0]) + b'jpeg')
        movie = swf.join(header, [(swf.DEFINE_BITS_JPEG2, jpeg(5)), (swf.DEFINE_BITS_JPEG2, jpeg(6)),
                                  (swf.SYMBOL_CLASS, swf.symbol_class([(5, 'A'), (6, 'B')])),
                                  (swf.END, b'\0\0')])
        _, tags = swf.split(flash_tree.without_bitmaps(movie, {'A'}))
        self.assertEqual(swf.symbol_classes(tags), [(6, 'B')])
        self.assertEqual(swf.character_ids(tags), {6})

    def test_hud_sheets_share_a_donor_and_prefer_a_staged_movie(self):
        def extract(binary, setup, path, out):
            out.mkdir()  # srp-game-data get refuses any existing destination
            return path.encode()

        files = {}
        read = testpatch.sheet_source(None, None, files, self.root)
        with patch.object(testpatch, 'setup_file', side_effect=extract) as get:
            self.assertEqual([read('lobby.swf') for _ in range(3)], [b'lobby.swf'] * 3)
            self.assertEqual(read('other.swf'), b'other.swf')
            files['lobby.swf'] = b'changed'
            self.assertEqual(read('lobby.swf'), b'changed')
            self.assertEqual(get.call_count, 2)

    def test_a_pack_whose_other_operations_changed_is_refused(self):
        files = [{'op': 'add_file', 'path': 'a/x'}]
        table = {'op': 'dictionary_add', 'table': 'maps_dict', 'entries': [{'id': 1}]}
        self.pack(1, files + [table])
        self.pack(3, [])                                   # newer: not what version 2 is held against
        two = self.pack(2, [{'op': 'replace_file', 'path': 'a/y', 'base_sha256': '0'}, table])
        self.assertEqual(testpatch.earlier_version(two, {'id': 'p', 'version': '2'}), self.root / 'p-1')
        self.assertIsNone(testpatch.other_ops_changed(two))
        self.assertEqual(sorted(testpatch.pack_files(two)[1]), ['a/y'])
        four = self.pack(4, files + [dict(table, entries=[{'id': 2}])])
        self.assertIn("dictionary_add operations differ from p-3's", testpatch.other_ops_changed(four))
        first = self.root / 'q-1'
        first.mkdir()
        (first / 'pack.json').write_text(json.dumps({'id': 'q', 'version': '1', 'operations': [table]}))
        self.assertIn('no earlier version', testpatch.other_ops_changed(first))


    def test_a_movie_tree_brings_the_dictionaries_of_the_texts(self):
        movie = self.root / 'lobby_menu'
        movie.mkdir()
        (movie / 'movie.json').write_text('{}')
        pack = self.pack(1, [])
        texts = str(testpatch.TEXTS)
        self.assertEqual(testpatch.with_texts([str(movie)]), (True, [str(movie)]))
        self.assertEqual(testpatch.with_texts([texts, 'a=b']), (True, ['a=b']))
        self.assertEqual(testpatch.with_texts([str(pack), 'a=b']), (False, [str(pack), 'a=b']))

if __name__ == '__main__':
    unittest.main()
