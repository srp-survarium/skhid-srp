#!/usr/bin/env python3
"""Exercise the arena's rustc cache with real, simultaneous staticlib builds."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import chdir
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "srp-026g/client-patches"))
import link_026g as arena


class ParallelBuilds(unittest.TestCase):
    def test_isolated_objects_and_validated_reuse(self):
        with tempfile.TemporaryDirectory() as tmp, chdir(tmp), \
                patch.dict(os.environ, {"SRP_ARENA_CACHE": str(Path.cwd() / "cache")}):
            source = Path.cwd() / "sample.rs"
            source.write_text("""#![no_std]
#[panic_handler] fn panic(_: &core::panic::PanicInfo<'_>) -> ! { loop {} }
#[unsafe(no_mangle)] pub extern "C" fn sample() -> u32 { 41 }
""")
            os.utime(source, (1, 1))  # older than rustc_built's input-change guard
            args = ["--edition", "2024", "--crate-name", "sample", "--crate-type", "staticlib",
                    "-Cpanic=abort", "-Clto=fat", "-Ccodegen-units=1", "-Csave-temps=yes", str(source)]

            def build(name):
                folder = Path.cwd() / name
                folder.mkdir()
                archive = folder / "libsample.a"
                arena.rustc_built({"rustc": "rustc"}, args, "sample", archive, args)
                return archive.read_bytes()

            with ThreadPoolExecutor(2) as workers:
                first, second = workers.map(build, ["a", "b"])
            self.assertEqual(first, second)
            self.assertFalse(list(Path.cwd().glob("*.o")))
            if os.name == "posix":
                self.assertEqual(len(list(Path.cwd().glob("[ab]/*.rcgu.o"))), 1)
            with patch.dict(os.environ, {"SRP_ARENA_CACHE": "off"}):  # the release's builds
                self.assertEqual(build("off"), first)
            self.assertEqual(build("warm"), first)
            self.assertFalse(list(Path("warm").glob("*.o")))

            [cached] = Path("cache/rustc").glob("*/*.bin")
            cached.write_bytes(b"broken")
            self.assertEqual(build("repaired"), first)
            self.assertEqual(cached.read_bytes(), first)

            source.write_text(source.read_text().replace("41", "42"))
            self.assertNotEqual(build("changed"), first)
            self.assertTrue(list(Path("changed").glob("*.rcgu.o")))


if __name__ == "__main__":
    unittest.main()
