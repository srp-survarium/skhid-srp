#!/usr/bin/env python3
"""Patch 271 (raw_mouse): the mouse read from Windows' raw input, its
DirectInput device never acquired (docs/notes/raw-mouse.md).

    python check_raw_mouse_026g.py <original survarium.exe>

The platform mouse's poll (mouse::execute 0x3B9680), set_exclusive
(0x3B9800) and on_activate (0x3B95B0) and the window procedure
(message_processor 0x181E0) run whole in the patched exe, on a made-up mouse
whose DirectInput device and whose user32 are stubs: a message-only window
with a queue of WM_INPUT, the window in front, the cursor's clip.
kernel32's CreateFileA, WriteFile and CloseHandle (the patches' log) record
the lines.

With raw input:
1. the first poll makes a message-only window (class "Message" under
   HWND_MESSAGE), registers the mouse's raw input for it, once, says so and
   that the game is in front, and hands the game a still mouse;
2. a poll takes every packet of that window's queue, while GetQueueStatus
   says a raw input is queued: GetRawInputBuffer's blocks (WOW64's records
   here) and hands the game the packets' sum and the buttons held, the one
   after it no movement and the same buttons, no PeekMessageW; the first
   packet is said once; the mouse's last state (+14h) is the poll before, as execute
   keeps it; a WM_INPUT of the game's own window passes as in the original;
3. set_exclusive(1) with the game in front and no cursor of the match's
   keeps the cursor on the middle pixel of the window's client area, returns
   1 with the flag set, and lets go of the packets that came before it; a
   poll tells the system again only when the system no longer has that clip;
4. WM_KILLFOCUS frees the cursor and lets go of the buttons; with another
   window in front a poll says so once, takes the packets and hands the game
   nothing, and leaves the system's clip alone (another program's then, the
   same as ours or not: Windows drops a clip when the window in front
   changes, and WM_KILLFOCUS frees ours); a clip told in a poll during which
   another window came in front is taken back at once; a clip the system did
   not take (GetClipCursor not what ClipCursor could make of it) is asked
   again at the next poll;
5. in front again is said once; set_exclusive(0) frees the cursor; a wider
   clip (another program's) is left alone;
6. on_activate returns as the original's and lets go of what came before it;
   in none of the above is the device called (no Acquire, Unacquire,
   SetCooperativeLevel, GetDeviceState);
7. a match's own cursor, in the game's static game (0xA96848: its world's
   +D4h active, the hud's +2DCh cursor shown, the main menu's +44h shown):
   the game puts it at the client area's middle and reads it back from the
   system's (mouse_helper::set_cursor_position 0x29A680 and
   get_cursor_position 0x25E4B0, whole, in a window with a frame), the
   system's cursor kept in the clip as Windows keeps it. While playing it is
   pinned: the mouse moves it nowhere. The engine centres it while it is
   still pinned (show_cursor runs between two polls), the next poll confines
   it to the client area, the first move starts where it was shown, and the
   mouse moves it over the client area and no further, as in the original
   exe (the pin had kept it at the middle: the 2026-12-02 report); the game's
   point is the frame's width right of and below the system's
   (window_origin 0x29A6F0 ignores the frame, a stock imprecision), so a
   strip that wide along the client's top and left is not reached in a
   window. The hud's cursor hidden pins it again at the next poll, the menu
   shown confines it, the menu over the lobby (the world not active) and a
   hud flag a match left do not; set_exclusive(1) with a cursor shown
   confines at once; a confined window moved partly off the screen, scaled:
   told once, what the system made of it is ours, and WM_KILLFOCUS frees it;
8. a poll on another thread than raw input was asked on frees the cursor,
   says so, and makes the original exe's device calls from then on;
9. the log's cursor lines (kept apart from the other lines above): where
   the cursor is wanted at each change with the game's three bytes, a clip
   the system lost and told again, where the game puts the cursor
   (set_cursor_position, hook cursor.set);
10. a ClipCursor that fails leaves the state as it was: pinned to confined
   refused is asked again at the next poll (the pin still held is not taken
   for the client area's), confined to pinned refused keeps the client
   area's clip ours and WM_KILLFOCUS still frees it;
11. at most 40 lines a run of where the cursor is wanted and of a clip told
   again, then one saying so (the buttons' lines and the game's puts have
   40 of their own); WM_SETFOCUS (passed on as in the original) and
   WM_KILLFOCUS let go of the buttons, and the buttons a poll hands the
   game while a match's cursor is shown are in the log at each change;
12. a flood (up to 1200 packets a poll, a 150 ms frame of an 8000 Hz mouse):
   GetRawInputBuffer in WOW64's layout and a 32-bit Windows' (85 or 102
   reports a call, no PeekMessageW) and, after the system refuses a block
   (one line, with GetLastError's value), the WM_INPUT one at a time take
   the same packets in the same polls and hand the game the same sums and
   buttons; a full block is followed by another call whatever the queue's
   bits say (a queue whose bits read clear after any block: the same
   packets in the same polls, and a line); a record of neither layout: one
   line with its type, size and offset and the block's count, then a
   WM_INPUT at a time;
13. the log names the window in front (its class, the game's own or another
   program's) or says there is none;
14. the system's buttons (GetAsyncKeyState) apart from raw input's for three
   polls after they were the same: one line a stretch with the packets so
   far, the polls since the last and who the mouse's raw input is
   registered for; none after a focus message or a click that brought the
   game in front;
15. a clip the system takes and makes another rectangle of is said once;
16. SKHID_MOUSE=messages takes a WM_INPUT at a time from the start,
   SKHID_MOUSE=directinput makes the original exe's device calls;
17. pinned with no button of the mouse held, its raw input is registered
   with RIDEV_NOLEGACY | RIDEV_CAPTUREMOUSE (after the clip); with flags 0
   again before the cursor is confined or freed, at WM_KILLFOCUS, with
   another window in front (the game's own too), and around a clip the
   system lost;
18. the system refusing that registration: one line with its error, flags 0
   kept, not asked again;
19. every function returns as the original's (ESP, the lock free, EBX ESI EDI
   EBP kept).

Refused (no window made, RegisterRawInputDevices fails, or the game on one
core, whose polling thread pumps its window's messages and would take the
packets with them): one line, then the poll, set_exclusive and on_activate
make the original exe's device calls and leave its mouse state.
"""
import random
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base

EXECUTE, SET_EXCLUSIVE, ON_ACTIVATE, MESSAGE_PROCESSOR = 0x3B9680, 0x3B9800, 0x3B95B0, 0x181E0
CURSOR_READ, CURSOR_SET = 0x25E4B0, 0x29A680   # mouse_helper::get_cursor_position, set_cursor_position
MOUSE_VTABLE = 0xA25518
# import slots (kernel32's, user32's delay-loaded DefWindowProcA) -> (name, stack arguments)
IMPORTS = {0x870118: ("GetCurrentThreadId", 0), 0x870048: ("CreateFileA", 7), 0x870108: ("WriteFile", 5),
           0x870040: ("CloseHandle", 1), 0x87003C: ("GetModuleHandleA", 1), 0x870084: ("GetProcAddress", 2),
           0x87005C: ("GetLastError", 0), 0xAEFF1C: ("DefWindowProcA", 4), 0xAEFEB4: ("GetCursorPos", 1),
           0xAEFEB0: ("SetCursorPos", 2), 0xAEFEC8: ("GetWindowRect", 2), 0xAEFF04: ("GetSystemMetrics", 1),
           0x8701B4: ("GetEnvironmentVariableA", 3), 0x8701B8: ("GetCurrentProcessId", 0)}
DEVICE_SLOTS = {0x1C: ("Acquire", 1), 0x20: ("Unacquire", 1), 0x24: ("GetDeviceState", 3),
                0x34: ("SetCooperativeLevel", 3)}
USER32_EXPORTS = {"RegisterRawInputDevices": 3, "GetRawInputData": 5, "GetForegroundWindow": 0, "GetClientRect": 2,
                  "ClientToScreen": 2, "ClipCursor": 1, "GetClipCursor": 1, "GetSystemMetrics": 1,
                  "CreateWindowExA": 12, "PeekMessageW": 5, "DefWindowProcA": 4, "GetWindowThreadProcessId": 2,
                  "GetQueueStatus": 1, "GetRawInputBuffer": 3, "GetClassNameA": 3, "GetAsyncKeyState": 1,
                  "GetRegisteredRawInputDevices": 3}
DEVICE_CALLS = tuple(name for name, _ in DEVICE_SLOTS.values())

WM_SETFOCUS, WM_KILLFOCUS, WM_INPUT = 0x07, 0x08, 0xFF
QS_RAWINPUT = 0x400
DATA = 0x30000000
MOUSE, DEVICE, DEVICE_VTABLE = DATA, DATA + 0x1000, DATA + 0x2000
HELPER, HELPER_LINK, OUTPUT_WINDOW, OUT = DATA + 0x3000, DATA + 0x3100, DATA + 0x4000, DATA + 0x5000
GAME = 0xA96848                                  # the static game: its world +18h, the hud world +1FCh, the menu +57F4h
WORLD_ACTIVE, CURSOR_SHOWN, MENU_SHOWN = GAME + 0x18 + 0xD4, GAME + 0x18 + 0x1FC + 0x2DC, GAME + 0x57F4 + 0x44
STUBS = DATA + 0x10000
RETURN = STUBS
IMPORT_STUBS, DEVICE_STUBS, USER32_STUBS = STUBS + 0x100, STUBS + 0x400, STUBS + 0x800
USER32, WINDOW, OTHER_WINDOW, INBOX = 0x75000000, 0x00010042, 0x00020040, 0x00030077
PROCESS, OTHER_PROCESS = 4242, 777
# a window's class and its process: the game's, the inbox, another program's, a second window of the game's
OWN_WINDOW = 0x00040044
WINDOWS = {WINDOW: ("VostokWindow", PROCESS), INBOX: ("Message", PROCESS), OTHER_WINDOW: ("Shell_TrayWnd", OTHER_PROCESS),
           OWN_WINDOW: ("DIEmWin", PROCESS)}
KEYS = {1: 0, 2: 1, 4: 2, 5: 3, 6: 4}             # VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2
HWND_MESSAGE = 0xFFFFFFFD
MADE = ("CreateWindowExA", 0, "Message", 0, 0, 0, 0, 0, 0, HWND_MESSAGE, 0, 0, 0)
REGISTERED = ("RegisterRawInputDevices", (1, 2, 0, INBOX), 1, 12)
STACK = 0x21000000
KEPT = {UC_X86_REG_EBX: 0x0B0B0B0B, UC_X86_REG_ESI: 0x05050505, UC_X86_REG_EDI: 0x0E0E0E0E,
        UC_X86_REG_EBP: 0x0019FF00}
# the window's client area on the screen, its caption's height
# and its frame's width (the engine's window_origin 0x29A6F0 takes the window's
# corner and the caption, not the frame: the game's point is the frame's width
# right of and below the system's)
ORIGIN, CLIENT, CAPTION, FRAME = (100, 50), (1920, 1080), 23, 3
CLIENT_RECT = (ORIGIN[0], ORIGIN[1], ORIGIN[0] + CLIENT[0], ORIGIN[1] + CLIENT[1])
MIDDLE = (ORIGIN[0] + CLIENT[0] // 2, ORIGIN[1] + CLIENT[1] // 2)
MIDDLE_RECT = (MIDDLE[0], MIDDLE[1], MIDDLE[0] + 1, MIDDLE[1] + 1)
DESKTOP = (0, 0, 2560, 1440)


def cut(rect, scaled):
    """The clip the system holds for `rect`: on its screen; a scaled screen's
    rounding a pixel off."""
    left, top = max(rect[0], DESKTOP[0]), max(rect[1], DESKTOP[1])
    right, bottom = min(rect[2], DESKTOP[2]), min(rect[3], DESKTOP[3])
    return (left - 1, top, right + 1, bottom + 1) if scaled else (left, top, right, bottom)
ACCESS_DENIED = 5
# the cursor's lines: where it is wanted, a clip told again, the game putting it
NOTE = tuple("srp: raw_mouse: " + start for start in
             ("the cursor ", "the system lost the clip", "the game put the cursor", "no more lines of the cursor",
              "the buttons held", "the mouse's clicks raw input's alone"))
ALONE = 0x30 | 0x200                              # RIDEV_NOLEGACY | RIDEV_CAPTUREMOUSE
ALONE_LINE = ("srp: raw_mouse: the mouse's clicks raw input's alone while the cursor is pinned "
              "(no message of the mouse, no click puts a window in front)\r\n")


def packet(x=0, y=0, buttons=0, data=0, flags=0):
    """A RAWINPUT of a mouse: its header (16 bytes), then a RAWMOUSE."""
    return (struct.pack("<IIII", 0, 40, 0x7001, 0)
            + struct.pack("<HHHHIiiI", flags, 0, buttons, data & 0xFFFF, 0, x, y, 0))


class Run:
    def __init__(self, data, registers=True, windows=True, cores=2, layout="wow64", env=None, lying_bits=False,
                 alone=True):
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
        self.registers, self.windows, self.front, self.clip = registers, windows, WINDOW, None
        # the window's client corner on the screen, a scaled screen, the system's cursor
        self.origin, self.scaled, self.cursor = ORIGIN, False, (0, 0)
        # the windows in front at the next GetForegroundWindow calls; ClipCursor refused
        self.fronts, self.refuse = [], False
        # the polling thread is 1; the game's window is the main thread's, the same with one core
        self.inputs, self.queue, self.thread, self.main = {}, [], 1, 5 if cores > 1 else 1
        self.status_reads, self.peeks = 0, 0
        # GetRawInputBuffer's records: WOW64's (48 bytes) or a 32-bit Windows' (40); "refused": -1
        self.layout, self.buffer_calls = layout, 0
        self.calls, self.lines, self.polls = [], [], 0
        self.notes = []                  # the cursor's lines of the log, kept apart from the others
        # the process's environment; the buttons the system holds (a packet's
        # presses and releases, as the mouse's own); who the mouse's raw input
        # is registered for; a queue whose bits read clear after a block was
        # taken, until the next packet comes
        self.env, self.system, self.target = env or {}, 0, None
        self.lying_bits, self.bits_clear = lying_bits, False
        self.made = None                 # what the system makes of any clip told, when not the clip
        # the mouse's registration: its flags now, whether the system takes ALONE, and what the
        # system was told after the first registration, clips among them, in order
        self.flags, self.alone, self.told = None, alone, []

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
            result, record = self.thread, False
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
        elif name == "GetWindowThreadProcessId":
            if args[1]:
                self.word(args[1], WINDOWS[args[0]][1])
            else:
                assert args == [WINDOW, 0], args
            result, record = self.main, False
        elif name == "GetCurrentProcessId":
            result, record = PROCESS, False
        elif name == "GetEnvironmentVariableA":
            value = self.env.get(self.string(args[0]), "").encode()
            if value and len(value) < args[2]:
                emu.mem_write(args[1], value + b"\0")
            result, record = len(value) + (1 if len(value) >= args[2] else 0) if value else 0, False
        elif name == "GetClassNameA":
            text = WINDOWS[args[0]][0].encode()[:args[2] - 1]
            emu.mem_write(args[1], text + b"\0")
            result, record = len(text), False
        elif name == "GetAsyncKeyState":
            result, record = (0xFFFF8000 if self.system >> KEYS[args[0]] & 1 else 0), False
        elif name == "GetRegisteredRawInputDevices":
            assert args[2] == 12 and self.read(args[1]) >= 2, args
            devices = [(1, 6, 0x100, OWN_WINDOW)] + ([(1, 2, 0, self.target)] if self.target is not None else [])
            for i, device in enumerate(devices):
                emu.mem_write(args[0] + 12 * i, struct.pack("<HHII", *device))
            result, record = len(devices), False
        elif name == "CreateWindowExA":
            args[1] = self.string(args[1])
            result = INBOX if self.windows else 0
        elif name == "GetQueueStatus":
            assert args == [QS_RAWINPUT], args
            assert self.thread == 1, "the inbox's queue is its thread's"
            result, record = (QS_RAWINPUT << 16 if self.queue and not self.bits_clear else 0), False
            self.status_reads += 1
        elif name == "PeekMessageW":
            assert args[1:] == [INBOX, WM_INPUT, WM_INPUT, 1], args
            assert self.thread == 1, "the inbox's queue is its thread's"
            result, record = int(bool(self.queue)), False
            self.peeks += 1
            if self.queue:
                emu.mem_write(args[0], struct.pack("<7I", INBOX, WM_INPUT, 0, self.queue.pop(0), 0, 0, 0))
        elif name == "RegisterRawInputDevices":
            page, usage, flags, target = struct.unpack("<HHII", emu.mem_read(args[0], 12))
            args = [(page, usage, flags, target), args[1], args[2]]
            assert (page, usage, target, args[1], args[2]) == (1, 2, INBOX, 1, 12) and flags in (0, ALONE), args
            record = self.flags is None and not self.told       # the first: the inbox's; the rest in `told`
            if not record:
                self.told.append(("register", flags))
            result = int(self.registers and (self.alone or not flags))
            if result:
                self.target, self.flags = target, flags
        elif name == "GetForegroundWindow":
            result, record = (self.fronts.pop(0) if self.fronts else self.front), False
        elif name == "GetClientRect":
            assert args[0] == WINDOW, args
            emu.mem_write(args[1], struct.pack("<iiii", 0, 0, *CLIENT))
            result, record = 1, False
        elif name == "ClientToScreen":
            assert args[0] == WINDOW, args
            x, y = struct.unpack("<ii", emu.mem_read(args[1], 8))
            emu.mem_write(args[1], struct.pack("<ii", x + self.origin[0], y + self.origin[1]))
            result, record = 1, False
        elif name == "GetClipCursor":
            emu.mem_write(args[0], struct.pack("<iiii", *(self.clip or DESKTOP)))
            result, record = 1, False
        elif name == "ClipCursor":
            asked = self.rect(args[0]) if args[0] else None
            refused = self.refuse and asked is not None          # a clip refused, its release not
            if not refused:
                self.clip = asked and (self.made or cut(asked, self.scaled))
            args = [asked]
            self.told.append(("clip", asked))
            self.move(0, 0)
            result = 0 if refused else 1
        elif name == "GetCursorPos":
            emu.mem_write(args[0], struct.pack("<ii", *self.cursor))
            result, record = 1, False
        elif name == "SetCursorPos":
            args = list(struct.unpack("<ii", struct.pack("<II", *args)))
            self.cursor = tuple(args)
            self.move(0, 0)
            result = 1
        elif name == "GetWindowRect":
            assert args[0] == WINDOW, args
            x, y = self.origin
            emu.mem_write(args[1], struct.pack("<iiii", x - FRAME, y - CAPTION - FRAME, x + CLIENT[0] + FRAME,
                                               y + CLIENT[1] + FRAME))
            result, record = 1, False
        elif name == "GetRawInputData":
            handle, command, buffer, size_at, header = args
            assert (command, header, self.read(size_at)) == (0x10000003, 16, 40), args
            emu.mem_write(buffer, self.inputs[handle])
            result, record = 40, False
        elif name == "GetSystemMetrics":
            result, record = {0: 1920, 1: 1080, 4: CAPTION, 78: DESKTOP[2], 79: DESKTOP[3]}[args[0]], False
        elif name == "DefWindowProcA":
            result = 0xDEF
            if args[:2] == [INBOX, WM_INPUT]:            # a packet taken from the queue
                record = False
                self.calls.append(("taken", args[3]))
        elif name == "GetRawInputBuffer":
            buffer, size_at, header = args
            assert header == 16 and buffer % 8 == 0, args
            assert self.thread == 1, "the inbox's queue is its thread's"
            self.buffer_calls += 1
            record = False
            if self.layout == "refused":
                result = 0xFFFFFFFF
            else:
                size = 48 if self.layout in ("wow64", "malformed") else 40
                # Windows wants a byte more than a record's size to write it
                fit = min(len(self.queue), (self.read(size_at) - 1) // size)
                self.bits_clear = self.lying_bits and fit > 0
                for i, handle in enumerate(self.queue[:fit]):
                    raw = self.inputs[handle]
                    rec = raw if size == 40 else raw[:4] + struct.pack("<I", 48) + b"\xAA" * 8 + b"\xBB" * 8 + raw[16:]
                    if self.layout == "malformed" and i == 2:      # the third record a mouse's of 44 bytes
                        rec = rec[:4] + struct.pack("<I", 44) + rec[8:]
                    emu.mem_write(buffer + size * i, rec)
                    self.calls.append(("taken", handle))
                del self.queue[:fit]
                result = fit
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

    def move(self, x, y):
        """The mouse moves the system's cursor by (x, y): Windows keeps it in
        the clip."""
        left, top, right, bottom = self.clip or DESKTOP
        self.cursor = (min(max(self.cursor[0] + x, left), right - 1), min(max(self.cursor[1] + y, top), bottom - 1))

    def done(self, emu, address, size, _):
        emu.emu_stop()

    def call(self, function, *stack, ecx=0, edi=KEPT[UC_X86_REG_EDI], reads=(), acquires=()):
        """A function of the game with its stack arguments (it pops them):
        EAX, the calls it made and the lines it logged."""
        self.reads, self.acquires = list(reads), list(acquires)
        self.calls, self.lines = [], []
        sp = STACK + 0x8000
        self.word(sp, RETURN)
        for i, value in enumerate(stack):
            self.word(sp + 4 + 4 * i, value)
        kept = {**KEPT, UC_X86_REG_EDI: edi}
        for reg, value in kept.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ECX, ecx)
        self.emu.reg_write(UC_X86_REG_EAX, 0xA0A0A0A0)
        self.emu.reg_write(UC_X86_REG_EDX, 0xD0D0D0D0)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(function, 0, count=2000000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == RETURN
        assert self.emu.reg_read(UC_X86_REG_ESP) == sp + 4 + 4 * len(stack), "ret"
        for reg, value in kept.items():
            assert self.emu.reg_read(reg) == value, hex(reg)
        assert self.read(MOUSE + 0x30) == 0, "the mouse's lock released"
        assert not self.reads and not self.acquires, (self.reads, self.acquires)
        notes = [line for line in self.lines if line.startswith(NOTE)]
        self.notes += notes
        return self.emu.reg_read(UC_X86_REG_EAX), self.calls, [line for line in self.lines if line not in notes]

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

    def game_cursor(self, at=None):
        """The game's cursor in the client area as a match's menu takes it
        (get_cursor_position), after the game put it `at` (set_cursor_position)
        if given; a window's output window of the client's size."""
        self.word(HELPER + 4, HELPER_LINK)
        self.word(HELPER_LINK, OUTPUT_WINDOW)
        self.emu.mem_write(HELPER + 8, b"\0")
        self.word(OUTPUT_WINDOW + 0x108, CLIENT[0])
        self.word(OUTPUT_WINDOW + 0x10C, CLIENT[1])
        self.word(OUTPUT_WINDOW + 0x110, WINDOW)
        self.emu.mem_write(OUTPUT_WINDOW + 0x114, b"\1")
        if at is not None:
            # window_origin: the window's corner (less the frame) and the caption
            put = (at[0] + self.origin[0] - FRAME, at[1] + self.origin[1] - FRAME)
            assert self.call(CURSOR_SET, *at, edi=HELPER)[1] == [("SetCursorPos", *put)]
        assert self.call(CURSOR_READ, OUT, OUT + 4, ecx=HELPER)[1] == []
        return struct.unpack("<ii", self.emu.mem_read(OUT, 8))

    def seen(self):
        """The game's point for the system's cursor: window_origin's, clamped
        to the output window's size as get_cursor_position does."""
        return tuple(min(max(self.cursor[i] - self.origin[i] + FRAME, 0), CLIENT[i]) for i in (0, 1))

    def show(self, active=1, hud=0, menu=0):
        """The game's bytes: the game world the active scene, the hud's
        cursor shown, the main menu shown."""
        for at, value in ((WORLD_ACTIVE, active), (CURSOR_SHOWN, hud), (MENU_SHOWN, menu)):
            self.emu.mem_write(at, bytes([value]))

    def message(self, message, wparam=0, lparam=0):
        return self.call(MESSAGE_PROCESSOR, WINDOW, message, wparam, lparam)

    def input(self, handle, raw):
        """A packet of the mouse posted to the inbox: its taking (a block of
        GetRawInputBuffer's, or the DefWindowProcA of its WM_INPUT)."""
        self.inputs[handle] = raw
        self.queue.append(handle)
        self.bits_clear = False
        flags = struct.unpack_from("<H", raw, 20)[0]
        for button in range(5):
            if flags >> 2 * button & 1:
                self.system |= 1 << button
            if flags >> 2 * button + 1 & 1:
                self.system &= ~(1 << button)
        return ("taken", handle)


def raw_input(original, built):
    old, new = Run(original), Run(built)
    said = lambda text: ["srp: raw_mouse: " + text + "\r\n"]

    def none_of_the_device(calls):
        assert not [c for c in calls if c[0] in DEVICE_CALLS], calls

    calls, lines, state, _ = new.poll()
    assert calls == [MADE, REGISTERED], calls
    assert lines == said("the mouse is read from raw input") + said("the game in front"), lines
    assert state == (0, 0, 0, 0), state
    print("ok 1. the first poll makes a message-only window, registers the mouse's raw input for it and says so")

    taken = [new.input(0x501, packet(5, -3, buttons=0x1)), new.input(0x502, packet(2, 1, buttons=0x400, data=120))]
    before = new.now()
    calls, lines, state, last = new.poll()
    assert (calls, lines, state, last) == (taken, said("the first packet of the mouse"), (7, -2, 120, 0x01), before), (calls, lines, state)
    peeks, reads = new.peeks, new.status_reads
    before = new.now()
    calls, lines, state, last = new.poll()
    assert (calls, lines, state, last) == ([], [], (0, 0, 0, 0x01), before), (calls, lines, state, last)
    assert new.status_reads > reads and new.peeks == peeks, "an empty queue's bits say so: no PeekMessageW"
    new.input(0x503, packet(buttons=0x2 | 0x100))                # left up, the fifth down
    assert new.poll()[1:3] == ([], (0, 0, 0, 0x10))
    new.input(0x504, packet(65535, 0, flags=1))                  # a pointer's place: nothing moved yet
    new.input(0x505, packet(32767, 65535, flags=1 | 2))          # then to the desktop's middle bottom
    assert new.poll()[2] == (DESKTOP[2] * 32767 // 65535 - 1920, DESKTOP[3] - 0, 0, 0x10), new.now()
    new.inputs[0x5FF] = packet(1, 1)
    passed_on = (0xDEF, [("DefWindowProcA", WINDOW, WM_INPUT, 0, 0x5FF)], [])
    assert new.message(WM_INPUT, 0, 0x5FF) == old.message(WM_INPUT, 0, 0x5FF) == passed_on
    print("ok 2. a poll takes the inbox's packets: their sum and the buttons held; the game's own window's WM_INPUT as the original")

    stale = new.input(0x506, packet(40, 40, buttons=0x4))
    al, flag, calls, lines = new.set_exclusive(1)
    assert (al, flag, calls, lines) == (1, 1, [stale, ("ClipCursor", MIDDLE_RECT)], []), (al, flag, calls, lines)
    assert new.poll()[::2] == ([], (0, 0, 0, 0)), "what came before the level is let go; the clip is the system's already"
    new.show()                                                   # a match, no cursor of its own: play
    assert new.poll()[0] == []
    new.clip = None                                              # the system dropped it
    assert new.poll()[0] == [("ClipCursor", MIDDLE_RECT)]
    print("ok 3. set_exclusive(1) pins the cursor at the window's middle while playing and lets go of what came; a poll tells the system again only when it lost the clip")

    taken = [new.input(0x507, packet(9, 9, buttons=0x1))]
    assert new.poll()[::2] == (taken, (9, 9, 0, 0x01))
    passed_on = (0xDEF, [("DefWindowProcA", WINDOW, WM_KILLFOCUS, 0, 0)], [])
    assert old.message(WM_KILLFOCUS) == passed_on
    assert new.message(WM_KILLFOCUS) == (0xDEF, [("ClipCursor", None), passed_on[1][0]], []), "the pin freed"
    assert new.message(WM_KILLFOCUS) == passed_on, "freed once: nothing more to free"
    assert new.clip is None
    new.front = OTHER_WINDOW
    taken = [new.input(0x508, packet(4, 4, buttons=0x4))]
    calls, lines, state, _ = new.poll()
    assert (calls, lines, state) == (taken, said("another window in front (class Shell_TrayWnd, another program's): no mouse input, 8 packets so far"), (0, 0, 0, 0)), (calls, lines, state)
    assert new.poll()[:3] == ([], [], (0, 0, 0, 0)), "said once"
    new.front = WINDOW
    assert new.poll()[0] == [("ClipCursor", MIDDLE_RECT)]
    new.front = OTHER_WINDOW                                     # Alt+Tab to a program that clips the same pixel
    assert new.poll()[0] == [] and new.clip == MIDDLE_RECT, "a poll behind leaves the system's clip alone"
    assert new.message(WM_KILLFOCUS)[1][0] == ("ClipCursor", None), "WM_KILLFOCUS frees ours"
    new.front, new.fronts = WINDOW, [WINDOW, OTHER_WINDOW]       # another window came in front during the poll
    calls = new.poll()[0]
    assert calls == [("ClipCursor", MIDDLE_RECT), ("ClipCursor", None)] and new.clip is None, calls
    new.refuse = True                                            # a clip the system did not take
    assert new.poll()[0] == [("ClipCursor", MIDDLE_RECT)] and new.clip is None
    assert new.poll()[0] == [("ClipCursor", MIDDLE_RECT)], "asked again"
    new.refuse = False
    assert new.poll()[0] == [("ClipCursor", MIDDLE_RECT)] and new.poll()[0] == []
    new.message(WM_KILLFOCUS)
    new.front = OTHER_WINDOW
    assert new.poll()[0] == []
    print("ok 4. WM_KILLFOCUS frees the cursor and the buttons; another window in front: said once, a poll hands the game nothing and leaves the system's clip alone; a clip told as another window came in front is taken back; a refused clip is asked again")

    new.front = WINDOW
    calls, lines, _, _ = new.poll()
    assert (calls, lines) == ([("ClipCursor", MIDDLE_RECT)], said("the game in front")), (calls, lines)
    al, flag, calls, lines = new.set_exclusive(0)
    assert (al, flag, calls, lines) == (1, 0, [("ClipCursor", None)], []), (al, flag, calls)
    new.set_exclusive(1)
    new.clip = (0, 0, 800, 600)                                  # another program's clip since
    assert new.set_exclusive(0)[2] == [], "a clip that is not ours is left"
    assert new.clip == (0, 0, 800, 600)
    print("ok 5. in front again is said once; set_exclusive(0) frees the cursor; another program's clip is left alone")

    stale = new.input(0x509, packet(70, 70, buttons=0x1))
    eax, calls, lines = new.call(ON_ACTIVATE, ecx=MOUSE)
    assert (calls, lines) == ([stale], []), calls
    assert new.poll()[2] == (0, 0, 0, 0), "what came before on_activate is let go"
    for calls in (new.poll()[0], new.set_exclusive(1)[2], new.set_exclusive(0)[2]):
        none_of_the_device(calls)
    print("ok 6. on_activate lets go of what came; it, set_exclusive and the poll never call the DirectInput device")

    old.set_exclusive(1, acquires=[0])
    assert new.set_exclusive(1)[2] == [("ClipCursor", MIDDLE_RECT)]
    middle = (CLIENT[0] // 2, CLIENT[1] // 2)
    new.move(300, 300)
    assert new.cursor == MIDDLE and new.game_cursor() == new.seen(), "pinned while playing: the mouse moves it nowhere"
    for run in (old, new):                                       # the original's stub device clips nothing
        run.show(hud=1)                                          # show_cursor: +2DCh, then the centring
        start = run.game_cursor(middle)
        assert start == run.seen() == (middle if run is old else (middle[0] + FRAME, middle[1] + FRAME)), start
        if run is new:                                           # put at the pin: the client's true middle
            assert run.poll()[0] == [("ClipCursor", CLIENT_RECT)], "the next poll confines it"
            assert run.cursor == MIDDLE and run.game_cursor() == start, "the first move starts where it was shown"
        run.move(300, -200)
        assert run.game_cursor() == (start[0] + 300, start[1] - 200), "the mouse moves it"
    new.move(-5000, -5000)
    assert new.cursor == ORIGIN and new.game_cursor() == (FRAME, FRAME), "the client's corner: the frame's strip unreached"
    new.move(5000, 5000)
    assert new.cursor == (CLIENT_RECT[2] - 1, CLIENT_RECT[3] - 1) and new.game_cursor() == CLIENT, "the system's cursor in the client area"
    new.show(hud=0)                                              # the cursor hidden: play again
    assert new.poll()[0] == [("ClipCursor", MIDDLE_RECT)] and new.cursor == MIDDLE
    new.show(menu=1)                                             # Esc: the main menu over the match
    assert new.poll()[0] == [("ClipCursor", CLIENT_RECT)]
    new.move(-400, 100)
    assert new.game_cursor() == (middle[0] + FRAME - 400, middle[1] + FRAME + 100), "the menu's cursor moves"
    new.show(active=0, menu=1)                                   # the menu over the lobby: its cursor moves by counts
    assert new.poll()[0] == [("ClipCursor", MIDDLE_RECT)]
    new.show(active=0, hud=1)                                    # a hud flag a match left: not the lobby's
    assert new.poll()[0] == []
    new.show(hud=1)
    assert new.set_exclusive(1)[2] == [("ClipCursor", CLIENT_RECT)], "set_exclusive with a cursor shown confines at once"
    new.origin, new.scaled = (1000, 600), True                   # the window moved, partly off the screen; scaled
    moved = (1000, 600, 1000 + CLIENT[0], 600 + CLIENT[1])
    assert new.poll()[0] == [("ClipCursor", moved)] and new.clip == (999, 600, 2561, 1441), new.clip
    assert new.poll()[0] == [], "what the system made of the clip is ours"
    assert new.message(WM_KILLFOCUS)[1][0] == ("ClipCursor", None) and new.clip is None, "the cut, rounded clip freed"
    new.origin, new.scaled = ORIGIN, False
    assert new.poll()[0] == [("ClipCursor", CLIENT_RECT)]
    new.show(hud=0)
    assert new.poll()[0] == [("ClipCursor", MIDDLE_RECT)]
    print("ok 7. pinned while playing; a match's own cursor (the hud's, the main menu's) confined at the next poll, starting where the engine centred it, moved by the mouse over the client area (the frame's strip at its top and left unreached, as window_origin ignores the frame); pinned again when hidden, and over the lobby; the cut, rounded clip freed at WM_KILLFOCUS")

    new.thread, old.polls = 2, new.polls                         # the stub device's state is its poll's number
    o, n = old.poll(reads=[0]), new.poll(reads=[0])
    assert n[1] == said("polled on another thread than raw input was asked on: the mouse is DirectInput's"), n[1]
    assert n[0] == [("ClipCursor", None)] + o[0] and o[0] == [("GetDeviceState", DEVICE, 0x14)], (o[0], n[0])  # the pin freed
    assert n[2] == o[2], "the mouse's state"
    assert new.poll(reads=[0]) == old.poll(reads=[0]), "the device's from then on"
    print("ok 8. a poll on another thread than the inbox's: the cursor freed, one line, the original exe's device calls")


def cursor_lines(built):
    """The cursor's lines of the log, and a clip the system refused."""
    new = Run(built)
    said = lambda *texts: ["srp: raw_mouse: " + text + "\r\n" for text in texts]
    new.poll()
    assert new.notes == said("the cursor free (the non-exclusive level)"), new.notes
    new.notes = []                                               # (the first of the run's 40 lines)
    new.set_exclusive(1)
    new.show(hud=1)
    new.poll()
    new.game_cursor((CLIENT[0] // 2, CLIENT[1] // 2))
    new.message(WM_KILLFOCUS)
    new.poll()
    new.clip = None                                              # the system dropped it
    new.poll()
    assert new.notes == said("the cursor pinned at the middle (world active 0, hud cursor 0, menu 0)",
                             ALONE_LINE[len("srp: raw_mouse: "):-2],
                             "the cursor confined to the window (world active 1, hud cursor 1, menu 0)",
                             f"the game put the cursor at {CLIENT[0] // 2},{CLIENT[1] // 2}",
                             "the system lost the clip: told again"), new.notes
    print("ok 9. the log says where the cursor is wanted at each change and why, a clip told again, and where the game puts it")

    new.notes = []
    new.show(hud=1)
    new.poll()                                                   # confined: a match's cursor shown
    new.input(0x601, packet(1, 1, buttons=0x1))                  # left down
    assert new.poll()[2][3] == 0x01
    passed_on = (0xDEF, [("DefWindowProcA", WINDOW, WM_SETFOCUS, 0, 0)], [])
    assert new.message(WM_SETFOCUS) == passed_on, "passed on as the original's"
    assert new.poll()[2][3] == 0x00, "the focus back: the buttons begin anew"
    new.input(0x602, packet(buttons=0x40))                       # the fourth down
    new.poll()
    new.message(WM_KILLFOCUS)
    assert new.poll()[2][3] == 0x00, "the focus lost: let go"
    assert new.notes == said("the buttons held with a match's cursor shown 0x00000001",
                             "the buttons held with a match's cursor shown 0x00000000",
                             "the buttons held with a match's cursor shown 0x00000008",
                             "the buttons held with a match's cursor shown 0x00000000"), new.notes
    new.notes = []
    print("ok 9b. WM_SETFOCUS and WM_KILLFOCUS let go of the buttons; the buttons handed while a match's cursor is shown are in the log")

    new.show(hud=0)
    assert new.poll()[0] == [("ClipCursor", MIDDLE_RECT)]
    new.refuse = True                                            # pinned -> confined refused: asked again
    new.show(hud=1)
    assert new.poll()[0] == [("ClipCursor", CLIENT_RECT)] and new.clip == MIDDLE_RECT
    assert new.poll()[0] == [("ClipCursor", CLIENT_RECT)], "not taken for ours: asked again"
    new.refuse = False
    assert new.poll()[0] == [("ClipCursor", CLIENT_RECT)] and new.poll()[0] == []
    new.refuse = True                                            # confined -> pinned refused: the clip stays ours
    new.show(hud=0)
    assert new.poll()[0] == [("ClipCursor", MIDDLE_RECT)] and new.clip == CLIENT_RECT
    assert new.message(WM_KILLFOCUS)[1][0] == ("ClipCursor", None) and new.clip is None, "still freed"
    new.refuse = False
    print("ok 10. a clip the system refused leaves the state as it was: asked again at the next poll, and the clip it kept is still freed")

    for _ in range(30):                                          # a flicker: the lines stop at 40 a run (9 cleared above)
        new.show(hud=1)
        new.poll()
        new.show(hud=0)
        new.poll()
    # (the free line and three of step 9's cleared above; the buttons' lines and the game's puts have their own 40)
    assert len(new.notes) + 1 + 3 == 41 and new.notes[-1] == said("no more lines of the cursor this run")[0], len(new.notes)
    print("ok 11. at most 40 lines a run of where the cursor is wanted and of a clip told again, whatever the buttons' lines")


def findings(original, built):
    """What the log says of a mouse that does nothing: the window in front,
    the system's buttons apart from raw input's, a clip the system made
    another rectangle of; and SKHID_MOUSE's two other ways."""
    said = lambda *texts: ["srp: raw_mouse: " + text + "\r\n" for text in texts]
    new = Run(built)
    new.poll()
    new.front = 0
    assert new.poll()[1] == said("no window in front: no mouse input, 0 packets so far")
    new.front = WINDOW
    assert new.poll()[1] == said("the game in front")
    new.front = OWN_WINDOW
    assert new.poll()[1] == said("another window in front (class DIEmWin, the game's own): no mouse input, 0 packets so far")
    new.front = OTHER_WINDOW
    assert new.poll()[1] == [], "said once, at the first window"
    new.front = WINDOW
    new.poll()
    print("ok 13. the log names the window in front: its class, the game's own or another program's, or none")

    new.input(0x701, packet(1, 0, buttons=0x1))
    assert new.poll()[2][3] == 0x01 and new.poll()[1] == []      # the left held for both
    new.system = 0b11                                            # the right pressed: no packet of it came
    lines = [new.poll()[1] for _ in range(5)]
    told = ("the system holds the mouse's buttons 0x00000003 and raw input has reported 0x00000001: 1 packets so far, "
            "the last 4 polls ago; the mouse's raw input is registered for this patch's window")
    assert lines == [[], [], said(told), [], []], lines
    new.system = 0b01
    assert new.poll()[1] == []                                   # the same again
    new.system, new.target = 0, OWN_WINDOW                       # the left let go, its packet lost; the mouse another window's
    lines = [new.poll()[1] for _ in range(3)]
    told = ("the system holds the mouse's buttons 0x00000000 and raw input has reported 0x00000001: 1 packets so far, "
            "the last 10 polls ago; the mouse's raw input is registered for another window (class DIEmWin, the game's own)")
    assert lines == [[], [], said(told)], lines
    new.input(0x702, packet(buttons=0x2))                        # its release after all: the same again
    assert new.poll()[1] == []
    new.system, new.target = 0b100, None                         # the middle held, the registration gone
    lines = [new.poll()[1] for _ in range(3)]
    assert lines[2] == said("the system holds the mouse's buttons 0x00000004 and raw input has reported 0x00000000: 2 packets so far, "
                            "the last 3 polls ago; the mouse's raw input is registered for no window: none comes"), lines
    new.message(WM_SETFOCUS)                                     # the buttons begin anew: nothing to say until the same once
    assert [new.poll()[1] for _ in range(6)] == [[]] * 6
    new.front = OTHER_WINDOW
    new.poll()
    new.front, new.system = WINDOW, 0b1                          # a click that brought the game in front: the other window's
    assert [new.poll()[1] for _ in range(6)] == [said("the game in front")] + [[]] * 5
    print("ok 14. the system's buttons apart from raw input's for three polls, after they were the same: one line a stretch, "
          "with the packets so far, the polls since the last and who the mouse's raw input is registered for; "
          "nothing after a focus change or a click that brought the game in front")

    new = Run(built)
    new.poll()
    new.made = (MIDDLE[0], MIDDLE[1], MIDDLE[0], MIDDLE[1] + 1)  # a pixel a scaled screen rounds to no width
    assert new.set_exclusive(1)[3] == said(f"the system took the cursor's clip and holds another rectangle: "
                                           f"{MIDDLE[0]},{MIDDLE[1]} to {MIDDLE[0]},{MIDDLE[1] + 1}")
    calls, lines = new.poll()[:2]
    assert (calls, lines) == ([("ClipCursor", MIDDLE_RECT)], []), (calls, lines)
    print("ok 15. a clip the system takes and makes another rectangle of: said once a rectangle, told again each poll")

    new = Run(built, env={"SKHID_MOUSE": "messages"})
    calls, lines = new.poll()[:2]
    assert lines == said("SKHID_MOUSE=messages: a WM_INPUT at a time", "the mouse is read from raw input", "the game in front"), lines
    taken = [new.input(0x801, packet(3, 4)), new.input(0x802, packet(1, 1))]
    calls, _, state, _ = new.poll()
    assert (calls, state[:2], new.peeks, new.buffer_calls) == (taken, (4, 5), 2, 0), (calls, state, new.peeks, new.buffer_calls)
    refused(original, built, "SKHID_MOUSE=directinput", env={"SKHID_MOUSE": "directinput"})
    print("ok 16. SKHID_MOUSE=messages takes a WM_INPUT at a time from the start; SKHID_MOUSE=directinput is the original's device")


def clicks(built):
    """Pinned, the mouse is raw input's alone (RIDEV_NOLEGACY | RIDEV_CAPTUREMOUSE:
    no click reaches or puts in front another window, as the exclusive
    DirectInput level); the system's messages again before the cursor leaves
    the pin, at a focus loss and behind another window."""
    said = lambda *texts: ["srp: raw_mouse: " + text + "\r\n" for text in texts]
    new = Run(built)
    assert new.poll()[0] == [MADE, REGISTERED] and new.flags == 0
    assert new.set_exclusive(1)[2:] == ([("ClipCursor", MIDDLE_RECT)], [])
    assert new.told == [("clip", MIDDLE_RECT), ("register", ALONE)] and new.flags == ALONE, new.told
    assert new.notes[-1] == ALONE_LINE, new.notes
    new.input(0x901, packet(2, 2, buttons=0x1))                  # the left held: fire
    new.told = []
    assert new.poll()[2] == (2, 2, 0, 0x01) and new.poll()[0] == [] and new.told == [], "kept while pinned"
    new.show(hud=1)                                              # a match's cursor: the system's messages first
    new.poll()
    assert new.told == [("register", 0), ("clip", CLIENT_RECT)] and new.flags == 0, new.told
    new.show(hud=0)                                              # play again, the left still held
    new.told = []
    new.poll()
    assert new.told == [("clip", MIDDLE_RECT)] and new.flags == 0, "not asked alone with a button held"
    new.input(0x902, packet(buttons=0x2))                        # let go
    new.poll()
    assert new.told == [("clip", MIDDLE_RECT), ("register", ALONE)] and new.flags == ALONE, new.told
    new.clip, new.told = None, []                                # the system dropped the clip
    new.poll()
    assert new.told == [("register", 0), ("clip", MIDDLE_RECT), ("register", ALONE)], new.told
    new.told = []
    new.message(WM_KILLFOCUS)                                    # the focus lost: both let go
    assert new.told == [("register", 0), ("clip", None)] and new.flags == 0, new.told
    new.poll()
    assert new.flags == ALONE
    new.front, new.told = OWN_WINDOW, []                         # a window of the game's own in front (a message box)
    new.poll()
    assert new.told == [("register", 0)] and new.flags == 0 and new.clip == MIDDLE_RECT, new.told
    new.front = WINDOW
    new.poll()
    assert new.flags == ALONE
    new.told = []
    new.set_exclusive(0)
    assert new.told == [("register", 0), ("clip", None)] and new.flags == 0, new.told
    assert new.notes.count(ALONE_LINE) == 1, "said once a run"
    print("ok 17. pinned with no button held, the mouse is registered without the system's messages and with its "
          "clicks captured; the system's messages again before a match's cursor is confined, at a focus loss, behind "
          "another window (the game's own too) and at the non-exclusive level; told again with a clip the system lost")

    new = Run(built, alone=False)
    new.poll()
    al, flag, calls, lines = new.set_exclusive(1)
    assert (calls, lines) == ([("ClipCursor", MIDDLE_RECT)], said(
        "RegisterRawInputDevices refused the mouse without the system's messages, error 5: "
        "a click can reach the window under the pinned cursor")), (calls, lines)
    assert new.flags == 0 and new.told == [("clip", MIDDLE_RECT), ("register", ALONE)]
    new.told = []
    new.input(0x903, packet(4, 0))
    assert new.poll()[1:3] == ([said("the first packet of the mouse")[0]], (4, 0, 0, 0)) and new.told == [], "not asked again"
    print("ok 18. the system refusing that registration: one line with its error, the mouse read as before")


def flood(built):
    """Polling rates up to 8000 Hz: up to 1200 packets a poll (a frame of 150
    ms at 8000 Hz; 80 in a frame of 10 ms). GetRawInputBuffer's records in
    WOW64's layout and in a 32-bit Windows', and the WM_INPUT one at a time
    once the system refuses a block, take the same packets in the same polls
    and hand the game the same states: the moves' and the wheel's sums of
    that poll's packets and the same buttons."""
    rng = random.Random(271)
    plan, held, handle = [], 0, 0x10000
    for count in (0, 1, 2, 10, 40, 80, 84, 85, 86, 170, 171, 400, 1200, 133, 0, 3):
        batch = []
        for _ in range(count):
            buttons, data = 0, 0
            if rng.random() < 0.05:                      # a button goes down or up
                b = rng.randrange(5)
                buttons, held = (2 if held >> b & 1 else 1) << (2 * b), held ^ 1 << b
            if rng.random() < 0.05:                      # the wheel
                buttons, data = buttons | 0x400, rng.choice((120, -120, 240))
            batch.append((handle, rng.randint(-40, 40), rng.randint(-40, 40), buttons, data))
            handle += 1
        plan.append(batch)
    seen = {}
    for layout, per_call in (("wow64", 4096 // 48), ("native", 4096 // 40), ("refused", None), ("lying bits", 4096 // 48)):
        run = Run(built, layout="wow64", lying_bits=True) if layout == "lying bits" else Run(built, layout=layout)
        run.poll()
        states, switched, lied = [], [], []
        for i, batch in enumerate(plan):
            for h, x, y, buttons, data in batch:
                run.input(h, packet(x, y, buttons=buttons, data=data))
            buffer_calls, peeks = run.buffer_calls, run.peeks
            calls, lines, state, _ = run.poll()
            assert [c[1] for c in calls if c[0] == "taken"] == [b[0] for b in batch], (layout, i)
            wheel = sum(b[4] for b in batch if b[3] & 0x400)
            assert state[:3] == (sum(b[1] for b in batch), sum(b[2] for b in batch), wheel), (layout, i, state)
            if per_call:
                assert run.peeks == peeks, "no PeekMessageW"
                # a block with room left ends the take; a full one is followed by another call
                assert run.buffer_calls - buffer_calls == (len(batch) // per_call + 1 if batch else 0), (layout, i, run.buffer_calls - buffer_calls)
            else:
                assert run.peeks - peeks == len(batch), (layout, i)
            switched += [line for line in lines if "a WM_INPUT at a time" in line]
            lied += [line for line in lines if "the queue's bits" in line]
            states.append(state)
        assert switched == ([] if per_call else
                            ["srp: raw_mouse: GetRawInputBuffer refused, error 5: a WM_INPUT at a time from now on\r\n"]), \
            (layout, switched)
        # bits that read clear after a block while more is queued: each poll of more than a block
        # (86, 170, 171, 400, 1200 and 133 packets) says so once, and takes all of it
        assert len(lied) == (6 if layout == "lying bits" else 0), (layout, lied)
        seen[layout] = states
    assert seen["wow64"] == seen["native"] == seen["refused"] == seen["lying bits"], "the same states in the same polls"
    print(f"ok 12. a flood of up to 1200 packets a poll ({sum(map(len, plan))} in {len(plan)} polls): "
          "GetRawInputBuffer in either layout (85 or 102 a call, no PeekMessageW) and the WM_INPUT one at a time "
          "after a refused block take the same packets and hand the game the same sums and buttons")
    # a record of neither layout: the records before it are taken, the rest of its
    # block lost, and the queue's next packets taken one at a time; its line says the
    # record's type, size and offset and the block's count
    run = Run(built, layout="malformed")
    run.poll()
    for h in range(0x20000, 0x20005):
        run.input(h, packet(1, 2))
    buffer_calls, peeks = run.buffer_calls, run.peeks
    calls, lines, state, _ = run.poll()
    assert run.buffer_calls - buffer_calls == 1 and run.peeks - peeks == 0, (run.buffer_calls, run.peeks)
    assert state[:2] == (2, 4), state
    assert [line for line in lines if "WM_INPUT at a time" in line] == [
        "srp: raw_mouse: GetRawInputBuffer wrote a record of neither layout, type 0 size 44 at offset 96 of a block of "
        "5 records: a WM_INPUT at a time from now on\r\n"], lines
    run.input(0x20005, packet(3, 0))
    buffer_calls, peeks = run.buffer_calls, run.peeks
    assert run.poll()[2][:2] == (3, 0) and run.buffer_calls == buffer_calls and run.peeks - peeks == 1
    print("ok 12b. a record of neither layout: its type, size and offset in the one line, then a WM_INPUT at a time")


def refused(original, built, line, **without):
    old, new = Run(original, **without), Run(built, **without)
    lost, taken = 0x8007001E, 0
    o, n = old.poll(reads=[lost, 0], acquires=[taken]), new.poll(reads=[lost, 0], acquires=[taken])
    assert n[1] == ["srp: raw_mouse: " + line + ": the mouse is DirectInput's\r\n"], n[1]
    assert [c for c in n[0] if c[0] not in ("CreateWindowExA", "RegisterRawInputDevices")] == o[0], (o[0], n[0])
    assert (n[2], n[3]) == (o[2], o[3]), "the mouse's state"
    o, n = old.set_exclusive(1, acquires=[taken]), new.set_exclusive(1, acquires=[taken])
    assert n[:3] == o[:3] and [c[0] for c in n[2]] == ["Unacquire", "SetCooperativeLevel", "Acquire"], (o, n)
    o, n = old.call(ON_ACTIVATE, ecx=MOUSE, acquires=[taken]), new.call(ON_ACTIVATE, ecx=MOUSE, acquires=[taken])
    assert n[1] == o[1] == [("Acquire", DEVICE)], (o, n)
    o, n = old.poll(reads=[0]), new.poll(reads=[0])
    assert n == o and n[0] == [("GetDeviceState", DEVICE, 0x14)], (o, n)
    print(f"ok refused ({line}): one line, then the original exe's device calls and mouse state")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    raw_input(original, bytes(built))
    cursor_lines(bytes(built))
    flood(bytes(built))
    findings(original, bytes(built))
    clicks(bytes(built))
    refused(original, bytes(built), "RegisterRawInputDevices refused, error 5", registers=False)
    refused(original, bytes(built), "no window for raw input, error 5", windows=False)
    refused(original, bytes(built), "the game on one core polls on its window's thread", cores=1)
    print("ok every call returned as the original's (ESP, the mouse's lock free, EBX ESI EDI EBP kept)")


if __name__ == "__main__":
    main()
