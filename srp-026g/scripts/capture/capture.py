#!/usr/bin/env python3
"""Pictures of a map from given camera poses, headless, in one command.

    capture.py --map <maps_dict id> --poses poses.json --out <dir> --exe <exe with patch 176>
               [--game <game folder>] [--content <resources.db.patch_N> ...]
               [--game-data <server-game-data.db>] [--fresh] [--idle <s>]
    capture.py --sessions          the games kept up, one a line
    capture.py --stop              stops them

Run it as it is, not through the heavy-job runner: it checks what it needs
first (the exe, the game folder, Wine, the map's replay) and says what is
wrong before anything waits; then it sends the poses to a game already up in
the map with the same exe, content, window size and settings, or asks the
runner's capture class (~/.cache/skhid-heavy/run --capture) for a slot and
starts one there. A started game stays up after its pictures (a session:
--idle seconds with nothing to do, 600 by default), so the next run of the
same exe, content and map gets its pictures in seconds instead of a minute
and more. A changed exe, content, map, window size or a setting the game
reads only at its start needs a new game; the settings in LIVE are changed
in the running game between pictures. --fresh is the old way: a game of its
own that ends with the run (in --runtime). An exe without the session lines
(an older patch 176) is always run the old way. Started by the runner
without --capture (the older command line), it uses a session game when one
matches and otherwise runs the old way in the slot it was given.

The game goes from its start straight into the map: no server, sign-in,
lobby or click. `srp-map-sur` (this tree's match server) writes a replay of
the map with nobody in it; the game is started with `-match_replay=` of it and
`SKHID_CAPTURE=<script>` (exe patch 176, docs/notes/capture.md), which puts
the camera at each pose and saves the scene before the interface as
`<out>/<name>.png`. Everything runs on a display of its own (Xorg's dummy
driver, openbox; never the desktop's), in a Wine prefix of its own, silent.

poses.json: a list of poses, or {"capture": {defaults}, "poses": [...]}. A
pose: "name" (letters, digits, _ - .), "position" [x, y, z], and either
"forward" [x, y, z] or "yaw" and "pitch" in degrees (yaw 0 looks along +z, 90
along +x; pitch up positive); "hfov" (horizontal degrees, default 90) or
"fov" (vertical); "near" (0.1), "far" (1500), "settle_ms" (4000: the most a
pose rests; it ends as soon as the view is settled, `capture.md`). The
defaults: those keys, plus "settle" ("events", or "time": each rest its whole
settle_ms, as an older patch 176 does), "wait_ms" (15000, the world's first streaming at
the first pose of a new game; a game already up has streamed), "size"
("1920x1080", the game's window: the owner's 2560x1440 for his own views and
anything about aliasing, mips or sharpness) and "user_cfg"
({"r_texture_quality": "2", ...}, the game's settings). A pose may have a
"user_cfg" of its own, of LIVE settings only: set in the game before it, and
back to the run's before the next pose without one.

A pose with "burst": {"frames": n, "walk": m/s, "strafe": m/s, "turn": deg/s,
"fps": 60} saves n consecutive frames from its settle time on, no rest
between them, as <name>-000.png and on, while the camera moves one step a
frame (1/fps s of the walk along its level forward, the strafe to its right,
the turn to the right about the vertical; each 0 when left out). The camera
each frame was drawn with is written to <out>/<name>.tsv (eye, forward, and
the temporal anti-aliasing jitter in pixels, 0 without it). A run with a burst
writes its pictures uncompressed (11 MB a 2560x1440 frame; "png": "deflate"
in "capture" compresses them in the game, 0.1 to 0.2 s more a frame).

"clock_ms" in "capture" (16.667 for 60 frames a second) steps the scene's
clock, which the wind in grass and trees runs by, that much a frame drawn, in
place of the wall clock: a headless game draws a frame in 0.1 s and saves one
in 0.3 s, so without it the wind moves many times further between two frames
than in play. With it every frame is what a game at that frame time shows. The
clock starts from "clock_start_s" (0 if not given) as each part of a pose
begins (its rest, its steady frames, its picture or burst), so a burst's
frames and its camera count from the same frame and the same frame of a pose
has the same camera and wind in every run (but the first picture, which can
still be the rest's): a burst's table says which frame of the clock each
picture is (clock_frame), a still's line in the log too. The
wind is slow (a grass blade's sway takes seconds), so a short burst sees one
part of it: "clock_start_s" picks which.

--game is a game folder whose resources.db and patches are linked (never
written); the owner's install's `game` by default. --content adds a built
patch (release/build's `resources.db.patch_<n>`) over them, and its
folder's server-game-data.db is the map's game data unless --game-data names
one; with neither (and no SRP_GAME_DATA), game data is built once from the
game folder and the content by this tree's srp-game-data. --exe is an exe
built with patch_026g.py from a tree that has patch 176.
"""
import argparse
import fcntl
import hashlib
import json
import math
import os
from pathlib import Path
import re
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
SRP = HERE.parents[1]
REPO = SRP.parent
# The main checkout's private/ (a worktree's git common folder is the main checkout's .git).
PRIVATE = Path(subprocess.run(['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE,
                              capture_output=True, text=True).stdout.strip() or REPO / '.git').parent / 'private'
TEMPLATE = Path(os.environ.get('SKHID_CAPTURE_PREFIX_TEMPLATE', PRIVATE / 'local-clients/prefix-template'))
GAME = Path.home() / 'games/Survarium-0.26g-srp-files(2)/game'
CACHE = Path.home() / '.cache/skhid-capture'
SESSIONS = CACHE / 'sessions'
RUNNER = Path.home() / '.cache/skhid-heavy/run'
DLLS = ('bugtrap.dll', 'd3d11.dll', 'dxgi.dll', 'skhid_voice.dll')
DEFAULTS = {'hfov': 90.0, 'near': 0.1, 'far': 1500.0, 'settle_ms': 4000, 'wait_ms': 15000, 'size': '1920x1080',
            'user_cfg': {}}
# Never a sound on the desktop's speakers: no Wine audio driver, and no PulseAudio, PipeWire or
# OpenAL server to reach (a capture with only the driver overrides still had a PipeWire stream).
SILENT = {'ALSOFT_DRIVERS': 'null', 'PULSE_SERVER': '/nonexistent', 'PIPEWIRE_REMOTE': '/nonexistent'}
NAME = re.compile(r'[A-Za-z0-9_-][A-Za-z0-9_.-]{0,47}')
# What an exe's patch 176 says when it reads `console`, `png` and `next` lines (capture.rs FORMAT).
FORMAT_2 = b'capture script 2: console, png, next'
# What an exe whose patch 176 reads a `clock` line holds (its refusal of a bad one).
CLOCK = b'clock <frame ms> [<start s>]'
# Settings a running game applies when its console sets them: changed between pictures. Any other
# user_cfg key is read at the game's start only, so another value needs a new game (capture.md).
# Without the menu's Apply: the anti-aliasing's method, which each frame reads (Off, SMAA 1x, FXAA and
# TAA; capture.md), and the render scale, which patch 176 chooses after a pose's console lines.
LIVE = frozenset({'r_antialiasing_method', 'srp_render_scale'})
# The replay's length: longer than a session game lives (the supervisor ends it before).
REPLAY_MINUTES = 24 * 60
# How long a session game with nothing to do keeps its slot while another capture waits for one (a
# run of another exe, content, map or setting), and while another headless game waits in the runner.
CAPTURE_YIELD_S = 10
YIELD_S = 120


def log(*a):
    print(time.strftime('[%H:%M:%S]'), *a, flush=True)


def fail(why):
    raise SystemExit(f'capture.py: {why}')


def windows(path):
    return 'Z:' + str(Path(path).resolve()).replace('/', '\\')


def nix_out(attr):
    return subprocess.run(['nix', 'build', '--no-link', '--print-out-paths', f'nixpkgs#{attr}'], check=True,
                          capture_output=True, text=True).stdout.split()[0]


def modeline(w, h):
    # CVT reduced blanking; the dummy driver takes no pixel clock over 300 MHz,
    # so a big mode runs at 30 Hz. Never 0 Hz: DXVK divides by it (Xvfb).
    ht, vt = w + 160, h + 30
    hz = 60 if ht * vt * 60 / 1e6 <= 295 else 30
    return f'"{w}x{h}" {ht * vt * hz / 1e6:.2f} {w} {w + 48} {w + 80} {ht} {h} {h + 3} {h + 8} {vt} +hsync -vsync'


def find_wine():
    """wine-wow64 11 staging: SKHID_CAPTURE_WINE, else the newest in the Nix store, else built."""
    if 'SKHID_CAPTURE_WINE' in os.environ:
        wine = Path(os.environ['SKHID_CAPTURE_WINE'])
        return wine if wine.exists() else fail(f'SKHID_CAPTURE_WINE: no Wine at {wine}')
    found = [p for p in Path('/nix/store').glob('*-wine-wow64-staging-11.*/bin/wine') if (p.parent / 'wineserver').exists()]
    if found:
        version = lambda p: [int(x) for x in re.findall(r'staging-11\.(\d+)', str(p))]
        return max(found, key=lambda p: (version(p), p.stat().st_mtime))
    link = CACHE / 'wine'
    subprocess.run(['nix', 'build', '--out-link', str(link), 'nixpkgs#wineWow64Packages.staging'], check=True)
    return link / 'bin/wine'


def template_cfg():
    for path in TEMPLATE.glob('drive_c/users/*/Documents/Survarium/user.cfg'):
        return dict(x.split(maxsplit=1) for x in path.read_text().splitlines() if len(x.split(maxsplit=1)) == 2)
    return {}


def script_of(spec, out, aspect, wait_ms=None, live_base=None):
    """The game's script (capture.rs) from poses.json, the pictures it makes and the LIVE settings
    it leaves. With `live_base` (the LIVE settings the game has, which are the run's own), a pose's
    own user_cfg becomes `console` lines before it, and the next pose without one sets them back."""
    if isinstance(spec, list):
        spec = {'poses': spec}
    base = dict(DEFAULTS, **spec.get('capture', {}))
    lines = [f'folder {windows(out)}', f"wait {int(base['wait_ms'] if wait_ms is None else wait_ms)}"]
    if base.get('settle', 'events') not in ('events', 'time'):
        fail('"settle": "events" (the default: until the view is settled, settle_ms the most) or "time" (settle_ms itself)')
    if base.get('settle') == 'time' and live_base is not None:
        lines.append('settle time')
    names, pictures = set(), []
    current = dict(live_base or {})
    for raw in spec['poses']:
        raw = {k: v for k, v in raw.items() if v is not None}
        p = dict(base, **raw)
        name = p['name']
        if not NAME.fullmatch(name) or name in names:
            fail(f'pose name {name!r}: letters, digits, _ - . (at most 48), each once')
        names.add(name)
        own = {k: str(v) for k, v in raw.get('user_cfg', {}).items()}
        if own and live_base is None:
            fail(f'pose {name}: a pose\'s own user_cfg needs an exe whose patch 176 changes settings ({FORMAT_2.decode()})')
        if set(own) - LIVE:
            fail(f'pose {name}: user_cfg {sorted(set(own) - LIVE)} is read at the game\'s start only: put it in "capture"')
        wanted = dict(live_base or {}, **own)
        lines += [f'console {k} {v}' for k, v in sorted(wanted.items()) if current.get(k) != v]
        current = wanted
        # The pose's own direction and field of view win over the defaults' (either form).
        look = raw if 'forward' in raw or 'yaw' in raw else p
        if 'forward' in look:
            forward = look['forward']
        else:
            yaw, pitch = math.radians(look['yaw']), math.radians(look['pitch'])
            forward = [math.sin(yaw) * math.cos(pitch), math.sin(pitch), math.cos(yaw) * math.cos(pitch)]
        vertical = lambda hfov: math.degrees(2 * math.atan(math.tan(math.radians(hfov) / 2) / aspect))
        if 'fov' in raw:
            fov = raw['fov']
        elif 'hfov' in raw:
            fov = vertical(raw['hfov'])
        else:
            fov = base['fov'] if 'fov' in base else vertical(base['hfov'])
        values = [*p['position'], *forward, fov, p['near'], p['far']]
        lines.append(f'pose {name} ' + ' '.join(f'{v:.6f}' for v in values) + f" {int(p['settle_ms'])}")
        burst = raw.get('burst')
        if burst is None:
            pictures.append(name)
            continue
        frames = int(burst['frames'])
        if not 1 <= frames <= 999 or len(name) > 48:
            fail(f'pose {name!r}: a burst of 1 to 999 frames')
        motion = [float(burst.get(k, 0)) for k in ('walk', 'strafe', 'turn')]
        lines.append(f'burst {frames} ' + ' '.join(f'{v:.6f}' for v in motion) + f" {1000 / float(burst.get('fps', 60)):.6f}")
        pictures += [f'{name}-{i:03d}' for i in range(frames)]
    if len(names) > 64:
        fail(f'{len(names)} poses: at most 64 a run')
    png = base.get('png', 'stored' if any('burst' in raw for raw in spec['poses']) else 'deflate')
    if png not in ('stored', 'deflate'):
        fail('"png": "deflate" (compressed in the game, as F12\'s) or "stored" (not compressed)')
    if png == 'stored' and live_base is not None:
        lines.append('png stored')
    if 'clock_ms' in base:
        if not float(base['clock_ms']) > 0:
            fail('"clock_ms": the scene clock\'s step a frame, in ms (16.667 for 60 frames a second)')
        lines.append(f"clock {float(base['clock_ms']):.6f} {float(base.get('clock_start_s', 0)):.6f}")
    return base, pictures, current, '\n'.join(lines) + '\n'


# A picture's frame of its pose by a stepped clock: the pose, the burst's frame (0 for a still), the frame.
CLOCK_LINE = re.compile(r'capture: clock (\S+) (\d+) frame (\d+)')


def burst_cameras(lines, out, size):
    """Each burst frame's camera from the game's log lines into <out>/<name>.tsv."""
    w, h = size
    tables = {}
    clocked = {(m[1], int(m[2])): m[3] for m in (CLOCK_LINE.search(line) for line in lines) if m}
    for line in lines:
        m = re.search(r'capture: frame (\S+) (\d+) ms (\d+) camera((?: 0x[0-9a-f]{8}){8})', line)
        if not m:
            continue
        x, y, z, fx, fy, fz, jx, jy = (struct.unpack('<f', int(v, 16).to_bytes(4, 'little'))[0] for v in m[4].split())
        tables.setdefault(m[1], []).append(
            f'{int(m[2])}\t{int(m[3])}\t{x:.5f}\t{y:.5f}\t{z:.5f}\t{fx:.6f}\t{fy:.6f}\t{fz:.6f}\t{jx * w / 2:.4f}\t{jy * h / 2:.4f}'
            f'\t{clocked.get((m[1], int(m[2])), "")}')
    for name, rows in tables.items():
        (out / f'{name}.tsv').write_text('frame\tms\teye_x\teye_y\teye_z\tforward_x\tforward_y\tforward_z\tjitter_x_px\tjitter_y_px\tclock_frame\n'
                                         + '\n'.join(rows) + '\n')


def owner_game():
    """The owner's own game (a survarium .exe on the desktop's display): the runner's test."""
    for proc in Path('/proc').iterdir():
        if not proc.name.isdigit():
            continue
        try:
            argv0 = (proc / 'cmdline').read_bytes().split(b'\0')[0].lower()
            if not re.search(rb'survarium[^ ]*\.exe$', argv0):
                continue
            env = (proc / 'environ').read_bytes().split(b'\0')
        except OSError:
            continue
        if any(e.startswith(b'WAYLAND_DISPLAY=') and len(e) > 16 for e in env) or {b'DISPLAY=:0', b'DISPLAY=:1'} & set(env):
            return True
    return False


def under_runner():
    """Whether the heavy-job runner started this process (so it holds one of its slots)."""
    pid = os.getppid()
    for _ in range(8):
        try:
            # The runner is a Bash script. A shell command mentioning it
            # elsewhere can launch several captures that each need a slot.
            argv = Path(f'/proc/{pid}/cmdline').read_bytes().split(b'\0', 2)
            if os.fsencode(RUNNER) in argv[:2]:
                return True
            pid = int(Path(f'/proc/{pid}/stat').read_text().rsplit(')', 1)[1].split()[1])
        except (OSError, ValueError, IndexError):
            return False
        if pid <= 1:
            return False
    return False


def alive(pid):
    try:
        os.kill(int(pid), 0)
        return True
    except (OSError, TypeError, ValueError):
        return False


class Tools:
    """This tree's replay writer and game-data builder (release builds)."""

    def __init__(self):
        self.map_sur = Path(os.environ['SRP_MAP_SUR']) if 'SRP_MAP_SUR' in os.environ else SRP / 'target/release/srp-map-sur'
        self.game_data = SRP / 'target/release/srp-game-data'

    def build(self):
        bins = [] if 'SRP_MAP_SUR' in os.environ else ['-p', 'match-server', '--bin', 'srp-map-sur']
        bins += ['-p', 'resources-db', '--bin', 'srp-game-data']
        if not self.map_sur.exists() or not self.game_data.exists():
            log(f'building srp-map-sur and srp-game-data in {SRP} (once a tree, minutes)')
        # Every run (nothing to do when current): a stale binary never writes the replay.
        dev = REPO / 'tools/dev'
        shell = [str(dev)] if dev.exists() else ['nix', 'develop', str(SRP), '--command']
        done = subprocess.run([*shell, 'cargo', 'build', '--release', '-j', '4', '--manifest-path', str(SRP / 'Cargo.toml'),
                               *bins], cwd=SRP, capture_output=True, text=True)
        if done.returncode:
            fail('cargo could not build the replay tools:\n' + done.stderr[-3000:])


def game_data_of(a, tools):
    """The game data the replay is written from: --game-data, a --content's folder's, SRP_GAME_DATA,
    or one built from the game folder and the content (kept in the cache by their sizes and times)."""
    if a.game_data:
        return a.game_data.resolve() if a.game_data.is_file() else fail(f'--game-data: no file {a.game_data}')
    near = [c.parent / 'server-game-data.db' for c in a.content if (c.parent / 'server-game-data.db').exists()]
    if near:
        return near[-1]
    if 'SRP_GAME_DATA' in os.environ:
        return Path(os.environ['SRP_GAME_DATA'])
    archives = sorted(a.game.glob('resources.db*')) + [c.resolve() for c in a.content]
    stamp = hashlib.sha256(json.dumps([[str(p.resolve()), p.stat().st_size, p.stat().st_mtime_ns] for p in archives]
                                      + [tools.game_data.stat().st_mtime_ns]).encode()).hexdigest()[:16]
    db = CACHE / 'game-data' / f'{stamp}.db'
    if db.exists():
        return db
    db.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=db.parent) as folder:
        game = Path(folder) / 'game'
        game.mkdir()
        for p in sorted(a.game.glob('resources.db*')):
            (game / p.name).symlink_to(p.resolve())
        for c in a.content:
            (game / c.name).unlink(missing_ok=True)
            (game / c.name).symlink_to(c.resolve())
        log(f'building game data from {a.game} and {len(a.content)} content patch(es), once')
        done = subprocess.run([str(tools.game_data), 'build', '--dir', str(game), '--patch-url', 'https://example.invalid/',
                               '--out', str(Path(folder) / 'game-data.db')], capture_output=True, text=True)
        if done.returncode:
            fail('srp-game-data could not build game data from the game folder:\n' + (done.stderr or done.stdout)[-3000:])
        os.replace(Path(folder) / 'game-data.db', db)
    return db


def replay(a, tools, game_data):
    """The map's replay with nobody in it (cached by the map, the game data and the tool)."""
    digest = hashlib.sha256(game_data.read_bytes() + str(tools.map_sur.stat().st_mtime_ns).encode()).hexdigest()[:16]
    sur = CACHE / 'replays' / f'{a.map}-{digest}.sur'
    if sur.exists():
        return sur
    sur.parent.mkdir(parents=True, exist_ok=True)
    temp = sur.with_suffix(f'.{os.getpid()}.tmp')
    done = subprocess.run([str(tools.map_sur), str(a.map), str(temp), '--minutes', str(REPLAY_MINUTES)],
                          env=dict(os.environ, SRP_GAME_DATA=str(game_data)), capture_output=True, text=True)
    if done.returncode:
        hint = '' if a.game_data is None else ' (without --game-data, game data is built from the game folder by this tree)'
        fail(f'{tools.map_sur} refuses map {a.map} with {game_data}: {done.stderr.strip() or done.stdout.strip()}{hint}')
    os.replace(temp, sur)
    return sur


class Plan:
    """Everything a run needs, checked before anything waits or starts."""

    def __init__(self, a):
        self.a = a
        if not a.exe.is_file():
            fail(f'--exe: no file {a.exe}')
        exe = a.exe.read_bytes()
        if b'SKHID_CAPTURE' not in exe:
            fail(f'--exe {a.exe}: no patch 176 (SKHID_CAPTURE) in it: an exe built with patch_026g.py from a tree that has it')
        self.sessions = FORMAT_2 in exe
        self.exe_sha = hashlib.sha256(exe).hexdigest()
        if not (a.game / 'resources.db').exists():
            fail(f'--game {a.game}: no resources.db (a game folder: the one with resources.db and binaries/x86)')
        for patch in a.content:
            if not re.fullmatch(r'resources\.db\.patch_\d+', patch.name) or not patch.is_file():
                fail(f'--content {patch}: a built resources.db.patch_<n> file')
        if not TEMPLATE.is_dir():
            fail(f'no Wine prefix template at {TEMPLATE} (SKHID_CAPTURE_PREFIX_TEMPLATE)')
        self.wine = find_wine()
        self.spec = json.loads(a.poses.read_text())
        if isinstance(self.spec, list):
            self.spec = {'poses': self.spec}
        base = dict(DEFAULTS, **self.spec.get('capture', {}))
        self.size = tuple(int(v) for v in str(base['size']).split('x'))
        cfg = {k: str(v) for k, v in base['user_cfg'].items()}
        # a LIVE setting the template does not name has no value to go back to: read at the start
        live = LIVE & set(template_cfg()) if self.sessions else frozenset()
        self.restart = {k: v for k, v in cfg.items() if k not in live}
        self.live = {k: v for k, v in cfg.items() if k in live}
        # the script once now, so a bad pose stops the run here
        script_of(self.spec, a.out, self.size[0] / self.size[1], live_base=dict(self.live) if self.sessions else None)
        if 'clock_ms' in base and CLOCK not in exe:
            fail(f'--exe {a.exe}: "clock_ms" needs an exe whose patch 176 reads a clock line')
        tools = Tools()
        tools.build()
        self.game_data = game_data_of(a, tools)
        self.sur = replay(a, tools, self.game_data)
        content = [[str(c.resolve()), c.stat().st_size, c.stat().st_mtime_ns] for c in a.content]
        self.key = hashlib.sha256(json.dumps([self.exe_sha, str(a.game.resolve()), content, a.map, self.size,
                                              sorted(self.restart.items()), self.sur.name]).encode()).hexdigest()[:20]

    def describe(self):
        return (f'map {self.a.map}, {self.a.exe} ({self.exe_sha[:12]}), {len(self.a.content)} content patch(es), '
                f'{self.size[0]}x{self.size[1]}')


class Game:
    """A game folder, its Wine prefix, a display and the game itself, in `runtime`."""

    def __init__(self, plan, runtime):
        self.plan, self.runtime = plan, runtime
        self.work = runtime / 'run'
        self.children = []

    def spawn(self, name, argv, env, cwd=None):
        out = (self.work / f'{name}.log').open('wb')
        child = subprocess.Popen(argv, env=env, cwd=cwd, stdout=out, stderr=subprocess.STDOUT,
                                 stdin=subprocess.DEVNULL, start_new_session=True)
        self.children.append((name, child))
        return child

    def folder(self):
        a = self.plan.a
        game = self.runtime / 'game'
        x86 = game / 'binaries/x86'
        x86.mkdir(parents=True, exist_ok=True)
        for old in game.glob('resources.db*'):
            old.unlink()
        for entry in sorted(a.game.glob('resources.db*')):
            (game / entry.name).symlink_to(entry.resolve())
        for patch in a.content:
            link = game / patch.name
            if link.is_symlink():
                link.unlink()
            link.symlink_to(patch.resolve())
        if not (game / 'resources').exists():
            shutil.copytree(a.game / 'resources', game / 'resources')
        for dll in DLLS:
            if (a.game / 'binaries/x86' / dll).exists():
                shutil.copyfile(a.game / 'binaries/x86' / dll, x86 / dll)
        shutil.copyfile(a.exe, x86 / 'survarium_skhid.capture.exe')
        self.game_dir = game

    def prefix(self, user_cfg):
        prefix = self.runtime / 'prefix'
        if not prefix.exists():
            subprocess.run(['cp', '-a', '--reflink=auto', str(TEMPLATE), str(prefix)], check=True)
        size = '{}x{}'.format(*self.plan.size)
        managed = {'account_name', 'account_password', 'account_digest', 'store_user_password', 'r_fullscreen',
                   'r_resolution', 's_general_volume', 'ui'} | set(user_cfg)
        # The template's user.cfg each run, in the game folder's user folder (exe patch 390), made
        # here so the game copies nothing of the prefix's Documents: nothing an earlier run's poses
        # file set stays.
        source = next(TEMPLATE.glob('drive_c/users/*/Documents/Survarium/user.cfg'), None)
        lines = [x for x in (source.read_text().splitlines() if source else [])
                 if (x.split(maxsplit=1) or [''])[0] not in managed]
        lines += ['r_fullscreen off', f'r_resolution {size}']
        lines += [f'{k} {v}' for k, v in user_cfg.items() if k != 's_general_volume'] + ['s_general_volume 0']
        folder = self.game_dir / 'user'
        folder.mkdir(exist_ok=True)
        (folder / 'user.cfg').write_text('\n'.join(lines) + '\n')
        self.wineprefix = prefix

    def display(self):
        w, h = self.plan.size[0] + 128, self.plan.size[1] + 128
        xorg, dummy, openbox = nix_out('xorg.xorgserver'), nix_out('xf86-video-dummy'), nix_out('openbox')
        number = next(n for n in range(150, 260) if not Path(f'/tmp/.X11-unix/X{n}').exists()
                      and not Path(f'/tmp/.X{n}-lock').exists())
        conf = self.work / 'xorg.conf'
        conf.write_text(f'''Section "Device"
  Identifier "dummy"
  Driver "dummy"
  VideoRam 256000
EndSection
Section "Monitor"
  Identifier "mon"
  HorizSync 5.0 - 1000.0
  VertRefresh 5.0 - 200.0
  Modeline {modeline(w, h)}
EndSection
Section "Screen"
  Identifier "scr"
  Device "dummy"
  Monitor "mon"
  DefaultDepth 24
  SubSection "Display"
    Depth 24
    Modes "{w}x{h}"
  EndSubSection
EndSection
''')
        (self.work / 'xorg.conf.d').mkdir(exist_ok=True)
        env = {k: v for k, v in os.environ.items() if k not in ('WAYLAND_DISPLAY', 'XDG_SESSION_TYPE', 'DISPLAY')}
        self.spawn('xorg', [f'{xorg}/bin/Xorg', f':{number}', '-ac', '-noreset', '-novtswitch', '-nolisten', 'tcp',
                            '-config', str(conf), '-configdir', str(self.work / 'xorg.conf.d'),
                            '-modulepath', f'{xorg}/lib/xorg/modules,{dummy}/lib/xorg/modules',
                            '-logfile', str(self.work / 'xorg-server.log')], env)
        for _ in range(100):
            if Path(f'/tmp/.X11-unix/X{number}').exists():
                break
            time.sleep(.1)
        else:
            fail(f'Xorg did not start; see {self.work}/xorg-server.log')
        self.env = dict(env, DISPLAY=f':{number}')
        self.spawn('openbox', [f'{openbox}/bin/openbox'], self.env)
        log('display', self.env['DISPLAY'])

    def client(self, script):
        self.wine_env = dict(self.env, WINEPREFIX=str(self.wineprefix), WINEDEBUG='-all', DXVK_FRAME_RATE='60',
                             WINEDLLOVERRIDES='mscoree,mshtml,qwave=;winemenubuilder.exe=d;d3d11,dxgi=n,b;'
                                              'winepulse.drv,winealsa.drv,wineoss.drv=d', **SILENT,
                             SKHID_CAPTURE=windows(script))
        self.started = time.time()
        return self.spawn('client', [str(self.plan.wine), 'survarium_skhid.capture.exe',
                                     f'-match_replay={windows(self.plan.sur)}',
                                     '-mt_allocator=768', '-minimum_resources_memory_size=768'],
                          self.wine_env, cwd=self.game_dir / 'binaries/x86')

    def patches_log(self):
        logs = [p for p in (self.game_dir / 'logs').glob('srp_patches.*.log') if p.stat().st_mtime >= self.started - 1]
        return max(logs, key=lambda p: p.stat().st_mtime) if logs else None

    def stop(self):
        if getattr(self, 'wine_env', None):
            subprocess.run([str(self.plan.wine.parent / 'wineserver'), '-k'], env=self.wine_env, timeout=30)
        for _, child in reversed(self.children):
            if child.poll() is None:
                try:
                    os.killpg(child.pid, signal.SIGTERM)
                    child.wait(timeout=15)
                except ProcessLookupError:
                    pass
                except subprocess.TimeoutExpired:
                    os.killpg(child.pid, signal.SIGKILL)


def print_lines(lines):
    """The run's lines, without a burst's frames (their table has them)."""
    bursts = {m[1] for m in (re.search(r'capture: frame (\S+) ', line) for line in lines) if m}
    for line in lines:
        clock = CLOCK_LINE.search(line)
        if 'capture:' in line and 'capture: frame ' not in line and not (clock and clock[1] in bursts):
            print('  ' + line[line.index('capture:'):])


def finish(plan, lines, pictures, outcome, logs):
    """The pictures after the game made them: the run's lines and the burst tables; fails unless
    the game said it was done and every picture is there."""
    out = plan.a.out
    print_lines(lines)
    burst_cameras(lines, out, plan.size)
    missing = sorted(n for n in pictures if not (out / f'{n}.png').exists())
    if outcome != 'done' or missing:
        fail(f'capture failed ({outcome}; missing {", ".join(missing) or "none"}); logs: {logs}')
    log(f'{len(pictures)} pictures in {out}')


def run_fresh(plan, runtime):
    """The old way: a game of its own in `runtime` for this run, ended after it."""
    a = plan.a
    game = Game(plan, runtime)
    if game.work.exists():
        shutil.rmtree(game.work)
    game.work.mkdir(parents=True)
    _, pictures, _, text = script_of(plan.spec, a.out, plan.size[0] / plan.size[1],
                                     live_base=dict(plan.live) if plan.sessions else None)
    for name in pictures:
        (a.out / f'{name}.png').unlink(missing_ok=True)
    script = game.work / 'capture.txt'
    script.write_text(text)
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(1))
    code = None
    try:
        game.folder()
        game.prefix(dict(plan.restart, **plan.live))
        game.display()
        client = game.client(script)
        log(f'game started: {plan.describe()}, {len(pictures)} pictures')
        try:
            code = client.wait(timeout=a.timeout)
        except subprocess.TimeoutExpired:
            log(f'the game did not end in {a.timeout} s')
    finally:
        game.stop()
    patches = game.patches_log()
    lines = patches.read_text(errors='replace').splitlines() if patches else []
    finish(plan, lines, pictures, 'done' if code == 0 else f'game exit {code}',
           f'{game.work}, {patches or game.game_dir / "logs"}')


# ---------------------------------------------------------------------------------------------
# Sessions: a game kept up in a slot of the runner's capture class, taking scripts one at a time.
#
# SESSIONS/slot-<n>/: game/, prefix/ and run/ (as a fresh run's runtime), and
#   state.json    the session's: its key and description, its supervisor, its game's log, why it ended
#   use.json      the LIVE settings the game has now, and when its last script was done
#   request.lock  held by the client whose script the game takes (and by the supervisor while it
#                 stops the game, so no script goes to a game going away)
#   inbox/next.txt  the next script (written whole, then renamed in)
#   stop          asks the supervisor to stop the game


def slots():
    return sorted(SESSIONS.glob('slot-*'), key=lambda p: p.name)


def read_json(path, default=None):
    try:
        return json.loads(path.read_text())
    except (OSError, ValueError):
        return default


def write_json(path, value):
    temp = path.with_suffix(f'.{os.getpid()}.tmp')
    temp.write_text(json.dumps(value, indent=1))
    os.replace(temp, path)


def live(state):
    """Whether a session's state is a game up or coming up."""
    return bool(state) and not state.get('ended') and (alive(state.get('supervisor')) or alive(state.get('starter')))


def lock(path, wait=True):
    f = open(path, 'a+')
    try:
        fcntl.flock(f, fcntl.LOCK_EX | (0 if wait else fcntl.LOCK_NB))
    except BlockingIOError:
        f.close()
        return None
    return f


class LogTail:
    """A session game's log from a place on: its parts (`<stem>.log`, `<stem>_2.log`, ...) in order."""

    def __init__(self, folder, stem, from_start=False):
        self.folder, self.stem, self.rest = Path(folder), stem, b''
        parts = self.parts()
        self.at = (0, 0) if from_start or not parts else (len(parts) - 1, parts[-1].stat().st_size)

    def parts(self):
        number = lambda p: int(p.name[len(self.stem) + 1:-4] or 1)
        found = [p for p in self.folder.glob(f'{self.stem}*.log')
                 if re.fullmatch(re.escape(self.stem) + r'(_\d+)?\.log', p.name)]
        return sorted(found, key=number)

    def lines(self):
        out = []
        while True:
            parts = self.parts()
            index, offset = self.at
            if index >= len(parts):
                return out
            with parts[index].open('rb') as f:
                f.seek(offset)
                data = f.read()
            *whole, self.rest = (self.rest + data).split(b'\n')
            out += [x.decode(errors='replace').rstrip('\r') for x in whole]
            if index + 1 < len(parts):
                # the game went on in the next part: this one is closed
                if self.rest:
                    out.append(self.rest.decode(errors='replace'))
                self.rest, self.at = b'', (index + 1, 0)
            else:
                self.at = (index, offset + len(data))
                return out


def send(plan, slot, first):
    """One script to the session game in `slot`, the request lock held: the game's lines, the
    pictures asked, the outcome ('done' or why not) and the LIVE settings the game has after it."""
    a = plan.a
    use = read_json(slot / 'use.json', {'live': {}})
    current = use['live']
    defaults = template_cfg()
    # the run's own LIVE settings: its user_cfg's, the template's for those an earlier run set
    base = {k: plan.live.get(k, defaults.get(k)) for k in set(current) | set(plan.live)}
    _, pictures, after, text = script_of(plan.spec, a.out, plan.size[0] / plan.size[1],
                                         wait_ms=None if first else 0, live_base=base)
    sets = [f'console {k} {v}' for k, v in sorted(base.items()) if current.get(k) != v]
    head, rest = text.split('\n', 2)[:2], text.split('\n', 2)[2]
    text = '\n'.join(head + sets) + '\n' + rest
    text += f"next {int(a.idle * 1000) + 60000} {windows(slot / 'inbox/next.txt')}\n"
    for name in pictures:
        (a.out / f'{name}.png').unlink(missing_ok=True)
    state = read_json(slot / 'state.json', {})
    tail = LogTail(slot / 'game/logs', state['log']) if not first else None
    started = time.time()
    if first:
        (slot / 'run/first.txt').write_text(text)
    else:
        temp = slot / 'inbox/next.tmp'
        temp.write_text(text)
        os.replace(temp, slot / 'inbox/next.txt')
    lines, outcome = [], None
    while outcome is None:
        if tail is None and state.get('log'):
            tail = LogTail(slot / 'game/logs', state['log'], from_start=True)
        for line in tail.lines() if tail else []:
            lines.append(line)
            said = line[line.find('capture:'):]
            if re.match(r'capture: script \d+ done', said):
                outcome = 'done'
            elif said.startswith(('capture: a next script is refused', 'capture: the script is refused')) or ' not saved: ' in said:
                outcome = said
        if outcome:
            break
        state = read_json(slot / 'state.json', {})
        if state.get('ended'):
            outcome = f"the game ended: {state['ended']}"
        elif time.time() - started > a.timeout:
            (slot / 'stop').touch()
            outcome = f'no pictures in {a.timeout} s (the game is stopped)'
        else:
            time.sleep(.05)
    log(f'{len(pictures)} pictures in {time.time() - started:.1f} s ({"a new game" if first else "a game already up"})')
    if outcome == 'done':
        write_json(slot / 'use.json', {'live': after, 'done': time.time()})
    return lines, pictures, outcome


def try_session(plan):
    """The poses sent to a session game of the same key, when one is up: whether it took them."""
    for slot in slots():
        if read_json(slot / 'state.json', {}).get('key') != plan.key or not live(read_json(slot / 'state.json')):
            continue
        held = lock(slot / 'request.lock')
        try:
            state = read_json(slot / 'state.json', {})
            if state.get('key') != plan.key or not live(state) or not state.get('log'):
                continue
            log(f'the game up in {slot.name}: {state["describe"]}')
            lines, pictures, outcome = send(plan, slot, first=False)
        finally:
            held.close()
        finish(plan, lines, pictures, outcome, f'{slot / "game/logs"}, {slot / "run"}')
        return True
    return False


def start_session(plan, number):
    """A new session game in the runner's capture slot `number` (its lock on fd 9, which the
    supervisor keeps for the game's life), then the poses as its first script."""
    slot = SESSIONS / f'slot-{number}'
    (slot / 'inbox').mkdir(parents=True, exist_ok=True)
    (slot / 'run').mkdir(exist_ok=True)
    held = lock(slot / 'request.lock')
    old = read_json(slot / 'state.json', {})
    if old.get('wineprefix') and not old.get('ended'):
        # a supervisor gone without its cleanup (the slot was free): its game and display too
        subprocess.run([str(plan.wine.parent / 'wineserver'), '-k'], env=dict(os.environ, WINEPREFIX=old['wineprefix']), timeout=30)
        for pid in old.get('pids', []):
            if alive(pid):
                os.killpg(pid, signal.SIGTERM)
    for stale in ('stop', 'inbox/next.txt', 'inbox/next.tmp', 'run/first.txt'):
        (slot / stale).unlink(missing_ok=True)
    write_json(slot / 'state.json', {'key': plan.key, 'describe': plan.describe(), 'starter': os.getpid(), 'started': time.time()})
    write_json(slot / 'use.json', {'live': dict(plan.live), 'done': time.time()})
    write_json(slot / 'run/supervise.json', {
        'exe': str(plan.a.exe.resolve()), 'game': str(plan.a.game.resolve()), 'content': [str(c.resolve()) for c in plan.a.content],
        'map': plan.a.map, 'size': plan.size, 'user_cfg': dict(plan.restart, **plan.live), 'wine': str(plan.wine),
        'sur': str(plan.sur), 'idle': plan.a.idle})
    keep = (9,) if os.environ.get('SKHID_CAPTURE_SLOT') else ()
    with open(slot / 'run/supervisor.log', 'ab') as out:
        subprocess.Popen([sys.executable, str(Path(__file__).resolve()), '--supervise', str(slot)], stdin=subprocess.DEVNULL,
                         stdout=out, stderr=subprocess.STDOUT, start_new_session=True, pass_fds=keep)
    log(f'a new game in {slot.name}: {plan.describe()} (up until {plan.a.idle} s without poses)')
    try:
        lines, pictures, outcome = send(plan, slot, first=True)
    finally:
        held.close()
    finish(plan, lines, pictures, outcome, f'{slot / "game/logs"}, {slot / "run"}')


def waiters(kind):
    """Whether a job of the runner's class `kind` waits (a live ticket in its queue)."""
    queue = Path.home() / f'.cache/skhid-heavy/queue/{kind}'
    return any(alive(t.name.rsplit('-', 1)[-1]) for t in queue.glob('*-*'))


def supervise(slot):
    """A session's keeper (detached; holds the runner's capture slot): the display and the game,
    stopped when the game ends, when asked, after its idle time, when the owner's game starts, or
    when another capture waits for a slot (another game in the runner) and this one has had nothing
    to do for CAPTURE_YIELD_S (YIELD_S)."""
    args = read_json(slot / 'run/supervise.json')
    plan = argparse.Namespace(a=argparse.Namespace(exe=Path(args['exe']), game=Path(args['game']),
                                                   content=[Path(c) for c in args['content']], map=args['map']),
                              size=tuple(args['size']), wine=Path(args['wine']), sur=Path(args['sur']))
    game = Game(plan, slot)
    game.work.mkdir(parents=True, exist_ok=True)
    state = read_json(slot / 'state.json', {})
    state['supervisor'] = os.getpid()
    write_json(slot / 'state.json', state)
    reason = 'its supervisor failed'
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(1))
    try:
        game.folder()
        game.prefix(args['user_cfg'])
        game.display()
        client = game.client(slot / 'run/first.txt')
        state.update(wineprefix=str(game.wineprefix), pids=[c.pid for _, c in game.children])
        write_json(slot / 'state.json', state)
        # the replay ends REPLAY_MINUTES after its start: the game goes before it
        until = time.time() + REPLAY_MINUTES * 60 - 600
        while True:
            if 'log' not in state:
                found = game.patches_log()
                if found:
                    state['log'] = found.name[:-len('.log')]
                    write_json(slot / 'state.json', state)
            code = client.poll()
            if code is not None:
                reason = f'the game exited with {code}'
                break
            if (slot / 'stop').exists():
                reason = 'asked to stop'
                break
            if owner_game():
                reason = "the owner's game started"
                break
            idle = time.time() - read_json(slot / 'use.json', {}).get('done', time.time())
            waiting = ('another capture waits for a slot' if idle >= CAPTURE_YIELD_S and waiters('capture') else
                       'another game waits in the runner' if idle >= YIELD_S and waiters('gpu') else None)
            if idle >= args['idle'] or waiting or time.time() > until:
                held = lock(slot / 'request.lock', wait=False)
                if held:
                    reason = f'nothing to do for {idle:.0f} s' + (f', and {waiting}' if waiting else '')
                    break
            time.sleep(.5)
    finally:
        held = lock(slot / 'request.lock', wait=False)
        game.stop()
        state.update(ended=reason, ended_at=time.time())
        write_json(slot / 'state.json', state)
        for stale in ('stop', 'inbox/next.txt'):
            (slot / stale).unlink(missing_ok=True)
        log('session over:', reason)
        if held:
            held.close()


def list_sessions():
    for slot in slots():
        state = read_json(slot / 'state.json', {})
        use = read_json(slot / 'use.json', {})
        if live(state):
            busy = lock(slot / 'request.lock', wait=False)
            doing = (f'nothing to do for {time.time() - use.get("done", time.time()):.0f} s' if busy else
                     'taking a run\'s poses' if state.get('log') else 'starting')
            if busy:
                busy.close()
            print(f'{slot.name}: {state.get("describe")}; {doing}')
        else:
            print(f'{slot.name}: no game ({state.get("ended", "none started")})')


def stop_sessions():
    for slot in slots():
        state = read_json(slot / 'state.json', {})
        if live(state):
            (slot / 'stop').touch()
            log(f'{slot.name}: asked to stop')
            while alive(state.get('supervisor')):
                time.sleep(.2)


def queue(a):
    """This command again, through the runner's capture class, which gives it a slot."""
    if not RUNNER.exists():
        fail(f'no heavy-job runner at {RUNNER}')
    log('waiting for a capture slot (~/.cache/skhid-heavy/run --capture)')
    os.execv(str(RUNNER), [str(RUNNER), '--capture', sys.executable, str(Path(__file__).resolve()), *sys.argv[1:]])


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--map', type=int, help='a maps_dict id (the map, weather and mode)')
    ap.add_argument('--poses', type=Path)
    ap.add_argument('--out', type=Path)
    ap.add_argument('--game', type=Path, default=GAME, help="a game folder: its resources.db* are linked (the owner's install's)")
    ap.add_argument('--exe', type=Path, help='an exe with patch 176')
    ap.add_argument('--content', type=Path, action='append', default=[], help='a resources.db.patch_<n> over them')
    ap.add_argument('--game-data', type=Path, help="server-game-data.db (default: --content's folder's, SRP_GAME_DATA, or built)")
    ap.add_argument('--runtime', type=Path, default=CACHE / 'runtime',
                    help='the old way\'s game folder, Wine prefix and logs (not on /mnt/hdd: Wine needs ":" in names)')
    ap.add_argument('--timeout', type=int, default=900, help='seconds before the game is stopped')
    ap.add_argument('--fresh', action='store_true', help='a game of its own for this run, ended after it (the old way)')
    ap.add_argument('--idle', type=int, default=600, help='seconds a session game waits for more poses before it ends')
    ap.add_argument('--sessions', action='store_true', help='the session games up now')
    ap.add_argument('--stop', action='store_true', help='stops every session game')
    ap.add_argument('--supervise', type=Path, help=argparse.SUPPRESS)
    a = ap.parse_args()
    if a.supervise:
        return supervise(a.supervise)
    if a.sessions:
        return list_sessions()
    if a.stop:
        return stop_sessions()
    for need in ('map', 'poses', 'out', 'exe'):
        if getattr(a, need) is None:
            ap.error(f'--{need} is needed')
    a.runtime = a.runtime.resolve()
    if ' ' in str(a.runtime):
        # Wine quotes an argument with a space and escapes its quotes: the game's
        # own command-line reader then takes the quotes into the replay's path.
        fail('--runtime: a folder without spaces in its path')
    a.out = a.out.resolve()
    a.out.mkdir(parents=True, exist_ok=True)
    plan = Plan(a)
    slot = os.environ.get('SKHID_CAPTURE_SLOT')
    if plan.sessions and not a.fresh:
        if try_session(plan):
            return
        if slot:
            return start_session(plan, slot)
    elif not plan.sessions and not a.fresh:
        log(f'{a.exe.name}: an older patch 176 (no session lines): a game of its own for this run')
    if slot:
        # a capture slot of its own, its runtime too (the prefix made once a slot)
        return run_fresh(plan, SESSIONS / f'slot-{slot}')
    if under_runner():
        # an older command line (run --gpu capture.py): the slot it was given, the old way
        return run_fresh(plan, a.runtime)
    return queue(a)


if __name__ == '__main__':
    main()
