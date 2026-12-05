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
  own way in the built exe too;
- the kept player stays on the profile it was made from, the pair its inventory is: the game's
  inventory::unload_to_profile (0x2FD2D0, run for real), which base_player::remove(1) calls on the
  game's next swap and at the lobby menu's unload, walks the two without reading a missing item.
  The two crashes of revision 85 (2026-12-05) in their shapes: armour put on a player made without
  any, then a weapon added; armour put in empty slots of a dressed player, then a pocket change.
"""
import os
from pathlib import Path
import struct
import sys

from unicorn import UC_HOOK_CODE, UC_HOOK_MEM_UNMAPPED, UC_PROT_ALL, UcError, x86_const as x

os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
from check_fov_026g import RETURN, STACK, base, image

READY, QUERY_SITE = 0x284F20, 0x284CB7
MENU, CHAR, GAME, RENDERER = 0x30000000, 0x30100000, 0x30200000, 0x30400000
PLAYERS = 0x31000000                 # 0x10000 each
MODELS, RESULTS, STUBS, TREE = 0x32000000, 0x32100000, 0x32200000, 0x32300000
INVENTORIES, GEAR = 0x33000000, 0x33100000      # 0x400 an inventory; 0x800 an item
HEAP = 0x34000000                    # the game allocator's (malloc stubbed): patch 300's own profile
UNLOAD = 0x2FD2D0                    # inventory::unload_to_profile: AL the kit, (inventory, profile)
PROFILE, KIT, ITEMS, ITEM, SLOTS = 0x4634, 0x704, 0x1568, 0xB4, 0x98
VT = STUBS + 0x800                   # the players' vtable
# stubbed calls: address -> (name, stack bytes popped)
SPAWN, INSERT, REMOVE, FINISH = STUBS + 0x10, STUBS + 0x20, STUBS + 0x30, STUBS + 0x40
CALLS = {SPAWN: ("spawn", 0x10), INSERT: ("insert", 4), REMOVE: ("remove", 4), FINISH: ("finish", 0),
         0xE0210: ("release", 0), 0x1F3740: ("effects", 0), 0x21F40: ("scene_remove", 8),
         0x21CD0: ("scene_add", 0x10), 0x24FE0: ("material", 0x10), 0x2E18E0: ("gun_unload", 0),
         0xE4F90: ("malloc", 4),
         0x111860: ("log_filter", 0), 0x111ED0: ("log", 0)}   # patch 48's "made in" line: not written
HELMET_A, HELMET_B, GUN, GUN_2, GUN_3 = 1001, 1002, 2001, 2002, 2003
MASK, TORSO, BACK, LEGS, GLOVES, BOOTS, AMMO, MEDKIT = 1101, 1201, 1301, 1401, 1501, 1601, 3001, 4001


def word(cpu, address, value):
    cpu.mem_write(address, struct.pack("<I", value))


def u32(cpu, address):
    return struct.unpack("<I", cpu.mem_read(address, 4))[0]


class Lobby:
    def __init__(self, data):
        cpu = self.cpu = image(data)
        for at, size in ((MENU, 0x10000), (CHAR, 0x10000), (GAME, 0x10000), (RENDERER, 0x201000),
                         (PLAYERS, 0x80000), (MODELS, 0x10000), (RESULTS, 0x10000), (STUBS, 0x1000),
                         (TREE, 0x1000), (INVENTORIES, 0x10000), (GEAR, 0x100000), (HEAP, 0x100000)):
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
        word(cpu, 0x1F1D9C4, STUBS + 0x900)                       # the game's allocator (its malloc a stub)
        self.heap = HEAP
        self.mallocs = 0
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
        if name == "malloc":
            size = cpu.reg_read(x.UC_X86_REG_EAX)
            cpu.reg_write(x.UC_X86_REG_EAX, self.heap)
            self.mallocs += 1
            self.heap += (size + 0xFFF) & ~0xFFF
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

    def player(self, n, worn=()):
        """Player n: its vtable, a reference, a model (with its render reference) and material,
        and its inventory as made from a kit wearing `worn` (slots): an item in each."""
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
        inventory = INVENTORIES + n * 0x400
        cpu.mem_write(inventory, bytes(0x400))
        word(cpu, p + 0x10C, inventory)
        for slot in worn:
            item = GEAR + (n * 23 + slot) * 0x800 + 0x10
            cpu.mem_write(item - 0x10, bytes(0x800))
            word(cpu, item + 0x25C, item + 0x400)               # its config (zeros)
            word(cpu, inventory + 0x10C + 4 * slot, item)
        return p

    def unload(self, p):
        """inventory::unload_to_profile as base_player::remove(1) calls it for player p (0x2DA82C):
        None when it returns, else the address it faulted on."""
        cpu = self.cpu
        sp = STACK + 0x8000
        word(cpu, sp, RETURN)
        word(cpu, sp + 4, u32(cpu, p + 0x10C))
        word(cpu, sp + 8, u32(cpu, p + 0x6B8))
        cpu.reg_write(x.UC_X86_REG_ESP, sp)
        cpu.reg_write(x.UC_X86_REG_EAX, cpu.mem_read(p + 0x115, 1)[0])
        faults = []

        def fault(uc, access, address, size, value, data):
            faults.append(address)
            return False
        hook = cpu.hook_add(UC_HOOK_MEM_UNMAPPED, fault)
        try:
            cpu.emu_start(UNLOAD, RETURN, count=200000)
        except UcError:
            return faults[0] if faults else cpu.reg_read(x.UC_X86_REG_EIP)
        finally:
            cpu.hook_del(hook)
        return None

    def worn(self, profile):
        """The item ids kit 0 of `profile` wears, by slot."""
        out = {}
        for slot in range(23):
            index = struct.unpack("<H", self.cpu.mem_read(profile + SLOTS + 4 * slot, 2))[0]
            if index != 0xFFFF:
                out[slot] = u32(self.cpu, profile + ITEMS + index * ITEM)
        return out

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
    first, kept_new, gun_new = lobby.player(1, (0, 7)), lobby.player(2, (0, 7)), lobby.player(4, (0, 7))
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
        profile = u32(cpu, first + 0x6B8)
        copies = {CHAR + 0x18 + i * PROFILE for i in range(3)}
        say.append(("no query is left; the kept player is on a profile of its own (no copy of the "
                    "character's), the kit it was made with",
                    u32(cpu, CHAR + 0xD2C4) == 0xFFFFFFFF and profile not in copies
                    and lobby.worn(profile) == {0: HELMET_A, 7: GUN}))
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
    say.append(("the kept player taken out walks its profile and inventory together (unload_to_profile returns)",
                [c[1] for c in calls if c[0] == "remove"] == [first] and lobby.unload(first) is None))
    # an armour change whose made player was let go: nothing shown, nothing kept
    lobby.idle(gun_new)
    lobby.copy(1, {0: HELMET_A, 7: GUN_2})
    lobby.query()
    cpu.mem_write(CHAR + 0xD2C9, b"\x01")
    gone = lobby.player(5, (0, 7))
    calls = lobby.ready(gone)
    names = [c[0] for c in calls]
    say.append(("a made player let go: the game's way (the shown one taken out, none spawned, no model moved)",
                "spawn" not in names and "scene_add" not in names and u32(cpu, gone + 0xF290) == MODELS + 0x5000))
    return say


def crash(data, built, made, dressed, then):
    """Revision 85's crash in its shape: a player made from kit `made`, armour `dressed` put on
    (the kit it then wears), then the change `then` (no armour change: the game's swap), whose
    removal of the shown player runs unload_to_profile; and the lobby menu's unload after the
    armour change alone, the same removal. None when both return, else where it faulted."""
    lobby = Lobby(data)
    first = lobby.player(1, made)
    lobby.copy(1, made)
    lobby.query()
    lobby.ready(first)
    lobby.idle(first)
    lobby.copy(2, dressed)
    lobby.query()
    shown = lobby.player(2, dressed)
    lobby.ready(shown)
    kept, _ = lobby.shown()
    at_unload = lobby.unload(kept)                   # the lobby menu's unload: remove(1) on it
    lobby.copy(0, then)
    lobby.query()
    calls = lobby.ready(lobby.player(4, then))
    removed = [c[1] for c in calls if c[0] == "remove"]
    at_swap = lobby.unload(removed[0]) if removed == [kept] else "no removal"
    return kept == (first if built else shown), at_unload, at_swap


SHAPES = (
    ("armour put on a player made without any, then a weapon added (the attachments window's crash)",
     {}, {2: TORSO, 4: LEGS, 6: BOOTS}, {2: TORSO, 4: LEGS, 6: BOOTS, 7: GUN}),
    # the second crash was a medkit's swap: a pocket now makes no new player, a weapon still swaps
    ("armour put in empty slots of a dressed player, then another weapon (the second crash's shape)",
     {2: TORSO, 4: LEGS, 6: BOOTS, 7: GUN, 8: AMMO},
     {0: HELMET_A, 2: TORSO, 3: BACK, 4: LEGS, 5: GLOVES, 6: BOOTS, 7: GUN, 8: AMMO},
     {0: HELMET_A, 2: TORSO, 3: BACK, 4: LEGS, 5: GLOVES, 6: BOOTS, 7: GUN_2, 8: AMMO, 13: MEDKIT}),
)


def crashes(data, built):
    out = []
    for what, made, dressed, then in SHAPES:
        kept, at_unload, at_swap = crash(data, built, made, dressed, then)
        out.append((what + (": the armour change keeps the shown player" if built else ": the armour change is the "
                            "game's swap"), kept))
        out.append((what + f": the lobby's unload and the next swap take the player out safely "
                    f"(faults: {at_unload and hex(at_unload)}, {at_swap if isinstance(at_swap, str) else at_swap and hex(at_swap)})",
                    at_unload is None and at_swap is None))
    return out


def lifetime(data):
    """Patch 300's profile through kept players and lobbies: made once and never let go (no player
    can read it after it is freed), each kept player put on it with the kit it was made from, and
    each one the game takes out (its swap, the lobby menu's unload) walking the pair it was made of."""
    lobby = Lobby(data)
    cpu = lobby.cpu
    say = []
    a = lobby.player(1, (0, 7))
    lobby.copy(1, {0: HELMET_A, 7: GUN})
    lobby.query()
    lobby.ready(a)
    lobby.idle(a)
    lobby.copy(2, {0: HELMET_B, 7: GUN})
    lobby.query()
    lobby.ready(lobby.player(2, (0, 7)))
    pinned = u32(cpu, a + 0x6B8)
    # kept a second time: the same profile, unchanged (its inventory still that kit's)
    lobby.copy(0, {0: HELMET_A, 7: GUN})
    lobby.query()
    lobby.ready(lobby.player(3, (0, 7)))
    say.append(("a player kept twice stays on the profile it was first put on, its kit the one it was made with",
                lobby.shown()[0] == a and u32(cpu, a + 0x6B8) == pinned and lobby.worn(pinned) == {0: HELMET_A, 7: GUN}))
    # a weapon change: the game's swap takes it out; the next player shown is made from copy 1
    lobby.copy(1, {0: HELMET_A, 7: GUN_2})
    lobby.query()
    b = lobby.player(4, (0, 7))
    word(cpu, b + 0x6B8, CHAR + 0x18 + PROFILE)
    calls = lobby.ready(b)
    say.append(("the game's swap takes the kept player out, walking its pair",
                [c[1] for c in calls if c[0] == "remove"] == [a] and lobby.unload(a) is None))
    lobby.idle(b)
    lobby.copy(2, {0: HELMET_B, 7: GUN_2})
    lobby.query()
    lobby.ready(lobby.player(5, (0, 7)))
    say.append(("the next player kept goes on the same profile, now holding its own kit",
                lobby.shown()[0] == b and u32(cpu, b + 0x6B8) == pinned
                and lobby.worn(pinned) == {0: HELMET_A, 7: GUN_2}))
    # the lobby menu's unload takes it out (remove(1)); a new lobby makes a player, dressed again
    say.append(("the lobby menu's unload takes the kept player out, walking its pair", lobby.unload(b) is None))
    word(cpu, CHAR + 0xD2B8, 0)
    c = lobby.player(6, (2,))
    lobby.copy(0, {2: TORSO})
    lobby.query()
    word(cpu, c + 0x6B8, CHAR + 0x18)
    lobby.ready(c)
    lobby.idle(c)
    lobby.copy(1, {0: HELMET_A, 2: TORSO})
    lobby.query()
    lobby.ready(lobby.player(7, (0, 2)))
    say.append(("after a lobby's unload the next kept player goes on it too, and its removal walks its pair",
                lobby.shown()[0] == c and u32(cpu, c + 0x6B8) == pinned and lobby.worn(pinned) == {2: TORSO}
                and lobby.unload(c) is None))
    say.append(("the profile was made once (one allocation through every keep and lobby)", lobby.mallocs == 1))
    return say


def hands(data):
    """What the shown player keeps: the weapon in its hands. An armour change with a pocket changed
    too keeps it; a second weapon changed behind the first too; a first weapon taken away (the
    second then in its hands) is the game's swap."""
    say = []
    for what, then, kept in (
            ("an armour change with a medkit put in a pocket keeps the shown player",
             {0: HELMET_B, 7: GUN, 10: GUN_2, 13: MEDKIT}, True),
            ("an armour change with the second weapon changed behind the first keeps the shown player",
             {0: HELMET_B, 7: GUN, 10: GUN_3}, True),
            ("the first weapon taken away (the second then held) is the game's swap",
             {0: HELMET_A, 10: GUN_2}, False)):
        lobby = Lobby(data)
        first = lobby.player(1, (0, 7, 10))
        lobby.copy(1, {0: HELMET_A, 7: GUN, 10: GUN_2})
        lobby.query()
        lobby.ready(first)
        lobby.idle(first)
        lobby.copy(2, then)
        lobby.query()
        new = lobby.player(2, tuple(then))
        lobby.ready(new)
        shown = lobby.shown()[0]
        say.append((what, shown == (first if kept else new) and lobby.unload(shown) is None))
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
    results = [("original: " + what, ok) for what, ok in scenario(original, False) + crashes(original, False)]
    results += scenario(bytes(patched), True) + crashes(bytes(patched), True) + lifetime(bytes(patched))
    results += hands(bytes(patched)) + squad(bytes(patched))
    failed = 0
    for what, ok in results:
        print(("ok   " if ok else "FAIL ") + what)
        failed += not ok
    if failed:
        sys.exit(f"{failed} of {len(results)} failed")
    print(f"all {len(results)} pass")


if __name__ == "__main__":
    main()
