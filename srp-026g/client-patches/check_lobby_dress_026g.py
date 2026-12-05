"""Patch 300 in Unicorn: an armour change goes on the lobby's player already shown, whose
animation (its idle's clip, time and blend) is never touched; anything else is the game's swap.

The game's own setup_profile query site and on_player_ready (0x284F20) run in the built exe and in
the original, the players and their scene calls stubbed where they leave the lobby character:
- a first player is made and shown as the game does (no player before it);
- an armour change (the helmet of the shown kit replaced, the weapon the same), with the shown
  player's animation player and mixing tree in the middle of an idle clip: the built exe keeps
  that player, every byte of it but its model, material, profile and boots' materials the same
  (so the clip, its time and its blend weight are those of before), takes the new player's model
  into the scene (remove, add, its material appended twice) and spawns, inserts and lets go of no
  player; the original takes the shown player out and spawns the new one (its idle from nothing);
- a weapon change, a made player let go (cancelled) and a squad panel's character: the game's
  own way in the built exe too.
"""
import os
from pathlib import Path
import struct
import sys

from unicorn import UC_HOOK_CODE, UC_PROT_ALL, x86_const as x

os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
from check_fov_026g import RETURN, STACK, base, image

READY, QUERY_SITE = 0x284F20, 0x284CB7
MENU, CHAR, GAME, RENDERER = 0x30000000, 0x30100000, 0x30200000, 0x30400000
PLAYERS = 0x31000000                 # 0x10000 each
MODELS, RESULTS, STUBS, TREE = 0x32000000, 0x32100000, 0x32200000, 0x32300000
PROFILE, KIT, ITEMS, ITEM, SLOTS = 0x4634, 0x704, 0x1568, 0xB4, 0x98
VT = STUBS + 0x800                   # the players' vtable
# stubbed calls: address -> (name, stack bytes popped)
SPAWN, INSERT, REMOVE, FINISH = STUBS + 0x10, STUBS + 0x20, STUBS + 0x30, STUBS + 0x40
CALLS = {SPAWN: ("spawn", 0x10), INSERT: ("insert", 4), REMOVE: ("remove", 4), FINISH: ("finish", 0),
         0xE0210: ("release", 0), 0x1F3740: ("effects", 0), 0x21F40: ("scene_remove", 8),
         0x21CD0: ("scene_add", 0x10), 0x24FE0: ("material", 0x10),
         0x111860: ("log_filter", 0), 0x111ED0: ("log", 0)}   # patch 48's "made in" line: not written
HELMET_A, HELMET_B, GUN, GUN_2 = 1001, 1002, 2001, 2002


def word(cpu, address, value):
    cpu.mem_write(address, struct.pack("<I", value))


def u32(cpu, address):
    return struct.unpack("<I", cpu.mem_read(address, 4))[0]


class Lobby:
    def __init__(self, data):
        cpu = self.cpu = image(data)
        for at, size in ((MENU, 0x10000), (CHAR, 0x10000), (GAME, 0x10000), (RENDERER, 0x201000),
                         (PLAYERS, 0x80000), (MODELS, 0x10000), (RESULTS, 0x10000), (STUBS, 0x1000),
                         (TREE, 0x1000)):
            cpu.mem_map(at, size, UC_PROT_ALL)
        word(cpu, 0x870118, STUBS + 0x100)                       # GetCurrentThreadId: 1
        cpu.mem_write(STUBS + 0x100, bytes.fromhex("b801000000c3"))
        for slot, stub in ((0x1C, SPAWN), (0x20, INSERT), (0x24, REMOVE), (0x28, FINISH)):
            word(cpu, VT + slot, stub)
        word(cpu, MENU + 0x694, CHAR)
        word(cpu, MENU + 0x9C, GAME)
        word(cpu, MENU + 0x4, 0)                                  # the scene (not reference counted)
        word(cpu, GAME + 0x5360, RENDERER)
        word(cpu, RENDERER + 0x200064, RENDERER + 0x1000)         # the scene renderer (stubbed)
        word(cpu, CHAR + 0xD2BC, MENU)
        word(cpu, CHAR + 0xD2C4, 0xFFFFFFFF)
        word(cpu, 0x1F1D60C, 1)                                   # the log filtered: patch 48 asks LOG_FILTER
        self.calls = []
        cpu.hook_add(UC_HOOK_CODE, self.stub, begin=STUBS, end=STUBS + 0x7FF)
        for at in CALLS:
            if at < STUBS:
                cpu.hook_add(UC_HOOK_CODE, self.stub, begin=at, end=at)

    def stub(self, cpu, address, size, data):
        if address not in CALLS:
            return
        name, pops = CALLS[address]
        sp = cpu.reg_read(x.UC_X86_REG_ESP)
        args = struct.unpack("<4I", cpu.mem_read(sp + 4, 16))
        this = cpu.reg_read(x.UC_X86_REG_ECX)
        self.calls.append((name, this, cpu.reg_read(x.UC_X86_REG_EAX), cpu.reg_read(x.UC_X86_REG_ESI), args))
        if name == "log_filter":
            cpu.reg_write(x.UC_X86_REG_EAX, 0)
        ret = u32(cpu, sp)
        cpu.reg_write(x.UC_X86_REG_ESP, sp + 4 + pops)
        cpu.reg_write(x.UC_X86_REG_EIP, ret)

    def copy(self, index, worn):
        """The character's copy `index` with kit 0 wearing `worn` {slot: item id}."""
        base_ = CHAR + 0x18 + index * PROFILE
        self.cpu.mem_write(base_ + SLOTS, b"\xff\xff\x00\x00" * 23)
        for n, (slot, item) in enumerate(sorted(worn.items())):
            record = base_ + ITEMS + n * ITEM
            self.cpu.mem_write(record, struct.pack("<IH", item, item % 1000) + bytes(ITEM - 6))
            self.cpu.mem_write(base_ + SLOTS + 4 * slot, struct.pack("<HH", n, 1))
        self.cpu.mem_write(base_ + 0x1564, bytes([len(worn)]))
        word(self.cpu, base_ + 0x754, 77)                          # kit 0's id
        word(self.cpu, base_ + 0x45FC, 5 + index)                  # its revision

    def player(self, n):
        """Player n: its vtable, a reference, a model (with its render reference) and material."""
        p = PLAYERS + n * 0x10000
        cpu = self.cpu
        cpu.mem_write(p, bytes(0x10000))
        word(cpu, p, VT)
        word(cpu, p + 0xD0, 5)
        word(cpu, p + 0xF290, MODELS + n * 0x1000)
        word(cpu, p + 0xF294, MODELS + n * 0x1000 + 0x800)
        word(cpu, p + 0xF474, MENU)
        word(cpu, p + 0x6B8, CHAR + 0x18 + n % 3 * PROFILE)
        cpu.mem_write(p + 0x40C, struct.pack("<16f", *range(16)))
        return p

    def idle(self, p):
        """The player's animation player and mixing tree in the middle of an idle clip: interval 1
        of clip 0x5150 at 2.75 s, weight 1 (the native layout's fields among a filled block)."""
        cpu = self.cpu
        cpu.mem_write(p + 0x750, bytes((i * 7 + 3) & 0xFF for i in range(0xE850 - 0x750)))
        word(cpu, p + 0xE850, TREE)
        cpu.mem_write(TREE, struct.pack("<IIff", 0x5150, 1, 2.75, 1.0))

    def query(self, kit=0):
        self.cpu.mem_write(CHAR + 0xD2B5, bytes([kit]))
        self.cpu.reg_write(x.UC_X86_REG_EBX, CHAR)
        self.cpu.reg_write(x.UC_X86_REG_EAX, 40)
        self.cpu.reg_write(x.UC_X86_REG_ESP, STACK + 0x8000)
        self.cpu.emu_start(QUERY_SITE, QUERY_SITE + 6, count=200000)

    def ready(self, new):
        result = RESULTS + ((new - PLAYERS) >> 16) * 0x400
        word(self.cpu, result + 0x12C, new)
        sp = STACK + 0x8000
        word(self.cpu, sp, RETURN)
        word(self.cpu, sp + 4, result)
        self.cpu.reg_write(x.UC_X86_REG_ESP, sp)
        self.cpu.reg_write(x.UC_X86_REG_ECX, CHAR)
        self.calls = []
        self.cpu.emu_start(READY, RETURN, count=2000000)
        return [c for c in self.calls if c[0] not in ("release", "log_filter", "log")]

    def shown(self):
        return u32(self.cpu, CHAR + 0xD2B8), self.cpu.mem_read(CHAR + 0xD2B4, 1)[0]


# the fields patch 300 writes on the kept player: its model, material, profile, boots' materials
KEPT_FIELDS = ((0x6B8, 4), (0xF290, 8), (0xF2CC, 4))


def unchanged_but_kept(before, after):
    def cut(blob):
        out = bytearray(blob)
        for at, size in KEPT_FIELDS:
            out[at:at + size] = bytes(size)
        return bytes(out)
    return cut(before) == cut(after)


def scenario(data, built):
    lobby = Lobby(data)
    cpu = lobby.cpu
    say = []
    first, kept_new, gun_new = lobby.player(1), lobby.player(2), lobby.player(4)
    # a first player, nothing shown before it: the game's own spawn
    lobby.copy(1, {0: HELMET_A, 7: GUN})
    lobby.query()
    calls = lobby.ready(first)
    names = [c[0] for c in calls]
    say.append(("the first player is spawned and inserted", lobby.shown() == (first, 1) and names[:1] == ["spawn"]
                and "insert" in names))
    lobby.idle(first)
    # an armour change: the helmet replaced, the same gun
    lobby.copy(2, {0: HELMET_B, 7: GUN})
    lobby.query()
    before = bytes(cpu.mem_read(first, 0x10000))
    calls = lobby.ready(kept_new)
    after = bytes(cpu.mem_read(first, 0x10000))
    names = [c[0] for c in calls]
    clip = struct.unpack("<IIff", cpu.mem_read(TREE, 16))
    if built:
        old_model, new_model = MODELS + 0x1000, MODELS + 0x2000
        say.append(("an armour change keeps the shown player: none spawned, inserted or taken out",
                    lobby.shown() == (first, 2) and not {"spawn", "insert", "remove", "finish"} & set(names)))
        say.append(("its animation player and mixing tree are as before, byte for byte: the idle's clip, "
                    "interval, time and weight (0x5150, 1, 2.75 s, 1.0)",
                    unchanged_but_kept(before, after) and clip == (0x5150, 1, 2.75, 1.0)))
        say.append(("it wears the new player's model and material, the new player the old ones",
                    u32(cpu, first + 0xF290) == new_model and u32(cpu, kept_new + 0xF290) == old_model
                    and u32(cpu, first + 0xF294) == new_model + 0x800
                    and u32(cpu, kept_new + 0xF294) == old_model + 0x800))
        scene = [(c[0], c[2] if c[0] != "material" else c[4][1], c[4]) for c in calls
                 if c[0] in ("scene_remove", "scene_add", "material")]
        say.append(("the old model leaves the scene, the new one enters at the player's transform, its "
                    "material appended for both passes",
                    [s[:2] for s in scene] == [("scene_remove", old_model + 0x108), ("scene_add", new_model + 0x108),
                                               ("material", new_model + 0x108), ("material", new_model + 0x108)]
                    and scene[1][2][2] == first + 0x40C and scene[2][2][2] == first + 0xF294
                    and [s[2][3] for s in scene[2:]] == [0, 1]))
        say.append(("no query is left and the made copy is the shown one",
                    u32(cpu, CHAR + 0xD2C4) == 0xFFFFFFFF and u32(cpu, first + 0x6B8) == u32(cpu, kept_new + 0x6B8)))
    else:
        say.append(("the original takes the shown player out and spawns the new one (its idle from nothing)",
                    lobby.shown() == (kept_new, 2) and "remove" in names and "spawn" in names))
    if not built:
        return say
    # a weapon change: the game's own swap
    lobby.copy(0, {0: HELMET_B, 7: GUN_2})
    lobby.query()
    calls = lobby.ready(gun_new)
    names = [c[0] for c in calls]
    say.append(("a weapon change is the game's swap: the shown player taken out, the new one spawned",
                lobby.shown() == (gun_new, 0) and names[:2] == ["remove", "finish"] and "spawn" in names))
    # an armour change whose made player was let go: nothing shown, nothing kept
    lobby.idle(gun_new)
    lobby.copy(1, {0: HELMET_A, 7: GUN_2})
    lobby.query()
    cpu.mem_write(CHAR + 0xD2C9, b"\x01")
    gone = lobby.player(5)
    calls = lobby.ready(gone)
    names = [c[0] for c in calls]
    say.append(("a made player let go: the game's way (the shown one taken out, none spawned, no model moved)",
                "spawn" not in names and "scene_add" not in names and u32(cpu, gone + 0xF290) == MODELS + 0x5000))
    return say


def squad(data):
    """A squad panel's character: its armour change is the game's swap."""
    lobby = Lobby(data)
    cpu = lobby.cpu
    word(cpu, MENU + 0x694, CHAR + 0x8000)                         # the menu's own is another
    first, new = lobby.player(1), lobby.player(2)
    lobby.copy(1, {0: HELMET_A, 7: GUN})
    lobby.query()
    lobby.ready(first)
    lobby.idle(first)
    lobby.copy(2, {0: HELMET_B, 7: GUN})
    lobby.query()
    lobby.ready(new)
    return [("a squad panel's armour change is the game's swap", lobby.shown() == (new, 2))]


def main():
    original = Path(sys.argv[1]).read_bytes()
    patched, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(),
                            None, Path(base.late_join_bin()).read_bytes())
    results = [("original: " + what, ok) for what, ok in scenario(original, False)]
    results += scenario(bytes(patched), True) + squad(bytes(patched))
    failed = 0
    for what, ok in results:
        print(("ok   " if ok else "FAIL ") + what)
        failed += not ok
    if failed:
        sys.exit(f"{failed} of {len(results)} failed")
    print(f"all {len(results)} pass")


if __name__ == "__main__":
    main()
