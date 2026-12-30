#!/usr/bin/env python3
"""Compare patch 115's actual native entries with stock, including absent ids.

    python check_deserialize_guards_026g.py ORIGINAL_EXE

The generated hooks run at four stack alignments. Valid reads must preserve all
registers, flags, XMM state and stack results. Invalid ids never dereference past
an anomaly vector or call a null FSM state.

What a world says of a gun and of what it does is read in Rust (patches 484 and
485), and of the artefacts they have too (patch 517): whole guns in somebody's hands
are saved, loaded with ids they do not have, and go on; a player's inventory is loaded. What a gun does with those it has is check_gun_life_026g.py's and
check_gun_states_026g.py's.
"""
import argparse
import struct
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import *
import check_gun_026g as whole
import check_gun_numbers_026g as gun_numbers
import gun_user_026g as gun_user
import patch_026g as base
from check_world_check_026g import Run, WORLD, STACK, STUBS, FRAME

REGS = (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX,
        UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP,
        UC_X86_REG_EFLAGS, UC_X86_REG_XMM0, UC_X86_REG_XMM7)
FSM, ANOMALY = 0x38CCF0, 0x31B0FF
FSM_END, ANOMALY_END = 0x38CD37, 0x31B108
# inventory::deserialize: EAX the inventory, ESI the reader; and what goes with a world, twice
CARRIED = 0x2FE550
# get_death_animations(set, out, index): both death lists indexed by index.
DEATH, DEATH_RETURN = 0x338280, STUBS + 0x200
# A slot past a list: a pointer to nothing, which the stock takes a reference
# through (lock xadd [slot+0DCh]) and faults on.
PAST = 0x7F000000
# Each in-list slot names a resource of its own, its reference count at +0DCh.
REFS = 100
# The two grenade set vtables (grenade_set, grenade_set_core) and another
# item's (a weapon's), which a world can name in the grenade slot.
GRENADE_SETS, NOT_A_GRENADE_SET = (0xA0B56C, 0xA14824), 0xA04174
# Each register_animations (vtable +1Ch): how many handles a state has
# (read off the registrators 0x24B700..0x24B958).
CLIPS = {0x24B700: 5, 0x24B760: 5, 0x24B7C0: 9, 0x24B820: 10, 0x24B880: 4, 0x24B8C0: 5, 0x24B920: 4}
# Stand-ins, with the bytes each pops after its return address: the clips' own
# part of a world (0x80FA0), a hand's bone and its scale; and what a grenade's
# own class does as its pin goes out and as it flies.
PULLED, FLIES = STUBS + 0x220, STUBS + 0x230
STUBBED = {whole.BONE: 8, 0x727B0: 4, 0x80FA0: 0, PULLED: 16, FLIES: 8}
# A page of its own: the state's table ends at its end, so a read past the
# handles faults.
EDGE = 0x46000000
NO_GRENADE_SLOT = 0x17
PLACE = whole.floats(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)
INVENTORY, WEAPON_ITEM, SET = WORLD + 0xE000, WORLD + 0x12000, WORLD + 0x2000
# A gun's own (weapon_core::deserialize 0x2E3490): its ammo slots (+5ACh) hold +5B0h inventory slot indices; the
# inventory's slots are at +10Ch, each stack's reference count at +0D0h.
GUN_RETURN, GUN_ROOM = STUBS + 0x210, WORLD + 0x18000
WEAPON, PLAYER = WORLD + 0x14000, WORLD + 0x8000

class GuardRun(Run):
    def __init__(self, data):
        super().__init__(data)
        for at in (FSM_END, ANOMALY_END, DEATH_RETURN, GUN_RETURN):
            self.emu.hook_add(UC_HOOK_CODE, self.stop, begin=at, end=at)
        for at in STUBBED:
            self.emu.hook_add(UC_HOOK_CODE, self.stubbed, begin=at, end=at)
        self.emu.hook_add(UC_HOOK_CODE, self.state_reader, begin=STUBS + 0x90, end=STUBS + 0x90)
        self.map(EDGE, 0x1000, "check_deserialize_guards' EDGE")
        self.grenades = []

    def stubbed(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        if address == 0x80FA0 and self.read(sp + 4) in (GUN_ROOM + gun_user.WRITER, GUN_ROOM + gun_user.BESIDE_WRITER):
            return
        if address in (PULLED, FLIES):
            of = emu.reg_read(UC_X86_REG_ECX) - WORLD - 0x4000
            self.grenades.append(("pulled" if address == PULLED else "flies", of // 0x200))
        elif address == whole.BONE:
            emu.mem_write(self.read(sp + 4), PLACE)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + STUBBED[address])
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def state_reader(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.fsm_calls.append((emu.reg_read(UC_X86_REG_ECX),
                               tuple(self.read(sp + 4*i) for i in (1,2,3))))
        emu.reg_write(UC_X86_REG_EAX, 0x1234)
        emu.reg_write(UC_X86_REG_ESP, sp + 16)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def guard(self, kind, index, align, count=3):
        self.emu.mem_write(WORLD, bytes(0x20000))
        self.emu.mem_write(STACK, bytes(0x10000))
        self.fsm_calls = []
        obj, table, reader = WORLD, WORLD + 0x1a000, WORLD + 0x1b000
        regs = {r: 0x11111111*(i+1) for i,r in enumerate(REGS[:7])}
        sp = FRAME - 0x100 + align
        self.emu.reg_write(UC_X86_REG_EFLAGS, 0x202)
        self.emu.reg_write(UC_X86_REG_XMM0, 0x123456789abcdef)
        self.emu.reg_write(UC_X86_REG_XMM7, 0xfedcba987654321)
        for n in range(count):
            node = table + 0x100 + n*0x20
            self.word(table + n*4, node)
            self.word(node, table + 0x500)
            self.word(node+4, node+0x20 if n+1<count else 0)
        self.word(table+0x500+0x14, STUBS+0x90)
        if kind == FSM:
            self.word(obj+8, table+0x100 if count else 0)
            self.word(reader+4, reader+0x20)
            self.emu.mem_write(reader+0x20, bytes([index]))
            self.word(sp+4, 0x11)
            self.word(sp+8, 0x22)
            regs.update({UC_X86_REG_ESI: obj, UC_X86_REG_EDI: reader})
        else:
            self.word(obj+0x68, table)
            self.word(obj+0x6c, table+count*4)
            regs.update({UC_X86_REG_EDI: obj, UC_X86_REG_ECX: index})
        self.start(kind, regs, sp)
        return self.stopped, tuple(self.emu.reg_read(r) for r in REGS), self.fsm_calls

    def carried(self, index, align, count=3):
        """The artefact in the first of a player's slots for them, as a world has it by this id of the `count` artefacts there
        are, and how often each of those is held. Nothing is after the last: a read past it faults."""
        self.regs, self.sp = self.fresh(align)
        core, inventory, reader = WORLD, WORLD + 0x2000, WORLD + 0x1B000
        artefacts, table = [WORLD + 0x3000 + 0x400*n for n in range(count)], EDGE + 0x1000 - 4*count
        self.emu.mem_write(EDGE, bytes(0x1000))
        for n, artefact in enumerate(artefacts):
            self.word(table + 4*n, artefact)
            self.word(artefact + 0xD0, REFS)
        self.word(core + 0x18940, table)
        self.word(core + 0x18944, table + 4*count)
        self.word(inventory + 0x108, core)
        # what weighs on them, that it is known, no battery, one artefact, from slot 19 on, its id; no slot is chosen
        world = struct.pack("<f7B", 1.0, 0, 0xFF, 1, 19, index, NO_GRENADE_SLOT, NO_GRENADE_SLOT)
        self.emu.mem_write(reader + 0x20, world)
        self.word(reader, reader + 0x20)
        self.word(reader + 4, reader + 0x20)
        self.word(reader + 8, len(world))
        self.whole(CARRIED, {UC_X86_REG_EAX: inventory, UC_X86_REG_ESI: reader}, 0, 0)
        assert self.read(reader + 4) == reader + 0x20 + len(world)
        return self.read(inventory + 0x10C + 4*19), [self.read(artefact + 0xD0) for artefact in artefacts]

    def death(self, index, align, count=2):
        """get_death_animations from a call with `index`, the set's two lists
        `count` long, each slot a resource of its own and every slot past them
        PAST: the result is the out pair and every resource's count, so which
        slot was read shows."""
        self.emu.mem_write(WORLD, bytes(0x20000))
        self.emu.mem_write(STACK, bytes(0x10000))
        self.fsm_calls = []
        sets, death, hud, out = WORLD, WORLD + 0x1a000, WORLD + 0x1b000, WORLD + 0x1c000
        resources = [WORLD + 0x1d000 + 0x100*(t*4 + n) for t in range(2) for n in range(count)]
        for t, table in enumerate((death, hud)):
            for n in range(count):
                self.word(resources[t*count + n] + 0xDC, REFS)
                self.word(table + n*4, resources[t*count + n])
            for n in range(count, 256):
                self.word(table + n*4, PAST)
        self.word(sets + 0x590, death)
        self.word(sets + 0x594, count)
        self.word(sets + 0xA20, hud)
        self.word(sets + 0xA24, count)
        regs = {r: 0x11111111*(i+1) for i,r in enumerate(REGS[:7])}
        sp = FRAME - 0x100 + align
        for n, value in enumerate((DEATH_RETURN, sets, out, index)):
            self.word(sp + 4*n, value)
        self.emu.reg_write(UC_X86_REG_EFLAGS, 0x202)
        self.emu.reg_write(UC_X86_REG_XMM0, 0x123456789abcdef)
        self.emu.reg_write(UC_X86_REG_XMM7, 0xfedcba987654321)
        try:
            self.start(DEATH, regs, sp)
        except RuntimeError:
            return None
        counts = tuple(self.read(r + 0xDC) for r in resources)
        return self.stopped, tuple(self.emu.reg_read(r) for r in REGS), self.read(out), self.read(out+4), counts

    def fresh(self, align):
        self.emu.mem_write(WORLD, bytes(0x20000))
        self.emu.mem_write(STACK, bytes(0x10000))
        self.fsm_calls = []
        self.emu.reg_write(UC_X86_REG_EFLAGS, 0x202)
        self.emu.reg_write(UC_X86_REG_XMM0, 0x123456789abcdef)
        self.emu.reg_write(UC_X86_REG_XMM7, 0xfedcba987654321)
        return {r: 0x11111111*(i+1) for i,r in enumerate(REGS[:7])}, FRAME - 0x100 + align

    def whole(self, start, of, *arguments):
        """A function called from the last fresh state, back at its caller with its arguments popped."""
        for n, value in enumerate((GUN_RETURN, *arguments)):
            self.word(self.sp + 4*n, value)
        self.start(start, {**self.regs, **of}, self.sp)
        assert self.stopped == GUN_RETURN and self.emu.reg_read(UC_X86_REG_ESP) == self.sp + 4 + 4*len(arguments)

    def gun(self, align, count, capacity, queues, **bytes_of):
        """A gun of `count` ammo slots as a world has it whose bytes are these: its rounds, its fire queue, the ammunition
        it has and the next, and which stack it keeps. Each listed slot holds a stack of its own; the list ends at the
        page's end, so a read past it faults."""
        self.regs, self.sp = self.fresh(align)
        weapon, stacks = WEAPON, WORLD + 0x10000
        listed = EDGE + 0x1000 - 4*count
        self.emu.mem_write(EDGE, bytes(0x1000))
        for n in range(count):
            self.word(listed + 4*n, 8 + n)
            self.word(INVENTORY + 0x10C + 4*(8 + n), stacks + 0x400*n)
            self.word(stacks + 0x400*n + 0xD0, REFS)
        user = gun_user.User(self.emu, weapon, PLAYER, GUN_ROOM)
        user.gun_does(gun_user.IDLE)
        user.is_loaded()
        self.word(weapon + 0x5A8, 0)                                    # it changes its ammunition at once
        self.word(weapon + 0x5AC, listed)
        self.emu.mem_write(weapon + 0x5B0, bytes([count, 0, 0]))
        for at, value in ((weapon + gun_user.INVENTORY, INVENTORY), (PLAYER + 0x10C, INVENTORY), (PLAYER + 0x108, gun_numbers.WOUNDS_OF),
                          (INVENTORY + whole.HOLDER, PLAYER + 0x108)):
            self.word(at, value)
        self.emu.mem_write(weapon + 0x5E4, bytes([capacity, 0, 0, queues]))

        # what a world has of it after its item: its numbers, whether it loads, its rounds, its queue, its ammunition, when it changes that
        # and to which
        world = bytearray(user.saved(self.whole))
        for name, at in (("rounds", 9), ("queue", 10), ("kind", 11), ("next", 16)):
            if name in bytes_of:
                world[user.item_saved() + at] = bytes_of[name]
        user.is_as(self.whole, bytes(world))
        rounds, queue = self.emu.mem_read(weapon + 0x5E5, 2)
        kind, following = self.emu.mem_read(weapon + 0x5B1, 2)
        return rounds, queue, kind, following, self.read(weapon + 0x538)

    def hands(self, align, *does, kind="a gun", slot=14, amount=4, grenades=4, vtable=GRENADE_SETS[1]):
        """A gun of this kind which does this, or may. Its user has a set of `grenades`, of `vtable`, in slot 14, each its own
        object and every one past them PAST; a weapon in 7, nothing in 13; past the slots (+168h) the artefact slots' pointer
        into them. The key of `slot` is down."""
        self.regs, self.sp = self.fresh(align)
        self.grenades = []
        self.word(PLAYER + 0x10C, INVENTORY)
        self.word(PLAYER + 0x108, gun_numbers.WOUNDS_OF)
        self.word(PLAYER + whole.IS_HIT, whole.OF_WHO_IS_HIT)
        self.emu.mem_write(PLAYER + whole.WHERE, PLACE)
        self.word(INVENTORY + whole.HOLDER, PLAYER + 0x108)
        self.word(INVENTORY + 0x17C, slot)
        self.word(INVENTORY + 0x10C + 14*4, SET)
        self.word(INVENTORY + 0x10C + 7*4, WEAPON_ITEM)
        self.word(INVENTORY + 0x168, INVENTORY + 0x10C + 19*4)
        self.word(WEAPON_ITEM, NOT_A_GRENADE_SET)
        self.word(WEAPON_ITEM + 0xD0, REFS)
        table, class_, world = WORLD + 0x3000, WORLD + 0x2F00, WORLD + 0x2E80 - whole.BULLETS
        for at, value in ((class_ + 0x10, PULLED), (class_ + 0x18, FLIES), (world + whole.BULLETS, WORLD + 0x2E00),
                          (world + whole.FIRST_STEP, 50), (SET + whole.WORLD_OF, world)):
            self.word(at, value)
        for at, value in ((0, vtable), (0xD0, REFS), (0x250, INVENTORY), (0x254, 14), (0x25C, WORLD + 0xF000), (0x268, table), (0x26C, table + 4*grenades)):
            self.word(SET + at, value)
        self.emu.mem_write(WORLD + 0xF22A, b"\1")                         # they stack
        self.emu.mem_write(SET + 0x260, struct.pack("<H", amount))
        for n in range(256):
            grenade = WORLD + 0x4000 + n*0x200
            self.word(table + 4*n, grenade if n < grenades else PAST)
            if n < grenades:
                self.word(grenade, class_)
                self.word(grenade + 0xF0, 1)                              # kept by its set
                self.word(grenade + 0x14C, gun_user.NEVER)                # and not thrown
        user = gun_user.User(self.emu, WEAPON, PLAYER, GUN_ROOM)
        user.gun_does(*does, kind=kind)
        user.is_loaded()
        return user

    def spent(self, n, spent=True):
        self.emu.mem_write(WORLD + 0x4000 + n*0x200 + 0x154, bytes((spent,)))

    def goes_through_a_world(self, user, **bytes_of):
        """A world has it, and it is as that has it, with other bytes at some places from its end."""
        world = bytearray(user.saved(self.whole))
        for at, value in bytes_of.values():
            world[at] = value
        user.is_as(self.whole, bytes(world))

    def is_at_the_edge(self, user, at):
        """The clips of a state end where its page does: a read past them faults. How many it has."""
        count = CLIPS[self.read(self.read(at) + 0x1C)]
        table = EDGE + 0x1000 - 4*count
        self.emu.mem_write(table, bytes(self.emu.mem_read(at + whole.OWN_CLIPS, 4*count)))
        self.word(at + whole.HAS_CLIPS, table)
        return count

    def waits(self, user, event, launches=False):
        """What it does now, whose clip a world names: it hears of the end of one it has, and of nothing past them."""
        at = user.at()
        count = self.is_at_the_edge(user, at)
        for index in (0, count - 1, count, 63, 0xFF):
            before = bytes(self.emu.mem_read(at, 0x1C0))
            self.emu.mem_write(at + whole.AWAITED, bytes((index,)))
            self.goes_through_a_world(user)
            assert user.hears(event), (hex(self.read(at)), event)
            told = bytes(self.emu.mem_read(at, 0x1C0))
            self.grenades = []
            user.tells(self.whole, event, index)
            changed = self.grenades != [] if launches else bytes(self.emu.mem_read(at, 0x1C0)) != told
            assert changed == (index < count), (hex(self.read(at)), event, index, count)
            self.emu.mem_write(at, before)
        return 5


def check_guns(ours, align):
    """What a world may say of what a gun does."""
    checks, ways = 0, (gun_user.SHOW, gun_user.HIDE, gun_user.RELOAD, gun_user.FIRE, gun_user.CHAMBERS, gun_user.STRIKE)
    for kind in ("a gun", "a pistol", "two barrels"):
        for what in ways:
            user = ours.hands(align, what, gun_user.IDLE, kind=kind)
            checks += ours.waits(user, "\x01")
            if what == gun_user.STRIKE:
                ours.emu.mem_write(user.at() + 0x158, b"\1")               # its first clip was over
                checks += ours.waits(user, "\x03")
        # A double barrel's or pistol's two ways to fire: 0 and 1 as a world has them, any other as 0 (they are the index of
        # a clip, a reference taken through it).
        if kind != "a gun":
            user = ours.hands(align, gun_user.FIRE, gun_user.IDLE, kind=kind)
            for index in (0, 1, 2, 100, 254, 255):
                ours.goes_through_a_world(user, last=(-1, index))
                assert ours.emu.mem_read(user.at() + 0x16C, 1)[0] == (index == 1), (kind, index)
                checks += 1
    for n in range(3):
        user = ours.hands(align, gun_user.THROW, gun_user.IDLE)
        ours.word(user.can[gun_user.THROW] + gun_user.PART, user.parts[n])
        checks += ours.waits(user, "\x01")
        if n == gun_user.RELEASE:
            ours.goes_through_a_world(user, slot=(-2, 14), which=(-1, 1))
            checks += ours.waits(user, "shoot", launches=True)

    # A chosen slot's item: a set of grenades of either kind is thrown; a weapon, nothing, or no slot (17h) is not.
    for slot, throws in ((14, True), (7, False), (13, False), (NO_GRENADE_SLOT, False)):
        for vtable in GRENADE_SETS:
            user = ours.hands(align, gun_user.IDLE, gun_user.THROW, slot=slot, vtable=vtable)
            assert (user.goes_on(ours.whole) == gun_user.THROW) == throws, (slot, hex(vtable))
            checks += 1
    # The pin of the last of them; none is thrown of an amount of more than the set has, or of nothing.
    for amount in (1, 4, 5, 0, 200):
        user = ours.hands(align, gun_user.IDLE, gun_user.THROW, amount=amount)
        checks += 1
        if user.goes_on(ours.whole) != gun_user.THROW:
            assert not 0 < amount <= 4 and not ours.grenades, amount
            continue
        assert ours.grenades == [("pulled", amount - 1)], (amount, ours.grenades)
        assert ours.emu.mem_read(user.can[gun_user.THROW] + gun_user.WHICH, 1)[0] == amount - 1
        assert user.saved(ours.whole)[-2] == 14
    # Which grenade of which slot a world says is in the hand: one the set has flies, and lets its gun go when it is spent.
    for slot, index, has in (*((14, n, n < 4) for n in (0, 3, 4, 5, 254, 255)), (7, 1, False), (13, 1, False), (NO_GRENADE_SLOT, 1, False), (255, 1, False)):
        user = ours.hands(align, gun_user.THROW, gun_user.IDLE)
        ours.word(user.can[gun_user.THROW] + gun_user.PART, user.parts[gun_user.RELEASE])
        ours.goes_through_a_world(user, slot=(-2, slot), which=(-1, index))
        assert (ours.read(user.can[gun_user.THROW] + gun_user.HOLDS) == SET) == (slot == 14), slot
        user.tells(ours.whole, "shoot")
        assert ours.grenades == ([("flies", index)] if has else []), (slot, index, ours.grenades)
        for n in range(4):
            ours.spent(n)
        ours.word(INVENTORY + 0x17C, NO_GRENADE_SLOT)                      # they do not want another
        assert (user.goes_on(ours.whole) == gun_user.IDLE) == has, (slot, index)
        checks += 1
    return checks


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('exe')
    args = parser.parse_args()
    original = open(args.exe,'rb').read()
    built, _ = base.build(original, 'section', open(base.default_bin('section'),'rb').read(),
                          None, open(base.late_join_bin(),'rb').read())
    stock, ours = GuardRun(original), GuardRun(bytes(built))
    checks = 0
    for align in (0,4,8,12):
        for kind, end in ((FSM,FSM_END),(ANOMALY,ANOMALY_END)):
            for index in (0,1,2):
                expected = stock.guard(kind,index,align)
                actual = ours.guard(kind,index,align)
                assert actual == expected, (hex(kind), index, align, actual, expected)
                checks += 1
            for count,index in ((3,3),(3,254),(3,255),(0,0)):
                at, regs, calls = ours.guard(kind,index,align,count)
                assert at == end, (hex(kind),index,hex(at))
                if kind == FSM: assert not calls
                else: assert regs[REGS.index(UC_X86_REG_EBP)] == 0
                assert regs[REGS.index(UC_X86_REG_ESP)] == FRAME-0x100+align
                assert regs[REGS.index(UC_X86_REG_XMM0)] == 0x123456789abcdef
                assert regs[REGS.index(UC_X86_REG_XMM7)] == 0xfedcba987654321
                checks += 1
        for count, index in ((3, 0), (3, 1), (3, 2), (3, 3), (3, 254), (3, 255), (0, 0)):
            slot, held = ours.carried(index, align, count)
            if index < count:
                assert slot and held[index] == REFS + 1 and (slot, held) == stock.carried(index, align, count), (index, slot, held)
            else:
                assert not slot and held == [REFS]*count, (index, count, slot, held)
            checks += 1
        for count in (1, 2):
            for index in range(count):
                expected = stock.death(index, align, count)
                assert expected is not None and expected[0] == DEATH_RETURN, (index, count, expected)
                assert expected[-1] != (REFS,)*(2*count), expected  # a reference was taken
                assert ours.death(index, align, count) == expected, (index, count, align)
                checks += 1
            for index in (count, count + 1, 255):
                assert stock.death(index, align, count) is None, (index, count)  # the live fault
                # Past the lists: what the game does with the first death animation.
                assert ours.death(index, align, count) == stock.death(0, align, count), (index, count, align)
                checks += 1
        # A gun's current and next ammo ids: in its ammo slots as a world has them, the gun keeping the current one's
        # stack; past them, where the stock reads past the list (the current one at once, 0x2E3528; the next at the
        # switch's end, 0x2E0A91), 0, the first. Its rounds: at most what it holds (the double-barrel's idle lexeme
        # indexes its three handles by them); its fire queue: one it has, or the first (the draw and fire states
        # index the list).
        for index in (0, 1, 2, 3, 4, 7, 255):
            one = index if index < 3 else 0
            assert ours.gun(align, 3, 8, 2, kind=index)[2::2] == (one, WORLD + 0x10000 + 0x400*one), (index, align)
            assert ours.gun(align, 3, 8, 2, next=index)[3] == one, (index, align)
            assert ours.gun(align, 1, 8, 2, kind=index)[2] == 0, (index, align)
            checks += 3
        for bound in (0, 2, 8):
            for byte in sorted({0, 1, bound, bound + 1, 7, 255}):
                rounds, queue, *_ = ours.gun(align, 1, bound, max(bound, 1), rounds=byte, queue=byte)
                assert rounds == min(byte, bound), (byte, bound, rounds)
                assert queue == (byte if byte < bound else 0), (byte, bound, queue)
                checks += 2
        checks += check_guns(ours, align)
    print(f'{checks} native guard cases passed (stock equivalence and invalid indices)')

if __name__ == '__main__':
    main()
