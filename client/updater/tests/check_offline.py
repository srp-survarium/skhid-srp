#!/usr/bin/env python3
"""Wine integration: `updater_skhid.exe offline` (the launcher's OFFLINE) in
a NEW prefix, with stand-ins for srp_offline.exe and the game
(tests/fake_exe: `sync` writes its command line, `serve` listens on
127.0.0.1:47234 until its input closes).

Run after build.sh, under a display (xvfb-run: the waiting box is a real
message box): python tests/check_offline.py --wine /path/to/wine

Checks:
- a build without the relay's file: `sync --real <PLAY's -server>`, then
  `serve --real` the same, then the game with PLAY's other arguments,
  `-server=127.0.0.1:47234 -skhid_offline`, in game\\binaries\\x86; the
  server's input closed once the game ended, exit 0;
- no server known: no sync, `serve` alone;
- a relay build (updater_skhid.relay): the direct address on Automatic;
- a server that cannot start: no game, the box, exit 1;
- a folder PLAY refuses (its patches not ready): PLAY's box, exit 1;
- a relay file PLAY refuses: its box, exit 1;
- no srp_offline.exe: the box, exit 1, nothing started.
Keeps its temporary directory as evidence on failure.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

import run_logs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--wine', required=True)
    args = parser.parse_args()
    here = Path(__file__).resolve().parent
    root = Path(tempfile.mkdtemp(prefix='skhid-offline-test-', dir='/tmp'))
    env = dict(os.environ, WINEPREFIX=str(root / 'prefix'), WINEDEBUG='-all',
               WINEDLLOVERRIDES='winemenubuilder.exe=d', SKHID_TEST_BOXES='ok,ok,ok,ok,ok,ok,ok,ok')
    env.pop('WINEARCH', None)
    game = root / 'Skhid' / 'game'
    x86 = game / 'binaries' / 'x86'
    x86.mkdir(parents=True)
    fake = here / 'fake_exe/target/i686-pc-windows-msvc/release/fake-exe.exe'
    shutil.copy2(here.parent / 'exe/target/i686-pc-windows-msvc/release/updater_skhid.exe', x86 / 'updater_skhid.exe')
    shutil.copy2(fake, x86 / 'survarium_skhid.exe')
    (game / 'resources.db').write_bytes(b'stand-in')
    (x86 / 'updater_skhid.patches').write_text('{}')
    status = x86 / 'updater_skhid.patches.status'
    status.write_text('ready\r\n')
    server = x86 / 'srp_offline.exe'
    synced, served, stopped = (x86 / f'srp_offline.exe.{n}.txt' for n in ('started', 'serve', 'stopped'))
    played = x86 / 'survarium_skhid.exe.started.txt'

    def win(path):
        return 'Z:' + str(path).replace('/', '\\')

    def log():
        return run_logs.read(game / 'logs').decode('utf-8', 'replace')

    def offline(*play, expected=0):
        for file in (synced, served, stopped, played):
            file.unlink(missing_ok=True)
        with tempfile.TemporaryFile() as output:
            done = subprocess.run([args.wine, x86 / 'updater_skhid.exe', 'offline', *play], env=env, cwd=root,
                                  stdout=output, stderr=subprocess.STDOUT, timeout=120)
        assert done.returncode == expected, (play, done.returncode, log())

    def command(file):
        return file.read_bytes().decode('utf-16').splitlines()[0] if file.exists() else None

    quoted = f'"{win(server)}"'
    subprocess.run([args.wine, 'wineboot', '-u'], env=env, cwd=root, check=True, capture_output=True, timeout=300)
    shutil.copy2(fake, server)

    # Without the relay's file: PLAY's -server is the real one.
    offline('-server=skhid.example:47234', '-minimum_resources_memory_size=768')
    assert command(synced) == f'{quoted} sync --real skhid.example:47234', command(synced)
    assert served.read_text().splitlines() == [f'{quoted} serve --real skhid.example:47234'], served.read_text()
    lines = played.read_bytes().decode('utf-16').splitlines()
    assert lines[0] == (f'"{win(x86 / "survarium_skhid.exe")}" -minimum_resources_memory_size=768 '
                        '-server=127.0.0.1:47234 -skhid_offline'), lines
    assert lines[1].lower().rstrip('\\') == win(x86).lower(), lines
    assert stopped.exists(), 'the server was not stopped: ' + log()
    print('ok: sync, serve, the game, the server stopped')

    offline('-minimum_resources_memory_size=768')
    assert command(synced) is None and served.read_text().splitlines() == [f'{quoted} serve'], log()
    assert played.exists() and stopped.exists()
    print('ok: no real server, no sync')

    (x86 / 'updater_skhid.relay').write_text('direct.example:47234\n192.0.2.7:47234\n')
    offline('-minimum_resources_memory_size=768')
    assert command(synced) == f'{quoted} sync --real direct.example:47234', command(synced)
    (x86 / 'updater_skhid.relay').write_text('direct.example:47234\n')
    offline('-minimum_resources_memory_size=768', expected=1)
    assert command(synced) is None and not served.exists() and 'Invalid updater_skhid.relay' in log(), log()
    (x86 / 'updater_skhid.relay').unlink()
    print('ok: a relay build: the direct address; a relay file PLAY refuses')

    status.unlink()
    offline('-minimum_resources_memory_size=768', expected=1)
    assert not served.exists() and 'NOT READY' in log(), log()
    status.write_text('ready\r\n')
    print('ok: a folder PLAY refuses')

    (x86 / 'srp_offline.exe.fail').write_bytes(b'')
    offline('-minimum_resources_memory_size=768', expected=1)
    assert not played.exists() and 'Tell(NotStarted(Code(2)))' in log(), log()
    (x86 / 'srp_offline.exe.fail').unlink()
    print('ok: a server that cannot start: no game')

    server.unlink()
    offline('-minimum_resources_memory_size=768', expected=1)
    assert not played.exists() and 'srp_offline.exe is missing' in log(), log()
    print('ok: no srp_offline.exe')

    shutil.rmtree(root, ignore_errors=True)
    print('ALL OFFLINE CASES PASSED')


if __name__ == '__main__':
    main()
