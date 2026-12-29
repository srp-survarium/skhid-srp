#!/usr/bin/env python3
"""Compare the animation subscriptions a weapon's activation makes and drops, in the original and in patch 561.

    python check_weapon_activate_026g.py <original survarium.exe> [--patched <built exe>]

Requires Python `unicorn`. The exe's sections are loaded as they are, the
original's and the built one's (made here unless --patched names it), and both
run the game's own code. The built one enters the subscription patch.

- Subscription, unsubscription and compaction (patch 561, 0x391C40,
  0x3921A0 and 0x391E10) on 400 sequences with tagged, empty and
  managed functions. Compare resource ownership, callbacks removed
  within nested dispatch, known and missing subscribers, a stale
  cursor and a real weapon activation pattern, which may take no more
  instructions than the assembly of patch 408 did (COMPACT_408). Check
  the capacity limit on the Rust player separately.

Every case compares the whole state the function can write: the channel
object's bytes (256 KiB around it), the resources' counts, the resources destroyed (0xE01B0, in order), the cloned functions'
manager calls, EBX ESI EDI EBP ESP. Identify temporary delegates by
their lifetime on the stack, compare real addresses outside it and
compare all 24 bytes passed to each manager. Measure instructions in the
original and the patch on the same inputs.
"""
import argparse
import collections
import random
import struct
import sys
from pathlib import Path

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI,
                               UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EIP)

import patch_026g as patch

COMPACT, COMPACT_BODY = 0x391E10, 0x391E16
# A player's channels and how many subscriptions they have beyond one each: the instructions patch 408's hand-written
# compaction took at a weapon's activation, and the unsubscribe that led to it, the game's own (commit 77ac591dd6).
COMPACT_408 = {(4, 0): (607, 876), (9, 3): (1557, 1886), (12, 8): (2375, 2740)}
SUBSCRIBE, UNSUBSCRIBE, RESOURCE_DESTROY = 0x391C40, 0x3921A0, 0xE01B0
TRIVIAL_MANAGER = 0xA0B3B0 | 1                                    # weapon_core::activate's functor's
STUBS, OBJ, RES, STACK = 0x2FF00000, 0x30000000, 0x32000000, 0x37000000
RETURN, MANAGER = STUBS, STUBS + 0x20
CHANNELS, FUNCTORS = OBJ + 0x10000, OBJ + 0x20000
KEPT = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP)
GAME = {UC_X86_REG_EBX: 0x11111111, UC_X86_REG_EBP: 0x22222222, UC_X86_REG_ESI: 0x33333333,
        UC_X86_REG_EDI: 0x44444444}
CHANNEL_NAMES = ("player_sound_events", "sound_events", "shoot", "jump", "Left toe", "Left heel", "left_hand_ik",
                 "right_hand_ik", "shell_extraction", "x", "abc", "a_channel_name_of_thirty_one_by")


class Machine:
    """One exe loaded; a resource's destruction and a cloned function's manager as models."""

    def __init__(self, data, built):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in patch.Headers(data).sections(data):
            start = patch.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((STUBS, 0x1000), (OBJ, 0x40000), (RES, 0x10000), (STACK, 0x100000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        emu.mem_write(RETURN, b"\xf4")
        emu.mem_write(MANAGER, b"\xc3")
        for entry in (SUBSCRIBE, UNSUBSCRIBE, COMPACT):
            assert not built or bytes(emu.mem_read(entry, 1)) == b"\xe9", f"missing hook at {entry:#x}"
        emu.hook_add(UC_HOOK_CODE, self.destroy, begin=RESOURCE_DESTROY, end=RESOURCE_DESTROY)
        emu.hook_add(UC_HOOK_CODE, self.manager, begin=MANAGER, end=MANAGER)
        emu.hook_add(UC_HOOK_CODE, self.body, begin=COMPACT_BODY, end=COMPACT_BODY)
        emu.hook_add(UC_HOOK_CODE, self.compaction, begin=COMPACT, end=COMPACT)
        emu.hook_add(UC_HOOK_CODE, self.count)
        self.steps, self.bodies, self.compactions, self.destroyed, self.managed = 0, 0, 0, [], []
        self.scratch = random.Random(len(data))      # other stack bytes below in each exe

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def count(self, _emu, _address, _size, _data):
        self.steps += 1

    def body(self, _emu, _address, _size, _data):
        self.bodies += 1

    def compaction(self, _emu, _address, _size, _data):
        self.compactions += 1

    def ret(self, emu, sp, pops=0):
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)

    def destroy(self, emu, _address, _size, _data):      # the last reference given back: ECX the resource
        self.destroyed.append(emu.reg_read(UC_X86_REG_ECX))
        self.ret(emu, emu.reg_read(UC_X86_REG_ESP))

    def manager(self, emu, _address, _size, _data):      # a cloned function's manager (source, target, operation)
        sp = emu.reg_read(UC_X86_REG_ESP)
        source, target, operation = (self.read(sp + 4 + 4 * i) for i in range(3))
        def where(address):
            if STACK <= address < STACK + 0x100000:
                return "temporary", self.temporary.setdefault(address, len(self.temporary))
            return address
        assert operation in (0, 1, 2)
        assert operation != 2 or source == target
        self.managed.append((where(source), where(target), operation, bytes(emu.mem_read(source, 24))))
        if operation in (0, 1):
            emu.mem_write(target, bytes(emu.mem_read(source, 24)))
        self.ret(emu, sp)

    def call(self, at, args, regs=None):
        sp = STACK + 0xF0000 - 4 * (len(args) + 1)
        self.emu.mem_write(sp - 0x8000, self.scratch.randbytes(0x8000))
        self.emu.mem_write(sp, struct.pack("<%dI" % (len(args) + 1), RETURN, *args))
        for reg, value in {**GAME, UC_X86_REG_EAX: 0x55555555, UC_X86_REG_ECX: 0x66666666,
                           UC_X86_REG_EDX: 0x77777777, **(regs or {})}.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.steps = self.bodies = self.compactions = 0
        self.temporary = {}
        self.emu.emu_start(at, RETURN, count=10_000_000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == RETURN, "did not return"
        return tuple(self.emu.reg_read(r) for r in KEPT)


# ---- compact_callbacks ----

class Channels:
    """The same channel set built on both machines by the game's subscribe and unsubscribe."""

    def __init__(self, machines, rng):
        self.machines, self.subscribed, self.at = machines, [], FUNCTORS
        counts = [rng.choice((0, 0, 1, 2)) for _ in range(12)]   # 0: the subscriptions hold the only references
        for m in machines:
            m.emu.mem_write(CHANNELS, bytes(0x10000))
            m.emu.mem_write(RES, bytes(0x10000))
            m.word(CHANNELS + 0xE10C, CHANNELS + 0xE118)
            m.word(CHANNELS + 0xE110, 0xA00)
            m.emu.mem_write(CHANNELS + 0xE116, b"\x01")
            m.word(FUNCTORS - 0x10, MANAGER)              # a cloned function's manager table
            for i, c in enumerate(counts):
                m.word(RES + i * 0x100 + 0xDC, c)
            m.destroyed, m.managed = [], []
        self.names = {}
        for name in CHANNEL_NAMES:
            self.names[name] = self.put(name.encode() + b"\0")

    def put(self, data):
        at = self.at
        for m in self.machines:
            m.emu.mem_write(at, data)
        self.at += (len(data) + 15) & ~15
        return at

    def depth(self, n):
        for m in self.machines:
            m.emu.mem_write(CHANNELS + 0xE114, struct.pack("<H", n))

    def used(self):
        m = self.machines[0]
        return m.read(CHANNELS + 0xE10C) - (CHANNELS + 0xE118)

    def subscribe(self, name, kind, subscriber, resource, flag, tag):
        manager = {"trivial": TRIVIAL_MANAGER, "empty": 0, "cloned": FUNCTORS - 0x10}[kind]
        functor = self.put(struct.pack("<II6I", manager, 0xD0000000 + tag, *(tag * 7 + i for i in range(6))))
        holder = self.put(struct.pack("<I", resource))
        self.subscribed.append((name, subscriber))
        return [m.call(SUBSCRIBE, (self.names[name], functor, subscriber, holder, flag), {UC_X86_REG_ESI: CHANNELS})
                for m in self.machines]

    def unsubscribe(self, name, subscriber):
        return [m.call(UNSUBSCRIBE, (CHANNELS, subscriber), {UC_X86_REG_EAX: self.names[name]})
                for m in self.machines]

    def state(self, m, regs):
        return (bytes(m.emu.mem_read(OBJ, 0x40000)), bytes(m.emu.mem_read(RES, 0x1000)), tuple(m.destroyed),
                tuple(m.managed), regs)


def check_compaction(original, built, rng):
    bad, paths = [], collections.Counter()
    for n in range(400):
        sets = Channels((original, built), rng)
        cloned = n % 8 == 0
        names = rng.sample(CHANNEL_NAMES, rng.choice((1, 3, 6, 9, 12)))
        for op in range(rng.randrange(5, 80)):
            sets.depth(rng.choice((0, 0, 1, 2)))
            r = rng.random()
            if r < .55 and sets.used() < 0xA00 - 0x80:
                kind = rng.choices(("trivial", "empty", "cloned"), (90, 6, 8 if cloned else 0))[0]
                resource = RES + rng.randrange(12) * 0x100 if rng.random() < .3 else 0
                regs = sets.subscribe(rng.choice(names), kind, 0x40000000 + rng.randrange(8), resource,
                                      rng.randrange(0x100), op)
            elif r < .9 and sets.subscribed:
                name, subscriber = rng.choice(sets.subscribed)
                if rng.random() < .2:
                    name = rng.choice(names)
                regs = sets.unsubscribe(name, subscriber)
            else:
                regs = [m.call(COMPACT, (CHANNELS,)) for m in sets.machines]
            assert not built.bodies, "reached the retired compactor"
            paths["compactions"] += original.compactions        # ours are calls inside of the port
            a, b = (sets.state(m, r) for m, r in zip(sets.machines, regs))
            if a != b:
                diff = [hex(i) for i in range(len(a[0])) if a[0][i] != b[0][i]][:8]
                bad.append((n, op, diff, a[2:4] == b[2:4], a[4], b[4]))
                break
        paths["resources destroyed"] += len(original.destroyed)
        paths["functions cloned"] += sum(1 for c in original.managed if c[2] == 0)
    players = [player_channels(original, built, rng, sizes) for sizes in COMPACT_408]
    bad += [("a player's channels", line) for fine, line in players if not fine]
    # A full rebuild must work even when the previous cursor was stale.
    for cursor in (0xA04, -4, 0x1FE, 0x80):
        for gone in (None, 0, 3, 7, 8):                         # nobody, or who a dispatch disabled before
            sets = Channels((original, built), rng)
            for i in range(9):
                sets.subscribe(CHANNEL_NAMES[i % 8], "trivial", 0x40000000 + i, 0, 0, i)
            if gone is not None:
                sets.depth(1)
                sets.unsubscribe(CHANNEL_NAMES[gone % 8], 0x40000000 + gone)
                sets.depth(0)
            for m in sets.machines:
                m.word(CHANNELS + 0xE10C, CHANNELS + 0xE118 + cursor)
            regs = [m.call(COMPACT, (CHANNELS,)) for m in sets.machines]
            if sets.state(original, regs[0]) != sets.state(built, regs[1]) or built.bodies:
                bad.append(("cursor", cursor, gone))
    # No room for a new channel, nor for a new listener on an existing
    # channel. Neither failure may publish a partial entry or take a ref.
    sets = Channels((built,), rng)
    for i in range(45):
        sets.subscribe("shoot", "trivial", 200 + i, 0, 0, i)
    assert 0 < 0xA00 - sets.used() < 0x38
    before = bytes(built.emu.mem_read(CHANNELS, 0x10000)), built.read(RES + 0xDC)
    for name in ("shoot", "jump"):
        sets.subscribe(name, "trivial", 700, RES, 0, 700)
        assert before == (bytes(built.emu.mem_read(CHANNELS, 0x10000)), built.read(RES + 0xDC))
    ok = not bad and all(paths[k] > 0 for k in ("compactions", "resources destroyed", "functions cloned"))
    print(f"  {'ok' if ok else 'FAIL'}  animation subscriptions: 400 channel sets, {len(bad)} differ, "
          f"{paths['compactions']} compactions, {paths['resources destroyed']} resources "
          f"destroyed, {paths['functions cloned']} function clones in the same order, capacity checked")
    for _, line in players:
        print(line)
    for b in bad[:5]:
        print("        differs:", b)
    return ok


def player_channels(original, built, rng, sizes):
    """weapon::activate's unsubscribe (0x2447B1) on a player's channels: weapon_core::activate's subscription on
    "shell_extraction" (0x2E2D2D) disabled, the others kept (some added to their channel later). The same bytes, and what
    the compaction alone and the whole unsubscribe take in each exe: ours no more than patch 408's."""
    channels, later = sizes
    names = [name for name in CHANNEL_NAMES if name != "shell_extraction"][:channels - 1]
    same, taken = True, []
    for whole in (False, True):
        sets = Channels((original, built), rng)
        for i, name in enumerate(names + names[:later]):
            sets.subscribe(name, "trivial", 0x40000000 + i, 0, 0, i)
        sets.subscribe("shell_extraction", "trivial", 0x41000000, 0, 0, 99)
        if whole:
            regs = sets.unsubscribe("shell_extraction", 0x41000000)
        else:
            sets.depth(1)
            sets.unsubscribe("shell_extraction", 0x41000000)
            sets.depth(0)
            regs = [m.call(COMPACT, (CHANNELS,)) for m in sets.machines]
        same &= sets.state(original, regs[0]) == sets.state(built, regs[1])
        taken.append((original.steps, COMPACT_408[sizes][whole], built.steps))
    ok = same and all(ours <= assembly for _, assembly, ours in taken)
    return ok, (f"        a player's {channels} channels, {channels + later} subscriptions, weapon_core::activate's "
                "disabled: " + "; ".join(f"{what} {game} instructions in the game, {assembly} with patch 408, {ours} in Rust"
                                        for what, (game, assembly, ours) in zip(("the compaction", "the unsubscribe"), taken)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    args = parser.parse_args()
    data = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section = Path(patch.default_bin("section")).read_bytes()
        built, _ = patch.build(data, "section", section, None, Path(patch.late_join_bin()).read_bytes())
    original, built = Machine(data, False), Machine(bytes(built), True)
    rng = random.Random(408)
    ok = check_compaction(original, built, rng)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
