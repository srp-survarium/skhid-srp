"""release/plan over a small checkout of its own: what is missing is all named in one run, a login is never
made, and no value of release.env is shown."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

RELEASE = Path(__file__).resolve().parent
KEY = b'k' * 32
PROGRAMS = {
    'ssh': 'echo "$*" >>"$TEST/logins"; exit 1',
    'gh': 'exit 0',
    'nix': 'exit 1',
    'openssl': f'printf %s {KEY.decode()}',
    'vostok-port': 'exit 1',
}


def sha(data):
    return hashlib.sha256(data).hexdigest()


class Checkout:
    """A checkout whose revision 5 is out, and everything revision 6 needs beside it."""

    def __init__(self, top):
        self.top, self.tree, self.packs = top, top / 'tree', top / 'the-packs'
        self.cache, self.bots = top / 'cache/skhid-release', top / 'the-bots'
        self.rows = []
        shutil.copytree(RELEASE, self.tree / 'release', ignore=shutil.ignore_patterns('*.tsv', '__pycache__'))
        for name, body in PROGRAMS.items():
            self.write(top / 'bin' / name, f'#!/bin/sh\n{body}\n').chmod(0o755)
        self.write(top / 'game/binaries/x86/survarium_launcher.exe', 'launcher')
        self.write(top / 'stock.db', 'stock')
        self.write(top / 'tools.json', json.dumps({'java': str(top / 'stock.db'), 'flex': str(top)}))
        self.write(top / 'torrent-signing.pem', 'key').chmod(0o600)
        self.settings = {
            'SKHID_JUMP': 'root@jump.example', 'SKHID_LIVE': 'root@live.example', 'SKHID_LIVE_DIR': '/srv/live',
            'SKHID_SITE': 'https://site.example', 'SKHID_GAME_SERVER': 'game.example:7',
            'SKHID_PATCHES_SSH': 'root@patches.example', 'SKHID_PATCHES_DIR': '/srv/patches',
            'SKHID_PATCHES_URL': 'http://patches.example', 'SKHID_GAME': top / 'game', 'SKHID_STOCK_DB': top / 'stock.db',
            'SKHID_FLASH_TOOLS': top / 'tools.json', 'SKHID_VOSTOK_PORT': top / 'bin/vostok-port',
            'SKHID_PACKS_DIR': self.packs, 'SKHID_BOT_DATA': self.bots, 'SKHID_DROPBOX_TOKEN': 'dropbox-secret',
            'SKHID_DBGRAB': top / 'bin/nix', 'SKHID_MIN_FREE_MB': '0'}
        data = self.tree / 'srp-026g'
        self.write(self.tree / 'release/signing.pub', KEY.hex())
        self.write(data / 'client-patches/patch_026g.py', 'REVISION = 5\n')
        self.write(data / 'client-patches/hook.c', 'int hook;\n')
        self.write(data / 'Dockerfile', 'FROM x\nCOPY servers /servers\n')
        self.write(data / 'servers/main.rs', 'fn main() {}\n')
        self.write(data / 'crates/session/src/v026g/simulation_changes.tsv', '5\tolder\n')
        self.edit('lights-1.json', 1)
        self.write(data / 'flash/menu/movie.json', json.dumps({'movie_sha256': '0' * 64, 'archive': 'resources.db.patch_3'}))
        listed = {name: self.write(self.cache / 'patches' / name, name)
                  for name in ('resources.db.base_4', 'resources.db.patch_3', 'resources.db.patch_5')}
        base, retired, offered = ('\t'.join((name, sha(name.encode()), str(len(name)))) for name in listed)
        self.write(self.tree / 'release/base.tsv', f'{base}\thttp://patches.example/resources.db.base_4\n'
                   f'resources.db\t{sha(b"stock")}\t5\n{retired}\t-\n')
        self.write(self.tree / 'release/patches.tsv', f'{offered}\thttp://patches.example/resources.db.patch_5\n')
        self.write(self.bots / 'mapdata/level_a_day_2.mapdata', 'map')
        self.write(data / 'crates/mapdata/built-keys.tsv', 'SRC_GRID\tone\n')
        self.write(data / 'crates/session/src/v026g/bot-projects.tsv', 'level_a/day_2\n')
        self.write(self.tree / 'release/bot-data.tsv', f'mapdata/level_a_day_2.mapdata\t{sha(b"map")}\t3\n')
        self.write(self.cache / 'surfaces/level_a.surfaces', '')
        self.pack('old@1', 'textures/old')
        self.manifest('edit\tlights-1.json\t-\tthe lights')
        subprocess.run(['git', 'init', '-q', '--bare', top / 'origin'], check=True)
        self.git('init', '-q', '-b', 'main')
        self.git('remote', 'add', 'origin', top / 'origin')
        self.commit('Release revision 5')
        self.git('tag', '026g-rev5')
        self.git('push', '-q', 'origin', 'main', '026g-rev5')

    def write(self, path, text):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        return path

    def git(self, *args):
        subprocess.run(['git', '-C', self.tree, *args], check=True, env=self.env(), stdout=subprocess.DEVNULL)

    def commit(self, message):
        self.git('add', '-A')
        self.git('commit', '-q', '-m', message)

    def edit(self, name, value):
        self.write(self.tree / 'srp-026g/scripts/content-edit' / name, json.dumps(
            {'set': [{'file': 'projects/level_a/day_2/client_project', 'to': value}]}))

    def pack(self, name, *paths):
        ident, version = name.split('@')
        spec = json.dumps({'id': ident, 'version': version, 'operations': [{'op': 'add_file', 'path': p} for p in paths]})
        folder = self.packs / name.replace('@', '-')
        self.write(folder / 'pack.json', spec)
        for path in paths:
            self.write(folder / 'files' / path, 'x')
        self.rows.append(f'pack\t{name}\t{sha(spec.encode())}\twhat it is')

    def manifest(self, *edits):
        self.write(self.tree / 'release/content.tsv', ''.join(row + '\n' for row in ('movie\tmenu\t-\tthe menu', *self.rows, *edits)))

    def env(self):
        author = {f'GIT_{who}_{what}': value for who in ('AUTHOR', 'COMMITTER')
                  for what, value in (('NAME', 'Test'), ('EMAIL', 'test@example.org'))}
        kept = {name: value for name, value in os.environ.items() if not name.startswith(('SKHID_', 'SRP_', 'GIT_'))}
        return {**kept, **author, 'GIT_CONFIG_GLOBAL': '/dev/null', 'GIT_CONFIG_SYSTEM': '/dev/null',
                'PATH': f'{self.top / "bin"}:{Path(sys.executable).parent}:{os.environ["PATH"]}', 'TEST': str(self.top),
                'XDG_CACHE_HOME': str(self.top / 'cache'), 'SKHID_RELEASE_ENV': str(self.top / 'release.env'),
                'SKHID_TEST_STOCK_SHA256': sha(b'stock'), 'SKHID_TEST_LAUNCHER_SHA256': sha(b'launcher')}

    def plan(self, revision='6'):
        self.write(self.top / 'release.env', ''.join(f'{name}={value}\n' for name, value in self.settings.items()))
        return subprocess.run([self.tree / 'release/plan', revision], env=self.env(), stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, text=True)


class Plan(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.at = Checkout(Path(folder.name))

    def baked(self):
        """The content of revision 6: shaders, a map's bake and the shapes of what moves."""
        self.at.pack('shine@1', 'shaders/sm_4_0/shine', 'textures/shine')
        self.at.pack('bakes@1', 'baked_ao/level_a/day_2.aogrid', 'baked_ao/level_a/day_2.aosurf')
        self.at.pack('movers@1', 'baked_ao/movers.shapes')
        self.at.manifest('edit\tlights-1.json\t-\tthe lights')
        self.at.commit('The next content')

    def said(self, ran, *texts):
        flat = ' '.join(ran.stdout.split())
        for text in texts:
            self.assertIn(text, flat)

    def test_ready(self):
        self.baked()
        ran = self.at.plan()
        self.said(ran, 'new: shine', 'exe: no change', 'server: no change', '1 map versions have a bake',
                  "2. WHAT IS MISSING HERE Nothing.", 'which lacks 1 commit(s)')
        self.assertTrue(ran.stdout.endswith('\nready to build\n'), ran.stdout)
        self.assertEqual(ran.returncode, 0)
        self.assertFalse((self.at.top / 'logins').exists())

    def test_everything_missing_is_named_at_once(self):
        self.baked()
        at = self.at
        shutil.rmtree(at.packs / 'shine-1')
        shutil.rmtree(at.packs / 'old-1')
        (at.cache / 'patches/resources.db.patch_3').unlink()
        (at.cache / 'patches/resources.db.patch_5').unlink()
        (at.cache / 'surfaces/level_a.surfaces').unlink()
        (at.bots / 'mapdata/level_a_day_2.mapdata').write_text('new')
        (at.tree / 'srp-026g/crates/mapdata/built-keys.tsv').write_text('SRC_GRID\ttwo\n')
        (at.top / 'torrent-signing.pem').chmod(0o644)
        (at.top / 'bin/vostok-port').unlink()
        (at.top / 'stock.db').write_text('other')
        del at.settings['SKHID_SITE'], at.settings['SKHID_DROPBOX_TOKEN']
        ran = at.plan('7')
        self.said(ran, 'the next is 6, not 7', 'does not name: SKHID_SITE (', 'The porting tool', 'missing or not mode 600',
                  'Dropbox: no Dropbox account', 'SKHID_STOCK_DB has sha256',
                  'The original graphics of the movies menu (resources.db.patch_3)',
                  "The bots' files: 1 of 1", 'The surface data of level_a', 'new or changed since 026g-rev5, their folders not here: shine@1.',
                  'the build downloads them (0.0 GB): resources.db.patch_5')
        self.assertTrue(ran.stdout.endswith('\nnot ready: 10 thing(s)\n'), ran.stdout)
        self.assertEqual(ran.returncode, 1)
        for name, value in at.settings.items():
            if len(str(value)) >= 4:
                self.assertNotIn(str(value), ran.stdout, name)
        self.assertFalse((at.top / 'logins').exists())

    def test_a_released_pack_is_not_needed(self):
        shutil.rmtree(self.at.packs / 'old-1')
        self.assertNotIn('old@1', self.at.plan().stdout)

    def test_only_unchanged_bot_data_can_wait_for_the_server_check(self):
        self.baked()
        at = self.at
        (at.bots / 'mapdata/level_a_day_2.mapdata').unlink()
        ran = at.plan()
        self.said(ran, 'Files, projects and builders are unchanged since 026g-rev5', 'ready to build')
        self.assertEqual(ran.returncode, 0)
        for path in ('release/bot-data.tsv', 'srp-026g/crates/mapdata/built-keys.tsv',
                     'srp-026g/crates/session/src/v026g/bot-projects.tsv'):
            file = at.tree / path
            old = file.read_text()
            file.write_text(old + '# changed\n')
            ran = at.plan()
            self.said(ran, "The bots' files: 1 of 1", 'not ready: 1 thing(s)')
            self.assertEqual(ran.returncode, 1, path)
            file.write_text(old)
        self.assertFalse((at.top / 'logins').exists())

    def test_a_released_list_that_changed_is_named(self):
        self.at.edit('lights-1.json', 2)
        self.said(self.at.plan(), 'edit lights-1.json has changed. Players have it since revision 5 or before')

    def test_a_pack_that_is_not_the_one_named(self):
        self.baked()
        (self.at.packs / 'shine-1/pack.json').write_text('{}')
        self.said(self.at.plan(), 'not the one the manifest names (its pack.json differs): shine@1')

    def test_no_bakes(self):
        self.said(self.at.plan(), "No pack of the manifest has a map's bake", "The maps' baked shade: no pack has any")

    def test_a_retired_map_is_not_missed(self):
        (self.at.cache / 'surfaces/level_a.surfaces').unlink()
        self.said(self.at.plan(), 'The surface data of level_a')
        self.at.write(self.at.tree / 'srp-026g/scripts/content-edit/gone-1.json', json.dumps({'add_value': [
            {'files': ['gameplay/game_modes/ffa/level_a_day_2.options'], 'key': 'srp_retired', 'value': True}]}))
        self.at.manifest('edit\tlights-1.json\t-\tthe lights', 'edit\tgone-1.json\t-\tlevel_a is gone')
        ran = self.at.plan()
        self.said(ran, 'as versions of it are retired: level_a')
        self.assertNotIn('The surface data of', ran.stdout)

    def test_a_map_changed_after_its_bake(self):
        self.baked()
        self.assertNotIn('May be refused', self.at.plan().stdout)
        self.at.edit('lights-2.json', 3)
        self.at.manifest('edit\tlights-1.json\t-\tthe lights', 'edit\tlights-2.json\t-\tother lights')
        self.at.commit('Other lights')
        self.said(self.at.plan(), 'May be refused, changed by lights-2.json after its bake: level_a')

    def test_the_pull_requests_of_the_exe(self):
        self.at.git('checkout', '-q', '-b', 'side')
        self.at.write(self.at.tree / 'srp-026g/client-patches/hook.c', 'int other;\n')
        self.at.commit('Another hook')
        self.at.git('checkout', '-q', 'main')
        self.at.git('merge', '-q', '--no-ff', 'side', '-m', 'Merge pull request #7 from a/side', '-m', 'A better hook')
        self.said(self.at.plan(), "The game's exe: changed by 1 pull request(s) #7 A better hook", 'server: no change')


if __name__ == '__main__':
    unittest.main()
