#!/usr/bin/env python3
"""Patch 612, what the match link costs against the game's own transport: instructions, under Unicorn.

The same recorded traffic (`link_bench --trace`: `Q` a message the game queues, `F` a frame, `D` a datagram
of the server's) goes through three machines, each with its own memory:

- the link, in the built exe: the hooks of patch 612 on the made-up match client of check_match_link_026g.py,
  ws2_32 a stub. A frame is the `match_link.enqueue` hook for each message queued, then the
  `match_link.dispatch` hook (the socket is read, the datagrams are taken, what came is handed to the game's
  functions), then the `match_link.flush` hook (the queue is sent). What a hook does between two reads of
  the socket is the datagram's that the first read brought; the rest of the dispatch hook is the hand-over;
- the game's own transport whole, in the original exe (`--original`, or SRP_026G_EXE), from the same entries
  the link's hooks sit at down to the socket's functions and back up to the game's handler. The engine's
  network world, the engine's match client inside the game's, its asio client (with its connection) and the
  asio service are made by the game's own constructors and driven as the game drives them:
  `survarium::match_client::enqueue` (0x27A2A0) and `send_queued_packets` (0x27A2C0) on the logic thread,
  each of which makes an order and posts it; `network_world::tick` (0x110B80), a turn of the network thread:
  the orders are run (an enqueue order copies the message into the asio client's own packet and queues it
  on the connection; the send's order sends the queue, each datagram through asio to WSASendTo), then the
  completion port is polled (a datagram that came: asio's completion, `handle_receive`, the connection, a
  response posted for each message, the next receive asked; a datagram that went: its completion);
  `network_world::dispatch_callbacks` (0x110E10) on the logic thread: the orders that came back end (the
  game's packet goes back to its pool there), the responses run up to the game's handler. A frame is: the
  messages queued, a turn of the network thread, the send of the queue, a second turn, the hand-over. One
  thread runs it all here. A game's network thread makes a turn about each millisecond, with work or without:
  the table says what an empty turn is, and a frame has two;
- its connection alone, in the built exe: `vostok::network_core::udp_match_connection`, the protocol machine
  under the asio client, built by its own constructor and called as `udp_match_client` calls it: `enqueue`
  (0x3FCF00), `process_incoming_packet` (0x3F3BB0) a datagram, `send_queued_packets` (0x3FBF70) a frame.
  It is cut below at the client's send function (a stub takes the datagram; the statistics' function and
  `handle_send` the connection gives along are called after the flush and counted) and above at the client's
  message function (a stub takes the message).

Counted: every instruction executed in the exe's image (the arena's Rust, its hook entries, the game's own
code) from a call's entry to its return, in two ways: a `rep` instruction once (as a processor's counter of
instructions has it), and with each of its repetitions (as Unicorn's hook and a single-stepped run have it:
a `rep stos` over 512 bytes is 513). What a copy or a fill costs lies between the two. The C library's
mark of SSE2 is set, as its start-up (not run here) sets it on any processor the game runs on: the game's
memcpy then takes its vector loop for 256 bytes and more, and `rep movsd` below that.

Not counted, on any side: the imports, which are stubs (the table's last lines say how many are called a
frame). For the link that is the socket and the clock. For the game's own whole: WSASendTo, WSARecvFrom and
the completion port (a datagram sent completes at the next poll; one that arrived completes the receive
that waits), the critical sections of its allocators and of asio, the thread's slots, the interlocked
operations, the clock. Not counted either: the game's functions a message is handed to (stubs), and how a
packet of the game's is made (the pool's own code gives it, the message is written as `construct_packet`
and a writer leave it). Every side takes its packets from a pool of 256 of the game's own code, and the
code that frees them runs and is counted.

What is made for the game's own whole that its code does not make here: the engine's network allocator and
the logic thread's are doug_lea_allocators as the constructor leaves them over 8 MiB each (the network's
is one in the game, 0x136EC; the logic's own class was not read); the C runtime's allocator is made by the
game's own code (0xF7780) and its atexit is a stub; qwave.dll is not found, so there is no QoS; the game's
timer the engine client reads the time by is the trace's; FS is the thread's block with the image's
thread-local one. Everything runs as one thread.

In both machines of the game's own transport the logger is a stub (the lines are shown), the statistics
are off as the image has them (their switch, a console variable's byte at 0x1F1D9EA, is 0: each
`register_*` returns at once), and `join_net_messages` is set (live games join).

The recorded datagrams ack what another run of the game sent, so each one's ACK fields are written anew
for the client it is given to, the same way for all: the tail ACK bytes go, `rseq` is the last seq that
client sent, and the bits say "received" for the datagrams before it, as many as the field has room for
and were sent:
- `--acks all` (the default): the six before it, and in tail bytes every datagram that client sent since
  the last one it was given, as a server that lost nothing acks;
- `--acks six`: the six before it alone (`ack0 = 7Eh | multi`). Of a burst (a world's 128 chunks) seven are
  acked then, and each client sends the rest again every 500 ms: the table is of that.

The idle frame is after the trace: the server acks all there is, and the second frame after that, with
nothing queued and nothing arriving, is the one shown.

Under the table: that nothing was dropped. The messages each side handed to the game (the same ones, or
the run fails), the datagrams the game's own transport gave up and its log's lines, and the link's own
line of what it refused (the server's 0xFD closes it after the last frame, not counted).

    python3 count_match_link_026g.py <the built exe> <trace>... [--original <exe>] [--acks six|all] [--frames N]
"""
import argparse
import collections
import os
import struct

from unicorn import UC_HOOK_CODE, UcError
from unicorn.x86_const import (UC_X86_REG_DS, UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_ES,
                               UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_FS, UC_X86_REG_GDTR, UC_X86_REG_SS)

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
REGISTERS = {"eax": UC_X86_REG_EAX, "ecx": UC_X86_REG_ECX, "esi": UC_X86_REG_ESI, "edi": UC_X86_REG_EDI}

WHOLE, OWN = "the game's own, whole", "its connection alone"

# The game's own transport whole, in the original exe: what the engine and the game's match client make.
WORLD = 0xA91BD0                    # the network world's place in the image (0x19B53)
WORLD_CONSTRUCT, WORLD_INITIALIZE = 0x110620, 0x110970      # EDI this, (engine, the logic's allocator); ECX this
WORLD_TICK, WORLD_DISPATCH = 0x110B80, 0x110E10             # ECX this, (single-threaded); ECX this
ENGINE_CLIENT_CONSTRUCT = 0x378A40  # vostok::network::match_client, as the game's match client makes it (0x27A104..0x27A147)
ENGINE_CLIENT_CONNECT = 0x379090    # ECX the caller's function, (this, host, port, time, the first message's packet)
ENGINE_CLIENT_NEW_PACKET = 0x37A0E0 # EAX this, (id)
MATCH_CLIENT_ENQUEUE, MATCH_CLIENT_SEND = 0x27A2A0, 0x27A2C0    # survarium::match_client: ECX this, (packet); ECX this, (time)
ALLOCATOR_TABLE, ALLOCATOR_NO_THREAD, ALLOCATOR_INITIALIZE = 0x9E68DC, 0x9E6790, 0xE4F40    # doug_lea_allocator (0x10A920)
NETWORK_ALLOCATOR_PLACE = 0x1F1D8BC # where the engine keeps its network allocator (0x19B2D)
RUNTIME_ALLOCATOR_CREATE = 0xF7780  # the C runtime's allocator, made at malloc's first call (0xF7644)
ATEXIT = 0x421D91
HOLDER_TABLE = HOLDER + 0x23CE78    # the match's message table in the game's match client (0x27A138)
BANDWIDTH = 0x80 << 10              # match_bandwidth_in_kbits as it is without the key, times 1024 (0x27A0B5)
# The tops of the loops a turn is made of: the network thread's orders (0x110D40) and the responses that came
# back to it (0x110F40), its polls of the completion port (0x110BF2); the logic thread's responses (0x110D90)
# and the orders that came back to it (0x111090). And where each has taken one: the register it is in.
TOPS = (0x110D40, 0x110F40, 0x110BF2, 0x110D90, 0x111090)
TAKEN = {0x110D4D: ("order", UC_X86_REG_ECX), 0x110F4D: ("response end", UC_X86_REG_ESI),
         0x110D9A: ("response", UC_X86_REG_ECX), 0x11109D: ("order end", UC_X86_REG_ESI)}
# An order's or a response's kind by its table (0x3796D6, 0x379802; a message in a packet 0x379A7F, a relay
# within the response 0x379E66).
KINDS = {0xA21E38: "enqueue", 0xA21E50: "send", 0xA21E5C: "message", 0xA21E68: "message"}
# What a turn of a loop went for: a part of a frame's cost.
PARTS = {("order", "enqueue"): "run", ("order end", "enqueue"): "end", ("order", "send"): "send run",
         ("order end", "send"): "send end", "taken": "taken", "sent": "sent",
         ("response", "message"): "handed", ("response end", "message"): "ended"}
IMPORTED, TEB, ARENAS, ARENA_SIZE = 0x47000000, 0x7FFD0000, 0x48000000, 0x800000
NETWORK_ALLOCATOR, LOGIC_ALLOCATOR, GAME_TIMER = OBJECTS + 0x2000, OBJECTS + 0x2100, OBJECTS + 0x2200
PORT_HANDLE, AF_INET, WSAEINVAL, WAIT_TIMEOUT, WSA_IO_PENDING = 0x5000, 2, 10022, 258, 997
WINSOCK_ORDINALS = {2: "bind", 3: "closesocket", 6: "getsockname", 8: "htonl", 9: "htons", 10: "ioctlsocket", 14: "ntohl",
                    15: "ntohs", 21: "setsockopt", 111: "WSAGetLastError", 112: "WSASetLastError", 115: "WSAStartup"}
# The imports the game's own transport calls, each with its count of arguments (stdcall).
ANSWERED = {"InterlockedIncrement": 1, "InterlockedDecrement": 1, "InterlockedExchange": 2, "InterlockedExchangeAdd": 2,
            "InterlockedCompareExchange": 3, "InitializeCriticalSectionAndSpinCount": 2, "EnterCriticalSection": 1,
            "LeaveCriticalSection": 1, "TlsGetValue": 1, "TlsSetValue": 2, "CreateIoCompletionPort": 4,
            "GetQueuedCompletionStatus": 5, "SetLastError": 1, "GetSystemInfo": 1, "WSAStartup": 2, "WSASocketA": 6, "bind": 3,
            "setsockopt": 5, "getsockname": 3, "htons": 1, "ntohs": 1, "htonl": 1, "ntohl": 1, "WSASetLastError": 1,
            "WSAGetLastError": 0, "WSAStringToAddressA": 5, "WSAAddressToStringA": 5, "WSARecvFrom": 9, "WSASendTo": 9}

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
        self.delivered, self.logged, self.imports_called = [], collections.Counter(), collections.Counter()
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
        if STUBS <= address < SEND_INVOKER and "invoker" not in name:
            self.imports_called[name] += 1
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
        return self.written(at, queued)

    def written(self, at, queued):
        """The message's payload written into its packet, which holds its id and its row of the table."""
        row = self.read(at + PACKET_LIFETIME), struct.unpack("<H", self.emu.mem_read(at + PACKET_RESEND, 2))[0]
        assert row == (queued.lifetime, queued.resend), (queued, row)
        used = self.read(at + PACKET_USED)
        assert used == 4, "the datagram's header and the id"
        self.emu.mem_write(self.read(at + PACKET_BYTES) + used, queued.message[1:])
        self.word(at + PACKET_USED, used + len(queued.message) - 1)
        if not queued.joins:
            self.emu.mem_write(at + PACKET_FLAGS, bytes([self.emu.mem_read(at + PACKET_FLAGS, 1)[0] & ~PACKET_JOINS]))
        return at

    def asked(self):
        """What the game's own transport asks of the command line, answered: the limit of unacked messages
        stays 256, and messages are joined."""
        self.emu.mem_write(UNACKED_LIMIT_UNREAD, b"\0")
        self.emu.mem_write(JOINS_ASKED, bytes([self.emu.mem_read(JOINS_ASKED, 1)[0] | 1]))
        self.emu.mem_write(JOINS, b"\1")

    def given(self, datagrams, every):
        """The frame's datagrams as this client gets them: their ACKs are of its own datagrams."""
        out = []
        for datagram in datagrams:
            out.append(with_acks(datagram, self.datagrams, self.fresh, every))
            self.fresh = 0
        return out


class Cost:
    """A frame's instructions by what they went for: each part a list of counts, and the frame's whole."""

    def __init__(self):
        self.parts, self.whole = collections.defaultdict(list), NONE

    def __getitem__(self, part):
        return self.parts[part]

    def sum(self, *parts):
        return sum((count for part in parts for count in self.parts[part]), NONE)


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
            cost["queued"].append(self.counted(lambda: self.hook(ENQUEUE, (packet,), HOLDER)))
        self.arriving = [(SERVER, PORT, datagram) for datagram in self.given(datagrams, every)]
        # The turn's hand-over, in which the socket is read, then the send of the queue. What a hook did
        # between two reads of the socket was for the datagram the first brought (an exe whose send of the
        # queue reads too is counted the same way).
        for part, site, arguments, ecx, to in (("handed", DISPATCH, (), 0, DISPATCH_ON),
                                               ("send", FLUSH, (GAME_TIME + ms,), HOLDER, RETURN)):
            self.takes = []
            whole = self.counted(lambda: self.hook(site, arguments, ecx, to))
            assert self.taking is None, "a hook reads the socket until nothing is there"
            cost["taken"].extend(self.takes)
            cost[part].append(whole - sum(self.takes, NONE))
        assert not self.arriving, "a frame's datagrams are read in its hand-over"
        cost.whole = cost.sum("queued", "taken", "handed", "send")
        return cost

    def close(self, ms, seq, every):
        """The server closes the connection at once (its 0xFD): the link's line of what it refused."""
        self.counter = (CLOCK_MS + ms) * TICKS_PER_MS
        self.arriving = [(SERVER, PORT, datagram) for datagram in self.given([bytes([seq, 0, 0, 0xFD])], every)]
        self.hook(DISPATCH, to=DISPATCH_ON)
        self.hook(FLUSH, (GAME_TIME + ms,), HOLDER)
        line = next(line for line in self.lines if b"match link: closed" in line).decode().strip()
        return line[line.index("refused"):]


class Own(Machine):
    """The game's own transport's connection alone, under the asio client."""

    connection = CLIENT + CLIENT_CONNECTION

    def connect(self, first):
        emu = self.emu
        self.call(STATS_CONSTRUCT, (TABLE, STATS_SWITCH, FIRST_SENT, FIRST_RECEIVED), eax=STATS)
        self.call(CONNECTION_CONSTRUCT, (POOL, TABLE, TIMEOUT_MS, IDLE_MS, STATS), esi=self.connection)
        self.function(CLIENT + CLIENT_MESSAGE_FUNCTION, "message")
        self.asked()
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
            cost["queued"].append(self.counted(lambda: self.call(CONNECTION_ENQUEUE, eax=self.connection, esi=packet)))
            self.standing()
        for datagram in self.given(datagrams, every):
            cost["taken"].append(self.counted(lambda: self.receive(datagram, time)))
        cost["send"].append(self.counted(lambda: self.send(time)))
        cost.whole = cost.sum("queued", "taken", "send")
        return cost


def imports(data):
    """{slot: name} of the exe's imports, those it loads at their first call too; a winsock ordinal by its name."""
    headers = base.Headers(data)
    sections = headers.sections(data)

    def offset(va):
        return next(va - base.IMAGE_BASE - rva + raw for _, rva, vsize, raw, rsize, _ in sections
                    if rva <= va - base.IMAGE_BASE < rva + max(vsize, rsize))
    text = lambda va: data[offset(va):data.index(b"\0", offset(va))].decode()
    out = {}

    def module(names, slots, dll, fix):
        index = 0
        while thunk := struct.unpack_from("<I", data, offset(names + 4 * index))[0]:
            if thunk & 0x80000000:
                name = WINSOCK_ORDINALS.get(thunk & 0xFFFF, f"#{thunk & 0xFFFF}") if dll.lower() == "ws2_32.dll" else f"#{thunk & 0xFFFF}"
            else:
                name = text(fix(thunk) + 2)
            out[slots + 4 * index] = name
            index += 1
    image = lambda rva: base.IMAGE_BASE + rva
    at = image(struct.unpack_from("<I", data, headers.optional + 96 + 8)[0])
    while (entry := struct.unpack_from("<5I", data, offset(at)))[3]:
        module(image(entry[0] or entry[4]), image(entry[4]), text(image(entry[3])), image)
        at += 20
    at = image(struct.unpack_from("<I", data, headers.optional + 96 + 8 * 13)[0])
    while (entry := struct.unpack_from("<8I", data, offset(at)))[1]:
        fix = image if entry[0] & 1 else (lambda va: va)
        module(fix(entry[4]), fix(entry[3]), text(fix(entry[1])), fix)
        at += 32
    return out


class Whole(Machine):
    """The game's own transport whole, in the original exe: the network world, the engine's match client in
    the game's, its asio client and its connection, each made by its own constructor; called as the game
    calls them, from the game's match client's methods down to the socket's functions (stubs) and from the
    socket's completions up to the game's handler (a stub)."""

    def __init__(self, data):
        super().__init__(data)
        emu = self.emu
        for at, size in ((IMPORTED, 0x4000), (TEB, 0x3000), (ARENAS, 2 * ARENA_SIZE)):
            emu.mem_map(at, size)
        # Every import has a place of its own; the check's few keep theirs.
        self.imported = {}
        for index, (slot, name) in enumerate(sorted(imports(data).items())):
            if slot not in link.IMPORTS:
                self.imported[IMPORTED + 8 * index] = name
                self.word(slot, IMPORTED + 8 * index)
        emu.hook_add(UC_HOOK_CODE, self.answer, begin=IMPORTED, end=IMPORTED + 0x3FFF)
        emu.hook_add(UC_HOOK_CODE, self.registered, begin=ATEXIT, end=ATEXIT)
        # Here all of it is the game's own: nothing stops where the link's hooks let the game's code go on,
        # and the game's own copy of a function runs.
        self.uncounted = (self.uncounted - frozenset(self.stops) - {link.ASSIGN}) | {RETURN, ATEXIT}
        # The thread's block: no exception frame, and the image's thread-local block (the clock's ticks a
        # second at its +8, 0x110C15), FS a data segment of a made-up descriptor table.
        self.word(TEB, 0xFFFFFFFF)
        self.word(TEB + 0x18, TEB)
        self.word(TEB + 0x2C, TEB + 0x1000)
        self.word(TEB + 0x1000, TEB + 0x1800)
        emu.mem_write(TEB + 0x1808, struct.pack("<Q", 1000 * TICKS_PER_MS))
        emu.mem_write(TEB + 0x2000, bytes(8) + struct.pack("<HHBBBB", 0xFFFF, TEB & 0xFFFF, TEB >> 16 & 0xFF, 0x93, 0xCF, TEB >> 24)
                      + struct.pack("<HHBBBB", 0xFFFF, 0, 0, 0x93, 0xCF, 0))
        emu.reg_write(UC_X86_REG_GDTR, (0, TEB + 0x2000, 23, 0))
        emu.reg_write(UC_X86_REG_FS, 1 << 3)
        for segment in (UC_X86_REG_SS, UC_X86_REG_DS, UC_X86_REG_ES):
            emu.reg_write(segment, 2 << 3)
        self.slots = {}                     # thread-local storage, by index
        self.port = collections.deque()     # the completion port: (bytes, overlapped, what completed)
        self.waiting = None                 # the receive the socket has not answered: (buffer, from, its size's place, overlapped)
        self.kinds = collections.Counter()  # the orders and responses run and ended, by kind
        self.spans, self.opened, self.tag = [], NONE, None
        for address in TOPS:
            emu.hook_add(UC_HOOK_CODE, self.top, begin=address, end=address)
        for address in TAKEN:
            emu.hook_add(UC_HOOK_CODE, self.taken, begin=address, end=address)
        # The engine's network allocator and the logic's one, each a doug_lea_allocator as its constructor
        # leaves it (0x10A920) over an arena; the C runtime's, as malloc makes it at its first call.
        for index, at in enumerate((NETWORK_ALLOCATOR, LOGIC_ALLOCATOR)):
            self.word(at, ALLOCATOR_TABLE)
            self.word(at + 0x18, ALLOCATOR_NO_THREAD)
            self.word(at + 0x24, self.thread)
            emu.mem_write(at + 0x28, b"\1")
            self.call(ALLOCATOR_INITIALIZE, (ARENAS + index * ARENA_SIZE, ARENA_SIZE, 0), ecx=at)
        self.word(NETWORK_ALLOCATOR_PLACE, NETWORK_ALLOCATOR)
        self.call(RUNTIME_ALLOCATOR_CREATE, (0,))
        # The network world (its asio service in it), then the engine's match client in the game's, which
        # posts the orders that make its asio client: a turn of the network thread runs them.
        self.call(WORLD_CONSTRUCT, (0, LOGIC_ALLOCATOR), edi=WORLD)
        self.call(WORLD_INITIALIZE, ecx=WORLD)
        self.word(HOLDER_TABLE, MESSAGE_TABLE)
        emu.mem_write(HOLDER_TABLE + 4, bytes([FIRST_RECEIVED, LAST_RECEIVED, FIRST_SENT, LAST_SENT, MASK_BYTES]))
        # The game's timer the engine client is given (a base, a start of the counter, a scale: 0x1B7B0): the
        # game's time by it is the trace's. The network thread asks it after each message (send_heart_beat).
        emu.mem_write(GAME_TIMER, struct.pack("<QQf", GAME_TIME * TICKS_PER_MS, CLOCK_MS * TICKS_PER_MS, 1.0))
        self.call(ENGINE_CLIENT_CONSTRUCT, (TRANSPORT, WORLD, HOLDER_TABLE, 0, GAME_TIMER, FIRST_RECEIVED, TIMEOUT_MS, IDLE_MS,
                                            BANDWIDTH, 0, EMPTY, STATS_SWITCH, FIRST_SENT, FIRST_RECEIVED))
        self.turn()

    def stop(self, emu, address, size, _):
        if address == RETURN:
            super().stop(emu, address, size, _)

    def function(self, at, name):
        """A set boost function whose functor is copied as bytes (bit 0 of its table's address): the game's
        own code copies the ones it is given."""
        self.word(at, self.invokers[name] | 1)

    def registered(self, emu, address, size, _):
        """The C runtime's atexit (cdecl): its table is the start-up's, which is not run."""
        self.leave(emu, 0, 0)

    def leave(self, emu, result, popped):
        sp = emu.reg_read(UC_X86_REG_ESP)
        emu.reg_write(UC_X86_REG_EAX, result & 0xFFFFFFFF)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + 4 * popped)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def stub(self, emu, address, size, _):
        name = self.names[address]
        if name == "assign":
            return
        if name == "LoadLibraryA":          # qwave.dll, for the QoS controller: not there, so no QoS
            return self.leave(emu, 0, 1)
        super().stub(emu, address, size, _)

    def answer(self, emu, address, size, _):
        """An import, answered as Windows does (stdcall)."""
        name = self.imported[address]
        sp = emu.reg_read(UC_X86_REG_ESP)
        a = [self.read(sp + 4 * i) for i in range(1, 10)]
        assert name in ANSWERED, f"an import nobody answers for: {name}, called from {self.read(sp):#x}"
        self.imports_called[name] += 1
        result = 0
        if name in ("InterlockedIncrement", "InterlockedDecrement"):
            result = self.read(a[0]) + (1 if name == "InterlockedIncrement" else -1)
            self.word(a[0], result)
        elif name in ("InterlockedExchange", "InterlockedExchangeAdd"):
            result = self.read(a[0])
            self.word(a[0], a[1] if name == "InterlockedExchange" else result + a[1])
        elif name == "InterlockedCompareExchange":
            result = self.read(a[0])
            if result == a[2]:
                self.word(a[0], a[1])
        elif name in ("InitializeCriticalSectionAndSpinCount", "TlsSetValue"):
            if name == "TlsSetValue":
                self.slots[a[0]] = a[1]
            result = 1
        elif name == "TlsGetValue":
            result = self.slots.get(a[0], 0)
        elif name in ("CreateIoCompletionPort", "WSASocketA"):
            result = PORT_HANDLE if name == "CreateIoCompletionPort" else link.SOCKET
        elif name == "GetSystemInfo":       # the page's size and the allocation's granularity
            emu.mem_write(a[0], struct.pack("<9I", 0, 0x1000, 0x10000, 0x7FFEFFFF, 1, 1, 586, 0x10000, 0))
        elif name in ("SetLastError", "WSASetLastError"):
            self.error = a[0]
        elif name == "WSAGetLastError":
            result = self.error
        elif name in ("htons", "ntohs"):
            result = (a[0] & 0xFF) << 8 | a[0] >> 8 & 0xFF
        elif name in ("htonl", "ntohl"):
            result = struct.unpack(">I", struct.pack("<I", a[0]))[0]
        elif name == "WSAStringToAddressA":     # (text, family, protocol, address, its size): the numbers of an IPv4 host
            if a[1] == AF_INET:
                emu.mem_write(a[3], struct.pack("<HH", AF_INET, 0) + bytes(map(int, self.text(a[0]).split(b"."))) + bytes(8))
                self.word(a[4], 16)
            else:
                result, self.error = 0xFFFFFFFF, WSAEINVAL
        elif name == "WSAAddressToStringA":     # for a line of the log
            emu.mem_write(a[3], HOST + b"\0")
            self.word(a[4], len(HOST) + 1)
        elif name == "GetQueuedCompletionStatus":   # (port, bytes, key, overlapped, wait)
            if self.port:
                got, overlapped, what = self.port.popleft()
                for place, value in zip(a[1:4], (got, 0, overlapped)):
                    self.word(place, value)
                self.tag, result = what, 1
            else:
                self.word(a[3], 0)
                self.error = WAIT_TIMEOUT
        elif name == "WSASendTo":               # (socket, buffers, count, sent, flags, to, its size, overlapped, routine)
            buffers = [(self.read(a[1] + 8 * index + 4), self.read(a[1] + 8 * index)) for index in range(a[2])]
            datagram = b"".join(bytes(emu.mem_read(at, size)) for at, size in buffers)
            self.sent_datagram(datagram)
            self.word(a[3], len(datagram))
            self.port.append((len(datagram), a[7], "sent"))
        elif name == "WSARecvFrom":             # (socket, buffers, count, got, flags, from, its size, overlapped, routine)
            assert a[2] == 1 and self.waiting is None
            self.waiting = self.read(a[1] + 4), a[5], a[6], a[7]
            if self.arriving:
                self.arrive()
            else:
                result, self.error = 0xFFFFFFFF, WSA_IO_PENDING
        self.leave(emu, result, ANSWERED[name])

    def arrive(self):
        """The socket answers the receive that waits with the next datagram: its completion is at the port."""
        _, _, datagram = self.arriving.pop(0)
        buffer, sender, size, overlapped = self.waiting
        self.emu.mem_write(buffer, datagram)
        self.emu.mem_write(sender, struct.pack("<H", AF_INET) + struct.pack(">H", PORT) + bytes(SERVER) + bytes(8))
        self.word(size, 16)
        self.port.append((len(datagram), overlapped, "taken"))
        self.waiting = None

    def top(self, emu, address, size, _):
        """A loop's top (the orders, the responses, what came back of each, the port's completions): what the
        last turn of the loop did is over."""
        if self.tag is not None:
            self.spans.append((self.tag, self.count() - self.opened))
        self.opened, self.tag = self.count(), None

    def taken(self, emu, address, size, _):
        """A loop has taken an order or a response: its turn is that one's, known by its table."""
        what, register = TAKEN[address]
        table = self.read(emu.reg_read(register))
        self.tag = what, KINDS.get(table, f"{table:#x}")
        self.kinds[self.tag] += 1

    def spanned(self, address, stack=(), **registers):
        """A call's instructions, and those of each turn of its loops: [(what, count)]."""
        self.spans, self.tag = [], None
        whole = self.counted(lambda: self.call(address, stack, **registers))
        self.top(None, None, None, None)
        return whole, self.spans

    def turn(self):
        """A turn of the network thread: the responses the logic thread gave back, its orders, then the
        socket's completions as long as the port has one."""
        return self.spanned(WORLD_TICK, (0,), ecx=WORLD)

    def packet(self, queued):
        """A packet with the message in it, as the engine client's new_packet and a writer leave it."""
        at = self.call(ENGINE_CLIENT_NEW_PACKET, (queued.message[0],), eax=TRANSPORT)
        assert at, "the pool has no packet left"
        return self.written(at, queued)

    def connect(self, first):
        self.asked()
        self.function(TRANSPORT + 0x28, "message")
        self.function(TRANSPORT + 0x68, "disconnect")
        self.function(SCRATCH + 0x200, "callers")
        self.emu.mem_write(SCRATCH, HOST + b"\0")
        self.call(ENGINE_CLIENT_CONNECT, (TRANSPORT, SCRATCH, PORT, GAME_TIME, self.packet(first)), ecx=SCRATCH + 0x200)
        self.turn()
        assert self.waiting, "the asio client asked the socket for a datagram"

    def frame(self, ms, queued, datagrams, every):
        cost, time = Cost(), GAME_TIME + ms
        self.counter = (CLOCK_MS + ms) * TICKS_PER_MS
        # The logic thread queues the frame's messages: each call makes an order and posts it.
        for message in queued:
            packet = self.packet(message)
            cost["call"].append(self.counted(lambda: self.call(MATCH_CLIENT_ENQUEUE, (packet,), ecx=HOLDER)))
        # The frame's datagrams are at the socket; a turn of the network thread runs the orders and takes them.
        self.arriving = [(SERVER, PORT, datagram) for datagram in self.given(datagrams, every)]
        if self.arriving:
            self.arrive()
        first, spans = self.turn()
        # The logic thread sends its queue: an order again, run by the next turn of the network thread.
        cost["send call"].append(self.counted(lambda: self.call(MATCH_CLIENT_SEND, (time,), ecx=HOLDER)))
        second, more = self.turn()
        # The logic thread's hand-over: the orders that came back end, the responses run to the game's handler.
        handed, last = self.spanned(WORLD_DISPATCH, ecx=WORLD)
        assert not self.arriving and not self.port, "a frame's datagrams are taken in its turns"
        for what, count in spans + more + last:
            cost[PARTS.get(what, "other")].append(count)
            assert what in PARTS or what[0] in ("order", "order end", "response", "response end"), what
        cost["turns"].extend((first, second))
        cost["dispatch"].append(handed)
        cost.whole = cost.sum("call", "send call", "turns", "dispatch")
        return cost


def spread(counts):
    """Mean, the value 99 % stay under, and the worst."""
    if not counts:
        return f"{'-':>8}  {'':>8}  {'':>8}"
    ordered = sorted(counts)
    return f"{sum(ordered) / len(ordered):>8,.0f}  {ordered[len(ordered) * 99 // 100]:>8,}  {ordered[-1]:>8,}"


def one(count):
    """A single count, where a mean stands."""
    return f"{count:>8,.0f}  {'':>8}  {'':>8}"


def replay(original, built, path, every, frames):
    first, trace = read_trace(path, frames)
    whole, own, rust = sides = Whole(original), Own(built), Link(built)
    costs, idle = {}, {}
    after = [trace[-1][0] + 17 * turn for turn in range(1, 5)]
    newest = [datagram[0] for _, _, datagrams in trace for datagram in datagrams][-1]
    for side in sides:
        side.connect(first)
        costs[side] = [side.frame(ms, queued, datagrams, every) for ms, queued, datagrams in trace]
        # After the trace the server acks all there is (a keep-alive, 0xFC), and two frames follow with nothing
        # queued and nothing arriving: the second is the idle one.
        side.frame(after[0], [], [bytes([newest + 1 & 0xFF, 0, 0, 0xFC])], True)
        idle[side] = [side.frame(ms, [], [], every) for ms in after[1:3]][-1]
    came = sum(len(datagrams) for _, _, datagrams in trace)
    print(f"{os.path.basename(path)}: {len(trace)} frames, {came} datagrams of the server's, "
          f"{sum(len(queued) for _, queued, _ in trace)} messages queued; ACKs rewritten for each client "
          f"({'every datagram it sent' if every else 'its last seq and the six before'})")
    every_part = lambda side, *parts: [count for cost in costs[side] for part in parts for count in cost[part]]
    a_frame = lambda side, *parts: [cost.sum(*parts) for cost in costs[side]]
    # A message's three parts in the game's own: its call, its order's run, its order's end. Orders run and
    # end in the order they were posted; an order ends when the next one was run, so the last may not have.
    queued = [sum(three, NONE) for three in zip(*(every_part(whole, part) for part in ("call", "run", "end")))]
    assert len(every_part(whole, "call")) == len(every_part(whole, "run")) <= len(queued) + 1
    rows = (
        ("a frame", [cost.whole for cost in costs[whole]], [cost.whole for cost in costs[own]], [cost.whole for cost in costs[rust]]),
        ("a frame with nothing queued, nothing arriving", idle[whole].whole, idle[own].whole, idle[rust].whole),
        ("  less the first turn of the network thread, an empty one", idle[whole].whole - idle[whole]["turns"][0], None, None),
        ("a message queued", queued, every_part(own, "queued"), every_part(rust, "queued")),
        ("  the game's call: an order made and posted", every_part(whole, "call"), None, None),
        ("  the order's run, on the network thread", every_part(whole, "run"), None, None),
        ("  the order's end, on the logic thread", every_part(whole, "end"), None, None),
        ("a send of the queue", a_frame(whole, "send call", "send run", "sent", "send end"), every_part(own, "send"),
         every_part(rust, "send")),
        ("  the game's call: an order made and posted", every_part(whole, "send call"), None, None),
        ("  the order's run: the queue, its datagrams to the socket", every_part(whole, "send run"), None, None),
        ("  a datagram's completion", every_part(whole, "sent"), None, None),
        ("  the order's end, on the logic thread", every_part(whole, "send end"), None, None),
        ("a datagram taken", every_part(whole, "taken"), every_part(own, "taken"), every_part(rust, "taken")),
        ("a message handed to the game's handler", every_part(whole, "handed"), None, None),
        ("  its response's end, on the network thread", every_part(whole, "ended"), None, None),
        ("the hand-over, a frame", a_frame(whole, "handed", "ended"), None, every_part(rust, "handed")),
    )
    for title, view in VIEWS:
        print(f"  {'instructions, ' + title:<58}{WHOLE:>28}    {OWN:>28}    {'the link (Rust)':>28}")
        print(f"  {'':<58}" + "    ".join([f"{'mean       99 %     worst':>28}"] * 3))
        for name, *cells in rows:
            print(f"  {name:<58}" + "    ".join(f"{'':>28}" if cell is None else one(view(cell)) if isinstance(cell, Count)
                                                else spread(list(map(view, cell))) for cell in cells))
        # A datagram with its messages' hand-over: the game's own hands each message on by a response; the
        # link in its dispatch hook, whose cost above an idle one's is shared by the frame's datagrams.
        if came:
            theirs = sum(map(view, every_part(whole, "taken", "handed", "ended"))) / came
            nothing = view(idle[rust]["handed"][0])
            ours = (sum(map(view, every_part(rust, "taken"))) + sum(view(cost["handed"][0]) - nothing for cost in costs[rust] if cost["taken"])) / came
            print(f"  {'a datagram taken and its messages handed on':<58}{one(theirs)}    {'':>28}    {one(ours)}")
        print(f"  {'a turn of the network thread with nothing to do':<58}{one(view(whole.turn()[0]))}")
    print(f"  datagrams sent: {len(whole.datagrams)}, {len(own.datagrams)} and {len(rust.datagrams)}; packets of the pool still out: "
          f"{whole.read(whole.read(TRANSPORT) + POOL_IN_USE)}, {own.read(POOL + POOL_IN_USE)} and {rust.read(POOL + POOL_IN_USE)}")
    handed = [collections.Counter(side.delivered) for side in sides]
    same = handed[0] == handed[1] == handed[2]
    print(f"  messages handed to the game: {', '.join(str(len(side.delivered)) for side in sides)}: "
          + ("the same ones" if same else "NOT the same"))
    for name, mine in zip((WHOLE, OWN, "the link"), handed):
        for (message, payload), times in sorted((mine - handed[2] if name != "the link" else mine - handed[1]).items())[:8]:
            print(f"    {name} alone: {times} x {message:02X} {payload[:16].hex()}{'...' if len(payload) > 16 else ''} ({len(payload)} bytes)")
    for name, side in ((WHOLE, whole), (OWN, own)):
        print(f"  {name} refused: {dict(side.refused) or 'no datagram'}; its log: {dict(side.logged) or 'nothing'}")
    print(f"  {WHOLE}, what is left of a frame beside the parts above (the turns' and the hand-over's own): "
          f"{spread([VIEWS[0][1](cost.whole - cost.sum('call', 'run', 'end', 'send call', 'send run', 'sent', 'send end', 'taken', 'handed', 'ended')) for cost in costs[whole]])}")
    ran = collections.Counter()
    for (what, kind), times in whole.kinds.items():
        ran[f"{what}, {kind if kind in KINDS.values() else 'another'}"] += times
    print(f"  {WHOLE}, its orders and responses: " + "; ".join(f"{what} {times}" for what, times in sorted(ran.items())))
    for name, side in ((WHOLE, whole), ("the link", rust)):
        calls = side.imports_called
        print(f"  {name}, calls of imports (stubs, not counted): {sum(calls.values()) / (len(trace) + 3):,.1f} a frame; the most: "
              + ", ".join(f"{call} {times / (len(trace) + 3):,.1f}" for call, times in calls.most_common(7)))
    print(f"  the link, at its close: {rust.close(after[3], newest + 2 & 0xFF, every)}")
    return same


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("exe", help="the built exe (patch 612 in it)")
    parser.add_argument("traces", nargs="+", help="link_bench --trace files")
    parser.add_argument("--original", default=os.environ.get("SRP_026G_EXE"), help="the original exe (default: $SRP_026G_EXE)")
    parser.add_argument("--acks", choices=("all", "six"), default="all")
    parser.add_argument("--frames", type=int, default=-1, help="only the first N frames")
    args = parser.parse_args()
    assert args.original, "the original exe: --original, or SRP_026G_EXE"
    original, built = open(args.original, "rb").read(), open(args.exe, "rb").read()
    same = [replay(original, built, path, args.acks == "all", args.frames) for path in args.traces]
    assert all(same), "the sides handed different messages to the game"


if __name__ == "__main__":
    main()
