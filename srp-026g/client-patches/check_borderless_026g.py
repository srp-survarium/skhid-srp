#!/usr/bin/env python3
"""Run patch 275 (borderless fullscreen: rust/patches/src/borderless.rs, its lohooks of borderless.toml;
docs/notes/borderless.md, client_patch.md section 3.126) in the default build on a made-up render output,
the original beside it.

    python check_borderless_026g.py <original survarium.exe>

Requires Python `unicorn`. check_hud_options_026g.py's harness runs patch 83's process start (user.cfg
read once: `srp_borderless`, the renderer); then the engine's own res_render_output code runs on a made-up
output (its window, its swap chain desc at +90h as the constructor fills it, the render device with one
IDXGIOutput, the render options, the backend), user32's delayed imports and DXGI's interfaces stubbed and
recorded:

- initialize_swap_chain (0x3CF6C0) to its MakeWindowAssociation (0x3CF766): the original's CreateSwapChain
  of one DISCARD buffer; a borderless run started fullscreen with Windows' DXGI: the factory asked for
  IDXGIFactory5 and its tearing, one CreateSwapChain with two buffers, FLIP_DISCARD and ALLOW_TEARING (no
  tearing: no flag), its swap chain at +CCh; refused: the engine's own call next with the desc as it was;
  a start in a window, an exclusive run (no `srp_borderless`) and DXVK: the original's;
- show (0x3CF600) to its ret: the original's SetFullscreenState(TRUE, the output); borderless: the window a
  popup (WS_POPUP, WS_VISIBLE kept) over the output's monitor (GetDesc's HMONITOR, GetMonitorInfoA), not
  topmost (SetWindowPos HWND_TOP, SWP_SHOWWINDOW|SWP_FRAMECHANGED), +EFh 1, no SetFullscreenState; no
  output: the primary monitor (GetSystemMetrics);
- minimize (0x3CFE80), apply_fullscreen_state (0x3CFDB0), goto_fullscreen (0x3CFE20), each to its ret:
  borderless, no SetFullscreenState and no ShowWindow, +EFh 1 kept or set; the original's calls;
- present (0x3CF7F0) to its ret 4, the window without the focus: the original's GetFullscreenState and its
  minimized window; borderless with the flip swap chain: Present(0, DXGI_PRESENT_ALLOW_TEARING) (vsync:
  (1, 0)), its HRESULT the function's answer, the backend's render target 0 marked changed;
- resize's ResizeBuffers (0x3CFCC4 to past the call): its flags ALLOW_TEARING for the swap chain made with
  it, the original's 0;
- set_size (0x3CF980) to its ret 0Ch, to fullscreen at the size it has: the original's topmost window at
  0,0; borderless: the popup over the monitor; then to a window: the engine's caption and centred window
  in both (and the borderless run's mapping off);
- the cursor (mouse_helper::get_cursor_position 0x25E4B0, set_cursor_position 0x29A680) and the window's
  client size (0x18D60): while the window covers a monitor at 2560,0 of 2560x1440 with a back buffer of
  1920x1080, the system cursor's point is the buffer's (the monitor's centre the buffer's), the game's
  point the monitor's, the client size the buffer's; the original's (and a window's) as they were.
"""
import struct
import sys

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBX, \
    UC_X86_REG_ESP, UC_X86_REG_EBP

import patch_026g as base
import check_hide_ui_026g as hide
import check_hud_options_026g as hud

WORLD = 0x40000000                     # the made-up objects, 1 MiB
OUTPUT, DEVICE, OPTIONS, BACKEND = WORLD, WORLD + 0x1000, WORLD + 0x2000, WORLD + 0x3000
FACTORY, FACTORY5, CHAIN, NEW_CHAIN, DXGI_OUTPUT, D3D = (WORLD + 0x4000 + 0x100 * i for i in range(6))
VTABLES, OUTPUTS, STUBS = WORLD + 0x5000, WORLD + 0x6000, WORLD + 0x8000
HELPER, HELPER_LINK, OUTPUT_WINDOW, ENGINE_WORLD = WORLD + 0x9000, WORLD + 0x9100, WORLD + 0xA000, WORLD + 0xB000
OUT = WORLD + 0xC000                   # the callers' out values
WINDOW, OTHER_WINDOW, HMONITOR = 0x000A0B2C, 0x000C0D0E, 0x00010001
DEVICE_SLOT, OPTIONS_SLOT, BACKEND_SLOT = 0x2260478, 0x2260498, 0x2260490

INITIALIZE, CREATED = 0x3CF6C0, 0x3CF766
SHOW, MINIMIZE, APPLY, GOTO, PRESENT, SET_SIZE = 0x3CF600, 0x3CFE80, 0x3CFDB0, 0x3CFE20, 0x3CF7F0, 0x3CF980
RESIZE_CALL, RESIZE_PAST = 0x3CFCC4, 0x3CFCFD
CURSOR_READ, CURSOR_SET, CLIENT_SIZE = 0x25E4B0, 0x29A680, 0x18D60

GWL_STYLE, GWL_EXSTYLE = 0xFFFFFFF0, 0xFFFFFFEC
WS_POPUP, WS_VISIBLE, WS_CLIPSIBLINGS, WS_CAPTION, WS_SYSMENU = 0x80000000, 0x10000000, 0x04000000, 0xC00000, 0x80000
SHOWN = WS_VISIBLE | WS_CLIPSIBLINGS | WS_CAPTION | WS_SYSMENU   # the game's window as Windows shows it
HWND_TOPMOST, SWP = 0xFFFFFFFF, 0x60
DISCARD, FLIP_DISCARD, ALLOW_TEARING, PRESENT_TEARING = 0, 4, 0x800, 0x200
DXVK_IID = bytes([0x6F, 0x23, 0x6A, 0xC0, 0xE3, 0x5B, 0x8A, 0x44, 0x89, 0x43, 0x89, 0xC6, 0x11, 0xC0, 0xC2, 0xC1])
FACTORY5_IID = bytes([0xF5, 0xE1, 0x32, 0x76, 0x65, 0xEE, 0xCA, 0x4D, 0x87, 0xFD, 0x84, 0xCD, 0x75, 0xF8, 0x83, 0x8D])
S_OK, E_INVALIDARG, E_NOINTERFACE, OCCLUDED = 0, 0x80070057, 0x80004002, 0x087A0001
MONITOR = (2560, 0, 5120, 1440)        # the output's monitor: right of a primary 2560x1440
PRIMARY = (2560, 1440)
BUFFER = (1920, 1080)                  # r_resolution

# user32's delayed import slots: (slot, the stdcall's argument count)
USER32 = {"GetFocus": (0xAEFF48, 0), "IsIconic": (0xAEFF3C, 1), "ShowWindow": (0xAEFEF8, 2),
          "GetWindowLongA": (0xAEFE8C, 2), "SetWindowLongA": (0xAEFF44, 3), "SetWindowPos": (0xAEFEC4, 7),
          "GetSystemMetrics": (0xAEFF04, 1), "GetMonitorInfoA": (0xAEFE94, 2), "GetCursorPos": (0xAEFEB4, 1),
          "SetCursorPos": (0xAEFEB0, 2), "GetClientRect": (0xAEFED0, 2), "GetWindowRect": (0xAEFEC8, 2),
          "GetMenu": (0xAEFE84, 1), "AdjustWindowRectEx": (0xAEFF00, 4)}
# the COM objects' methods: (object, slot, the arguments with `this`)
COM = {"QueryInterface": (FACTORY, 0x0, 3), "Release": (FACTORY, 0x8, 1),
       "MakeWindowAssociation": (FACTORY, 0x20, 3), "CreateSwapChain": (FACTORY, 0x28, 4),
       "Release5": (FACTORY5, 0x8, 1), "CheckFeatureSupport": (FACTORY5, 0x70, 4),
       "Present": (CHAIN, 0x20, 3), "SetFullscreenState": (CHAIN, 0x28, 3),
       "GetFullscreenState": (CHAIN, 0x2C, 3), "ResizeBuffers": (CHAIN, 0x34, 6),
       "NewPresent": (NEW_CHAIN, 0x20, 3), "NewResizeBuffers": (NEW_CHAIN, 0x34, 6),
       "NewSetFullscreenState": (NEW_CHAIN, 0x28, 3), "NewGetFullscreenState": (NEW_CHAIN, 0x2C, 3),
       "GetDesc": (DXGI_OUTPUT, 0x1C, 2)}


class Run(hud.Run):
    def __init__(self, data):
        super().__init__(data)
        self.emu.mem_map(WORLD, 0x100000, UC_PROT_ALL)
        self.display_stubs = {}
        at = STUBS
        for name, (_, pops) in USER32.items():
            self.display_stubs[name] = at
            self.emu.mem_write(at, b"\xC2" + struct.pack("<H", 4 * pops))
            self.emu.hook_add(UC_HOOK_CODE, self.display_call, begin=at, end=at, user_data=name)
            at += 0x10
        for name, (_, _, pops) in COM.items():
            self.display_stubs[name] = at
            self.emu.mem_write(at, b"\xC2" + struct.pack("<H", 4 * pops))
            self.emu.hook_add(UC_HOOK_CODE, self.display_call, begin=at, end=at, user_data=name)
            at += 0x10

    def world(self, windowed=False, chain=CHAIN, outputs=1, factory5=True, tearing=True, flip=True, focused=True,
              style=SHOWN, in_state=1, size=BUFFER, desc=(1, DISCARD, 0), dxvk=False):
        """The made-up output (its window `style`, windowed or fullscreen, +EFh `in_state`, its desc the
        constructor's at `size`, its swap chain `chain`), the device (its factory: as an IDXGIFactory5 or not,
        tearing or not, the flip model taken or refused; `outputs` IDXGIOutputs), the options, the backend."""
        emu = self.emu
        emu.mem_write(WORLD, bytes(0x8000))
        for name, (slot, _) in USER32.items():
            self.word(slot, self.display_stubs[name])
        for name, (obj, slot, _) in COM.items():
            vtable = VTABLES + (obj - FACTORY)
            self.word(obj, vtable)
            self.word(vtable + slot, self.display_stubs[name])
        self.word(DEVICE_SLOT, DEVICE)
        self.word(OPTIONS_SLOT, OPTIONS)
        self.word(BACKEND_SLOT, BACKEND)
        self.word(DEVICE + 0x128, FACTORY)
        self.word(DEVICE + 0x17C, D3D)
        self.word(DEVICE + 0x184, OUTPUTS)
        self.word(DEVICE + 0x188, OUTPUTS + 4 * outputs)
        self.word(OUTPUTS, DXGI_OUTPUT)
        self.word(DEVICE + 0x1A8, PRIMARY[0])
        self.word(DEVICE + 0x1AC, PRIMARY[1])
        emu.mem_write(DEVICE + 0x1BC, b"\x01")
        self.word(OPTIONS + 0xD0, 0)                       # r_monitor_index
        o = OUTPUT
        for offset, value in ((0x90, size[0]), (0x94, size[1]), (0xA0, 0x1C), (0xAC, 1), (0xB4, 0x20), (0xB8, desc[0]),
                              (0xBC, WINDOW), (0xC0, 1), (0xC4, desc[1]), (0xC8, desc[2]), (0xCC, chain or 0),
                              (0xDC, WS_CAPTION | WS_SYSMENU), (0xE0, 0), (0xE4, WINDOW)):
            self.word(o + offset, value)
        emu.mem_write(o + 0xEC, bytes([1, int(windowed), 0, in_state]))
        self.style, self.focused = [style, 0x100], focused
        self.factory5, self.tearing, self.flip, self.dxvk = factory5, tearing, flip, dxvk
        self.display_calls = []

    def display_call(self, emu, address, size, name):
        sp = emu.reg_read(UC_X86_REG_ESP)
        arg = lambda i: self.read(sp + 4 + 4 * i)
        result, record = 1, (name,)
        if name == "GetFocus":
            result, record = (WINDOW if self.focused else OTHER_WINDOW), None
        elif name == "IsIconic":
            result, record = 0, None
        elif name == "ShowWindow":
            record = (name, arg(0), arg(1))
        elif name in ("GetWindowLongA", "SetWindowLongA"):
            assert arg(0) == WINDOW and arg(1) in (GWL_STYLE, GWL_EXSTYLE), (name, hex(arg(1)))
            index = 0 if arg(1) == GWL_STYLE else 1
            result = self.style[index]
            if name == "SetWindowLongA":
                self.style[index] = arg(2)
                record = (name, arg(1), arg(2))
            else:
                record = None
        elif name == "SetWindowPos":
            record = (name, arg(0), arg(1), *[struct.unpack("<i", struct.pack("<I", arg(i)))[0] for i in (2, 3)],
                      arg(4), arg(5), arg(6))
        elif name == "GetSystemMetrics":            # the screen's size, or SM_CYCAPTION (the cursor's, once)
            result, record = {0: PRIMARY[0], 1: PRIMARY[1], 4: 23}[arg(0)], (name, arg(0)) if arg(0) < 2 else None
        elif name == "GetMonitorInfoA":
            assert arg(0) == HMONITOR and self.read(arg(1)) == 40, (hex(arg(0)), self.read(arg(1)))
            emu.mem_write(arg(1) + 4, struct.pack("<4i", *MONITOR))
            record = (name,)
        elif name == "GetDesc":
            assert arg(0) == DXGI_OUTPUT
            emu.mem_write(arg(1), bytes(0x5C))
            self.word(arg(1) + 0x58, HMONITOR)
            result, record = S_OK, None
        elif name == "GetCursorPos":
            emu.mem_write(arg(0), struct.pack("<ii", *self.cursor))
            record = None
        elif name == "SetCursorPos":
            record = (name, *struct.unpack("<ii", struct.pack("<II", arg(0), arg(1))))
        elif name == "GetClientRect":
            emu.mem_write(arg(1), struct.pack("<4i", 0, 0, *self.client))
        elif name == "GetWindowRect":
            emu.mem_write(arg(1), struct.pack("<4i", *self.window_rect))
        elif name == "GetMenu":
            result, record = 0, None
        elif name == "AdjustWindowRectEx":
            left, top, right, bottom = struct.unpack("<4i", bytes(emu.mem_read(arg(0), 16)))
            emu.mem_write(arg(0), struct.pack("<4i", left - 3, top - 26, right + 3, bottom + 3))
            record = None
        elif name == "QueryInterface":
            asked = bytes(emu.mem_read(arg(1), 16))
            assert asked in (FACTORY5_IID, DXVK_IID), asked.hex()
            answer = (FACTORY if self.dxvk else 0) if asked == DXVK_IID else (FACTORY5 if self.factory5 else 0)
            self.word(arg(2), answer)
            result = S_OK if answer else E_NOINTERFACE
        elif name == "CheckFeatureSupport":
            assert arg(1) == 0 and arg(3) == 4
            self.word(arg(2), int(self.tearing))
            result = S_OK
        elif name == "CreateSwapChain":
            assert arg(0) == FACTORY and arg(1) == D3D and arg(2) == OUTPUT + 0x90
            desc = struct.unpack("<15I", bytes(emu.mem_read(arg(2), 0x3C)))
            record = (name, desc[10], desc[13], desc[14], desc[0], desc[1], desc[11])
            refused = desc[13] == FLIP_DISCARD and not self.flip
            self.word(arg(3), 0 if refused else NEW_CHAIN)
            result = E_INVALIDARG if refused else S_OK
        elif name in ("Present", "NewPresent"):
            record, result = (name, arg(1), arg(2)), OCCLUDED
        elif name in ("ResizeBuffers", "NewResizeBuffers"):
            record, result = (name, arg(1), arg(2), arg(3), arg(4), arg(5)), S_OK
        elif name in ("SetFullscreenState", "NewSetFullscreenState"):
            record, result = ("SetFullscreenState", arg(1), arg(2)), S_OK
        elif name in ("GetFullscreenState", "NewGetFullscreenState"):
            self.word(arg(1), 0)
            if arg(2):
                self.word(arg(2), 0)
            result, record = S_OK, None
        elif name in ("MakeWindowAssociation", "Release", "Release5"):
            record, result = ((name, arg(2)) if name == "MakeWindowAssociation" else (name,)), 0
        if record is not None:
            self.display_calls.append(record)
        emu.reg_write(UC_X86_REG_EAX, result & 0xFFFFFFFF)

    def call(self, start, stops, args=(), regs=None, pushed=True):
        """`start` with `args` on the stack under a sentinel return (pushed) or the stack as it is: the
        registers, ESP, the calls made and the log's new lines."""
        sp = hide.STACK + 0x8000 - 4 * (len(args) + 1)
        self.word(sp, hide.SENTINEL)
        for i, a in enumerate(args):
            self.word(sp + 4 + 4 * i, a)
        self.display_calls, logged = [], len(self.logged)
        after, esp = self.run(start, tuple(stops) + (hide.SENTINEL,), sp, {**hide.GAME, **(regs or {})})
        return self.stopped, after, esp - sp, list(self.display_calls), self.logged[logged:]

    def state(self):
        return self.read(OUTPUT + 0xEF, 1)[0]


def started(data, cfg, **world):
    r = Run(data)
    kept, _ = r.process_start(user_cfg=cfg, **world)
    assert kept
    return r


def main():
    original = open(sys.argv[1], "rb").read()
    patched, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                            open(base.late_join_bin(), "rb").read())
    failed = 0

    def expect(ok, text):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {text}")

    on = b"r_fullscreen on\r\nsrp_borderless on\r\n"
    off = b"r_fullscreen on\r\n"
    stock_desc = lambda: ("CreateSwapChain", 1, DISCARD, 0, *BUFFER, WINDOW)
    flip_desc = lambda flags: ("CreateSwapChain", 2, FLIP_DISCARD, flags, *BUFFER, WINDOW)

    print("the start: user.cfg's srp_borderless, read once with the renderer")
    r = Run(patched)
    _, _ = r.process_start(user_cfg=on)
    expect(b"borderless: on" in r.logged, f"`srp_borderless on`: said ({r.logged[-200:]})")
    r = Run(patched)
    _, _ = r.process_start(user_cfg=off)
    expect(b"borderless" not in r.logged, "no line: nothing said")

    print("initialize_swap_chain: the swap chain")
    cases = [
        # (what, user.cfg, the world, the original's calls, the build's, the swap chain at +CCh, its desc words)
        ("an exclusive run (no srp_borderless)", off, {}, [stock_desc()], NEW_CHAIN, (1, DISCARD, 0)),
        ("borderless, started fullscreen, tearing", on, {}, [("QueryInterface",), ("QueryInterface",), ("CheckFeatureSupport",),
                                                              ("Release5",), flip_desc(ALLOW_TEARING)],
         NEW_CHAIN, (2, FLIP_DISCARD, ALLOW_TEARING)),
        ("borderless, a factory without tearing", on, {"tearing": False},
         [("QueryInterface",), ("QueryInterface",), ("CheckFeatureSupport",), ("Release5",), flip_desc(0)], NEW_CHAIN, (2, FLIP_DISCARD, 0)),
        ("borderless, no IDXGIFactory5 (before Windows 10 1607)", on, {"factory5": False},
         [("QueryInterface",), ("QueryInterface",), flip_desc(0)], NEW_CHAIN, (2, FLIP_DISCARD, 0)),
        ("borderless, the flip model refused (before Windows 10): the engine's own call after", on, {"flip": False},
         [("QueryInterface",), ("QueryInterface",), ("CheckFeatureSupport",), ("Release5",), flip_desc(ALLOW_TEARING), stock_desc()],
         NEW_CHAIN, (1, DISCARD, 0)),
        ("borderless, the factory is DXVK's (a Wine prefix's): the engine's own call", on, {"dxvk": True},
         [("QueryInterface",), ("Release",), stock_desc()], NEW_CHAIN, (1, DISCARD, 0)),
        ("borderless, started in a window", on, {"windowed": True}, [stock_desc()], NEW_CHAIN, (1, DISCARD, 0)),
    ]
    for what, cfg, world, wanted, chain, words in cases:
        a, b = started(original, cfg), started(patched, cfg)
        for x in (a, b):
            x.world(chain=None, **world)
        a_stop, a_regs, a_sp, a_calls, _ = a.call(INITIALIZE, (CREATED,), regs={UC_X86_REG_EAX: OUTPUT})
        b_stop, b_regs, b_sp, b_calls, b_log = b.call(INITIALIZE, (CREATED,), regs={UC_X86_REG_EAX: OUTPUT})
        desc = tuple(b.read(OUTPUT + o) for o in (0xB8, 0xC4, 0xC8))
        expect(a_stop == b_stop == CREATED and a_sp == b_sp and a_regs[UC_X86_REG_EDI] == b_regs[UC_X86_REG_EDI]
               and a_calls == [stock_desc()] and b_calls == wanted and b.read(OUTPUT + 0xCC) == chain
               and desc == words,
               f"{what}: {b_calls}, desc {desc}, at MakeWindowAssociation with the stack as the original's "
               f"({b_log.decode(errors='replace').strip()})")
    a, b = Run(original), started(patched, b"r_fullscreen on\r\nsrp_borderless on\r\nsrp_dxvk on\r\n",
                                  vulkan=(hud.vk_version(1, 4, 303), 2))
    b.world(chain=None)
    b_stop, _, _, b_calls, b_log = b.call(INITIALIZE, (CREATED,), regs={UC_X86_REG_EAX: OUTPUT})
    expect(b_stop == CREATED and b_calls == [stock_desc()] and b"DXVK" in b_log,
           f"borderless under DXVK: the engine's swap chain ({b_calls}; {b_log})")

    def flip_run(**world):
        """A borderless run whose flip swap chain (tearing) was made, the output fullscreen."""
        r = started(patched, on)
        r.world(chain=None)
        r.call(INITIALIZE, (CREATED,), regs={UC_X86_REG_EAX: OUTPUT})
        r.world(chain=NEW_CHAIN, desc=(2, FLIP_DISCARD, ALLOW_TEARING), **world)
        return r

    print("show, the first frame")
    a = started(original, on)
    a.world(in_state=0)
    a_stop, _, a_sp, a_calls, _ = a.call(SHOW, (), regs={UC_X86_REG_ESI: OUTPUT})
    expect(a_stop == hide.SENTINEL and a_calls == [("SetFullscreenState", 1, DXGI_OUTPUT)] and a.state() == 1,
           f"the original: SetFullscreenState(TRUE, the output) ({a_calls})")
    for what, cfg, outputs, rect, kind in [
        ("borderless: the output's monitor", on, 1, MONITOR, b"the fullscreen output's monitor"),
        ("borderless, no output at r_monitor_index: the primary monitor", on, 0, (0, 0, *PRIMARY),
         b"the primary monitor"),
    ]:
        b = flip_run(in_state=0, outputs=outputs)
        b_stop, _, b_sp, b_calls, b_log = b.call(SHOW, (), regs={UC_X86_REG_ESI: OUTPUT})
        place = ("SetWindowPos", WINDOW, 0, rect[0], rect[1], rect[2] - rect[0], rect[3] - rect[1], SWP)
        metrics = [] if outputs else [("GetSystemMetrics", 0), ("GetSystemMetrics", 1)]
        wanted = ([("GetMonitorInfoA",)] if outputs else metrics) + [("SetWindowLongA", GWL_STYLE, WS_POPUP | WS_VISIBLE),
                                                                     place]
        expect(b_stop == hide.SENTINEL and b_sp == a_sp and b_calls == wanted and b.state() == 1
               and b.style[0] == WS_POPUP | WS_VISIBLE and kind in b_log,
               f"{what}: a popup over it, not topmost, no SetFullscreenState, +EFh 1 ({b_calls}; "
               f"{b_log.decode(errors='replace').strip()})")
    b = started(patched, off)
    b.world(in_state=0)
    b_stop, _, _, b_calls, _ = b.call(SHOW, (), regs={UC_X86_REG_ESI: OUTPUT})
    expect(b_calls == a_calls, f"an exclusive run: the original's ({b_calls})")

    print("the focus lost and back, the state applied")
    for what, start, args, a_wanted, state_before in [
        ("minimize (WM_ACTIVATE WA_INACTIVE)", MINIMIZE, (),
         [("SetFullscreenState", 0, DXGI_OUTPUT), ("ShowWindow", WINDOW, 11)], 1),
        ("apply_fullscreen_state (resize)", APPLY, (1,), [("SetFullscreenState", 1, DXGI_OUTPUT)], 0),
        ("goto_fullscreen (each tick), the state lost", GOTO, (), [("SetFullscreenState", 1, DXGI_OUTPUT)], 0),
    ]:
        a = started(original, on)
        a.world(in_state=state_before)
        a_stop, _, a_sp, a_calls, _ = a.call(start, (), args, {UC_X86_REG_ESI: OUTPUT})
        expect(a_stop == hide.SENTINEL and a_calls == a_wanted, f"{what}, the original: {a_calls}")
        if start == GOTO:
            continue
        b = flip_run(in_state=state_before)
        b_stop, _, b_sp, b_calls, _ = b.call(start, (), args, {UC_X86_REG_ESI: OUTPUT})
        expect(b_stop == hide.SENTINEL and b_sp == a_sp and b_calls == [] and b.state() == 1,
               f"{what}, borderless: nothing asked of DXGI or the window, +EFh 1 ({b_calls})")
    b = flip_run(in_state=1)
    b_stop, _, _, b_calls, _ = b.call(GOTO, (), (), {UC_X86_REG_ESI: OUTPUT})
    expect(b_stop == hide.SENTINEL and b_calls == [], f"goto_fullscreen, borderless (+EFh kept 1): nothing ({b_calls})")

    print("present, the window without the focus")
    a = started(original, on)
    a.world(focused=False)
    a_stop, a_regs, a_sp, a_calls, _ = a.call(PRESENT, (), (0,), {UC_X86_REG_EAX: OUTPUT})
    expect(a_stop == hide.SENTINEL and a_calls == [("ShowWindow", WINDOW, 6), ("Present", 0, 0)] and a.state() == 0,
           f"the original: GetFullscreenState windowed, the window minimized, +EFh 0, then Present ({a_calls})")
    for vsync, flags in ((0, PRESENT_TEARING), (1, 0)):
        b = flip_run(focused=False)
        b.emu.mem_write(BACKEND + 0x71, b"\0")
        b_stop, b_regs, b_sp, b_calls, _ = b.call(PRESENT, (), (vsync,), {UC_X86_REG_EAX: OUTPUT})
        expect(b_stop == hide.SENTINEL and b_sp == a_sp and b_calls == [("NewPresent", vsync, flags)]
               and b_regs[UC_X86_REG_EAX] == OCCLUDED and b.state() == 1
               and b.read(BACKEND + 0x71, 1) == b"\x01" and b_regs[UC_X86_REG_ESI] == a_regs[UC_X86_REG_ESI],
               f"borderless, sync interval {vsync}: no fullscreen check, Present({vsync}, {flags:#x}) answered, "
               f"the back buffer bound again at the next flush ({b_calls})")
    b = started(patched, on)
    b.world(windowed=True)
    b.call(INITIALIZE, (CREATED,), regs={UC_X86_REG_EAX: OUTPUT})
    b.world(focused=False)
    b_stop, _, _, b_calls, _ = b.call(PRESENT, (), (0,), {UC_X86_REG_EAX: OUTPUT})
    expect(b_calls == [("Present", 0, 0)] and b.state() == 1,
           f"borderless with the engine's swap chain (a start in a window, then fullscreen): no fullscreen check, "
           f"the engine's own Present(0, 0) ({b_calls})")

    print("resize's ResizeBuffers")
    stock_run = started(original, on)
    stock_run.world()
    for what, r, chain, flags in [("the original", stock_run, CHAIN, 0),
                                  ("borderless, tearing", flip_run(), NEW_CHAIN, ALLOW_TEARING)]:
        regs = {UC_X86_REG_ESI: OUTPUT, UC_X86_REG_EBX: 0}
        stop, _, sp, calls, _ = r.call(RESIZE_CALL, (RESIZE_PAST,), (), regs)
        name = "ResizeBuffers" if chain == CHAIN else "NewResizeBuffers"
        expect(stop == RESIZE_PAST and calls == [(name, 1 if chain == CHAIN else 2, *BUFFER, 0x1C, flags)],
               f"{what}: ResizeBuffers' flags {flags:#x} ({calls})")

    print("set_size: Settings to fullscreen, then to a window")
    a = started(original, on)
    a.world()
    a_stop, _, a_sp, a_calls, _ = a.call(SET_SIZE, (), (BUFFER[0], 1, 0), {UC_X86_REG_ESI: OUTPUT,
                                                                           UC_X86_REG_EAX: BUFFER[1]})
    expect(a_stop == hide.SENTINEL and a_calls == [("SetWindowPos", WINDOW, HWND_TOPMOST, 0, 0, *BUFFER, SWP)],
           f"the original: the topmost window at 0,0 ({a_calls})")
    b = flip_run()
    b_stop, _, b_sp, b_calls, _ = b.call(SET_SIZE, (), (BUFFER[0], 1, 0), {UC_X86_REG_ESI: OUTPUT,
                                                                           UC_X86_REG_EAX: BUFFER[1]})
    cover = [("GetMonitorInfoA",), ("SetWindowLongA", GWL_STYLE, WS_POPUP | WS_VISIBLE),
             ("SetWindowPos", WINDOW, 0, MONITOR[0], MONITOR[1], 2560, 1440, SWP)]
    expect(b_stop == hide.SENTINEL and b_sp == a_sp and b_calls == cover, f"borderless: the popup over the monitor ({b_calls})")

    def cursor_world(r, windowed):
        r.word(HELPER + 4, HELPER_LINK)
        r.word(HELPER_LINK, OUTPUT_WINDOW)
        r.emu.mem_write(HELPER + 8, b"\0")
        r.word(OUTPUT_WINDOW + 0x108, BUFFER[0])
        r.word(OUTPUT_WINDOW + 0x10C, BUFFER[1])
        r.word(OUTPUT_WINDOW + 0x110, WINDOW)
        r.emu.mem_write(OUTPUT_WINDOW + 0x114, bytes([int(windowed)]))
        r.word(ENGINE_WORLD + 0x2E4, WINDOW)

    def read_cursor(r, at):
        r.cursor = at
        r.call(CURSOR_READ, (), (OUT, OUT + 4), {UC_X86_REG_ECX: HELPER})
        return struct.unpack("<ii", bytes(r.emu.mem_read(OUT, 8)))

    def set_cursor(r, at):
        _, _, _, calls, _ = r.call(CURSOR_SET, (), at, {UC_X86_REG_EDI: HELPER})
        return calls

    def client(r):
        r.emu.mem_write(OUT, bytes(8))
        _, regs, _, calls, _ = r.call(CLIENT_SIZE, (), (OUT,), {UC_X86_REG_ECX: ENGINE_WORLD})
        return struct.unpack("<ff", bytes(r.emu.mem_read(OUT, 8))), regs[UC_X86_REG_EAX] == OUT, calls

    print("the cursor and the window's size while the window covers its monitor")
    for r in (a, b):
        cursor_world(r, False)
        r.client, r.window_rect = (2560, 1440), MONITOR
    centre = (MONITOR[0] + 1280, 720)
    expect(read_cursor(a, (960, 540)) == (960, 540) and read_cursor(a, centre) == (BUFFER[0], 720),
           "the original fullscreen: the desktop's point clamped to the buffer, its origin 0,0")
    got = [read_cursor(b, p) for p in (centre, (MONITOR[0], 0), (MONITOR[2] - 1, 1439), (100, 100), (6000, 2000))]
    expect(got == [(960, 540), (0, 0), (1919, 1079), (0, 100 * 1080 // 1440 + 0), (1920, 1080)],
           f"borderless: the monitor's point is the buffer's, a point off the monitor clamped by the engine ({got})")
    expect(set_cursor(a, (960, 540)) == [("SetCursorPos", 960, 540)], "the original: SetCursorPos(the point)")
    expect(set_cursor(b, (960, 540)) == [("SetCursorPos", *centre)] and set_cursor(b, (1920, 1080))
           == [("SetCursorPos", MONITOR[2] - 1, 1439)],
           "borderless: the buffer's centre is the monitor's, its far corner the monitor's last pixel")
    size, answered, calls = client(a)
    expect(size == (2560.0, 1440.0) and answered and calls == [("GetClientRect",)], f"the original: GetClientRect ({size})")
    size, answered, calls = client(b)
    expect(size == (1920.0, 1080.0) and answered and calls == [], f"borderless: the buffer's size, no GetClientRect ({size})")

    a_stop, _, a_sp, a_calls, _ = a.call(SET_SIZE, (), (BUFFER[0], 0, 0), {UC_X86_REG_ESI: OUTPUT,
                                                                           UC_X86_REG_EAX: BUFFER[1]})
    b_stop, _, b_sp, b_calls, b_log = b.call(SET_SIZE, (), (BUFFER[0], 0, 0), {UC_X86_REG_ESI: OUTPUT,
                                                                               UC_X86_REG_EAX: BUFFER[1]})
    expect(a_stop == b_stop == hide.SENTINEL and a_sp == b_sp and b_calls == a_calls
           and ("SetWindowLongA", GWL_STYLE, WS_CAPTION | WS_SYSMENU) in b_calls and b"a window again" in b_log,
           f"to a window: the engine's caption and centred window in both ({b_calls})")
    for r in (a, b):
        cursor_world(r, True)
        r.client, r.window_rect = BUFFER, (317, 154, 317 + 6 + BUFFER[0], 154 + 29 + BUFFER[1])
    expect(read_cursor(b, (500, 400)) == read_cursor(a, (500, 400)) and client(b)[0] == client(a)[0]
           and set_cursor(b, (10, 10)) == set_cursor(a, (10, 10)),
           "a window in a borderless run: the cursor and the size the original's")

    print("FAIL" if failed else "pass")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
