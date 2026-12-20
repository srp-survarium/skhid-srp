#!/usr/bin/env python3
"""Check the world runner’s data source, cold-cache ordering and failure propagation."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


class PlayerData(unittest.TestCase):
    def run_no_content(self, compacted):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            scripts = root / 'tools/checks'
            cache = root / 'skhid-release/patches'
            corpus = root / 'private/world-corpus/local/game'
            for folder in (scripts, cache, corpus, root / 'release'):
                folder.mkdir(parents=True)
            subprocess.run(['git', 'init', '-q', str(root)], check=True)
            source = Path(__file__).parent
            shutil.copy2(source / 'checks/worlds.sh', scripts)
            shutil.copy2(source.parent / 'release/lib.sh', root / 'release')
            (corpus / 'one.srprec').touch()
            # The quick build found no new content. Keep real list parsing,
            # cache verification and players_db. Stub only the heavy tools.
            def script(path, body):
                path.write_text('#!/usr/bin/env bash\nset -eu\n' + body + '\n')
                path.chmod(0o700)

            script(scripts / 'build_content.sh', 'exit 0')
            script(root / 'data', 'printf "%s\\n" "$@" > "$CHECK_WORK/args"')
            script(root / 'check', 'exit 0')
            settings = root / 'env'
            settings.write_text("""
SKHID_STOCK_DB=$CHECK_WORK/stock
SKHID_PATCHES_SSH=unused
SKHID_PATCHES_DIR=unused
SKHID_PATCHES_URL=https://test.invalid
http_get() { die "unexpected download"; }
""")
            def cached(name):
                (cache / name).write_bytes(b'x')
                return f'{name}\t{digest}\t1\thttps://test.invalid/{name}\n'

            digest = hashlib.sha256(b'x').hexdigest()
            patch = 'resources.db.patch_3'
            (root / 'release/patches.tsv').write_text(cached(patch))
            expected = root / 'stock'
            if compacted:
                base = 'resources.db.base_2'
                (root / 'release/base.tsv').write_text(
                    cached(base) + f'resources.db\t{digest}\t1\nresources.db.patch_2\t{digest}\t1\t-\n')
                expected = cache / base
            env = dict(PATH=os.environ['PATH'], HOME=directory, XDG_CACHE_HOME=directory,
                       CHECK_WORK=directory, SKHID_RELEASE_ENV=str(settings),
                       SRP_GAME_DATA_BIN=str(root / 'data'), SRP_WORLD_CHECK_BIN=str(root / 'check'))
            run = subprocess.run(['bash', str(scripts / 'worlds.sh'), 'check'], cwd=root,
                                 capture_output=True, text=True, env=env)
            self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
            if compacted:
                self.assertIn(f'{base}: in the cache', run.stderr)
            self.assertEqual((root / 'args').read_text().splitlines(), [
                'build', '--db', str(expected), '--patch', f'{cache / patch}=https://test.invalid/{patch}',
                '--out', str(root / 'server-game-data.db')])

    def test_listed_patches_on_compacted_base(self):
        self.run_no_content(True)

    def test_listed_patches_on_stock_without_a_base(self):
        self.run_no_content(False)


class Chunks(unittest.TestCase):
    def run_chunks(self, bad=None):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            scripts = root / 'tools/checks'
            client = root / 'srp-026g/client-patches'
            for folder in (scripts, client, root / 'release', root / 'private/world-corpus'):
                folder.mkdir(parents=True)
            subprocess.run(['git', 'init', '-q', str(root)], check=True)
            shutil.copy2(Path(__file__).parent / 'checks/worlds.sh', scripts / 'worlds.sh')
            (root / 'release/lib.sh').write_text('''set -euo pipefail
ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
say() { echo "$*"; }
die() { echo "$*" >&2; exit 1; }
''')
            (client / 'check_world_check_026g.py').write_text('''from pathlib import Path
import sys, time
root = Path(sys.argv[1])
chunk = Path(sys.argv[3])
(root / ("started." + chunk.suffix)).touch()
if not (root / "cache").exists():
    # A concurrent cold builder collides here, as the actual shared
    # sysroot .building directory did. A warm builder never writes it.
    (root / "building").mkdir()
    time.sleep(0.15)
    (root / "cache").touch()
    (root / "building").rmdir()
if chunk.read_text() == "fail":
    sys.exit(1)
print("drift: 1 worlds")
print("all cases passed")
''')
            chunks = []
            for i in range(3):
                path = root / f'chunk.{i:03}'
                path.write_text('fail' if i == bad else 'pass')
                chunks.append(str(path))
            result = subprocess.run(['bash', str(scripts / 'worlds.sh'), 'chunks',
                                     str(root), *chunks], capture_output=True, text=True)
            started = len(list(root.glob('started.*')))
            return result, started

    def test_cold_first_chunk_warms_cache_for_other_chunks(self):
        result, started = self.run_chunks()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(started, 3)
        self.assertIn('drift: 3 world(s)', result.stdout)

    def test_first_failure_prevents_parallel_jobs(self):
        result, started = self.run_chunks(bad=0)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(started, 1)

    def test_later_failure_is_reported(self):
        result, started = self.run_chunks(bad=1)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(started, 3)
        self.assertIn('1 of 3 chunk(s) failed', result.stdout)


if __name__ == '__main__':
    unittest.main()
