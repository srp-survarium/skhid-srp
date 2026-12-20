"""Cache hits, missing pack files and corrupt bytes at release scale."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build_content as build


class PackCache(unittest.TestCase):
    def test_large_step_needs_every_file_and_checks_the_bytes_on_read(self):
        with tempfile.TemporaryDirectory() as tmp:
            cache = build.Cache(Path(tmp))
            names = {str(n): build.sha256(str(n % 3).encode()) for n in range(5000)}
            for n in range(3):
                build.write_new(cache.blob_path(names[str(n)]), str(n).encode())
            entry = {"files": names, "said": "done"}
            build.write_new(cache.root / "steps" / "pack.json", json.dumps(entry).encode())
            with patch.object(build.os, "scandir", wraps=build.os.scandir) as scan:
                self.assertEqual(cache.get("pack"), (names, "done"))
                self.assertEqual(scan.call_count, len({d[:2] for d in names.values()}))
            path = cache.blob_path(names["2"])
            path.unlink()
            self.assertIsNone(cache.get("pack"))
            path.mkdir()
            self.assertIsNone(cache.get("pack"))
            path.rmdir()
            path.parent.rmdir()
            self.assertIsNone(cache.get("pack"))
            build.write_new(path, b"x")
            with self.assertRaises(build.Problem):
                cache.blob(names["2"])
            self.assertIsNone(cache.get("pack"))

    def test_small_step_and_pack_sources(self):
        with tempfile.TemporaryDirectory() as tmp:
            cache = build.Cache(Path(tmp))
            cache.put("one", {"empty": b""}, "done")
            with patch.object(build.os, "scandir", side_effect=AssertionError):
                names, _ = cache.get("one")
            file = cache.blob_path(names["empty"])
            self.assertEqual(build.pack_file_stat(file), (0, file.stat().st_mtime_ns))
            self.assertIsNone(build.pack_file_stat(file.parent))
            file.unlink()
            self.assertIsNone(build.pack_file_stat(file))
            self.assertIsNone(cache.get("one"))


class PublishedPacks(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.pin = build.sha256(b'pack')
        self.rows = [('pack', 'first@1', self.pin, 'first', 'row 1'),
                     ('pack', 'last@2', self.pin, 'last', 'row 2')]
        self.base = Mock(of={})
        self.base.game.get.return_value = {'a': b'a', 'b': b'b'}
        self.receipt = self.root / 'files.tsv'
        self.entries = (f'pack\tlast@2\t{self.pin}\n'
                        f'{build.sha256(b"first")}\t{build.sha256(b"a")}\ta\n'
                        f'-\t{build.sha256(b"b")}\tb\n')
        self.receipt.write_text(self.entries + f'files\t2\t{build.sha256(self.entries.encode())}\n')
        self.world = build.World(build.Cache(None))
        self.world.put('a', b'first', 'first')

    def test_only_the_exact_pins_and_only_when_absent(self):
        rows, keep = build.published_packs(self.rows, self.root, self.root)
        self.assertEqual(rows, self.rows[:1])
        self.assertEqual(set(keep), {'a', 'b'})
        build.verify_published(keep, ['base', '1', '2'], self.base, self.world)
        self.base.game.get.assert_called_once_with(['base', '1', '2'], ['a', 'b'])
        same = {'a': ('same', '1'), 'b': ('same', '2')}
        build.unchanged_published(keep, self.world, same)
        with self.assertRaises(build.Problem):
            build.unchanged_published(keep, self.world, {'a': ('same', '1')})
        self.world.put('b', b'changed', 'edit')
        with self.assertRaises(build.Problem):
            build.unchanged_published(keep, self.world, same)
        other = self.rows[:1] + [('pack', 'last@2', build.sha256(b'new'), '', '')]
        self.assertEqual(build.published_packs(other, self.root, self.root), (other, {}))
        (self.root / 'last-2').mkdir()
        (self.root / 'last-2/pack.json').write_bytes(b'pack')
        self.assertEqual(build.published_packs(self.rows, self.root, self.root), (self.rows, {}))

    def test_changed_parent_live_or_unexpected_prior_file_stops_the_build(self):
        _, keep = build.published_packs(self.rows, self.root, self.root)
        self.base.of['b'] = 'resources.db'
        with self.assertRaisesRegex(build.Problem, 'b: a source'):
            build.verify_published(keep, [], self.base, self.world)
        self.base.of.clear()
        self.base.game.get.return_value['a'] = b'wrong'
        with self.assertRaisesRegex(build.Problem, 'a: players'):
            build.verify_published(keep, [], self.base, self.world)
        self.world.put('a', b'updated', 'first')
        with self.assertRaisesRegex(build.Problem, 'a: a source'):
            build.verify_published(keep, [], self.base, self.world)

    def test_omitting_a_replacement_cannot_revert_it_to_the_earlier_pack(self):
        original = self.receipt.read_text()
        for text in (self.entries, original.replace(self.entries.splitlines(True)[1], ''),
                     original.replace('\ta\n', '\tc\n')):
            self.receipt.write_text(text)
            with self.assertRaises(build.Problem):
                build.published_packs(self.rows, self.root, self.root)

    def test_invalid_or_duplicate_paths_are_never_read(self):
        for path in ('../outside', '/root', 'bad\\name', 'bad:stream', 'a', ''):
            entries = self.entries + f'-\t{self.pin}\t{path}\n'
            self.receipt.write_text(entries + f'files\t3\t{build.sha256(entries.encode())}\n')
            with self.assertRaisesRegex(build.Problem, 'invalid or duplicate'):
                build.published_packs(self.rows, self.root, self.root)


if __name__ == "__main__":
    unittest.main()
