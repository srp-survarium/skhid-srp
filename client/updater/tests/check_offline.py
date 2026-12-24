#!/usr/bin/env python3
"""Wine integration: `updater_skhid.exe offline` (the launcher's OFFLINE) in
a NEW prefix, with stand-ins for srp_offline.exe and the game
(tests/fake_exe: `sync` writes its command line, `serve` listens on
127.0.0.1:47234 until its input closes).

Run after build.sh, under a display (xvfb-run): python tests/check_offline.py --wine /path/to/wine

Checks:
- a build without the relay's file: `sync --real <PLAY's -server>`, then
  `serve --real` the same, then the game with PLAY's other arguments,
  `-server=127.0.0.1:47234`, in game\\binaries\\x86; the
  server's input closed once the game ended, exit 0;
- no server known: no sync, `serve` alone;
- a relay build (updater_skhid.relay): the direct address on Automatic;
- a server that cannot start: no game, the box, exit 1;
- a folder PLAY refuses (its patches not ready): PLAY's box, exit 1;
- a relay file PLAY refuses: its box, exit 1;
- the bots' files missing, changed or not to be played: the click saved and
  nothing started, exit 0 with a server that lists them; without an answer the
  game with files that still play, else the box and exit 1; a server that
  offers none: the game;
- no srp_offline.exe: the box, exit 1, nothing started.
Keeps its temporary directory as evidence on failure.
"""
import argparse
import http.server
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
    root = Path(tempfile.mkdtemp(prefix='skhid-offline-test-', dir='/tmp'))
    env = dict(os.environ, WINEPREFIX=str(root / 'prefix'), WINEDEBUG='-all',
               WINEDLLOVERRIDES='winemenubuilder.exe=d', SKHID_TEST_BOXES='ok,ok,ok,ok,ok,ok,ok,ok')
    env.pop('WINEARCH', None)
    env.pop('SKHID_OFFLINE', None)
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
    marker = x86 / 'survarium_skhid.marker'
    played = x86 / 'survarium_skhid.exe.started.txt'

    def win(path):
        return 'Z:' + str(path).replace('/', '\\')

    def log():
        return run_logs.read(game / 'logs').decode('utf-8', 'replace')

    def offline(*play, expected=0):
        for file in (synced, served, stopped, played, marker):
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

    # Only a successful PLAY of a folder with range data starts the background preparation.
    # It gets neither a match setup nor any login arguments.
    prepared = x86 / 'srp_offline.exe.prepare.txt'

    def play(*options):
        with tempfile.TemporaryFile() as output:
            subprocess.run([args.wine, x86 / 'updater_skhid.exe', 'play', 'wait', 'quiet', *options],
                           env=env, cwd=root, stdout=output, stderr=subprocess.STDOUT, check=True, timeout=120)

    play('-server=127.0.0.1:47234')
    assert not prepared.exists() and 'prepare-range' not in log(), log()
    (game / 'offline').mkdir(exist_ok=True)
    (game / 'offline/made-of-game-data.txt').write_text('previous mount')
    play('-match_replay=test.sur')
    assert not prepared.exists() and 'prepare-range' not in log(), log()
    play('-server=127.0.0.1:47234')
    for _ in range(100):
        if prepared.is_file() and prepared.stat().st_size:
            break
        time.sleep(0.1)
    assert prepared.read_text() == f'{quoted} prepare-range', log()
    prepared.unlink()
    print('ok: only repeat PLAY starts range preparation, without a setup or login')

    # The bots' files in place.
    ledger, left = game / 'offline/mapdata/bot-data.txt', x86 / 'updater_skhid.botdownload'
    ledger.parent.mkdir()
    (ledger.parent / 'a.mapdata').write_bytes(b'1')
    ledger.write_text(f'a.mapdata {"0" * 64} 1\n')

    # Without the relay's file: PLAY's -server is the real one.
    offline('-server=skhid.example:47234', '-minimum_resources_memory_size=768')
    assert command(synced) == f'{quoted} sync --real skhid.example:47234', command(synced)
    assert served.read_text().splitlines() == [f'{quoted} serve --real skhid.example:47234'], served.read_text()
    lines = played.read_bytes().decode('utf-16').splitlines()
    assert lines[0] == (f'"{win(x86 / "survarium_skhid.exe")}" -minimum_resources_memory_size=768 '
                        '-server=127.0.0.1:47234'), lines
    assert marker.read_text() == '1' and not (x86 / 'srp_offline.marker').exists()
    assert lines[1].lower().rstrip('\\') == win(x86).lower(), lines
    assert stopped.exists(), 'the server was not stopped: ' + log()
    assert not prepared.exists(), 'offline started a second range preparation'
    assert not left.exists() and (x86 / 'srp_offline.exe.check.txt').read_text().splitlines() == [f'{quoted} check']
    print('ok: sync, serve, the game, the server stopped')

    offline('-minimum_resources_memory_size=768')
    assert command(synced) is None and served.read_text().splitlines() == [f'{quoted} serve'], log()
    assert played.exists() and stopped.exists()
    print('ok: no real server, no sync')

    # The launcher's real framing. Make readiness slow enough for an elapsed
    # time update, and for a close while the server is still starting.
    def from_launcher(cancel=False, expected=0, nothing=False):
        out, stop = root / 'frames', root / 'stop'
        for file in (served, played, marker, stopped, out, stop):
            file.unlink(missing_ok=True)
        args_line = 'offline -server=skhid.example:47234 -minimum_resources_memory_size=768'
        with tempfile.TemporaryFile() as output:
            proc = subprocess.Popen([args.wine, fake, 'launcher', 'OfflineTest', win(x86 / 'updater_skhid.exe'),
                                     win(out), win(stop), '', args_line, ''], env=env, cwd=root,
                                    stdout=output, stderr=subprocess.STDOUT)
            if cancel:
                until = time.monotonic() + 30
                while not served.exists() and proc.poll() is None and time.monotonic() < until:
                    time.sleep(.02)
                assert served.exists(), log()
                stop.touch()
            assert proc.wait(timeout=60) == expected, log()
        data = out.read_bytes()
        frames = []
        while data:
            length = int.from_bytes(data[:2], 'little')
            assert 0 < length <= len(data) - 2
            frames.append(data[2:2 + length])
            data = data[2 + length:]
        if nothing:
            return frames
        assert frames[0][:2] == b'\x0c\x01', frames
        assert any(frame[:2] == b'\x0c\x02' for frame in frames), frames
        assert all(len(frame) == 6 and frame[0] == 12 for frame in frames if frame != b'\x02\x0f'), frames
        return frames

    delay = x86 / 'srp_offline.exe.delay'
    delay.touch()
    frames = from_launcher()
    assert frames[-1] == b'\x02\x0f' and frames.count(b'\x02\x0f') == 1, frames
    assert int.from_bytes(frames[-2][2:], 'little') >= 1, frames
    assert command(played) == lines[0] and marker.read_text() == '1' and stopped.exists(), log()
    frames = from_launcher(cancel=True)
    assert b'\x02\x0f' not in frames and not played.exists() and stopped.exists(), log()
    delay.unlink()
    print('ok: launcher gets sync, startup, elapsed and quit on game start; close cancels, including late ready')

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
    assert b'\x02\x0f' not in from_launcher(expected=1) and not played.exists(), log()
    (x86 / 'srp_offline.exe.fail').unlink()
    print('ok: a server that cannot start: no game')

    listed = [f'a.mapdata {"0" * 64} 1\n'.encode()]

    class Site(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            body = listed[0] if self.path == '/bot-data' else None
            self.send_response(404 if body is None else 200)
            self.send_header('Content-Length', str(len(body or b'')))
            self.end_headers()
            self.wfile.write(body or b'')

        def log_message(self, *_):
            pass

    site = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Site)
    threading.Thread(target=site.serve_forever, daemon=True).start()
    (x86 / 'updater_skhid.url').write_text(f'http://127.0.0.1:{site.server_port}')
    # Known to be changed on the server (an earlier run saw its list): 2 bytes, those alone.
    (ledger.parent / 'b.mapdata').write_bytes(b'2')
    ledger.write_text(f'a.mapdata {"0" * 64} 1\nb.mapdata {"1" * 64} 1\n')
    listed[0] = f'a.mapdata {"0" * 64} 1\nb.mapdata {"2" * 64} 2\n'.encode()
    left.write_text('seen 2')
    offline('-minimum_resources_memory_size=768')
    assert not served.exists() and not played.exists() and left.read_text().strip() == 'clicked 2 2', log()
    assert "2 bytes of the bots' files to download first" in log(), log()
    assert b'\x02\x0f' not in from_launcher(nothing=True) and not played.exists(), log()
    # None there.
    ledger.unlink()
    left.unlink()
    offline('-minimum_resources_memory_size=768')
    assert not played.exists() and left.read_text().strip() == 'clicked 3 3', log()
    listed[0] = None
    offline('-minimum_resources_memory_size=768')
    assert played.exists(), log()
    print("ok: the bots' files missing or changed: the click is noted; nothing starts unless the server has none")

    site.shutdown()
    site.server_close()
    offline('-minimum_resources_memory_size=768', expected=1)
    assert not played.exists() and left.read_text().strip() == 'clicked 3 3', log()
    # A changed file, no server: played while the offline server can, else the box.
    ledger.write_text(f'a.mapdata {"0" * 64} 1\n')
    left.write_text('seen 2')
    offline('-minimum_resources_memory_size=768')
    assert played.exists() and left.read_text().strip() == 'seen 2', log()
    (x86 / 'updater_skhid.botcheck').unlink()
    (x86 / 'srp_offline.exe.unusable').touch()
    offline('-minimum_resources_memory_size=768', expected=1)
    assert not played.exists() and left.read_text().strip() == 'clicked 2 2', log()
    print("ok: without the server the files that still play are played, else the click is kept")

    server.unlink()
    offline('-minimum_resources_memory_size=768', expected=1)
    assert not played.exists() and 'srp_offline.exe is missing' in log(), log()
    print('ok: no srp_offline.exe')

    shutil.rmtree(root, ignore_errors=True)
    print('ALL OFFLINE CASES PASSED')


if __name__ == '__main__':
    main()
