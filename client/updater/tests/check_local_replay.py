#!/usr/bin/env python3
"""Wine integration: local .sur launch and Explorer's open in a NEW prefix.

Run after build.sh: python tests/check_local_replay.py --wine /path/to/wine
Uses only a stand-in game. Keeps its temporary directory as evidence.
"""
import argparse
import hashlib
import http.server
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import threading
import time

import run_logs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--wine', required=True)
    args = parser.parse_args()
    here = Path(__file__).resolve().parent
    root = Path(tempfile.mkdtemp(prefix='skhid-replay-test-', dir='/tmp'))
    env = dict(os.environ, WINEPREFIX=str(root / 'prefix'), WINEDEBUG='-all',
               WINEDLLOVERRIDES='winemenubuilder.exe=d')
    env.pop('WINEARCH', None)
    top = root / 'My Games' / 'Skhid'
    game = top / 'game'
    x86 = game / 'binaries' / 'x86'
    x86.mkdir(parents=True)
    updater = x86 / 'updater_skhid.exe'
    fake = here / 'fake_exe/target/i686-pc-windows-msvc/release/fake-exe.exe'
    shutil.copy2(here.parent / 'exe/target/i686-pc-windows-msvc/release/updater_skhid.exe', updater)
    shutil.copy2(fake, x86 / 'survarium_skhid.exe')
    (x86 / 'updater_skhid.patches').write_text('{}')
    status = x86 / 'updater_skhid.patches.status'
    status.write_text('ready\r\n')
    started = x86 / 'survarium_skhid.exe.started.txt'
    def log():
        return run_logs.read(game / 'logs').decode('utf-8', 'replace')

    def win(path):
        return 'Z:' + str(path).replace('/', '\\')

    def run(*argv, expected=0, timeout=60):
        # Wine's persistent server/children may inherit stdout. A regular file
        # avoids waiting for pipe EOF after the invoked process has exited.
        with tempfile.TemporaryFile() as output:
            done = subprocess.run([args.wine, *map(str, argv)], env=env, cwd=root,
                                  stdout=output, stderr=subprocess.STDOUT, timeout=timeout)
            output.seek(0)
            data = output.read()
        assert done.returncode == expected, (argv, done.returncode, data,
                                            log())
        return data.decode('utf-8', errors='replace')

    def expect_game(path):
        for _ in range(100):
            if started.exists():
                lines = started.read_bytes().decode('utf-16').splitlines()
                if len(lines) >= 2:
                    command, folder = lines[:2]
                    assert command == (f'"{win(x86 / "survarium_skhid.exe")}" '
                                       f'-match_replay="{path}"'), command
                    assert folder.lower().rstrip('\\') == win(x86).lower()
                    started.unlink()
                    return
            time.sleep(.05)
        raise AssertionError('stand-in game did not start: ' + log())

    # A fresh prefix can take over a minute on a busy disk. Give Wine the same setup
    # allowance as check_offline.py, leaving the game and updater deadlines unchanged.
    run('wineboot', '-u', timeout=300)
    wineserver = str(Path(args.wine).with_name('wineserver'))
    file = root / 'Downloaded matches' / 'match & 1.SUR'
    file.parent.mkdir()
    file.write_bytes(b'test replay fixture; stand-in game only')
    digest = hashlib.sha256(file.read_bytes()).hexdigest()
    for argv in [('open-replay', win(file), 'quiet'), (win(file), 'quiet')]:
        run(updater, *argv)
        expect_game(win(file))
    assert not (game / 'replays').exists(), 'local launch must not populate or prune cache'

    directory = file.parent / 'directory.sur'
    directory.mkdir()
    for argv, problem in [
        (('open-replay', r'Z:\full\path\to\x.sur', 'quiet'), 'Open'),
        (('open-replay', win(directory), 'quiet'), 'Open'),
        (('open-replay', win(file), 'extra', 'quiet'), 'BadFile'),
        (('open-replay', win(file.with_suffix('.exe')), 'quiet'), 'BadFile'),
        (('open-replay', 'quiet'), 'BadFile'),
    ]:
        run(updater, *argv, expected=1)
        assert f'FAILED ({problem}' in log()
        assert not started.exists()
    status.write_text('blocked unfinished update\r\n')
    run(updater, 'open-replay', win(file), 'quiet', expected=1)
    assert 'FAILED (NotReady)' in log()
    assert not started.exists()
    status.write_text('ready\r\n')

    # A .sur opens through the handler earlier updaters registered in HKCU
    # (left as it is; this one registers nothing), written here by hand. Wine
    # 11.8 resolves HKCR from Machine\Software\Classes only, without Windows'
    # HKCU merge: the keys go to HKCR INSIDE THIS DISPOSABLE PREFIX.
    run('reg', 'add', r'HKCR\.sur', '/ve', '/d', 'Skhid.Replay.1', '/f')
    run('reg', 'add', r'HKCR\Skhid.Replay.1\shell\open\command', '/ve', '/d',
        f'"{win(updater)}" open-replay "%1"', '/f')
    run(fake, 'open-replay-file', win(file))
    expect_game(win(file))

    # Existing remote-link entry point still downloads and launches through the
    # shared launch function. The loopback service receives no local-file request.
    body = b'a downloaded replay fixture'
    requests = []
    class Server(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            requests.append(self.path)
            self.send_response(200)
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        def log_message(self, *_):
            pass
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Server)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    (x86 / 'updater_skhid.url').write_text(f'http://127.0.0.1:{server.server_port}')
    try:
        run(updater, 'replay', '1234abcd', '0123456789abcdef' * 2,
            hashlib.sha256(body).hexdigest(), str(len(body)), 'quiet')
        expect_game(win(game / 'replays' / 'srp_1234abcd.sur'))
        assert requests == ['/replays/' + '0123456789abcdef' * 2], requests
        requests.clear()
        run(updater, 'open-replay', win(file), 'quiet')
        expect_game(win(file))
        assert not requests
    finally:
        server.shutdown()
        server.server_close()
    # The updater keeps the player's route in game\user, which only the
    # launcher and the game make: the replays above did not.
    user = game / 'user'
    assert not user.exists() and ' not saved: ' in log(), log()
    user.mkdir()
    import relay_play
    relay_play.check(run, updater, x86, started, log, win, user)
    assert hashlib.sha256(file.read_bytes()).hexdigest() == digest
    (root / 'result.json').write_text(json.dumps({'passed': True, 'updater_sha256':
        hashlib.sha256(updater.read_bytes()).hexdigest()}, indent=2) + '\n')
    subprocess.run([wineserver, '-k'], env=env, check=False, timeout=10)
    print(f'PASS: local/drop/Shell launch, complete args/cwd, error/gate paths, '
          f'remote-link regression, no local downloads, no user folder made. Evidence: {root}')


if __name__ == '__main__':
    main()
