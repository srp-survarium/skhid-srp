#!/usr/bin/env python3
"""Exercise the actual arena's movie hooks against a recording v1 DLL.

Use the stock movie call sites, the generated entries and the project's
startup harness. The separate Windows check loads the real DLL and verifies
the Direct3D output. No movie or game code comes from outside this build.
"""
import struct
import sys
from pathlib import Path

from unicorn import x86_const as x

import check_memory_profile_026g as boot
import patch_026g as patch

OPEN, CLOSE, MOVE, LOBBY, LOGIN, PRESENT = 0x2AEC04, 0x1ED9CE, 0x2AF540, 0x225175, 0x28D302, 0x2AF132
FACTORY, FACTORY_CALLER = 0x2AEB47, 0x1EDB06
RETIRE_EXTERNAL, RETIRE_FUNCTION, LAST_RELEASE = 0x2AE610, 0x2AF9F0, 0x505CD2
EXCLUSIVE = {0x2AE550: 6, 0x2AE750: 5, 0x2AEAB7: 6, 0x2AEFF0: 6, 0x2AF190: 5,
             0x119B38: 6, 0x2080E1: 5, 0x21C9B6: 5, 0x260EAA: 5, 0x2AF97C: 5}
SITES = {OPEN: 5, CLOSE: 6, MOVE: 9, LOBBY: 5, LOGIN: 5, PRESENT: 6}
VIEWPORT, ADVANCE, INPUT, INVOKE, SET = 0x519850, 0x51F1C0, 0x513580, 0x511607, 0x511590
CREATED, MEMBER, ELEMENT, APPEND = 0x7C712E, 0x7C6A20, 0x798340, 0x798410
AFTER = 0x2AF173
RESTART = 0x51D840
SITES[RESTART] = 5
SITES[AFTER] = 5
SITES.update({VIEWPORT: 6, ADVANCE: 6, INPUT: 5, INVOKE: 6, SET: 5, CREATED: 6, MEMBER: 5, ELEMENT: 5, APPEND: 5})
API, VIEW, MOVIE, NAME, DATA, DEVICE, IMMEDIATE, ARG = (boot.DATA + 0x7000 + 0x400 * i for i in range(8))
INTERFACE, ROOT, NATIVE = DATA + 0x40, DATA + 0x80, DATA + 0x100
DLL = 0x74000000
EXPORTS = {"skhid_ui_v1": 0, "open": 5, "close": 1, "pointer": 3, "cursor": 2, "present": 5,
           "event": 2, "compare": 1, "next_login": 2, "next_replay": 2, "create": 7, "restart": 1, "access": 5,
           "retire": 1}
HANDLED, LOGIN_TICK = 0x5135A9, 0x21EBD8
LOGIN_CALL = 0x21EBCB
STATE, HANDLER = DATA + 0x200, DATA + 0x240


class Game(boot.Run):
    def __init__(self, data, switch="cursor", library="valid"):
        self.library = library
        self.loads = 0
        self.calls = []
        self.drawn = 0
        self.choice = 7  # No, the default after a live movie stops
        self.created = 0
        self.opened = 2 if switch in ("login", "interactive") else 1
        self.owns_input = switch == "interactive"
        self.actions = []
        self.playback = []
        self.native = []
        self.messages = []
        super().__init__(data, others={"SKHID_RUST_UI": switch})
        version = 2 if library == "wrong-version" else 1
        size = 64 if library == "short" else 68
        event_size = 28 if library == "wrong-event" else 32
        table = [version, size, event_size] + [self.dynamic[k] for k in EXPORTS if k not in ("skhid_ui_v1", "retire")]
        table.extend([24 if library == "wrong-engine" else 76, self.dynamic["retire"]])
        self.emu.mem_write(API, struct.pack("<17I", *table))

    def stub(self, emu, address, size, data):
        name, count = self.stubs[address]
        sp = emu.reg_read(x.UC_X86_REG_ESP)
        args = [self.read(sp + 4 + 4 * i) for i in range(count)]
        if name in ("QueryPerformanceFrequency", "QueryPerformanceCounter"):
            emu.mem_write(args[0], struct.pack("<Q", 6_000_000 if name.endswith("Frequency") else 100_000))
            result = 1
        elif name == "GetModuleFileNameA":
            filename = b"C:\\Skhid\\game.exe"
            assert args[0] == 0 and args[2] > len(filename)
            emu.mem_write(args[1], filename + b"\0")
            result = len(filename)
        elif name == "LoadLibraryA" and self.string(args[0]).endswith("skhid_ui.dll"):
            self.loads += 1
            assert self.string(args[0]) == r"C:\Skhid\skhid_ui.dll"
            result = 0 if self.library == "absent" else DLL
        elif name == "GetProcAddress" and args[0] == DLL:
            assert self.string(args[1]) == "skhid_ui_v1"
            result = 0 if self.library == "no-export" else self.dynamic["skhid_ui_v1"]
        elif name in EXPORTS:
            if name == "skhid_ui_v1":
                result = API
            elif name == "event":
                assert args[0] == MOVIE
                message = [self.read(args[1] + i * 4) for i in range(8)]
                if message[0] == 12:
                    count = message[4]
                    assert count <= 128
                    message = message[:3] + [count] + [self.read(message[3] + i * 4) for i in range(3 * count)]
                self.messages.append(message)
                owned = 2 <= message[0] <= 6 or message[0] in (17, 18)
                result = 2 if message[0] == 14 else int(self.owns_input and owned)
            elif name == "next_login":
                assert args[0] == MOVIE
                result = int(bool(self.actions))
                if result:
                    emu.mem_write(args[1], self.actions.pop(0))
            elif name == "next_replay":
                assert args[0] == MOVIE
                result = int(bool(self.playback))
                if result:
                    emu.mem_write(args[1], self.playback.pop(0))
            elif name == "create":
                assert [self.read(args[5] + i * 4) for i in range(6)] == [
                    0x505CA0, 0x505CB0, 0x2AF940, 0x2AFA20, 0xA0D6A8, 0xA0D6C0]
                assert [self.read(args[5] + i * 4) for i in range(6,19)] == [
                    0xA03C5C, 0x9FD478, 0x9FFEDC, 0x9FE5E0, 0x9FFEE8, 0xA06744, 0xA06728,
                    0xA06760, 0xA0670C, 0xA0677C, 0xA06798, 0xA067B4, 0xA067D0]
                assert self.read(args[6]) == 0
                if self.created:
                    self.word(args[6], MOVIE)
                self.calls.append((name, args[:5]))
                result = self.created
            else:
                self.calls.append((name, args))
                result = {"present": self.drawn, "open": self.opened}.get(name, 1)
            count = 0  # DLL calls are cdecl, unlike the Win32 imports.
        elif name == "MessageBoxA":
            assert args[0] == 0
            assert "SKHID_RUST_UI unset" in self.string(args[1])
            if "stopped" in self.string(args[1]):
                assert args[3] == (1 << 16 | 0x114)
                self.calls.append(("lost", []))
                result = self.choice
            else:
                assert args[3] == (1 << 16 | 0x10)
                self.calls.append(("warning", []))
                result = 1
        elif name == "ExitProcess":
            self.calls.append(("exit", args))
            emu.emu_stop()
            return
        elif name in ("malloc", "free"):
            self.calls.append((name, args))
            result = STATE if name == "malloc" else 0
            count = 0  # game CRT
        elif name == "sound_query":
            # The ragdoll handler in the same frame preloads sounds.
            assert emu.reg_read(x.UC_X86_REG_ECX) == 1
            assert self.read(emu.reg_read(x.UC_X86_REG_EAX) + 4) == 256
            result = 0
        elif name == "get_state":
            assert emu.reg_read(x.UC_X86_REG_ECX) == MOVIE + 8 and args == [6]
            self.native.append("acquired")
            result = STATE
        elif name == "release_state":
            assert emu.reg_read(x.UC_X86_REG_ECX) == STATE
            self.native.append("released")
            result = 0
        elif name == "save":
            assert emu.reg_read(x.UC_X86_REG_ECX) == MOVIE
            assert self.string(args[0]) == "root.save_checkbox.selected" and args[2] == 0
            assert self.read(args[1] + 4) == 2
            self.native.append(("save", self.read(args[1] + 8)))
            result = 1
        elif name == "callback":
            assert emu.reg_read(x.UC_X86_REG_ECX) == STATE and args[0] == MOVIE
            fields = []
            assert args[3] <= 2
            for i in range(args[3]):
                value = args[2] + i * 24
                kind = self.read(value + 4)
                assert kind in (2, 4, 5, 6)
                word = self.read(value + 8)
                if kind == 5:
                    fields.append(struct.unpack("<d", emu.mem_read(value + 8, 8))[0])
                else:
                    fields.append(self.string(word) if kind == 6 else word)
            self.native.append((self.string(args[1]), fields))
            result = 0
        else:
            return super().stub(emu, address, size, data)
        emu.reg_write(x.UC_X86_REG_EAX, result)
        emu.reg_write(x.UC_X86_REG_ESP, sp + 4 + 4 * count)
        emu.reg_write(x.UC_X86_REG_EIP, self.read(sp))

    def sites(self, sites=SITES):
        return {va: bytes(self.emu.mem_read(va, length)) for va, length in sites.items()}

    def run_site(self, at, reg, value, args=None, end=None):
        cpu = self.emu
        sp = boot.STACK + 0x8000
        cpu.reg_write(x.UC_X86_REG_ESP, sp)
        cpu.reg_write(reg, value)
        for offset, word in (args or {}).items():
            self.word(sp + offset, word)
        stop = end or at + SITES[at]
        cpu.emu_start(at, stop, count=200_000)
        assert cpu.reg_read(x.UC_X86_REG_EIP) == stop, (hex(at), hex(cpu.reg_read(x.UC_X86_REG_EIP)))
        shift = {LOBBY: 4, LOGIN: 4, MOVE: 0x38, VIEWPORT: 16, ADVANCE: 0x90, INPUT: 0x18,
                 SET: 0x18, MEMBER: 0x58, ELEMENT: 0x28, APPEND: 0x28, RESTART: 0x34, 0x25CD00: 0x14}.get(at, 0)
        if end == FACTORY_CALLER:
            shift = -0x54  # pop esi, pop ebx, add esp,3ch, ret 0ch
        elif at == LOGIN_CALL or (at in (RETIRE_EXTERNAL, RETIRE_FUNCTION) and stop == at + 9):
            shift = 4
        assert cpu.reg_read(x.UC_X86_REG_ESP) == (sp if end == HANDLED else sp - shift), hex(at)

    def exercise(self):
        self.word(VIEW + 4, MOVIE)
        self.word(VIEW + 12, 1920)
        self.word(VIEW + 16, 1080)
        self.word(0x2260478, DEVICE)
        self.word(DEVICE + 0x180, IMMEDIATE)
        name = b"flash_movies/cursor.swf"
        self.emu.mem_write(NAME, name + b"\0")
        self.emu.reg_write(x.UC_X86_REG_EAX, 0x1234)
        self.run_site(OPEN, x.UC_X86_REG_ESI, VIEW, {0x48: DATA, 0x4C: 20748, 0x50: NAME})
        assert self.calls.pop() == ("open", [MOVIE, NAME, len(name), DATA, 20748])
        assert self.read(VIEW + 8) == 0x1234 and self.emu.reg_read(x.UC_X86_REG_EAX) == VIEW
        mx, my = struct.unpack("<II", struct.pack("<ff", 418.5, 368.25))
        self.run_site(MOVE, x.UC_X86_REG_ESI, VIEW, {4: mx, 8: my})
        assert self.calls.pop() == ("pointer", [MOVIE, mx, my])
        for site, frame in ((LOGIN, 6), (LOBBY, 2)):
            self.word(ARG + 4, 4)
            self.word(ARG + 8, frame)
            self.run_site(site, x.UC_X86_REG_ECX, MOVIE, {0: 0, 4: ARG, 8: 1})
            assert self.calls.pop() == ("cursor", [MOVIE, frame])
            assert self.read(boot.STACK + 0x8000 - 4) == 0xA0193C
        # Both outcomes preserve the present loop's index and renderer.
        for reply, end in ((0, 0x2AF138), (1, 0x2AF173), (2, 0x2AF138)):
            self.drawn = reply
            self.emu.reg_write(x.UC_X86_REG_ESI, DEVICE)
            self.emu.reg_write(x.UC_X86_REG_EBX, 2)
            self.run_site(PRESENT, x.UC_X86_REG_EDI, VIEW, end=end)
            assert self.calls.pop() == ("present", [MOVIE, 1920, 1080, IMMEDIATE, 0])
            assert self.emu.reg_read(x.UC_X86_REG_EBX) == 2
            assert self.emu.reg_read(x.UC_X86_REG_ESI) == DEVICE
            assert self.emu.reg_read(x.UC_X86_REG_EDI) == (VIEW if reply == 1 else 0x1234)
        self.run_site(CLOSE, x.UC_X86_REG_EAX, VIEW)
        assert self.calls == [("close", [MOVIE])]
        assert self.read(VIEW) == 0

    def retirement(self):
        for site, derived, base, caller in [(RETIRE_EXTERNAL, 0xA0D6A8, 0xA0D608, 0x2AF9D8),
                                            (RETIRE_EXTERNAL, 0xA0D6A8, 0xA0D608, 0x2369FA),
                                            (RETIRE_FUNCTION, 0xA0D6C0, 0xA0D6D4, 0x2AF9D8)]:
            assert self.read(site) & 255 == 0xE9
            for table, ret in [(derived, caller), (derived, LAST_RELEASE), (base, caller)]:
                self.word(STATE, table)
                self.run_site(site, x.UC_X86_REG_ECX, STATE, {0: ret, 4: 1}, site + 9)
                assert self.read(STATE) == base
                assert self.emu.reg_read(x.UC_X86_REG_ESI) == STATE
                assert self.emu.reg_read(x.UC_X86_REG_ECX) == STATE
                expected = [("retire", [STATE])] if table == derived and ret == caller else []
                assert self.calls == expected, self.calls
                self.calls.clear()

    def exclusive(self):
        cpu = self.emu
        assert all(code[0] == 0xE9 for code in self.sites(EXCLUSIVE).values())
        self.word(boot.SCALEFORM_GLOBAL_HEAP, 0)
        cpu.mem_write(DEVICE, b"\xcc" * 24)
        self.run_site(0x2AE550, x.UC_X86_REG_EAX, 0, end=0x2AE5A7)
        self.run_site(0x2AE750, x.UC_X86_REG_EDI, DEVICE, end=0x2AEA76)
        assert cpu.reg_read(x.UC_X86_REG_EAX) == DEVICE
        assert list(cpu.mem_read(DEVICE, 12)) == [0] * 8 + [0xCC] * 4
        self.run_site(0x2AEAB7, x.UC_X86_REG_EBX, 0, end=0x2AEB13)
        self.run_site(0x2AEFF0, x.UC_X86_REG_ESI, DEVICE, end=0x2AF0E6)
        assert cpu.reg_read(x.UC_X86_REG_EAX) == DEVICE
        assert list(cpu.mem_read(DEVICE, 20)) == [0] * 16 + [0xCC] * 4
        self.word(DEVICE, 1280)
        self.word(DEVICE + 4, 720)
        self.run_site(0x2AF190, x.UC_X86_REG_ESI, DEVICE, end=0x2AF1F7)
        self.run_site(0x119B38, x.UC_X86_REG_EDI, DEVICE, end=0x119B4D)
        assert cpu.reg_read(x.UC_X86_REG_EDI) == DEVICE
        assert [self.read(DEVICE + i) for i in (0, 4, 8, 12)] == [1280, 720, 0, 0]
        for at, name in [(0xF7650, "malloc"), (0xF76B0, "free")]:
            self.stubs[at] = (name, 1)
            cpu.hook_add(boot.UC_HOOK_CODE, self.stub, begin=at, end=at)
        for start, end, size in [(0x2080E1, 0x2080ED, 12), (0x21C9B6, 0x21C9C2, 12),
                                 (0x260EAA, 0x260EB8, 12), (0x2AF97C, 0x2AF987, 16)]:
            cpu.reg_write(x.UC_X86_REG_EBX, 47)
            cpu.reg_write(x.UC_X86_REG_ESI, 46)
            self.run_site(start, x.UC_X86_REG_ECX, 0, {0x3C: 45}, end)
            assert self.calls.pop() == ("malloc", [size])
            assert cpu.reg_read(x.UC_X86_REG_EAX) == STATE
            assert cpu.reg_read(x.UC_X86_REG_EBX) == (0 if start == 0x2080E1 else 47)
            assert cpu.reg_read(x.UC_X86_REG_ESI) == (0 if start == 0x21C9B6 else 46)
            assert self.read(boot.STACK + 0x803C) == (0 if start == 0x260EAA else 45)
        for site, table, end in [(RETIRE_EXTERNAL, 0xA0D6A8, 0x2AE636),
                                 (RETIRE_FUNCTION, 0xA0D6C0, 0x2AFA16)]:
            for caller, flags in [(0x2AF9D8, 1), (LAST_RELEASE, 1), (0x2369FA, 0)]:
                self.word(STATE, table)
                self.run_site(site, x.UC_X86_REG_ECX, STATE, {0: caller, 4: flags}, end)
                assert self.read(STATE) == 0xA0D59C
                assert cpu.reg_read(x.UC_X86_REG_EAX) == STATE
                expected = [] if caller == LAST_RELEASE else [("retire", [STATE])]
                if flags:
                    expected.append(("free", [STATE]))
                assert self.calls == expected, self.calls
                self.calls.clear()
        assert self.read(boot.SCALEFORM_GLOBAL_HEAP) == 0

    def refused(self, heap):
        # With no loader, a failed open cannot publish the new view
        # or continue to the first original factory instruction.
        path = b"flash_movies/cursor.swf"
        self.word(boot.SCALEFORM_GLOBAL_HEAP, heap)
        self.emu.mem_write(NAME, path + b"\0")
        self.word(VIEW + 4, 0x01234567)
        sp = boot.STACK + 0x8000
        self.emu.reg_write(x.UC_X86_REG_ESP, sp)
        self.emu.reg_write(x.UC_X86_REG_ESI, VIEW)
        for offset, word in [(0x48, DATA), (0x4C, 20748), (0x50, NAME)]:
            self.word(sp + offset, word)
        self.emu.emu_start(FACTORY, FACTORY + 6, count=200_000)
        expected = [] if heap else [("create", [VIEW, NAME, len(path), DATA, 20748])]
        assert self.calls == expected + [("warning", []), ("exit", [1])], self.calls
        assert self.read(VIEW + 4) == 0x01234567

    def close_failed_client(self):
        self.choice = 6  # Yes
        self.drawn = 3
        for at, word in [(VIEW + 4, MOVIE), (VIEW + 8, 0), (VIEW + 12, 1280), (VIEW + 16, 720),
                         (0x2260478, DEVICE), (DEVICE + 0x180, IMMEDIATE)]:
            self.word(at, word)
        self.emu.reg_write(x.UC_X86_REG_EDI, VIEW)
        self.emu.reg_write(x.UC_X86_REG_ESP, boot.STACK + 0x8000)
        self.emu.emu_start(PRESENT, AFTER, count=200_000)
        assert self.calls == [("present", [MOVIE, 1280, 720, IMMEDIATE, 0]), ("lost", []), ("exit", [1])]

    def standalone(self, fallback=True):
        assert self.read(FACTORY) & 255 == 0xE9
        path = b"flash_movies/cursor.swf"
        self.emu.mem_write(NAME, path + b"\0")
        self.emu.reg_write(x.UC_X86_REG_EDI, DEVICE)
        frame = {0x48: DATA, 0x4C: 20748, 0x50: NAME}
        self.word(0xAA1DC8, DATA)
        self.word(0xAA1DCC, 20748)
        for offset in range(0, 12, 4):
            self.word(VIEW + offset, 0x01234567)
        # A refused movie still has its original factory inputs.
        if fallback:
            self.run_site(FACTORY, x.UC_X86_REG_ESI, VIEW, frame, FACTORY + 6)
            assert self.calls.pop() == ("create", [VIEW, NAME, len(path), DATA, 20748])
            assert self.emu.reg_read(x.UC_X86_REG_EAX) == NAME
            assert self.read(0xAA1DC8) == DATA and self.read(0xAA1DCC) == 20748
            assert self.read(VIEW + 4) == 0x01234567
        self.created = 1
        # Cross the entire epilogue. The last mov eax,esi in the stock
        # code is inside the five-byte branch installed at OPEN.
        frame.update({0: 0x11223344, 4: 0x55667788, 0x44: FACTORY_CALLER})
        self.run_site(FACTORY, x.UC_X86_REG_ESI, VIEW, frame, FACTORY_CALLER)
        assert self.calls.pop() == ("create", [VIEW, NAME, len(path), DATA, 20748])
        assert self.emu.reg_read(x.UC_X86_REG_EAX) == VIEW
        assert self.emu.reg_read(x.UC_X86_REG_ESI) == 0x11223344
        assert self.emu.reg_read(x.UC_X86_REG_EBX) == 0x55667788
        assert self.read(0xAA1DC8) == self.read(0xAA1DCC) == 0
        assert [self.read(VIEW + i) for i in range(0, 12, 4)] == [0, MOVIE, 0]
        self.word(VIEW + 12, 1280)
        self.word(VIEW + 16, 720)
        self.word(0x2260478, DEVICE)
        self.word(DEVICE + 0x180, IMMEDIATE)
        # Even on device loss there is no GFx display to dereference.
        for reply in (0, 1):
            self.drawn = reply
            self.run_site(PRESENT, x.UC_X86_REG_EDI, VIEW, end=AFTER)
            assert self.calls.pop() == ("present", [MOVIE, 1280, 720, IMMEDIATE, 0])
        self.drawn = 3  # loss, separate from a pending frame or an absent device
        self.run_site(PRESENT, x.UC_X86_REG_EDI, VIEW, end=AFTER)
        assert self.calls.pop() == ("lost", [])
        assert self.calls.pop() == ("present", [MOVIE, 1280, 720, IMMEDIATE, 0])
        self.word(0x2260478, 0)
        self.run_site(PRESENT, x.UC_X86_REG_EDI, VIEW, end=AFTER)
        self.run_site(CLOSE, x.UC_X86_REG_EAX, VIEW)
        assert self.calls == [("close", [MOVIE])]

        # A screen additionally receives object writes and game callbacks.
        self.created = 2
        self.emu.mem_write(NAME, b"flash_movies/login_menu.swf\0")
        self.run_site(FACTORY, x.UC_X86_REG_ESI, VIEW, frame, FACTORY_CALLER)
        assert self.read(LOGIN_CALL) & 255 == 0xE9
        self.word(STATE, 0xA0D6A8)
        self.word(STATE + 12, HANDLER)
        self.word(HANDLER, 0xA0A91C)
        for at, name, count in [(0x505620, "get_state", 1), (0x505CB0, "release_state", 0),
                                (0x2AF940, "callback", 4)]:
            self.stubs[at] = (name, count)
            self.emu.hook_add(boot.UC_HOOK_CODE, self.stub, begin=at, end=at)
        self.actions = [struct.pack("<I", 3).ljust(968, b"\0")]
        self.emu.reg_write(x.UC_X86_REG_EDX, DATA)
        self.word(DATA + 0x5C, 0x12345678)
        self.run_site(LOGIN_CALL, x.UC_X86_REG_ECX, MOVIE, end=LOGIN_CALL + 5)
        assert self.emu.reg_read(x.UC_X86_REG_EAX) == 0x12345678
        assert self.native == ["acquired", ("exit_button_clicked", []), "released"]
        # A query reaches the independent root directly. Never mirror
        # it as well. A void call still crosses the bridge exactly once.
        self.word(MOVIE + 12, ROOT)
        self.word(ROOT + 8, MOVIE)
        self.emu.mem_write(NAME, b"root.has_active_window\0")
        self.run_site(INVOKE, x.UC_X86_REG_ESI, MOVIE, {0x1C: NAME, 0x20: ARG, 0x28: 0})
        assert self.messages == []
        self.run_site(INVOKE, x.UC_X86_REG_ESI, MOVIE, {0x1C: NAME, 0x20: 0, 0x28: 0})
        assert len(self.messages) == 1
        self.run_site(CLOSE, x.UC_X86_REG_EAX, VIEW)

    def compare(self):
        self.word(VIEW + 4, MOVIE)
        self.word(VIEW + 12, 1920)
        self.word(VIEW + 16, 1080)
        self.word(0x2260478, DEVICE)
        self.word(DEVICE + 0x180, IMMEDIATE)
        for reply in (2, 0, 1):
            self.drawn = reply
            self.emu.reg_write(x.UC_X86_REG_ESI, DEVICE)
            # Compare never skips the original, even on an unexpected response.
            self.run_site(PRESENT, x.UC_X86_REG_EDI, VIEW)
            assert self.calls.pop() == ("present", [MOVIE, 1920, 1080, IMMEDIATE, 1])
            self.run_site(AFTER, x.UC_X86_REG_EBX, 2, {0x14: 4})
            assert self.emu.reg_read(x.UC_X86_REG_EBX) == 3
            assert self.calls == ([("compare", [IMMEDIATE])] if reply == 2 else [])
            self.calls.clear()

    def markers(self):
        # A moving marker in a mirrored movie must reach the normal
        # set_player_icons_props path. Direct display writes in the
        # original movie would leave the Rust marker at the old position.
        self.opened = 2
        path = b"resources/flash_movies/player_icons.swf"
        self.emu.mem_write(NAME, path + b"\0")
        self.word(VIEW + 4, MOVIE)
        self.run_site(OPEN, x.UC_X86_REG_ESI, VIEW, {0x48: DATA, 0x4C: 32, 0x50: NAME})
        assert self.calls.pop() == ("open", [MOVIE, NAME, len(path), DATA, 32])
        ui, holder = boot.DATA + 0xA000, boot.DATA + 0xB800
        self.word(ui + 0x10, holder)
        self.word(holder + 0x108, VIEW)
        first = ui + 0x374
        self.emu.mem_write(first + 0x11, b"\x01")
        self.emu.mem_write(first + 0x15, b"\x09")  # position and alpha
        # No GetVariable or writes to a display object. The first
        # original instructions select the holder and reset the index.
        self.run_site(0x23ACBE, x.UC_X86_REG_ESI, ui, end=0x23ACC3)
        assert self.emu.reg_read(x.UC_X86_REG_ECX) == holder
        assert self.emu.mem_read(first + 0x15, 1) == b"\x09"
        assert not self.messages
        self.run_site(CLOSE, x.UC_X86_REG_EAX, VIEW)

    def control(self):
        cx = x.UC_X86_REG_ECX
        self.word(VIEW + 4, MOVIE)
        self.emu.mem_write(NAME, b"flash_movies/login_menu.swf\0")
        self.run_site(OPEN, x.UC_X86_REG_ESI, VIEW, {0x48: DATA, 0x4C: 32, 0x50: NAME})
        # A registered screen receives restart. Unregistered movies keep
        # the original instructions without touching the event stream.
        self.run_site(RESTART, cx, MOVIE, {4: 1})
        assert self.calls.pop() == ("restart", [MOVIE])
        self.run_site(RESTART, cx, MOVIE + 4, {4: 1})
        assert self.calls[-1][0] == "open"
        self.word(NATIVE, 5)
        self.word(NATIVE + 8, 13)
        self.run_site(INPUT, cx, MOVIE, {4: NATIVE}, HANDLED)
        assert self.emu.reg_read(x.UC_X86_REG_EAX) == 1
        assert self.messages.pop()[:2] == [5, 13]
        self.word(STATE, 0xA0D6A8)
        self.word(STATE + 12, HANDLER)
        self.word(HANDLER, 0xA0A91C)
        for at, name, count in [(0x505620, "get_state", 1), (0x505CB0, "release_state", 0),
                                (SET, "save", 3), (0x2AF940, "callback", 4)]:
            self.stubs[at] = (name, count)
            self.emu.hook_add(boot.UC_HOOK_CODE, self.stub, begin=at, end=at)
        def action(tag, data=0):
            return struct.pack("<II", tag, data).ljust(968, b"\0")
        def form(tag, save):
            return struct.pack("<I481s481sB", tag, b"example", b"test-only", save).ljust(968, b"\0")
        def tick(caller=LOGIN_TICK):
            self.run_site(ADVANCE, cx, MOVIE, {0: caller, 4: 0x3D000000})
        self.actions = [action(4, 6), action(5, 13), form(0, 1), form(1, 0), action(2), action(3)]
        tick(0x21EBF2)
        assert not self.native and len(self.actions) == 6
        tick()
        assert self.native == ["acquired", ("set_mouse_cursor", [6]), "released",
                               "acquired", ("sound_play", [13]), "released",
                               "acquired", ("save", 1), ("sign_in_button_clicked", ["example", "test-only"]),
                               "released"], self.native
        self.native.clear()
        for _ in range(4):
            tick()
        assert self.native == ["acquired", ("save", 0), ("eula_agree_button_clicked", ["example", "test-only"]),
                               "released", "acquired", ("eula_not_agree_button_clicked", []), "released",
                               "acquired", ("exit_button_clicked", []), "released"], self.native
        # A stale handler must never receive a call. Still release the state.
        self.native.clear()
        self.word(HANDLER, 0)
        self.actions = [action(3)]
        tick()
        assert self.native == ["acquired", "released"]
        assert self.messages[-1][:2] == [14, 7]
        self.run_site(CLOSE, x.UC_X86_REG_EAX, VIEW)
        self.run_site(INPUT, cx, MOVIE, {4: NATIVE})

    def script(self):
        cx = x.UC_X86_REG_ECX
        self.word(VIEW + 4, MOVIE)
        self.word(MOVIE + 12, ROOT)
        self.word(ROOT + 8, MOVIE)
        self.word(INTERFACE + 4, MOVIE)
        self.word(MOVIE + 28, INTERFACE)
        path = b"resources/flash_movies/login_menu.swf"
        self.emu.mem_write(NAME, path + b"\0")
        # A non-participating movie does not even read the argument array.
        self.run_site(INVOKE, x.UC_X86_REG_ESI, MOVIE, {0x1C: 1, 0x24: 1, 0x28: 2})
        assert not self.messages
        self.run_site(OPEN, x.UC_X86_REG_ESI, VIEW, {0x48: DATA, 0x4C: 32, 0x50: NAME})
        assert self.calls.pop() == ("open", [MOVIE, NAME, len(path), DATA, 32])

        def message(*expected):
            assert len(self.messages) == 1
            actual = self.messages.pop()
            for i, word in enumerate(expected):
                if word is not None:
                    assert actual[i] == word, (expected, actual)

        self.word(NATIVE, 1280)
        self.word(NATIVE + 4, 720)
        self.run_site(VIEWPORT, cx, MOVIE, {4: NATIVE})
        message(0, 1280, 720)
        self.run_site(ADVANCE, cx, MOVIE, {4: 0x3D000000})
        message(1, 0x3D000000)
        for kind, expected in [(1, 2), (2, 4), (3, 4), (4, 3), (5, 5), (6, 5), (0x1A, 6)]:
            for i, v in enumerate([kind, 3, 65, 110, 0x3F800000, 2]):
                self.word(NATIVE + 4*i, v)
            self.run_site(INPUT, cx, MOVIE, {4: NATIVE})
            event = self.messages.pop()
            assert event[0] == expected, event
            if kind in (1, 2, 3):
                assert event[1:3] == [65, 110]
                if kind != 1:
                    assert event[3] == 2 and (event[4] & 255) == int(kind == 2)
            elif kind in (5, 6):
                assert event[1] == 65 and event[2] & 0xFFFF == 3 + (int(kind == 5) << 8)
            elif kind == 4:
                assert event[1] == 0x3F800000
            else:
                assert event[1] & 0xFFFF == 65
        self.emu.mem_write(NAME, b"root.test\0")
        for caller, tag in [(0x7C748A, 7), (0x7C7682, 8)]:
            self.word(ARG + 8, 177)
            self.emu.reg_write(x.UC_X86_REG_ESI, ARG)
            self.run_site(CREATED, x.UC_X86_REG_EBX, ROOT, {0x18: caller})
            message(tag, 177)
        self.word(ARG + 4, 4)
        self.word(ARG + 8, 42)
        for writer, source in ((0x2882C6, 0x2882C6), (0x61200000, 0)):
            self.run_site(MEMBER, cx, INTERFACE, {0: writer, 4: 177, 8: NAME, 12: ARG, 16: 0})
            message(9, 177, NAME, 9, 4, 42, None, source)
        # Native functions are identified by their installation sites.
        # Neither the function nor the property pointer is exposed.
        for caller, kind in [(0x200CFC, 0), (0x2094F2, 1), (0x221933, 2)]:
            self.run_site(MEMBER, cx, INTERFACE, {0: caller, 4: 177, 8: 1, 12: 1, 16: 1})
            message(15, kind, 177 if kind == 0 else None)
        self.run_site(ELEMENT, cx, INTERFACE, {4: 177, 8: 3, 12: ARG})
        message(10, 177, 3, 4, 42)
        self.run_site(APPEND, cx, INTERFACE, {4: 177, 8: ARG})
        message(11, 177, 4, 42)
        self.run_site(SET, cx, MOVIE, {4: NAME, 8: ARG})
        message(13, NAME, 9, 4, 42)
        # Test the shared 32-bit layout, including the numeric alignment
        # that differs between i686 Linux and Windows for a native f64.
        self.word(ARG + 28, 5)
        self.emu.mem_write(ARG + 32, struct.pack("<d", 3.25))
        self.word(ARG + 52, 0x46)
        self.word(ARG + 56, NATIVE)
        self.word(NATIVE, NAME)
        self.run_site(INVOKE, x.UC_X86_REG_ESI, MOVIE, {0x1C: NAME, 0x24: ARG, 0x28: 3})
        message(12, NAME, 9, 3, 4, 42, None, 5, 0, 0x400A0000, 6, NAME, 9)
        large = DATA + 0x1000
        self.emu.mem_write(large, struct.pack("<6I", 0, 4, 17, 0, 0, 0) * 68)
        self.run_site(INVOKE, x.UC_X86_REG_ESI, MOVIE, {0x1C: NAME, 0x24: large, 0x28: 68})
        message(12, NAME, 9, 68, *([4, 17, None] * 68))
        for caller in [0x22A5AD, 0x22A78D]:
            self.run_site(INVOKE, x.UC_X86_REG_ESI, MOVIE, {0x18: caller, 0x1C: 1})
            assert not self.messages
        for caller, action in [(0x22A518, 1), (0x22A6F8, 0)]:
            self.run_site(INVOKE, x.UC_X86_REG_ESI, MOVIE,
                          {0x18: caller, 0x1C: 1, 0x70: NAME, 0x74: 1})
            message(16, action, 0, NAME, 9)
        for caller, action in [(0x22A5FF, 1), (0x22A7DF, 0)]:
            self.run_site(INVOKE, x.UC_X86_REG_ESI, MOVIE,
                          {0x18: caller, 0x1C: 1, 0x8C: NAME, 0x90: 17})
            message(16, action, 1, NAME, 9, 17)
        self.run_site(INVOKE, x.UC_X86_REG_ESI, MOVIE, {0x18: 0, 0x1C: NAME, 0x24: 1, 0x28: 129})
        message(14, 8, 129)
        self.run_site(CLOSE, x.UC_X86_REG_EAX, VIEW)
        self.run_site(OPEN, x.UC_X86_REG_ESI, VIEW, {0x48: DATA, 0x4C: 32, 0x50: NAME})
        # A conversion request is an uninitialized output, never a
        # string input. Its would-be pointer must not be dereferenced.
        self.word(ARG + 4, 0x86)
        self.word(ARG + 8, 1)
        self.run_site(INVOKE, x.UC_X86_REG_ESI, MOVIE, {0x18: 0, 0x1C: NAME, 0x24: ARG, 0x28: 1})
        message(14, 5, 0x86)
        # A retired view must not even dereference these arguments.
        self.run_site(INVOKE, x.UC_X86_REG_ESI, MOVIE, {0x1C: 1, 0x24: 1, 0x28: 2})
        assert not self.messages
        self.run_site(CLOSE, x.UC_X86_REG_EAX, VIEW)
        self.run_site(INVOKE, x.UC_X86_REG_ESI, MOVIE, {0x1C: 1, 0x24: 1, 0x28: 2})
        assert not self.messages

    def replay(self):
        # The complete after_move hook chain needs more stack than the
        # startup harness (also exercised by check_artefact_hunt_026g).
        self.emu.mem_map(boot.STACK - 0x40000, 0x40000)
        self.word(VIEW + 4, MOVIE)
        self.emu.mem_write(NAME, b"flash_movies/replay_player.swf\0")
        self.run_site(OPEN, x.UC_X86_REG_ESI, VIEW, {0x48: DATA, 0x4C: 32, 0x50: NAME})
        self.word(STATE, 0xA0D6A8)
        self.word(STATE + 12, HANDLER)
        self.word(HANDLER, 0xA03C5C)
        for at, name, count in [(0x505620, "get_state", 1), (0x505CB0, "release_state", 0),
                                (0x2AF940, "callback", 4), (0xE5B60, "sound_query", 0)]:
            self.stubs[at] = (name, count)
            self.emu.hook_add(boot.UC_HOOK_CODE, self.stub, begin=at, end=at)
        world, game, client, holder = (0x61000000 + i * 0x100000 for i in range(4))
        self.emu.mem_map(world, 0x600000, boot.UC_PROT_ALL)
        self.word(world + 0x9C, game)
        self.word(world + 0x1FC + 0x14, holder)
        self.word(world + 0x1FC + 0x18, world)
        self.word(holder + 0x108, VIEW)
        self.word(game + 0x53AC, client)
        # Both classes walk the active places during the other tick
        # handlers. Give them an empty match and default options.
        self.word(client + 0x1F1C48, world + 0x500000)
        self.word(client + 0x1F1C40, world + 0x400000)
        self.word(client + 0x578BC, world + 0x400000)
        self.word(client, 0x9FFB14)
        def action(tag, first=0, second=0):
            return struct.pack("<III", tag, first, second)
        def tick():
            self.run_site(0x1F7C3C, x.UC_X86_REG_EBX, world, {0xC: 0}, 0x1F7C41)
        self.playback = [action(0, 1), struct.pack("<Id", 2, 1.25), action(3, 1),
                         action(4), action(5, 4, 1), action(6, 1), action(1, 1500), action(1, 1550)]
        tick()
        assert not self.native and len(self.playback) == 8  # live match
        self.word(client, 0x9FF344)
        self.word(world + 0x4D4C, world + 0x400000)
        self.run_site(0x25CD00, x.UC_X86_REG_ECX, world + 0x1F8, {8: 0x39, 12: 1}, 0x25CD09)
        assert not self.messages  # the key must wait until the end of the frame
        tick()
        assert len(self.messages) == 2, self.messages
        key, places = self.messages
        assert key[0] == 17 and key[2] == 5 and self.string(key[1]) == "pause"
        assert places[:6] == [18, 0, 0, 0, 0, 0]
        assert len(self.playback) == 1  # stop at a seek
        tick()
        assert len(self.messages) == 2  # unchanged places and no repeated key
        expected = [("button_play_clicked", [1]), ("update_play_speed", [1.25]),
                    ("camera_smooth_changed", [1]), ("select_free_view", []),
                    ("select_player", [4, 1]), ("sound_play", [1]),
                    ("update_position", [1500]), ("update_position", [1550])]
        assert self.native == [op for call in expected for op in ("acquired", call, "released")], self.native
        self.native.clear()
        self.word(HANDLER, 0xA0A91C)
        self.playback = [action(4)]
        tick()
        assert self.native == ["acquired", "released"]
        assert self.messages[-1][:2] == [14, 7]


def main():
    boot.IMPORTS[0xAEFF30] = ("MessageBoxA", 4)
    boot.IMPORTS[0x87020C] = ("ExitProcess", 1)
    boot.IMPORTS[0x87014C] = ("GetModuleFileNameA", 3)
    boot.IMPORTS[0x870150] = ("QueryPerformanceFrequency", 1)
    boot.IMPORTS[0x870158] = ("QueryPerformanceCounter", 1)
    boot.DYNAMIC.update(EXPORTS)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = patch.build(original, "section", Path(patch.default_bin("section")).read_bytes(),
                           None, Path(patch.late_join_bin()).read_bytes())
    built = bytes(built)
    stock = Game(original).sites()
    startup = Game(original).sites(EXCLUSIVE)
    for switch, library in [(None, "valid"), ("off", "valid"), ("cursor", "absent"),
                            ("cursor", "no-export"), ("cursor", "wrong-version"), ("cursor", "short"),
                            ("cursor", "wrong-event"), ("standalone", "wrong-engine"),
                            ("exclusive", "wrong-version")]:
        game = Game(built, switch, library)
        game.start()
        assert game.sites() == stock and game.sites(EXCLUSIVE) == startup
        assert game.loads == int(switch in ("cursor", "standalone", "exclusive")), (switch, library)
    game = Game(built)
    assert game.sites() == stock
    game.start()
    assert game.loads == 1 and all(code[0] == 0xE9 for code in game.sites().values())
    assert all(game.read(site) & 255 != 0xE9 for site in (FACTORY, LOGIN_CALL, RETIRE_EXTERNAL, RETIRE_FUNCTION))
    game.exercise()
    game = Game(built, "standalone")
    game.start()
    assert game.sites(EXCLUSIVE) == startup
    game.retirement()
    game.standalone()
    game = Game(built, "exclusive")
    game.start()
    game.exclusive()
    game.standalone(fallback=False)
    game = Game(built, "exclusive")
    game.start()
    game.close_failed_client()
    for heap in (0, STATE):
        game = Game(built, "exclusive")
        game.start()
        game.refused(heap)
    game = Game(built, "login")
    game.start()
    game.script()
    game = Game(built, "interactive")
    game.start()
    game.control()
    game = Game(built, "interactive")
    game.start()
    game.replay()
    game = Game(built, "compare")
    game.start()
    game.compare()
    game.markers()
    print("Rust UI: original without opt-in or v1 DLL, both menu cursors, pointer and viewport, "
          "one draw on either path, nine screen sites, typed events, native values, comparison, "
          "input ownership, six login and seven replay callbacks, game-thread and handler guards, "
          "factory bypass and refusal, device loss, callback retirement, close, "
          "exclusive startup and resize, paired allocations with no GFx heap")


if __name__ == "__main__":
    main()
