#!/usr/bin/env python3
"""Patch 391 (the Rust patch animation_sets, rust/patches/src/animation_sets.rs):
a set's 0.21 sibling and a 0.21 set's gun-stock hits, cooked and registered with
the set (../docs/notes/weapon-handling-021.md, "The second set for 0.21 players").

    python check_animation_sets_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections as they are, made-up set configs
(binary configs as the loader leaves them), sets, clips, query results and a
registry whose register_animation (0x2EF130) is recorded, in the original and in
the build:

- the set cook's room (0x2CF0D7..0x2CF0DD): a config with no key keeps the
  game's count; `srp_animation_set_021` one request more, `srp_melee_hit` and
  `srp_melee_sprint_hit` four; the original never more;
- its requests (0x2CF2AD..0x2CF2B3): the sibling {its path, class 7Ah} or the
  four clips {path, class 31h} in order after the set's own; none without a key;
  the original none;
- the cook's callback with the set made (0x2CF942..0x2CF947): a query of the
  set's own requests keeps nothing; one more result is the sibling, one
  reference of it ours; four more the 0.21 set's clips, one reference each;
- a set's registration (user_animations::register_animations 0x3388A0, whole):
  a set in no pair registers what the original does, pair for pair in the same
  order; a 0.26 set with a sibling registers its sibling's 290 slots, its death
  lists and its two gun-stock hits, then its own as the original does; the
  sibling's own walk registers its 0.26 set's and its hits, then its own;
- the set's destructor (0x2CFBC0..0x2CFBC5): the 0.26 set gives back its
  sibling's reference (the last one through the game's release 0xE0210), the
  0.21 set its clips'; a set without nothing; the original nothing;
- the game's own registry (its constructor 0x1F6430, register_animation
  0x2EF130 run, not recorded): a kit's registration of a 0.26 set with a
  sibling (0x3388A0) and of a gun's melee state (0x24B920) takes one pool
  entry a distinct pair (numbered here in their order: the late join's append
  sorts them by name, unchanged); every pair a
  0.26 player's and a 0.21 player's states make (animations_pair 0x296F60) is
  found by the id lookup (0x2D6590) with an id of its own, never 0FFFFh: the
  sibling's and the hits' entries are made by the stock path from the same two
  handles as the lookup's key (the entry's constructor 0x2EEFE0).
"""
import struct
import sys
import zlib

from unicorn import UC_ARCH_X86, UC_HOOK_CODE, UC_MODE_32, UC_PROT_ALL, Uc
from unicorn.x86_const import (UC_X86_REG_EAX as EAX, UC_X86_REG_EBP as EBP, UC_X86_REG_EBX as EBX,
                               UC_X86_REG_ECX as ECX, UC_X86_REG_EDI as EDI, UC_X86_REG_EDX as EDX,
                               UC_X86_REG_EIP as EIP, UC_X86_REG_ESI as ESI, UC_X86_REG_ESP as ESP)

import patch_026g as base

MEMORY, SIZE = 0x40000000, 0x01000000
# GetCurrentThreadId's IAT slot (the locks' owner) and a stub of ours: mov eax,1 / ret
THREAD_SLOT, THREAD = 0x870118, 0x53000800
STACK, SENTINEL = 0x52000000, 0x53000000
ROOM, ROOM_END = 0x2CF0D7, 0x2CF0DD
ASK, ASK_END = 0x2CF2AD, 0x2CF2B3
MADE, MADE_END = 0x2CF942, 0x2CF947
UNMADE, UNMADE_END = 0x2CFBC0, 0x2CFBC5
REGISTER, REGISTER_ANIMATION, RELEASE = 0x3388A0, 0x2EF130, 0xE0210
REGISTRY, REGISTRY_MADE, LOOKUP, PAIR = 0x2247D00, 0x1F6430, 0x2D6590, 0x296F60
MELEE_REGISTER = 0x24B920
SLOTS, SET_CLASS, CLIP_CLASS = 290, 0x7A, 0x31
GAME = {EAX: 0x0A0A0A0A, ECX: 0x0C0C0C0C, EDX: 0x0D0D0D0D, EBX: 0x0B0B0B0B, ESI: 0x05050505, EDI: 0x0E0E0E0E}
SIBLING_PATH = "gameplay/items/weapons/common/rifles_021.user_animations"
MELEE = {"srp_melee_hit": ["animations/021/punch_add_1st", "animations/021/punch_add_3rd"],
         "srp_melee_sprint_hit": ["animations/021/punch_sprint_1st", "animations/021/punch_sprint_3rd"]}


def config_bytes(tree, at):
    """A binary config of `tree` (dicts, texts, lists of texts) as the loader leaves
    it at `at`: 24-byte values {data, name, crc, type, count}, a table's children
    sorted by the CRC of their names (check_artefacts_026g.py's), a text's data its
    string and its count its bytes with the zero, offsets made addresses."""
    values, strings = [], bytearray()

    def string(text):
        offset = len(strings)
        strings.extend(text.encode() + b"\0")
        return offset

    def put(key, value, slot):
        crc = zlib.crc32(key.encode()) if key else 0
        if isinstance(value, (dict, list)):
            children = sorted(value.items(), key=lambda kv: zlib.crc32(kv[0].encode())) \
                if isinstance(value, dict) else [("", v) for v in value]
            first = len(values)
            values.extend([None] * len(children))
            for i, (k, v) in enumerate(children):
                put(k, v, first + i)
            values[slot] = ("node", first, key, crc, 3 if isinstance(value, dict) else 4, len(children))
        else:
            values[slot] = ("text", string(value), key, crc, 5, len(value) + 1)

    values.append(None)
    put("", tree, 0)
    names = {key: string(key) for _, _, key, _, _, _ in values}
    strings_at = at + 24 * len(values)
    out = bytearray()
    for kind, data, key, crc, type_, count in values:
        data = at + 24 * data if kind == "node" else strings_at + data
        out += struct.pack("<QQIHH", data, strings_at + names[key], crc, type_, count)
    return bytes(out + strings)


class Machine:
    def __init__(self, data, registry=False):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((MEMORY, SIZE), (STACK, 0x20000), (SENTINEL, 0x1000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))
        self.word(THREAD_SLOT, THREAD)
        self.free = MEMORY
        self.registered, self.released = [], []
        if not registry:                         # the game's own registry runs: register_animation is not recorded
            emu.hook_add(UC_HOOK_CODE, self.stub, begin=REGISTER_ANIMATION, end=REGISTER_ANIMATION)
        emu.hook_add(UC_HOOK_CODE, self.stub, begin=RELEASE, end=RELEASE)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def block(self, size):
        at = self.free
        self.free += (size + 0xF) & ~0xF
        return at

    def stub(self, emu, address, _size, _user):
        sp = emu.reg_read(ESP)
        if address == REGISTER_ANIMATION:        # stdcall (registry, &first, &second), ret 0Ch
            registry, first, second = (self.read(sp + 4 * i) for i in (1, 2, 3))
            self.registered.append((registry, self.read(first), self.read(second)))
            pops = 12
        else:                                    # release(ECX the object, EAX its count), ret
            self.released.append(emu.reg_read(ECX))
            pops = 0
        emu.reg_write(ESP, sp + 4 + pops)
        emu.reg_write(EIP, self.read(sp))

    def run(self, start, until, sp, regs):
        for reg, value in {**GAME, **regs}.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(ESP, sp)
        self.emu.emu_start(start, until, count=2_000_000)
        assert self.emu.reg_read(EIP) == until, hex(start)
        return {reg: self.emu.reg_read(reg) for reg in (EAX, ECX, EDX, EBX, ESI, EDI, EBP, ESP)}

    def config(self, tree):
        at = self.block(0x2000)
        self.emu.mem_write(at, config_bytes(tree, at))
        return at

    def clip(self, references=5):
        at = self.block(0x100)
        self.word(at + 0xDC, references)
        return at

    def made_set(self, deaths=2):
        """A set: its two blocks' handles, distinct clips, its two death lists of `deaths`."""
        at = self.block(0xA28 + 8 * deaths)
        self.word(at + 0xD0, 3)
        for block in (0x108, 0x598):
            for slot in range(SLOTS):
                self.word(at + block + 4 * slot, self.clip())
        self.word(at + 0x590, at + 0xA28)
        self.word(at + 0x594, deaths)
        self.word(at + 0xA20, at + 0xA28 + 4 * deaths)
        self.word(at + 0xA24, deaths)
        for i in range(2 * deaths):
            self.word(at + 0xA28 + 4 * i, self.clip())
        return at

    def walk(self, at):
        """The pairs the game's own walk registers for the set at `at`, in its order."""
        slots = [(self.read(at + 0x108 + 4 * s), self.read(at + 0x598 + 4 * s)) for s in range(SLOTS)]
        deaths = [(self.read(self.read(at + 0x590) + 4 * i), self.read(self.read(at + 0xA20) + 4 * i))
                  for i in range(self.read(at + 0x594))]
        return slots + deaths

    # the sites
    def room(self, root, count):
        regs = self.run(ROOM, ROOM_END, STACK + 0x8000, {EAX: count, ESI: root})
        return regs[EAX] // 8

    def ask(self, root, own, room):
        """The cook's requests over a room of `room`, `own` pushed: the ones after
        its own, and whether the stack came back as the game's add esp,4 leaves it."""
        frame, requests = STACK + 0x9000, self.block(8 * room)
        for i in range(own):
            self.word(requests + 8 * i, 0x60000000 + i)
            self.word(requests + 8 * i + 4, CLIP_CLASS)
        for i, value in enumerate((requests, requests + 8 * own, requests + 8 * room)):
            self.word(frame - 0x28 + 4 * i, value)
        self.word(frame - 0x18, 0x1234)
        sp = STACK + 0x8000
        regs = self.run(ASK, ASK_END, sp, {EBP: frame, ESI: root})
        end = self.read(frame - 0x24)
        added = [(self.text(self.read(requests + 8 * i)), self.read(requests + 8 * i + 4))
                 for i in range(own, (end - requests) // 8)]
        untouched = all(self.read(requests + 8 * i) == 0x60000000 + i for i in range(own))
        return added, untouched and regs[ESP] == sp + 4 and regs[EDX] == 0x1234

    def text(self, at):
        return bytes(self.emu.mem_read(at, 128)).split(b"\0")[0].decode()

    def made(self, made_set, deaths, extra):
        """The cook's callback with the set made: `extra` the results past its own
        ((kind, resource): 'unmanaged' a set, 'managed' a clip)."""
        frame, queries = STACK + 0x9000, self.block(0x12C + 0x2E0 * (2 * deaths + 2 * SLOTS + len(extra)))
        self.word(frame + 0xC, deaths)
        self.word(frame + 0x10, deaths)
        own = 2 * deaths + 2 * SLOTS
        self.word(queries + 0x38, own + len(extra))
        for i, (kind, resource) in enumerate(extra):
            self.word(queries + 0x2E0 * (own + i) + (0x12C if kind == "unmanaged" else 0x128), resource)
        sp = STACK + 0x8000
        self.run(MADE, MADE_END, sp, {EBP: frame, ESI: made_set, EDI: queries})

    def register(self, at, registry=0x7E000000):
        self.registered = []
        sp = STACK + 0x8000
        self.word(sp, SENTINEL)
        self.word(sp + 4, registry)
        self.run(REGISTER, SENTINEL, sp, {EDI: at})
        return [(first, second) for _, first, second in self.registered]

    def registry(self):
        """The game's registry, fresh from its constructor."""
        sp = STACK + 0x8000
        self.word(sp, SENTINEL)
        regs = self.run(REGISTRY_MADE, SENTINEL, sp, {})
        assert regs[EAX] == REGISTRY and self.read(REGISTRY + 0x24) == 0
        return REGISTRY

    def register_melee(self, state):
        """A gun's melee state registered (0x24B920: ECX the state, [esp+4] the registry)."""
        sp = STACK + 0x8000
        self.word(sp, SENTINEL)
        self.word(sp + 4, REGISTRY)
        self.run(MELEE_REGISTER, SENTINEL, sp, {ECX: state})

    def number(self):
        """The entries taken from the pool (+30h, 1Ch each, +24h of them) numbered in the order taken, each
        id at its +8: the late join's append numbers them by their names instead (append_animations_026g.h),
        which this check does not change; the lookup finds an entry by its two resources."""
        taken = self.read(REGISTRY + 0x24)
        for k in range(taken):
            self.emu.mem_write(REGISTRY + 0x30 + 0x1C * k + 8, struct.pack("<H", k))
        return taken

    def id_of(self, first, second):
        """The id the lookup gives the pair a state makes of two handles (animations_pair, then 0x2D6590)."""
        handles, key = self.block(8), self.block(8)
        self.word(handles, first)
        self.word(handles + 4, second)
        sp = STACK + 0x8000
        self.word(sp, SENTINEL)
        self.word(sp + 4, handles + 4)
        self.run(PAIR, SENTINEL, sp, {EAX: handles, ESI: key})
        self.word(sp, SENTINEL)
        self.word(sp + 4, REGISTRY)
        regs = self.run(LOOKUP, SENTINEL, sp, {EAX: key})
        return regs[EAX] & 0xFFFF

    def unmade(self, at):
        self.released = []
        sp = STACK + 0x8000
        self.word(sp, SENTINEL)
        self.word(sp + 4, at)
        self.run(UNMADE, UNMADE_END, sp, {})
        return list(self.released)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    built, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                          open(base.late_join_bin(), "rb").read())
    checks = 0

    def expect(ok, text):
        nonlocal checks
        if not ok:
            sys.exit("FAIL " + text)
        checks += 1
        print("ok", text)

    for name, data in (("the original", original), ("the build", bytes(built))):
        ours = data is not original
        m = Machine(data)
        alone = m.config({"stand_hud": ["a"], "death": ["d"]})
        sibling = m.config({"stand_hud": ["a"], "srp_animation_set_021": SIBLING_PATH})
        melee = m.config({"stand_hud": ["a"], **MELEE})

        expect(m.room(alone, 584) == 584, f"{name}: a set config with no key keeps the game's requests' room")
        expect(m.room(sibling, 584) == 584 + ours, f"{name}: a sibling's request has its room" if ours
               else f"{name}: no room for a sibling")
        expect(m.room(melee, 584) == 584 + 4 * ours, f"{name}: the gun-stock hits' four requests have their room"
               if ours else f"{name}: no room for gun-stock hits")

        added, kept = m.ask(alone, 584, 585)
        expect(added == [] and kept, f"{name}: a set config with no key adds no request")
        added, kept = m.ask(sibling, 584, 585)
        expect(kept and added == ([(SIBLING_PATH, SET_CLASS)] if ours else []),
               f"{name}: the sibling asked for after the set's own clips" if ours else f"{name}: no sibling asked for")
        added, kept = m.ask(melee, 584, 588)
        hits = [(path, CLIP_CLASS) for key in ("srp_melee_hit", "srp_melee_sprint_hit") for path in MELEE[key]]
        expect(kept and added == (hits if ours else []),
               f"{name}: the four gun-stock hit clips asked for in order" if ours else f"{name}: no hits asked for")

        deaths = 2
        v026, v021, lone = m.made_set(deaths), m.made_set(deaths), m.made_set(deaths)
        punch = [m.clip(5) for _ in range(4)]
        if ours:
            m.made(v021, deaths, [("managed", clip) for clip in punch])
            m.made(v026, deaths, [("unmanaged", v021)])
        m.made(lone, deaths, [])
        expect([m.read(clip + 0xDC) for clip in punch] == [5 + ours] * 4,
               f"{name}: a 0.21 set's gun-stock hits held, one reference each" if ours else f"{name}: no hits held")
        expect(m.read(v021 + 0xD0) == 3 + ours, f"{name}: a sibling held, one reference" if ours
               else f"{name}: no sibling held")

        original_walk = m.walk(lone)
        expect(m.register(lone) == original_walk, f"{name}: a set in no pair registers the game's own pairs")
        own, sib = m.walk(v026), m.walk(v021)
        hit_pairs = [(punch[0], punch[1]), (punch[2], punch[3])]
        expect(m.register(v026) == (sib + hit_pairs + own if ours else own),
               f"{name}: a 0.26 set registers its sibling's slots, death lists and hits, then its own"
               if ours else f"{name}: a set registers its own")
        expect(m.register(v021) == (own + hit_pairs + sib if ours else sib),
               f"{name}: a 0.21 set registers its 0.26 set's and its hits, then its own"
               if ours else f"{name}: a sibling registers its own")

        expect(m.unmade(lone) == [], f"{name}: a set with nothing kept gives nothing back")
        m.word(v021 + 0xD0, 1)                         # the sibling's last reference is the pair's
        expect(m.unmade(v026) == ([v021] if ours else []) and m.read(v021 + 0xD0) == 1 - ours,
               f"{name}: the 0.26 set's destruction gives its sibling back, the last reference through the "
               "game's release" if ours else f"{name}: nothing given back")
        m.unmade(v021)
        expect([m.read(clip + 0xDC) for clip in punch] == [5] * 4,
               f"{name}: the 0.21 set's destruction gives its hits back" if ours else f"{name}: hits untouched")
        expect(m.register(v026) == own, f"{name}: a set whose pair is gone registers its own alone")
        # the game's own registry: every pair found with an id of its own
        r = Machine(data, registry=True)
        r.registry()
        deaths = 2
        v026, v021 = r.made_set(deaths), r.made_set(deaths)
        punch = [r.clip(5) for _ in range(4)]
        if ours:
            r.made(v021, deaths, [("managed", clip) for clip in punch])
            r.made(v026, deaths, [("unmanaged", v021)])
        state, kick = r.block(0x200), [r.clip(7) for _ in range(4)]   # a gun's melee state: its kick
        for i, clip in enumerate(kick):
            r.word(state + 0x144 + 4 * i, clip)
        r.register(v026, REGISTRY)
        r.register_melee(state)
        taken = r.number()
        kit_026 = r.walk(v026) + [(kick[0], kick[1]), (kick[2], kick[3])]
        kit_021 = r.walk(v021) + [(punch[0], punch[1]), (punch[2], punch[3])]
        ids_026 = [r.id_of(*pair) for pair in kit_026]
        ids_021 = [r.id_of(*pair) for pair in kit_021]
        expect(taken == len(kit_026) + len(kit_021) * ours,
               f"{name}: the registry's pool takes one entry a distinct pair ({taken} of 800h)")
        expect(0xFFFF not in ids_026 and len(set(ids_026)) == len(kit_026),
               f"{name}: every pair a 0.26 player's states make is found, with an id of its own")
        expect((0xFFFF not in ids_021 and len(set(ids_021 + ids_026)) == len(kit_021) + len(kit_026)) if ours
               else set(ids_021) == {0xFFFF},
               f"{name}: every pair a 0.21 player's states make (the sibling's slots, death lists and hits) is "
               "found, with an id of its own" if ours else f"{name}: no 0.21 pair is registered")
    print(f"{checks} checks")


if __name__ == "__main__":
    main()
