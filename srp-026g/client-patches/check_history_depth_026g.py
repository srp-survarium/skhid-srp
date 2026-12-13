#!/usr/bin/env python3
"""Run the match world's count of kept states with patch 353, in the original
and in the build (README "A second of kept worlds").

    python check_history_depth_026g.py <original survarium.exe>

Requires Python `unicorn`. pvp_match_core_cook::on_resources_loaded counts
the states a world keeps (0x2CBFDC..0x2CC011: 128 with -debug_hash_mismatch,
1 on a server, (max_ping_time_in_ms + 250) / 50 + 1 on a game), turns the
count into bytes (0x2CC012, a state is 0C0BCCh), refuses a world that does
not fit the cook's room (0x2CC029) and hands the bytes to the world's
constructor, whose pool of states takes its capacity from them (0x2D3EA0).
Each case runs the game's own code:

- the count, from 0x2CBFDC to the room's test passed (0x2CC081) or refused
  (0x2CC02D), for a game at every max_ping_time_in_ms a game may have, with
  -debug_hash_mismatch and on a server: the original's 11 at 250 ms is the
  build's 21; 16 at 500 ms is 21; 21 and more, the 128 and the server's 1 are
  the original's, but the 128 is 31 in the build (what patch 355 leaves the
  cook's room holds); every other register and the frame's slot the
  original's for the same count; the cook's room holds each (the constructor,
  0x2CBB50, run to its end: 112 MiB in the original, 24 MiB in the build);
- the states' pool (0x2D3EA0) over those bytes: its capacity the count, as
  many states chained free, a state apart;
- the search a verdict on an own input makes (0x27E6B0 from discard_input
  0x27DB99 and move_input: the newest state before the input's tick) over a
  full history a tick apart: found for a tick up to 450 ms back in the
  original and 950 ms back in the build, none at 500 and at 1000.

At four stack alignments. Says nothing about a match; the owner's test does.
"""
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EIP, UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, \
    UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EFLAGS

import patch_026g as base

STATE = 0xC0BCC                        # a kept state (game_state_history_item and its link)
TIME, OLDER, NEWER = 0xC0BB0, 0xC0BA8, 0xC0BAC
CORE_AND_PLAYERS = 0x3AE40             # what the world takes beside its states (0x2CC020)
COUNT_FROM, ROOM_PASSED, ROOM_REFUSED = 0x2CBFDC, 0x2CC081, 0x2CC02D
DEBUG_HASH_MISMATCH, MAX_PING = 0x1F1D32C, 0xA71148
COOK_ROOM_INIT = 0x2CBBB7              # mov dword [cook + 28h], 7000000h
COOK_ROOM = 0x7000000
COOK_MADE, COOK_ROOM_START = 0x2CBB50, 0x9261E5C   # the cook's constructor; its room's start, then its bytes
COOK_CALLS = {0x2CBB83: 0x2CBB89, 0x2CBBC7: 0x2CBBCC}  # GetCurrentThreadId, register_cook: stepped over
ROOM_KEPT = 24 << 20                   # patch 355: the bytes the cook keeps
POOL_BUILD = 0x2D3EA0                  # eax = the bytes, [esp+4] the pool, [esp+8] its buffer; ret 8
POOL_FREE, POOL_HELD, POOL_CAPACITY, POOL_BUFFER = 0x20, 0x24, 0x28, 0x2C
STATE_BEFORE = 0x27E6B0                # eax = the history's list, ecx = a time: the newest state before it
LIST_NEWEST = 0x8
MEMORY, STATES, STACK, STOP = 0x20000000, 0x30000000, 0x21000000, 0x23000000
STATES_ROOM = 27 * STATE
REGISTERS = (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI,
             UC_X86_REG_EBP, UC_X86_REG_ESP)
GAME, GAME_BUILT = 11, 21
ROOM_STATES = 31                       # patch 355: what the cook's 24 MiB hold, the most a world keeps


class Game:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((MEMORY, 0x10000), (STATES, (STATES_ROOM + 0xFFF) & ~0xFFF), (STACK, 0x10000), (STOP, 0x1000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        for at in (STOP, ROOM_PASSED, ROOM_REFUSED):
            emu.hook_add(UC_HOOK_CODE, self.on_stop, begin=at, end=at)
        for at, past in COOK_CALLS.items():
            emu.hook_add(UC_HOOK_CODE, lambda emu, *_, past=past: emu.reg_write(UC_X86_REG_EIP, past), begin=at, end=at)
        self.stopped = None
        self.room = COOK_ROOM

    def on_stop(self, emu, address, size, _):
        self.stopped = address
        emu.emu_stop()

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def run(self, va, sp, regs):
        self.stopped = None
        for n, register in enumerate(REGISTERS):
            self.emu.reg_write(register, regs.get(register, 0x1000 * (n + 1)))
        self.emu.reg_write(UC_X86_REG_EFLAGS, 0x202)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        try:
            self.emu.emu_start(va, 0, count=2_000_000)
        except UcError as error:
            raise AssertionError(f"{va:#x} faults: {error}")
        assert self.stopped is not None, f"{va:#x} did not come to a stop"
        return self.stopped, tuple(self.emu.reg_read(register) for register in REGISTERS)

    def count(self, align, debug, server, max_ping, room=None):
        """The cook's count: (where it went on, the registers there, the frame's slot of the world's bytes)."""
        frame, cook = STACK + 0x8000, MEMORY + 0x100
        self.emu.mem_write(DEBUG_HASH_MISMATCH, bytes([debug]))
        self.word(MAX_PING, max_ping)
        self.emu.mem_write(cook, bytes(0x40))
        self.word(cook + 0x28, self.room if room is None else room)
        self.emu.mem_write(cook + 0x2C, bytes([server]))
        self.word(frame - 0x14, cook)
        self.word(frame + 0x30, 0)
        stopped, registers = self.run(COUNT_FROM, frame - 0x100 - align, {UC_X86_REG_EBP: frame})
        return stopped, registers, self.read(frame + 0x30)

    def cook_made(self, align):
        """The cook's constructor run to its return: its room's (start, bytes)."""
        sp = STACK + 0x8000 - align - 4
        self.word(sp, STOP)
        self.run(COOK_MADE, sp, {})
        self.room = self.read(COOK_ROOM_START + 4)
        return self.read(COOK_ROOM_START), self.room

    def pool(self, align, states):
        """The states' pool built over `states` states' bytes: (capacity, held, its free states)."""
        pool, functor = MEMORY + 0x400, MEMORY + 0x800
        self.emu.mem_write(pool, bytes(0x40))
        self.word(functor, 0)
        sp = STACK + 0x8000 - align - 12
        for at, value in ((sp, STOP), (sp + 4, pool), (sp + 8, STATES)):
            self.word(at, value)
        self.run(POOL_BUILD, sp, {UC_X86_REG_EAX: states * STATE, UC_X86_REG_ECX: functor})
        assert self.read(pool + POOL_BUFFER) == STATES
        free, each = [], self.read(pool + POOL_FREE)
        while each and len(free) <= 200:
            free.append(each)
            each = self.read(each)
        return self.read(pool + POOL_CAPACITY), self.read(pool + POOL_HELD), free

    def history(self, states, now):
        """A full history, a state a tick: the list (count, oldest, newest) whose newest is `now`."""
        history = MEMORY + 0xC00
        items = [STATES + n * STATE for n in range(states)]         # the oldest first
        for n, item in enumerate(items):
            self.word(item + TIME, now - 50 * (states - 1 - n))
            self.word(item + OLDER, items[n - 1] if n else 0)
            self.word(item + NEWER, items[n + 1] if n + 1 < states else 0)
        for at, value in ((history, states), (history + 4, items[0]), (history + LIST_NEWEST, items[-1])):
            self.word(at, value)
        return history

    def state_before(self, align, history, time):
        sp = STACK + 0x8000 - align - 4
        self.word(sp, STOP)
        _, registers = self.run(STATE_BEFORE, sp, {UC_X86_REG_EAX: history, UC_X86_REG_ECX: time})
        return registers[0]


def check(original, built):
    checks = 0

    def expect(condition, what):
        nonlocal checks
        assert condition, what
        checks += 1

    room = bytes.fromhex("c705601e260900000007")
    for name, data in (("original", original), ("build", built)):
        image = Game(data)
        expect(bytes(image.emu.mem_read(COOK_ROOM_INIT, len(room))) == room,
               f"{name}: the cook's room is 112 MiB (0x2CBBB7)")
    for align in range(4):
        stock, ours = Game(original), Game(built)
        expect(stock.cook_made(align) == (0x2261E38, COOK_ROOM), "the original's cook: its room is 112 MiB")
        expect(ours.cook_made(align) == (0x2261E38, ROOM_KEPT), "the build's cook: its room is 24 MiB")
        # (debug, server, max_ping_time_in_ms) -> the original's count, the build's
        cases = [((0, 0, ping), ((ping + 250) // 50 + 1, max((ping + 250) // 50 + 1, GAME_BUILT)))
                 for ping in range(250, 1001, 50)]
        cases += [((1, 0, 250), (128, ROOM_STATES)), ((1, 1, 250), (128, ROOM_STATES)), ((0, 1, 250), (1, 1)),
                  ((0, 1, 1000), (1, 1))]
        for (debug, server, ping), (was, now) in cases:
            what = f"debug {debug}, server {server}, max ping {ping}"
            # both over the original's room, so that every register can be compared (EAX is the room)
            went = [game.count(align, debug, server, ping, room=COOK_ROOM) for game in (stock, ours)]
            for (stopped, registers, slot), states, game, name in zip(went, (was, now), (stock, ours),
                                                                      ("original", "build")):
                expect(stopped == ROOM_PASSED and slot <= game.room, f"{what}: the {name}'s world fits its cook's room")
                expect(registers[4] == states * STATE, f"{what}: the {name} keeps {states} ({registers[4] // STATE})")
                expect(slot == registers[5] == states * STATE + CORE_AND_PLAYERS,
                       f"{what}: the {name}'s world's bytes in EDI and the frame's slot ({slot:#x})")
            if was == now:
                expect(went[0] == went[1], f"{what}: the build's registers and slot are the original's")
            else:
                same = [n for n in range(len(REGISTERS)) if n not in (4, 5)]       # all but ESI, EDI (the bytes)
                expect(all(went[0][1][n] == went[1][1][n] for n in same),
                       f"{what}: the build's other registers are the original's")
        # A room too small is refused by the game's own test, in both.
        for game, states, name in ((stock, GAME, "original"), (ours, GAME_BUILT, "build")):
            stopped, _, _ = game.count(align, 0, 0, 250, room=states * STATE + CORE_AND_PLAYERS - 1)
            expect(stopped == ROOM_REFUSED, f"the {name} refuses a room a byte short of {states} states")
            stopped, _, _ = game.count(align, 0, 0, 250, room=states * STATE + CORE_AND_PLAYERS)
            expect(stopped == ROOM_PASSED, f"the {name} takes a room of exactly {states} states")

        # The pool of states over those bytes, and the search a verdict makes in a full history.
        for game, states, name in ((stock, GAME, "original"), (ours, GAME_BUILT, "build")):
            _, registers, _ = game.count(align, 0, 0, 250)
            counted = registers[4] // STATE
            capacity, held, free = game.pool(align, counted)
            expect((capacity, held) == (states, 0), f"the {name}'s pool holds {states} states ({capacity}, {held} held)")
            expect(free == [STATES + n * STATE for n in range(states)], f"the {name}'s {states} states chained free")
            now = 1_000_000
            history = game.history(capacity, now)
            reach = 50 * (states - 1)
            for back in range(0, reach + 151, 50):
                found = game.state_before(align, history, now - back)
                if back < reach:
                    expect(found and game.read(found + TIME) == now - back - 50,
                           f"the {name}: the state before a tick {back} ms back is the one a tick older")
                else:
                    expect(found == 0, f"the {name}: no state before a tick {back} ms back")
    print(f"history_depth: {checks} checks pass (a game's world keeps {GAME_BUILT} states where the original keeps "
          f"{GAME}: a verdict on an own input finds its state up to {50 * (GAME_BUILT - 2)} ms after the tick, "
          f"{50 * (GAME - 2)} in the original; a server's 1 and a larger max_ping_time_in_ms as the original, "
          f"-debug_hash_mismatch's 128 the {ROOM_STATES} the cook's room holds)")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    built, _ = base.build(original, 'section', open(base.default_bin('section'), 'rb').read(),
                          None, open(base.late_join_bin(), 'rb').read())
    check(original, bytes(built))


if __name__ == "__main__":
    main()
