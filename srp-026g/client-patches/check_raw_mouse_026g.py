#!/usr/bin/env python3
"""Patch 270 (raw_mouse): the mouse read from Windows' raw input, its
DirectInput device never acquired (docs/notes/raw-mouse.md).

    python check_raw_mouse_026g.py <original survarium.exe>

The platform mouse's poll (mouse::execute 0x3B9680), set_exclusive
(0x3B9800) and on_activate (0x3B95B0) and the window procedure
(message_processor 0x181E0) run whole in the patched exe, on a made-up mouse
whose DirectInput device and whose user32 are stubs. kernel32's CreateFileA,
WriteFile and CloseHandle (the patches' log) record the lines.

With raw input (RegisterRawInputDevices taken):
1. the first poll registers the mouse's raw input for the mouse's window,
   once, says so, and hands the game a still mouse;
2. WM_INPUT packets go to DefWindowProcA as in the original exe; the next
   poll hands the game their sum and the buttons held, the one after it no
   movement and the same buttons; the mouse's last state (+14h) is the poll
   before, as execute keeps it;
3. set_exclusive(1) with the game in front keeps the cursor at the middle of
   the window's client area, returns 1 with the flag set; a poll tells the
   system again only when the system no longer has that clip;
4. WM_KILLFOCUS frees the cursor and lets go of the buttons; with another
   window in front a poll hands the game nothing and keeps no cursor;
5. set_exclusive(0) frees the cursor; a clip that is not ours is left alone;
6. on_activate returns as the original's; in none of the above is the device
   called (no Acquire, Unacquire, SetCooperativeLevel, GetDeviceState);
7. every function returns as the original's (ESP, the lock free, EBX ESI EDI
   EBP kept).

Refused (RegisterRawInputDevices fails): one line with the system's error,
then the poll, set_exclusive and on_activate make the original exe's device
calls and leave its mouse state.
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base

EXECUTE, SET_EXCLUSIVE, ON_ACTIVATE, MESSAGE_PROCESSOR = 0x3B9680, 0x3B9800, 0x3B95B0, 0x181E0
MOUSE_VTABLE = 0xA25518
# import slots (kernel32's, user32's delay-loaded DefWindowProcA) -> (name, stack arguments)
IMPORTS = {0x870118: ("GetCurrentThreadId", 0), 0x870048: ("CreateFileA", 7), 0x870108: ("WriteFile", 5),
           0x870040: ("CloseHandle", 1), 0x87003C: ("GetModuleHandleA", 1), 0x870084: ("GetProcAddress", 2),
           0x87005C: ("GetLastError", 0), 0xAEFF1C: ("DefWindowProcA", 4)}
DEVICE_SLOTS = {0x1C: ("Acquire", 1), 0x20: ("Unacquire", 1), 0x24: ("GetDeviceState", 3),
                0x34: ("SetCooperativeLevel", 3)}
USER32_EXPORTS = {"RegisterRawInputDevices": 3, "GetRawInputData": 5, "GetForegroundWindow": 0, "GetClientRect": 2,
                  "ClientToScreen": 2, "ClipCursor": 1, "GetClipCursor": 1, "GetSystemMetrics": 1}
DEVICE_CALLS = tuple(name for name, _ in DEVICE_SLOTS.values())

WM_KILLFOCUS, WM_INPUT = 0x08, 0xFF
DATA = 0x30000000
MOUSE, DEVICE, DEVICE_VTABLE = DATA, DATA + 0x1000, DATA + 0x2000
STUBS = DATA + 0x10000
RETURN = STUBS
IMPORT_STUBS, DEVICE_STUBS, USER32_STUBS = STUBS + 0x100, STUBS + 0x400, STUBS + 0x800
USER32, WINDOW, OTHER_WINDOW = 0x75000000, 0x00010042, 0x00020040
STACK = 0x21000000
KEPT = {UC_X86_REG_EBX: 0x0B0B0B0B, UC_X86_REG_ESI: 0x05050505, UC_X86_REG_EDI: 0x0E0E0E0E,
        UC_X86_REG_EBP: 0x0019FF00}
# the window's client area on the screen, and its middle pixel
ORIGIN, CLIENT = (100, 50), (1920, 1080)
MIDDLE = (ORIGIN[0] + CLIENT[0] // 2, ORIGIN[1] + CLIENT[1] // 2)
MIDDLE_RECT = (MIDDLE[0], MIDDLE[1], MIDDLE[0] + 1, MIDDLE[1] + 1)
DESKTOP = (0, 0, 2560, 1440)
ACCESS_DENIED = 5


def packet(x=0, y=0, buttons=0, data=0, flags=0):
    """A RAWINPUT of a mouse: its header (16 bytes), then a RAWMOUSE."""
    return (struct.pack("<IIII", 0, 40, 0x7001, 0)
            + struct.pack("<HHHHIiiI", flags, 0, buttons, data & 0xFFFF, 0, x, y, 0))


class Run:
    def __init__(self, data, registers=True):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(DATA, 0x20000, UC_PROT_ALL)
        emu.mem_map(STACK, 0x10000, UC_PROT_ALL)
        self.stubs, self.exports = {}, {}
        for i, (slot, (name, count)) in enumerate(sorted(IMPORTS.items())):
            self.stub_at(IMPORT_STUBS + 0x10 * i, name, count)
            self.word(slot, IMPORT_STUBS + 0x10 * i)
        for i, (slot, (name, count)) in enumerate(sorted(DEVICE_SLOTS.items())):
            self.stub_at(DEVICE_STUBS + 0x10 * i, name, count)
            self.word(DEVICE_VTABLE + slot, DEVICE_STUBS + 0x10 * i)
        for i, (name, count) in enumerate(sorted(USER32_EXPORTS.items())):
            self.stub_at(USER32_STUBS + 0x10 * i, name, count)
            self.exports[name] = USER32_STUBS + 0x10 * i
        emu.hook_add(UC_HOOK_CODE, self.done, begin=RETURN, end=RETURN)
        self.word(MOUSE, MOUSE_VTABLE)
        self.word(MOUSE + 0x24, WINDOW)
        self.word(MOUSE + 0x28, DEVICE)
        self.word(DEVICE, DEVICE_VTABLE)
        self.registers, self.front, self.clip, self.inputs = registers, WINDOW, None, {}
        self.calls, self.lines, self.polls = [], [], 0

    def stub_at(self, address, name, count):
        self.stubs[address] = (name, count)
        self.emu.hook_add(UC_HOOK_CODE, self.stub, begin=address, end=address)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def rect(self, at):
        return struct.unpack("<iiii", self.emu.mem_read(at, 16))

    def string(self, at):
        out = bytearray()
        while (b := self.emu.mem_read(at + len(out), 1)[0]) != 0:
            out.append(b)
        return out.decode()

    def stub(self, emu, address, size, _):
        name, count = self.stubs[address]
        sp = emu.reg_read(UC_X86_REG_ESP)
        args = [self.read(sp + 4 + 4 * i) for i in range(count)]
        result, record = 0, True
        if name == "GetCurrentThreadId":
            result, record = 1, False
        elif name == "CreateFileA":
            result, record = 0x1234, False
        elif name == "WriteFile":
            self.lines.append(bytes(emu.mem_read(args[1], args[2])).decode())
            self.word(args[3], args[2])
            result, record = 1, False
        elif name == "CloseHandle":
            result, record = 1, False
        elif name == "GetLastError":
            result, record = ACCESS_DENIED, False
        elif name == "GetModuleHandleA":
            result, record = (USER32 if self.string(args[0]).lower() == "user32.dll" else 0), False
        elif name == "GetProcAddress":
            result, record = (self.exports.get(self.string(args[1]), 0) if args[0] == USER32 else 0), False
        elif name == "RegisterRawInputDevices":
            page, usage, flags, target = struct.unpack("<HHII", emu.mem_read(args[0], 12))
            args = [(page, usage, flags, target), args[1], args[2]]
            result = int(self.registers)
        elif name == "GetForegroundWindow":
            result, record = self.front, False
        elif name == "GetClientRect":
            assert args[0] == WINDOW, args
            emu.mem_write(args[1], struct.pack("<iiii", 0, 0, *CLIENT))
            result, record = 1, False
        elif name == "ClientToScreen":
            assert args[0] == WINDOW, args
            x, y = struct.unpack("<ii", emu.mem_read(args[1], 8))
            emu.mem_write(args[1], struct.pack("<ii", x + ORIGIN[0], y + ORIGIN[1]))
            result, record = 1, False
        elif name == "GetClipCursor":
            emu.mem_write(args[0], struct.pack("<iiii", *(self.clip or DESKTOP)))
            result, record = 1, False
        elif name == "ClipCursor":
            self.clip = self.rect(args[0]) if args[0] else None
            args = [self.clip]
            result = 1
        elif name == "GetRawInputData":
            handle, command, buffer, size_at, header = args
            assert (command, header, self.read(size_at)) == (0x10000003, 16, 40), args
            emu.mem_write(buffer, self.inputs[handle])
            result, record = 40, False
        elif name == "GetSystemMetrics":
            result, record = {0: 1920, 1: 1080, 78: DESKTOP[2], 79: DESKTOP[3]}[args[0]], False
        elif name == "DefWindowProcA":
            result = 0xDEF
        elif name == "Acquire":
            result = self.acquires.pop(0)
        elif name == "GetDeviceState":
            result = self.reads.pop(0)
            if result == 0:
                emu.mem_write(args[2], bytes((self.polls * 7 + i) & 0xFF for i in range(0x14)))
            args = args[:2]
        if record:
            self.calls.append((name, *args))
        emu.reg_write(UC_X86_REG_EAX, result)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + 4 * count)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def done(self, emu, address, size, _):
        emu.emu_stop()

    def call(self, function, *stack, ecx=0, reads=(), acquires=()):
        """A function of the game with its stack arguments (it pops them):
        EAX, the calls it made and the lines it logged."""
        self.reads, self.acquires = list(reads), list(acquires)
        self.calls, self.lines = [], []
        sp = STACK + 0x8000
        self.word(sp, RETURN)
        for i, value in enumerate(stack):
            self.word(sp + 4 + 4 * i, value)
        for reg, value in KEPT.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ECX, ecx)
        self.emu.reg_write(UC_X86_REG_EAX, 0xA0A0A0A0)
        self.emu.reg_write(UC_X86_REG_EDX, 0xD0D0D0D0)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(function, 0, count=2000000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == RETURN
        assert self.emu.reg_read(UC_X86_REG_ESP) == sp + 4 + 4 * len(stack), "ret"
        for reg, value in KEPT.items():
            assert self.emu.reg_read(reg) == value, hex(reg)
        assert self.read(MOUSE + 0x30) == 0, "the mouse's lock released"
        assert not self.reads and not self.acquires, (self.reads, self.acquires)
        return self.emu.reg_read(UC_X86_REG_EAX), self.calls, self.lines

    def poll(self, **device):
        """One mouse::execute: its calls, its lines, the mouse's state
        (x, y, wheel, buttons) and its last state's bytes."""
        self.polls += 1
        _, calls, lines = self.call(EXECUTE, ecx=MOUSE, **device)
        x, y, wheel = struct.unpack("<iii", self.emu.mem_read(MOUSE + 4, 12))
        return calls, lines, (x, y, wheel, self.emu.mem_read(MOUSE + 0x10, 1)[0]), bytes(self.emu.mem_read(MOUSE + 0x14, 0x10))

    def now(self):
        return bytes(self.emu.mem_read(MOUSE + 4, 0x10))

    def set_exclusive(self, exclusive, **device):
        eax, calls, lines = self.call(SET_EXCLUSIVE, exclusive, ecx=MOUSE, **device)
        return eax & 0xFF, self.emu.mem_read(MOUSE + 0x34, 1)[0], calls, lines

    def message(self, message, wparam=0, lparam=0):
        return self.call(MESSAGE_PROCESSOR, WINDOW, message, wparam, lparam)

    def input(self, handle, raw):
        self.inputs[handle] = raw
        return self.message(WM_INPUT, 0, handle)


def raw_input(original, built):
    old, new = Run(original), Run(built)

    def none_of_the_device(calls):
        assert not [c for c in calls if c[0] in DEVICE_CALLS], calls

    calls, lines, state, _ = new.poll()
    assert calls == [("RegisterRawInputDevices", (1, 2, 0, WINDOW), 1, 12)], calls
    assert lines == ["srp: raw_mouse: the mouse is read from WM_INPUT\r\n"], lines
    assert state == (0, 0, 0, 0), state
    print("ok 1. the first poll registers the mouse's raw input for its window and says so")

    for handle, raw in ((0x501, packet(5, -3, buttons=0x1)), (0x502, packet(2, 1, buttons=0x400, data=120))):
        assert new.input(handle, raw) == old.input(handle, raw) == (0xDEF, [("DefWindowProcA", WINDOW, WM_INPUT, 0, handle)], [])
    before = new.now()
    calls, lines, state, last = new.poll()
    assert (calls, lines, state, last) == ([], [], (7, -2, 120, 0x01), before), (calls, lines, state, last)
    before = new.now()
    calls, lines, state, last = new.poll()
    assert (calls, lines, state, last) == ([], [], (0, 0, 0, 0x01), before), (calls, lines, state, last)
    new.input(0x503, packet(buttons=0x2 | 0x100))                # left up, the fifth down
    assert new.poll()[2] == (0, 0, 0, 0x10)
    new.input(0x504, packet(65535, 0, flags=1))                  # a pointer's place: nothing moved yet
    new.input(0x505, packet(32767, 65535, flags=1 | 2))          # then to the desktop's middle bottom
    assert new.poll()[2] == (DESKTOP[2] * 32767 // 65535 - 1920, DESKTOP[3] - 0, 0, 0x10), new.now()
    print("ok 2. WM_INPUT goes on to DefWindowProcA; a poll hands the game the packets' sum and the buttons held")

    al, flag, calls, lines = new.set_exclusive(1)
    assert (al, flag, calls, lines) == (1, 1, [("ClipCursor", MIDDLE_RECT)], []), (al, flag, calls, lines)
    assert new.poll()[0] == [], "the clip is the system's already"
    new.clip = None                                              # the system dropped it
    assert new.poll()[0] == [("ClipCursor", MIDDLE_RECT)]
    print("ok 3. set_exclusive(1) keeps the cursor at the window's middle; a poll tells the system again only when it lost it")

    new.input(0x506, packet(9, 9, buttons=0x1))
    passed_on = (0xDEF, [("DefWindowProcA", WINDOW, WM_KILLFOCUS, 0, 0)], [])
    assert old.message(WM_KILLFOCUS) == passed_on
    assert new.message(WM_KILLFOCUS) == (0xDEF, [("ClipCursor", None), passed_on[1][0]], [])
    assert new.message(WM_KILLFOCUS) == passed_on, "freed once: nothing more to free"
    assert new.clip is None
    new.front = OTHER_WINDOW
    new.input(0x507, packet(4, 4, buttons=0x4))
    calls, lines, state, _ = new.poll()
    assert (calls, lines, state) == ([], [], (0, 0, 0, 0)), (calls, state)
    print("ok 4. WM_KILLFOCUS frees the cursor and the buttons; another window in front: a poll hands the game nothing")

    new.front = WINDOW
    assert new.poll()[0] == [("ClipCursor", MIDDLE_RECT)], "in front again, still exclusive"
    al, flag, calls, lines = new.set_exclusive(0)
    assert (al, flag, calls, lines) == (1, 0, [("ClipCursor", None)], []), (al, flag, calls)
    new.set_exclusive(1)
    new.clip = (1, 2, 3, 4)                                      # another program's clip since
    assert new.set_exclusive(0)[2] == [], "a clip that is not ours is left"
    assert new.clip == (1, 2, 3, 4)
    print("ok 5. set_exclusive(0) frees the cursor; a clip that is not ours is left alone")

    eax, calls, lines = new.call(ON_ACTIVATE, ecx=MOUSE)
    assert (calls, lines) == ([], []), calls
    for calls in (new.poll()[0], new.set_exclusive(1)[2], new.set_exclusive(0)[2]):
        none_of_the_device(calls)
    print("ok 6. on_activate, set_exclusive and the poll never call the DirectInput device")


def refused(original, built):
    old, new = Run(original, registers=False), Run(built, registers=False)
    lost, taken = 0x8007001E, 0
    o, n = old.poll(reads=[lost, 0], acquires=[taken]), new.poll(reads=[lost, 0], acquires=[taken])
    assert n[1] == ["srp: raw_mouse: RegisterRawInputDevices refused, error 5: the mouse is DirectInput's\r\n"], n[1]
    assert [c for c in n[0] if c[0] != "RegisterRawInputDevices"] == o[0], (o[0], n[0])
    assert (n[2], n[3]) == (o[2], o[3]), "the mouse's state"
    o, n = old.set_exclusive(1, acquires=[taken]), new.set_exclusive(1, acquires=[taken])
    assert n[:3] == o[:3] and [c[0] for c in n[2]] == ["Unacquire", "SetCooperativeLevel", "Acquire"], (o, n)
    o, n = old.call(ON_ACTIVATE, ecx=MOUSE, acquires=[taken]), new.call(ON_ACTIVATE, ecx=MOUSE, acquires=[taken])
    assert n[1] == o[1] == [("Acquire", DEVICE)], (o, n)
    o, n = old.poll(reads=[0]), new.poll(reads=[0])
    assert n == o and n[0] == [("GetDeviceState", DEVICE, 0x14)], (o, n)
    print("ok refused: one line with the system's error, then the original exe's device calls and mouse state")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    raw_input(original, bytes(built))
    refused(original, bytes(built))
    print("ok every call returned as the original's (ESP, the mouse's lock free, EBX ESI EDI EBP kept)")


if __name__ == "__main__":
    main()
