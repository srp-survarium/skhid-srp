#!/usr/bin/env python3
"""A frame's own input cut in two or three at a click (../docs/notes/frame-warp.md, "Click split"):
the game's own input lists, snaps and sender, run on the inputs such a frame makes, in the original
and in the build.

    python check_click_split_026g.py <original survarium.exe> [--original] [--write-clock]

Patch 421's own (frame_warp/split.rs), after the recipe's cases below:

- the game's clock: the frame's time is 0x1EEA90's read of the floating timer (game+52D8h), and the
  cut maps a press's stamp through the same function (GameClock::ms_at). Here 0x1EEA90 runs on
  drawn timers with QueryPerformanceCounter answering a drawn counter (the thread's frequency in its
  TLS block), and its ms are compared with rust/patches/src/frame_warp/clock_exe.tsv, which
  `cargo test -p patches frame_warp::split` compares with GameClock::ms_at (--write-clock writes it);
- the cut's own pieces: rust/patches/src/frame_warp/split_cases.tsv, which split.rs's test writes
  from the cut of the recipe's frames (and fails when it is not what the cut makes), each run as the
  glue makes it: the frame before's own input, then each of our pieces through change_local_input
  0x1EEDE0 (ECX the input record, EAX an out word, the match: the core less 1F8h) and snap_inputs at
  its time, then the frame's own input through change_local_input at the frame's time (or none),
  then the frame's snap and send. Every node sent, the other game's list the same, no two nodes at
  one time, nothing refused, the press's node the cut's (its time, its turn, sent precise), the turn
  piece a node of its own before it or merged into the frame before's.

Requires Python `unicorn`. The world cores and frames are check_own_input_026g.py's (the game's
change_input 0x1FAB50, snap_inputs 0x2D2E10, synchronize 0x27E6D0 with a sender that notes each
message). A frame here makes up to three own inputs, each through change_input as
`change_local_input` makes its one (from network 0), at times in (the frame before, the frame]:

- the turn up to the picture shown at the click, one millisecond before the press;
- the press (FIRE, bit 20h) at its time, with no turn;
- the rest of the frame's turn at the frame's time.

Two ways: "cut" makes them one after another, then the frame's snap and send; "as frames" also
snaps after each piece at its own time, as a frame of its own at that time would. Every message
sent goes to a second world core where the place is not the local one, through change_input as the
relay handler 0x27C280 calls it (from network 1, precise for 0xDD as for 0xEC): its list is what
every other game holds.

What a bullet reads is the turn of the place's nodes before the press's node (weapon_fire.md,
"Which eye a shot reads": the press's own turn is not in the eye, every earlier input's is). What
the run shows, the same in both exes, at four stack alignments:

- today's one input a frame: the frame's turn is in the press's node, not in the eye;
- the press off the grid, a turn of the frame before in its tick: the turn piece merges into that
  node, pulled to one millisecond before the press, which the press makes precise; both go as 0xDD,
  the rest waits for its tick and goes as 0xDC; the other game holds the same nodes; the shown turn
  is before the press. Both ways;
- cut, three cases lose a node: the frame before's input still waiting in the tick before (its mark,
  core+18FCCh, is cleared when the press flags the turn piece precise, so it is never snapped onto
  its tick and never sent); and, with an older node still waiting, the rest of the turn behind a
  precise press (the snap moves the older node, stops at the press, whose tick is not reached, and
  being precise it marks nothing after it). The local world plays a node nobody has. As frames,
  every node goes;
- the press on the grid is not precise and merges with the turn piece a millisecond before: the
  shown turn is in the press's node. A millisecond later the press is precise and the turn before it;
- a turn piece at the time of the frame before's own input: two nodes at one time, one sent;
- a piece at or before the last world loaded from the network (core+18FD4h): refused (6), no node.
"""
import random
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_DS, UC_X86_REG_ES, UC_X86_REG_ESP, UC_X86_REG_FS, UC_X86_REG_GDTR, \
    UC_X86_REG_SS

import patch_026g as base
import check_own_input_026g as own

PLACE, OTHER_LOCAL, RESYNC = own.PLACE, 5, own.RESYNC
WALK, FIRE = 0x1, 0x21
REFUSED = 6
CHANGE_LOCAL, MATCH_CORE = 0x1EEDE0, 0x1F8            # game_world::change_local_input; pvp_match+1F8h the core
READ_CLOCK, QPC_SLOT = 0x1EEA90, 0x870158             # floating_timer's ms (ECX the timer); QueryPerformanceCounter
HERE = Path(__file__).resolve().parent
TABLES = HERE / "rust" / "patches" / "src" / "frame_warp"
CLOCK_TABLE, CASES_TABLE = TABLES / "clock_exe.tsv", TABLES / "split_cases.tsv"
TEB, TIMER, QPC_STUB, FPU_WORD = 0x26000000, 0x26010000, 0x26020000, 0x26030000


def half(value):
    return struct.unpack("<H", struct.pack("<e", value))[0]


def turn_of(rotation):
    """The first half (the yaw's turn) of an input's rotation, as a float."""
    return struct.unpack("<e", struct.pack("<H", rotation & 0xFFFF))[0]


class Local(own.World):
    """The world core of the game that makes the inputs (its place is PLACE)."""

    def piece(self, time, turn, actions):
        return self.input(time, (half(turn), actions))

    def snap(self, now):
        self.game.call(own.SNAP_INPUTS, (), self.align, esi=self.core, edi=now)

    def local(self, time, rotation, actions):
        """change_local_input as game_world::tick calls it at 0x1F7923 and patch 421's glue for its pieces: ECX
        the input record (rotation, actions, time, the place), EAX an out word, the match (its +1F8h the core),
        from network 0, precise 0."""
        record = self.game.block(0x10)
        for at, value in ((0, rotation), (4, actions), (8, time), (0xC, PLACE)):
            self.game.word(record + at, value)
        result, _ = self.game.call(CHANGE_LOCAL, (self.core - MATCH_CORE, 0, 0), self.align, ecx=record, eax=self.out)
        return result


class Remote(own.World):
    """Another game's world core: PLACE is not its own, PLACE's inputs come as relays."""

    def __init__(self, data, align, start):
        super().__init__(data, align, start)
        self.game.word(self.core + own.LOCAL, OTHER_LOCAL)

    def relay(self, kind, time, value):
        rotation, actions = value
        result, _ = self.game.call(own.CHANGE_PLAYER, (self.core, rotation, actions, time, PLACE, 1, 0,
                                                        int(kind == 0xDD), self.out), self.align)
        return result


def nodes(world):
    return [(time, struct.unpack("<II", value)) for time, value, *_ in world.nodes()]


def run(data, align, frames, as_frames):
    """frames: [(now, [(time, turn, actions)])]. The local world's nodes, every message, the other world's
    nodes, the refusals."""
    start = frames[0][0] - 16
    local, remote = Local(data, align, start), Remote(data, align, start)
    local.frame(start)
    remote.frame(start)
    refused = []
    for now, pieces in frames:
        for time, turn, actions in pieces:
            if local.piece(time, turn, actions) == REFUSED:
                refused.append(time)
            if as_frames and time < now:
                local.snap(time)
        local.frame(now)
    last = frames[-1][0]
    for later in (last + 16, last + 33, last + 66, last + 116, last + 216):
        local.frame(later)
    for kind, time, value in local.sent:
        remote.settle(max(time, remote.read(own.TIME)))
        remote.relay(kind, time, value)
    return nodes(local), list(local.sent), nodes(remote), refused


def shot_eye(nodes_list):
    """(the press's node time, the turn of every node before it, the press's own turn)."""
    press = next((time, value) for time, value in nodes_list if value[1] & 0x20)
    before = sum(turn_of(value[0]) for time, value in nodes_list if time < press[0])
    return press[0], before, turn_of(press[1][0])


OK, LOST, MERGED, TWICE = "every node sent", "a node nobody is sent", "the turn in the press", "two nodes at one time"


def check(data, label):
    checks = 0

    def expect(condition, what):
        nonlocal checks
        assert condition, f"{label}: {what}"
        checks += 1

    def case(name, frames, shown, outcomes):
        """`shown`: the turn the picture at the click had (the inputs before the press). `outcomes`: (cut, as
        frames), each OK (every node sent, the other game's list the same, the shown turn before the press and
        none in it), LOST (a node the local world plays is sent to nobody), MERGED (all sent, the same lists,
        but the shown turn is in the press's own node: not in the eye) or TWICE (two own nodes at one time)."""
        for as_frames, outcome in zip((False, True), outcomes):
            mode = "as frames" if as_frames else "cut"
            for align in range(4):
                local, sent, remote, refusals = run(data, align, frames, as_frames)
                where = f"{name} ({mode}, alignment {align})"
                expect(refusals == [], f"{where}: nothing refused ({refusals})")
                unsent = [n for n in local if (0xDD, *n) not in sent and (0xDC, *n) not in sent]
                times = [time for time, _ in local]
                if outcome == TWICE:
                    expect(len(set(times)) < len(times) and unsent and local != remote,
                           f"{where}: two own nodes at one time, one sent ({local} / {sent})")
                    continue
                if outcome == LOST:
                    expect(unsent and local != remote, f"{where}: a node nobody is sent ({local} / {sent})")
                    continue
                expect(unsent == [] and local == remote,
                       f"{where}: every node sent, the other game's the same ({local} / {sent} / {remote})")
                _, before, own_turn = shot_eye(local)
                if outcome == MERGED:
                    expect(before != shown and own_turn != 0,
                           f"{where}: the shown turn in the press's own node ({before}, {own_turn}; {local})")
                else:
                    expect(before == shown and own_turn == 0,
                           f"{where}: the shown turn before the press ({before} of {shown}, {own_turn}; {local})")
            print(f"  {name}, {mode}: {outcome}; nodes {local}, sent {[(hex(k), t, v) for k, t, v in sent]}")

    print(f"{label}:")
    a, b, c = 0.25, 0.125, 0.0625          # the frame before's turn, the turn to the shown look, the rest
    case("today's press frame (one input, the frame's turn in the press)",
         [(57_716, [(57_716, a, WALK)]), (57_733, [(57_733, b, FIRE)])], a + b, (MERGED, MERGED))
    case("press off the grid, the frame before in its tick",
         [(57_716, [(57_716, a, WALK)]), (57_733, [(57_729, b, WALK), (57_730, 0, FIRE), (57_733, c, FIRE)])],
         a + b, (OK, OK))
    case("press off the grid, the frame before in the tick before",
         [(57_699, [(57_699, a, WALK)]), (57_733, [(57_729, b, WALK), (57_730, 0, FIRE), (57_733, c, FIRE)])],
         a + b, (LOST, OK))
    case("press off the grid, no rest of the turn",
         [(57_716, [(57_716, a, WALK)]), (57_733, [(57_729, b, WALK), (57_730, 0, FIRE)])], a + b, (OK, OK))
    case("press on the grid", [(57_733, [(57_733, a, WALK)]),
                               (57_766, [(57_749, b, WALK), (57_750, 0, FIRE), (57_766, c, FIRE)])],
         a + b, (MERGED, MERGED))
    case("press on the grid stamped a millisecond later",
         [(57_733, [(57_733, a, WALK)]), (57_766, [(57_749, b, WALK), (57_751, 0, FIRE), (57_766, c, FIRE)])],
         a + b, (LOST, OK))
    case("turn on the grid, the press a millisecond after (two ticks)",
         [(57_733, [(57_733, a, WALK)]), (57_766, [(57_750, b, WALK), (57_751, 0, FIRE), (57_766, c, FIRE)])],
         a + b, (LOST, OK))
    case("a frame over two ticks, the frame before's input waiting in the first",
         [(57_690, [(57_690, a, WALK)]), (57_790, [(57_704, b, WALK), (57_705, 0, FIRE), (57_790, c, FIRE)])],
         a + b, (LOST, OK))
    case("press a millisecond after the frame before, no turn piece",
         [(57_716, [(57_716, a, WALK)]), (57_733, [(57_717, 0, FIRE), (57_733, c, FIRE)])], a, (OK, OK))
    case("a turn piece at the frame before's own time",
         [(57_716, [(57_716, a, WALK)]), (57_733, [(57_716, b, WALK), (57_717, 0, FIRE), (57_733, c, FIRE)])],
         a + b, (TWICE, TWICE))
    # a piece at or before the last world loaded (core+18FD4h): refused
    for align in range(4):
        local = Local(data, align, 57_700)
        local.frame(57_700)
        local.game.word(local.core + RESYNC, 57_729)
        results = [local.piece(57_729, b, WALK), local.piece(57_730, 0, FIRE), local.piece(57_733, c, FIRE)]
        local.frame(57_733)
        expect(results[0] == REFUSED and REFUSED not in results[1:],
               f"a piece at the last resync's time is refused, the later ones taken ({results})")
        expect(57_729 not in [t for t, _ in nodes(local)], f"and makes no node ({nodes(local)})")
    print(f"  a piece at the last world loaded (core+18FD4h): refused ({REFUSED}), no node; the later pieces taken")
    print(f"{label}: {checks} click-split cases passed")


class Clock:
    """The exe's floating_timer read (0x1EEA90) in a machine of its own: QueryPerformanceCounter answers the counter
    asked, the thread's TLS block (fs:[2Ch], its first block +8) holds the frequency, the x87 at Windows' control
    word for a new thread (27Fh: 53 bits)."""

    def __init__(self, data):
        self.game = game = own.rooms.Game(data)
        emu = game.emu
        for at in (TEB, TIMER, QPC_STUB, FPU_WORD):
            emu.mem_map(at, 0x3000 if at == TEB else 0x1000, UC_PROT_ALL)
        game.word(TEB + 0x2C, TEB + 0x100)
        game.word(TEB + 0x100, TEB + 0x200)
        gdt = TEB + 0x2000
        emu.mem_write(gdt, bytes(8) + struct.pack("<HHBBBB", 0xFFFF, TEB & 0xFFFF, (TEB >> 16) & 0xFF, 0x93, 0xCF,
                                                  (TEB >> 24) & 0xFF)
                      + struct.pack("<HHBBBB", 0xFFFF, 0, 0, 0x93, 0xCF, 0))
        emu.reg_write(UC_X86_REG_GDTR, (0, gdt, 23, 0))
        emu.reg_write(UC_X86_REG_FS, 1 << 3)
        for segment in (UC_X86_REG_SS, UC_X86_REG_DS, UC_X86_REG_ES):
            emu.reg_write(segment, 2 << 3)
        game.word(QPC_SLOT, QPC_STUB)
        emu.hook_add(UC_HOOK_CODE, self.counter, begin=QPC_STUB, end=QPC_STUB)
        # fldcw [FPU_WORD] / hlt-free stop: run it once
        emu.mem_write(FPU_WORD, struct.pack("<H", 0x27F))
        emu.mem_write(QPC_STUB + 0x100, b"\xD9\x2D" + struct.pack("<I", FPU_WORD) + b"\x90")
        emu.emu_start(QPC_STUB + 0x100, QPC_STUB + 0x106)
        self.now = 0

    def counter(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        emu.mem_write(self.game.read(sp + 4), struct.pack("<Q", self.now))
        own.World.leave(self, emu, 4, 1)

    def ms(self, base, start, end, rate, extra, frequency, counter):
        game = self.game
        game.emu.mem_write(TIMER, struct.pack("<QQQQII", base, start, end, 0, rate, extra))
        game.emu.mem_write(TEB + 0x208, struct.pack("<Q", frequency))
        self.now = counter
        result, _ = game.call(READ_CLOCK, (), 0, ecx=TIMER)
        return result


def clock_rows(data):
    """Drawn timers as the game makes them (its rate 1 in a match, a correction's extra of 0.3 either way up to its end,
    frequencies of the counters Windows has), and some of any rate over counts short enough that the x87's 53 and 64
    bits make the same product; each with its counter and the exe's ms."""
    draw, clock, rows = random.Random(0x5EED421), Clock(data), []
    f32 = lambda value: struct.unpack("<I", struct.pack("<f", value))[0]
    for n in range(1500):
        frequency = draw.choice((10_000_000, 3_579_545, 2_929_687, 24_000_000, draw.randrange(1_000_000, 4_000_000_000)))
        start = draw.randrange(1 << 50)
        if n % 3 == 2:
            rate, extra = f32(draw.uniform(0.25, 4.0)), f32(draw.uniform(-1.0, 1.0))
            end, counter = start + draw.randrange(1 << 23), start + draw.randrange(1 << 23)
        else:
            rate, extra = f32(1.0), draw.choice((0, f32(0.3), f32(-0.3)))
            end = start + draw.randrange(1 << 28) if extra else start
            counter = start + draw.choice((draw.randrange(1 << 28), draw.randrange(1 << 44)))
        base = draw.randrange(1 << 54)
        rows.append((base, start, end, rate, extra, frequency, counter,
                     clock.ms(base, start, end, rate, extra, frequency, counter)))
    return rows


def check_clock(data, label, write):
    rows = clock_rows(data)
    text = "# base\tstart\tend\trate (f32 bits)\textra (f32 bits)\tfrequency\tcounter\tms: 0x1EEA90's, in Unicorn " \
           "(check_click_split_026g.py --write-clock)\n" + "".join("\t".join(f"{v:X}" for v in row) + "\n" for row in rows)
    if write:
        CLOCK_TABLE.write_text(text)
    assert CLOCK_TABLE.read_text() == text, f"{label}: the exe's clock is not {CLOCK_TABLE.name}"
    print(f"{label}: the clock's read, {len(rows)} drawn timers and counters, its ms {CLOCK_TABLE.name}'s")


def parse_input(text):
    time, rotation, keys = text.split(",")
    return int(time), int(rotation, 16), int(keys, 16)


def check_cases(data, label):
    """split_cases.tsv's frames as patch 421's glue makes them, every row from four stack alignments."""
    lines = [line.split("\t") for line in CASES_TABLE.read_text().splitlines() if not line.startswith("#")]
    checks = 0

    def expect(condition, what):
        nonlocal checks
        assert condition, f"{label}: {what}"
        checks += 1

    for name, before, now, resync, ours, own_input, press in lines:
        before, now, resync, press = parse_input(before), int(now), int(resync), parse_input(press)
        ours = [parse_input(piece) for piece in ours.split(";") if piece]
        own_input = None if own_input == "skip" else parse_input(own_input)
        turn_piece = next((piece for piece in ours if not piece[2] & 0x20), None)
        for align in range(4):
            where = f"{name} (alignment {align})"
            start = before[0] - 16
            local, remote = Local(data, align, start), Remote(data, align, start)
            local.frame(start)
            remote.frame(start)
            local.frame(before[0], input=before[1:])
            local.game.word(local.core + RESYNC, resync)
            refused = []
            for time, rotation, keys in ours:
                if local.local(time, rotation, keys) == REFUSED:
                    refused.append(time)
                local.snap(time)
            if own_input is not None and local.local(*own_input) == REFUSED:
                refused.append(now)
            local.frame(now)
            for later in (now + 16, now + 33, now + 66, now + 116, now + 216):
                local.frame(later)
            for kind, time, value in local.sent:
                remote.settle(max(time, remote.read(own.TIME)))
                remote.relay(kind, time, value)
            nodes_local, nodes_remote, sent = nodes(local), nodes(remote), local.sent
            expect(refused == [], f"{where}: nothing refused ({refused})")
            unsent = [n for n in nodes_local if (0xDD, *n) not in sent and (0xDC, *n) not in sent]
            expect(unsent == [] and nodes_local == nodes_remote,
                   f"{where}: every node sent, the other game's the same ({nodes_local} / {sent} / {nodes_remote})")
            times = [time for time, _ in nodes_local]
            expect(len(set(times)) == len(times), f"{where}: no two nodes at one time ({nodes_local})")
            pressed = next(((time, value) for time, value in nodes_local if value[1] & 0x20), None)
            expect(pressed == (press[0], (press[1], press[2])), f"{where}: the press's node the cut's ({pressed} / {press})")
            if (press[0] - 50) % 50:
                expect((0xDD, press[0], (press[1], press[2])) in sent, f"{where}: the press sent precise ({sent})")
            if turn_piece is not None:
                at, rotation, keys = turn_piece
                node = next((value for time, value in nodes_local if time == at), None)
                kept = any(time == before[0] for time, _ in nodes_local)
                expect(node is not None and (node == (rotation, keys) or not kept),
                       f"{where}: the turn piece a node of its own at {at}, or the frame before's merged there ({nodes_local})")
                # the press makes the node before it in its tick precise: one on the grid is the tick's own
                kind = 0xDD if (at - 50) % 50 else 0xDC
                expect(any(k == kind and time == at for k, time, _ in sent), f"{where}: sent as {kind:#x} ({sent})")
        print(f"  {name}: ours {ours}, the game's {own_input}; nodes {nodes_local}")
    print(f"{label}: {checks} checks of the cut's own frames passed ({len(lines)} frames)")


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    check(original, "the original")
    check_clock(original, "the original", "--write-clock" in sys.argv)
    check_cases(original, "the original")
    if "--original" in sys.argv:
        return
    built, _ = base.build(original, 'section', open(base.default_bin('section'), 'rb').read(),
                          None, open(base.late_join_bin(), 'rb').read())
    check(bytes(built), "the build")
    check_cases(bytes(built), "the build")


if __name__ == "__main__":
    main()
