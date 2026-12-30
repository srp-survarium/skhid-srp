#!/usr/bin/env python3
"""Run patch 269 (rust/patches/src/room_acoustics.rs, the room acoustics,
../docs/notes/room-acoustics.md) in the default build on made-up game objects.

    python check_room_acoustics_026g.py <original survarium.exe> [--patched <exe>]

Requires Python `unicorn`. The exe's sections are loaded as they are, the arena
with them; the config lookups (0xF6B10, 0xF6C00) and the emit's square root are
the game's own code. Stubs: query_resources (0xE5B60, its requests recorded),
the emit's listener and proxy positions (0x57560, 0x5C1F0), the items' sounds
(their vtables: the propagator emitter, its play recorded), GetCurrentThreadId
and the log's kernel32. Checked:

- the cook's item site: an item's `sound_environment` numbered (the outdoors'
  "default" 1, the unzoned map's "rudnya_outdoor" 2, the others from 3 in the
  order first read, the same name the same number), an item without one 0; the
  hook returns to its span's end with the registers as they were;
- composite_sound::emit_sound_propagators (0x63D60) run whole, in the original
  and the patched exe, on a composite of an untagged, a `school_class`, a
  `default` and a `rudnya_outdoor` item: the original plays all four wherever;
  the patched exe, on a map with no zones, the untagged and `rudnya_outdoor`
  ones (the whole map is that room: room-acoustics.md); with a map's zones (its client project's
  `srp_sound_environments` read at project.insert), a placed sound in the
  classroom's box plays the untagged and the classroom's, one outside it the
  untagged and `default` (0.69d's room where no zone is), one in the floor below the box the classroom's (the
  ray up meets the box from below, as 0.69d's two-sided faces); a hud sound
  the listener's room's;
- 0.69d's force_mono: a proxy's first emit (sound_scene.emit, 0x5D000) keeps with the proxy (its
  byte +8Ch) whether its stereo samples are forced to mono: a placed sound in a `force_mono`
  environment, the listener in another room (outdoors, or another geometry of that environment);
  not a hud sound, not from the listener's own room, not from a room without the flag; a looped
  proxy's repeat leaves the byte. The mixer from its 3D gains (notify_listener2 0x5C3D1, after
  calculate_3d_pan) to past its matrix site (0x5C6C9): the original and a proxy not forced give a
  stereo sample [max(0.25, left), 0, 0, max(0.25, right)], a forced one [max(0.25, left), 0,
  max(0.25, right), 0] (0.69d's 0x20062B93B); a mono sample's matrix is not touched;
- the listener (game_world.listener): the camera's position without a living
  local player; entering the classroom asks its bed (a class 256 query of its
  path) after the beds' four scenes (class 38), the hall asks the hall's, back
  outdoors asks nothing;
- SKHID_ROOM_LOG: off, no room lines; on (read as a map with zones loads), each room the
  listener enters and a room's first item played, once;
- the project's removal: no zones again (a placed sound in the box plays as
  on an unzoned map), the map's data with a wrong version, or with a `force_mono` environment
  whose meshes name no geometry, refused and logged.
"""
import argparse
import struct
import sys
import zlib

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI,
                               UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EIP)

import patch_026g as base

ITEM_READ, ITEM_READ_SPAN = 0x60B14, 8
EMIT = 0x63D60
LISTENER, LISTENER_SPAN = 0x1F7642, 6
INSERT, INSERT_SPAN = 0x285750, 6
REMOVED = 0x285614
EMIT_PROXY, EMIT_PROXY_SPAN = 0x5D000, 7
MATRIX, MATRIX_SPAN = 0x5C6C2, 7
PANNED = 0x5C3D1                        # notify_listener2 after calculate_3d_pan: the gains at esp+44h, esp+48h
QUERY, LISTENER_POSITION, PROXY_POSITION = 0xE5B60, 0x57560, 0x5C1F0
THREAD_SLOT = 0x870118
CREATE_FILE_SLOT, WRITE_FILE_SLOT, CLOSE_SLOT = 0x870048, 0x870108, 0x870040
ENVIRONMENT_SLOT = 0x8701B4             # GetEnvironmentVariableA (stdcall 3)
HEAP, STUBS, STACK = 0x30000000, 0x31000000, 0x32000000
CONFIGS, TEXTS = HEAP + 0x40000, HEAP + 0x80000
GAME, WORLD, USER, GAME_WORLD, PROJECT, BINARY, PHYSICS, PROXY = (HEAP + 0x10000 + 0x2000 * i for i in range(8))
ORDER, PROPAGATOR, VOICE = (HEAP + 0x20000 + 0x1000 * i for i in range(3))
COMPOSITE, ITEMS, SOUNDS = HEAP + 0x30000, HEAP + 0x31000, HEAP + 0x32000
GET_EMITTER, PLAY = STUBS + 0x100, STUBS + 0x110
DONE = STUBS + 0xF00
REGS = (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_EDI,
        UC_X86_REG_EBP)

failed = 0


def check(ok, what):
    global failed
    failed += not ok
    print(f"  {'ok' if ok else 'FAIL'}  {what}")


class Game:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at in (HEAP, STUBS, STACK - 0x100000):
            emu.mem_map(at, 0x100000, UC_PROT_ALL)
        self.word(THREAD_SLOT, STUBS + 0x80)
        emu.mem_write(STUBS + 0x80, b"\xB8\x01\x00\x00\x00\xC3")
        self.logged = b""
        for slot, stub, code in ((CREATE_FILE_SLOT, STUBS + 0x90, b"\xB8\x07\x00\x00\x00\xC2\x1C\x00"),
                                 (WRITE_FILE_SLOT, STUBS + 0xA0, b"\xB8\x01\x00\x00\x00\xC2\x14\x00"),
                                 (CLOSE_SLOT, STUBS + 0xB0, b"\xB8\x01\x00\x00\x00\xC2\x04\x00")):
            self.word(slot, stub)
            emu.mem_write(stub, code)
        emu.hook_add(UC_HOOK_CODE, self.write_file, begin=STUBS + 0xA0, end=STUBS + 0xA0)
        self.environment = {}
        self.word(ENVIRONMENT_SLOT, STUBS + 0xC0)
        emu.mem_write(STUBS + 0xC0, b"\xC2\x0C\x00")
        emu.hook_add(UC_HOOK_CODE, self.getenv, begin=STUBS + 0xC0, end=STUBS + 0xC0)
        emu.mem_write(GET_EMITTER, b"\x8B\xC1\xC3")              # mov eax,ecx / ret: the sound is its emitter
        emu.mem_write(PLAY, b"\xC2\x10\x00")                     # ret 10h
        emu.hook_add(UC_HOOK_CODE, self.played, begin=PLAY, end=PLAY)
        for stub in (QUERY, LISTENER_POSITION, PROXY_POSITION):
            emu.hook_add(UC_HOOK_CODE, self.stub, begin=stub, end=stub)
        self.texts, self.configs = TEXTS, CONFIGS
        self.queries, self.plays = [], []
        self.listener = self.source = (0.0, 0.0, 0.0)
        # the game: its sound world and its logic user; no network client
        self.word(GAME + 0x5350, WORLD)
        self.word(WORLD + 0xB0, USER)
        self.word(GAME_WORLD + 0x9C, GAME)
        # a project: its binary config, its scene, physics
        self.word(PROJECT + 0x17C, BINARY)
        self.word(PROJECT + 0x180, HEAP + 0x3F000)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at, size=4):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0] if size == 4 else bytes(self.emu.mem_read(at, size))

    def text(self, at):
        return bytes(self.emu.mem_read(at, 96)).split(b"\0")[0].decode()

    def put_text(self, text):
        at = self.texts
        self.emu.mem_write(at, text.encode() + b"\0")
        self.texts += (len(text) + 16) & ~15
        return at

    def cfg(self, value):
        """A loaded binary config node of `value` (records of 24 bytes: data, name, CRC, type, count; a
        table's children sorted by CRC, as cfg_child's binary search needs; a list's in their order,
        unnamed): its record's address."""
        at = self.configs
        self.configs += 24
        self.record(at, "", value)
        return at

    def record(self, at, key, value):
        crc = zlib.crc32(key.encode())
        name = self.put_text(key)
        if isinstance(value, dict):
            kids = sorted(((zlib.crc32(k.encode()), k, v) for k, v in value.items()))
            first = self.configs
            self.configs += 24 * len(kids)
            for i, (_, k, v) in enumerate(kids):
                self.record(first + 24 * i, k, v)
            head = struct.pack("<QQIHH", first if kids else 0, name, crc, 3, len(kids))
        elif isinstance(value, list):
            first = self.configs
            self.configs += 24 * len(value)
            for i, kid in enumerate(value):
                self.record(first + 24 * i, "", kid)
            head = struct.pack("<QQIHH", first if value else 0, name, crc, 4, len(value))
        elif isinstance(value, bool):
            head = struct.pack("<QQIHH", int(value), name, crc, 0, 0)
        elif isinstance(value, str):
            head = struct.pack("<QQIHH", self.put_text(value), name, crc, 5, len(value) + 1)
        elif isinstance(value, float):
            head = struct.pack("<fIQIHH", value, 0, name, crc, 2, 0)
        else:
            head = struct.pack("<QQIHH", value, name, crc, 1, 0)
        self.emu.mem_write(at, head)

    def write_file(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.logged += self.read(self.read(sp + 8), self.read(sp + 12))

    def getenv(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        value = self.environment.get(self.text(self.read(sp + 4)), "")
        if value and len(value) < self.read(sp + 12):
            emu.mem_write(self.read(sp + 8), value.encode() + b"\0")
        emu.reg_write(UC_X86_REG_EAX, len(value))

    def played(self, emu, *_):
        self.plays.append(SOUNDS_OF.index(emu.reg_read(UC_X86_REG_ECX)))

    def stub(self, emu, address, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        if address == QUERY:              # eax requests, ecx count
            requests, count = emu.reg_read(UC_X86_REG_EAX), emu.reg_read(UC_X86_REG_ECX)
            self.queries.append((self.text(self.read(requests)), self.read(requests + 4), count))
        else:                             # eax the scene or proxy, esi out: eax out
            out = emu.reg_read(UC_X86_REG_ESI)
            emu.mem_write(out, struct.pack("<3f", *(self.listener if address == LISTENER_POSITION else self.source)))
            emu.reg_write(UC_X86_REG_EAX, out)
        emu.reg_write(UC_X86_REG_ESP, sp + 4)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def site(self, at, stop, regs, frame=b"", changed=lambda sp: {}):
        """Runs a lohook site to `stop`: the registers come back as given but those its replayed span
        changes (`changed`, from the site's ESP: {register: value}, ESP among them when it moves)."""
        sp = STACK - 0x8000
        self.emu.mem_write(sp, frame + bytes(0x100))
        given = dict(zip(REGS, (0x0A0A0A0A, 0x0B0B0B0B, 0x0C0C0C0C, 0x0D0D0D0D, 0x05050505, 0x0E0E0E0E,
                                0x0019FF00)))
        given.update(regs)
        for reg, value in given.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(at, stop, count=5_000_000)
        expect = {**given, UC_X86_REG_ESP: sp, **changed(sp)}
        return {r: self.emu.reg_read(r) for r in expect} == expect

    def sample_pan(self, name, options):
        frame = bytearray(0x84)
        frame[0x24] = 1
        frame[0x28:0x40] = self.emu.mem_read(self.cfg(options), 24)
        frame.extend(name.encode() + b"\0")
        kept = self.site(0x6144E, 0x61454, {UC_X86_REG_EBX: BINARY}, bytes(frame),
                         lambda sp: {UC_X86_REG_EAX: BINARY + 0xD0})
        assert kept
        return self.emu.mem_read(STACK - 0x8000 + 0x24, 1)[0]

    def item_room(self, tag):
        """The cook's item site on an item of `tag` (None: no sound_environment): the room byte it keeps."""
        item = {"filename": "x", "enabled": 1} if tag is None else {"filename": "x", "sound_environment": tag}
        sp = STACK - 0x8000
        # the span: mov esi,[esp+24h] (0 here) / lea ecx,[esp+44h]
        kept = self.site(ITEM_READ, ITEM_READ + ITEM_READ_SPAN, {UC_X86_REG_EBX: self.cfg(item)},
                         bytes(0x55) + b"\xEE", lambda sp: {UC_X86_REG_ESI: 0, UC_X86_REG_ECX: sp + 0x44})
        return kept, self.emu.mem_read(sp + 0x55, 1)[0]

    def emit(self, rooms, source, hud=False, keep_proxy=False):
        """emit_sound_propagators on a composite of items with these room bytes: which items played."""
        self.source = source
        if not keep_proxy:
            self.emu.mem_write(PROXY, bytes(0x100))
        self.word(PROXY + 0x68, HEAP + 0x3E000)
        self.word(PROXY + 0x80, 3 if hud else 0)
        for i, room in enumerate(rooms):
            self.emu.mem_write(ITEMS + 0x18 * i, struct.pack("<IIIffBBH", SOUNDS_OF[i], 0, 0, 0.0, 2000.0, 1,
                                                              room, 0))
        self.emu.mem_write(COMPOSITE, struct.pack("<IHHIII", 0, 0xFFFF, 0, ITEMS, ITEMS + 0x18 * len(rooms), 1))
        sp = STACK - 0x8000
        self.emu.mem_write(sp, struct.pack("<IIIII", DONE, PROXY, 0, 0, 0))
        self.emu.reg_write(UC_X86_REG_ECX, COMPOSITE)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.plays = []
        self.emu.emu_start(EMIT, DONE, count=5_000_000)
        assert self.emu.reg_read(UC_X86_REG_ESP) == sp + 0x14, "ret 10h"
        return self.plays

    def first_emit(self, source, hud=False, repeat=False, keep_proxy=False):
        """The emit site on a proxy at `source` whose force_mono byte is 77h: the registers as the span
        leaves them, and the byte after."""
        self.source = source
        if not keep_proxy:
            self.emu.mem_write(PROXY, bytes(0x100))
        self.word(PROXY + 0x70, 0x0E0E1770)             # its emitter: what the span reads
        self.word(PROXY + 0x80, 3 if hud else 0)
        self.emu.mem_write(PROXY + 0x8C, b"\x77")
        self.emu.mem_write(ORDER, bytes(0x30))
        self.word(ORDER + 0x20, PROXY)
        self.emu.mem_write(ORDER + 0x28, bytes([repeat]))
        # the span: mov edx,[ebx+70h] / push esi / push edi / mov edi,ecx
        kept = self.site(EMIT_PROXY, EMIT_PROXY + EMIT_PROXY_SPAN, {UC_X86_REG_EBX: PROXY, UC_X86_REG_EAX: ORDER}, b"",
                         lambda sp: {UC_X86_REG_EDX: 0x0E0E1770, UC_X86_REG_EDI: 0x0C0C0C0C, UC_X86_REG_ESP: sp - 8})
        return kept, self.emu.mem_read(PROXY + 0x8C, 1)[0]

    def quiet_step_proxy(self, foot, listener):
        player, boots, manager, scene, args = (HEAP + 0x90000 + i * 0x1000 for i in range(5))
        self.word(player + 0x6B8, player + 0x800)
        self.word(manager + 4, GAME_WORLD)
        self.word(GAME_WORLD + 0x94, scene)
        self.emu.mem_write(scene + 0x2FA, b"\x01")
        config = self.cfg({"parameters": {"srp_quiet_steps_modifier": 0.15}})
        self.site(0x33EAA0, 0x33EAAA, {}, struct.pack("<III", DONE, boots, config))
        self.word(boots + 0x250, boots + 0x900)           # its inventory, whose holder is the player
        self.word(boots + 0x900 + 0x174, player + 0x108)
        self.site(0x33F3A0, 0x33F439, {UC_X86_REG_EDI: boots})
        self.word(args + 4, 0x23FC31)  # landing's call, saved EDI its player
        self.listener = listener
        frame = bytearray(0x60)
        struct.pack_into("<I", frame, 4, player)
        struct.pack_into("<3f", frame, 0x34, *foot)
        get_user = STUBS + 0x700
        self.emu.mem_write(get_user, b"\xc3")
        self.word(scene + 8, get_user)
        sp = STACK - 0x8000
        self.site(0x248BEC, 0x248BF2, {UC_X86_REG_ESI: manager, UC_X86_REG_EBP: args,
                                      UC_X86_REG_EDX: sp + 0x34, UC_X86_REG_EAX: scene}, bytes(frame))
        position = self.read(sp - 4)
        shifted = struct.unpack("<3f", self.emu.mem_read(position, 12))
        self.word(args + 0xC, position)
        self.site(0x658D3, 0x658D8, {UC_X86_REG_EBX: PROXY, UC_X86_REG_EBP: args})
        return shifted

    def voice(self, forced):
        """A propagator with a voice, of a proxy with this force_mono byte."""
        self.emu.mem_write(PROXY, bytes(0x100))
        self.emu.mem_write(PROXY + 0x8C, bytes([forced]))
        self.emu.mem_write(PROPAGATOR, bytes(0x50))
        self.word(PROPAGATOR + 4, VOICE)
        self.word(PROPAGATOR + 8, PROXY)
        self.emu.mem_write(VOICE, bytes(0x40))

    def mix(self, forced, left, right):
        """notify_listener2 for a stereo sample, from its 3D gains to past its matrix site: the matrix."""
        self.voice(forced)
        frame = bytearray(0x100)
        frame[0x13] = 2
        frame[0x44:0x4C] = struct.pack("<2f", left, right)
        frame[0x4C:0x5C] = struct.pack("<4f", 9.0, 9.0, 9.0, 9.0)
        sp = STACK - 0x8000
        self.emu.mem_write(sp, bytes(frame))
        self.emu.reg_write(UC_X86_REG_EDI, PROPAGATOR)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(PANNED, MATRIX + MATRIX_SPAN, count=5_000_000)
        assert self.emu.reg_read(UC_X86_REG_ESP) == sp
        return struct.unpack("<4f", self.emu.mem_read(sp + 0x4C, 16))

    def unpanned_stereo(self, forced, pan):
        """Start at the engine's per-sample switch on a placed proxy."""
        self.voice(forced)
        sample = HEAP + 0x3E000
        self.emu.mem_write(sample + 0x10, bytes([pan]))
        self.emu.reg_write(UC_X86_REG_EDX, sample)
        self.emu.reg_write(UC_X86_REG_EDI, PROPAGATOR)
        self.emu.reg_write(UC_X86_REG_ECX, 2)
        sp = STACK - 0x8000
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(0x5C35D, MATRIX + MATRIX_SPAN, count=5_000_000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == MATRIX + MATRIX_SPAN
        return struct.unpack("<4f", self.emu.mem_read(sp + 0x4C, 16))

    def matrix_site(self, forced, channels, matrix):
        """The matrix site alone on a sample of `channels`: the registers kept, and the matrix after."""
        self.voice(forced)
        frame = bytearray(0x5C)
        frame[0x13] = channels
        frame[0x4C:0x5C] = struct.pack("<4f", *matrix)
        # the span: mov edx,[edi+4] / cmp byte [edx+24h],0
        kept = self.site(MATRIX, MATRIX + MATRIX_SPAN, {UC_X86_REG_EDI: PROPAGATOR}, bytes(frame),
                         lambda sp: {UC_X86_REG_EDX: VOICE})
        return kept, struct.unpack("<4f", self.emu.mem_read(STACK - 0x8000 + 0x4C, 16))

    def insert(self, root):
        self.word(BINARY + 0x108, self.cfg(root))
        # the span: push ebp / mov ebp,esp / and esp,-8
        return self.site(INSERT, INSERT + INSERT_SPAN, {UC_X86_REG_ECX: PROJECT}, struct.pack("<II", DONE, PHYSICS),
                         lambda sp: {UC_X86_REG_EBP: sp - 4, UC_X86_REG_ESP: (sp - 4) & ~7})

    def frame(self, camera):
        self.emu.mem_write(GAME_WORLD + 0x3C, struct.pack("<3f", *camera))
        self.queries = []
        # the span: lea ecx,[esi+1Ch] / lea edx,[esi+2Ch]
        kept = self.site(LISTENER, LISTENER + LISTENER_SPAN, {UC_X86_REG_ESI: GAME_WORLD}, b"",
                         lambda sp: {UC_X86_REG_ECX: GAME_WORLD + 0x1C, UC_X86_REG_EDX: GAME_WORLD + 0x2C})
        return kept, self.queries


# each item's sound: an object whose vtable's +1Ch gives its emitter (itself), whose
# vtable's first slot plays it
SOUNDS_OF = [SOUNDS + 0x40 * i for i in range(4)]


def sounds(game):
    for sound in SOUNDS_OF:
        game.word(sound, sound + 0x20)
        game.word(sound + 0x20, PLAY)
        game.word(sound + 0x20 + 0x1C, GET_EMITTER)


def zones(version=1, geometry=True):
    """A map's data: two classrooms of one `force_mono` environment (two geometries of it, 20 m apart)
    and a hall of another, without the flag."""
    box = {"kind": 1, "x": 0.0, "y": 5.0, "z": 0.0, "hx": 4.0, "hy": 1.5, "hz": 4.0,
           "r00": 1.0, "r01": 0.0, "r02": 0.0, "r10": 0.0, "r11": 1.0, "r12": 0.0, "r20": 0.0, "r21": 0.0, "r22": 1.0}
    hall, second = dict(box, x=20.0), dict(box, z=20.0)
    classes = {"m0": dict(box, geometry=0), "m1": dict(second, geometry=1)} if geometry else {"m0": box, "m1": second}
    return {"srp_sound_environments": {
        "version": version,
        "environments": {
            "class": {"room": "school_class", "ambient_sound_type": 258, "force_mono": True, "ambient_sound": "scapes/rooms_069d/test_class",
                      "fade_in": 250, "fade_out": 300, "meshes": classes},
            "hall": {"room": "school_hall", "ambient_sound_type": 257, "ambient_sound": "scapes/rooms_069d/test_hall", "fade_in": 200,
                     "fade_out": 200, "meshes": {"m0": hall}},
        }}}


def f32(*values):
    return struct.unpack(f"<{len(values)}f", struct.pack(f"<{len(values)}f", *values))


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("original")
    parser.add_argument("--patched", help="use this prebuilt client image")
    args = parser.parse_args()
    original = open(args.original, "rb").read()
    if args.patched:
        built = open(args.patched, "rb").read()
    else:
        code = open(base.default_bin("section"), "rb").read()
        built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    old, new = Game(original), Game(bytes(built))
    for game in (old, new):
        sounds(game)

    for name, options, expected in (
        ("v069d/foliage", {"pan_3d": False}, 0), ("v069d/soil", {"pan_3d": True}, 1),
        ("v069d/absent", {}, 1), ("v", {"pan_3d": False}, 1), ("stock/soil", {"pan_3d": False}, 1),
    ):
        check(old.sample_pan(name, options) == 1 and new.sample_pan(name, options) == expected,
              f"{name}, {options}: cooked positional pan {expected}")

    pan = new.sample_pan("v069d/foliage", {"pan_3d": False})
    check(new.unpanned_stereo(False, pan) == (1, 0, 0, 1), "placed non-panned sample keeps its stereo image")
    check(new.unpanned_stereo(True, pan) == (1, 0, 1, 0), "the cross-room rule still selects its left channel")

    print("the cook's items:")
    kept, class_byte = new.item_room("school_class")
    check(kept, "the item site returns with the registers as they were")
    check(class_byte == 3, f"school_class numbered 3 (got {class_byte})")
    check(new.item_room("school_class")[1] == class_byte, "the same name, the same number")
    check(new.item_room("default")[1] == 1, "default is 1, the outdoors'")
    check(new.item_room("rudnya_outdoor")[1] == 2, "rudnya_outdoor is 2, the unzoned map's")
    check(new.item_room(None)[1] == 0, "an item without sound_environment: 0 (written over the stack's byte)")
    check(new.item_room("")[1] == 0, "an empty tag: none")
    hall_byte = new.item_room("school_hall")[1]
    check(hall_byte == 4, "school_hall numbered 4")

    rooms = [0, class_byte, 1, 2]              # untagged, school_class, default, rudnya_outdoor
    inside, outside, below = (1.0, 4.5, 1.0), (30.0, 0.0, 30.0), (1.0, 0.0, 1.0)
    print("the composite filter:")
    check(old.emit(rooms, inside) == [0, 1, 2, 3], "the original plays every item")
    check(new.emit(rooms, inside) == [0, 3], "no map's zones: untagged and rudnya_outdoor, the unzoned map's room")
    check(new.emit(rooms, inside, hud=True) == [0, 3], "a hud sound there: the same room")
    check(new.insert({"name": "x"}), "a project without zones inserted")
    check(new.emit(rooms, inside) == [0, 3], "still none")
    check(new.insert(zones()), "the map's project inserted, its registers kept")
    check(b"sound environments: 2, their meshes: 3" in new.logged, "the map's counts logged")
    check(new.emit(rooms, inside) == [0, 1], "a placed sound in the classroom: untagged and school_class")
    check(new.emit(rooms, outside) == [0, 2], "one outside every zone: untagged and default")
    check(new.emit(rooms, below) == [0, 1], "one under the box: the ray meets its floor, the classroom")
    check(new.emit(rooms, inside, hud=True) == [0, 2], "a hud sound: the listener's room, outdoors yet")

    # The foot is inside the room but the listener-dependent quiet position
    # crosses its wall at x=4. Both composite layers and stereo use the foot.
    shifted = new.quiet_step_proxy((3.5, 4.5, 1.0), (-10.0, 4.5, 1.0))
    check(shifted[0] > 4 and new.emit(rooms, shifted, keep_proxy=True) == [0, 1],
          "quiet boot crosses the wall for attenuation; its physical classroom layer plays")
    check(new.first_emit(shifted, keep_proxy=True)[1] == 1, "quiet boot keeps the physical cross-room mono setting")
    for ctor in (0x5A7ED, 0x5A981, 0x5AB07):
        new.emu.mem_write(PROXY + 0x8D, b"\xee")
        check(new.site(ctor, ctor + 8, {UC_X86_REG_ESI: PROXY}) and new.read(PROXY + 0x8D, 1) == b"\0",
              f"reused proxy cleared by constructor at {ctor:#x}")

    print("the listener and the beds:")
    kept, queries = new.frame((30.0, 1.7, 30.0))
    check(kept, "the listener site returns with the registers as they were")
    check(queries == [("sound_scene", 38, 1)] * 4, f"the first frame asks the beds' four scenes ({queries})")
    kept, queries = new.frame((1.0, 4.0, 1.0))
    check(queries == [("scapes/rooms_069d/test_class", 258, 1)], f"into the classroom: its bed asked ({queries})")
    check(new.emit(rooms, outside, hud=True) == [0, 1], "a hud sound now plays the classroom's")
    check(new.frame((1.0, 4.0, 2.0))[1] == [], "within the room: nothing asked")
    check(new.frame((20.0, 4.0, 0.0))[1] == [("scapes/rooms_069d/test_hall", 257, 1)], "the hall: its bed asked")
    check(new.frame((30.0, 1.7, 30.0))[1] == [], "outdoors: nothing asked")

    print("a sound forced to mono (0.69d's force_mono):")
    hall, other_class = (20.0, 4.5, 1.0), (0.0, 4.5, 20.0)
    kept, forced = new.first_emit(inside)
    check(kept, "the emit site returns with the registers as its span leaves them")
    check(forced == 1, "a placed sound in a classroom (force_mono), the listener outdoors: forced")
    check(new.first_emit(inside, hud=True)[1] == 0, "a hud sound: not forced")
    check(new.first_emit(hall)[1] == 0, "one in the hall (no force_mono): not forced")
    check(new.first_emit(outside)[1] == 0, "one outside every zone: not forced")
    new.frame(inside)
    check(new.first_emit(inside)[1] == 0, "the listener in that classroom: not forced")
    check(new.first_emit(below)[1] == 0, "nor one under it: the same geometry")
    check(new.first_emit(other_class)[1] == 1,
          "one in the environment's other classroom (another geometry of it): forced")
    check(new.first_emit(outside)[1] == 0, "one outdoors, heard from the classroom: not forced")
    check(new.first_emit(other_class, repeat=True)[1] == 0x77, "a looped proxy's repeat: the byte as it was")
    check(new.frame(other_class)[1] == [], "the listener into the other classroom: the same bed, nothing asked")
    check(new.first_emit(inside)[1] == 1 and new.first_emit(other_class)[1] == 0, "the rooms now the other way")
    new.frame((30.0, 1.7, 30.0))
    check(old.first_emit(inside) == (True, 0x77), "the original exe writes nothing there")
    loud, quiet = 0.9, 0.1
    check(old.mix(1, loud, quiet) == f32(loud, 0.0, 0.0, 0.25),
          "the original: a stereo sample's matrix [max(0.25, left), 0, 0, max(0.25, right)]")
    check(new.mix(0, loud, quiet) == f32(loud, 0.0, 0.0, 0.25), "the patched exe, a proxy not forced: the same")
    check(new.mix(1, loud, quiet) == f32(loud, 0.0, 0.25, 0.0),
          "a forced proxy: the left channel to both speakers at the two gains, the right dropped")
    check(new.mix(1, quiet, loud) == f32(0.25, 0.0, loud, 0.0), "and with the sound on the right")
    kept, matrix = new.matrix_site(1, 2, (1.0, 0.0, 0.0, 1.0))
    check(kept, "the matrix site returns with the registers as they were")
    check(matrix == (1.0, 0.0, 1.0, 0.0), "a forced stereo sample played 2D ([1, 0, 0, 1]): [1, 0, 1, 0], as 0.69d")
    check(new.matrix_site(1, 1, (0.7, 0.3, 9.0, 9.0))[1] == f32(0.7, 0.3, 9.0, 9.0),
          "a mono sample of a forced proxy: untouched")

    print("the diagnostic (SKHID_ROOM_LOG):")
    check(b"room acoustics: the listener" not in new.logged, "off: no room lines")
    new.environment["SKHID_ROOM_LOG"] = "on"
    new.logged = b""
    new.insert(zones())
    new.frame((1.0, 4.0, 1.0))
    new.emit(rooms, inside)
    new.emit(rooms, inside)
    check(b"the listener in room school_class, its bed asked" in new.logged, "on: the listener's room logged")
    check(new.logged.count(b"item of room school_class selected (a placed sound)") == 1,
          "on: a room's first item played logged once")
    new.environment.clear()

    print("the project's removal:")
    # the span: pop edi / pop ebx / ret (remove_static's epilogue)
    check(new.site(REMOVED, DONE, {UC_X86_REG_ESI: PROJECT}, struct.pack("<III", 0x0E0E0E0E, 0x0B0B0B0B, DONE),
                   lambda sp: {UC_X86_REG_ESP: sp + 12}), "the removal site returns through its epilogue")
    check(new.emit(rooms, inside) == [0, 3], "no zones: the unzoned map's room again")
    new.logged = b""
    check(new.insert(zones(version=2)), "a project of another version inserted")
    check(b"room acoustics" in new.logged and new.emit(rooms, inside) == [0, 3],
          "its data refused and logged; no zones")
    new.logged = b""
    new.insert(zones(geometry=False))
    check(b"a force_mono environment's mesh without its geometry" in new.logged
          and new.emit(rooms, inside) == [0, 3], "force_mono meshes that name no geometry: refused and logged")

    print("all checks passed" if not failed else f"{failed} check(s) FAILED")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
