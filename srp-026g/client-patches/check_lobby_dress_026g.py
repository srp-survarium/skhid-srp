"""Patch 300 in Unicorn: the lobby's own character draws the kit the movie shows; a look change is
a skin put on the player already shown, whose animation is never touched; a whole player is made
only for other hands; and no profile is written while a living player is on it.

The game's own code runs in the built exe: the lobby movie's call (lobby_menu::scaleform_callback
0x28C2C0, `srp_shown_kit`), setup_profile (0x284B10) with its profile copies, its creation data and
its callback, on_player_ready (0x284F20), the start of lobby_character::update (0x2849F0, the
patch's frame), the lobby menu's unload (0x21D100..) and inventory::unload_to_profile (0x2FD2D0).
Stubbed: the resources' query (its requests kept, their ends called by the check), the players'
virtual calls, the scene, the allocator's memory.

- the account's kit makes no player by itself (setup_profile returns before it writes anything);
  the patch's frame asks for one player, which is shown on a profile of its own;
- a look the movie shows (another helmet, the same gun): only its skin is asked for (class 55h,
  from a profile that is no copy of the character's); at the next frame the shown player takes it:
  every byte of the player but its model the same (its animation player and mixing tree in the
  middle of an idle clip), the scene calls of player::add_model, its own profile not written, the
  character's shown copy the new kit with the skin's part records;
- the look before is kept: changing back is the frame's own wear, nothing asked for;
- what is not drawn (a medkit in a pocket, the second weapon) asks for nothing and moves nothing;
  another item that looks the same only has the shown copy name it;
- two looks asked quickly: the first's skin is kept and never put on, the second's is;
- another gun: one player asked for, the game's swap; one whose hands are no longer asked for is
  let go and the shown one stays;
- every player taken out walks its profile and its inventory together: unload_to_profile, run for
  real, in the two crashes' shapes of revision 85 (2026-12-05), at the swap and at the lobby's
  unload; a player's profile is freed only after the player's last reference went;
- an upgrade window: the game's own way; a window that asks for what is shown makes nothing;
- the local player's five-minute rest with a simulated clock, the animation loader's callback,
  preview clip picks before and after armour and weapon changes, and resource release;
- the lobby menu's unload lets every kept skin and player go; a squad panel's character and the
  original exe: the game's swap.
"""
import os
from pathlib import Path
import struct
import sys

from unicorn import UC_HOOK_BLOCK, UC_HOOK_CODE, UC_HOOK_MEM_UNMAPPED, UC_PROT_ALL, UcError, x86_const as x

os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
from check_fov_026g import RETURN, STACK, base, image

SETUP, READY, UPDATE, CALLBACK, UNLOAD_MENU = 0x284B10, 0x284F20, 0x2849F0, 0x28C2C0, 0x21D100
MENU, CHAR, GAME, RENDERER = 0x30000000, 0x30100000, 0x30200000, 0x30400000
PLAYERS = 0x31000000                 # 0x10000 each
MODELS, RESULTS, STUBS, TREE = 0x32000000, 0x32100000, 0x32200000, 0x32300000
INVENTORIES, GEAR = 0x33000000, 0x33100000      # 0x400 an inventory; 0x800 an item
HEAP = 0x34000000                    # the game allocator's (malloc and free stubbed)
ACCOUNT, RECORDS, WINDOW, CALL = 0x35000000, 0x35010000, 0x35020000, 0x35030000
UNLOAD = 0x2FD2D0                    # inventory::unload_to_profile: AL the kit, (inventory, profile)
PROFILE, KIT, ITEMS, ITEM, SLOTS, PARTS = 0x4634, 0x704, 0x1568, 0xB4, 0x98, 0x4608
VT = STUBS + 0x800                   # the players' vtable
SEEN = 0x110                         # a render model instance's frame last seen (stage_visibility 0x1B6ABB)
SPAWN, INSERT, REMOVE, FINISH = STUBS + 0x10, STUBS + 0x20, STUBS + 0x30, STUBS + 0x40
# stubbed calls: address -> (name, stack bytes popped)
CALLS = {SPAWN: ("spawn", 0x10), INSERT: ("insert", 4), REMOVE: ("remove", 4), FINISH: ("finish", 0),
         0xE0210: ("release", 0), 0x1F3740: ("effects", 0), 0x21F40: ("scene_remove", 8),
         0x21CD0: ("scene_add", 0x10), 0x24FE0: ("material", 0x10), 0x25140: ("material_off", 0x10),
         0x253E0: ("visible", 0x10),
         0x2E18E0: ("gun_unload", 0), 0xE4F90: ("malloc", 4), 0x1539D0: ("free", 0), 0xE5B60: ("query", 0),
         0x111860: ("log_filter", 0), 0x111ED0: ("log", 0)}   # patch 48's "made in" line: not written
SCENE = ("scene_remove", "material_off", "scene_add", "material")
HELMET_A, HELMET_B, HELMET_C, GUN, GUN_2, GUN_3, PISTOL = 1001, 1002, 1003, 2001, 2002, 2003, 2101
MASK, TORSO, BACK, LEGS, GLOVES, BOOTS, AMMO, MEDKIT = 1101, 1201, 1301, 1401, 1501, 1601, 3001, 4001
TWIN_A = 5001                        # another helmet of HELMET_A's kind (an item's kind here: its id % 1000)
MUZZLE, GRIP, SCOPE = 6007, 6008, 6009   # three modules of the window's weapon, each by its own dict id
OWNED = (HELMET_A, HELMET_B, HELMET_C, GUN, GUN_2, GUN_3, PISTOL, MASK, TORSO, BACK, LEGS, GLOVES, BOOTS, AMMO, MEDKIT,
         TWIN_A, MUZZLE, GRIP, SCOPE)
DICTIONARY = GAME + 0x8000           # the items dictionary (game+53A4h)
UPGRADES, ROOM = 0x60, 0x6C          # an item record's upgrade vector {begin, end, capacity end}, its own room
KIT_ID = 77


def word(cpu, address, value):
    cpu.mem_write(address, struct.pack("<I", value))


def u32(cpu, address):
    return struct.unpack("<I", cpu.mem_read(address, 4))[0]


class Lobby:
    def __init__(self, data):
        cpu = self.cpu = image(data)
        cpu.mem_map(STACK - 0x100000, 0x100000, UC_PROT_ALL)      # a game thread's stack is 1 MiB (the PE's reserve)
        for at, size in ((MENU, 0x10000), (CHAR, 0x10000), (GAME, 0x10000), (RENDERER, 0x201000),
                         (PLAYERS, 0x100000), (MODELS, 0x20000), (RESULTS, 0x10000), (STUBS, 0x1000),
                         (TREE, 0x1000), (INVENTORIES, 0x10000), (GEAR, 0x200000), (HEAP, 0x400000),
                         (ACCOUNT, 0x10000), (RECORDS, 0x10000), (WINDOW, 0x10000), (CALL, 0x1000)):
            cpu.mem_map(at, size, UC_PROT_ALL)
        word(cpu, 0x870118, STUBS + 0x100)                       # GetCurrentThreadId: 1
        cpu.mem_write(STUBS + 0x100, bytes.fromhex("b801000000c3"))
        # the patches' log (CreateFileW, WriteFile, CloseHandle): what is written is kept
        self.logged = b""
        for slot, stub, code in ((0x870048, STUBS + 0x180, "b807000000c21c00"), (0x870108, STUBS + 0x190, "b801000000c21400"),
                                 (0x870040, STUBS + 0x1A0, "b801000000c20400")):
            word(cpu, slot, stub)
            cpu.mem_write(stub, bytes.fromhex(code))
        cpu.hook_add(UC_HOOK_CODE, self.write_file, begin=STUBS + 0x190, end=STUBS + 0x190)
        for slot, stub, value in ((0x870158, STUBS + 0x1C0, 0), (0x870150, STUBS + 0x1E0, 10_000_000)):
            word(cpu, slot, stub)                                 # QueryPerformanceCounter, -Frequency
            # mov eax,[esp+4] / mov dword [eax],value / mov dword [eax+4],0 / mov eax,1 / ret 4
            cpu.mem_write(stub, bytes.fromhex("8b442404c700") + struct.pack("<I", value) + bytes.fromhex("c7400400000000b801000000c20400"))
        for slot, stub in ((0x1C, SPAWN), (0x20, INSERT), (0x24, REMOVE), (0x28, FINISH)):
            word(cpu, VT + slot, stub)
        word(cpu, MENU + 0x694, CHAR)
        word(cpu, MENU + 0x9C, GAME)
        word(cpu, MENU + 0x6A0, ACCOUNT)
        word(cpu, GAME + 0x53A4, DICTIONARY)                      # the items dictionary (the player request names it)
        for copy in range(3):                                     # the character's copies, constructed
            self.vectors(CHAR + 0x18 + copy * PROFILE)
        word(cpu, MENU + 0xF0 + 0x5B8 + 0x2A24, MENU)             # the flash handler's logic's menu
        word(cpu, MENU + 0x4, 0)                                  # the scene (not reference counted)
        word(cpu, GAME + 0x5360, RENDERER)
        word(cpu, RENDERER + 0x200064, RENDERER + 0x1000)         # the scene renderer (stubbed)
        word(cpu, CHAR + 0xD2BC, MENU)
        word(cpu, CHAR + 0xD2C4, 0xFFFFFFFF)
        word(cpu, 0x1F1D60C, 1)                                   # the log filtered: patch 48 asks LOG_FILTER
        word(cpu, 0x1F1D9C4, STUBS + 0x900)                       # the game's allocator (its malloc a stub)
        self.heap = HEAP
        self.live = {}                                            # the allocator's blocks not freed
        self.freed = []
        self.calls = []
        self.matrices = []
        self.queries = []                                         # (class, entry, object, profile, kit)
        self.players = 0
        cpu.hook_add(UC_HOOK_CODE, self.stub, begin=STUBS, end=STUBS + 0x7FF)
        for at in CALLS:
            if at < STUBS:
                cpu.hook_add(UC_HOOK_CODE, self.stub, begin=at, end=at)
        # the account's inventory: a record of each item it owns
        for n, item in enumerate(OWNED):
            cpu.mem_write(RECORDS + n * ITEM, struct.pack("<IH", item, item % 1000) + bytes(ITEM - 6))
        word(cpu, ACCOUNT + PROFILE, RECORDS)
        word(cpu, ACCOUNT + PROFILE + 4, RECORDS + len(OWNED) * ITEM)
        self.revision = 5

    def write_file(self, cpu, *_):
        sp = cpu.reg_read(x.UC_X86_REG_ESP)
        self.logged += bytes(cpu.mem_read(u32(cpu, sp + 8), u32(cpu, sp + 12)))

    def stub(self, cpu, address, size, data):
        if address not in CALLS:
            return
        name, pops = CALLS[address]
        sp = cpu.reg_read(x.UC_X86_REG_ESP)
        args = struct.unpack("<5I", cpu.mem_read(sp + 4, 20))
        this, eax = cpu.reg_read(x.UC_X86_REG_ECX), cpu.reg_read(x.UC_X86_REG_EAX)
        self.calls.append((name, this, eax, cpu.reg_read(x.UC_X86_REG_ESI), args))
        if name == "scene_add":                                   # the matrix it is added with, as the command copies it
            self.matrices.append(struct.unpack("<16f", cpu.mem_read(args[2], 64)))
        if name == "log_filter":
            cpu.reg_write(x.UC_X86_REG_EAX, 0)
        if name == "malloc":
            cpu.reg_write(x.UC_X86_REG_EAX, self.heap)
            self.live[self.heap] = eax
            self.heap += (eax + 0xFFF) & ~0xFFF
        if name == "free":
            self.freed.append(eax)
            self.live.pop(eax, None)
        if name == "query":
            # EAX the request {path, class}, the callback (a boost function: its functor's member
            # and object), the user data (a variant: +8 the profile, +0Ch the kit)
            request_class = u32(cpu, eax + 4)
            callback = struct.unpack("<8I", cpu.mem_read(args[0], 32))
            entry = next(v for v in callback[2:] if base.ARENA_VA <= v < base.ARENA_VA + base.ARENA_LIMIT or v == READY)
            target = callback[callback.index(entry) + 2]
            if entry != READY:
                # Skin and ahead-player callbacks take a serial as their object.
                # Their profile is in the request variant, not on the character.
                profile = u32(cpu, u32(cpu, args[2]) + 8)
            else:                                                 # stock player: the copy after the shown one
                profile = target + 0x18 + (cpu.mem_read(target + 0xD2B4, 1)[0] + 1) % 3 * PROFILE
            self.queries.append({"class": request_class, "entry": entry, "object": target, "profile": profile})
            cpu.reg_write(x.UC_X86_REG_EAX, 0x100 + len(self.queries))
        ret = u32(cpu, sp)
        cpu.reg_write(x.UC_X86_REG_ESP, sp + 4 + pops)
        cpu.reg_write(x.UC_X86_REG_EIP, ret)

    def run(self, start, until, stack=(), **registers):
        """The game's code from `start` until `until`: every stubbed call made, in order."""
        cpu, sp = self.cpu, STACK + 0x8000
        cpu.mem_write(sp, struct.pack(f"<{1 + len(stack)}I", RETURN, *stack))
        cpu.reg_write(x.UC_X86_REG_ESP, sp)
        for name, value in registers.items():
            cpu.reg_write(getattr(x, "UC_X86_REG_" + name.upper()), value)
        self.calls = []
        blocks = []
        trace = cpu.hook_add(UC_HOOK_BLOCK, lambda uc, address, size, data: blocks.append(address))
        try:
            cpu.emu_start(start, until, count=4000000)
        except UcError as error:
            raise AssertionError(f"{start:#x}: {error} at {cpu.reg_read(x.UC_X86_REG_EIP):#x} after "
                                 + " ".join(f"{b:#x}" for b in blocks[-12:]) + f"; logged {self.logged!r}") from error
        finally:
            cpu.hook_del(trace)
        if cpu.reg_read(x.UC_X86_REG_EIP) != until:
            raise AssertionError(f"{start:#x} did not reach {until:#x}")
        return [c for c in self.calls if c[0] not in ("log_filter", "log", "malloc", "free")]

    def profile(self, at, worn, others=None):
        """A profile at `at` whose kit 0 wears `worn` {slot: item id}, as the server would send it;
        each other kit `others` {kit: worn} gives, else the same."""
        others = others or {}
        cpu = self.cpu
        inventory = bytes(cpu.mem_read(at + PROFILE, 8))
        cpu.mem_write(at, bytes(PROFILE))
        cpu.mem_write(at + PROFILE, inventory)
        cpu.mem_write(at + 8, b"Tester\0")
        cpu.mem_write(at + 0x57, b"\x03" if others else b"\x01")  # one kit unless others are told
        for kit in range(3):
            cpu.mem_write(at + SLOTS + kit * KIT, b"\xff\xff\x00\x00" * 23)
            word(cpu, at + 0x754 + kit * KIT, KIT_ID + kit)
        items = sorted({item for kit in [worn, *others.values()] for item in kit.values()})
        for n, item in enumerate(items):
            cpu.mem_write(at + ITEMS + n * ITEM, struct.pack("<IH", item, item % 1000) + bytes(ITEM - 6))
        for kit in range(3):                                      # every kit as kit 0 unless told
            for slot, item in others.get(kit, worn).items():
                cpu.mem_write(at + SLOTS + kit * KIT + 4 * slot, struct.pack("<HH", items.index(item), 1))
        cpu.mem_write(at + 0x1564, bytes([len(items)]))
        self.revision += 1
        word(cpu, at + 0x45FC, self.revision)

    def vectors(self, at):
        """Each item record of the profile at `at` has its upgrade vector in its own room, empty
        (as the profile's constructor makes it), unless it holds `records` already."""
        for n in range(69):
            record = at + ITEMS + n * ITEM
            if u32(self.cpu, record + UPGRADES) == 0:
                self.cpu.mem_write(record + UPGRADES, struct.pack("<3I", record + ROOM, record + ROOM, record + ITEM))

    def upgrades(self, profile, item):
        """The upgrade records of `item` in `profile`'s table: (id, dict id, value, slot) each."""
        cpu = self.cpu
        for n in range(cpu.mem_read(profile + 0x1564, 1)[0]):
            record = profile + ITEMS + n * ITEM
            if u32(cpu, record) == item:
                begin, end = u32(cpu, record + UPGRADES), u32(cpu, record + UPGRADES + 4)
                return [struct.unpack("<IIQB", cpu.mem_read(at, 17)) for at in range(begin, end, 0x18)]
        return None

    def set_upgrades(self, profile, item, records):
        """`item`'s records in `profile` become `records`, in the record's own room."""
        cpu = self.cpu
        for n in range(cpu.mem_read(profile + 0x1564, 1)[0]):
            record = profile + ITEMS + n * ITEM
            if u32(cpu, record) == item:
                for k, r in enumerate(records):
                    cpu.mem_write(record + ROOM + k * 0x18, struct.pack("<IIQB", *r) + bytes(7))
                cpu.mem_write(record + UPGRADES, struct.pack("<3I", record + ROOM, record + ROOM + 0x18 * len(records),
                                                             record + ITEM))

    def modules(self, host, modules):
        """The movie's srp_near_modules: the window's weapon, then a module's id and its slot each."""
        cpu = self.cpu
        values = [host] + [v for item, slot in modules for v in (item, slot)]
        cpu.mem_write(CALL, b"srp_near_modules\0")
        for n, value in enumerate(values):
            cpu.mem_write(CALL + 0x100 + 24 * n, struct.pack("<IIII", 0, 4, value, 0) + bytes(8))
        self.run(CALLBACK, RETURN, (0, CALL, CALL + 0x100, len(values)), ecx=MENU + 0xF0)
        return cpu.reg_read(x.UC_X86_REG_EAX) & 0xFF

    def server(self, worn):
        """The server's account with kit 0 wearing `worn`: the lobby's refresh calls setup_profile."""
        self.profile(ACCOUNT, worn)
        return self.setup(ACCOUNT)

    def setup(self, profile, character=CHAR):
        return self.run(SETUP, RETURN, (character, 0), eax=profile)

    def view(self, worn, kit=0):
        """The movie's srp_shown_kit: the kit's id, then a slot and an item id for each item worn."""
        cpu = self.cpu
        values = [KIT_ID + kit] + [v for slot, item in sorted(worn.items()) for v in (slot, item)]
        cpu.mem_write(CALL, b"srp_shown_kit\0")
        for n, value in enumerate(values):
            cpu.mem_write(CALL + 0x100 + 24 * n, struct.pack("<IIII", 0, 4, value, 0) + bytes(8))
        self.run(CALLBACK, RETURN, (0, CALL, CALL + 0x100, len(values)), ecx=MENU + 0xF0)
        return cpu.reg_read(x.UC_X86_REG_EAX) & 0xFF

    def near(self, pieces):
        """The movie's srp_near_items: a slot and an item id for each piece the player is near."""
        cpu = self.cpu
        values = [v for slot, item in pieces for v in (slot, item)]
        cpu.mem_write(CALL, b"srp_near_items\0")
        for n, value in enumerate(values):
            cpu.mem_write(CALL + 0x100 + 24 * n, struct.pack("<IIII", 0, 4, value, 0) + bytes(8))
        self.run(CALLBACK, RETURN, (0, CALL, CALL + 0x100, len(values)), ecx=MENU + 0xF0)
        return cpu.reg_read(x.UC_X86_REG_EAX) & 0xFF

    def frame(self, character=CHAR):
        """The start of lobby_character::update for `character`: the patch's frame."""
        return self.run(UPDATE, UPDATE + 8, (character, 0, 0))

    def player(self, worn=()):
        """A new player: its vtable, a model (with its render reference) and material, and its
        inventory as made from a kit wearing `worn` (slots): an item in each."""
        self.players += 1
        n = self.players
        p = PLAYERS + n * 0x10000
        cpu = self.cpu
        cpu.mem_write(p, bytes(0x10000))
        word(cpu, p, VT)
        word(cpu, p + 0xF290, MODELS + n * 0x1000)
        word(cpu, MODELS + n * 0x1000 + 0xD0, 1)                 # the player's reference of its model
        word(cpu, p + 0xF294, MODELS + n * 0x1000 + 0x800)
        word(cpu, p + 0xF474, MENU)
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

    def made(self, character=CHAR):
        """The player query asked last ends: a player made of its profile's kit, on that profile;
        on_player_ready with it. (the player, the calls made)"""
        query = self.queries.pop()
        assert query["class"] == 0x54
        if query["entry"] == READY:
            assert query["object"] == character
        new = self.player(self.worn(query["profile"]))
        word(self.cpu, new + 0x6B8, query["profile"])
        result = RESULTS + self.players * 0x400
        word(self.cpu, result + 0x12C, new)
        word(self.cpu, result + 0x38, 1)
        calls = self.run(query["entry"], RETURN, (result,), ecx=query["object"])
        if query["entry"] != READY:
            # The ahead callback leaves the result for the next lobby frame.
            calls += self.frame()
        return new, calls

    def skinned(self, model, parts=b""):
        """The skin query asked last ends with `model` (0: none made), its cook having written
        `parts` into the profile it was made from. (the profile, what it wore, the calls made)"""
        cpu = self.cpu
        query = self.queries.pop()
        assert query["class"] == 0x55
        cpu.mem_write(query["profile"] + PARTS, parts)
        worn = self.worn(query["profile"])
        result = RESULTS + 0x8000
        cpu.mem_write(result, bytes(0x400))
        word(cpu, result + 0x38, 1)
        word(cpu, result + 0x12C, model)
        calls = self.run(query["entry"], RETURN, (result,), ecx=query["object"])
        return query["profile"], worn, calls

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

    def worn(self, profile, kit=0):
        """The item ids kit `kit` of `profile` wears, by slot."""
        out = {}
        for slot in range(23):
            index = struct.unpack("<H", self.cpu.mem_read(profile + SLOTS + kit * KIT + 4 * slot, 2))[0]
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

    def shown(self):
        return u32(self.cpu, CHAR + 0xD2B8)

    def mirror(self):
        """The character's shown copy."""
        return CHAR + 0x18 + self.cpu.mem_read(CHAR + 0xD2B4, 1)[0] * PROFILE

    def own(self, p):
        """Whether player p is on a profile of its own: no copy of the character's, not the account's."""
        profile = u32(self.cpu, p + 0x6B8)
        return profile in self.live and self.live[profile] == PROFILE

    def first(self, worn):
        """A lobby's first player of the account's kit `worn`, shown and in the middle of its idle."""
        self.server(worn)
        player, _ = self.made()
        self.idle(player)
        self.frame()
        return player


REST = tuple(0x36000000 + 0x40000 * n for n in range(10))
REST_IN, REST_IDLE, REST_OUT, SIDE_IN, SIDE_OUT, EMPTY_IN, EMPTY_OUT, SIDE_IDLE, HEAVY_IN, HEAVY_OUT = REST
STANDING = 0x36280000
HELD = GEAR + 0x180000
HELD_MODELS = (GEAR + 0x190000, GEAR + 0x191000)


class RestLobby(Lobby):
    """The same lobby with a running performance counter and a class-31h clip query."""

    def __init__(self, data):
        super().__init__(data)
        cpu = self.cpu
        self.ms = 100_000                         # an existing process when the lobby opens
        self.rest_queries = []
        cpu.mem_map(REST_IN, 0x300000, UC_PROT_ALL)
        # Class 31h yields a baked animation (0x3B4F40), not the file
        # header. Use the actual sizes and event offsets observed in Wine.
        # Only the header is read here. pick() supplies the lexeme.
        for resource in (*REST, STANDING):
            size, offset = {REST_IDLE: (100184, 0x1868C), REST_OUT: (229024, 0x37DD4)}.get(resource, (227844, 0x37938))
            node = resource + 0x100
            word(cpu, resource + 0xDC, 1)
            word(cpu, resource + 0xD4, node)
            word(cpu, resource + 0x5C, size)
            cpu.mem_write(node + 0x34, struct.pack("<7I", 28, 70, 4, offset, 70, 0x13CC, 0))
        self.actor = self.first({0: HELMET_A, 7: GUN})
        cpu.mem_write(self.actor + 0x33C, b"\1")
        word(cpu, self.actor + 0x128, HELD)
        word(cpu, HELD, 0xA04174)
        word(cpu, HELD + 0x1820, 0xA04C34)
        word(cpu, HELD + 0x180C, MENU)
        word(cpu, HELD + 0x1810, HELD_MODELS[0])
        word(cpu, HELD + 0x1808, HELD + 0x8000)
        word(cpu, HELD + 0x8000 + 0x108, HELD_MODELS[1])
        for model in HELD_MODELS:
            word(cpu, model + 0x108, model + 0x300)
            cpu.mem_write(model + 0x300 + 0x10D, b"\1")

    def stub(self, cpu, address, size, data):
        sp = cpu.reg_read(x.UC_X86_REG_ESP)
        if address == STUBS + 0x1C0:             # QueryPerformanceCounter, frequency 10 MHz
            cpu.mem_write(u32(cpu, sp + 4), struct.pack("<Q", self.ms * 10_000))
            cpu.reg_write(x.UC_X86_REG_EAX, 1)
            cpu.reg_write(x.UC_X86_REG_ESP, sp + 8)
        elif address == 0xE5B60 and u32(cpu, cpu.reg_read(x.UC_X86_REG_EAX) + 4) == 0x31:
            requests, count = cpu.reg_read(x.UC_X86_REG_EAX), cpu.reg_read(x.UC_X86_REG_ECX)
            paths = [(bytes(cpu.mem_read(u32(cpu, requests + i * 8), 90)).split(b"\0")[0], u32(cpu, requests + i * 8 + 4))
                     for i in range(count)]
            self.rest_queries.append((paths, bytes(cpu.mem_read(u32(cpu, sp + 4), 32))))
            cpu.reg_write(x.UC_X86_REG_EAX, 0x700)
            cpu.reg_write(x.UC_X86_REG_ESP, sp + 4)
        else:
            return super().stub(cpu, address, size, data)
        cpu.reg_write(x.UC_X86_REG_EIP, u32(cpu, sp))

    def finish_rest(self, clips=REST):
        result, function = RESULTS + 0xA000, RESULTS + 0xB000
        _, callback = self.rest_queries.pop()
        self.cpu.mem_write(function, callback)
        word(self.cpu, result + 0x38, len(clips))
        for index, resource in enumerate(clips):
            word(self.cpu, result + 0x128 + index * 0x2E0, resource)
        # The game's invoker for a boost function bound by 0x176D0.
        self.run(0x3AAA20, RETURN, (function + 8, result))

    def refs(self):
        return [(u32(self.cpu, clip + 0xDC), u32(self.cpu, clip + 0x100 + 0x2C)) for clip in REST]

    def at(self, elapsed):
        """One frame, reporting need_to_select_animations before the player's tick consumes it."""
        self.ms = 100_000 + elapsed
        self.frame()
        site = self.actor + 0x33E
        value = self.cpu.mem_read(site, 1)[0]
        self.cpu.mem_write(site, b"\0")
        return value

    def playing(self, clip, frame):
        """One item clip followed by the character's preview in the actual mixing tree."""
        cpu = self.cpu
        states = TREE + 0xA00
        word(cpu, TREE + 0x10, states)
        word(cpu, TREE + 0x20, 2)
        for i, resource in enumerate((STANDING, clip)):
            state, node, interval = states + 0xB0 * i, TREE + 0xC00 + 0x80 * i, TREE + 0xD00 + 0x40 * i
            word(cpu, state + 0xA8, node)
            word(cpu, state + 0x5C, 1)
            cpu.mem_write(state + 0x64, struct.pack("<f", (frame + .01) / 30 if i else 5.0))
            word(cpu, node + 0x18, interval)
            word(cpu, interval + 0x14, resource)

    def pick(self, other=None, count=9):
        """A pick of slot 1, through the game's own exchange of the reference at +38h.
        Supply the resulting lexeme's first interval, then run the start hook."""
        cpu = self.cpu
        state = TREE + (0x500 if other else 0x100)
        selector, slots, parameters, interval = state + 0x100, state + 0x180, state + 0x200, state + 0x280
        word(cpu, state + 0x18, selector)
        word(cpu, selector + 0x44, other or self.actor)
        word(cpu, state + 0x30, slots)
        word(cpu, state + 0x34, count)
        word(cpu, slots + 4, STANDING)
        self.run(0x296D1E, 0x296D68, ebx=state, eax=1)
        picked = u32(cpu, state + 0x38)
        assert u32(cpu, slots + 4) == picked
        word(cpu, parameters + 0x1C, interval)
        word(cpu, parameters + 0x34, 1)
        word(cpu, interval, picked)
        self.run(0x296E29, 0x296E30, ebx=state, edi=parameters)
        assert u32(cpu, slots + 4) == STANDING
        return picked

    def pick_empty(self, other=None):
        """Unarmed players select outside player_logic_preview_state.
        Run through the empty_hands slot read and reference acquisition."""
        cpu = self.cpu
        slot = TREE + 0x980
        word(cpu, HELD + 0x158, other or self.actor)
        word(cpu, slot, STANDING)
        self.run(0x299977, 0x2999B3, ebx=HELD, edi=slot, esi=0)
        assert u32(cpu, slot) == STANDING
        return cpu.reg_read(x.UC_X86_REG_ESI)

    def hands(self):
        return [(u32(self.cpu, HELD + 0x1A20 + n * 0x33C + 0x330), u32(self.cpu, HELD + 0x20F0 + n * 0x130C + 0x1304))
                for n in range(2)]

    def draw(self, hidden):
        """Stop at the skeleton submission if hidden, the native held draw otherwise.
        Mirror the renderer's in-scene bit for each queued add and remove."""
        calls = self.run(0x2477C8, 0x2477DF if hidden else 0x2477CE,
                         ebx=self.actor, ebp=TREE + 0x900, eax=self.actor + 0x40C)
        for name, _, reference, _, _ in calls:
            assert name in ("scene_add", "scene_remove")
            self.cpu.mem_write(u32(self.cpu, reference) + 0x10D, bytes([name == "scene_add"]))
        return [(call[0], call[2] - 0x108) for call in calls]


def rest(data):
    out = []
    lobby = RestLobby(data)
    paths = [(b"resources/animations/single/human/camp/sit_ground_foot_" + suffix, 0x31)
             for suffix in (b"in", b"idle", b"out", b"in_side", b"out_side", b"in_empty", b"out_empty", b"idle_side", b"in_heavy", b"out_heavy")]
    out.append(("rest: standing before the five-second preload window",
                lobby.at(294_999) == 0 and not lobby.rest_queries and lobby.pick() == STANDING))
    out.append(("rest: request all ten managed animation stems together, once at 295 seconds",
                lobby.at(295_000) == 0 and lobby.at(295_001) == 0 and [q[0] for q in lobby.rest_queries] == [paths]))
    lobby.finish_rest()
    out.append(("rest: all clip references held, no pin left, still standing just before five minutes",
                lobby.refs() == [(2, 0)] * len(REST) and lobby.at(299_999) == 0 and lobby.pick() == STANDING))
    out.append(("rest: select again at five minutes, leaving another player's selection untouched",
                lobby.at(300_000) == 1 and lobby.pick(lobby.player()) == STANDING and lobby.pick() == REST_IN))
    lobby.playing(REST_IN, 32)
    out.append(("rest: hands still follow switch events and both models stay drawn until the back",
                lobby.hands() == [(0, 0)] * 2 and lobby.at(301_480) == 0 and not lobby.draw(False)))
    lobby.playing(REST_IN, 33)
    out.append(("rest: both models stay on the backpack through the descent",
                lobby.at(301_500) == 0 and not lobby.draw(False)))
    lobby.playing(REST_IN, 99)
    out.append(("rest: even a long frame leaves the descent running until the animation reaches its tail",
                lobby.at(304_000) == 0 and not lobby.draw(False)))
    lobby.playing(REST_IN, 100)
    out.append(("rest: blend into the loop before the entrance wraps and keep both hands free",
                lobby.at(304_040) == 1 and lobby.pick() == REST_IDLE and lobby.hands() == [(5, 4)] * 2
                and lobby.at(305_800) == 0 and lobby.pick() == REST_IDLE))
    lobby.view({0: HELMET_A, 7: GUN, 13: MEDKIT})
    out.append(("rest: an item in a pocket leaves the same player squatting",
                lobby.at(306_000) == 0 and lobby.pick() == REST_IDLE))
    # A different item of the same appearance neither cooks nor replaces a player.
    lobby.view({0: TWIN_A, 7: GUN})
    out.append(("rest: armour changed in place, stand up with both models on the backpack",
                lobby.at(306_000) == 1 and lobby.shown() == lobby.actor and lobby.pick() == REST_OUT and not lobby.draw(False)))
    lobby.playing(REST_OUT, 59)
    out.append(("rest: finish rising before reaching back", lobby.at(307_980) == 0 and not lobby.draw(False)))
    lobby.playing(REST_OUT, 60)
    out.append(("rest: both models stay in the scene during the draw",
                lobby.at(308_000) == 0 and not lobby.draw(False)))
    lobby.playing(REST_OUT, 101)
    out.append(("rest: blend back into the ordinary clip without an instant hand reset before the rise wraps",
                lobby.at(309_780) == 1 and lobby.pick() == STANDING and lobby.hands() == [(5, 4)] * 2))
    out.append(("rest: the equipment change restarts the full five minutes without another query",
                lobby.at(605_999) == 0 and lobby.at(606_000) == 1 and not lobby.rest_queries
                and lobby.pick() == REST_IN and lobby.at(610_540) == 0 and lobby.pick() == REST_IDLE))
    lobby.playing(REST_IDLE, 0)
    lobby.view({0: TWIN_A, 7: GUN, 10: PISTOL})
    out.append(("rest: a secondary weapon also asks for the rise, even when the first stays equipped",
                lobby.at(610_550) == 1 and lobby.pick() == REST_OUT and lobby.at(615_100) == 0 and lobby.pick() == STANDING))
    lobby.run(UNLOAD_MENU, 0x21D15C, ebp=MENU, ebx=0)
    out.append(("rest: unloading the lobby returns all ten references", lobby.refs() == [(1, 0)] * len(REST)))

    side = RestLobby(data)
    side.at(295_000)
    side.finish_rest()
    out.append(("rest: one-handed preview uses the hip action with independent hands",
                side.at(300_000) == 1 and side.pick(count=4) == SIDE_IN and side.hands() == [(5, 4)] * 2))
    side.playing(SIDE_IN, 9)
    out.append(("rest: the sidearm stays drawn until the wrist reaches the hip",
                side.at(300_300) == 0 and not side.draw(False)))
    side.playing(SIDE_IN, 10)
    out.append(("rest: both models stay at the hip",
                side.at(300_340) == 0 and not side.draw(False)))
    side.playing(SIDE_IN, 84)
    out.append(("rest: one-handed descent ends in the seated loop at the hip",
                side.at(302_800) == 1 and side.pick(count=4) == SIDE_IDLE))
    side.view({0: TWIN_A, 7: GUN})
    out.append(("rest: one-handed rise keeps the models in the scene",
                side.at(303_000) == 1 and side.pick(count=4) == SIDE_OUT))
    side.playing(SIDE_OUT, 68)
    out.append(("rest: the hand reaches the hip before the sidearm appears",
                side.at(305_270) == 0 and not side.draw(False)))
    side.playing(SIDE_OUT, 69)
    out.append(("rest: the sidearm returns in the right hand",
                side.at(305_300) == 0 and not side.draw(False)))
    side.playing(SIDE_OUT, 84)
    # The draw's last cues leave one hand free and the other on its
    # lobby locator. This pick must never snap both to the same item.
    word(side.cpu, HELD + 0x1A20 + 0x33C + 0x330, 3)
    word(side.cpu, HELD + 0x20F0 + 0x130C + 0x1304, 3)
    out.append(("rest: the pistol's free hand stays free on the ordinary pick",
                side.at(305_800) == 1 and side.pick(count=4) == STANDING and side.hands() == [(5, 4), (3, 3)]))

    heavy = RestLobby(data)
    heavy.at(295_000)
    heavy.finish_rest()
    out.append(("rest: the heavy list uses its own low carry",
                heavy.at(300_000) == 1 and heavy.pick(count=2) == HEAVY_IN))

    empty = RestLobby(data)
    word(empty.cpu, HELD, 0xA0BA6C)
    empty.at(295_000)
    empty.finish_rest()
    out.append(("rest: the native unarmed selector skips the switch on the displayed player alone",
                empty.at(300_000) == 1 and empty.pick_empty(empty.player()) == STANDING and empty.pick_empty() == EMPTY_IN))
    empty.playing(EMPTY_IN, 60)
    out.append(("rest: sit down in two seconds with empty hands",
                empty.at(302_000) == 1 and empty.pick_empty() == REST_IDLE))
    empty.view({0: TWIN_A, 7: GUN})
    out.append(("rest: no held item skips the draw on the rise too",
                empty.at(303_000) == 1 and empty.pick_empty() == EMPTY_OUT))
    empty.playing(EMPTY_OUT, 60)
    out.append(("rest: stand normally with empty hands",
                empty.at(305_000) == 1 and empty.pick_empty() == STANDING))

    missing = RestLobby(data)
    missing.at(295_000)
    missing.finish_rest((*REST[:-1], 0))
    out.append(("rest: missing rise keeps the standing idle, without a partial set or repeated requests",
                missing.at(300_000) == 0 and missing.pick() == STANDING and missing.refs() == [(1, 0)] * len(REST)
                and not missing.rest_queries))
    unbaked = RestLobby(data)
    unbaked.at(295_000)
    unbaked.cpu.mem_write(REST_IDLE + 0x134, struct.pack("<HBB", 70, 4, 0))
    unbaked.finish_rest()
    out.append(("rest: an unconverted disk header releases the whole set and keeps the standing preview",
                unbaked.at(300_000) == 0 and unbaked.pick() == STANDING and unbaked.refs() == [(1, 0)] * len(REST)))
    late = RestLobby(data)
    late.at(295_000)
    late.run(UNLOAD_MENU, 0x21D15C, ebp=MENU, ebx=0)
    late.finish_rest()
    out.append(("rest: a query that ends after unload releases every clip", late.refs() == [(1, 0)] * len(REST)))
    return out


def names(calls):
    return [c[0] for c in calls]


def seen(calls):
    """The set_model_visible calls of `calls`: (the model's reference, the surface id, the views)."""
    return [c[4][1:4] for c in calls if c[0] == "visible"]


def scenario(data):
    lobby = Lobby(data)
    cpu = lobby.cpu
    say = []
    kit = {0: HELMET_A, 7: GUN, 8: AMMO}
    # the lobby's first player: the game's own setup_profile makes it
    lobby.server(kit)
    say.append(("the lobby's first player is asked for by setup_profile itself (class 54h, the game's callback)",
                [(q["class"], q["entry"]) for q in lobby.queries] == [(0x54, READY)]
                and lobby.worn(lobby.queries[0]["profile"]) == kit))
    lobby.frame()
    lobby.server(kit)
    say.append(("and no second one while it is made", len(lobby.queries) == 1))
    first, calls = lobby.made()
    say.append(("the first player is spawned and inserted, on a profile of its own, the kit it was made with",
                lobby.shown() == first and names(calls)[:1] == ["spawn"] and "insert" in names(calls)
                and lobby.own(first) and lobby.worn(u32(cpu, first + 0x6B8)) == kit))
    lobby.idle(first)
    own = u32(cpu, first + 0x6B8)
    own_bytes = bytes(cpu.mem_read(own, PROFILE))
    say.append(("a frame with nothing asked does nothing", lobby.frame() == [] and not lobby.queries))

    # what is not drawn: a medkit in a pocket, the second weapon behind the first
    copies_before = bytes(cpu.mem_read(CHAR + 0x18, 3 * PROFILE))
    quiet = lobby.server({**kit, 13: MEDKIT, 10: PISTOL})
    say.append(("with a player shown the account's kit makes none by itself: setup_profile returns before it "
                "writes anything", quiet == [] and not lobby.queries
                and bytes(cpu.mem_read(CHAR + 0x18, 3 * PROFILE)) == copies_before))
    say.append(("a medkit and a second weapon behind the first: nothing asked for, nothing moved",
                lobby.frame() == [] and not lobby.queries and lobby.shown() == first))
    lobby.server(kit)

    # the movie shows another helmet: its skin alone, put on at the next frame
    helmet_b = {0: HELMET_B, 7: GUN, 8: AMMO}
    handled = lobby.view(helmet_b)
    say.append(("srp_shown_kit is taken (al 1) and asks for nothing by itself", handled == 1 and not lobby.queries))
    lobby.frame()
    copies = range(CHAR + 0x18, CHAR + 0x18 + 3 * PROFILE)
    say.append(("the frame asks for its skin alone (class 55h), from a profile that is no copy of the character's",
                [q["class"] for q in lobby.queries] == [0x55] and lobby.queries[0]["profile"] not in copies
                and lobby.queries[0]["profile"] != ACCOUNT and lobby.worn(lobby.queries[0]["profile"]) == helmet_b))
    say.append(("the old look stays while it is made: frames move nothing", lobby.frame() == [] and len(lobby.queries) == 1))
    skin_b = MODELS + 0x10000
    parts = bytes(range(0x40, 0x40 + 23))
    cooked, _, calls = lobby.skinned(skin_b, parts)
    say.append(("the skin's end touches nothing of the scene and lets its profile go",
                calls == [] and cooked in lobby.freed and u32(cpu, first + 0xF290) == MODELS + 0x1000))
    old_model = MODELS + 0x1000
    for model, frame in ((old_model, 5000), (skin_b, 0)):        # their render instances, +110h the renderer's frame
        word(cpu, model + 0x108, model + 0x400)
        word(cpu, model + 0x400 + SEEN, frame)
    before = bytes(cpu.mem_read(first, 0x10000))
    calls = lobby.frame()
    after = bytes(cpu.mem_read(first, 0x10000))
    clip = struct.unpack("<IIff", cpu.mem_read(TREE, 16))
    say.append(("at the next frame the shown player takes the skin: no player spawned, inserted or taken out",
                lobby.shown() == first and u32(cpu, first + 0xF290) == skin_b
                and not {"spawn", "insert", "remove", "finish", "query"} & set(names(calls))))
    say.append(("every byte of the player but its model is as before: its animation player and mixing tree "
                "(the idle's clip, interval, time and weight: 0x5150, 1, 2.75 s, 1.0), its material, its profile",
                before[:0xF290] == after[:0xF290] and before[0xF294:] == after[0xF294:] and clip == (0x5150, 1, 2.75, 1.0)))
    scene = [(c[0], c[2] if c[0] == "scene_add" or c[0] == "scene_remove" else c[4][1], c[4]) for c in calls if c[0] in SCENE]
    say.append(("the old model leaves the scene and its material comes off it, the new one enters at the player's "
                "transform, the material appended for both passes",
                [s[:2] for s in scene] == [("scene_remove", old_model + 0x108), ("material_off", old_model + 0x108),
                                           ("material_off", old_model + 0x108), ("scene_add", skin_b + 0x108),
                                           ("material", skin_b + 0x108), ("material", skin_b + 0x108)]
                and scene[3][2][2] == first + 0x40C and scene[4][2][2] == first + 0xF294
                and [s[2][3] for s in scene[4:]] == [0, 1]))
    say.append(("the skin put on counts as seen until the renderer's first look at it (mt_draw makes its bones in the "
                "same frame: its cull compares +110h with the frame count, 0x247513); the one taken off as it was",
                u32(cpu, skin_b + 0x400 + SEEN) == 0xFFFFFFFF and u32(cpu, old_model + 0x400 + SEEN) == 5000
                and bytes(cpu.mem_read(0x247513, 9)) == bytes.fromhex("39811001 0000 0f92c2")
                and bytes(cpu.mem_read(0x1B6AB5, 8)) == bytes.fromhex("81c110010000 8739")))
    say.append(("the player's own profile is not written (the kit it was made with)",
                u32(cpu, first + 0x6B8) == own and bytes(cpu.mem_read(own, PROFILE)) == own_bytes))
    mirror = lobby.mirror()
    say.append(("the character's shown copy is the kit shown, with the skin's part records (the game's upgrade "
                "windows and decal editor read it)",
                lobby.worn(mirror) == helmet_b and bytes(cpu.mem_read(mirror + PARTS, 23)) == parts
                and u32(cpu, CHAR + 4) == KIT_ID))
    say.append(("its removal walks its profile and inventory together (unload_to_profile returns)", lobby.unload(first) is None))

    # the server's answer is the same kit: nothing; the look before is kept: back at once
    answer = lobby.server(helmet_b) + lobby.frame()
    say.append(("the server's answer, the kit already shown: nothing asked for, nothing moved", answer == [] and not lobby.queries))
    lobby.view(kit)
    calls = lobby.frame()
    say.append(("the look before was kept: changing back is the frame's own wear, nothing asked for",
                not lobby.queries and u32(cpu, first + 0xF290) == old_model and "scene_add" in names(calls)
                and lobby.worn(lobby.mirror()) == kit))

    # another item that looks the same: nothing made or moved; the shown copy names it
    twin = {0: TWIN_A, 7: GUN, 8: AMMO}
    lobby.view(twin)
    calls = lobby.frame()
    say.append(("another helmet of the same kind: no skin, no player, nothing of the scene; the shown copy names it",
                calls == [] and not lobby.queries and u32(cpu, first + 0xF290) == old_model
                and lobby.worn(lobby.mirror()) == twin and lobby.frame() == []))
    lobby.view(kit)
    lobby.frame()

    # two looks asked quickly: the first's skin is never put on
    helmet_c = {0: HELMET_C, 7: GUN, 8: AMMO}
    lobby.view({7: GUN, 8: AMMO})
    lobby.frame()
    lobby.view(helmet_c)
    lobby.frame()
    say.append(("a second look asked while the first's skin is made: that cook is left to end, no other started",
                len(lobby.queries) == 1 and lobby.worn(lobby.queries[0]["profile"]) == {7: GUN, 8: AMMO}))
    bare = MODELS + 0x11000
    lobby.skinned(bare)
    calls = lobby.frame()
    say.append(("the first's skin ends: kept, never put on; the second's is asked for",
                not {"scene_remove", "material", "material_off"} & set(names(calls)) and u32(cpu, first + 0xF290) == old_model
                and [lobby.worn(q["profile"]) for q in lobby.queries] == [helmet_c]))
    say.append(("a kept skin that was never drawn waits in the scene unseen: added at the player's transform, "
                "every surface id hidden from every view (the scene streams its textures meanwhile)",
                [(c[0], c[2]) for c in calls if c[0] == "scene_add"] == [("scene_add", bare + 0x108)]
                and lobby.matrices[-1] == tuple(float(i) for i in range(16))
                and seen(calls) == [(bare + 0x108, surface, 0) for surface in range(16)]))
    skin_c = MODELS + 0x12000
    lobby.skinned(skin_c)
    lobby.frame()
    say.append(("the second's skin goes on", u32(cpu, first + 0xF290) == skin_c and lobby.worn(lobby.mirror()) == helmet_c))
    lobby.server(helmet_c)

    # the pieces the player is near: their looks are made ahead, one at a time, and worn at the click
    handled = lobby.near([(0, HELMET_C), (13, MEDKIT), (0, HELMET_A), (2, TORSO)])
    say.append(("srp_near_items is taken (al 1) and asks for nothing by itself", handled == 1 and not lobby.queries))
    lobby.frame()
    torso = {0: HELMET_C, 2: TORSO, 7: GUN, 8: AMMO}
    say.append(("the frame asks for the look of the first piece near that is neither shown nor kept (the worn "
                "helmet's is shown, the first helmet's kept, a medkit is no look): the kit shown with the torso on",
                [q["class"] for q in lobby.queries] == [0x55] and lobby.worn(lobby.queries[0]["profile"]) == torso))
    ahead = MODELS + 0x14000
    lobby.skinned(ahead)
    calls = lobby.frame()
    say.append(("its skin is kept and parked unseen; the shown player is not touched, and nothing more is asked "
                "for (every piece near is shown or kept)",
                [(c[0], c[2]) for c in calls if c[0] in SCENE] == [("scene_add", ahead + 0x108)]
                and seen(calls) == [(ahead + 0x108, surface, 0) for surface in range(16)]
                and u32(cpu, first + 0xF290) == skin_c and not lobby.queries and lobby.frame() == []))
    lobby.view(torso)
    calls = lobby.frame()
    scene = [(c[0], c[2] if c[0] in ("scene_add", "scene_remove") else c[4][1]) for c in calls if c[0] in SCENE]
    say.append(("the click on it: the parked skin leaves the scene, is seen in every view again and goes on the "
                "shown player in that frame; nothing is asked for",
                scene == [("scene_remove", ahead + 0x108), ("scene_remove", skin_c + 0x108),
                          ("material_off", skin_c + 0x108), ("material_off", skin_c + 0x108),
                          ("scene_add", ahead + 0x108), ("material", ahead + 0x108), ("material", ahead + 0x108)]
                and seen(calls) == [(ahead + 0x108, surface, 3) for surface in range(16)]
                and names(calls).index("visible") > names(calls).index("scene_remove")
                and u32(cpu, first + 0xF290) == ahead and not lobby.queries and lobby.worn(lobby.mirror()) == torso))
    lobby.near([])
    lobby.server(torso)
    lobby.view(helmet_c)
    calls = lobby.frame()
    say.append(("no piece near: nothing made ahead; the look taken off was kept out of the scene (it was drawn: "
                "its textures are loaded) and goes back on with no command about what is seen",
                u32(cpu, first + 0xF290) == skin_c and not lobby.queries and seen(calls) == []))
    lobby.server(helmet_c)

    # a skin that is not made: asked once more, then left
    lobby.view({0: HELMET_C, 1: MASK, 7: GUN, 8: AMMO})
    lobby.frame()
    lobby.skinned(0)
    lobby.frame()
    again = len(lobby.queries)
    lobby.skinned(0)
    lobby.frame()
    say.append(("a skin that is not made is asked for once more, then left (the old look stays)",
                again == 1 and not lobby.queries and u32(cpu, first + 0xF290) == skin_c))
    lobby.view(helmet_c)

    # another gun: a player; one no longer asked for is let go
    gun_3 = {0: HELMET_C, 7: GUN_3, 8: AMMO}
    lobby.view(gun_3)
    lobby.frame()
    lobby.view(helmet_c)
    lobby.frame()
    dropped, calls = lobby.made()
    say.append(("a player whose hands are no longer asked for is kept, not shown: the shown one stays, nothing "
                "spawned or taken out, no query left, the kept one on a profile of its own",
                lobby.shown() == first and not {"spawn", "insert", "remove", "finish"} & set(names(calls))
                and u32(cpu, CHAR + 0xD2C4) == 0xFFFFFFFF and lobby.own(dropped) and u32(cpu, dropped + 0xD0) == 1))
    gun_2 = {0: HELMET_C, 7: GUN_2, 8: AMMO}
    lobby.view(gun_2)
    lobby.frame()
    lobby.frame()
    say.append(("another gun in the hands: one player asked for", [q["class"] for q in lobby.queries] == [0x54]))
    second, calls = lobby.made()
    say.append(("it is the game's swap: the shown player taken out, the new one spawned on a profile of its own",
                lobby.shown() == second and names(calls)[:2] == ["remove", "finish"] and "spawn" in names(calls)
                and lobby.own(second) and lobby.worn(u32(cpu, second + 0x6B8)) == gun_2))
    say.append(("the player taken out, which wore three other skins since it was made, walks its own pair",
                [c[1] for c in calls if c[0] == "remove"] == [first] and lobby.unload(first) is None))
    say.append(("its profile outlives it: let go only after the player's last reference went",
                own in lobby.live and u32(cpu, first + 0xD0) == 1))
    calls = lobby.frame()
    say.append(("then both go: the player released, its profile freed",
                [c[1] for c in calls if c[0] == "release"] == [first] and own in lobby.freed))

    # an upgrade window open on the character: the game's own way
    lobby.idle(second)
    cpu.mem_write(CHAR + 0xD515, b"\x01")
    lobby.profile(WINDOW, gun_2)
    calls = lobby.setup(WINDOW) + lobby.frame()
    say.append(("an upgrade window asking for what is shown makes nothing (the shown copy takes its kit: the "
                "game's early return)",
                not lobby.queries and "scene_add" not in names(calls) and lobby.worn(lobby.mirror()) == gun_2
                and u32(cpu, lobby.mirror() + 0x45FC) == u32(cpu, WINDOW + 0x45FC)))
    lobby.profile(WINDOW, {0: HELMET_C, 7: GUN, 8: AMMO})
    lobby.setup(WINDOW)
    say.append(("a window's other kit is the game's to make: a player asked for by setup_profile itself",
                [q["class"] for q in lobby.queries] == [0x54] and lobby.frame() == []))
    window, calls = lobby.made()
    say.append(("and swapped in by the game, on a profile of its own; the one taken out walks its pair",
                lobby.shown() == window and lobby.own(window) and "spawn" in names(calls) and lobby.unload(second) is None))
    cpu.mem_write(CHAR + 0xD515, b"\x00")
    lobby.frame()
    say.append(("the window closed: at its first frame the players made ahead for it go, nothing asked for",
                not lobby.queries))
    lobby.frame()
    say.append(("then the kit asked for is made again, one player", [q["class"] for q in lobby.queries] == [0x54]))
    back, _ = lobby.made()
    lobby.idle(back)

    # the lobby menu's unload
    lobby.view({0: HELMET_A, 1: MASK, 7: GUN_2, 8: AMMO})
    lobby.frame()                                                 # a skin being made when the lobby goes
    orphan = lobby.queries[0]["profile"]
    kept = {skin_b, bare, old_model}
    calls = lobby.run(UNLOAD_MENU, 0x21D15C, ebp=MENU, ebx=0)
    released = [c[1] for c in calls if c[0] == "release"]
    say.append(("a skin still parked then is taken out of the scene before it is let go",
                ("scene_remove", bare + 0x108) in [(c[0], c[2]) for c in calls]
                and names(calls).index("scene_remove") < [c[1] for c in calls].index(bare)))
    say.append(("the lobby menu's unload: the game takes the player out, then every kept skin and the player "
                "of ours are let go, its profile freed",
                names(calls)[:2] == ["remove", "finish"] and back in released and kept <= set(released)
                and not any(size == PROFILE and at != orphan for at, size in lobby.live.items())))
    say.append(("a skin being made then is left to end alone: its profile lives until its end, its skin is let go",
                orphan in lobby.live and lobby.skinned(MODELS + 0x13000)[0] == orphan and orphan in lobby.freed
                and u32(cpu, MODELS + 0x13000 + 0xD0) == 0))
    lobby.server(kit)
    lobby.frame()
    say.append(("the next lobby begins anew: one player asked for, whatever the copies were left as",
                [q["class"] for q in lobby.queries] == [0x54] and u32(cpu, CHAR + 0xD2B8) == 0))
    return say


def ahead_player(data):
    """A first weapon the player is near: its player is made ahead, kept unspawned and shown at the
    click by the game's own on_player_ready."""
    lobby = Lobby(data)
    cpu = lobby.cpu
    say = []
    kit = {0: HELMET_A, 7: GUN, 8: AMMO}
    gun_3 = {0: HELMET_A, 7: GUN_3, 8: AMMO}
    first = lobby.first(kit)
    lobby.view(kit)
    lobby.frame()
    lobby.near([(7, GUN), (7, GUN_3)])
    lobby.frame()
    say.append(("a first weapon near that is not the one held: its player is asked for (class 54h), the kit shown "
                "with it in the hands", [q["class"] for q in lobby.queries] == [0x54]
                and lobby.worn(lobby.queries[0]["profile"]) == gun_3))
    kept, calls = lobby.made()
    say.append(("made, it is kept and not shown: nothing spawned or taken out, on a profile of its own, one "
                "reference of ours, no query left",
                lobby.shown() == first and not {"spawn", "insert", "remove", "finish"} & set(names(calls))
                and lobby.own(kept) and u32(cpu, kept + 0xD0) == 1 and u32(cpu, CHAR + 0xD2C4) == 0xFFFFFFFF
                and lobby.frame() == [] and not lobby.queries))
    kept_profile = u32(cpu, kept + 0x6B8)
    lobby.view(gun_3)
    calls = lobby.frame()
    say.append(("the click on that weapon: the kept player is shown in that frame by the game's own "
                "on_player_ready (the shown one taken out, the kept one spawned and inserted), nothing asked for",
                lobby.shown() == kept and names(calls)[:2] == ["remove", "finish"]
                and [c[1] for c in calls if c[0] == "remove"] == [first] and "spawn" in names(calls)
                and "insert" in names(calls) and not lobby.queries))
    say.append(("it stays on the profile it was kept on, the kit it was made with; the shown copy is that kit",
                u32(cpu, kept + 0x6B8) == kept_profile and lobby.worn(kept_profile) == gun_3
                and lobby.worn(lobby.mirror()) == gun_3))
    say.append(("the player taken out and the one shown each walk their own pair (unload_to_profile returns)",
                lobby.unload(first) is None and lobby.unload(kept) is None))
    lobby.frame()
    lobby.frame()
    say.append(("the old weapon, near, is made ahead in its turn", [q["class"] for q in lobby.queries] == [0x54]
                and lobby.worn(lobby.queries[0]["profile"]) == kit))
    again, _ = lobby.made()
    again_profile = u32(cpu, again + 0x6B8)
    calls = lobby.run(UNLOAD_MENU, 0x21D15C, ebp=MENU, ebx=0)
    say.append(("the lobby menu's unload lets a kept player go and frees its profile",
                again in [c[1] for c in calls if c[0] == "release"] and again_profile in lobby.freed))
    return say


def kit_switch(data):
    """The account's other kits: each one's player made ahead, kept unspawned, and shown by the game's
    on_player_ready at the switch, nothing asked for then."""
    lobby = Lobby(data)
    cpu = lobby.cpu
    say = []
    kit = {0: HELMET_A, 7: GUN, 8: AMMO}
    other = {0: HELMET_B, 7: GUN_3, 8: AMMO}
    lobby.profile(ACCOUNT, kit, {1: other})
    lobby.setup(ACCOUNT)
    first, _ = lobby.made()
    lobby.idle(first)
    lobby.view(kit)
    lobby.frame()
    lobby.frame()
    say.append(("the other kit not shown: its player is asked for ahead (class 54h), made of that kit",
                [q["class"] for q in lobby.queries] == [0x54] and lobby.worn(lobby.queries[0]["profile"], 1) == other))
    kept, calls = lobby.made()
    say.append(("made, it is kept and not shown: nothing spawned or taken out, on a profile of its own",
                lobby.shown() == first and not {"spawn", "insert", "remove", "finish"} & set(names(calls))
                and lobby.own(kept) and lobby.frame() == [] and not lobby.queries))
    lobby.view(other, 1)
    calls = lobby.frame()
    say.append(("the switch to that kit: its kept player is shown at that frame by the game's on_player_ready, "
                "nothing asked for", lobby.shown() == kept and "spawn" in names(calls)
                and [c[1] for c in calls if c[0] == "remove"] == [first] and not lobby.queries))
    say.append(("the shown copy names that kit", cpu.mem_read(CHAR + 0xD2B5, 1)[0] == 1
                and lobby.worn(lobby.mirror(), 1) == other))
    lobby.frame()
    lobby.frame()
    say.append(("the kit left is made ahead in its turn", [q["class"] for q in lobby.queries] == [0x54]
                and lobby.worn(lobby.queries[0]["profile"], 0) == kit))
    return say


def window_modules(data, module, slot):
    """The attachments window: the players of its weapon with each module told are made ahead,
    kept unspawned, and a click on a module shows its player at once (no query); the window's close
    lets the others go."""
    lobby = Lobby(data)
    cpu = lobby.cpu
    say = []
    kit = {0: HELMET_A, 7: GUN, 8: AMMO}
    first = lobby.first(kit)
    cpu.mem_write(CHAR + 0xD515, b"\x01")
    lobby.profile(WINDOW, kit)
    lobby.vectors(WINDOW)
    lobby.setup(WINDOW)
    say.append(("the window opens on the weapon held: nothing made (the shown copy takes its kit)", not lobby.queries))
    lobby.modules(GUN, [(module, slot), (GRIP, 5)])
    lobby.frame()
    lobby.frame()
    asked = [lobby.upgrades(q["profile"], GUN) for q in lobby.queries]
    label = "scope without a variant" if module == SCOPE else "muzzle device"
    say.append((f"the second frame requests the {label} with its own dictionary id",
                [q["class"] for q in lobby.queries] == [0x54] and len(asked[0]) == 1
                and asked[0][0][:2] == (module, module % 1000)))
    preview_records = asked[0]
    previewed, calls = lobby.made()
    say.append(("made, it is kept and not shown: nothing spawned or taken out, on a profile of its own, no query left",
                lobby.shown() == first and not {"spawn", "insert", "remove", "finish"} & set(names(calls))
                and lobby.own(previewed) and u32(cpu, CHAR + 0xD2C4) == 0xFFFFFFFF))
    lobby.frame()
    lobby.frame()
    asked = [lobby.upgrades(q["profile"], GUN) for q in lobby.queries]
    say.append(("then the grip's, one at a time", len(asked) == 1 and asked[0][0][:2] == (GRIP, 8)))
    gripped, _ = lobby.made()
    lobby.frame()
    lobby.frame()
    say.append(("every module made: nothing more asked for", not lobby.queries))
    # the click on the first module: patch 48's scratch, the weapon's record with it
    lobby.profile(WINDOW, kit)
    lobby.vectors(WINDOW)
    lobby.set_upgrades(WINDOW, GUN, preview_records)
    revision = u32(cpu, WINDOW + 0x45FC)
    calls = lobby.setup(WINDOW)
    say.append(("the click: its kept player is shown in setup_profile by the game's on_player_ready (the shown one "
                "taken out, the kept one spawned), nothing asked for",
                lobby.shown() == previewed and [c[1] for c in calls if c[0] == "remove"] == [first]
                and "spawn" in names(calls) and not lobby.queries))
    say.append(("the shown copy is the window's kit as asked, its revision patch 48's (its answer then makes nothing)",
                lobby.upgrades(lobby.mirror(), GUN) == preview_records and u32(cpu, lobby.mirror() + 0x45FC) == revision))
    lobby.setup(WINDOW)
    say.append(("the server's answer asks for what is shown: nothing made", not lobby.queries))
    cpu.mem_write(CHAR + 0xD515, b"\x00")
    calls = lobby.frame()
    say.append(("the window closed: the player kept for the grip is let go, nothing asked for at that frame",
                gripped in [c[1] for c in calls if c[0] == "release"] and not lobby.queries))
    return say


def crash(data, made, dressed, then):
    """Revision 85's crash in its shape: a player made from kit `made`, armour `dressed` put on
    (the kit it then shows), then the change `then` (other hands or a pocket), and the lobby
    menu's unload after the armour change alone: each removal of the shown player runs
    unload_to_profile. (whether the armour went on the shown player, the fault at the unload,
    the fault at the swap or what happened instead)"""
    lobby = Lobby(data)
    cpu = lobby.cpu
    first = lobby.first(made)
    lobby.view(dressed)
    lobby.frame()
    lobby.skinned(MODELS + 0x10000)
    lobby.frame()
    kept = lobby.shown() == first and u32(cpu, first + 0xF290) == MODELS + 0x10000
    at_unload = lobby.unload(first)                  # the lobby menu's unload: remove(1) on it
    lobby.server(dressed)
    lobby.view(then)
    lobby.server(then)
    lobby.frame()
    if not lobby.queries:
        return kept, at_unload, "nothing made" if lobby.shown() == first else "?"
    _, calls = lobby.made()
    removed = [c[1] for c in calls if c[0] == "remove"]
    return kept, at_unload, lobby.unload(first) if removed == [first] else "no removal"


SHAPES = (
    ("armour put on a player made without any, then a weapon added (the attachments window's crash)",
     {}, {2: TORSO, 4: LEGS, 6: BOOTS}, {2: TORSO, 4: LEGS, 6: BOOTS, 7: GUN}, None),
    ("armour put in empty slots of a dressed player, then a medkit in a pocket (the second crash)",
     {2: TORSO, 4: LEGS, 6: BOOTS, 7: GUN, 8: AMMO},
     {0: HELMET_A, 2: TORSO, 3: BACK, 4: LEGS, 5: GLOVES, 6: BOOTS, 7: GUN, 8: AMMO},
     {0: HELMET_A, 2: TORSO, 3: BACK, 4: LEGS, 5: GLOVES, 6: BOOTS, 7: GUN, 8: AMMO, 13: MEDKIT}, "nothing made"),
)


def crashes(data):
    out = []
    for what, made, dressed, then, swap in SHAPES:
        kept, at_unload, at_swap = crash(data, made, dressed, then)
        told = lambda at: hex(at) if isinstance(at, int) else at
        out.append((what + ": the armour goes on the shown player", kept))
        out.append((what + f": the lobby's unload and the change after take the player out safely, or make "
                    f"nothing ({told(at_unload)}, {told(at_swap)})", at_unload is None and at_swap == swap))
    return out


def squad(data):
    """A squad panel's character: untouched (setup_profile makes its player, the game's swap)."""
    lobby = Lobby(data)
    cpu = lobby.cpu
    panel = CHAR
    word(cpu, MENU + 0x694, CHAR + 0x10)                           # the menu's own is another
    out = []
    lobby.profile(WINDOW, {0: HELMET_A, 7: GUN})
    lobby.setup(WINDOW, panel)
    out.append(("a squad panel's kit is the game's to make: setup_profile asks for its player",
                [q["class"] for q in lobby.queries] == [0x54] and lobby.frame(panel) == []))
    first, _ = lobby.made(panel)
    lobby.profile(WINDOW, {0: HELMET_B, 7: GUN})
    lobby.setup(WINDOW, panel)
    second, calls = lobby.made(panel)
    out.append(("its armour change is the game's swap, its players on the character's copies",
                lobby.shown() == second and names(calls)[:2] == ["remove", "finish"] and not lobby.own(second)))
    return out


def original(data):
    """The original: every kit the server sends makes a player, and the players are swapped."""
    lobby = Lobby(data)
    lobby.server({0: HELMET_A, 7: GUN})
    first, _ = lobby.made()
    lobby.server({0: HELMET_B, 7: GUN})
    second, calls = lobby.made()
    return [("original: an armour change takes the shown player out and spawns a new one (its idle from nothing)",
             lobby.shown() == second and "remove" in names(calls) and "spawn" in names(calls))]


def main():
    data = Path(sys.argv[1]).read_bytes()
    patched, _ = base.build(data, "section", Path(base.default_bin("section")).read_bytes(),
                            None, Path(base.late_join_bin()).read_bytes())
    patched = bytes(patched)
    results = (original(data) + scenario(patched) + ahead_player(patched) + kit_switch(patched)
               + window_modules(patched, MUZZLE, 4) + window_modules(patched, SCOPE, 3)
               + crashes(patched) + squad(patched) + rest(patched))
    failed = 0
    for what, ok in results:
        print(("ok   " if ok else "FAIL ") + what)
        failed += not ok
    if failed:
        sys.exit(f"{failed} of {len(results)} failed")
    print(f"all {len(results)} pass")


if __name__ == "__main__":
    main()
