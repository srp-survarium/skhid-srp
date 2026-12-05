"""PLAY's route (Automatic, the relay, direct) through real Windows sockets under Wine."""
import shutil
import socket
import threading
import time

# A PLAY whose route check fails: up to two checks of 5 s rounds (relay_client::ROUND,
# at most seven a check) and the diagnosis between them.
CHECKS = 150


def check(run, updater, x86, started, log, win, survarium):
    """`survarium`: the prefix's Documents\\survarium, where the updater keeps
    the player's route (launcher_skhid.route) and the route the last game
    played by (launcher_skhid.route_played)."""
    choice = survarium / 'launcher_skhid.route'
    played = survarium / 'launcher_skhid.route_played'

    stop = threading.Event()
    enabled = [threading.Event(), threading.Event()]
    for event in enabled:
        event.set()
    sockets = []
    # One direct and one relay endpoint, with matching consecutive ports.
    for _ in range(100):
        first = socket.socket()
        first.bind(('127.0.0.1', 0))
        port = first.getsockname()[1]
        sockets = [first]
        if port > 65532:
            first.close()
            continue
        try:
            other = socket.socket()
            sockets.append(other)
            other.bind(('127.0.0.2', port))
            for host in ['127.0.0.1', '127.0.0.2']:
                for p in [port+1, port+2]:
                    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
                    sockets.append(s)
                    s.bind((host, p))
            break
        except OSError:
            for s in sockets:
                s.close()
    else:
        raise AssertionError('could not reserve probe endpoints')
    threads = []
    def tcp(listener):
        while not stop.is_set():
            try:
                client, _ = listener.accept()
            except (TimeoutError, OSError):
                continue
            # The server's echo: what comes, as it comes, 64 KiB at most.
            with client:
                client.settimeout(2)
                left = 64 * 1024
                try:
                    while left:
                        part = client.recv(left)
                        if not part:
                            break
                        client.sendall(part)
                        left -= len(part)
                except OSError:
                    pass
    def udp(s, event):
        while not stop.is_set():
            try:
                data, peer = s.recvfrom(2048)
            except (TimeoutError, OSError):
                continue
            if event.is_set():
                s.sendto(data, peer)
    for s in sockets:
        s.settimeout(.1)
    for s in sockets[:2]:
        s.listen()
        t = threading.Thread(target=tcp, args=(s,), daemon=True)
        t.start()
        threads.append(t)
    for index, s in enumerate(sockets[2:]):
        t = threading.Thread(target=udp, args=(s, enabled[index//2]), daemon=True)
        t.start()
        threads.append(t)
    config = x86 / 'updater_skhid.relay'
    config.write_text(f'127.0.0.1:{port}\n127.0.0.2:{port}\n')
    def expect(host):
        for _ in range(100):
            if started.exists():
                lines = started.read_bytes().decode('utf-16').splitlines()
                if len(lines) >= 2:
                    command, folder = lines[:2]
                    assert f'-server={host}' in command, command
                    assert '-minimum_resources_memory_size=768' in command, command
                    assert ' quiet' not in command, command
                    assert folder.lower().rstrip('\\') == win(x86).lower(), folder
                    started.unlink()
                    return
            time.sleep(.05)
        raise AssertionError('PLAY did not start stand-in game: '+log())
    try:
        # None chosen yet: decided once by the Windows region (Wine's: the
        # United States) and saved: direct.
        choice.unlink(missing_ok=True)
        played.unlink(missing_ok=True)
        run(updater, 'play', 'quiet', '-minimum_resources_memory_size=768', timeout=CHECKS)
        expect(f'127.0.0.1:{port}')
        assert choice.read_bytes() == b'direct\r\n', choice.read_bytes()
        # One round, and the route it played by kept for the next check.
        assert 'play: route check (last game none): direct in 1 round: (1) answered -> Direct(' in log(), log()
        assert played.read_bytes() == b'direct\r\n', played.read_bytes()
        # Direct, the direct route's UDP silent but the relay answering: blocked
        # here, so the choice turns to Automatic by itself (saved) and the game goes
        # through the relay. Its login TCP answers, and the last game played
        # direct: six rounds before the relay is asked.
        enabled[0].clear()
        run(updater, 'play', 'quiet', '-minimum_resources_memory_size=768', timeout=CHECKS)
        expect(f'127.0.0.2:{port}')
        assert 'route: diagnosis Some(Blocked)' in log(), log()
        assert choice.read_bytes() == b'automatic\r\n', choice.read_bytes()
        assert 'play: route check (last game direct): direct in 6 rounds: (1) login TCP ok, lobby UDP TimedOut, ' \
            'match UDP TimedOut; (2) ' in log(), log()
        assert '(6) login TCP ok, lobby UDP TimedOut, match UDP TimedOut; relay: answered -> Relay(' in log(), log()
        assert played.read_bytes() == b'relay\r\n', played.read_bytes()
        # Direct, nothing answering either way: no game, and the choice stays.
        enabled[1].clear()
        choice.write_text('direct\r\n')
        run(updater, 'play', 'quiet', '-minimum_resources_memory_size=768', expected=1, timeout=CHECKS)
        assert not started.exists(), 'unreachable routes must not launch the game'
        assert choice.read_bytes() == b'direct\r\n', choice.read_bytes()
        # After a game through the relay: five rounds, not six; no game, so
        # the route played by stays.
        assert 'play: route check (last game relay): direct in 5 rounds: ' in log(), log()
        assert '; relay: login TCP ok, lobby UDP TimedOut, match UDP TimedOut -> Unreachable' in log(), log()
        assert played.read_bytes() == b'relay\r\n', played.read_bytes()
        # The relay chosen: through it, unprobed (nothing answers at all).
        choice.write_text('relay\r\n')
        run(updater, 'play', 'quiet', '-minimum_resources_memory_size=768', timeout=CHECKS)
        expect(f'127.0.0.2:{port}')
        # Automatic: the first route that answers.
        for event in enabled:
            event.set()
        choice.write_text('automatic\r\n')
        run(updater, 'play', 'quiet', '-minimum_resources_memory_size=768', timeout=CHECKS)
        expect(f'127.0.0.1:{port}')
        assert played.read_bytes() == b'direct\r\n', played.read_bytes()
        enabled[0].clear()
        run(updater, 'play', 'quiet', '-minimum_resources_memory_size=768', timeout=CHECKS)
        expect(f'127.0.0.2:{port}')
        assert played.read_bytes() == b'relay\r\n', played.read_bytes()
        enabled[1].clear()
        run(updater, 'play', 'quiet', '-minimum_resources_memory_size=768', expected=1, timeout=CHECKS)
        assert not started.exists(), 'unreachable routes must not launch the game'
        run(updater, 'play', 'quiet', '-minimum_resources_memory_size=768', '-server=127.0.0.9:1234')
        expect('127.0.0.9:1234')
        # The scripts' form: the updater stays until the game has ended (the
        # stand-in's `hold` runs until its release file is there).
        file, held, release = x86 / 'wait.file', x86 / 'wait.held', x86 / 'wait.release'
        file.write_bytes(b'')
        problems = []
        def waiting():
            try:
                run(updater, 'play', 'wait', 'quiet', 'hold', win(file), win(held), win(release),
                    '-server=127.0.0.9:1234')
            except BaseException as error:
                problems.append(error)
        script = threading.Thread(target=waiting)
        script.start()
        for _ in range(400):
            if held.exists() or not script.is_alive():
                break
            time.sleep(.05)
        assert held.exists(), f'the stand-in game did not start: {problems} {log()}'
        time.sleep(.5)
        assert script.is_alive(), 'play wait ended before the game did'
        release.write_bytes(b'')
        script.join(timeout=30)
        assert not script.is_alive() and not problems, problems
        started.unlink(missing_ok=True)
        leftovers(run, updater, x86, started, log, win, expect)
        site_route(run, updater, x86, log, choice, enabled)
    finally:
        config.unlink(missing_ok=True)
        choice.unlink(missing_ok=True)
        played.unlink(missing_ok=True)
        stop.set()
        for s in sockets:
            s.close()
        for t in threads:
            t.join(timeout=2)


def site_route(run, updater, x86, log, choice, enabled):
    """The update's one route: every request of a run to the site (here
    https://127.0.0.1, the direct endpoint's host) through the relay's
    CONNECT service (127.0.0.2:8080) when the run's route is the relay, none
    when it is direct; in Automatic the run's check decides it before the
    first request. Nothing listens on 127.0.0.1:443: straight, the site is
    refused at once; the stand-in relay answers each CONNECT with a 502."""
    asked = []
    proxy = socket.socket()
    proxy.bind(('127.0.0.2', 8080))
    proxy.listen()
    proxy.settimeout(.1)
    stop = threading.Event()

    def serve():
        while not stop.is_set():
            try:
                client, _ = proxy.accept()
            except (TimeoutError, OSError):
                continue
            with client:
                client.settimeout(2)
                try:
                    asked.append(client.recv(4096).decode('latin-1').split('\r\n', 1)[0])
                    client.sendall(b'HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n')
                except OSError:
                    pass
    thread = threading.Thread(target=serve, daemon=True)
    thread.start()
    url = x86 / 'updater_skhid.url'
    before = url.read_bytes() if url.exists() else None
    url.write_text('https://127.0.0.1\r\n')

    def update(word):
        """One `check quiet` with the route `word`: what it logged. The site
        never answers, so it fails (no original game to fall back on)."""
        choice.write_text(word + '\r\n')
        asked.clear()
        mark = len(log())
        run(updater, 'check', 'quiet', expected=1, timeout=CHECKS)
        return log()[mark:]
    try:
        # On: every request to the site through the relay (the check's three
        # tries of /api/client-files), none straight.
        assert 'route: the site is asked through the relay (127.0.0.2:8080)' in update('relay')
        assert asked and all(line == 'CONNECT 127.0.0.1:443 HTTP/1.1' for line in asked), asked
        # Off: none through it.
        assert 'route: the site is asked directly' in update('direct')
        assert asked == [], asked
        # Auto, the direct route blocked and the relay answering (the player
        # of 2026-12-05): the run's check is waited for, then the relay for
        # every request.
        enabled[0].set()
        enabled[1].set()
        enabled[0].clear()
        said = update('automatic')
        waited = said.index('route: the site is asked once the route check has decided the route')
        assert said.index('route: the site is asked through the relay (127.0.0.2:8080)') > waited, said
        assert asked and all(line == 'CONNECT 127.0.0.1:443 HTTP/1.1' for line in asked), asked
        # Auto, the direct route answering: straight, none through the relay.
        enabled[0].set()
        said = update('automatic')
        assert 'route: the site is asked directly' in said, said
        assert asked == [], asked
    finally:
        stop.set()
        thread.join(timeout=2)
        proxy.close()
        if before is None:
            url.unlink(missing_ok=True)
        else:
            url.write_bytes(before)


def leftovers(run, updater, x86, started, log, win, expect):
    """The launcher's PLAY ends the games an earlier start of this folder left
    running: one with a window closes when asked; one without (it holds a
    file) is terminated. A game of another folder is never touched."""
    game = x86 / 'survarium_skhid.exe'
    other = x86.parent / 'other' / 'survarium_skhid.exe'
    other.parent.mkdir(exist_ok=True)
    shutil.copy2(game, other)
    games = {}
    for name, exe, mode, code in [('window', game, 'window', 0), ('left', game, 'hold', 1),
                                  ('other', other, 'hold', 0)]:
        held, release, file = (x86 / f'{name}.{part}' for part in ('held', 'release', 'file'))
        file.write_bytes(b'')
        held.unlink(missing_ok=True)
        release.unlink(missing_ok=True)
        problems = []
        arguments = [win(held), win(release)] if mode == 'window' else [win(file), win(held), win(release)]
        def holding(exe=exe, mode=mode, arguments=arguments, code=code, problems=problems):
            try:
                run(exe, mode, *arguments, expected=code)
            except BaseException as error:
                problems.append(error)
        thread = threading.Thread(target=holding)
        thread.start()
        games[name] = thread, held, release, problems
    try:
        for name, (thread, held, _, problems) in games.items():
            for _ in range(400):
                if held.exists() or not thread.is_alive():
                    break
                time.sleep(.05)
            assert held.exists(), f'the {name} stand-in did not start: {problems}'
        started.unlink(missing_ok=True)
        run(updater, 'play', 'quiet', '-minimum_resources_memory_size=768', '-server=127.0.0.9:1234')
        expect('127.0.0.9:1234')
        for name in ['window', 'left']:
            thread, _, _, problems = games[name]
            thread.join(timeout=10)
            assert not thread.is_alive() and not problems, f'the {name} game was not ended: {problems} {log()}'
        assert '2 earlier game(s) of this folder still run; 1 window(s) asked to close' in log(), log()
        assert ': Closed(WhenAsked)' in log() and ': Closed(Terminated)' in log(), log()
        assert games['other'][0].is_alive(), "another folder's game was ended"
    finally:
        for _, _, release, _ in games.values():
            release.write_bytes(b'')
        for thread, _, _, _ in games.values():
            thread.join(timeout=30)
    assert not games['other'][3], games['other'][3]
