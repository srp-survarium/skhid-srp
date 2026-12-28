"""Rehearse release/play with small local files. No container, game window or server."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
import zipfile


HERE = Path(__file__).parent
URL = "http://127.0.0.1:1"
ZIP = "Survarium-0.26g-srp-files.zip"


def sha(data):
    return hashlib.sha256(data).hexdigest()


class Play(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        home = self.home = Path(tmp.name)
        repo = self.repo = home / "checkout"
        release = repo / "release"
        release.mkdir(parents=True)
        for name in ("play", "lib.sh", "folder.sh"):
            shutil.copy2(HERE / name, release)
        self.play = repo / "private/play/3"
        self.folder = home / "built release"
        self.setup = home / "local setup"
        self.setup.mkdir()
        (self.setup / "server dir/maps").mkdir(parents=True)
        (self.setup / "config.json").write_text(json.dumps({
            "wine": "wine", "wineserver": "wineserver", "prefix_template": "prefix",
            "accounts": [{"name": "one", "password": "sample", "executable": "old.exe"}],
            "server": {"working_dir": "server dir", "env": {"SRP_MAPDATA_DIR": "maps"}},
            "remote_login": "unused.invalid:1234",
        }))
        config = home / "release.env"
        config.write_text(f"SKHID_PATCHES_URL={URL}\nSKHID_PATCHES_SSH=unused\nSKHID_PATCHES_DIR=/unused\n")
        mocks = home / "bin"
        mocks.mkdir()
        self.env = {
            "PATH": f"{mocks}:{os.environ['PATH']}", "HOME": str(home), "XDG_CACHE_HOME": str(home / "cache"),
            "SKHID_RELEASE_ENV": str(config), "TEST_LOG": str(home / "events"), "LC_ALL": "C",
        }
        for name, body in {
            "nix": 'echo "image" >>"$TEST_LOG"\n[[ -z ${FAIL_IMAGE:-} ]]',
            "curl": 'echo "network" >>"$TEST_LOG"\nexit 1',
        }.items():
            program = mocks / name
            program.write_text(f"#!/usr/bin/env bash\nset -eu\n{body}\n")
            program.chmod(0o700)
        runner = repo / "srp-026g/scripts/local-clients/run.py"
        runner.parent.mkdir(parents=True)
        runner.write_text("""import json, os, sys
from pathlib import Path
assert sys.argv[1] == '--config'
file, action = Path(sys.argv[2]), sys.argv[3]
data = json.loads(file.read_text())
if action == 'status':
    sys.exit(0)
with Path(os.environ['TEST_LOG']).open('a') as log:
    print(*sys.argv[3:], file=log)
state = file.parent / 'runtime/state.json'
state.parent.mkdir(exist_ok=True)
if action == 'start':
    if os.environ.get('FAIL_START') or (state.exists() and json.loads(state.read_text())['clients']):
        sys.exit(1)
    assert Path(data['server']['binary']).is_file()
    assert Path(data['server']['env']['SRP_GAME_DATA']).is_file()
    state.write_text(json.dumps({'id': data['id'], 'clients': {'0': {}}, 'server': {'pid': 42}}))
else:
    assert action == 'stop'
    state.write_text(json.dumps({'id': data['id'], 'clients': {}}))
""")
        cache = home / "cache/skhid-release/patches"
        cache.mkdir(parents=True)
        self.cache = cache
        for name in ("resources.db.base_1", "resources.db.patch_2"):
            (cache / name).write_bytes(name.encode())
        def row(name):
            return f"{name}\t{sha(name.encode())}\t{len(name)}\t{URL}/{name}\n"
        (release / "base.tsv").write_text(
            row("resources.db.base_1") + f"resources.db\t{sha(b'a')}\t1\nresources.db.patch_1\t{sha(b'b')}\t1\t-\n")
        (release / "patches.tsv").write_text(row("resources.db.patch_2"))
        def git(*args):
            return subprocess.check_output(["git", "-c", "user.name=owner", "-c", "user.email=owner@example.org",
                                             *args], cwd=repo, text=True, env=self.env).strip()
        git("init", "-q")
        git("add", ".")
        git("commit", "-qm", "test folder")
        commit = git("rev-parse", "HEAD")
        for part in ("content", "site", "server", "game"):
            dest = self.folder / part
            dest.mkdir(parents=True)
            if part != "content":
                (dest / "made-of.tsv").write_text(f"commit\t{commit}\ndata\t{sha(b'data')}\n")
        (self.folder / "content/server-game-data.db").write_bytes(b"data")
        (self.folder / "content/resources.db.patch_3").write_bytes(b"third")
        (self.folder / "server/image.tar.zst").write_bytes(b"server")
        (self.folder / "release.tsv").write_text(
            f"revision\t3\nover\t2\ncommit\t{commit}\npatch\tresources.db.patch_3\n")
        with zipfile.ZipFile(self.folder / "game" / ZIP, "w") as archive:
            archive.writestr("game/binaries/x86/survarium_skhid.exe", b"tested exe")
            archive.writestr("game/resources.db", b"placeholder")
        self.seal()

    def seal(self):
        files = sorted(p for p in self.folder.rglob("*") if p.is_file() and p.name != "SHA256SUMS")
        (self.folder / "SHA256SUMS").write_text("".join(
            f"{sha(p.read_bytes())}  {p.relative_to(self.folder)}\n" for p in files))

    def invoke(self, *args, succeeds=True, **extra):
        result = subprocess.run([self.repo / "release/play", *args], cwd=self.repo, text=True,
                                env={**self.env, **extra}, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        self.assertEqual(result.returncode == 0, succeeds, result.stdout)
        return result.stdout

    def test_exact_game_local_settings_and_stop(self):
        self.invoke("--count", "1", self.folder, self.setup)
        game = self.play / "game"
        self.assertEqual((game / "resources.db").read_bytes(), b"resources.db.base_1")
        self.assertEqual((game / "resources.db.patch_2").read_bytes(), b"resources.db.patch_2")
        self.assertEqual((game / "resources.db.patch_3").read_bytes(), b"third")
        self.assertEqual((game / "binaries/x86/survarium_skhid.exe").read_bytes(), b"tested exe")
        config = self.play / "config.json"
        data = json.loads(config.read_text())
        self.assertEqual(config.stat().st_mode & 0o777, 0o600)
        self.assertIsNone(data["remote_login"])
        self.assertNotIn("executable", data["accounts"][0])
        self.assertEqual(data["wine"], str(self.setup / "wine"))
        self.assertEqual(data["server"]["env"]["SRP_MAPDATA_DIR"], str(self.setup / "server dir/maps"))
        self.assertEqual(data["server"]["env"]["SRP_MIN_PATCH_REVISION"], "3")
        self.invoke("--stop", self.folder)
        self.assertEqual((self.home / "events").read_text().splitlines(), ["image", "start --count 1", "stop"])

    def test_second_start_preserves_the_running_copy(self):
        self.invoke(self.folder, self.setup)
        marker = self.play / "game/still running"
        marker.touch()
        self.assertIn("--stop", self.invoke(self.folder, self.setup, succeeds=False))
        self.assertTrue(marker.exists())
        self.assertEqual((self.home / "events").read_text().count("image"), 1)
        self.invoke("--stop", self.folder)
        self.invoke(self.folder, self.setup)
        self.assertFalse(marker.exists())

    def test_failure_leaves_the_previous_game_and_config_untouched(self):
        self.invoke(self.folder, self.setup)
        self.invoke("--stop", self.folder)
        marker = self.play / "game/last good"
        marker.touch()
        original = (self.play / "config.json").read_bytes()
        for option in ("FAIL_IMAGE", "FAIL_START"):
            self.invoke(self.folder, self.setup, succeeds=False, **{option: "1"})
            self.assertTrue(marker.exists(), option)
            self.assertEqual((self.play / "config.json").read_bytes(), original)
        (self.folder / "content/resources.db.patch_3").write_bytes(b"changed")
        self.assertIn("not as it was built", self.invoke(self.folder, self.setup, succeeds=False))
        self.assertTrue(marker.exists())

    def test_a_bad_count_never_loads_an_image(self):
        for count in ("0", "2", "none"):
            self.invoke("--count", count, self.folder, self.setup, succeeds=False)
        self.assertFalse((self.home / "events").exists())


if __name__ == "__main__":
    unittest.main()
