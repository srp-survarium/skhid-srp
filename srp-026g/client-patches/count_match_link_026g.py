#!/usr/bin/env python3
"""Patch 612, what the match link costs against the game's own transport: instructions, under Unicorn.

The same recorded traffic (`link_bench --trace`: `Q` a message the game queues, `F` a frame, `D` a datagram
of the server's) goes through both in the built exe, each in a machine of its own:

- the link: the hooks of patch 612 on the made-up match client of check_match_link_026g.py, ws2_32 a stub.
  A frame is the `match_link.flush` hook (the socket is read, the datagrams are taken, the queue is sent),
  then the `match_link.dispatch` hook (what came is handed to the game's functions), and the
  `match_link.enqueue` hook for each message queued;
- the game's own transport: `vostok::network_core::udp_match_connection`, the protocol machine under the asio
  client, built by its own constructor and called as `udp_match_client` calls it: `enqueue` (0x3FCF00),
  `process_incoming_packet` (0x3F3BB0) a datagram, `send_queued_packets` (0x3FBF70) a frame. It does this
  work on the network thread as the datagrams come; a frame here is the same work added up (the frame's
  messages queued, its datagrams taken, its send).

Counted: every instruction executed in the exe's image (the arena's Rust, its hook entries, the game's own
code) from a call's entry to its return, in two ways: a `rep` instruction once (as a processor's counter of
instructions has it), and with each of its repetitions (as Unicorn's hook and a single-stepped run have it:
a `rep stos` over 512 bytes is 513). What a copy or a fill costs lies between the two. The C library's
mark of SSE2 is set, as its start-up (not run here) sets it on any processor the game runs on: the game's
memcpy then takes its vector loop for 256 bytes and more, and `rep movsd` below that.

Not counted, on either side: what is a stub in Python (the imports, so the socket and the clock; the game's
functions a message is handed to) and how a packet of the game's is made (the pool's own code gives it, the
message is written as `construct_packet` and a writer leave it). Both sides take their packets from a real
pool of 256, and the pool's own code that frees them runs and is counted.

The game's own transport is cut where the connection ends:
- below, at the client's send function (`send_queued_packets`' third argument): a stub takes the finished
  datagram; the two functions the connection gives along (its statistics' `register_sent_packet` and its
  `handle_send`, the send's completion) are called after the flush, as asio does, and counted. The asio
  client itself (`udp_match_client`: the socket's calls and their handlers, a port drawn for each datagram,
  the receive's restart) is not run: the original's count lacks it;
- above, at the client's message function (`udp_match_client+1220h`): a stub takes the message. What the
  engine does with it before the game's handler (`match_client_impl::on_packet_received`: a copy into a
  packet for the logic thread, the hand-over there) is not run either, while the link's hand-over is in
  its count (the dispatch hook, shown on a line of its own).
Its logger is a stub (the lines are shown), its statistics are off as the image has them (their switch, a
console variable's byte at 0x1F1D9EA, is 0: each `register_*` returns at once), and `join_net_messages`
is set (live games join).

The recorded datagrams ack what another run of the game sent, so each one's ACK fields are written anew
for the client it is given to, the same way for both: the tail ACK bytes go, `rseq` is the last seq that
client sent, and the bits say "received" for the datagrams before it, as many as the field has room for
and were sent:
- `--acks all` (the default): the six before it, and in tail bytes every datagram that client sent since
  the last one it was given, as a server that lost nothing acks;
- `--acks six`: the six before it alone (`ack0 = 7Eh | multi`). Of a burst (a world's 128 chunks) seven are
  acked then, and each client sends the rest again every 500 ms: the table is of that.

Under the table: that nothing was dropped. The messages each side handed to the game (the same ones, or
the run fails), the datagrams the game's own transport gave up and its log's lines, and the link's own
line of what it refused (the server's 0xFD closes it after the last frame, not counted).

    python3 count_match_link_026g.py <the built exe> <trace>... [--acks six|all] [--frames N]
"""
import argparse
import collections
import os
import struct

from unicorn import UC_HOOK_CODE, UcError
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP

import patch_026g as base
import check_match_link_026g as link
from check_match_link_026g import (CONNECT, CONNECTING, CONNECTING_ON, DISPATCH, DISPATCH_ON, ENQUEUE, FLUSH, HOLDER, PORT,
                                   RETURN, SCRATCH, SERVER, STACK, STUBS, TICKS_PER_MS, TRANSPORT)

# The game's own functions, each as its caller calls it (tools/re-kit/v026g, transport.md).
POOL_CONSTRUCT = 0x279C40           # EAX the arena's bytes, ECX a function it copies, (this, arena)
PACKET_ALLOCATE = 0x279D80          # ESI the pool; EAX the packet, 0 when none is free
PACKET_CONSTRUCT = 0x278D00         # EAX the packet
MESSAGE_CONSTRUCT = 0x378080        # construct_packet: ESI the packet, (table, id): the id, its row's lifetime and resend time
STATS_CONSTRUCT = 0x3504C0          # EAX this, (table, the switch's byte, the first id sent, the first received)
CONNECTION_CONSTRUCT = 0x3F9D60     # ESI this, (pool, table, timeout, idle time, statistics)
CONNECTION_CONNECT = 0x3FCC40       # (connection, time, the first message's packet)
CONNECTION_ENQUEUE = 0x3FCF00       # EAX the connection, ESI the packet
CONNECTION_SEND = 0x3FBF70          # send_queued_packets: (connection, time, the client's send function)
CONNECTION_RECEIVE = 0x3F3BB0       # process_incoming_packet: (connection, reader, predicate, port, time)
LOG_MESSAGE, ASSERTION = 0x111ED0, 0x113450
# Where process_incoming_packet gives a datagram up: its header, its seq (the newest again, or an rseq not
# sent yet), its messages, a seq it has.
REFUSALS = {0x3F3C31: "header", 0x3F3C68: "seq", 0x3F3D30: "messages", 0x3F3DFC: "duplicate"}
# The game's data.
MESSAGE_TABLE = 0xA08414            # the match's message table: its vtable (0x2792DC)
STATS_SWITCH = 0x1F1D9EA            # the byte the statistics look at before they count (0x279282)
UNACKED_LIMIT_UNREAD = 0xAEFA48     # 1 until the limit of unacked messages was asked of the command line (0x3FC127)
JOINS_ASKED, JOINS = 0xA264E78, 0xA264E74   # join_net_messages: asked once (bit 0), and the answer (0x3FCA57)
SSE2_AVAILABLE = 0xA2B40C0          # the C library's: memcpy looks at it (0x4245A8)
# The connection (udp_match_client+8) and the client.
CONNECTION_STATE, CONNECTED = 0x154, 0
CLIENT_MESSAGE_FUNCTION, CLIENT_CONNECTION = 0x1220, 8
TIMEOUT_MS, IDLE_MS = 5000, 100     # the match's (0x27A0F6)
# A packet (0x278D00; match-link.md).
PACKET_SIZE, POOL_PACKETS = 0x2C0, 256
POOL_IN_USE = 0x30                  # the pool's count of packets out (0x279D87)
PACKET_LIFETIME, PACKET_RESEND, PACKET_PORT, PACKET_FLAGS, PACKET_BYTES, PACKET_USED = 0x88, 0x8C, 0x90, 0x98, 0x29C, 0x2A4
PACKET_JOINS = 0x40
# The match client's mask size, and the trace's: a roster of 20.
HOLDER_MASK_BYTES, MASK_BYTES = 0x23CE80, 3
FIRST_SENT, LAST_SENT, FIRST_RECEIVED, LAST_RECEIVED = 0xD8, 0xE1, 0xE3, 0xF6

OBJECTS, OBJECTS_SIZE = 0x46000000, 0x300000
TABLE, POOL, EMPTY, SEND_TABLE, SEND_FUNCTION = (OBJECTS + at for at in (0, 0x100, 0x200, 0x300, 0x320))
DATAGRAM, READER, PREDICATE, NO_ERROR, BUFFER = (OBJECTS + at for at in (0x400, 0x700, 0x710, 0x720, 0x740))
CLIENT, ARENA, STATS = OBJECTS + 0x1000, OBJECTS + 0x10000, OBJECTS + 0x40000
SEND_INVOKER = STUBS + 0x800
# The game's functions the check answers for in Python and this count lets run: they are the pool's.
RUN = ("packet destroy", "packet free")
HOST = ".".join(map(str, SERVER)).encode()
GAME_TIME = 1000                    # the game's clock at the trace's start, in milliseconds
CLOCK_MS = 5_000_000                # the stubbed QueryPerformanceCounter then, as the check's
MAX_DATAGRAM, MAX_TAIL = 508, 17
REGISTERS = {"eax": UC_X86_REG_EAX, "ecx": UC_X86_REG_ECX, "esi": UC_X86_REG_ESI}

OWN = "the game's own transport"

Queued = collections.namedtuple("Queued", "joins lifetime resend message")


class Count(collections.namedtuple("Count", "once repeats")):
    """Instructions executed, a `rep` instruction once, and the repetitions of `rep` instructions beside."""

    def __add__(self, other):
        return Count(self.once + other.once, self.repeats + other.repeats)

    def __sub__(self, other):
        return Count(self.once - other.once, self.repeats - other.repeats)


NONE = Count(0, 0)
# The two ways a count is read.
VIEWS = (("a rep instruction once", lambda count: count.once),
         ("with every repetition of a rep instruction", lambda count: count.once + count.repeats))


def read_trace(path, frames):
    """The connect's message, and each frame: its millisecond, the messages queued in it, the datagrams that came."""
    first, out = None, []
    for line in open(path):
        kind, _, rest = line.strip().partition(" ")
        if kind == "F":
            if len(out) == frames:
                break
            out.append((int(rest.split()[1]), [], []))
        elif kind == "Q":
            joins, lifetime, resend, message = rest.split()
            queued = Queued(joins == "1", int(lifetime), int(resend), bytes.fromhex(message))
            if out:
                out[-1][1].append(queued)
            else:
                assert first is None, "one message before the first frame: the connect's"
                first = queued
        elif kind == "D":
            out[-1][2].append(bytes.fromhex(rest))
    return first, out


def with_acks(datagram, sent, fresh, every):
    """A server datagram with its ACKs written for a client whose datagrams are `sent`, `fresh` of them since
    the last datagram it was given: `rseq` its last seq, the six before it received, and with `every` all the
    fresh ones too. Before that client's first datagram the recorded header stays."""
    if not sent:
        return datagram
    seq, ack0, end = datagram[0], datagram[2], len(datagram)
    if ack0 & 0x80:
        end -= 1
        while datagram[end] & 0x80:
            end -= 1
        multi = datagram[end] & 1
    else:
        multi = ack0 & 1
    messages = datagram[3:end]
    fresh = fresh - 1 if every else 0
    tail = 0 if fresh <= 6 else min(-(-(fresh - 6) // 7), MAX_TAIL, MAX_DATAGRAM - 3 - len(messages))
    # Every bit the field has room for: a datagram within its reach that it leaves out reads as taken back, and the
    # client then refuses the whole field (the game at 0x3FDB38; the link does as it does).
    depth = min(len(sent) - 1, 7 * tail + 6)
    bits = lambda first, count: sum(1 << (6 - i) for i in range(count) if first + i <= depth)
    if tail == 0:
        return bytes([seq, sent[-1][0], multi | bits(1, 6)]) + messages
    groups = [0x80 | bits(7 * i + 1, 7) for i in range(1, tail)] + [multi | bits(7 * tail + 1, 6)]
    return bytes([seq, sent[-1][0], 0x80 | bits(1, 7)]) + messages + bytes(reversed(groups))


class Machine(link.Game):
    """The built exe with a pool of the game's packets in it; every instruction of the image is counted."""

    def __init__(self, data):
        super().__init__(data)
        emu = self.emu
        emu.mem_map(OBJECTS, OBJECTS_SIZE)
        for address, name in ((SEND_INVOKER, "invoker send"), (LOG_MESSAGE, "log"), (ASSERTION, "assertion")):
            self.names[address] = name
            emu.hook_add(UC_HOOK_CODE, self.stub, begin=address, end=address)
        self.word(SEND_TABLE + 4, SEND_INVOKER)
        self.word(SEND_FUNCTION, SEND_TABLE)
        self.refused = collections.Counter()
        for address in REFUSALS:
            emu.hook_add(UC_HOOK_CODE, self.refuse, begin=address, end=address)
        sections = [(base.IMAGE_BASE + rva, max(vsize, rsize)) for _, rva, vsize, _, rsize, _ in base.Headers(data).sections(data)]
        self.instructions, self.repeats, self.last = 0, 0, None
        self.uncounted = frozenset(at for at, name in self.names.items() if name not in RUN) | frozenset(self.stops)
        emu.hook_add(UC_HOOK_CODE, self.tick, begin=min(start for start, _ in sections),
                     end=max(start + size for start, size in sections))
        self.delivered, self.logged = [], collections.Counter()
        self.datagrams = []             # every datagram this client sent
        self.fresh = 0                  # how many of them since the last datagram it was given
        self.completions = []           # the game's own: sends whose completion is to be called
        self.takes, self.taking = [], None
        # The message table the match client makes (0x2792CC), a pool as its constructor makes it, and
        # the engine client's pool is that one.
        self.word(SSE2_AVAILABLE, 1)
        self.word(TABLE, MESSAGE_TABLE)
        emu.mem_write(TABLE + 4, bytes([FIRST_RECEIVED, LAST_RECEIVED, FIRST_SENT, LAST_SENT, MASK_BYTES]))
        self.call(POOL_CONSTRUCT, (POOL, ARENA), eax=POOL_PACKETS * PACKET_SIZE, ecx=EMPTY)
        self.word(TRANSPORT, POOL)

    def tick(self, emu, address, size, _):
        """Every instruction of the image. One that comes again right after itself is a `rep` instruction
        at its next repetition (the hook sees each, and the instruction once more at its end)."""
        if address in self.uncounted:
            return
        if address == self.last:
            self.repeats += 1
        else:
            self.instructions, self.last = self.instructions + 1, address

    def count(self):
        return Count(self.instructions, self.repeats)

    def refuse(self, emu, address, size, _):
        self.refused[REFUSALS[address]] += 1

    def stub(self, emu, address, size, _):
        name = self.names[address]
        if name in RUN:
            return
        sp = emu.reg_read(UC_X86_REG_ESP)
        args = [self.read(sp + 4 * i) for i in range(1, 10)]
        if name == "invoker message":       # cdecl (buffer, id, reader &, ...): the id is a byte
            begin, cursor, length = (self.read(args[2] + 4 * i) for i in range(3))
            assert begin == cursor
            self.delivered.append((args[1] & 0xFF, bytes(emu.mem_read(begin, length))))
        elif name == "invoker send":        # cdecl (buffer, packet &, the completion's function &, the statistics' &)
            packet = args[1]
            used = self.read(packet + PACKET_USED)
            self.sent_datagram(bytes(emu.mem_read(self.read(packet + PACKET_BYTES), used)))
            port = struct.unpack("<H", emu.mem_read(packet + PACKET_PORT, 2))[0]
            self.completions.append((packet, used, port, self.bound(args[3]), self.bound(args[2])))
        elif name == "log":                 # cdecl (..., file, line, function, channel, level, format, ...)
            self.logged[self.text(args[8]).decode()] += 1
        elif name == "assertion":
            raise AssertionError("the game asserts: " + " / ".join(self.text(at).decode("latin-1") for at in args[4:8] if at > 0x10000))
        else:
            if name == "recvfrom":          # the link reads its socket: what it did since the last read was the datagram's
                if self.taking is not None:
                    self.takes.append(self.count() - self.taking)
                self.taking = self.count() if self.arriving else None
            elif name == "sendto":
                self.sent_datagram(bytes(emu.mem_read(args[1], args[2])))
            return super().stub(emu, address, size, _)
        emu.reg_write(UC_X86_REG_EAX, 0)
        emu.reg_write(UC_X86_REG_ESP, sp + 4)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def sent_datagram(self, datagram):
        self.datagrams.append(datagram)
        self.fresh += 1

    def bound(self, function):
        """A set boost function of the game's: its invoker and a copy of its functor."""
        table = self.read(function) & ~1
        assert table, "an empty function"
        return self.read(table + 4), bytes(self.emu.mem_read(function + 8, 0x18))

    def call(self, address, stack=(), **registers):
        """Calls a function of the game's with `stack` above its return address; EAX at its return."""
        self.stopped, sp = None, STACK + 0x80000
        self.word(sp, RETURN)
        for index, value in enumerate(stack):
            self.word(sp + 4 + 4 * index, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        for name, value in registers.items():
            self.emu.reg_write(REGISTERS[name], value)
        try:
            self.emu.emu_start(address, 0)
        except UcError as error:
            raise RuntimeError(f"at {self.emu.reg_read(UC_X86_REG_EIP):#x}: {error}") from error
        assert self.stopped == RETURN, hex(self.emu.reg_read(UC_X86_REG_EIP))
        return self.emu.reg_read(UC_X86_REG_EAX)

    def counted(self, work):
        before = self.count()
        work()
        return self.count() - before

    def packet(self, queued):
        """A packet of the pool's with the message in it, as new_packet and a writer leave it. Not counted."""
        at = self.call(PACKET_ALLOCATE, esi=POOL)
        assert at, "the pool has no packet left"
        self.call(PACKET_CONSTRUCT, eax=at)
        self.call(MESSAGE_CONSTRUCT, (TABLE, queued.message[0]), esi=at)
        row = self.read(at + PACKET_LIFETIME), struct.unpack("<H", self.emu.mem_read(at + PACKET_RESEND, 2))[0]
        assert row == (queued.lifetime, queued.resend), (queued, row)
        used = self.read(at + PACKET_USED)
        assert used == 4, "the datagram's header and the id"
        self.emu.mem_write(self.read(at + PACKET_BYTES) + used, queued.message[1:])
        self.word(at + PACKET_USED, used + len(queued.message) - 1)
        if not queued.joins:
            self.emu.mem_write(at + PACKET_FLAGS, bytes([self.emu.mem_read(at + PACKET_FLAGS, 1)[0] & ~PACKET_JOINS]))
        return at

    def given(self, datagrams, every):
        """The frame's datagrams as this client gets them: their ACKs are of its own datagrams."""
        out = []
        for datagram in datagrams:
            out.append(with_acks(datagram, self.datagrams, self.fresh, every))
            self.fresh = 0
        return out


class Cost:
    """A frame's instructions: each message queued, each datagram taken, the send, the hand-over."""

    def __init__(self):
        self.queued, self.taken, self.send, self.handed = [], [], NONE, NONE

    def whole(self):
        return sum(self.queued + self.taken, self.send + self.handed)


class Link(Machine):
    """The link, through its hooks."""

    def connect(self, first):
        self.environment = b"rust"
        self.emu.mem_write(SCRATCH, HOST + b"\0")
        self.function(SCRATCH + 0x200, "callers")
        self.emu.mem_write(HOLDER + HOLDER_MASK_BYTES, bytes([MASK_BYTES]))
        # As the game's match client connects: its own connect passes the site inside it, then calls the
        # engine client's connect (an exe from before that site runs the game's two instructions there).
        assert self.run(CONNECTING, esi=HOLDER)[0] == CONNECTING_ON
        at, _, popped = self.run(CONNECT, (TRANSPORT, SCRATCH, PORT, GAME_TIME, self.packet(first)), ecx=SCRATCH + 0x200)
        assert (at, popped) == (RETURN, 0x14), "the link did not take the connection"

    def hook(self, site, arguments=(), ecx=0, to=RETURN):
        assert self.run(site, arguments, ecx=ecx)[0] == to, hex(site)

    def frame(self, ms, queued, datagrams, every):
        cost = Cost()
        self.counter = (CLOCK_MS + ms) * TICKS_PER_MS
        for message in queued:
            packet = self.packet(message)
            cost.queued.append(self.counted(lambda: self.hook(ENQUEUE, (packet,), HOLDER)))
        self.arriving = [(SERVER, PORT, datagram) for datagram in self.given(datagrams, every)]
        self.takes = cost.taken
        flush = self.counted(lambda: self.hook(FLUSH, (GAME_TIME + ms,), HOLDER))
        assert not self.arriving and self.taking is None, "a frame's datagrams are read in its one send of the queue"
        cost.send = flush - sum(cost.taken, NONE)
        cost.handed = self.counted(lambda: self.hook(DISPATCH, to=DISPATCH_ON))
        return cost

    def close(self, ms, seq, every):
        """The server closes the connection at once (its 0xFD): the link's line of what it refused."""
        self.counter += TICKS_PER_MS
        self.arriving = [(SERVER, PORT, datagram) for datagram in self.given([bytes([seq, 0, 0, 0xFD])], every)]
        self.hook(FLUSH, (GAME_TIME + ms,), HOLDER)
        line = next(line for line in self.lines if b"match link: closed" in line).decode().strip()
        return line[line.index("refused"):]


class Own(Machine):
    """The game's own transport: the connection under the asio client."""

    connection = CLIENT + CLIENT_CONNECTION

    def connect(self, first):
        emu = self.emu
        self.call(STATS_CONSTRUCT, (TABLE, STATS_SWITCH, FIRST_SENT, FIRST_RECEIVED), eax=STATS)
        self.call(CONNECTION_CONSTRUCT, (POOL, TABLE, TIMEOUT_MS, IDLE_MS, STATS), esi=self.connection)
        self.function(CLIENT + CLIENT_MESSAGE_FUNCTION, "message")
        emu.mem_write(UNACKED_LIMIT_UNREAD, b"\0")
        emu.mem_write(JOINS_ASKED, bytes([emu.mem_read(JOINS_ASKED, 1)[0] | 1]))
        emu.mem_write(JOINS, b"\1")
        self.word(PREDICATE, CLIENT)
        self.call(CONNECTION_CONNECT, (self.connection, GAME_TIME, self.packet(first)))
        self.standing()

    def standing(self):
        state = self.read(self.connection + CONNECTION_STATE)
        assert state == CONNECTED, f"the game's own connection is in state {state}: {dict(self.logged)}"

    def receive(self, datagram, time):
        self.emu.mem_write(DATAGRAM, datagram)
        for index, value in enumerate((DATAGRAM, DATAGRAM, len(datagram))):
            self.word(READER + 4 * index, value)
        self.call(CONNECTION_RECEIVE, (self.connection, READER, PREDICATE, PORT, time))
        self.standing()

    def send(self, time):
        self.call(CONNECTION_SEND, (self.connection, time, SEND_FUNCTION))
        # As the asio client: the statistics' function with the datagram's port, and when the socket took
        # it the completion with no error and its size.
        for packet, used, port, statistics, completion in self.completions:
            self.emu.mem_write(BUFFER, statistics[1])
            self.call(statistics[0], (BUFFER, packet, port))
            self.emu.mem_write(BUFFER, completion[1])
            self.call(completion[0], (BUFFER, packet, NO_ERROR, used))
        self.completions = []
        self.standing()

    def frame(self, ms, queued, datagrams, every):
        cost, time = Cost(), GAME_TIME + ms
        for message in queued:
            packet = self.packet(message)
            cost.queued.append(self.counted(lambda: self.call(CONNECTION_ENQUEUE, eax=self.connection, esi=packet)))
            self.standing()
        for datagram in self.given(datagrams, every):
            cost.taken.append(self.counted(lambda: self.receive(datagram, time)))
        cost.send = self.counted(lambda: self.send(time))
        return cost


def spread(counts):
    """Mean, the value 99 % stay under, and the worst."""
    if not counts:
        return "       -         -         -"
    ordered = sorted(counts)
    return f"{sum(ordered) / len(ordered):>8,.0f}  {ordered[len(ordered) * 99 // 100]:>8,}  {ordered[-1]:>8,}"


def replay(data, path, every, frames):
    first, trace = read_trace(path, frames)
    own, rust = Own(data), Link(data)
    costs = {}
    for side in (own, rust):
        side.connect(first)
        costs[side] = [side.frame(ms, queued, datagrams, every) for ms, queued, datagrams in trace]
    came = sum(len(datagrams) for _, _, datagrams in trace)
    print(f"{os.path.basename(path)}: {len(trace)} frames, {came} datagrams of the server's, "
          f"{sum(len(queued) for _, queued, _ in trace)} messages queued; ACKs rewritten for each client "
          f"({'every datagram it sent' if every else 'its last seq and the six before'})")
    # The link hands on in its dispatch hook, once a frame; the game's own hands each message on inside
    # process_incoming_packet, up to the client's function.
    idle = [cost.handed for cost in costs[rust] if not cost.taken]
    rows = (("a frame", lambda cost: [cost.whole()]), ("a datagram taken", lambda cost: cost.taken),
            ("a message queued", lambda cost: cost.queued), ("a send of the queue", lambda cost: [cost.send]))
    for title, view in VIEWS:
        print(f"  {'instructions, ' + title:<58}{OWN:>28}    {'the link (Rust)':>28}")
        print(f"  {'':<58}{'mean       99 %     worst':>28}    {'mean       99 %     worst':>28}")
        for name, part in rows:
            print(f"  {name:<58}" + "    ".join(spread([view(count) for cost in costs[side] for count in part(cost)])
                                                for side in (own, rust)))
        print(f"  {'the hand-over, a frame':<58}{'in a datagram taken':>28}    {spread([view(cost.handed) for cost in costs[rust]])}")
        if came and idle:
            nothing = sum(map(view, idle)) / len(idle)
            taken = sum(view(count) for cost in costs[rust] for count in cost.taken)
            over = sum(view(cost.handed) - nothing for cost in costs[rust] if cost.taken)
            print(f"  {'a datagram taken and handed on':<58}{'the same':>28}    {(taken + over) / came:>8,.0f}"
                  f"   (a frame's hand-over above one nothing came in, {nothing:,.0f}, shared by its datagrams)")
    print(f"  datagrams sent: {len(own.datagrams)} and {len(rust.datagrams)}; packets of the pool still out: "
          f"{own.read(POOL + POOL_IN_USE)} and {rust.read(POOL + POOL_IN_USE)}")
    theirs, ours = collections.Counter(own.delivered), collections.Counter(rust.delivered)
    print(f"  messages handed to the game: {len(own.delivered)} and {len(rust.delivered)}, "
          + ("the same ones" if theirs == ours else "NOT the same"))
    for name, more in ((OWN + " alone", theirs - ours), ("the link alone", ours - theirs)):
        for (message, payload), times in sorted(more.items())[:8]:
            print(f"    {name}: {times} x {message:02X} {payload[:16].hex()}{'...' if len(payload) > 16 else ''} ({len(payload)} bytes)")
    print(f"  {OWN} refused: {dict(own.refused) or 'no datagram'}; its log: {dict(own.logged) or 'nothing'}")
    newest = [datagram[0] for _, _, datagrams in trace for datagram in datagrams][-1]
    print(f"  the link, at its close: {rust.close(trace[-1][0] + 17, newest + 1 & 0xFF, every)}")
    return theirs == ours


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("exe", help="the built exe (patch 612 in it)")
    parser.add_argument("traces", nargs="+", help="link_bench --trace files")
    parser.add_argument("--acks", choices=("all", "six"), default="all")
    parser.add_argument("--frames", type=int, default=-1, help="only the first N frames")
    args = parser.parse_args()
    data = open(args.exe, "rb").read()
    same = [replay(data, path, args.acks == "all", args.frames) for path in args.traces]
    assert all(same), "the two sides handed different messages to the game"


if __name__ == "__main__":
    main()
