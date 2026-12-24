#!/usr/bin/env python3
"""Patch 205 (reload_commit): a magazine reload counts the new ammunition at its
clip's reload_commit event (the seat), so a reload left after it keeps the new
magazine (docs/notes/reload-commit.md).

    python check_reload_commit_026g.py <original survarium.exe>

A made-up gun, its user and its reload state run whole in Unicorn, in the
patched exe (gun_user_026g.py): its user reloads at an update of it, strikes or
goes on to nothing, a world has it, and the clips of its user tell who listens
to them of the seat (the content's reload_commit channel, domain 1) and of
their end (the game's own "\\x01"). The original counts at the end alone, so a
reload left before it loses the new magazine whatever was seen in the gun; that
the rest is the original's is check_gun_states_026g.py's.

For every reload class (the AK-74M's 303 state 0xA04DEC, the pistol 314 one
0xA051CC, a double barrel's 311 one 0xA050D4):
1. the full reload: the seat, then the end: the magazine full, the stack less
   by what it took, the end loading nothing more; the reload unsubscribed;
2. a melee (the reload left) before the seat: the old magazine as it was, the
   stack too;
3. a melee after the seat: the new one; no round made or lost (magazine +
   chamber + stack the same);
4. an empty reload, a tactical one (rounds left), a stack short of a magazine
   (all it has goes in);
5. a chamber-on-reload weapon (the VSSK's, +5F2h) with a round chambered: the
   reload's beginning puts it back into the magazine, the seat loads and
   chambers again, the end changes nothing;
6. death after the seat: the respawn's unload_ammo (0x2E18E0) gives the stack
   the magazine and the chamber, no round lost;
7. a world read mid-reload (the late joiner's game): the reload subscribed
   again, its seat counting;
8. an event of another object, or of another domain: nothing.

And the two-clip reloads' picks (slot 8's: the weapon's get_weapon_lexeme and
the hands' pick, as each rebuild of the player's animation runs them), before
and after the seat: the picks after it are the reload's first (the clips the
animation plays, and the one whose end ends the reload), never the ones the
seat's rounds would pick:
9.  314: an empty reload stays empty (posture 0 and 1), a tactical one tactical;
10. 311: one shell stays one, two shells two, with stacks of 10, 3 and 1 (a stack
    of 3 leaves one shell, which the game's hands pick would turn to one shell's
    hands; a stack of 1 loads one, which its weapon pick would turn to one
    shell's clips: the empty gun with one shell left has two shells' clips and
    one shell's hands, as the game picks them at the start);
11. a world read mid-reload, before and after the seat: the world's pick kept.
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_XMM0)

import gun_user_026g as gun_user
import patch_026g as base

RELOADS = {"303": 0xA04DEC, "314": 0xA051CC, "311": 0xA050D4}
UNLOAD_AMMO = 0x2E18E0                    # eax the weapon
THREAD_SLOT = 0x870118                    # GetCurrentThreadId's IAT slot

DATA = 0x30000000
PLAYER = DATA
WEAPON = DATA + 0x10000
AMMO, AMMO_DATA = DATA + 0x16000, DATA + 0x16800
ROOM = DATA + 0x20000                     # for the rest of its user
STUBS = DATA + 0x30000
THREAD, RETURN = STUBS, STUBS + 0x10
STACK = 0x21000000
SEAT, END = "reload_commit", "\x01"

CAPACITY = 30

# The two-clip reloads' picks, as slot 8 runs them: (start, stop) of the weapon's
# pick (get_weapon_lexeme to just after it writes +134h) and of the hands' (to
# the lea ecx of their clip set, state + 164h or + 168h).
PICKS = {
    314: ((0x30FE90, 0x30FEEA), (0x30FE12, 0x30FE34)),
    311: ((0x30F5A0, 0x30F600), (0x30F4F0, 0x30F583)),
}
FIRST_HANDS, SECOND_HANDS = 0x164, 0x168      # tactical / empty, one shell / two
PICKED_FROM = 0x144


class Machine:
    def __init__(self, image):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(image).sections(image):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(image[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(DATA, 0x40000, UC_PROT_ALL)
        emu.mem_map(STACK, 0x20000, UC_PROT_ALL)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def byte(self, at, value):
        self.emu.mem_write(at, bytes([value & 0xFF]))

    def read(self, at, size=4):
        return int.from_bytes(bytes(self.emu.mem_read(at, size)), "little")

    def call(self, va, ecx=0, args=(), eax=0):
        """`va` entered with ECX, EAX and the stack arguments, run to its return."""
        sp = STACK + 0x1F000
        for value in reversed(list(args)):
            sp -= 4
            self.word(sp, value)
        sp -= 4
        self.word(sp, RETURN)
        regs = {UC_X86_REG_ESP: sp, UC_X86_REG_ECX: ecx, UC_X86_REG_EAX: eax, UC_X86_REG_EBX: 0x0B0B0B0B,
                UC_X86_REG_ESI: 0x05050505, UC_X86_REG_EDI: 0x0E0E0E0E, UC_X86_REG_EBP: 0x0019FF00,
                UC_X86_REG_EDX: 0x0D0D0D0D}
        for reg, value in regs.items():
            self.emu.reg_write(reg, value)
        self.emu.emu_start(va, RETURN, count=2_000_000)
        kept = {r: self.emu.reg_read(r) for r in (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP)}
        assert kept == {r: regs[r] for r in kept}, f"{va:#x} kept no callee-saved register: {kept}"
        return self.emu.reg_read(UC_X86_REG_EAX)

    def whole(self, va, registers, *args):
        """The same, for the gun's user."""
        return self.call(va, registers.get(UC_X86_REG_ECX, 0), args, registers.get(UC_X86_REG_EAX, 0))

    # ---- a gun and its user ----

    def setup(self, vtable, loaded, stack, chamber_on_reload=False, chambered=False, capacity=CAPACITY):
        self.emu.mem_write(DATA, bytes(0x40000))
        self.emu.mem_write(STUBS, bytes([0xC3]) * 0x20)
        self.emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))     # GetCurrentThreadId: mov eax,1 / ret
        self.word(THREAD_SLOT, THREAD)
        self.word(PLAYER + 0x10C, DATA + 0x8000)        # an inventory of nothing
        self.user = user = gun_user.User(self.emu, WEAPON, PLAYER, ROOM)
        user.gun_does(gun_user.IDLE, gun_user.RELOAD, gun_user.STRIKE, kind={gun_user.RELOAD: vtable})
        if vtable in (RELOADS["311"], RELOADS["314"]):
            # the clips of one that picks are its own, and their place among them is the pick
            clips = [user.word(self.state() + gun_user.whole.OWN_CLIPS + 4 * n) for n in range(8)]
            user.words(self.state() + gun_user.whole.HAS_CLIPS, self.state() + PICKED_FROM)
            user.words(self.state() + PICKED_FROM, *clips)
        user.is_loaded()
        self.word(AMMO + 0xD0, 5)                       # its references: never the last
        self.word(AMMO + 0x25C, AMMO_DATA)
        self.byte(AMMO_DATA + 0x22A, 1)                 # a stack (its count at +260h)
        self.emu.mem_write(AMMO + 0x260, struct.pack("<H", stack))
        self.word(WEAPON + 0x538, AMMO)                 # the retained ammunition stack
        self.byte(WEAPON + 0x5E4, capacity)
        self.byte(WEAPON + 0x5E5, loaded)
        self.byte(WEAPON + 0x5F0, 1 if chamber_on_reload else 0)
        self.byte(WEAPON + 0x5F1, 1 if chambered else 0)
        self.byte(WEAPON + 0x5F2, 1 if chamber_on_reload else 0)
        self.byte(WEAPON + 0x5F5, 1)                    # m_need_to_auto_reload

    def ammo(self):
        return (self.read(WEAPON + 0x5E5, 1), self.read(WEAPON + 0x5F1, 1), self.read(AMMO + 0x260, 2))

    # ---- its reload ----

    def begins(self):
        assert self.user.goes_on(self.whole, "reload") == gun_user.RELOAD, "it is reloaded"

    def is_left(self):
        """For a strike, before its end."""
        assert self.user.goes_on(self.whole, "strike") == gun_user.STRIKE
        assert not self.reload_hears(SEAT) and not self.reload_hears(END), "left subscribed"

    def is_over(self):
        assert self.user.goes_on(self.whole) == gun_user.IDLE
        assert not self.user.listeners(), "left subscribed"

    def state(self):
        return self.user.can[gun_user.RELOAD]

    def reload_hears(self, event):
        return any(name == event and whose == self.state() for name, _, whose, _ in self.user.listeners())

    def seat(self, obj=WEAPON, domain=1):
        picked = self.read(self.state() + gun_user.whole.AWAITED, 1)
        self.user.tells(self.whole, SEAT, 0 if picked == 0xFF else picked, of=obj, domain=domain)

    def end(self, clip=0):
        assert self.user.tells(self.whole, END, clip) == (True, False), "the clip's end ends the reload"

    def is_read_from_a_world(self, vtable, loaded, stack, **more):
        """The same gun in the game of somebody who joins now."""
        world = self.user.saved(self.whole)
        self.setup(vtable, loaded, stack, **more)
        self.user.is_as(self.whole, world)
        self.word(WEAPON + 0x538, AMMO)
        assert self.user.doing() == gun_user.RELOAD and self.reload_hears(SEAT) and self.reload_hears(END)

    def segment(self, start, stop, posture):
        """The game's code from `start` to `stop`, EDI the state, the stack a pick's arguments
        (the lexeme out, the buffer, the posture)."""
        sp = STACK + 0x1E000
        for i, value in enumerate([RETURN, 0, 0, posture]):
            self.word(sp + 4 * i, value)
        regs = {UC_X86_REG_ESP: sp, UC_X86_REG_EDI: self.state(), UC_X86_REG_EAX: 0, UC_X86_REG_EBX: 0, UC_X86_REG_ECX: 0,
                UC_X86_REG_EDX: 0, UC_X86_REG_ESI: 0, UC_X86_REG_EBP: 0x0019FF00}
        for reg, value in regs.items():
            self.emu.reg_write(reg, value)
        self.emu.emu_start(start, stop, count=2_000_000)

    def picks(self, kind, posture=0):
        """Slot 8's picks of a rebuild: the weapon's (+134h after it) and the hands' clip set."""
        weapon, hands = PICKS[kind]
        self.segment(*weapon, posture)
        index = self.read(self.state() + 0x134, 1)
        self.segment(*hands, posture)
        return index, self.emu.reg_read(UC_X86_REG_ECX) - self.state()

    def unload(self):
        self.call(UNLOAD_AMMO, eax=WEAPON)


def topped(loaded, stack, capacity=CAPACITY):
    take = min(stack, capacity - loaded)
    return loaded + take, stack - take


def check_magazine_config(image, patched):
    """Use the engine's config lookup, modifier dispatch and state cook, including
    integer-index paths for a replacement bank's two item and eight hands clips."""
    from check_room_acoustics_026g import Game, STACK as TOP, DONE
    game = Game(image)
    emu = game.emu
    sp = TOP - 0x8000

    def call(address, *args, eax=0):
        emu.mem_write(sp, struct.pack(f"<{1+len(args)}I", DONE, *args))
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.reg_write(UC_X86_REG_EAX, eax)
        emu.emu_start(address, DONE, count=2_000_000)
        assert emu.reg_read(UC_X86_REG_ESP) == sp + 4
        return emu.reg_read(UC_X86_REG_EAX)

    def modifiers(rows):
        # A right-leaning item cook modifier tree (0x2F1CB0) ordered by
        # target address. Appends to the same table stay in wire order.
        tree = DATA
        nodes = [tree + 0x80 + i * 0x38 for i in range(len(rows))]
        game.word(tree + 4, nodes[0])
        game.word(tree + 8, nodes[0])
        game.word(tree + 12, nodes[-1])
        for i, (at, operation, value) in enumerate(sorted(rows, key=lambda row: row[0])):
            node = nodes[i]
            assert at and node < DATA + 0x600
            game.word(node, nodes[i - 1] if i else tree + 4)
            game.word(node + 8, nodes[i + 1] if i + 1 < len(nodes) else 0)
            game.word(node - 0x28, operation)
            game.word(node - 0x24, at)
            emu.mem_write(node - 0x20, bytes(emu.mem_read(game.cfg(value), 24)))
        return tree

    def construct(at, operation, value):
        out = DATA + 0x700
        call(0x3584E0, out, at, modifiers([(at, operation, value)]), 0, 0, 0)
        return out

    def target(root, *path):
        return call(0x2F1430, root, eax=game.cfg(list(path)))

    lists = {"animations": 2, "user_animations": 8}
    root = game.cfg({"data": {"srp_gun": 2296}, "parameters": {"reload_time": 2.4},
                     "states": {"reload": {key: [f"base{i}" for i in range(count)]
                                           for key, count in lists.items()}}})
    clips = {}
    for key, count in lists.items():
        path = ("states", "reload", key)
        assert not target(root, *path, count)
        for i in range(count):
            at = target(root, *path, i)
            replacement = f"resources/animations/single/weapons/ak74_pair/{'item' if count == 2 else 'hands'}_{i % 4}"
            clips[path + (i,)] = replacement
            out = construct(at, 0, replacement)
            assert game.text(game.read(out)) == replacement
            assert game.text(game.read(at)) == f"base{i}"  # source clip retained for other copies
            assert bytes(emu.mem_read(out + 0x14, 4)) == struct.pack("<HH", 5, len(replacement) + 1)

    # Factors for the PPSh drum, paired AK, larger and smaller conventional
    # magazines. With no magazine and with malformed factors the game keeps
    # the rolled duration. A copy with -15% must still gain the full -15%.
    def read_float(at):
        return struct.unpack("<f", emu.mem_read(at, 4))[0]

    # Run create_binary_config_buffer on a complete magazine plus three
    # other parts. Multiple type 3 appends to data must all be readable by
    # the native CRC lookup, along with the clip paths and the rolled time.
    additions = {"srp_part_7": 2682, "srp_paired_mag": 1, "srp_part_8": 2683,
                 "srp_part_9": 2685, "srp_part_10": 2686}
    rows = [(target(root, "data"), 3, [key, value]) for key, value in additions.items()]
    rows += [(target(root, "parameters"), 3, ["srp_reload_factor", 2/2.4]),
             (target(root, "parameters", "reload_time"), 2, -0.15)]
    rows += [(target(root, *path), 0, value) for path, value in clips.items()]
    allocator, writer, cooked = DATA + 0x600, DATA + 0x700, DATA + 0xA0000
    game.word(allocator, 0x9E7E54)
    game.word(allocator + 0x14, DATA + 0x1000)
    emu.mem_write(writer, struct.pack("<4I", allocator, cooked, 0, 0x20000))
    call(0x358AA0, root, modifiers(rows), writer)
    size = game.read(writer + 8)
    assert 0 < size < 0x20000

    def relocate(node):
        # As for a loaded config, relocate data and key offsets once.
        value, key, _, kind, count = struct.unpack("<QQIHH", emu.mem_read(node, 24))
        if key:
            assert key < size
            game.word(node + 8, cooked + key)
        if kind in (3, 4, 5):
            assert value < size
            game.word(node, cooked + value)
        if kind in (3, 4):
            for i in range(count):
                relocate(cooked + value + 24 * i)

    relocate(cooked)
    for key, value in {"srp_gun": 2296, **additions}.items():
        assert game.read(target(cooked, "data", key)) == value
    for path, value in clips.items():
        assert game.text(game.read(target(cooked, *path))) == value
    assert abs(read_float(target(cooked, "parameters", "srp_reload_factor")) - 2/2.4) < 1e-6
    assert abs(read_float(target(cooked, "parameters", "reload_time")) - 2.4 * 0.85) < 1e-6

    frame = sp + 0x400
    for base_time, factor, seconds in [(2.775, 53/35, 2.775 * 53/35), (2.4, 2/2.4, 2), (2.4, 1.25, 3),
                                       (2.8, 0.75, 2.1), (3, None, 3), (3, 0, 3), (3, -1.0, 3),
                                       (3, float("inf"), 3), (3, "bad", 3)]:
        for roll in (0.0, -0.15, 0.10):
            rolled = read_float(construct(game.cfg(base_time), 2, roll))
            assert abs(rolled - base_time * (1 + roll)) < 1e-6
            params = {"reload_time": rolled}
            if factor is not None:
                params["srp_reload_factor"] = factor
            table = game.cfg(params)
            game.word(frame - 4, table)
            emu.reg_write(UC_X86_REG_ESP, sp)
            emu.reg_write(UC_X86_REG_EBP, frame)
            emu.reg_write(UC_X86_REG_ESI, table)
            emu.emu_start(0x30B33E, 0x30B3DF, count=200000)
            assert emu.reg_read(UC_X86_REG_ESP) == sp
            assert emu.reg_read(UC_X86_REG_ESI) == table
            effective = (seconds if patched else base_time) * (1 + roll)
            for offset in (8, 0x6C, 0x74):  # also start and end defaults
                assert abs(read_float(frame - offset) - effective) < 1e-6, (base_time, factor, roll, offset)
            # The first hands clip is 72 frames. Run the game's time-scale
            # computation over that duration and the rounded cooked time.
            emu.mem_write(sp + 4, struct.pack("<ff", 72.0, 0.0))
            game.word(sp + 0x1C, game.read(frame - 8))
            emu.emu_start(0x30D7C4, 0x30D7DE, count=20)
            speed = struct.unpack("<f", struct.pack("<I", emu.reg_read(UC_X86_REG_XMM0) & 0xFFFFFFFF))[0]
            assert abs(72 / 30 / speed - effective) < 2e-6
    print("  ok indexed reload clip replacements and cooked magazine time with reload rolls and defects")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    check_magazine_config(original, False)
    check_magazine_config(bytes(built), True)
    new = Machine(bytes(built))

    # The clip's timeline: the seat at 50 % (its sound), the end at 100 %.
    def reload(vtable, loaded, stack, seated, whole):
        """A reload begun, its clip run past the seat or to its end, or left for a strike."""
        new.setup(vtable, loaded, stack)
        new.begins()
        if seated:
            new.seat()
        if whole:
            new.end()
            new.is_over()
        else:
            new.is_left()
        return new.ammo()

    for label, vtable in RELOADS.items():
        print(f"reload state {label} {vtable:#x}")
        for loaded, stack, what in [(0, 120, "empty"), (12, 120, "tactical"), (3, 10, "a stack short of a magazine")]:
            full = topped(loaded, stack)
            new_one = (full[0], 0, full[1])
            assert reload(vtable, loaded, stack, True, True) == new_one, (label, what)
            assert reload(vtable, loaded, stack, False, True) == new_one, (label, what, "a clip without a seat")
            assert reload(vtable, loaded, stack, False, False) == (loaded, 0, stack), (label, what, "left before the seat")
            assert reload(vtable, loaded, stack, True, False) == new_one, (label, what, "left after the seat")
            assert sum(new.ammo()) == loaded + stack
            print(f"  ok {what}: {loaded} + {stack} -> {full[0]} in the magazine, {full[1]} left, once, by the seat or the"
                  " end; a strike before the seat leaves the old magazine, after it the new one; nothing left subscribed")

        # The seat then the end: the end loads nothing more; after the end, nothing more either.
        new.setup(vtable, 7, 100)
        new.begins()
        new.seat()
        assert new.ammo() == (30, 0, 77)
        assert new.read(WEAPON + 0x5F5, 1) == 0, "the seat clears m_need_to_auto_reload as the end does"
        assert new.reload_hears(SEAT), "still listening until the reload is left"
        new.seat()
        new.end()
        assert new.ammo() == (30, 0, 77)
        print("  ok the seat loads once: a second seat and the end take nothing more")

        # Another object's event, another domain: nothing.
        new.setup(vtable, 7, 100)
        new.begins()
        new.seat(obj=WEAPON + 0x4000)
        new.seat(domain=0)
        new.seat(domain=2)
        assert new.ammo() == (7, 0, 100)
        new.seat(obj=PLAYER)
        assert new.ammo() == (30, 0, 77)
        print("  ok an event of another object or domain loads nothing; the user's own does")

        # Death after the seat: the respawn's unload gives the stack all of it.
        new.setup(vtable, 7, 100)
        new.begins()
        new.seat()
        new.call(UNLOAD_AMMO, eax=WEAPON)
        assert new.ammo() == (0, 0, 107)
        print("  ok death after the seat: the respawn's unload_ammo, 107 rounds in the stack")

        # A world read mid-reload: subscribed again, the seat counts.
        new.setup(vtable, 7, 100)
        new.begins()
        new.is_read_from_a_world(vtable, 7, 100)
        new.seat()
        new.is_left()
        assert new.ammo() == (30, 0, 77)
        print("  ok a world read mid-reload (a late joiner's game): subscribed again, the seat counts")

        # A weapon that chambers on reload (the VSSK's, the TOZ-122's), a round chambered.
        new.setup(vtable, 9, 100, chamber_on_reload=True, chambered=True)
        new.begins()
        assert new.ammo() == (10, 0, 100), "a reload puts the chambered round back first"
        new.seat()
        assert new.ammo() == (29, 1, 80), new.ammo()
        new.end()
        assert new.ammo() == (29, 1, 80), f"the end took a round more: {new.ammo()}"
        print("  ok a chamber-on-reload weapon: the seat loads 29 and chambers one, the end the same")

    # The two-clip reloads' picks before and after the seat.
    two_clip = {
        "314": [(0, 120, "empty", (2, SECOND_HANDS)), (12, 120, "tactical", (0, FIRST_HANDS))],
        "311": [(1, 10, "one shell", (0, FIRST_HANDS)), (0, 10, "two shells, a stack of 10", (2, SECOND_HANDS)),
                (0, 3, "two shells, a stack of 3", (2, SECOND_HANDS)),
                (0, 1, "an empty gun with one shell left", (2, FIRST_HANDS))],
    }
    for label, reloads in two_clip.items():
        kind, vtable, capacity = int(label), RELOADS[label], 2 if label == "311" else CAPACITY
        print(f"two-clip reload {label} {vtable:#x}")
        for loaded, stack, what, first in reloads:
            new.setup(vtable, loaded, stack, capacity=capacity)
            new.begins()
            assert new.read(new.state() + 0x134, 1) == 0xFF, "no pick before the first rebuild"
            assert new.picks(kind) == first, (label, what, "the first pick")
            assert new.picks(kind) == first, (label, what, "a rebuild before the seat")
            new.seat()
            full = topped(loaded, stack, capacity)
            assert new.ammo() == (full[0], 0, full[1]), (label, what, new.ammo())
            assert new.picks(kind) == first, (label, what, "a rebuild after the seat", new.picks(kind))
            aimed = new.picks(kind, posture=1)
            assert aimed == (first[0] + 4, first[1]), (label, what, "aimed after the seat", aimed)
            assert new.picks(kind) == first, (label, what, "back from the aim")
            new.end(first[0])
            assert new.ammo() == (full[0], 0, full[1]), (label, what, "the end loads nothing more")
            new.user.goes_on(new.whole)
            assert new.read(new.state() + 0x134, 1) == 0xFF, "a reload that is left forgets the pick"
            print(f"  ok {what}: {loaded} + {stack}, the first pick +134h {first[0]}, hands +{first[1]:X}h; after the seat"
                  f" ({full[0]} in the gun) the same, aimed +134h {first[0] + 4}; the first clip's end ends the reload")

        # A world read mid-reload (a late joiner's game): the world's pick, before and after the seat.
        loaded, stack, what, first = reloads[0]
        full = topped(loaded, stack, capacity)
        for seated in (False, True):
            new.setup(vtable, loaded, stack, capacity=capacity)
            new.begins()
            assert new.picks(kind) == first
            if seated:
                new.seat()
            new.is_read_from_a_world(vtable, *(full if seated else (loaded, stack)), capacity=capacity)
            assert new.picks(kind) == first, (label, "a world's", seated)
            new.seat()
            assert new.ammo() == (full[0], 0, full[1])
            assert new.picks(kind) == first, (label, "a world's, then the seat", seated)
            new.end(first[0])
        print(f"  ok a world read mid-reload, {what}: its pick kept before and after the seat, its clip's end ends it")
    print("reload_commit: every check passed")


if __name__ == "__main__":
    main()
