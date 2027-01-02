#!/usr/bin/env python3
"""Patch 612, the match link in the exe: its ten hooks run on a made-up match client, with ws2_32 a stub.

What is checked, in the built exe under Unicorn:
- before a connect, and for a connection without SKHID_MATCH_LINK=rust (the default, or any other value), every
  hook runs the game's own code;
- a connect opens a socket as the game's own does (nonblocking, bound, its buffers), keeps the caller's
  connected function, and answers the getters; the first message goes at the next send of the queue, byte
  for byte the game's own first datagram;
- the server's greeting is handed on as the engine does it: the connected function with (0, 0, 0, 80h),
  then the message function with the id and a reader over the payload; its ACK gives the first message's
  packet back to the pool;
- a datagram from another address is not the server's; the ports' probe goes to the port named;
- the lobby's link, which calls the same engine connect and disconnect with its own engine client, is left to the
  game's own code, before a match and while a match is on the link;
- every call on the socket after its connect is made on the network thread, which closes it too;
- a logic thread that is away 300 ms: the network thread sends the last datagram again, and not before;
- what an earlier connection's socket still read is not the next one's;
- the server's kick reaches the disconnect function with the engine's reason 4, and the socket is closed
  at the network thread's next turn; the game's own leave says 0xFA and closes at 0xFB.

    python3 check_match_link_026g.py <original survarium.exe>
"""
import argparse
import struct

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_ESI,
                               UC_X86_REG_ESP)

import patch_026g as base

# The sites (sites_026g.tsv), each with the instruction its replayed bytes go on to and its exit's ret.
CONNECTING, CONNECTING_ON = 0x27A1D8, 0x27A1DD
CONNECT, CONNECT_ON, CONNECT_RET = 0x379090, 0x379096, 0x37922C
DISCONNECT, DISCONNECT_ON, DISCONNECT_RET = 0x379230, 0x379236, 0x37930F
PORTS, PORTS_ON, PORTS_RET = 0x379320, 0x379326, 0x379476
ENQUEUE, ENQUEUE_ON, ENQUEUE_RET = 0x27A2A0, 0x27A2A8, 0x27A2B5
FLUSH, FLUSH_ON, FLUSH_RET = 0x27A2C0, 0x27A2C7, 0x27A2D8
IS_CONNECTED, IS_CONNECTED_ON = 0x279FF0, 0x279FF6
IS_DISCONNECTED, IS_DISCONNECTED_ON = 0x27A020, 0x27A026
LAST_RECEIVED, LAST_RECEIVED_ON = 0x27A060, 0x27A066
DISPATCH, DISPATCH_ON = 0x110E18, 0x110E1E
NETWORK_TICK, NETWORK_TICK_ON = 0x110B80, 0x110B86
# The game's functions the link calls.
ASSIGN, PACKET_DESTROY, PACKET_FREE = 0x219470, 0x278DE0, 0x279D40
# The import slots.
IMPORTS = {0x87003C: "GetModuleHandleA", 0x870080: "LoadLibraryA", 0x870084: "GetProcAddress", 0x87004C: "HeapAlloc",
           0x870050: "GetProcessHeap", 0x870054: "HeapFree", 0x87005C: "GetLastError", 0x8701B4: "GetEnvironmentVariableA",
           0x870158: "QueryPerformanceCounter", 0x870150: "QueryPerformanceFrequency", 0x870118: "GetCurrentThreadId",
           0x870048: "CreateFileA", 0x870108: "WriteFile", 0x870040: "CloseHandle", 0x870090: "GetTickCount",
           0x8701B8: "GetCurrentProcessId"}
# stdcall: how many bytes of arguments each pops.
POPS = {"GetModuleHandleA": 4, "LoadLibraryA": 4, "GetProcAddress": 8, "HeapAlloc": 12, "GetProcessHeap": 0, "HeapFree": 12,
        "GetLastError": 0, "GetEnvironmentVariableA": 12, "QueryPerformanceCounter": 4, "QueryPerformanceFrequency": 4,
        "GetCurrentThreadId": 0, "CreateFileA": 28, "WriteFile": 20, "CloseHandle": 4, "GetTickCount": 0,
        "GetCurrentProcessId": 0,
        "socket": 12, "bind": 12, "closesocket": 4, "ioctlsocket": 12, "setsockopt": 20, "sendto": 24, "recvfrom": 24,
        "getaddrinfo": 16, "freeaddrinfo": 4}
WINSOCK = ("socket", "bind", "closesocket", "ioctlsocket", "setsockopt", "sendto", "recvfrom", "getaddrinfo", "freeaddrinfo")

STACK, STUBS, HEAP, HOLDER, POOL, PACKETS, SCRATCH = 0x42000000, 0x43000000, 0x50000000, 0x44000000, 0x44400000, 0x44500000, 0x44600000
TRANSPORT = HOLDER + 0x578B0
LOBBY = SCRATCH + 0x400           # the lobby's engine client: another object
RETURN = STUBS + 0xF00            # where a hooked function returns to
WS2_32 = 0x71000000               # the module handle
SOCKET = 0x144
SERVER, PORT = (10, 1, 2, 3), 27016
# The made-up boost functions: each one's table of {manager, invoker}, its invoker a stub.
FUNCTIONS = {"connected": 0, "message": 1, "disconnect": 2, "callers": 3}
TICKS_PER_MS = 10_000
LOGIC, NETWORK = 1, 2            # the two threads' ids
# ESI at every entry: a register the hooks must keep, and the network world the hand-over's replayed
# instruction reads (mov ecx,[esi+128h]).
KEPT = SCRATCH + 0x1000


class Game:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for name, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((STACK, 0x100000), (STUBS, 0x2000), (HEAP, 0x400000), (HOLDER, 0x240000), (POOL, 0x1000),
                         (PACKETS, 0x10000), (SCRATCH, 0x10000)):
            emu.mem_map(at, size)
        self.names = {}                 # a stub's address -> what it stands for
        at = STUBS
        for slot, name in IMPORTS.items():
            self.names[at] = name
            self.word(slot, at)
            at += 0x10
        self.winsock = {}
        for name in WINSOCK:
            self.names[at] = name
            self.winsock[name] = at
            at += 0x10
        self.invokers = {}
        for name, index in FUNCTIONS.items():
            self.names[at] = "invoker " + name
            table = SCRATCH + 0x100 + 8 * index
            self.word(table + 4, at)
            self.invokers[name] = table
            at += 0x10
        for address, name in ((ASSIGN, "assign"), (PACKET_DESTROY, "packet destroy"), (PACKET_FREE, "packet free")):
            self.names[address] = name
        for address in self.names:
            emu.hook_add(UC_HOOK_CODE, self.stub, begin=address, end=address)
        self.stops = (RETURN, CONNECTING_ON, CONNECT_ON, DISCONNECT_ON, PORTS_ON, ENQUEUE_ON, FLUSH_ON, IS_CONNECTED_ON,
                      IS_DISCONNECTED_ON, LAST_RECEIVED_ON, DISPATCH_ON, NETWORK_TICK_ON)
        for address in self.stops:
            emu.hook_add(UC_HOOK_CODE, self.stop, begin=address, end=address)
        # The match client: its engine client's pool and the two functions the game's network client set.
        self.word(HOLDER, 0xA08864)
        self.word(TRANSPORT, POOL)
        self.word(POOL + 0x34, 256)
        self.function(TRANSPORT + 0x28, "message")
        self.function(TRANSPORT + 0x68, "disconnect")
        self.heap, self.thread, self.counter, self.environment = HEAP, 1, 5_000_000 * TICKS_PER_MS, None
        self.error = 0
        self.arriving = []              # (ip, port, bytes) the socket has to read
        self.reset()

    def reset(self):
        self.calls, self.sent, self.lines = [], [], []

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def text(self, at):
        out = bytearray()
        while (byte := self.emu.mem_read(at + len(out), 1)[0]) != 0:
            out.append(byte)
        return bytes(out)

    def function(self, at, name):
        """A set boost function at `at`: its table, and its functor's buffer at +8."""
        self.word(at, self.invokers[name])

    def stop(self, emu, address, size, _):
        self.stopped = address
        emu.emu_stop()

    def stub(self, emu, address, size, _):
        name = self.names[address]
        sp = emu.reg_read(UC_X86_REG_ESP)
        args = [self.read(sp + 4 * i) for i in range(1, 7)]
        result, pops = 0, POPS.get(name, 0)
        if name == "GetModuleHandleA":
            result = WS2_32 if self.text(args[0]).lower() == b"ws2_32.dll" else 0
        elif name == "GetProcAddress":
            assert args[0] == WS2_32, hex(args[0])
            result = self.winsock[self.text(args[1]).decode()]
        elif name == "HeapAlloc":
            result, self.heap = self.heap, self.heap + ((args[2] + 15) & ~15)
            assert self.heap <= HEAP + 0x400000, "the check's heap is full"
        elif name == "GetProcessHeap":
            result = 0x7777
        elif name == "HeapFree":
            result = 1
        elif name == "GetLastError":
            result = self.error
        elif name == "GetEnvironmentVariableA":
            if self.text(args[0]) == b"SKHID_MATCH_LINK" and self.environment:
                assert args[2] > len(self.environment)
                emu.mem_write(args[1], self.environment + b"\0")
                result = len(self.environment)
        elif name in ("QueryPerformanceCounter", "QueryPerformanceFrequency"):
            value = self.counter if name == "QueryPerformanceCounter" else 1000 * TICKS_PER_MS
            emu.mem_write(args[0], struct.pack("<Q", value))
            result = 1
        elif name == "GetCurrentThreadId":
            result = self.thread
        elif name == "CreateFileA":
            result = 0x1234
        elif name == "WriteFile":
            self.lines.append(bytes(emu.mem_read(args[1], args[2])))
            self.word(args[3], args[2])
            result = 1
        elif name in ("CloseHandle", "GetTickCount", "GetCurrentProcessId"):
            result = 1
        elif name == "socket":
            self.calls.append((name, tuple(args[:3])))
            result = SOCKET
        elif name == "setsockopt":
            self.calls.append((name, args[0], args[1], args[2], self.read(args[3])))
        elif name == "ioctlsocket":
            self.calls.append((name, args[0], args[1], self.read(args[2])))
        elif name == "bind":
            self.calls.append((name, args[0], bytes(emu.mem_read(args[1], 8)), args[2]))
        elif name == "closesocket":
            self.calls.append((name, args[0]))
        elif name == "sendto":
            address = bytes(emu.mem_read(args[4], 8))
            assert self.thread == NETWORK, "the socket is the network thread's"
            assert args[0] == SOCKET and args[5] == 16 and address[:2] == b"\x02\x00", (args, address)
            self.sent.append((tuple(address[4:8]), struct.unpack(">H", address[2:4])[0], bytes(emu.mem_read(args[1], args[2]))))
            result = args[2]
        elif name == "recvfrom":
            assert self.thread == NETWORK and args[0] == SOCKET and args[2] >= 508 and self.read(args[5]) == 16, args
            if self.arriving:
                ip, port, data = self.arriving.pop(0)
                emu.mem_write(args[1], data)
                emu.mem_write(args[4], b"\x02\x00" + struct.pack(">H", port) + bytes(ip) + bytes(8))
                result = len(data)
            else:
                result, self.error = 0xFFFFFFFF, 10035      # WSAEWOULDBLOCK
        elif name in ("getaddrinfo", "freeaddrinfo"):
            raise AssertionError("a host given by its numbers is not looked up")
        elif name == "assign":          # EDI the function assigned to, ECX the one copied; no arguments
            to, source = emu.reg_read(UC_X86_REG_EDI), emu.reg_read(UC_X86_REG_ECX)
            emu.mem_write(to, bytes(emu.mem_read(source, 0x20)))
            self.calls.append((name, to, source))
        elif name == "packet destroy":  # EAX the packet
            self.calls.append((name, emu.reg_read(UC_X86_REG_EAX)))
        elif name == "packet free":     # EDI the pointer's place, [esp+4] the pool; ret 4
            place = emu.reg_read(UC_X86_REG_EDI)
            self.calls.append((name, self.read(place), args[0]))
            self.word(place, 0)
            pops = 4
        elif name == "invoker connected" or name == "invoker callers":   # cdecl (buffer, a, b, c, d)
            self.calls.append(("connected", args[0], tuple(args[1:5])))
        elif name == "invoker message":         # cdecl (buffer, id, reader &)
            begin, cursor, length = (self.read(args[2] + 4 * i) for i in range(3))
            assert begin == cursor
            self.calls.append(("message", args[0], args[1], bytes(emu.mem_read(begin, length))))
        elif name == "invoker disconnect":      # cdecl (buffer, reason)
            self.calls.append(("disconnect", args[0], args[1]))
        else:
            raise AssertionError(name)
        emu.reg_write(UC_X86_REG_EAX, result & 0xFFFFFFFF)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def run(self, site, arguments=(), ecx=0, thread=LOGIC, esi=KEPT):
        """Enters a hooked function at `site` as its caller does: the return address, then its stack arguments.
        Where it stopped (RETURN: it returned; a site's ON address: the game's own code goes on), EAX, and how
        many bytes of arguments were popped."""
        self.thread, self.stopped = thread, None
        sp = STACK + 0x80000
        self.word(sp, RETURN)
        for index, value in enumerate(arguments):
            self.word(sp + 4 + 4 * index, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.reg_write(UC_X86_REG_ECX, ecx)
        self.emu.reg_write(UC_X86_REG_ESI, esi)
        try:
            self.emu.emu_start(site, 0, count=40_000_000)
        except UcError as error:
            raise RuntimeError(f"at {self.emu.reg_read(UC_X86_REG_EIP):#x}: {error}") from error
        assert self.stopped in self.stops, hex(self.emu.reg_read(UC_X86_REG_EIP))
        return self.stopped, self.emu.reg_read(UC_X86_REG_EAX), self.emu.reg_read(UC_X86_REG_ESP) - sp - 4

    def ms(self, ms):
        self.counter += ms * TICKS_PER_MS

    def packet(self, index, message, lifetime, resend, flags=0x60):
        """A packet of the game's with `message` (id and payload) written, as new_packet and a writer leave it."""
        at = PACKETS + 0x400 * index
        self.emu.mem_write(at + 0x99, bytes(3) + message)
        for offset, value in ((0x88, lifetime), (0x29C, at + 0x99), (0x2A4, 3 + len(message))):
            self.word(at + offset, value)
        self.emu.mem_write(at + 0x8C, struct.pack("<H", resend))
        self.emu.mem_write(at + 0x98, bytes([flags]))
        return at

    def network(self):
        """A turn of the network thread."""
        assert self.run(NETWORK_TICK, (0,), thread=NETWORK)[0] == NETWORK_TICK_ON

    def frame(self, time):
        """A frame of the game between two turns of the network thread: the hand-over of what came, then the send
        of the queue."""
        self.network()
        assert self.run(DISPATCH) == (DISPATCH_ON, self.emu.reg_read(UC_X86_REG_EAX), -4)
        at, _, popped = self.run(FLUSH, (time,), ecx=HOLDER)
        self.network()
        return at, popped


def server_datagram(seq, echo, body, bits=0):
    return bytes([seq, echo, bits]) + body


def check(game):
    def connect():
        """The game's match client connects: its own connect passes the site inside it (ESI the match client), then
        calls the engine client's connect."""
        assert game.run(CONNECTING, esi=HOLDER)[0] == CONNECTING_ON and not game.calls
        return game.run(CONNECT, (TRANSPORT, SCRATCH, PORT, 1000, game.packet(0, first, 0xFFFFFFFF, 500)),
                        ecx=SCRATCH + 0x200)
    # The lobby's link is another engine client; it calls the same connect and disconnect.
    lobby_connects = lambda: game.run(CONNECT, (LOBBY, SCRATCH, PORT + 3, 1000, PACKETS + 0x3C00), ecx=SCRATCH + 0x200)
    game.word(HOLDER, SCRATCH + 0x300)           # the match client's vtable: the site's own instructions read it
    first = bytes.fromhex("d8 78 56 34 12 00")
    game.emu.mem_write(SCRATCH, b"10.1.2.3\0")
    game.function(SCRATCH + 0x200, "callers")
    game.word(SCRATCH + 0x208, 0xCA11)           # the caller's functor: its first word, to know the copy by

    # Nobody's connection yet: every hook lets the game's own code run, its registers and stack as they came.
    for site, on, arguments, ecx in ((ENQUEUE, ENQUEUE_ON, (PACKETS,), HOLDER), (FLUSH, FLUSH_ON, (5,), HOLDER),
                                     (IS_CONNECTED, IS_CONNECTED_ON, (), HOLDER), (IS_DISCONNECTED, IS_DISCONNECTED_ON, (), HOLDER),
                                     (LAST_RECEIVED, LAST_RECEIVED_ON, (), HOLDER), (DISCONNECT, DISCONNECT_ON, (TRANSPORT,), 0),
                                     (PORTS, PORTS_ON, (TRANSPORT, 0xD9, 7, PORT, PORT), 0), (DISPATCH, DISPATCH_ON, (), 0),
                                     (NETWORK_TICK, NETWORK_TICK_ON, (1,), 0)):
        at, _, _ = game.run(site, arguments, ecx=ecx)
        assert at == on and not game.calls and not game.sent, (hex(site), hex(at), game.calls)
        assert game.emu.reg_read(UC_X86_REG_ESI) == KEPT and (site == DISPATCH or game.emu.reg_read(UC_X86_REG_ECX) == ecx)

    # The default, and any value but "rust": the connection is the game's own transport's.
    for environment in (None, b"native"):
        game.environment = environment
        at, _, _ = connect()
        assert at == CONNECT_ON and not game.calls, (hex(at), game.calls)
        assert game.run(ENQUEUE, (PACKETS,), ecx=HOLDER)[0] == ENQUEUE_ON
        assert game.run(FLUSH, (5,), ecx=HOLDER)[0] == FLUSH_ON and not game.sent
    game.environment = b"rust"

    # The lobby's link connects, with the link switched on and before the match client ever connected: the game's own.
    assert lobby_connects()[0] == CONNECT_ON and not game.calls and not game.sent

    # The connect: a socket as the game's own, the caller's function kept, the game's own connect not run.
    at, _, popped = connect()
    assert (at, popped) == (RETURN, 0x14), (hex(at), popped)
    assert game.calls == [("socket", (2, 2, 17)), ("setsockopt", SOCKET, 0xFFFF, 0x1002, 0x20000),
                          ("setsockopt", SOCKET, 0xFFFF, 0x1001, 0x20000), ("ioctlsocket", SOCKET, 0x8004667E, 1),
                          ("bind", SOCKET, b"\x02\x00" + bytes(6), 16), ("assign", TRANSPORT + 8, SCRATCH + 0x200)], game.calls
    assert not game.sent and any(b"match link: connected to port 27016" in line for line in game.lines), game.lines
    game.reset()
    assert game.run(IS_CONNECTED, ecx=HOLDER)[:2] == (RETURN, 1)
    assert game.run(IS_DISCONNECTED, ecx=HOLDER)[:2] == (RETURN, 0)

    # The first frame: the connect goes, as the game's own first datagram.
    assert game.frame(1016) == (RETURN, 4)
    assert game.sent == [(SERVER, PORT, bytes.fromhex("00 ff 00 d8 78 56 34 12 00"))], game.sent
    assert game.read(HOLDER + 8) == 1016 and game.emu.mem_read(HOLDER + 4, 1)[0] == 0
    assert not game.calls
    game.reset()

    # A datagram of somebody else's, then the server's greeting, which acks the connect.
    game.ms(16)
    greeting = server_datagram(0, 0, bytes.fromhex("e3 88 69 88 69"))
    game.arriving = [((10, 9, 9, 9), PORT, greeting), (SERVER, PORT + 1, greeting), (SERVER, PORT, greeting)]
    assert game.frame(1032) == (RETURN, 4)
    assert game.calls == [("packet destroy", PACKETS), ("packet free", PACKETS, POOL),
                          ("connected", TRANSPORT + 0x10, (0, 0, 0, 0x80)),
                          ("message", TRANSPORT + 0x30, 0xE3, bytes.fromhex("88 69 88 69"))], game.calls
    assert game.read(TRANSPORT + 0x10) == 0xCA11, "the connected function is the caller's, copied"
    assert not game.sent, "nothing to send within the idle time"
    game.reset()
    assert game.run(LAST_RECEIVED, ecx=HOLDER)[:2] == (RETURN, 1032), "the game time of the greeting"

    # The lobby's link connects anew and leaves while the match is on the link: both are the game's own, and the
    # match's connection is not touched.
    assert lobby_connects()[0] == CONNECT_ON and not game.calls and not game.sent
    assert game.run(DISCONNECT, (LOBBY,))[0] == DISCONNECT_ON and not game.calls and not game.sent
    assert game.run(IS_CONNECTED, ecx=HOLDER)[:2] == (RETURN, 1)

    # The ports the server named: a probe to the port, kept until acked; and a message of the game's, joined
    # with nothing (the probe goes its own way).
    at, _, popped = game.run(PORTS, (TRANSPORT, 0xD9, 0x11223344, PORT, PORT))
    assert (at, popped) == (RETURN, 0x14)
    ready = game.packet(1, b"\xda", 0xFFFFFFFF, 500)
    at, _, popped = game.run(ENQUEUE, (ready,), ecx=HOLDER)
    assert (at, popped) == (RETURN, 4) and game.emu.mem_read(HOLDER + 4, 1)[0] == 1
    game.ms(16)
    assert game.frame(1048) == (RETURN, 4)
    assert game.sent == [(SERVER, PORT, bytes.fromhex("01 00 00 d9 44 33 22 11")),
                         (SERVER, PORT, bytes.fromhex("02 00 00 da"))], game.sent
    game.reset()

    # The logic thread is away: after 300 ms the network thread sends the last datagram again, and only then.
    game.ms(250)
    game.network()
    assert not game.sent
    game.ms(100)
    game.network()
    assert game.sent == [(SERVER, PORT, bytes.fromhex("02 00 00 da"))] and not game.calls, (game.sent, game.calls)
    game.ms(40)
    game.network()
    game.ms(40)
    game.network()
    assert len(game.sent) == 1, "one sign of life in 300 ms"
    game.reset()

    # The logic thread is back: an input of the game's (sent for 500 ms, every 50) goes with the ACK of what
    # came meanwhile; the server's relay is handed on.
    game.arriving = [(SERVER, PORT, server_datagram(1, 2, bytes.fromhex("eb 01 02 03 04 05 06 07 08 09 0a"), bits=0x60))]
    game.run(ENQUEUE, (game.packet(2, bytes.fromhex("dc 07 01 02 03 04 05 06 07 08"), 500, 50),), ecx=HOLDER)
    game.ms(16)
    assert game.frame(1500) == (RETURN, 4)
    assert ("message", TRANSPORT + 0x30, 0xEB, bytes.fromhex("01 02 03 04 05 06 07 08 09 0a")) in game.calls, game.calls
    assert ("packet free", ready, POOL) in game.calls, "the ready message's packet: its datagram was acked"
    assert game.sent == [(SERVER, PORT, bytes.fromhex("03 01 40 dc 07 01 02 03 04 05 06 07 08"))], game.sent
    game.reset()

    # The server closes the connection at once: the game is told with the engine's reason 4, the link is
    # closed, and the socket is closed at the network thread's next turn.
    game.ms(16)
    game.arriving = [(SERVER, PORT, server_datagram(2, 3, b"\xfd"))]
    game.network()
    assert game.run(DISPATCH)[0] == DISPATCH_ON and not game.sent
    assert ("disconnect", TRANSPORT + 0x70, 4) in game.calls, game.calls
    assert ("packet free", PACKETS + 0x800, POOL) in game.calls, "the input's packet goes back with the link"
    assert ("closesocket", SOCKET) not in game.calls
    assert any(b"match link: closed, the server closed it" in line for line in game.lines), game.lines
    assert game.run(IS_DISCONNECTED, ecx=HOLDER)[:2] == (RETURN, 1)
    assert game.run(IS_CONNECTED, ecx=HOLDER)[:2] == (RETURN, 0)
    game.reset()
    game.network()
    assert game.calls == [("closesocket", SOCKET)] and not game.sent, game.calls
    game.reset()
    game.ms(400)
    game.frame(1600)
    assert not game.calls and not game.sent, "nothing is done for a closed link"
    # A message for a closed connection is dropped and its packet given back.
    game.reset()
    late = game.packet(3, b"\xda", 0xFFFFFFFF, 500)
    assert game.run(ENQUEUE, (late,), ecx=HOLDER)[0] == RETURN
    assert game.calls == [("packet destroy", late), ("packet free", late, POOL)], game.calls
    game.reset()

    # The next match: the numbers start over; the game leaves, says so at once and until the server confirms.
    game.ms(1000)
    at, _, popped = connect()
    assert (at, popped) == (RETURN, 0x14)
    game.reset()
    game.ms(16)
    game.frame(2900)
    # It connects again before the server answered: what the old socket read by then is nobody's, and that socket is
    # closed when the new one is there.
    game.reset()
    game.arriving = [(SERVER, PORT, server_datagram(0, 0, bytes.fromhex("e3 88 69 88 69")))]
    game.network()
    assert connect()[0] == RETURN
    game.reset()
    assert game.run(DISPATCH)[0] == DISPATCH_ON and not game.calls, game.calls
    game.ms(16)
    game.frame(3000)
    assert ("closesocket", SOCKET) in game.calls, game.calls
    assert game.sent == [(SERVER, PORT, bytes.fromhex("00 ff 00 d8 78 56 34 12 00"))], game.sent
    game.reset()
    at, _, popped = game.run(DISCONNECT, (TRANSPORT,))
    assert (at, popped) == (RETURN, 4) and not game.sent
    game.network()
    assert game.sent == [(SERVER, PORT, bytes.fromhex("01 ff 00 fa"))], game.sent
    assert ("packet free", PACKETS, POOL) in game.calls, game.calls
    assert game.run(IS_CONNECTED, ecx=HOLDER)[:2] == (RETURN, 0)
    game.reset()
    game.ms(50)
    assert game.run(DISPATCH)[0] == DISPATCH_ON
    game.network()
    assert not game.sent, "within the idle time"
    game.ms(50)
    assert game.run(DISPATCH)[0] == DISPATCH_ON
    game.network()
    assert game.sent == [(SERVER, PORT, bytes.fromhex("02 ff 00 fa"))], game.sent
    game.reset()
    game.ms(16)
    game.arriving = [(SERVER, PORT, server_datagram(0, 1, b"\xfb"))]
    game.network()
    assert game.run(DISPATCH)[0] == DISPATCH_ON
    assert not game.calls, "the game's own leave is not told to the game"
    assert any(b"match link: closed, left" in line for line in game.lines), game.lines
    assert game.run(IS_DISCONNECTED, ecx=HOLDER)[:2] == (RETURN, 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe")
    args = parser.parse_args()
    original = open(args.exe, "rb").read()
    built, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                          open(base.late_join_bin(), "rb").read())
    check(Game(bytes(built)))
    print("match link: the hooks answer for the link and leave the game's own transport alone; PASS")


if __name__ == "__main__":
    main()
