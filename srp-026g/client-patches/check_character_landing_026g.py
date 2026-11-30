#!/usr/bin/env python3
"""Exercise the landing entry, both clip lookups and restore in the linked 0.26g executable."""
from pathlib import Path
import math
import struct
import sys

from unicorn.x86_const import UC_X86_REG_EBP, UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_ESI

import check_hide_ui_026g as native
import patch_026g as patch

LANDING, OUTER, SELECTOR, CONTAINER = (native.WORLD + n for n in (0, 0x200, 0x400, 0x600))
PLAYER, RESOURCE, ENTRY, NAME = (native.HANDLER + n for n in (0, 0x1000, 0x1400, 0x1800))
STACK = native.STACK + 0x8000
BEGIN, MAIN, LOOK, RESTORE = 0x34417A, 0x3439EB, 0x343FEE, 0x3442A9


def check_slopes(data):
    run = native.Run(data)
    run.word(STACK, native.SENTINEL)
    for init, option, degrees in ((0x84D780, 0x21E51D8, 50), (0x84D800, 0x21E51DC, 40)):
        run.run(init, (native.SENTINEL,), STACK, {})
        angle = struct.unpack('<f', struct.pack('<f', math.radians(degrees)))[0]
        expected, = struct.unpack('<I', struct.pack('<f', math.cos(angle)))
        assert run.read(option) == expected, (hex(init), hex(run.read(option)))
    # 0x7EF90 uses vertical velocity, current stance and the last contact
    # normal. At rest the exact upward-normal boundary is inclusive.
    controller = native.HANDLER
    threshold = run.read(0x21E51D8)
    for up, accepted in ((threshold - 1, 0), (threshold, 1), (threshold + 1, 1)):
        run.word(controller + 0x2C714, up)
        run.run(0x7EF90, (native.SENTINEL,), STACK, {UC_X86_REG_EAX: controller})
        assert run.emu.reg_read(UC_X86_REG_EAX) & 0xff == accepted
    print('moving and idle slope initializers match 0.26g; native jump checks the exact contact boundary')


def check_graph(data):
    run = native.Run(data)
    # A bump allocator stands in for the engine heap. The whole selector
    # constructor builds and copies its real Boost predicates and state lists.
    bump = native.HUD_HOLDER
    heap = native.HUD
    run.word(bump, heap)
    run.word(0x1f1d9c4, native.BINDER)
    run.word(0x1f1da44, native.BINDER)
    # add eax,15; and eax,-16; xadd [bump],eax; ret 4
    run.emu.mem_write(0xe4f90, b'\x83\xc0\x0f\x83\xe0\xf0\x0f\xc1\x05' + struct.pack('<I', bump) + b'\xc2\x04\x00')
    run.emu.mem_write(0x420789, b'\x89\xc8\xc3')  # allocation source description

    def execute(site, stops, registers):
        run.word(STACK, native.SENTINEL)
        run.run(site, stops, STACK, registers)
        assert run.stopped in stops, (hex(site), run.stopped)

    execute(0x2fab70, (native.SENTINEL,), {UC_X86_REG_EDI: SELECTOR, UC_X86_REG_EAX: 1})
    states = []
    state = run.read(SELECTOR + 0x10)
    while state and len(states) < 10:
        states.append(state)
        state = run.read(state + 4)
    assert len(states) == run.read(SELECTOR + 8) == 9
    assert run.read(SELECTOR + 0x14) == states[8]

    def edges(state):
        result = []
        edge = run.read(state + 0x10)
        while edge and len(result) < 10:
            result.append(edge)
            edge = run.read(edge + 0x24)
        return result

    for after in states[7:]:
        outgoing = edges(after)
        assert [states.index(run.read(e + 0x20)) for e in outgoing] == [1, 6, 4, 5, 2, 3, 0]
        assert not set(outgoing).intersection(edges(states[1]) + edges(states[2]))
    assert set(edges(states[7])).isdisjoint(edges(states[8]))

    # A bound selector in the game adds player_logic_preview_state
    # (vtable 0xA0B4FC) after the constructor. That posture must not acquire post-sprint's
    # behavior or prevent the actual landing from reaching states 7 and 8.
    extra = native.LOBBY + 0x200
    run.word(states[8] + 4, extra)
    run.word(SELECTOR + 0x14, extra)
    run.word(SELECTOR + 8, 10)
    # The native FSM writer walks its list to produce the ordinal passed
    # to its byte writer at 0x38CCB2. Restore that exact byte using the
    # unmodified native reader, including the state's deserialize method.
    reader = native.WORLD + 0xE00
    for ordinal in (7, 8):
        run.word(SELECTOR + 0x18, states[ordinal])
        execute(0x38CC90, (0x38CCB2,), {UC_X86_REG_ESI: SELECTOR + 8})
        saved = bytes(run.emu.mem_read(STACK - 1, 1))
        assert saved == bytes([ordinal])
        run.word(reader + 4, reader + 0x10)
        run.emu.mem_write(reader + 0x10, saved)
        run.word(SELECTOR + 0x18, states[0])
        execute(0x38CCF0, (native.SENTINEL,), {UC_X86_REG_ESI: SELECTOR + 8, UC_X86_REG_EDI: reader})
        assert run.read(SELECTOR + 0x18) == states[ordinal]
        assert run.read(reader + 4) == reader + 0x11

    jump = states[3]
    run.word(SELECTOR + 0x18, jump)
    run.word(jump + 0x128, jump + 0xe8)
    outgoing = edges(jump)
    for motion in (0xff, 0, 1, 2):
        for direction in (2, 3, 4):
            run.word(jump + 0x190, direction)
            run.emu.mem_write(jump + 0x10c, bytes([motion]))
            execute(0x2fb980, (0x2fb985,), {UC_X86_REG_EDI: SELECTOR})
            targets = [states.index(run.read(e + 0x20)) for e in outgoing]
            assert targets == [6, 4, 5, {0xff: 2, 0: 1, 1: 1, 2: 8}[motion],
                               7 if (motion, direction) == (1, 2) else 1, 0]
    # Retail's jump has no direct edge to ordinary sprint. A short jump
    # followed by a sprint request returns through run. A stock bank keeps
    # its original edge; changing banks on the selector must restore it.
    run.word(SELECTOR + 0x40, CONTAINER)
    run.word(CONTAINER + 0x52c, RESOURCE)
    run.word(RESOURCE + 0xb0, ENTRY)
    run.word(ENTRY + 8, NAME)
    for prefix, target in ((b'character_069/landing_v1', 1), (b'weapons', 2)):
        run.emu.mem_write(NAME, b'animations/single/' + prefix + b'/forward\0')
        run.word(jump + 0x128, jump + 0x48)
        execute(0x2fb980, (0x2fb985,), {UC_X86_REG_EDI: SELECTOR})
        assert run.read(outgoing[3] + 0x20) == states[target]
    execute(0x336a90, (0x336ab7,), {UC_X86_REG_ECX: states[8]})
    for idx, site in ((1, 0x3360a9), (2, 0x336737), (7, 0x3360a9), (8, 0x336737)):
        params = native.LOBBY
        for field in (0x20, 0x24, 0x28):
            run.word(params + field, 0x1234)
        run.word(params + 0x3c, 1)
        execute(site, (site + 8,), {UC_X86_REG_EBP: states[idx], UC_X86_REG_EDI: params})
        assert run.read(params + 0x3c) == int(idx < 7)
        assert run.read(params + 0x28) == 0x1234
        for field in (0x20, 0x24):
            assert run.read(params + field) == (states[8] + 0x70 if idx == 8 else 0x1234)
    assert run.read(states[8] + 0x70) == 0xa17130
    print('native selector constructor, nine state ordinals, independent edges, routing and post-jump blends passed')


def check_recovery(run):
    event = native.LOBBY + 0x300
    run.word(LANDING + 0x1c, RESOURCE)
    run.word(SELECTOR + 0x44, native.HUD)
    # Observe the channel at the end of the actual unsubscribe entry thunk.
    # Only the handler-list removal is stubbed. Both native callers return
    # normally and still perform their own mutations and stack cleanup.
    observed = native.LOBBY + 0x400
    run.emu.mem_write(0x3921a6, b'\xa3' + struct.pack('<I', observed) + b'\x89\xec\x5d\xc2\x08\x00')
    for prefix, full in ((b'weapons/ak', False), (b'character_069/landing_v1/base', False),
                         (b'character_069/landing_v1/jump_026/rifles', True)):
        run.emu.mem_write(NAME, b'resources/animations/single/' + prefix + b'/landing\0')
        expected = b'\x01' if full else b'jump'
        for site in (0x342225, 0x3423a6):
            run.word(STACK, 0x9fe03c)
            run.run(site, (site + 6,), STACK, {UC_X86_REG_EAX: SELECTOR})
            assert run.text(run.read(STACK)) == expected
        for enabled, resource, interval in ((1, RESOURCE, 0), (1, RESOURCE, 7),
                                            (0, RESOURCE, 0), (1, PLAYER, 0)):
            run.word(STACK, native.SENTINEL)
            run.word(STACK + 4, event)
            run.word(event + 4, resource)
            run.emu.mem_write(event + 0x21, bytes((interval, enabled, 0, 0)))
            run.emu.mem_write(LANDING + 0x24, b'\0\0')
            run.word(observed, 0)
            run.run(0x3422a0, (native.SENTINEL,), STACK, {UC_X86_REG_ECX: LANDING})
            done = int(enabled and resource == RESOURCE and (full or interval == 0))
            assert run.stopped == native.SENTINEL
            assert run.read(LANDING + 0x25, 1) == run.read(event + 0x24, 1) == bytes([done])
            assert (run.text(run.read(observed)) if run.read(observed) else None) == (expected if done else None)
        for finished in (0, 1):
            run.word(observed, 0)
            run.emu.mem_write(LANDING + 0x25, bytes([finished]))
            run.word(STACK, native.SENTINEL)
            run.run(0x342270, (native.SENTINEL,), STACK, {UC_X86_REG_ECX: LANDING})
            assert run.stopped == native.SENTINEL
            assert (run.text(run.read(observed)) if run.read(observed) else None) == (None if finished else expected)
    # Unrelated subscriber types need no short-landing fields.
    run.word(STACK, native.SENTINEL)
    run.word(STACK + 8, 1)
    run.run(0x3921a0, (native.SENTINEL,), STACK, {UC_X86_REG_EAX: 0x9fe03c})
    assert run.read(observed) == 0x9fe03c
    print('short landing activation, restore, owner/interval checks, completion and interrupted teardown passed')


def main():
    original = Path(sys.argv[1]).read_bytes()
    data, _ = patch.build(original, 'section', Path(patch.default_bin('section')).read_bytes(),
                          None, Path(patch.late_join_bin()).read_bytes())
    check_slopes(data)
    check_graph(data)
    run = native.Run(data)
    for address, value in ((LANDING + 0x18, OUTER), (OUTER + 0x18, SELECTOR),
                           (OUTER + 0x1c, PLAYER), (SELECTOR + 0x40, CONTAINER),
                           (CONTAINER + 0x52c, RESOURCE), (RESOURCE + 0xb0, ENTRY),
                           (ENTRY + 8, NAME)):
        run.word(address, value)

    check_recovery(run)

    def execute(site, registers):
        run.run(site, (site + 6,), STACK, registers)
        assert run.stopped == site + 6, hex(site)
        return run.emu.reg_read(UC_X86_REG_EAX)

    # Isolate the external sprint-permission query; everything from the entry
    # through the generated Rust thunk and back to the native caller executes.
    gate_result = PLAYER + 0x900
    run.emu.mem_write(0x2dbf40, b'\xa1' + struct.pack('<I', gate_result) + b'\xc2\x04\x00')

    def touchdown(name, mask, eligible):
        run.emu.mem_write(NAME, name + b'\0')
        run.word(PLAYER + 0x330, mask)
        run.word(gate_result, int(eligible))
        run.emu.mem_write(LANDING + 0x24, b'\xff\x01')
        execute(BEGIN, {UC_X86_REG_EDI: LANDING, UC_X86_REG_EBX: 0})
        assert run.read(LANDING + 0x25, 1) == b'\0'
        return run.read(LANDING + 0x24, 1)[0]

    tagged = b'resources/animations/single/character_069/landing_v1/base/player/forward_landing_to_sprint'
    for name, mask, gate, expected in [(tagged, 0, True, 0), (tagged, 1, True, 1),
                                       (tagged, 0x205, False, 1), (tagged, 0x209, True, 2),
                                       (b'resources/animations/single/weapons/ak/landing', 0x201, True, 255)]:
        choice = touchdown(name, mask, gate)
        assert choice == expected, (choice, expected)
        # Change input after touchdown. Selection and restore must read the
        # state's saved byte even when the opposite movement is now requested.
        run.word(PLAYER + 0x330, mask ^ 0x201)
        for direction in (36, 44, 52):
            for foot in (0, 4):
                for site in (MAIN, LOOK, RESTORE):
                    look = site == LOOK
                    old = direction + foot + (3 if look else 2)
                    want = old if choice == 255 else direction + (1 if look else (2, 6, 7)[choice])
                    regs = {UC_X86_REG_EBX: LANDING, UC_X86_REG_EAX: old,
                            UC_X86_REG_ESI: OUTER, UC_X86_REG_EDI: OUTER, UC_X86_REG_ECX: 0}
                    assert execute(site, regs) == want, (site, old, choice, want)
    # On a ported v5 bank an original/unset landing byte recovers the donor's
    # generic base and shared look. Old banks keep their exact native indices.
    run.word(CONTAINER + 0x51c, RESOURCE)
    run.emu.mem_write(NAME, b'animations/single/character_069/landing_generic/base/landing\0')
    run.emu.mem_write(LANDING + 0x24, b'\xff')
    for base in (36, 44, 52):
        for foot in (0, 4):
            for site in (MAIN, LOOK, RESTORE):
                regs = {UC_X86_REG_EBX: LANDING, UC_X86_REG_EAX: base + foot + (3 if site == LOOK else 2),
                        UC_X86_REG_ESI: OUTER, UC_X86_REG_EDI: OUTER, UC_X86_REG_ECX: 0}
                assert execute(site, regs) == base + (1 if site == LOOK else 3)
    print('passed all four landing hooks, both support feet and three directions, including restore and stock selectors')


if __name__ == '__main__':
    main()
