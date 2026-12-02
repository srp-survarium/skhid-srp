"""Convert 0.69d sound resources to 0.26g, preserving source placement, gain and distance curves.

Resources live under v069d so the port can retain its original samples and mix settings.
0.26g has no per-sample pitch reader. Bake pitch into the Vorbis recording and regenerate
its .high.rms envelope. The encoder needs ffmpeg with libsoxr and oggdec (vorbis-tools).
The patched client reads donor room tags. The historical outdoor-only conversion selects
the Rudnya outdoor response while building the pack.
"""
import collections
import concurrent.futures
import hashlib
import importlib.util
import math
import re
import struct
import subprocess
import sys
from pathlib import Path

_spec = importlib.util.spec_from_file_location(
    'config_codec', Path(__file__).resolve().parent.parent / 'lobby-bulb' / 'make_pack.py')
codec = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(codec)
T_BOOL, T_INT, T_FLOAT, T_NAMED, T_INDEXED, T_STR = codec.T_BOOL, codec.T_INT, codec.T_FLOAT, codec.T_NAMED, \
    codec.T_INDEXED, codec.T_STR
serialize = codec.serialize

SEGMENT = 'v069d'
SOUND_PATH = re.compile(r'[a-z0-9_]+(/[a-z0-9_]+)*$')
RES_SINGLE, RES_COMPOSITE, RES_COLLECTION = 256, 257, 258
SINGLE_NAME_MAX = 120
PATH_MAX = 259
ROOM_TAG_MAX = 31
EXE_PRESET = 'default'
COOK_DEFAULTS = {'options': {'volume_k': 1, 'pan_3d': True, 'lp_filter_k': 1, 'spl_value': 60,
                             'spl_preset': EXE_PRESET, 'can_be_displaced': True, 'use_hdr': True}}
RMS_PERIOD = 0.02
# Where each kind of sound file is: (folder, extension).
PLACES = {RES_COMPOSITE: ('sounds/composite/', '.composite_sound'),
          RES_COLLECTION: ('sounds/collections/', '.sound_collection')}
SINGLE = 'sounds/single/'
SPL = 'sounds/spl/'


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def moved(path):
    """A 0.69d sound path at its new place."""
    if not SOUND_PATH.match(path):
        raise ValueError(f'{path!r}: not a sound path of lower-case letters, digits and _')
    return f'{SEGMENT}/{path}'


def preset(name):
    return name if name == EXE_PRESET else f'{SEGMENT}_{name}'


def config_path(kind, name):
    folder, ext = PLACES[kind]
    return f'{folder}{name}{ext}'


def parse(buf):
    """Either build's config as the typed tree."""
    if len(buf) >= 16:
        a = struct.unpack_from('<Q', buf)[0]
        if a & ((1 << 44) - 1) == 16 and (a >> 44) & 0xf in (T_NAMED, T_INDEXED):
            return _compact(buf, 0)
    return codec.parse(buf)


def _compact(buf, off):
    a, b = struct.unpack_from('<QQ', buf, off)
    data, kind, count = a & ((1 << 44) - 1), (a >> 44) & 0xf, a >> 48
    if kind in (T_NAMED, T_INDEXED):
        kids = []
        for k in range(count):
            c = data + 16 * k
            v = _compact(buf, c)
            if kind == T_NAMED:
                name_at = struct.unpack_from('<Q', buf, c + 8)[0] & ((1 << 48) - 1)
                kids.append((bytes(buf[name_at:buf.index(b'\0', name_at)]).decode('cp1251'), v))
            else:
                kids.append(v)
        return (kind, kids)
    if kind == T_STR:
        return (kind, bytes(buf[data:data + count - 1]).decode('cp1251'))
    if kind > T_STR:
        return (kind, list(struct.unpack_from('<%df' % (kind - 4), buf, data)))
    if kind in (T_BOOL, T_INT, T_FLOAT):
        return (kind, data & 0xffffffff)
    raise ValueError(f'config value type {kind} at {off}')


def plain(value):
    """The typed tree as Python values: dicts, lists, ints, floats, bools, strings, vectors as lists."""
    t, v = value
    if t == T_NAMED:
        return {k: plain(x) for k, x in v}
    if t == T_INDEXED:
        return [plain(x) for x in v]
    if t == T_INT:
        return struct.unpack('<i', struct.pack('<I', v))[0]
    if t == T_FLOAT:
        return struct.unpack('<f', struct.pack('<I', v))[0]
    if t == T_BOOL:
        return bool(v)
    return v


def typed(value):
    """A Python value as the typed tree (ints, floats, bools, strings, dicts, lists)."""
    if isinstance(value, bool):
        return (T_BOOL, int(value))
    if isinstance(value, int):
        return (T_INT, value & 0xffffffff)
    if isinstance(value, float):
        return (T_FLOAT, struct.unpack('<I', struct.pack('<f', value))[0])
    if isinstance(value, str):
        return (T_STR, value)
    if isinstance(value, dict):
        return (T_NAMED, [(k, typed(v)) for k, v in value.items()])
    if isinstance(value, list):
        return (T_INDEXED, [typed(v) for v in value])
    raise TypeError(value)


class Files:
    """A folder of one build's files at their game paths; remembers the sha256 of each file read."""

    def __init__(self, root):
        self.root = Path(root)
        self.read_sha = {}

    def has(self, path):
        return (self.root / path).is_file()

    def bytes(self, path):
        f = self.root / path
        if not f.is_file():
            raise SystemExit(f'{self.root}: no {path}')
        data = f.read_bytes()
        self.read_sha[path] = sha256(data)
        return data

    def config(self, path):
        return parse(self.bytes(path))

    def digest(self):
        """The sha256 of the list of every file read and its sha256 (a line each, sorted)."""
        text = ''.join(f'{p}\t{h}\n' for p, h in sorted(self.read_sha.items()))
        return sha256(text.encode())


def run(args, data):
    done = subprocess.run(args, input=data, capture_output=True)
    if done.returncode:
        sys.exit(f"{' '.join(args)}: {done.stderr.decode(errors='replace')}")
    return done.stdout


def tools():
    """The versions of the programs that make a pitched sample."""
    def first_line(args):
        done = subprocess.run(args, capture_output=True, text=True)
        return (done.stdout + done.stderr).strip().split('\n')[0].split(' Copyright')[0]
    return ', '.join(first_line(args) for args in (['oggdec', '--version'], ['ffmpeg', '-version']))


def vorbis_head(ogg):
    """(channels, rate, nominal bit rate) of an Ogg Vorbis file's identification header."""
    at = ogg.find(b'\x01vorbis')
    _, channels, rate, _, nominal, _ = struct.unpack_from('<IBIiii', ogg, at + 7)
    return channels, rate, nominal


def frames(ogg):
    """An Ogg Vorbis stream's length in sample frames: its last page's granule position."""
    return struct.unpack_from('<q', ogg, ogg.rfind(b'OggS') + 6)[0]


def decoded(ogg):
    """A sample's PCM as the game has it (libvorbisfile: 16 bits, the stream's stated length)."""
    pcm = run(['oggdec', '-Q', '-R', '-o', '-', '-'], ogg)
    if len(pcm) != 2 * vorbis_head(ogg)[0] * frames(ogg):
        sys.exit(f'oggdec gave {len(pcm)} bytes of a stream of {frames(ogg)} frames')
    return pcm


def pitched(ogg, pitch):
    """The sample played at `pitch` x its frequency, at its own rate and channels."""
    channels, rate, _ = vorbis_head(ogg)
    return run(['ffmpeg', '-nostdin', '-hide_banner', '-v', 'error', '-f', 's16le', '-ar', str(round(rate * pitch)),
                '-ac', str(channels), '-i', 'pipe:0', '-af', f'aresample={rate}:resampler=soxr', '-c:a', 'libvorbis',
                '-q:a', '10', '-map_metadata', '-1', '-fflags', '+bitexact', '-flags:a', '+bitexact',
                '-f', 'ogg', 'pipe:1'], decoded(ogg))


def rms_cache(ogg):
    """The .high.rms of an Ogg: its first channel's RMS of each 0.02 s window (the docstring)."""
    channels, rate, _ = vorbis_head(ogg)
    pcm = decoded(ogg)
    samples = struct.unpack(f'<{len(pcm) // 2}h', pcm)[::channels]
    window = int(rate * RMS_PERIOD)
    f32 = struct.Struct('<f')
    values = []
    for start in range(0, len(samples), window):
        part = samples[start:start + window]
        total = 0.0
        for s in part:
            v = f32.unpack(f32.pack(s / 32768))[0]
            total = f32.unpack(f32.pack(total + f32.unpack(f32.pack(v * v))[0]))[0]
        values.append(math.sqrt(f32.unpack(f32.pack(total / len(part)))[0]))
    return struct.pack(f'<fII{len(values)}f', RMS_PERIOD, len(samples) * 1000 // rate, len(values), *values)


def rms_values(rms):
    """A .high.rms: (its length in ms, its windows' values)."""
    period, ms, n = struct.unpack_from('<fII', rms)
    if abs(period - RMS_PERIOD) > 1e-9 or len(rms) != 12 + 4 * n:
        raise ValueError('not a .high.rms of 0.02 s windows')
    return ms, struct.unpack_from(f'<{n}f', rms, 12)


def _baked(job):
    """A pitched sample's audio as the pack has it: (.high.ogg, .high.rms)."""
    ogg = pitched(*job)
    return ogg, rms_cache(ogg)


class Port:
    """The pack's files, each made of the 0.69d file of its name: `composite`, `collection` and
    `single` take a 0.69d sound and all it reaches; `finish` bakes the pitched samples and adds the
    presets."""

    def __init__(self, donor, previous=None, fallback_room=None):
        self.donor = donor
        self.previous = previous
        self.fallback_room = fallback_room
        self.files = {}
        self.presets = set()
        self.baked = collections.Counter()
        self.bare = []      # samples without .raw_options in 0.69d
        self.to_bake = {}   # sample -> (its .high.ogg, its pitch)
        self.singles = set()

    def add(self, path, data):
        if len(path) + len('resources/') > PATH_MAX:
            raise SystemExit(f'{path}: over {PATH_MAX} bytes with resources/')
        if self.files.get(path, data) != data:
            raise SystemExit(f'{path}: two contents')
        self.files[path] = data

    def sound(self, kind, name):
        if kind == RES_COMPOSITE:
            self.composite(name)
        elif kind == RES_COLLECTION:
            self.collection(name)
        elif kind == RES_SINGLE:
            self.single(name)
        else:
            raise SystemExit(f'{name}: resource type {kind}')

    def single(self, name):
        if name in self.singles:
            return
        self.singles.add(name)
        if len(moved(name)) > SINGLE_NAME_MAX:
            raise SystemExit(f'{moved(name)}: a sample name over {SINGLE_NAME_MAX} bytes')
        base, new = SINGLE + name, SINGLE + moved(name)
        if self.previous is not None and self.previous.has(new + '.high.ogg'):
            for ext in ('.raw_options', '.high.ogg', '.high.rms'):
                self.add(new + ext, self.previous.bytes(new + ext))
            options = plain(parse(self.files[new + '.raw_options']))['options']
            curve = options.get('spl_preset', EXE_PRESET)
            if curve != EXE_PRESET:
                if not curve.startswith(SEGMENT + '_'):
                    raise ValueError(f'{name}: unexpected converted preset {curve}')
                self.presets.add(curve.removeprefix(SEGMENT + '_'))
            return
        pitch = 1.0
        if self.donor.has(base + '.raw_options'):
            tree = self.donor.config(base + '.raw_options')
            table = dict(tree[1])['options']
            pitch = plain(dict(table[1]).get('pitch', (T_FLOAT, 0x3f800000)))
            fields = []
            for key, value in table[1]:
                if key == 'pitch':
                    continue
                if key == 'spl_preset':
                    self.presets.add(value[1])
                    value = (T_STR, preset(value[1]))
                fields.append((key, value))
            table[1][:] = fields
            self.add(new + '.raw_options', serialize(tree))
        else:
            self.bare.append(name)
            self.add(new + '.raw_options', serialize(typed(COOK_DEFAULTS)))
        ogg, rms = self.donor.bytes(base + '.high.ogg'), self.donor.bytes(base + '.high.rms')
        rms_values(rms)
        if pitch != 1:
            self.baked[round(pitch, 3)] += 1
            self.to_bake[name] = (ogg, pitch)
        else:
            self.add(new + '.high.ogg', ogg)
            self.add(new + '.high.rms', rms)

    def _items(self, kind, name, key, nested):
        if config_path(kind, moved(name)) in self.files:
            return
        converted = config_path(kind, moved(name))
        already_converted = self.previous is not None and self.previous.has(converted)
        tree = self.previous.config(converted) if already_converted else self.donor.config(config_path(kind, name))
        config = dict(dict(tree[1])[key][1])
        items = config['sound_items']
        if self.fallback_room is not None and any('sound_environment' in dict(item[1]) for item in items[1]):
            if plain(config.get('use_master_layer_index', (T_BOOL, 0))):
                raise ValueError(f'{name}: selecting a room would change the master layer')
            items[1][:] = [item for item in items[1] if dict(item[1]).get('sound_environment', (T_STR, self.fallback_room))[1]
                           == self.fallback_room]
            if not items[1]:
                raise ValueError(f'{name}: no sound for the 0.26g outdoor response')
            for item in items[1]:
                item[1][:] = [(field, value) for field, value in item[1] if field != 'sound_environment']
        for k, item in enumerate(items[1]):
            fields = dict(item[1])
            inner = plain(fields.get('resource_type', (T_INT, RES_SINGLE)))
            if inner not in nested:
                raise SystemExit(f'{name}: an item of resource type {inner}')
            tag = fields.get('sound_environment')
            if tag is not None and len(tag[1].encode()) > ROOM_TAG_MAX:
                raise SystemExit(f'{name}: the room tag {tag[1]!r} is over {ROOM_TAG_MAX} bytes')
            child = fields['filename'][1]
            if already_converted:
                if not child.startswith(SEGMENT + '/'):
                    raise ValueError(f'{name}: unprefixed dependency {child}')
                child = child.removeprefix(SEGMENT + '/')
            self.sound(inner, child)
            items[1][k] = (T_NAMED, [(field, (T_STR, moved(child)) if field == 'filename' else value)
                                     for field, value in item[1]])
        self.add(config_path(kind, moved(name)), serialize(tree))

    def collection(self, name):
        # 0.26g's collection cook takes every item for a single.
        self._items(RES_COLLECTION, name, 'collection', (RES_SINGLE,))

    def composite(self, name):
        self._items(RES_COMPOSITE, name, 'composite_sound', (RES_SINGLE, RES_COMPOSITE, RES_COLLECTION))

    def finish(self):
        """The pitched samples' audio (ffmpeg, a process a core) and the presets' curves."""
        names = sorted(self.to_bake)
        with concurrent.futures.ProcessPoolExecutor() as pool:
            for name, (ogg, rms) in zip(names, pool.map(_baked, (self.to_bake[n] for n in names), chunksize=8)):
                self.add(SINGLE + moved(name) + '.high.ogg', ogg)
                self.add(SINGLE + moved(name) + '.high.rms', rms)
        for name in sorted(self.presets - {EXE_PRESET}):
            path = f'{SPL}{preset(name)}.spl'
            if self.previous is not None and self.previous.has(path):
                data = self.previous.bytes(path)
            else:
                data = serialize(self.donor.config(f'{SPL}{name}.spl'))
            self.add(path, data)

    def digest(self):
        """The sha256 of the list of the pack's files and their sha256 (a line each, sorted)."""
        return sha256(''.join(f'{p}\t{sha256(d)}\n' for p, d in sorted(self.files.items())).encode())

    def write(self, out):
        for path, data in self.files.items():
            (out / 'files' / path).parent.mkdir(parents=True, exist_ok=True)
            (out / 'files' / path).write_bytes(data)
