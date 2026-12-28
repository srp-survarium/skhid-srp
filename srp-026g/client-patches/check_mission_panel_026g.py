#!/usr/bin/env python3
"""Run patch 601, the mission panel's link (rust/patches/src/mission_panel.rs; ../docs/notes/mission_panel_link.md),
in the default build beside the original exe.

    python check_mission_panel_026g.py <original survarium.exe>

Requires Python `unicorn`. Two of its sites run from their entry, on a made-up network client, game, hud movie and
message, with GetCurrentThreadId a stub and every other import a failure; the movie's Invoke (0x511600) is a stub that
records the function and its one string:

- the dispatch of a match message (0x27A31F), patch 114's check before it:
  - a 0xF6 with lines: the movie is told each line in its order, by root.mission_line, and the run leaves at the
    dispatcher's end (0x27A72C) with the callee-saved registers kept and the message read to its end;
  - an upload request, of one byte or of 1 and a tick, and a message of another id: the run reaches the dispatcher's
    own code (0x27A327) with the registers and the made-up memory the original's, and the movie is told nothing;
- a call of the hud movie (0x233D30): srp_mission_line leaves at the callback's end (0x233D73); another name goes on
  to the callback's own code as in the original.

The line's way on to the match server, at the next frame, is not run here: that site has every patch's frame on it.
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base

ENGINE_TSV = "engine_026g.tsv"
DISPATCH, DISPATCHED, TAKEN = 0x27A31F, 0x27A327, 0x27A72C
CALLBACK, CALLED, ANSWERED = 0x233D30, 0x233D36, 0x233D73
INVOKE = 0x511600
THREAD_SLOT = 0x870118
UPLOAD_REQUEST, SET_TIME = 0xF6, 0xE5
CLIENT, GAME, HOLDER, MESSAGE, STACK, STUBS = (0x40000000, 0x41000000, 0x42000000, 0x43000000, 0x44000000, 0x45000000)
HUD = GAME + 0x18 + 0x1FC               # game::world, game_world::ui
VIEW, MOVIE = HOLDER + 0x200, HOLDER + 0x300
FORBIDDEN, THREAD = STUBS, STUBS + 0x10
SP = STACK + 0x10000
FRAME = SP + 0x100                      # the dispatcher's EBP
REGS = (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_EDI,
        UC_X86_REG_EBP, UC_X86_REG_ESP)
KEPT = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP)
MAPPED = ((CLIENT, 0x200000), (GAME, 0x10000), (HOLDER, 0x1000), (MESSAGE, 0x4000), (STACK, 0x20000))
# compared after a site: the made-up objects and the stack from the entry's ESP up
MEMORY = ((CLIENT, 0x100), (GAME, 0x10000), (HOLDER, 0x1000), (MESSAGE, 0x4000), (SP, 0x10000))
GFX_STRING = 6


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in MAPPED + ((STUBS, 0x1000),):
            emu.mem_map(at, size, UC_PROT_ALL)
        emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))     # GetCurrentThreadId: mov eax,1 / ret
        self.forbidden, self.told = [], []
        for line in open(ENGINE_TSV, encoding="utf-8"):
            cells = line.rstrip("\n").split("\t")
            if len(cells) > 4 and cells[4] == "import":
                self.word(int(cells[1], 16), FORBIDDEN)
        self.word(THREAD_SLOT, THREAD)
        emu.hook_add(UC_HOOK_CODE, self.stop_at_import, begin=FORBIDDEN, end=FORBIDDEN)
        emu.hook_add(UC_HOOK_CODE, self.invoke, begin=INVOKE, end=INVOKE)
        self.word(CLIENT, 0x9FFB14)                              # a live match's network_client
        self.word(CLIENT + 0x14, GAME)
        self.word(HUD + 0x8, HOLDER)                             # game_world_ui::hud_movie
        self.word(HOLDER + 0x108, VIEW)
        self.word(VIEW + 0x4, MOVIE)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", bytes(self.emu.mem_read(at, 4)))[0]

    def text(self, at):
        text = bytearray()
        while (byte := self.emu.mem_read(at + len(text), 1)[0]):
            text.append(byte)
        return bytes(text)

    def stop_at_import(self, emu, *_):
        self.forbidden.append(hex(self.read(emu.reg_read(UC_X86_REG_ESP))))
        emu.emu_stop()

    def invoke(self, emu, *_):
        """GFx::Movie::Invoke, thiscall (name, result, arguments, count), ret 10h: taken."""
        sp = emu.reg_read(UC_X86_REG_ESP)
        name, _, arguments, count = (self.read(sp + 4 * i) for i in range(1, 5))
        assert emu.reg_read(UC_X86_REG_ECX) == MOVIE and count == 1 and self.read(arguments + 4) == GFX_STRING
        self.told.append((self.text(name), self.text(self.read(arguments + 8))))
        emu.reg_write(UC_X86_REG_EAX, 1)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + 0x10)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def run(self, begin, stops, registers):
        """From `begin` to the first of `stops`: where, the registers, the made-up memory."""
        emu = self.emu
        self.told, self.forbidden = [], []
        for reg in REGS:
            emu.reg_write(reg, 0x5A5A5A5A)
        for reg, value in registers.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, SP)
        handles = [emu.hook_add(UC_HOOK_CODE, lambda e, *_: e.emu_stop(), begin=stop, end=stop) for stop in stops]
        try:
            emu.emu_start(begin, 0, count=5_000_000)
        finally:
            for handle in handles:
                emu.hook_del(handle)
        assert not self.forbidden, f"an import called: {self.forbidden}"
        after = {reg: emu.reg_read(reg) for reg in REGS}
        memory = b"".join(bytes(emu.mem_read(at, size)) for at, size in MEMORY)
        return emu.reg_read(UC_X86_REG_EIP), after, memory

    def message(self, message, payload):
        """A message at the dispatch, its reader {begin, cursor, size} past the id."""
        self.emu.mem_write(MESSAGE, bytes(0x4000))               # nothing of the run before
        self.emu.mem_write(MESSAGE + 0x100, bytes([message]) + payload)
        self.word(MESSAGE, MESSAGE + 0x100)
        self.word(MESSAGE + 4, MESSAGE + 0x101)
        self.word(MESSAGE + 8, 1 + len(payload))
        return self.run(DISPATCH, (DISPATCHED, TAKEN), {
            UC_X86_REG_EAX: message, UC_X86_REG_ECX: message, UC_X86_REG_EBX: MESSAGE, UC_X86_REG_ESI: CLIENT,
            UC_X86_REG_EDI: 0, UC_X86_REG_EBP: FRAME})

    def call(self, method, argument):
        """The hud movie's ExternalInterface.call(method, argument)."""
        self.emu.mem_write(MESSAGE, bytes(0x4000))
        self.emu.mem_write(MESSAGE + 0x200, method + b"\0")
        self.emu.mem_write(MESSAGE + 0x300, argument + b"\0")
        self.word(MESSAGE + 0x400 + 4, GFX_STRING)
        self.word(MESSAGE + 0x400 + 8, MESSAGE + 0x300)
        for i, value in enumerate((STUBS + 0x20, MOVIE, MESSAGE + 0x200, MESSAGE + 0x400, 1)):
            self.word(SP + 4 * i, value)
        return self.run(CALLBACK, (CALLED, ANSWERED), {UC_X86_REG_ECX: HUD})


def main():
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    failed = 0

    def case(what, ok, detail=""):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f"\n      {detail}" if not ok and detail else ""))

    stock, patched = Run(original), Run(bytes(built))
    state = ["M|", "G 3 90 -|Перше завдання", "T 1 border|Вартовий", "S - border 1 1|Вартовий|" + "ї" * 984]
    for what, lines in (("one line", state[:1]), ("a state, one line of 2000 bytes with it", state)):
        payload = b"\x02" + b"".join(line.encode() + b"\0" for line in lines)
        where, after, _ = patched.message(UPLOAD_REQUEST, payload)
        case(f"{what}: taken at the dispatch (0x27A72C)", where == TAKEN, hex(where))
        case(f"{what}: told to the movie in its order",
             patched.told == [(b"root.mission_line", line.encode()) for line in lines], patched.told)
        kept = {UC_X86_REG_EBX: MESSAGE, UC_X86_REG_ESI: CLIENT, UC_X86_REG_EDI: 0, UC_X86_REG_EBP: FRAME,
                UC_X86_REG_ESP: SP}
        case(f"{what}: callee-saved registers kept", all(after[reg] == kept[reg] for reg in KEPT))
        case(f"{what}: the message read to its end",
             patched.read(MESSAGE + 4) == MESSAGE + 0x100 + patched.read(MESSAGE + 8))
    for what, message, payload in (("an upload request", UPLOAD_REQUEST, b"\0"),
                                   ("an upload request for a tick", UPLOAD_REQUEST, b"\x01\x4d"),
                                   ("0xE5", SET_TIME, bytes(7))):
        want, got = stock.message(message, payload), patched.message(message, payload)
        case(f"{what}: on to the dispatcher (0x27A327), registers and memory as the original's",
             want == got and got[0] == DISPATCHED, hex(got[0]))
        case(f"{what}: the movie told nothing", not patched.told, patched.told)

    where, after, _ = patched.call(b"srp_mission_line", "L uk".encode())
    case("the panel's call: answered (0x233D73)", where == ANSWERED and after[UC_X86_REG_ESP] == SP, hex(where))
    want, got = stock.call(b"profile_changed", b"1"), patched.call(b"profile_changed", b"1")
    case("another call: on to the callback, registers and memory as the original's",
         want == got and got[0] == CALLED, hex(got[0]))
    print("all cases passed" if not failed else f"{failed} FAILED")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
