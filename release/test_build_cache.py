"""Cache hits, missing pack files and corrupt bytes at release scale."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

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


if __name__ == "__main__":
    unittest.main()
