#!/usr/bin/env python3
"""Runs the OFFLINE button of the patched launcher (patch 19,
launcher_values_026g.asm "OFFLINE") under Unicorn, at its own base and
rebased, with Windows' functions and the launcher's helpers stubbed
(check_torrent_box_026g's).

Usage: python check_offline_button_026g.py ORIGINAL_survarium_launcher.exe

Checks:
- its rect is static, left of PLAY and as high: (552, 9, 688, 74); the
  status line ends 16 pixels before it;
- launcher_form's Facebook control (0x1AE61) gets PLAY's three pictures cut
  to the button's size: each the left part, PLAY's right frame copied to
  where the button ends, the new picture in its slot and PLAY's copy deleted;
  transparent_control gets them, its other arguments and registers as they were;
- the caption is in the language of the launcher's other texts, from the
  launcher's start: settings::reload_language (user.cfg's `localization`
  of every language of the game, else the Windows locale), the thread's UI
  language (on_language_changed, 0x150AC), launcher_form (0x1AF8C), then
  draw_button_texts from its load of string 0xC3 (0x1B9B5) to the call
  that painted CREATE ACCOUNT's caption (0x1BA64): the text load_string
  gave, centred in PLAY's colour into the button's three pictures, its font
  made and deleted, every register and the stack kept; and after a pick in
  the language menu (settings::set_language, the form built anew). On
  Windows LoadStringW reads the table of the thread's UI language; under
  Wine, whose SetThreadUILanguage sets nothing, the table of the user's
  locale, whatever the launcher's language is;
- message 0D (what the button is): the pictures cleaned (their first column
  between the frames over the others) and painted anew, "OFFLINE" alone or in
  two lines under the word of its string, "..." or the per cent, at one font
  and in the button's size, in all five languages; the tooltip with the size
  while the files are not there, empty after; a form made anew painted as the
  one shown; nothing for a kind it does not know;
- a click while it downloads does nothing;
- the click stops the current updater once and keeps the launcher open.
  After disconnect the launcher accepts the next connection, running
  updater_skhid.exe offline with PLAY's arguments and the launcher's pipe.
  The command works with relay builds and non-ANSI folders. Failures keep
  the launcher open. Only a successful handoff lets it quit.
"""
from pathlib import Path
import struct
import sys
from unicorn.x86_const import UC_X86_REG_EBX, UC_X86_REG_EDI, UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_EIP, \
    UC_X86_REG_EBP
import check_language_026g as C
import check_relay_box_026g as R
import check_torrent_box_026g as T
import patch_launcher_026g as L
from localization_026g import LANGUAGES, LAUNCHER_UI    # check_language_026g put its folder on the path

FORM = T.FORM
OFFLINE = 0x670
SLOTS = (0xA4, 0xB0, 0xBC)
PLAY_PNGS = (0xD1, 0xD2, 0xD3)
CONTROL_PICTURES = (0xE1, 0xE2, 0xE3)
RECT = (552, 9, 688, 74)
FRAME_AT, FRAME_COLUMNS = 189 - 6, 6
WINDOW = 0x444
SETTINGS = T.LAUNCHER + 0x1A48          # the launcher's settings; their language at +1Ch
DRAW_FONT, TEXT_DC = 0x6F1, 0xDC3       # draw_button_texts' font of the small captions, the form's DC
CANNOT_START = 'Cannot start updater_skhid.exe. Copy the files again.'
FOLDERS = ('C:\\Games\\Survarium\\game\\binaries\\x86',
           'C:\\Users\\\u0422\u0430\u0440\u0430\u0441 \u4e2d\u6587\\Skhid\\game\\binaries\\x86')

for name, count in {'CreateProcessW': 10, 'PostQuitMessage': 1, 'MessageBoxW': 4, 'GetVersionExW': 1,
                    'GetModuleHandleW': 1, 'SetThreadUILanguage': 1, 'GetDC': 1,
                    'GetTextExtentPoint32W': 4, 'CreateFontW': 14}.items():
    if name not in C.ARGS:
        C.ARGS[name] = count
        C.NAMES.append(name)
IAT = {0x3B0DC: 'CreateProcessW', 0x3B2D4: 'PostQuitMessage', 0x3B388: 'MessageBoxW', 0x3B1DC: 'GetVersionExW',
       0x3B1E0: 'GetModuleHandleW', 0x3B2DC: 'GetDC', 0x3B040: 'GetTextExtentPoint32W',
       0x3B080: 'CreateFontW'}
T.HELPERS[0x12548] = ('control', 8)
T.HELPERS[0x1B5E9] = ('set_play', 1)
T.HELPERS[0x1DA4B] = ('format_size', None)
T.HELPERS[0x15693] = ('start_updater', 1)
PIPE = r'\\.\pipe\vostok_updater_pipe-Survarium'
PHASE = 0x4A814
PLAY, GET, GET_SIZED, WAITING, GETTING = range(5)      # message 0D's kinds
TIPS = {0x0409: 'Bot matches without a connection. Needs a download',
        0x0419: 'Матчи с ботами без сети. Нужно скачать',
        0x0422: 'Матчі з ботами без мережі. Треба завантажити',
        0x0407: 'Bot-Matches ohne Verbindung. Download nötig',
        0x0415: 'Mecze z botami bez sieci. Trzeba pobrać'}


class Offline(R.Relay):
    def __init__(self, data, delta, folder=FOLDERS[0], started=True, wine=False):
        super().__init__(data, delta)
        for slot, name in IAT.items():
            self.word(slot + delta, C.STUBS + 4 * C.NAMES.index(name))
        self.path, self.started = folder + '\\' + L.LAUNCHER_NAME, started
        self.tables = {langid: texts for langid, (_, _, texts) in L.string_block(data, L.CAPTION).items()}
        self.wine, self.thread_language = wine, None
        self.measured = None            # the caption's font, by its width: how wide each word is in it

    # --- the language of the launcher's texts ---
    def GetVersionExW(self, info):
        assert self.word(info) == 0x11C
        self.word(info + 4, 10)
        return 1

    def GetModuleHandleW(self, name):
        assert self.wide(name).lower() == 'kernel32.dll'
        return 0x7100

    def GetProcAddress(self, module, name):
        if (module, self.ansi(name)) == (0x7100, 'SetThreadUILanguage'):
            return C.STUBS + 4 * C.NAMES.index('SetThreadUILanguage')
        return super().GetProcAddress(module, name)

    def SetThreadUILanguage(self, langid):
        if not self.wine:               # Wine's returns the language and sets nothing
            self.thread_language = langid
        return langid

    def load_string(self, number, buffer, size, *_):
        """The launcher's load_string, LoadStringW(NULL, number, ..): from the
        table of the thread's UI language; under Wine, of the user's locale."""
        assert number // 16 == L.CAPTION // 16 and size == 64
        self.loaded_from = self.lcid if self.wine else self.thread_language
        self.u.mem_write(buffer, self.tables[self.loaded_from][number % 16].encode('utf-16-le') + b'\0\0')
        return 1

    def GetDC(self, window):
        assert window == WINDOW
        return TEXT_DC

    def GetTextExtentPoint32W(self, dc, text, length, size):
        assert dc in (TEXT_DC, 0xDC2) and length == len(self.wide(text))
        if dc == 0xDC2:                 # the caption's upper word
            self.log.append(('measured', self.wide(text)))
            narrower = [e[4] for e in self.log if e[0] == 'font'][-1]
            wide = self.measured(narrower) if self.measured else 119
            self.u.mem_write(size, struct.pack('<2i', wide, 28))
            return 1
        self.u.mem_write(size, struct.pack('<2i', 9 * length, 17))
        return 1

    def CreateFontW(self, height, width, escapement, orientation, weight, italic, underline, strike, charset,
                    out, clip, quality, pitch, face):
        assert (escapement, orientation, italic, underline, strike, charset, out, clip, quality, pitch) \
            == (0, 0, 0, 0, 0, 1, 0, 0, 6, 0)           # MAKE_FONT's (0x11CC7)
        self.log.append(('font', height, weight, self.wide(face), width))
        return T.FONT

    def GetModuleFileNameW(self, module, buffer, size):
        if size == 320:  # config_path, shared with the language harness
            return super().GetModuleFileNameW(module, buffer, size)
        assert module == 0 and size == 260
        if len(self.path) >= size:      # cut short, as Windows does
            self.u.mem_write(buffer, self.path[:size - 1].encode('utf-16-le') + b'\0\0')
            return size
        self.u.mem_write(buffer, self.path.encode('utf-16-le') + b'\0\0')
        return len(self.path)

    def GetParent(self, window):
        assert window in (0x777, 0x778)
        return 0x4E0

    def format_size(self, low, high, buffer, *_):
        self.u.mem_write(buffer, f'<{low | high << 32} bytes>'.encode('utf-16-le') + b'\0\0')
        return 0

    def CreateProcessW(self, application, line, process, thread, inherit, flags, environment, folder, startup, info):
        size = self.word(startup)
        rest = bytes(self.u.mem_read(startup + 4, 64))
        self.log.append(('start', application, self.wide(line), process, thread, inherit, flags, environment,
                         self.wide(folder), size, rest == bytes(64)))
        if not self.started:
            return 0
        self.handles[0x881], self.handles[0x882] = 'process', 'thread'
        self.u.mem_write(info, struct.pack('<4I', 0x881, 0x882, 1, 2))
        return 1

    def CloseHandle(self, handle):
        self.log.append(('close', self.handles[handle]))
        return super().CloseHandle(handle)

    def PostQuitMessage(self, code):
        self.log.append(('quit', code))
        return 0

    def MessageBoxW(self, window, text, title, flags):
        self.log.append(('box', window, self.wide(text), self.wide(title), flags))
        return 1

    def set_play(self, on):
        self.log.append(('play', self.reg(UC_X86_REG_EDI), on))
        return 0

    def start_updater(self, launcher):
        self.log.append(('accept', launcher))
        return 0

    def control(self, *args):
        self.log.append(('control', self.reg(UC_X86_REG_EDI), self.reg(UC_X86_REG_ESI) - self.delta, args))
        return self.reg(UC_X86_REG_EDI)

    def site(self, start, back, pushed, **registers):
        """The call at `start` with `pushed` on the stack, until it comes back
        to `back`: the stack after it (its own arguments taken off when it is
        stdcall), and the registers the code before it set."""
        sp = C.STACK - 0x200
        for i, value in enumerate(pushed):
            self.word(sp + 4 * i, value)
        self.reg(UC_X86_REG_ESP, sp)
        names = {'ebx': UC_X86_REG_EBX, 'edi': UC_X86_REG_EDI, 'esi': UC_X86_REG_ESI, 'ebp': UC_X86_REG_EBP}
        for name, value in registers.items():
            self.reg(names[name], value)
        self.u.emu_start(start + self.delta, back + self.delta, count=500000)
        assert self.reg(UC_X86_REG_EIP) == back + self.delta, hex(self.reg(UC_X86_REG_EIP))
        return self.reg(UC_X86_REG_ESP) - sp, {name: self.reg(names[name]) for name in registers}


def placed(one, delta):
    one.run(0x3A6F3)                                # PLAY's rect: its right and bottom
    one.run(0x3A72B)                                # Facebook's: returns at once, the rect static
    one.run(0x3A77C)                                # the status bar's
    assert struct.unpack('<4i', one.u.mem_read(0x458B4 + delta, 16)) == RECT
    left, _, right, _ = struct.unpack('<4i', one.u.mem_read(0x458E4 + delta, 16))
    assert (left, right) == (200, RECT[0] - 16), (left, right)


def made(data, delta):
    one = Offline(data, delta)
    placed(one, delta)
    one.u.mem_write(FORM, bytes(0x2000))
    for slot, png in zip(SLOTS, PLAY_PNGS):
        one.word(FORM + slot, png)
    rect = 0x458B4 + delta
    # launcher_form's pushes for Facebook's control (0x1AE3C..0x1AE55):
    # the panel, visible, the cursor, its three pictures, the click, the form.
    pushed = [0x4E0, 1, 0x55, 0x170, 0x17C, 0x188, 0x1BD16 + delta, FORM]
    one.log.clear()
    taken, registers = one.site(0x1AE61, 0x1AE66, pushed, ebx=FORM, edi=FORM + OFFLINE, esi=rect, ebp=0x9ABC)
    assert taken == 32 and registers == {'ebx': FORM, 'edi': FORM + OFFLINE, 'esi': rect, 'ebp': 0x9ABC}
    controls = [e for e in one.log if e[0] == 'control']
    new = [one.word(FORM + slot) for slot in SLOTS]
    crops_done = [e for e in one.log if e[0] == 'crop']
    assert [(e[1], e[2]) for e in crops_done] == [(png, (0, 0, RECT[2] - RECT[0], RECT[3] - RECT[1]))
                                                for png in PLAY_PNGS], crops_done
    assert new == [e[3] for e in crops_done]
    width, height = RECT[2] - RECT[0], RECT[3] - RECT[1]
    blits = [e for e in one.log if e[0] == 'bitblt']
    assert blits == [('bitblt', 0xDC2, width - FRAME_COLUMNS, 0, FRAME_COLUMNS, height, 0xDC2, FRAME_AT, 0,
                      0xCC0020)] * 3, blits
    selected = [e[2] for e in one.log if e[0] == 'select']
    assert selected == [x for png, cut in zip(PLAY_PNGS, new) for x in (png, cut, 0x77, 0x77)], selected
    assert [e[1] for e in one.log if e[0] == 'delete'] == list(PLAY_PNGS)
    assert controls == [('control', FORM + OFFLINE, 0x458B4, (0x4E0, 1, 0x55, *new, 0x1BD16 + delta, FORM))]
    return 1


def started(one):
    """launcher::launcher: the settings' language (0x141D9..0x1420C), the
    thread's (0x14355, on_language_changed); launcher::execute: a pick's
    callback is language_changed (0x14EC6..0x14ED6)."""
    one.start()
    assert one.go(0x150AC, C.STOP, eax=T.LAUNCHER)
    assert one.go(0x14EC6, 0x14ED6, edi=T.LAUNCHER)
    return one.word(SETTINGS + 0x1C)


def formed(one):
    """launcher_form: the page's language (0x1AF8C), then draw_button_texts
    from its load of CREATE ACCOUNT's caption to the call that painted it,
    OFFLINE's now: the text painted, and the table it was loaded from."""
    delta = one.delta
    one.word(T.FRAME + 0xC, SETTINGS)               # launcher_form's settings
    assert one.go(0x1AF8C, 0x1AF97, ebp=T.FRAME)
    one.u.mem_write(FORM, bytes(0x2000))
    one.word(FORM + 4, WINDOW)
    for at, picture in zip((8, 0xC, 0x10), CONTROL_PICTURES):
        one.word(FORM + OFFLINE + at, picture)
    one.word(T.FRAME - 4, DRAW_FONT)
    one.log.clear()
    sp = C.STACK - 0x200
    for register, value in ((UC_X86_REG_ESP, sp), (UC_X86_REG_EBP, T.FRAME), (UC_X86_REG_EDI, FORM),
                            (UC_X86_REG_EBX, 0xFFFFFF)):
        one.reg(register, value)
    one.u.emu_start(0x1B9B5 + delta, 0x1BA69 + delta, count=500000)
    assert one.reg(UC_X86_REG_EIP) == 0x1BA69 + delta, hex(one.reg(UC_X86_REG_EIP))
    # Back in draw_button_texts with its seven arguments still pushed, its registers as they were.
    assert [one.reg(r) for r in (UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_EDI, UC_X86_REG_EBX, UC_X86_REG_ESI)] \
        == [sp - 28, T.FRAME, FORM, 0xFFFFFF, FORM + 0x27C]
    text, _ = one.tables[one.loaded_from][L.CAPTION % 16].split('\n')
    assert [e for e in one.log if e[0] == 'font'] == [('font', 28, 700, 'Calibri', 0)]
    assert [e for e in one.log if e[0] == 'text'] == [('text', text, picture, T.FONT, 0xD1D1D3, 0x25, 0, 0, 0)
                                                      for picture in CONTROL_PICTURES], one.log
    assert [e for e in one.log if e[0] == 'delete'] == [('delete', T.FONT)]
    return one.loaded_from


def texts_language(index):
    """The LANGID of the launcher's texts for a language of the game."""
    return LAUNCHER_UI.get(LANGUAGES[index][3], 0x0409)


def captions(data, delta):
    names = [name for name, *_ in LANGUAGES]
    count = 0

    def launcher(wine, line, lcid):
        one = Offline(data, delta, wine=wine)
        if line:
            one.files[C.CFG] = f'account_name x\r\nlocalization {line}\r\n'.encode()
        one.lcid = lcid
        return one

    # Windows: the table of the launcher's language, by user.cfg or the locale.
    for index, name in enumerate(names):
        one = launcher(False, name, 0x0409)
        assert started(one) == index and formed(one) == texts_language(index), name
        count += 1
    for lcid in (0x0419, 0x0422, 0x0409, 0x0C07, 0x0423):
        one = launcher(False, None, lcid)
        index = started(one)
        assert formed(one) == texts_language(index), hex(lcid)
        count += 1
    # A pick in the menu: user.cfg written, the thread's language the pick's, the form built anew.
    for start, pick in (('russian', 'english'), ('english', 'ukrainian'), ('ukrainian', 'czech')):
        one = launcher(False, start, 0x0409)
        assert started(one) == names.index(start) and formed(one) == texts_language(names.index(start))
        assert one.go(0x1D926, C.STOP, eax=names.index(pick), esi=SETTINGS)     # settings::set_language
        assert f'localization {pick}\r\n'.encode() in one.files[C.CFG] and one.u.mem_read(T.LAUNCHER + 0x2DE0, 1)[0]
        assert formed(one) == texts_language(names.index(pick)), (start, pick)
        count += 1
    # Wine: the launcher's texts are the user's locale's whatever its language is, and so is the caption.
    for line, lcid in (('russian', 0x0409), ('english', 0x0419), (None, 0x0422)):
        one = launcher(True, line, lcid)
        started(one)
        assert formed(one) == lcid, (line, hex(lcid))
        assert one.go(0x1D926, C.STOP, eax=names.index('polish'), esi=SETTINGS)
        assert formed(one) == lcid, (line, hex(lcid))
        count += 1
    return count


def told(one, kind, number):
    """Message 0D, from on_updater_message's dispatch to its end."""
    payload = T.FRAME + 0x200
    one.u.mem_write(payload, struct.pack('<BQ', kind, number))
    sp = C.STACK - 0x100
    one.u.mem_write(sp, bytes(0x40))
    one.u.mem_write(sp + 0xF, bytes([0x0D]))
    one.word(sp + 0x18, payload)
    kept = {UC_X86_REG_ESP: sp, UC_X86_REG_EBX: T.LAUNCHER, UC_X86_REG_ESI: 0x1234, UC_X86_REG_EDI: 0x5678,
            UC_X86_REG_EBP: 0x9ABC}
    for register, value in kept.items():
        one.reg(register, value)
    one.log.clear()
    one.u.emu_start(0x15BAC + one.delta, 0x16093 + one.delta, count=2000000)
    assert one.reg(UC_X86_REG_EIP) == 0x16093 + one.delta, hex(one.reg(UC_X86_REG_EIP))
    assert all(one.reg(register) == value for register, value in kept.items())


def buttons(data, delta):
    count = 0
    width, height = RECT[2] - RECT[0], RECT[3] - RECT[1]
    for index, (_, _, _, langid) in enumerate(LANGUAGES):
        langid = LAUNCHER_UI.get(langid, 0x0409)
        one = Offline(data, delta)
        placed(one, delta)
        one.thread_language = langid
        one.word(0x4819C + delta, index)
        one.word(T.LAUNCHER + 0x2DC4, FORM)
        one.word(T.LAUNCHER + 0x2DC8, 0)
        one.u.mem_write(FORM, bytes(0x2000))
        one.word(FORM + 4, WINDOW)
        one.word(FORM + OFFLINE + 4, 0x777)
        for at, picture in zip((8, 0xC, 0x10), CONTROL_PICTURES):
            one.word(FORM + OFFLINE + at, picture)
        offline, get = one.tables[langid][L.CAPTION % 16].split('\n')
        for number, (kind, value, over, tip) in enumerate((
                (PLAY, 0, None, None), (GET, 0, get, ''), (GET_SIZED, 6135534412, get, ': <6135534412 bytes>'),
                (WAITING, 0, '...', None), (GETTING, 0, '0 %', None), (GETTING, 100, '100 %', None),
                (PLAY, 0, None, None))):
            told(one, kind, value)
            lines = [(offline, 0x25, 0)] if over is None else [(over, 0x21, 6), (offline, 0x21, 31)]
            assert [e for e in one.log if e[0] == 'text'] == [
                ('text', text, picture, T.FONT, 0xD1D1D3, form, 0, 0, top)
                for text, form, top in lines for picture in CONTROL_PICTURES], one.log
            assert [e for e in one.log if e[0] == 'font'] == [('font', 28, 700, 'Calibri', 0)]
            assert [e[1] for e in one.log if e[0] == 'measured'] == [get]
            assert [e for e in one.log if e[0] == 'delete'] == [('delete', T.FONT)]
            assert [e[1:] for e in one.log if e[0] == 'bitblt'] == [
                (0xDC2, x, 0, 1, height, 0xDC2, FRAME_COLUMNS, 0, 0xCC0020)
                for _ in CONTROL_PICTURES for x in range(width - FRAME_COLUMNS - 1, FRAME_COLUMNS, -1)]
            assert [e[2] for e in one.log if e[0] == 'select'] == [
                x for picture in (*reversed(CONTROL_PICTURES), T.FONT) for x in (picture, 0x77)]
            assert [e for e in one.log if e[0] == 'invalidate'] == [('invalidate', 0x777)]
            tools = [e[4] for e in one.log if e[0] == 'tool']
            assert tools == ([] if number == 0 else ['' if tip is None else TIPS[langid] + tip]), tools
            count += 1
        # Another form: painted as the one shown, its tooltip its own.
        told(one, GET, 0)
        one.log.clear()
        one.word(FORM + OFFLINE + 4, 0x778)
        assert one.go(0x1BA64, 0x1BA69, edi=FORM)
        assert [e[1] for e in one.log if e[0] == 'text'] == [get] * 3 + [offline] * 3
        assert [e[0] for e in one.log if e[0] in ('destroy', 'create')] == ['destroy', 'create']
        # Wine's Arial, "DOWNLOAD" in it: the first width that fits, the same whatever the button says.
        one.measured = {0: 155, 14: 148, 13: 139, 12: 131, 11: 120}.__getitem__
        for kind in (GET, WAITING, GETTING, PLAY):
            told(one, kind, 0)
            assert [e for e in one.log if e[0] == 'font'] == [('font', 28, 700, 'Calibri', wide)
                                                              for wide in (0, 14, 13, 12, 11)]
            assert [e for e in one.log if e[0] == 'delete'] == [('delete', T.FONT)] * 5
            count += 1
        one.measured = None
        # A kind it does not know; a click while it downloads.
        told(one, 5, 0)
        assert not one.log
        told(one, GETTING, 7)
        one.log.clear()
        one.word(FORM + 0xB40, SETTINGS)
        assert one.go(0x1BD16, C.STOP, args=(FORM,)) and not one.log and one.word(PHASE + delta) == 0
        count += 3
    return count


def click(data, delta, relay, folder, started=True):
    if relay:
        game_exe, arguments, expected = L.UPDATER_NAME, 'play -server=x -m=1', ' offline -server=x -m=1'
    else:
        game_exe, arguments, expected = L.DEFAULT_GAME_EXE, L.DEFAULT_ARGUMENTS, ' offline ' + L.DEFAULT_ARGUMENTS
    patched, _ = L.build(data, CODE, game_exe=game_exe, arguments=arguments)
    one = Offline(bytes(patched), delta, folder=folder, started=started)
    one.u.mem_write(FORM, bytes(0x2000))
    one.word(FORM + 4, WINDOW)
    one.word(FORM + 0xB40, SETTINGS)
    one.word(T.LAUNCHER + 0x2DC4, FORM)
    one.word(T.LAUNCHER + 0x2B70, 3)
    one.word(T.LAUNCHER + 0x2DD4, 6)
    one.log.clear()
    assert one.go(0x1BD16, C.STOP, args=(FORM,)), 'the stack as it was'
    assert one.go(0x1BD16, C.STOP, args=(FORM,)), 'double click'
    assert one.log == [('play', FORM, 0), ('refresh', T.LAUNCHER), ('pipe', T.LAUNCHER, 0x1B)], one.log
    assert one.word(PHASE + delta) == 1
    one.word(T.LAUNCHER + 0x2DD8, 15)
    one.word(T.LAUNCHER + 0x2B70, 1)
    one.log.clear()
    assert one.go(0x16213, 0x16254, ebx=T.LAUNCHER)
    assert one.log == [('accept', T.LAUNCHER)], one.log
    assert one.word(T.LAUNCHER + 0x2DD8) == 0
    one.word(T.LAUNCHER + 0x2B70, 2)
    one.u.mem_write(T.FRAME - 0x6FC, (PIPE + '\0').encode('utf-16-le'))
    one.log.clear()
    assert one.go(0x15752, 0x15A46, ebx=T.LAUNCHER, ebp=T.FRAME)
    assert one.reg(UC_X86_REG_EBX) == T.LAUNCHER
    if len(folder) + 1 + len(L.LAUNCHER_NAME) >= 260:
        assert one.log == [('box', WINDOW, CANNOT_START, 'Launcher', 0x10)], one.log
        return 1
    line = f'"{folder}\\{L.UPDATER_NAME}"{expected} "{PIPE}"'
    start = ('start', 0, line, 0, 0, 0, 0, 0, folder, 68, True)
    if not started:
        assert one.log == [start, ('box', WINDOW, CANNOT_START, 'Launcher', 0x10)], one.log
    else:
        assert one.log == [start, ('close', 'thread'), ('close', 'process')], one.log
        assert one.word(PHASE + delta) == 2 and one.word(T.LAUNCHER + 0x2DD4) == 3
        one.log.clear()
        one.word(T.LAUNCHER + 0x2DD8, 15)
        assert one.go(0x16213, 0x16254, ebx=T.LAUNCHER)
        assert one.log == [('quit', 0)], one.log
        # Failed startup instead: resume the ordinary update.
        one.log.clear()
        one.word(T.LAUNCHER + 0x2DD8, 0)
        assert one.go(0x16213, 0x16254, ebx=T.LAUNCHER)
        assert one.log == [('accept', T.LAUNCHER)] and one.word(PHASE + delta) == 0, one.log
        assert not one.handles
    return 1


def check(data, delta):
    count = 0
    # Pressed before the initial connection, or after the updater was lost.
    for state, pipe in ((3, 2), (8, 1)):
        one = Offline(data, delta)
        one.word(FORM + 0xB40, SETTINGS)
        one.word(T.LAUNCHER + 0x2DD4, state)
        one.word(T.LAUNCHER + 0x2B70, pipe)
        assert one.go(0x1BD16, C.STOP, args=(FORM,))
        if state == 3:
            assert one.go(0x15AE6, 0x15AFB, edi=T.LAUNCHER)
            assert one.log[-1] == ('pipe', T.LAUNCHER, 0x1B)
        else:
            assert one.log[-1] == ('accept', T.LAUNCHER)
        count += 1
    count += made(data, delta)
    count += captions(data, delta)
    count += buttons(data, delta)
    long_folder = 'C:\\' + 'd' * 240
    for folder in (*FOLDERS, long_folder):
        for relay in (False, True):
            for started in (True, False):
                count += click(ORIGINAL, delta, relay, folder, started)
    return count


def main():
    global ORIGINAL, CODE
    ORIGINAL = Path(sys.argv[1]).read_bytes()
    CODE = L.code()
    patched, _ = L.build(ORIGINAL, CODE)
    C.use_game(C.GAME_FOLDERS[0])
    for delta in (0, 0x100000):
        print(f'base+{delta:#x}: {check(bytes(patched), delta)} OFFLINE cases pass')
    print('ALL OFFLINE BUTTON CASES PASSED')


if __name__ == '__main__':
    main()
