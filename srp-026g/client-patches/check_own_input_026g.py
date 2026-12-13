#!/usr/bin/env python3
"""Run a game's own inputs through frames of several lengths, in the original
and in the build with patch 351 (README "An own input after a long frame").

    python check_own_input_026g.py <original survarium.exe>

Requires Python `unicorn`. A world core is built in each machine by the
game's own code (the input events, the places' input lists and input time
lists: check_input_list_room_026g.py's constructors), with a history of
states the check keeps as game_world_core::move leaves it (a state a grid
tick, the newest 11, the simulated times, the valid mark cleared). A frame
is the game's own code in the game's order:

- the local player's input, when the frame has one, through change_input
  (0x1FAB50 a player input, 0x1FB730 a kit choice) with "from network" 0;
- snap_inputs (0x2D2E10), as move calls it before it replays;
- the history brought to the frame's time (the check's: move itself needs a
  world);
- synchronize (0x27E6D0) with a packet sender of the check's, which notes
  each input sent: its message (0xDC, 0xDD precise, 0xDE a kit choice), its
  time and its bytes.

Cases, each from four stack alignments:

- an input made 19 ms before its tick and the next frame 16, 19, 100, 168,
  169, 400, 600 and 1500 ms after it, with nothing new in that frame, with a
  key change, and with a fire (a precise input): while the frame is under
  150 ms past the input's tick the build does what the original does, every
  byte of the lists, the events and the core's times, every message; from
  150 ms on the build puts the input on the last tick before the frame,
  marks the world valid only up to the state before the input's old time
  (a state the history holds) and sends it in that frame, and the frame's
  own new input is the original's; the original sends it at its old tick up
  to 500 ms and never from 500 ms on (its world keeps an input nobody has);
- the same of a kit choice;
- a discard after the gap: the original's input of a 400 ms frame, refused
  by a server and discarded 200 ms later, cannot be taken back (no state
  before its tick is left); the build's input sits on the tick before the
  frame and a discard of it is taken;
- a second long frame after the first: the input the first one made is
  put on the tick before the second.

Says nothing of what a match plays; the local match of three games does.
"""
import struct
import sys

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EDI, UC_X86_REG_ESP, UC_X86_REG_EIP

import patch_026g as base
import check_input_list_room_026g as rooms

PLACES = rooms.PLACES
CHANGE_PLAYER, CHANGE_KIT = 0x1FAB50, 0x1FB730       # stack: the core first / EAX the core
SNAP_INPUTS, SYNCHRONIZE = 0x2D2E10, 0x27E6D0        # ESI the core, EDI the time / stack, EAX the oldest time sent
DISCARD_PLAYER = 0x27D820                            # EAX the time; stack: the core, the place
PASSED_FILTERS, FILTERS = 0x111860, 0x1F1D60C        # has_passed_filters (cdecl); the log's filter list
WRITE_PLAYER, WRITE_KIT = 0x3184A0, 0x3185A0         # the senders' writers (ret 4): EDI / the argument the update
# game_world_core
EVENTS, HISTORY, INPUTS, KITS, TIMES, KIT_TIMES = 0x0, 0x2FB8, 0x2FCC, 0x89D8, 0xE3E4, 0x10330
HORIZON, LEAD, ORIGIN, TIME, NEWEST, VALID = 0x18FB4, 0x18FB8, 0x18FBC, 0x18FC0, 0x18FC4, 0x18FC8
WAITING, KIT_WAITING, RESYNC, LOCAL = 0x18FCC, 0x18FD0, 0x18FD4, 0x18FDC
CORE_SIZE = 0x19100
EVENT_NEXT, EVENT_TIME, EVENT_SENT, EVENT_CHANGED = 0x1B4, 0x1BC, 0x194, 0x1A4
STATE_OLDER, STATE_NEWER, STATE_TIME, STATE_ROOM = 0xC0BA8, 0xC0BAC, 0xC0BB0, 0xC1000
STATES, SENDER, HISTORY_ITEMS = 0x30000000, 0x2F000000, 11
NONE, TICK, REACH, HORIZON_MS = 0xFFFFFFFF, 50, 150, 500
PLACE = 3
WALK, WALK_TURNED, FIRE = (0x3C00, 0x1), (0x3C003C00, 0x3), (0x3C00, 0x21)    # (rotation halves, actions)


def tick_at_or_after(time):
    return (time + TICK - 1) // TICK * TICK


def tick_before(time):
    return (time - 1) // TICK * TICK


class World:
    """A world core in one machine, and the frames run on it."""

    def __init__(self, data, align, start):
        self.game = game = rooms.Game(data)
        self.align, emu = align, game.emu
        emu.mem_map(STATES, 16 * STATE_ROOM, UC_PROT_ALL)
        emu.mem_map(SENDER, 0x1000, UC_PROT_ALL)
        game.word(FILTERS, 1)                      # the log asks its filters, which pass nothing
        emu.hook_add(UC_HOOK_CODE, self.no_line, begin=PASSED_FILTERS, end=PASSED_FILTERS)
        # the packet sender: [SENDER] an object whose vtable's +18h begins a message and +1Ch ends it
        game.word(SENDER, SENDER + 0x10)
        game.word(SENDER + 0x10, SENDER + 0x20)
        game.word(SENDER + 0x20 + 0x18, SENDER + 0x100)
        game.word(SENDER + 0x20 + 0x1C, SENDER + 0x110)
        emu.hook_add(UC_HOOK_CODE, self.begin_message, begin=SENDER + 0x100, end=SENDER + 0x100)
        emu.hook_add(UC_HOOK_CODE, self.end_message, begin=SENDER + 0x110, end=SENDER + 0x110)
        emu.hook_add(UC_HOOK_CODE, self.write_player, begin=WRITE_PLAYER, end=WRITE_PLAYER)
        emu.hook_add(UC_HOOK_CODE, self.write_kit, begin=WRITE_KIT, end=WRITE_KIT)
        self.sent, self.message, self.lines = [], None, 0

        self.core = core = game.block(CORE_SIZE)
        game.call(rooms.EVENTS_BUILD, (), align, esi=core + EVENTS)
        for at in (INPUTS, KITS):
            game.call(rooms.INPUTS["vector"], (), align, ecx=core + at)
            game.call(rooms.INPUTS["resize"], (), align, edi=core + at, ecx=PLACES)
        for at in (TIMES, KIT_TIMES):
            game.call(rooms.TIMES["vector"], (), align, ecx=core + at)
            game.call(rooms.TIMES["resize"], (PLACES,), align, edi=core + at)
        for at, value in ((HORIZON, HORIZON_MS), (LEAD, 0), (ORIGIN, TICK), (TIME, TICK), (NEWEST, TICK),
                          (VALID, NONE), (WAITING, NONE), (KIT_WAITING, NONE), (RESYNC, 0), (LOCAL, PLACE)):
            game.word(core + at, value)
        self.out = game.block(0x10)
        self.settle(start)

    # -- the stubs
    def leave(self, emu, pops, result=None):
        sp = emu.reg_read(UC_X86_REG_ESP)
        if result is not None:
            emu.reg_write(UC_X86_REG_EAX, result)
        emu.reg_write(UC_X86_REG_EIP, self.game.read(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)

    def no_line(self, emu, address, size, _):
        self.lines += 1
        self.leave(emu, 0, 0)

    def begin_message(self, emu, address, size, _):
        self.message = self.game.read(emu.reg_read(UC_X86_REG_ESP) + 4)
        self.leave(emu, 4, SENDER + 0x400)

    def end_message(self, emu, address, size, _):
        self.leave(emu, 4, 0)

    def write_player(self, emu, address, size, _):
        update = emu.reg_read(UC_X86_REG_EDI)
        rotation, actions, time = struct.unpack("<III", emu.mem_read(update, 12))
        self.sent.append((self.message, time, (rotation, actions)))
        self.leave(emu, 4)

    def write_kit(self, emu, address, size, _):
        update = self.game.read(emu.reg_read(UC_X86_REG_ESP) + 4)
        value, time = emu.mem_read(update, 1)[0], self.game.read(update + 4)
        self.sent.append((self.message, time, value))
        self.leave(emu, 4)

    # -- the world's state
    def read(self, at):
        return self.game.read(self.core + at)

    def settle(self, now):
        """The history as move leaves it at `now`: a state a grid tick, the newest 11; nothing to replay."""
        game, core = self.game, self.core
        newest = now // TICK * TICK
        times = [t for t in range(newest - (HISTORY_ITEMS - 1) * TICK, newest + TICK, TICK) if t >= TICK]
        for n, time in enumerate(times):
            state = STATES + n * STATE_ROOM
            game.word(state + STATE_TIME, time)
            game.word(state + STATE_OLDER, state - STATE_ROOM if n else 0)
            game.word(state + STATE_NEWER, state + STATE_ROOM if n + 1 < len(times) else 0)
        game.word(core + HISTORY, len(times))
        game.word(core + HISTORY + 4, STATES)
        game.word(core + HISTORY + 8, STATES + (len(times) - 1) * STATE_ROOM)
        game.word(core + TIME, now)
        game.word(core + NEWEST, max(self.read(NEWEST), now))
        game.word(core + VALID, NONE)

    def states(self):
        game, out, state = self.game, [], self.read(HISTORY + 8)
        while state:
            out.append(game.read(state + STATE_TIME))
            state = game.read(state + STATE_OLDER)
        return out

    def nodes(self, vector=INPUTS):
        """The local place's inputs, oldest first: (time, the input's 8 bytes, precise, own part, network part)."""
        game, out = self.game, []
        node = game.read(game.read(self.core + vector) + PLACE * 0x480 + 4)
        while node:
            flags = bytes(game.emu.mem_read(node + 0x24, 3))
            out.append((game.read(node + 0x20), bytes(game.emu.mem_read(node + 8, 8)), *flags))
            node = game.read(node)
        return out

    def events(self):
        """The input events, oldest first: (time, the places sent by kind, the places changed by kind)."""
        game, out, event = self.game, [], self.read(EVENTS + 4)
        while event:
            words = struct.unpack("<8I", game.emu.mem_read(event + EVENT_SENT, 32))
            out.append((game.read(event + EVENT_TIME), words[:4], words[4:]))
            event = game.read(event + EVENT_NEXT)
        return out

    def state(self):
        return (self.nodes(), self.nodes(KITS), self.events(),
                tuple(self.read(at) for at in (TIME, NEWEST, VALID, WAITING, KIT_WAITING)), tuple(self.sent))

    # -- the game's code
    def input(self, time, value):
        rotation, actions = value
        result, _ = self.game.call(CHANGE_PLAYER, (self.core, rotation, actions, time, PLACE, 0, 0, 0, self.out),
                                   self.align)
        return result

    def kit(self, time, value):
        result, _ = self.game.call(CHANGE_KIT, (value, time, PLACE, 0, 0, 0, self.out), self.align, eax=self.core)
        return result

    def frame(self, now, input=None, kit=None):
        """A frame at `now`: (what it sent, the time the world is valid up to before it replays)."""
        before = len(self.sent)
        if input is not None:
            self.input(now, input)
        if kit is not None:
            self.kit(now, kit)
        self.game.call(SNAP_INPUTS, (), self.align, esi=self.core, edi=now)
        valid = self.read(VALID)
        if valid != NONE:
            assert any(time <= valid for time in self.states()), f"no state at or before {valid} ({self.states()})"
        self.settle(now)
        result, _ = self.game.call(SYNCHRONIZE, (self.core, now, SENDER), self.align,
                                   eax=(self.read(NEWEST) - self.read(HORIZON)) & 0xFFFFFFFF)
        return self.sent[before:], valid

    def discard(self, time):
        result, _ = self.game.call(DISCARD_PLAYER, (self.core, PLACE), self.align, eax=time)
        return result


def check(original, built):
    checks = 0

    def expect(condition, what):
        nonlocal checks
        assert condition, what
        checks += 1

    made = 57_731                                    # 19 ms before its tick
    own_tick, before_made = tick_at_or_after(made), tick_before(made)

    def pair(align):
        worlds = [World(data, align, made - 16) for data in (original, built)]
        for world in worlds:
            sent, _ = world.frame(made - 16)
            assert sent == []
        return worlds

    def unsent(world, vector=INPUTS):
        """The local place's inputs the world plays that nobody was sent."""
        sent = {(time, value) for _, time, value in world.sent}
        if vector == KITS:
            return [(time, value[0]) for time, value, *_ in world.nodes(vector) if (time, value[0]) not in sent]
        return [(time, struct.unpack("<II", value)) for time, value, *_ in world.nodes(vector)
                if (time, struct.unpack("<II", value)) not in sent]

    for align in range(4):
        for gap in (16, 19, 100, 168, 169, 400, 600, 1500):
            late = made + gap - own_tick >= REACH
            for second in (None, WALK_TURNED, FIRE):
                name = f"a frame {gap} ms after an input" + {None: "", WALK_TURNED: ", a key change in it",
                                                               FIRE: ", a fire in it"}[second]
                stock, ours = pair(align)
                for world in (stock, ours):
                    sent, valid = world.frame(made, input=WALK)
                    assert sent == [] and world.read(WAITING) == made, (sent, world.read(WAITING))
                expect(stock.state() == ours.state(), f"{name}: the input's own frame is the original's")
                now = made + gap
                (stock_sent, stock_valid), (our_sent, our_valid) = [w.frame(now, input=second) for w in (stock, ours)]
                if not late:
                    expect(stock.state() == ours.state() and stock_valid == our_valid,
                           f"{name}: the build is the original ({stock.state()} / {ours.state()})")
                    if second is None and now >= own_tick:
                        expect(stock_sent == [(0xDC, own_tick, WALK)], f"{name}: sent at its tick ({stock_sent})")
                    elif second is None:
                        expect(stock_sent == [] and stock.read(WAITING) == made, f"{name}: it waits for its tick")
                    expect(not ours.game.lines, f"{name}: no line in the patches' log ({ours.game.lines})")
                else:
                    current = tick_before(now)
                    expect(our_sent[0] == (0xDC, current, WALK),
                           f"{name}: the build sends it at the tick before the frame ({our_sent})")
                    expect(ours.nodes()[0][0] == current and ours.nodes()[0][1] == stock.nodes()[0][1],
                           f"{name}: its node is on that tick, the input as it was ({ours.nodes()})")
                    expect(len(ours.game.lines) == 1 and b"own_input: the input of " in ours.game.lines[0]
                           and str(current).encode() in ours.game.lines[0],
                           f"{name}: one line in the patches' log ({ours.game.lines})")
                    expect(our_valid == before_made,
                           f"{name}: the world is played again from the state before the input ({our_valid})")
                    expect(stock_valid == before_made, f"{name}: as the original plays it again ({stock_valid})")
                    if now - own_tick >= HORIZON_MS:
                        expect(not any(time == own_tick for _, time, _ in stock_sent)
                               and (own_tick, WALK) in unsent(stock),
                               f"{name}: the original keeps it at {own_tick} and sends it to nobody ({stock_sent})")
                    else:
                        expect(stock_sent[0] == (0xDC, own_tick, WALK),
                               f"{name}: the original sends it at {own_tick}, {now - own_tick} ms late ({stock_sent})")
                    expect(stock_sent[1:] == our_sent[1:] if now - own_tick < HORIZON_MS else stock_sent == our_sent[1:],
                           f"{name}: the frame's own input is sent as the original sends it")
                    expect(stock.nodes()[1:] == ours.nodes()[1:] and stock.events()[-1] == ours.events()[-1]
                           if second else len(ours.nodes()) == 1,
                           f"{name}: and is in the list as the original has it")
                # the frames after: everything the world plays has been sent, at the time it is played
                for later in (now + 16, now + 66):
                    stock_after, ours_after = [w.frame(later) for w in (stock, ours)]
                    if not late:
                        expect(stock.state() == ours.state() and stock_after == ours_after,
                               f"{name}: {later - now} ms on the build is the original")
                expect(unsent(ours) == [], f"{name}: the build's world plays no input nobody has ({unsent(ours)})")
                if late and second:
                    expect([n[0] for n in ours.nodes()] == sorted(n[0] for n in ours.nodes())
                           and ours.nodes()[1:] == stock.nodes()[1:], f"{name}: the list in time's order")
                expect(ours.lines == stock.lines == 0, f"{name}: no line of the game's log asked")

        # a kit choice
        for gap in (16, 100, 168, 169, 400, 600, 1500):
            name = f"a frame {gap} ms after a kit choice"
            stock, ours = pair(align)
            for world in (stock, ours):
                sent, _ = world.frame(made, kit=2)
                assert sent == [] and world.read(KIT_WAITING) == made
            now = made + gap
            (stock_sent, stock_valid), (our_sent, our_valid) = [w.frame(now) for w in (stock, ours)]
            if now - own_tick < REACH:
                expect(stock.state() == ours.state() and stock_valid == our_valid, f"{name}: the build is the original")
            else:
                current = tick_before(now)
                expect(our_sent == [(0xDE, current, 2)] and ours.nodes(KITS)[0][0] == current
                       and our_valid == before_made, f"{name}: sent at the tick before the frame ({our_sent})")
                expect((stock_sent == []) == (now - own_tick >= HORIZON_MS) and stock.nodes(KITS)[0][0] == own_tick,
                       f"{name}: the original's stays at its tick, sent only under the horizon ({stock_sent})")
            for world in (stock, ours):
                world.frame(now + 66)
            expect(unsent(ours, KITS) == [], f"{name}: the build's world plays no kit choice nobody has")

        # a discard after the gap
        stock, ours = pair(align)
        for world in (stock, ours):
            world.frame(made, input=WALK)
            world.frame(made + 400)
        current = tick_before(made + 400)
        for world in (stock, ours):
            world.frame(made + 500)
            world.frame(made + 600)
        expect(stock.discard(own_tick) != 0 and stock.nodes()[0][0] == own_tick and stock.read(VALID) == NONE,
               "the original cannot take its input back 581 ms after its tick: it stays, nothing is replayed")
        expect(ours.discard(current) == 0 and ours.nodes() == [] and ours.read(VALID) == current - TICK,
               f"the build's input, on {current}, is taken back and the world replayed from before it")

        # a second long frame: the first one's own input is put on the tick before the second
        stock, ours = pair(align)
        for world in (stock, ours):
            world.frame(made, input=WALK)
        first, second = made + 700, made + 1400
        for world in (stock, ours):
            world.frame(first, input=WALK_TURNED)
        sent, valid = ours.frame(second)
        expect(sent == [(0xDC, tick_before(second), WALK_TURNED)] and valid == tick_before(first),
               f"the second long frame's input goes on the tick before it ({sent}, valid to {valid})")
        expect([n[0] for n in ours.nodes()] == [tick_before(first), tick_before(second)] and unsent(ours) == [],
               f"both inputs on their ticks, both sent ({ours.nodes()})")
        stock.frame(second)
        expect(len(unsent(stock)) == 2, f"the original's world plays two inputs nobody has ({unsent(stock)})")
    print(f"{checks} own-input cases passed (a frame under {REACH} ms past an input's tick: the build is the original, "
          f"byte for byte; later: the input on the tick before the frame, replayed from the state before it, sent in "
          f"that frame; the original sends it late up to {HORIZON_MS} ms and never after)")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    built, _ = base.build(original, 'section', open(base.default_bin('section'), 'rb').read(),
                          None, open(base.late_join_bin(), 'rb').read())
    check(original, bytes(built))


if __name__ == "__main__":
    main()
