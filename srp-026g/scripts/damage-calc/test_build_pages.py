"""Exercise the release page dependency order and both generations of dbgrab."""
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build_pages
import released


class SiteBuild(unittest.TestCase):
    def build(self, fail=False):
        calls = []
        raw_path = None

        def extract(dbgrab, stock, rows, patches, wanted, raw, leave):
            nonlocal raw_path
            raw_path = raw.resolve()
            raw.mkdir()
            self.assertEqual(len(wanted), len(set(wanted)))
            self.assertIn("gameplay/", wanted)
            self.assertIn("client_project", wanted)
            self.assertIn(build_pages.BATTERY_MESH, wanted)
            calls.append("extract")

        def run(script, *args):
            name = Path(script).parent.name
            self.assertEqual((Path(args[args.index("--work") + 1]) / "raw").resolve(), raw_path)
            if name == "skills-tab" and fail:
                raise RuntimeError("skill icons failed")
            if name == "maps-tab":
                self.assertIn("prepare", calls)
                self.assertIn("--icons", args)
            calls.append(name)

        with tempfile.TemporaryDirectory() as tmp:
            patches = Path(tmp) / "patches.tsv"
            patches.write_text("")
            argv = ["build_pages.py", "--list", str(patches), "--stock", "base", "--patches", tmp,
                    "--dbgrab", "dbgrab", "--ffdec", "ffdec"]
            with patch.object(sys, "argv", argv), patch.object(build_pages, "extract", extract), \
                    patch.object(build_pages.calculator, "run", run), \
                    patch.object(build_pages.calculator, "prepare", side_effect=lambda *_: calls.append("prepare")), \
                    patch.object(build_pages.calculator, "publish", side_effect=lambda *_: calls.append("publish")):
                if fail:
                    with self.assertRaisesRegex(RuntimeError, "skill icons"):
                        build_pages.main()
                else:
                    build_pages.main()
        return calls

    def test_build_once_with_shared_files(self):
        calls = self.build()
        self.assertEqual(calls[0], "extract")
        self.assertCountEqual(calls[1:-1], ["skills-tab", "maps-tab", "prepare"])
        self.assertEqual(calls[-1], "publish")

    def test_failed_skills_stop_the_page(self):
        self.assertNotIn("publish", self.build(fail=True))

    def test_older_reader_and_failures(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(released.subprocess, "run") as run:
            args = ("dbgrab", "base", [], tmp, ["a", "b"], tmp)
            run.return_value.stderr = b"unknown command\n"
            released.extract(*args)
            self.assertEqual([c.args[0][2] for c in run.call_args_list], ["get-many", "get", "get"])
            run.reset_mock()
            run.return_value.stderr = b""
            released.extract(*args)
            self.assertEqual([c.args[0][2] for c in run.call_args_list], ["get-many"])
            run.side_effect = subprocess.CalledProcessError(1, ["dbgrab"])
            with self.assertRaises(subprocess.CalledProcessError):
                released.extract(*args)

    def test_archive_cache_checks_the_exact_file_and_expected_digest(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, {"SKHID_SITE_ARCHIVE_CACHE": tmp}):
            archive = Path(tmp) / "patch"
            archive.write_bytes(b"first")
            sha = released.sha256_file(archive)
            stat = archive.stat()
            with patch.object(released, "sha256_file", wraps=released.sha256_file) as read:
                self.assertTrue(released.matches_archive(archive, sha, 5))
                self.assertTrue(released.matches_archive(archive, sha, 5))
                self.assertFalse(released.matches_archive(archive, sha, 6))
                read.assert_called_once_with(archive)
                self.assertFalse(released.matches_archive(archive, "0" * 64, 5))
                replacement = Path(tmp) / "replacement"
                replacement.write_bytes(b"other")
                os.utime(replacement, ns=(stat.st_atime_ns, stat.st_mtime_ns))
                replacement.replace(archive)
                self.assertFalse(released.matches_archive(archive, sha, 5))
                self.assertEqual(read.call_count, 3)


if __name__ == "__main__":
    unittest.main()
