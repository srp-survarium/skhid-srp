#!/usr/bin/env python3
"""Patch 101 (footsteps): a step first made by a re-simulation is heard
(docs/notes/footsteps.md).

    python check_footsteps_026g.py <original survarium.exe> [--patched <preview exe>]

player_equipment_sound_effect::on_player_sound_event (0x2A6470) run whole,
in the original and in the patched exe, on a made-up effect, player, world
core and event, on_foot_step (0x2A6520) and the three rustles (0x2A6580,
0x2A6630, 0x2A66C0) stubbed to record their calls:
1. a step past the core's newest played time (+18FC4h) plays in both; in
   the patched exe not when its foot played less than 250 ms before (two
   clips of a blend, into or out of a sprint too, report one contact);
2. a step at or before it (a re-simulation): the original drops it; the
   patched exe plays it when it is less than 250 ms before the played time
   and its foot played nothing in the 250 ms before it, so a copy of a step
   played (the same time, moved up to 249 ms either way) stays single, a
   new one (none played, or 250 ms on) is heard, and a long re-simulated
   window plays only each foot's newest step; the two feet and two effects
   are their own;
3. in both: a rustle at a played time is dropped, a new one plays; an
   event of another object, or with the feet not read (+44h), plays nothing;
   a player without a world core (+120h) plays every step;
4. the handler returns 0 and pops its argument, ESI, EDI, EBX and EBP kept;
5. in the build, the movement channels (srp_movement_audio, srp_body_contacts):
   subscribed and released with the native one, the left strafe's left
   contact the rifles' (13) or the pistols' (14) by the family of the
   holder's set, its 0.26 set's for a 0.21 set (patch 391's table, the
   sets cooked through its hook 0x2CF942): a 0.21 player plays as a 0.26
   one of his gun's family, whose own contacts are unchanged; his steps (a
   0.21 clip's native contacts, a crouched walk's too) sound and mark the
   ground as a 0.26 player's.
"""
import argparse
import struct

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base

HANDLER = 0x2A6470
FOOT_STEP, RUSTLES = 0x2A6520, (0x2A6580, 0x2A6630, 0x2A66C0)
THREAD_SLOT = 0x870118
ENVIRONMENT_SLOT = 0x8701B4                         # GetEnvironmentVariableA (the step log switch)

DATA = 0x30000000
EFFECT, EFFECT2, PLAYER, CORE, EVENT, OTHER = (DATA + 0x1000 * i for i in range(6))
CORE_SIZE = 0x20000
STUBS = DATA + 0x30000
THREAD, RETURN, ENVIRONMENT = STUBS, STUBS + 0x20, STUBS + 0x40
STACK = 0x21000000
COOK, COOK_SIZE = 0x31000000, 0x100000             # patch 391's set cooks: sets, clips, the query's results
MADE, MADE_END = 0x2CF942, 0x2CF947                # animation_sets.made
SLOTS = 290                                        # a set's slots, in each of its two blocks
KEPT = {UC_X86_REG_EBX: 0x0B0B0B0B, UC_X86_REG_ESI: 0x05050505, UC_X86_REG_EDI: 0x0E0E0E0E,
        UC_X86_REG_EBP: 0x0019FF00}


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(DATA, 0x40000, UC_PROT_ALL)
        emu.mem_map(STACK, 0x10000, UC_PROT_ALL)
        emu.mem_map(COOK, COOK_SIZE, UC_PROT_ALL)
        emu.mem_write(DATA, bytes(0x40000))
        self.cooked = COOK
        emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))     # GetCurrentThreadId: mov eax,1 / ret
        self.word(THREAD_SLOT, THREAD)
        emu.mem_write(ENVIRONMENT, bytes.fromhex("31c0c20c00"))  # GetEnvironmentVariableA: unset (xor eax,eax / ret 0Ch)
        self.word(ENVIRONMENT_SLOT, ENVIRONMENT)
        for effect in (EFFECT, EFFECT2):
            self.word(effect + 0x3C, PLAYER)
            emu.mem_write(effect + 0x44, b"\x01")
        self.word(PLAYER + 0x120, CORE)
        self.probe_outputs = False
        self.calls = []
        for stub in (FOOT_STEP,) + RUSTLES:
            emu.hook_add(UC_HOOK_CODE, self.stub, begin=stub, end=stub)
        emu.hook_add(UC_HOOK_CODE, self.done, begin=RETURN, end=RETURN)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def stub(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        if address == FOOT_STEP:                 # ESI the effect; position, direction; ret 8
            effect = emu.reg_read(UC_X86_REG_ESI)
            self.calls.append(("step", effect, self.read(sp + 4) - effect))
            if self.probe_outputs:
                emu.reg_write(UC_X86_REG_EIP, STUBS + 0x100)
                return
            pops = 8
        else:
            self.calls.append(("rustle", RUSTLES.index(address)))
            pops = 4 if address == RUSTLES[1] else 0
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def count_contact_outputs(self):
        """Keep the two production routing hooks; count the sound and graphics blocks they enter."""
        sound_count, visual_count = STUBS + 0x200, STUBS + 0x204
        def redirect(at, prefix, target):
            branch = struct.pack("<i", target - (at + len(prefix) + 5))
            self.emu.mem_write(at, prefix + b"\xe9" + branch)
        # Stand in for ground and material lookup, and preserve the native callee's registers.
        setup = b"\x60\x83\xec\x20\xbf" + struct.pack("<I", DATA) + b"\xbb" + struct.pack("<I", DATA)
        redirect(STUBS + 0x100, setup, 0x248BA7)
        redirect(0x248BB1, b"\xff\x05" + struct.pack("<I", sound_count), 0x248BFC)
        redirect(0x248C03, b"\xff\x05" + struct.pack("<I", visual_count), 0x248CB9)
        self.emu.mem_write(0x248CB9, bytes.fromhex("83c42061c20800"))
        self.probe_outputs = True
        return lambda: (self.read(sound_count), self.read(visual_count))

    def done(self, emu, address, size, _):
        emu.emu_stop()

    def cook_block(self, size):
        at = self.cooked
        self.cooked += (size + 0xFF) & ~0xFF
        assert self.cooked <= COOK + COOK_SIZE
        return at

    def set_sprinting(self, path):
        """A set whose body sprint (+8F8h, the family's clip) is named `path`."""
        handle, entry, name = (self.cook_block(0x100) for _ in range(3))
        at = self.cook_block(0xA28)
        self.word(at + 0xD0, 3)
        self.word(at + 0x8F8, handle)
        self.word(handle + 0xB0, entry)
        self.word(entry + 8, name)
        self.emu.mem_write(name, f'resources/animations/single/weapons/{path}/stand/3rd_view/sprint/sprint\0'.encode())
        return at

    def cook(self, made, extra):
        """Patch 391's hook in the set cook's callback (0x2CF942), the set `made` with the results past
        its own `extra` ((kind, resource): 'unmanaged' its sibling, 'managed' a clip); no death list."""
        queries, frame = COOK + COOK_SIZE - 0x70000, STACK + 0x9000
        own = 2 * SLOTS
        assert 0x12C + 0x2E0 * (own + len(extra)) <= 0x70000
        self.word(frame + 0xC, 0)
        self.word(frame + 0x10, 0)
        self.word(queries + 0x38, own + len(extra))
        for i, (kind, resource) in enumerate(extra):
            self.word(queries + 0x2E0 * (own + i) + (0x12C if kind == 'unmanaged' else 0x128), resource)
        self.emu.reg_write(UC_X86_REG_ESP, STACK + 0x8000)
        for reg, value in ((UC_X86_REG_EBP, frame), (UC_X86_REG_ESI, made), (UC_X86_REG_EDI, queries)):
            self.emu.reg_write(reg, value)
        self.emu.emu_start(MADE, MADE_END, count=2000000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == MADE_END

    def event(self, domain, time, maximum, effect=EFFECT, obj=PLAYER, feet=1, core=True, binding=None):
        """One event through the handler: what it called."""
        self.emu.mem_write(effect + 0x44, bytes([feet]))
        self.word(PLAYER + 0x120, CORE if core else 0)
        self.word(CORE + 0x18FC4, maximum)
        self.emu.mem_write(EVENT, bytes(0x40))
        self.word(EVENT, obj)
        self.word(EVENT + 0x10, time)
        self.emu.mem_write(EVENT + 0x20, bytes([domain]))
        sp = STACK + 0x8000
        handler = HANDLER
        if binding is None:
            self.emu.mem_write(sp, struct.pack("<II", RETURN, EVENT))
        else:
            manager = self.read(binding) & ~1
            handler = self.read(manager + 4)
            self.emu.mem_write(sp, struct.pack("<III", RETURN, binding + 8, EVENT))
        for reg, value in KEPT.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ECX, effect)
        self.emu.reg_write(UC_X86_REG_EAX, 0xA0A0A0A0)
        self.emu.reg_write(UC_X86_REG_EDX, 0xD0D0D0D0)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.calls = []
        self.emu.emu_start(handler, 0, count=2000000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == RETURN
        assert self.emu.reg_read(UC_X86_REG_ESP) == sp + (8 if binding is None else 4), "native return convention"
        assert self.emu.reg_read(UC_X86_REG_EAX) == 0
        for reg, value in KEPT.items():
            assert self.emu.reg_read(reg) == value, hex(reg)
        return self.calls


LEFT, RIGHT = 0x0, 0x18                          # the feet's positions: effect +0 / +18h


def movement_audio(built):
    run = Run(built)
    emu = run.emu
    item, logic, state = DATA + 0x28000, DATA + 0x29000, DATA + 0x2A000
    effect = item + 0x884
    run.word(item + 0x1F8, PLAYER)
    run.word(effect + 0x3C, PLAYER)
    run.word(effect + 0x38, logic)
    run.word(logic + 0x20, state)
    run.word(state + 0x24, 3)
    channels = PLAYER + 0x750
    run.word(channels + 0xE10C, DATA + 0x26000)
    run.word(channels + 0xE110, 0xA00)  # native player's subscription buffer, 0x2919A6

    def site(begin, end, regs):
        emu.reg_write(UC_X86_REG_ESP, STACK + 0x8000)
        for reg, value in regs:
            emu.reg_write(reg, value)
        emu.emu_start(begin, end, count=2000000)
        assert emu.reg_read(UC_X86_REG_EIP) == end

    site(0x29565D, 0x295663, [(UC_X86_REG_EDI, item), (UC_X86_REG_EBP, PLAYER)])
    node = run.read(channels + 0xE108)
    bindings = {}
    while node:
        name = bytes(emu.mem_read(run.read(node), 24)).split(b"\0")[0]
        record = run.read(node + 8)
        assert run.read(record + 0x10) == effect
        assert (run.read(record + 0x20), run.read(record + 0x24), run.read(record + 0x2C)) == (0, PLAYER, item)
        bindings[name] = record
        node = run.read(node + 4)
    assert set(bindings) == {b"srp_movement_audio", b"srp_body_contacts"}
    binding = bindings[b"srp_movement_audio"]
    # rev79's sprint markers (the movement channel's domains 0..2) are nothing:
    # the sprint clips keep their native contacts.
    for domain in (0, 1, 2):
        assert run.event(domain, 1000 + domain, 950, effect=effect, binding=binding) == []
    body = bindings[b"srp_body_contacts"]
    # A blend into a sprint (the state a sprint's): the two clips' contacts of
    # a foot less than 250 ms apart are one; out of it (a run's), the same.
    step = lambda foot: [("step", effect, foot)]
    assert run.event(0, 2000, 1950, effect=effect) == step(LEFT)
    assert run.event(0, 2060, 2010, effect=effect) == []
    assert run.event(1, 2100, 2050, effect=effect) == step(RIGHT)
    assert run.event(0, 2249, 2200, effect=effect) == []
    assert run.event(0, 2250, 2200, effect=effect) == step(LEFT)
    run.word(state + 0x24, 2)
    assert run.event(0, 2400, 2350, effect=effect) == []
    assert run.event(0, 2500, 2450, effect=effect) == step(LEFT)
    selector, clips, handle, entry, name = (DATA + 0x22000 + 0xA00*i for i in range(5))
    run.word(state + 0x18, selector)
    run.word(selector + 0x40, clips)
    # The first-person slot may hold another clip: the body block's names the family.
    hud = name + 0x200
    run.word(clips + 0x468, hud)
    run.word(hud + 0xB0, hud + 0x100)
    run.word(hud + 0x108, hud + 0x200)
    emu.mem_write(hud + 0x200, b"resources/animations/single/weapons/ak/player/stand/1st_view/sprint/sprint\0")
    run.word(clips + 0x8F8, handle)
    run.word(handle + 0xB0, entry)
    run.word(entry + 8, name)
    for start, family, expected in ((8100, 'ak', 13), (9000, 'tt33', 14)):
        path = f'resources/animations/single/weapons/{family}/player/stand/3rd_view/sprint/sprint'
        emu.mem_write(name, path.encode() + b'\0')
        contacts = []
        for frame, tag in ((13, 3), (14, 4)):
            time = start + round(frame * 1000 / 30)
            calls = run.event(tag, time, time - 50, effect=effect, binding=binding)
            contacts.extend((frame, which) for what, _, which in calls if what == 'step')
        assert contacts == [(expected, LEFT)], (family, contacts)
    outputs = run.count_contact_outputs()
    for channel, domain, expected in (
        (b"srp_body_contacts", 7, (0, 1)), (b"srp_movement_audio", 5, (1, 1)),
        (b"srp_body_contacts", 7, (1, 1)), (b"srp_movement_audio", 5, (1, 1)),
    ):
        run.event(domain, 11000, 10950, effect=effect, binding=bindings[channel])
        assert outputs() == expected, (channel, outputs(), expected)
    run.event(1, 12000, 11950, effect=effect)
    assert outputs() == (2, 2), "ordinary contact after scoped callbacks produces both outputs"
    run.word(state + 0x24, 3)
    run.event(7, 13000, 12950, effect=effect, binding=body)
    assert outputs() == (2, 3), "a run clip's ground contact in a blend into a sprint: its ground marks only"

    def left_contacts(start):
        found = []
        for frame, tag in ((13, 3), (14, 4)):
            time = start + round(frame * 1000 / 30)
            calls = run.event(tag, time, time - 50, effect=effect, binding=binding)
            found.extend((frame, which) for what, _, which in calls if what == 'step')
        return found

    # A 0.21 set (pack animation-set-021's paths) cooked alone is no family's: the pistols' contact, as
    # before patch 391's table was asked. Cooked as the game cooks the pair (the 0.21 set first, with its
    # gun-stock hits, then the 0.26 set naming it), the 0.21 set plays as its 0.26 set: a 0.21 rifle
    # holder's left contact is the rifles', a 0.21 pistol holder's the pistols', as a 0.26 holder's.
    run.word(state + 0x24, 2)
    alone = run.set_sprinting('srp_set_021/rifles')
    run.cook(alone, [])
    run.word(selector + 0x40, alone)
    assert left_contacts(15000) == [(14, LEFT)], "a set in no pair is its own path's family"
    for start, (v026_path, v021_path, expected) in enumerate((('ak/player', 'srp_set_021/rifles', 13),
                                                             ('tt33/player', 'srp_set_021/pistols', 14))):
        v026, v021 = run.set_sprinting(v026_path), run.set_sprinting(v021_path)
        run.cook(v021, [('managed', run.cook_block(0x100)) for _ in range(4)])
        run.cook(v026, [('unmanaged', v021)])
        for holder, played in (('0.26', v026), ('0.21', v021)):
            run.word(selector + 0x40, played)
            got = left_contacts(16000 + 2000 * start + (1000 if holder == '0.21' else 0))
            assert got == [(expected, LEFT)], (holder, v026_path, got)
    # A 0.21 player's crouched walk (movement 1): his clip's native contacts (animation-set-steps-1.json:
    # a foot where 0.21d's rustled) sound and mark the ground as a 0.26 player's step does; the rustle
    # (domain 2, pack animation-set-021@1's) was neither.
    run.word(state + 0x24, 1)
    before = outputs()
    assert run.event(2, 21000, 20950, effect=effect) == [("rustle", 0)] and outputs() == before
    run.event(1, 21100, 21050, effect=effect)
    run.event(0, 21600, 21550, effect=effect)
    assert outputs() == (before[0] + 2, before[1] + 2), "a 0.21 player's crouched steps: each its sound and ground marks"
    site(0x2FF562, 0x2FF568, [(UC_X86_REG_EBP, item)])
    assert all(run.read(r) == 0 for r in bindings.values())  # native unsubscribe released both functors
    print("ok movement channel subscription lifecycle, no sprint markers, one contact a foot through a blend into and"
          " out of a sprint, weapon-specific left strafe and split sound and ground contacts")
    print("ok a 0.21 set plays as its 0.26 set's family (patch 391's table): a 0.21 rifle holder's left strafe the"
          " rifles' contact, a 0.21 pistol holder's the pistols', a 0.26 holder's as before; a 0.21 player's"
          " crouched steps sound and mark the ground")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("original")
    parser.add_argument("--patched", help="use a prebuilt local client")
    args = parser.parse_args()
    original = open(args.original, "rb").read()
    if args.patched:
        built = open(args.patched, "rb").read()
    else:
        code = open(base.default_bin("section"), "rb").read()
        built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    movement_audio(built)
    old, new = Run(original), Run(bytes(built))

    for run in (old, new):
        assert run.event(0, 1000, 950) == [("step", EFFECT, LEFT)]
        assert run.event(1, 1300, 1250) == [("step", EFFECT, RIGHT)]
    assert old.event(1, 1300, 1250) == [("step", EFFECT, RIGHT)]
    assert new.event(1, 1300, 1250) == []
    print("ok the retail-style guard plays a step once when both clips report it")

    # the patched rule from a fresh state (the patch's table is in the image)
    new = Run(bytes(built))
    assert new.event(0, 1000, 950) == [("step", EFFECT, LEFT)]              # played the first time
    for t in (1000, 1249, 900, 760):                                        # its copies, moved
        assert new.event(0, t, 1260) == [], t
        assert old.event(0, t, 1260) == [], t
    assert new.event(0, 1250, 1260) == [("step", EFFECT, LEFT)]             # a new step, 250 ms on
    assert old.event(0, 1250, 1260) == []
    assert new.event(1, 1100, 1260) == [("step", EFFECT, RIGHT)]            # the other foot: none played
    assert new.event(0, 1300, 1400, effect=EFFECT2) == [("step", EFFECT2, LEFT)]
    assert old.event(1, 1100, 1260) == [] and old.event(0, 1300, 1400, effect=EFFECT2) == []
    print("ok re-simulated steps: the original drops them all; patched, a copy stays single, a new one plays,"
          " each foot and effect its own")
    # a long re-simulated window (a resync to 5000): only the step within 250 ms of its end
    for t in (3200, 3800, 4400, 4750):
        assert new.event(1, t, 5000, effect=EFFECT2) == [], t
    assert new.event(1, 4900, 5000, effect=EFFECT2) == [("step", EFFECT2, RIGHT)]
    assert new.event(1, 4950, 5000, effect=EFFECT2) == []
    assert all(old.event(1, t, 5000, effect=EFFECT2) == [] for t in (3200, 4400, 4900))
    print("ok a long re-simulated window plays one step a foot, its newest; none 250 ms or more before its end")

    for run in (old, new):
        assert run.event(2, 5000, 5000) == []
        assert run.event(2, 5001, 5000) == [("rustle", 0)]
        assert run.event(3, 5001, 5000) == [("rustle", 1)]
        assert run.event(4, 5001, 5000) == [("rustle", 2)]
        assert run.event(0, 9000, 8000, obj=OTHER) == []
        assert run.event(0, 9000, 9500, obj=OTHER) == []
        assert run.event(1, 9000, 8000, feet=0) == []
        assert run.event(1, 9000, 9500, feet=0) == []
        assert run.event(0, 9000, 9500, core=False) == [("step", EFFECT, LEFT)]
    print("ok rustles keep the game's rule; another object, feet not read: nothing; no world core: plays (both)")
    print("ok every run returned 0, popped 4, kept EBX ESI EDI EBP")


if __name__ == "__main__":
    main()
