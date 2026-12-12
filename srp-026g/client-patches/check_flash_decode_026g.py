#!/usr/bin/env python3
"""Run patch 378 (the Rust patch `flash_decode`: the menus' embedded bitmaps
and the hud's minimaps are decoded when first drawn, not when their movie
loads) in the default build, the original beside, and a broken build (the
site's bytes the original's again: the hook not installed) that must answer
as the original.

    python check_flash_decode_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are and the
game's own code runs: the image sources, the images, zlib and libjpeg.
Answered here (each call kept): Scaleform's heap (its vtable's aligned Alloc
+24h, Alloc +28h, Free +30h, AllocAutoHeap +38h, GetAllocHeap +3Ch: a bump
allocator), the texture manager's format questions (its vtable +48h, +4Ch:
GetTextureUseCaps 0x2BE100 itself runs and answers 132h), kernel32's imports
(GetCurrentThreadId: 77h), the CRT's atexit, _setjmp3 (0: libjpeg raises no
error here) and getenv, and the engine's malloc and free (libjpeg's memory).

The answers: ImageSource::IsDecodeOnlyImageCompatible (0x5225A0) called as
each CreateCompatibleImage calls it, on a zlib source (DefineBitsLossless)
or the JPEG reader's wrapper source (DefineBitsJPEG3), with the image's
heap named as a movie's data heap, off the render thread unless said:
  menus       every bitmap of lobby_menu, main_menu and login_menu: yes;
              the original: no
  minimaps    the hud's squares of 458, 512 and 567 pixels: yes
  hud         the hud's other bitmaps (1280 x 720, 342 x 2048, 1244 x 505,
              460 x 288, 107 x 107, 457 x 457, 512 x 511): no, as the original
  others      another movie's (cursor, player_icons, replay_player), a
              view's heap, no heap: no, as the original
  thread      a menu's bitmap on the render thread, or with a manager any
              thread may use: no, as the original (the texture is made now)
  map         a menu's bitmap whose use asks for a map: no, as the original
  cache       a manager with a texture cache: yes in both
  no manager  no texture manager: yes in both (the site is not reached)
Every call returns to its caller with EBX, ESI, EDI and EBP kept and 4
bytes popped.

The pictures: a bitmap tag's bytes in a MemoryFile (0x2AEE70) named as the
engine names a movie's, its image source made as the tag's loader makes it,
and the source's CreateCompatibleImage (+3Ch) with the movie's data heap:
  lossless    DefineBitsLossless2, format 5: 61 x 37 in the lobby's movie
              and a minimap's 458 x 458 in the hud's (premultiplied ARGB
              made here, zlib'd), and DefineBitsLossless, format 5 (no
              alpha) in the main menu's: a ZlibImageSource (0x59BF50). The
              movies have no other lossless format
  JPEG3       DefineBitsJPEG3 in the lobby's movie: a 23 x 17 JPEG and its
              alphas zlib'd, a MemoryBufferJpegImageWithZlibAlphas
              (0x59C3E0) in the JPEG reader's wrapper source
  JPEG2       DefineBitsJPEG2 in the main menu's movie: the JPEG alone, the
              JPEG reader's CreateImageSource (0x50B520)
  DefineBits  DefineBits in the login's movie, no JPEG tables (the menus'
              JPEGTables tags are empty): the JPEG alone, the same source
              without its flag, whose input the load makes another way
              (CreateInput 0x50B0F0) than the draw
For each:
  the original   a RawImage, decoded at once (its alphas the picture's)
  the build      an image that holds its own copy of the tag's bytes (a
                 MemoryBufferZlibImage; the JPEG3 image itself; a
                 JPEG::MemoryBufferImage). The file's bytes are then
                 overwritten (the engine's movie buffer is gone after the
                 load) and the image decoded twice, as a texture's first
                 draw does (its Decode, +20h): into a RawImage's planes with
                 CopyScanlineDefault, the same bytes as the original's
                 RawImage; and into a destination of another format with a
                 scanline copy that records what it is handed: the same rows
                 in the same order, which is what the original's RawImage
                 hands the texture's copy (RawImage::Decode 0x522F00)
Not run: a DefineBits tag with JPEG tables (no movie of the game has them;
its source and its kept image start libjpeg from the tables the same way,
ReadHeader 0x50B2F8 and Decode 0x50B4A1), and the texture's own upload.
"""
import base64
import os
import struct
import sys
import zlib

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE, UcError
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EBX, UC_X86_REG_ESP, UC_X86_REG_EBP, \
    UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])    # a span hook's bytes (patch_026g.RUST_HOOKS)
import patch_026g as base

IS_DECODE_ONLY = 0x5225A0
SITE, SPAN = 0x5225AB, 5
GLOBAL_HEAP = 0xAF30E0
ZLIB_SOURCE_VT, WRAPPER_SOURCE_VT, MANAGER_VTABLE, ZLIB_SUPPORT_VT = 0x8C38F8, 0x8BD8D0, 0xA0E2BC, 0xA0D624
RAW_IMAGE_VT, BUFFER_ZLIB_IMAGE_VT, JPEG_ALPHA_IMAGE_VT, JPEG_BUFFER_IMAGE_VT = 0x8BE8A8, 0x8C39B8, 0x8C3940, 0x8BD948
JPEG_READER, JPEG_ALPHA_IMAGE = 0xA644E0, 0x59C3E0
MEMORY_FILE, ZLIB_SOURCE, RAW_IMAGE_CREATE, COPY_DEFAULT = 0x2AEE70, 0x59BF50, 0x524150, 0x521E10
ATEXIT, SETJMP, GETENV, MALLOC, FREE = 0x421D91, 0x8253DC, 0x443900, 0xF7650, 0xF76B0
THIS_THREAD, RENDER_THREAD = 0x77, 0x99
R8G8B8A8, B8G8R8A8, R8G8B8 = 1, 2, 3

DATA, STACK, STUBS, SENTINEL, ARENA = 0x30000000, 0x31000000, 0x32000000, 0x33000000, 0x40000000
ARENA_SIZE = 0x2000000
HEAP, HEAP_VT, MOVIE_HEAP, NAME, MANAGER, MANAGER_VT, ARGS, SOURCE, WRAPPED, WRAPPED_VT, SIZE, PATH = (
    DATA + 0x1000 * i for i in range(12))
CALLER = {UC_X86_REG_EBX: 0x0B0B0B0B, UC_X86_REG_ESI: 0x05050505, UC_X86_REG_EDI: 0x0E0E0E0E,
          UC_X86_REG_EBP: 0x0019FF00}

# kernel32 imports the run may call: (pops, result)
KERNEL32 = {"InterlockedExchangeAdd": (8, None), "InterlockedExchange": (8, None),
            "GetCurrentProcessId": (0, 0x2A), "GetCurrentThreadId": (0, THIS_THREAD),
            "CreateFileA": (0x1C, 0x44), "WriteFile": (0x14, 1), "CloseHandle": (4, 1),
            "GetEnvironmentVariableA": (0xC, 0), "QueryPerformanceCounter": (4, 1),
            "QueryPerformanceFrequency": (4, 1), "GetLastError": (0, 0), "SetLastError": (4, 0),
            "CreateDirectoryA": (8, 1), "GetFileAttributesA": (4, 0xFFFFFFFF), "GetLocalTime": (4, 0),
            "GetSystemTimeAsFileTime": (4, 0), "FindFirstFileA": (8, 0xFFFFFFFF), "FindClose": (4, 1),
            "GetFileSizeEx": (8, 0), "SetFilePointerEx": (0x14, 1), "GetModuleFileNameA": (0xC, 0),
            "LoadLibraryA": (4, 0x10000), "GetProcAddress": (8, 0), "InitializeCriticalSection": (4, 0),
            "EnterCriticalSection": (4, 0), "LeaveCriticalSection": (4, 0), "DeleteCriticalSection": (4, 0)}


def imports(data):
    """{IAT slot VA: name} of the image's import directory."""
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    rva = struct.unpack_from("<I", data, pe + 0x80)[0]
    sections = [(base.IMAGE_BASE + r, v, raw) for _, r, v, raw, _, _ in base.Headers(data).sections(data)]

    def off(r):
        va = base.IMAGE_BASE + r
        return next(raw + va - s for s, v, raw in sections if s <= va < s + v)
    out, at = {}, off(rva)
    while True:
        lookup, _, _, _, iat = struct.unpack_from("<IIIII", data, at)
        if not iat:
            return out
        i = 0
        while True:
            entry = struct.unpack_from("<I", data, off(lookup or iat) + 4 * i)[0]
            if not entry:
                break
            if not entry & 0x80000000:
                name = data[off(entry) + 2:].split(b"\0", 1)[0].decode()
                out[base.IMAGE_BASE + iat + 4 * i] = name
            i += 1
        at += 20


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at in (DATA, STACK, STUBS, SENTINEL):
            emu.mem_map(at, 0x100000, UC_PROT_ALL)
        emu.mem_map(ARENA, ARENA_SIZE, UC_PROT_ALL)
        self.stubs, self.calls, self.lines, self.rows, self.top = {}, [], [], [], ARENA
        for slot, name in imports(data).items():
            self.word(slot, self.stub(name, *KERNEL32.get(name, (None, None))))
        emu.hook_add(UC_HOOK_CODE, self.stubbed, begin=STUBS, end=STUBS + 0xFFFFF)
        for address in (ATEXIT, SETJMP, GETENV, MALLOC, FREE):
            emu.hook_add(UC_HOOK_CODE, self.crt, begin=address, end=address)
        # Scaleform's heap: the global one and a movie's are this one object
        for slot in range(0, 0x80, 4):
            self.word(HEAP_VT + slot, self.stub(f"heap+{slot:#x}", None, None))
        for slot, pops, action in ((0x24, 0xC, lambda a: self.alloc(a[0], a[1])),
                                   (0x28, 8, lambda a: self.alloc(a[0])), (0x30, 4, lambda a: 0),
                                   (0x38, 0xC, lambda a: self.alloc(a[1])), (0x3C, 4, lambda a: HEAP)):
            self.word(HEAP_VT + slot, self.stub(f"heap+{slot:#x}", pops, action))
        self.word(HEAP, HEAP_VT)
        self.word(GLOBAL_HEAP, HEAP)
        self.word(MOVIE_HEAP, HEAP_VT)
        self.word(MOVIE_HEAP + 0x40, NAME)
        # the texture manager: the game's vtable, its two format questions answered here
        for slot in range(0, 0x60, 4):
            self.word(MANAGER_VT + slot, self.read(MANAGER_VTABLE + slot))
        self.word(MANAGER_VT + 0x48, self.stub("texture format", 4, lambda a: MANAGER))
        self.word(MANAGER_VT + 0x4C, self.stub("format maps", 4, lambda a: 0))
        self.word(MANAGER, MANAGER_VT)
        # an image the JPEG reader's wrapper source wraps: its format and size asked
        for slot in range(0, 0x40, 4):
            self.word(WRAPPED_VT + slot, self.stub(f"wrapped image+{slot:#x}", None, None))
        self.word(WRAPPED_VT + 0x10, self.stub("wrapped image's format", 0, lambda a: R8G8B8A8))
        self.word(WRAPPED_VT + 0x14, self.stub("wrapped image's size", 4, self.wrapped_size))
        self.word(WRAPPED, WRAPPED_VT)
        self.record = self.stub("scanline copy", 0x14, self.copied)

    # ---- memory and calls ----

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def reg(self, r):
        return self.emu.reg_read(r)

    def stub(self, name, pops, result):
        at = STUBS + 0x10 * len(self.stubs)
        self.stubs[at] = (name, pops, result)
        return at

    def alloc(self, size, align=0x10):
        at = self.top = (self.top + align - 1) & -align
        self.top += (size + 0x1F) & ~0xF
        if self.top > ARENA + ARENA_SIZE:
            raise SystemExit("the check's heap is full")
        return at

    def stubbed(self, emu, address, size, user):
        name, pops, result = self.stubs[address]
        sp = self.reg(UC_X86_REG_ESP)
        if pops is None:
            raise SystemExit(f"the run called {name}, which this check does not answer "
                             f"(from {self.read(sp):#x})")
        args = [self.read(sp + 4 + 4 * n) for n in range(pops // 4)]
        self.calls.append((name, args))
        if name in ("InterlockedExchangeAdd", "InterlockedExchange"):
            value = self.read(args[0])
            self.word(args[0], value + args[1] if name.endswith("Add") else args[1])
        elif name == "WriteFile":
            self.lines.append(bytes(emu.mem_read(args[1], args[2])).decode(errors="replace").strip())
            value = 1
        else:
            value = result(args) if callable(result) else result
        emu.reg_write(UC_X86_REG_EAX, value or 0)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def crt(self, emu, address, size, user):
        """The CRT's atexit (a lock's destructor, never run here), _setjmp3 (libjpeg's error exit, which
        reads the thread's handler chain: 0) and getenv (libjpeg's JPEGMEM: none), and the engine's malloc
        and free (libjpeg's memory): cdecl."""
        sp = self.reg(UC_X86_REG_ESP)
        emu.reg_write(UC_X86_REG_EAX, self.alloc(self.read(sp + 4)) if address == MALLOC else 0)
        emu.reg_write(UC_X86_REG_ESP, sp + 4)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def wrapped_size(self, args):
        self.emu.mem_write(args[0], struct.pack("<II", *self.wrapped))
        return args[0]

    def copied(self, args):                   # stdcall (destination, source, bytes, colour map, argument)
        self.rows.append((args[0], bytes(self.emu.mem_read(args[1], args[2])), args[3], args[4]))
        return 0

    def call(self, function, args=(), ecx=0, pops=None):
        """`function`(args) on `ecx`, from a caller's registers: EAX. The caller's EBX, ESI, EDI and
        EBP must come back, and `pops` bytes of arguments be popped (None: not checked)."""
        emu = self.emu
        sp = STACK + 0x80000 - 4 * len(args) - 4
        self.word(sp, SENTINEL)
        for i, value in enumerate(args):
            self.word(sp + 4 + 4 * i, value)
        for r, value in CALLER.items():
            emu.reg_write(r, value)
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.reg_write(UC_X86_REG_ECX, ecx)
        try:
            emu.emu_start(function, SENTINEL)
        except UcError as error:
            raise SystemExit(f"{function:#x}: {error} at {emu.reg_read(UC_X86_REG_EIP):#x}") from error
        left = emu.reg_read(UC_X86_REG_ESP) - sp - 4
        if any(emu.reg_read(r) != v for r, v in CALLER.items()) or pops not in (None, left):
            raise SystemExit(f"{function:#x}: not back at its caller as it was called (popped {left})")
        return emu.reg_read(UC_X86_REG_EAX)

    def virtual(self, this, slot, args=(), pops=None):
        return self.call(self.read(self.read(this) + slot), args, ecx=this, pops=pops)

    # ---- the made-up objects ----

    def arguments(self, heap_name, use=1, manager=True, render_thread=RENDER_THREAD, cache=0):
        self.emu.mem_write(NAME, heap_name + b"\0")
        self.word(MANAGER + 0x18, render_thread)
        self.word(MANAGER + 0x20, cache)
        self.emu.mem_write(ARGS, struct.pack("<5I", use, MOVIE_HEAP if heap_name else 0,
                                             MANAGER if manager else 0, 0, 0))
        return ARGS

    def answer(self, heap_name, size, wrapper=False, **how):
        """IsDecodeOnlyImageCompatible's AL for a `size` picture made in the heap named `heap_name`."""
        self.emu.mem_write(SOURCE, bytes(0x48))
        if wrapper:
            self.wrapped = size
            self.word(SOURCE, WRAPPER_SOURCE_VT)
            self.word(SOURCE + 8, WRAPPED)
        else:
            self.emu.mem_write(SOURCE, struct.pack("<5I", ZLIB_SOURCE_VT, 1, R8G8B8A8, *size))
        return self.call(IS_DECODE_ONLY, [self.arguments(heap_name, **how)], ecx=SOURCE, pops=4) & 0xFF

    def planes(self, image_data):
        """(the first plane's pitch, its bytes' address) of an ImageData."""
        plane = self.read(image_data + 0xC)
        return self.read(plane + 8), self.read(plane + 0x10)


def data_heap(file):
    return b'MovieData "' + file + b'"'


def answers(data):
    """{case: [(what, the answer)]} on one build."""
    run = Run(data)
    lobby, hud = data_heap(b"lobby_menu.swf"), data_heap(b"hud.swf")
    out = {
        "menus": [(f"{file.decode()} {w} x {h}", run.answer(data_heap(file), (w, h), wrapper))
                  for file, w, h, wrapper in ((b"lobby_menu.swf", 6860, 2100, False), (b"lobby_menu.swf", 72, 72, True),
                                              (b"main_menu.swf", 16, 16, False), (b"main_menu.swf", 1920, 798, True),
                                              (b"login_menu.swf", 1024, 512, True))],
        "minimaps": [(f"hud.swf {side} x {side}", run.answer(hud, (side, side), wrapper))
                     for side, wrapper in ((458, True), (512, False), (512, True), (567, True))],
        "hud": [(f"hud.swf {w} x {h}", run.answer(hud, (w, h), wrapper))
                for w, h, wrapper in ((1280, 720, True), (342, 2048, False), (1244, 505, True), (460, 288, False),
                                      (107, 107, False), (457, 457, True), (512, 511, False))],
        "others": [(name.decode() or "no heap", run.answer(name, (512, 512)))
                   for name in (data_heap(b"cursor.swf"), data_heap(b"player_icons.swf"),
                                data_heap(b"replay_player.swf"), b'MovieView "hud.swf"', b'MovieData "hud.swf', b"")],
        "thread": [("the render thread", run.answer(lobby, (512, 512), render_thread=THIS_THREAD)),
                   ("any thread", run.answer(lobby, (512, 512), render_thread=0))],
        "map": [("MapRenderThread", run.answer(lobby, (512, 512), use=0x81)),
                ("MapSimThread", run.answer(lobby, (512, 512), use=0x41))],
        "cache": [("a texture cache", run.answer(lobby, (512, 512), cache=0x1234)),
                  ("the hud's 1280 x 720", run.answer(hud, (1280, 720), cache=0x1234))],
        "no manager": [("lobby", run.answer(lobby, (512, 512), manager=False)),
                       ("another movie", run.answer(data_heap(b"cursor.swf"), (512, 512), manager=False))],
    }
    if run.lines:
        raise SystemExit(f"the run wrote to the log: {run.lines}")
    return out


# what each case answers: (the build, the original)
EXPECTED = {"menus": (1, 0), "minimaps": (1, 0), "hud": (0, 0), "others": (0, 0), "thread": (0, 0), "map": (0, 0),
            "cache": (1, 1), "no manager": (1, 1)}


# A 23 x 17 baseline JPEG (4:2:0, quality 85) of a noisy gradient, made once with Pillow.
JPEG_SIZE = (23, 17)
JPEG = base64.b64decode(
    "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAUDBAQEAwUEBAQFBQUGBwwIBwcHBw8LCwkMEQ8SEhEPERETFhwXExQaFRERGCEYGh0d"
    "Hx8fExciJCIeJBweHx7/2wBDAQUFBQcGBw4ICA4eFBEUHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4e"
    "Hh4eHh4eHh7/wAARCAARABcDASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUF"
    "BAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVW"
    "V1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi"
    "4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAEC"
    "AxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVm"
    "Z2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq"
    "8vP09fb3+Pn6/9oADAMBAAIRAxEAPwDyDSfCKksFhZj90OVJHYE12mj+FSybGt3ClcjCk9uv5H8M9u/oeheGYZy0URhkaB9koUg+"
    "W+FYAjnBKuDz6g967LTvDMNrbtcXDQRQQozSPIdqJGBlmPTAx61eDxTbSPI4a4wd4q55Xe+Dmm0WXyUkiuAAqvb71lVd65wVVmXO"
    "0ZABz7divZfFllHougmYzW9uzHDXMskiw2wDKDvZASCWIUKOSW9AaK7lxxhcC3RinO2/K4WT7azjr1267n12bcSYnEVlKim0kk9H"
    "v93ax8qn/kP/ABG+k/8A6coK9K8Qf8gGz/7ETTv/AEtgoor7rLvioesf/SYHmcPfxsP/AIo/lTPRP2e/+QY//YPj/wDS29ooor+K"
    "eLf+R5i/8cvzPqs7/wCRhW9f0R//2Q==")


def picture(width, height):
    """(a DefineBitsLossless2 format 5 body's zlib bytes, the picture's rows of alphas)."""
    argb, rows, state = bytearray(), [], 0x2545F491
    for _ in range(height):
        row = bytearray()
        for _ in range(width):
            state = (state * 1103515245 + 12345) & 0xFFFFFFFF
            a = state >> 24
            r, g, b = ((state >> shift & 0xFF) * a // 255 for shift in (16, 8, 0))    # premultiplied
            argb += bytes((a, r, g, b))
            row.append(a)
        rows.append(bytes(row))
    return zlib.compress(bytes(argb), 9), rows


class Lossless:
    """A DefineBitsLossless2 tag's bitmap (format 5: premultiplied ARGB, zlib'd), made here; as the loader
    0x535D00 makes its source (0x536106: bitmap format 4, image format R8G8B8A8)."""
    kept, pixel, formats = BUFFER_ZLIB_IMAGE_VT, 4, (4, R8G8B8A8)

    def __init__(self, width, height):
        self.size, self.name = (width, height), f"a {width} x {height} lossless bitmap with alpha"
        self.body, self.alphas = picture(width, height)

    def source(self, run, file, support):
        run.emu.mem_write(SIZE, struct.pack("<II", *self.size))
        source = run.alloc(0x48)
        # ZlibImageSource(zlib support, file, size, bitmap format, image format, colour table, length)
        run.call(ZLIB_SOURCE, [support, file, SIZE, *self.formats, 0, len(self.body), 0], ecx=source, pops=0x20)
        return source

    def holder(self, run, image):
        return image


class Lossless24(Lossless):
    """A DefineBitsLossless tag's bitmap (format 5: a pad byte and R, G, B, zlib'd): the same bytes read
    as the loader makes that tag's source (0x535FC6: bitmap format 2, image format R8G8B8)."""
    pixel, formats = 3, (2, R8G8B8)

    def __init__(self, width, height):
        super().__init__(width, height)
        self.name, self.alphas = f"a {width} x {height} lossless bitmap without alpha", None


class Jpeg3:
    """A DefineBitsJPEG3 tag's bitmap: the JPEG, then its alphas zlib'd; as the loader 0x535AC0 makes it."""
    kept, pixel, size, name = JPEG_ALPHA_IMAGE_VT, 4, JPEG_SIZE, "a JPEG3 bitmap (the JPEG with zlib'd alphas)"

    def __init__(self):
        width, height = self.size
        self.alphas = [bytes((x * 37 + y * 11) & 0xFF for x in range(width)) for y in range(height)]
        self.body = JPEG + zlib.compress(b"".join(self.alphas), 9)

    def source(self, run, file, support):
        run.emu.mem_write(SIZE, bytes(8))
        image = run.alloc(0x28)
        # MemoryBufferJpegImageWithZlibAlphas(zlib support, reader, where the alphas start, format, size,
        # use, update sync, file, length), then the reader's wrapper source of it (+24h)
        run.call(JPEG_ALPHA_IMAGE, [support, JPEG_READER, len(JPEG), R8G8B8A8, SIZE, 0, 0, file, len(self.body)],
                 ecx=image, pops=0x24)
        return run.virtual(JPEG_READER, 0x24, [image], pops=4)

    def holder(self, run, image):               # the JPEG reader's memory buffer image inside it
        return run.read(image + 0x14)


class Jpeg2:
    """A DefineBitsJPEG2 tag's bitmap: the JPEG alone; as the loader 0x535960 makes its source. Its
    source reads the header at the load as its kept image does at the draw (ReadHeader 0x50B359, Decode
    0x50B430: the same input, then its start)."""
    kept, pixel, size, name, alphas = JPEG_BUFFER_IMAGE_VT, 3, JPEG_SIZE, "a JPEG2 bitmap (the JPEG alone)", None
    swf_header = 1

    def __init__(self):
        self.body = JPEG

    def source(self, run, file, support):
        # the reader's CreateImageSource (+1Ch): (file, arguments, no tables, length (64 bits), the flag)
        return run.virtual(JPEG_READER, 0x1C, [file, ARGS, 0, len(self.body), 0, self.swf_header], pops=0x18)

    def holder(self, run, image):
        return image


class JpegBits(Jpeg2):
    """A DefineBits tag's bitmap in a movie without JPEG tables (the menus': their JPEGTables tags are
    empty, so GFx_JpegTablesLoader 0x5372C1 makes none), a whole JPEG; as the loader 0x5357B0 makes its
    source (0x535921: no tables, the flag 0). Its source makes libjpeg's input at the load another way
    (ReadHeader 0x50B34F: CreateInput 0x50B0F0) than its kept image at the draw (Decode 0x50B430)."""
    name, swf_header = "a DefineBits bitmap (a whole JPEG, no tables)", 0


def image(data, movie, bitmap):
    """The image the game makes of `bitmap`'s tag while it loads the movie file `movie`: (the machine, the
    image). The file is a MemoryFile over the bytes the engine parked, named as the engine names it (the
    path it asks CreateMovie for, vostok_file_opener::OpenFile 0x2AE5DD): a JPEG tag's kept image decodes
    from a MemoryFile of that name, which an empty one would make invalid (0x50B20E)."""
    run = Run(data)
    run.movie = run.alloc(len(bitmap.body))       # the movie's bytes the engine parks for the load
    run.emu.mem_write(run.movie, bitmap.body)
    run.emu.mem_write(PATH, b"resources/flash_movies/" + movie + b"\0")
    file = run.alloc(0x1C)
    run.call(MEMORY_FILE, [PATH, run.movie, len(bitmap.body)], ecx=file, pops=0xC)
    support = run.alloc(0x10)
    run.emu.mem_write(support, struct.pack("<II", ZLIB_SUPPORT_VT, 1))
    arguments = run.arguments(data_heap(movie))
    source = bitmap.source(run, file, support)
    return run, run.virtual(source, 0x3C, [arguments], pops=4)


def raw_rows(run, raw_image, bitmap):
    pitch, at = run.planes(raw_image + 0x14)
    return [bytes(run.emu.mem_read(at + pitch * y, bitmap.pixel * bitmap.size[0])) for y in range(bitmap.size[1])]


def pictures(original, built, movie, bitmap):
    """The failures of one bitmap's decode, at the load in the original and at the draw in the build."""
    failed = []
    (width, height), length = bitmap.size, len(bitmap.body)
    stock, raw = image(original, movie, bitmap)
    if stock.read(raw) != RAW_IMAGE_VT:
        return [f"the original made no RawImage (vtable {stock.read(raw):#x})"]
    rows, image_format = raw_rows(stock, raw, bitmap), stock.read(raw + 0x14)
    if bitmap.alphas and [row[3::4] for row in rows] != bitmap.alphas:
        failed.append("the original's RawImage has other alphas than the picture")
    if len(set(rows)) < height:
        failed.append("the original's RawImage is no picture (rows alike)")

    run, kept = image(built, movie, bitmap)
    if run.read(kept) != bitmap.kept:
        return failed + [f"the build's image is no kept one (vtable {run.read(kept):#x})"]
    holder = bitmap.holder(run, kept)
    if bytes(run.emu.mem_read(run.read(holder + 0x24), run.read(holder + 0x28))) != bitmap.body or \
            run.read(holder + 0x24) == run.movie:
        failed.append("the image does not hold its own copy of the tag's bytes")
    run.emu.mem_write(run.movie, b"\xEE" * length)           # the movie's buffer is gone after the load
    # as the first draw decodes it: into a RawImage's planes, the game's default copy
    run.emu.mem_write(SIZE, struct.pack("<II", width, height))
    target = run.call(RAW_IMAGE_CREATE, [image_format, 1, SIZE, 1, HEAP, 0])
    if run.virtual(kept, 0x20, [target + 0x14, COPY_DEFAULT, 0], pops=0xC) & 0xFF != 1:
        failed.append("the kept image's Decode failed")
    if raw_rows(run, target, bitmap) != rows:
        failed.append("the kept image decodes to other bytes than the original's RawImage")
    # into a destination of another format, with a copy that records what it is handed
    pitch, plane = 4 * width + 12, run.alloc(0x14)
    scratch = run.alloc(pitch * height)
    run.emu.mem_write(plane, struct.pack("<5I", width, height, pitch, pitch * height, scratch))
    other = run.alloc(0x24)
    run.emu.mem_write(other, struct.pack("<IIBBHI", B8G8R8A8, 0, 0, 1, 1, plane))
    run.rows = []
    if run.virtual(kept, 0x20, [other, run.record, 0x5EED], pops=0xC) & 0xFF != 1:
        failed.append("the kept image's Decode into another format failed")
    handed = [(to - scratch, row, argument) for to, row, _, argument in run.rows]
    if handed != [(pitch * y, row, 0x5EED) for y, row in enumerate(rows)]:
        failed.append(f"the scanline copy was handed other rows ({len(handed)} of {height})")
    return failed


def without(built, original):
    """The build with the site's bytes the original's: its hook not installed."""
    broken = bytearray(built)
    at = SITE - base.TEXT_VA + base.TEXT_FILE
    broken[at:at + SPAN] = original[at:at + SPAN]
    return bytes(broken)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    built = bytes(built)
    at = SITE - base.TEXT_VA + base.TEXT_FILE
    if built[at:at + SPAN] == original[at:at + SPAN]:
        sys.exit("scaleform.image_decode_only: the build leaves its bytes the original's")
    stock, fixed, broken = answers(original), answers(built), answers(without(built, original))
    failed = 0
    for name, (yes, stock_yes) in EXPECTED.items():
        good = all(answer == yes for _, answer in fixed[name]) and all(answer == stock_yes for _, answer in stock[name])
        failed += not good
        print(f"  {'ok' if good else 'FAIL'}  {name}: " + ", ".join(f"{what} {answer}" for what, answer in fixed[name])
              + f"; the original: {[answer for _, answer in stock[name]]}")
    same = broken == stock
    failed += not same
    print(f"  {'ok' if same else 'FAIL'}  a build without the hook answers as the original")
    for file, bitmap in ((b"lobby_menu.swf", Lossless(61, 37)), (b"hud.swf", Lossless(458, 458)),
                         (b"main_menu.swf", Lossless24(53, 29)),
                         (b"lobby_menu.swf", Jpeg3()), (b"main_menu.swf", Jpeg2()),
                         (b"login_menu.swf", JpegBits())):
        wrong = pictures(original, built, file, bitmap)
        failed += bool(wrong)
        print(f"  {'FAIL' if wrong else 'ok'}  {bitmap.name} of {file.decode()}: "
              + ("; ".join(wrong) if wrong else "a RawImage at the load in the original; in the build its own copy "
                 "of the tag's bytes, decoded at the draw to the same bytes, the scanline copy handed the same rows"))
    if failed:
        sys.exit(f"{failed} case(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
