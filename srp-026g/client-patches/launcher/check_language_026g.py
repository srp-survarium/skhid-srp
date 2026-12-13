#!/usr/bin/env python3
"""Runs the launcher's language code (launcher_values_026g.asm, "The
language") under Unicorn, in the patched launcher, at its own base and
rebased, with Windows' functions stubbed and user.cfg in memory.

Usage: python check_language_026g.py ORIGINAL_survarium_launcher.exe

Checks: user.cfg is the game's user folder's, `<game>\\user` two above the
launcher's `binaries\\x86` (exe patch 390's); the first look that makes the
folder moves the settings an earlier game kept in <Documents>\\survarium into
it (MoveFileExW, MOVEFILE_COPY_ALLOWED: user.cfg, the route's two files, the
torrent reset's marker) and deletes the bake cache there (SHFileOperationW
FO_DELETE, flags 414h), and none after that asks Documents anything; the
start reads user.cfg's `localization` line, else the Windows user locale's
language, else English, and writes nothing; a choice rewrites only that
line of user.cfg (added when missing, the file made when missing), through
a new file renamed over it, and leaves a file it cannot read whole alone;
the menu lists every language by its own name with the current one checked
and hands the pick to language_selected; the launcher's own log's folder
(get_user_data_folder) is `<game>\\logs`, worked out once; the button's
label, the launcher's LANGID and the page's code of every language.
"""
from pathlib import Path
import struct
import sys
from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_EIP
import patch_launcher_026g as L

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from localization_026g import LANGUAGES, LAUNCHER_UI  # noqa: E402

STACK, HEAP, STUBS, SETTINGS, MENU, STOP = 0x30008000, 0x40000000, 0x50000000, 0x31000000, 0x31001000, 0x32000000
# The game folders and Documents folders the checks run with: the second
# outside every ANSI code page (the paths are UTF-16).
GAME_FOLDERS = (('C:\\Games\\Survarium\\game', 'C:\\Users\\p\\Documents'),
                ('C:\\Users\\\u0422\u0430\u0440\u0430\u0441 \u4e2d\u6587\\Desktop\\Survarium\\game',
                 'C:\\Users\\\u0422\u0430\u0440\u0430\u0441 \u4e2d\u6587\\Documents'))
SELF = USER = CFG = MARKER = DOCUMENTS = OLD = None
# what move_settings takes from <Documents>\\survarium
TAKEN = ('user.cfg', 'launcher_skhid.route', 'launcher_skhid.route_played', 'launcher_skhid.torrent_reset')
# (IAT slot, stub name)
IAT = {0x3B098: 'CloseHandle', 0x3B0EC: 'ReadFile', 0x3B0F8: 'WriteFile', 0x3B118: 'GetProcessHeap',
       0x3B238: 'HeapFree', 0x3B23C: 'HeapAlloc', 0x3B258: 'GetModuleHandleA',
       0x3B1D8: 'GetProcAddress', 0x3B218: 'GetLastError', 0x3B394: 'GetWindowRect',
       0x3B0BC: 'GetModuleFileNameW', 0x3B1BC: 'GetFileAttributesW', 0x3B12C: 'CreateFileW',
       0x3B1A4: 'GetModuleFileNameA'}
# Stubs: name -> number of stdcall arguments.
ARGS = {'CloseHandle': 1, 'ReadFile': 5, 'WriteFile': 5, 'GetProcessHeap': 0, 'HeapFree': 3, 'HeapAlloc': 3,
        'GetModuleHandleA': 1, 'GetProcAddress': 2, 'GetLastError': 0, 'DeleteFileW': 1,
        'SHGetFolderPathW': 5, 'SHCreateDirectoryExW': 3, 'SHFileOperationW': 1, 'GetWindowRect': 2, 'GetUserDefaultLCID': 0,
        'MoveFileExW': 3, 'CreatePopupMenu': 0, 'AppendMenuW': 4, 'TrackPopupMenu': 7, 'DestroyMenu': 1,
        'GetModuleFileNameW': 3, 'GetFileAttributesW': 1, 'CreateFileW': 7, 'GetModuleFileNameA': 3}
NAMES = list(ARGS)
LANGUAGE_SELECTED = 0x19A20
L_CFG_SIZE = 0x10000                    # launcher_values_026g.asm CFG_SIZE


class Launcher:
    def __init__(self, data, delta):
        self.delta = delta
        self.u = u = Uc(UC_ARCH_X86, UC_MODE_32)
        headers = L.P.Headers(data)
        for _, rva, vs, raw, rs, _ in headers.sections(data):
            address = L.IMAGE_BASE + delta + rva
            u.mem_map(address, (max(vs, rs) + 4095) & ~4095)
            u.mem_write(address, bytes(data[raw:raw + min(rs, vs or rs)]))
        for address in L.relocated(data):
            self.word(address + delta, self.word(address + delta) + delta)
        for address, size in [(STACK - 0x10000, 0x20000), (HEAP, 0x100000), (STUBS, 0x1000),
                              (SETTINGS, 0x1000), (MENU, 0x1000), (STOP, 0x1000)]:
            u.mem_map(address, size)
        for slot, name in IAT.items():
            self.word(slot + delta, STUBS + 4 * NAMES.index(name))
        # the user folder there (a game or launcher of this build ran)
        self.files, self.folders, self.handles = {}, {USER.lower()}, {}
        self.documents_asked, self.deleted = 0, []
        self.heap, self.live = HEAP, set()
        self.lcid, self.last_error, self.menu, self.pick, self.selected = 0x0409, 0, [], 0, []
        self.locked, self.readonly = set(), set()
        self.marker, self.markers_made = True, 0
        u.hook_add(UC_HOOK_CODE, self.hook)

    def word(self, address, value=None):
        if value is None:
            return struct.unpack('<I', self.u.mem_read(address, 4))[0]
        self.u.mem_write(address, struct.pack('<I', value & 0xffffffff))

    def ansi(self, address):
        out = bytearray()
        while (byte := self.u.mem_read(address + len(out), 1)[0]):
            out.append(byte)
        return out.decode('latin-1')

    def wide(self, address):
        out = bytearray()
        while (pair := bytes(self.u.mem_read(address + len(out), 2))) != b'\0\0':
            out += pair
        return out.decode('utf-16-le')

    def hook(self, u, address, size, _):
        if address == STOP:
            u.emu_stop()
            return
        if address == LANGUAGE_SELECTED + self.delta:
            context = self.word(u.reg_read(UC_X86_REG_ESP) + 4)
            self.selected.append((self.word(context), self.word(context + 4)))
            self.ret(0, 0)
            return
        if not STUBS <= address < STUBS + 4 * len(NAMES):
            return
        name = NAMES[(address - STUBS) // 4]
        sp = u.reg_read(UC_X86_REG_ESP)
        args = [self.word(sp + 4 + 4 * i) for i in range(ARGS[name])]
        self.ret(getattr(self, name)(*args), ARGS[name])

    def ret(self, value, count):
        sp = self.u.reg_read(UC_X86_REG_ESP)
        self.u.reg_write(UC_X86_REG_EAX, value & 0xffffffff)
        self.u.reg_write(UC_X86_REG_EIP, self.word(sp))
        self.u.reg_write(UC_X86_REG_ESP, sp + 4 + 4 * count)

    # --- Windows, as far as the code uses it ---
    def SHGetFolderPathW(self, hwnd, csidl, token, flags, path):
        assert csidl == 5 and path
        self.documents_asked += 1
        self.u.mem_write(path, DOCUMENTS.encode('utf-16-le') + b'\0\0')
        return 0

    def SHCreateDirectoryExW(self, hwnd, path, attributes):
        assert self.wide(path) == USER, self.wide(path)
        if USER.lower() in self.folders:
            return 183                              # ERROR_ALREADY_EXISTS
        self.folders.add(USER.lower())
        return 0

    def SHFileOperationW(self, operation):
        """SHFILEOPSTRUCTW, packed: hwnd, wFunc, pFrom (names, each zero-ended, then a zero), pTo, fFlags."""
        window, function, names, to, flags = struct.unpack('<IIIIH', bytes(self.u.mem_read(operation, 18)))
        raw = bytes(self.u.mem_read(names, 1024))
        listed = raw[:next(i for i in range(0, len(raw), 2) if raw[i:i + 4] == b'\0\0\0\0') + 4]
        self.deleted.append((window, function, listed.decode('utf-16-le'), to, flags))
        return 0

    def CreateFileW(self, path, access, share, security, disposition, flags, template):
        path = self.wide(path)
        if path == MARKER:
            assert access == 0x40000000 and disposition == 1  # CREATE_NEW
            self.marker = True
            self.markers_made += 1
            data = b''
        elif path.lower() in self.locked:
            self.last_error = 32
            return -1
        elif disposition == 3:                      # OPEN_EXISTING, to read
            assert access == 0x80000000
            if path not in self.files:
                folder = path.rsplit('\\', 1)[0].lower()
                self.last_error = 2 if folder in self.folders else 3
                return -1
            data = self.files[path]
        else:
            assert disposition == 2 and access == 0x40000000
            assert path.rsplit('\\', 1)[0].lower() in self.folders, 'a file in a folder never made'
            self.files[path] = data = b''
        handle = 0x100 + len(self.handles) * 4
        self.handles[handle] = [path, data, 0]
        return handle

    def ReadFile(self, handle, buffer, size, read, overlapped):
        path, data, at = self.handles[handle]
        part = data[at:at + size]
        self.u.mem_write(buffer, part)
        self.handles[handle][2] += len(part)
        self.word(read, len(part))
        return 1

    def WriteFile(self, handle, buffer, size, written, overlapped):
        path = self.handles[handle][0]
        self.files[path] += bytes(self.u.mem_read(buffer, size))
        self.word(written, size)
        return 1

    def CloseHandle(self, handle):
        del self.handles[handle]
        return 1

    def GetModuleFileNameW(self, module, buffer, size):
        assert module == 0 and size > len(SELF)
        self.u.mem_write(buffer, SELF.encode('utf-16-le') + b'\0\0')
        return len(SELF)

    def GetModuleFileNameA(self, module, buffer, size):
        """The ANSI path: a letter outside the code page is a '?', as Windows gives it."""
        path = SELF.encode('ascii', 'replace')
        assert module == 0 and size > len(path)
        self.u.mem_write(buffer, path + b'\0')
        return len(path)

    def GetFileAttributesW(self, path):
        assert self.wide(path) == MARKER, self.wide(path)
        if self.marker:
            return 0x20
        self.last_error = 2
        return 0xFFFFFFFF

    def GetLastError(self):
        return self.last_error

    def DeleteFileW(self, path):
        if self.wide(path) == MARKER:
            self.marker = False
        self.files.pop(self.wide(path), None)
        return 1

    def MoveFileExW(self, existing, new, flags):
        if flags == 2:                              # MOVEFILE_COPY_ALLOWED: move_settings
            existing, new = self.wide(existing), self.wide(new)
            assert existing.startswith(OLD + '\\') and new.startswith(USER + '\\'), (existing, new)
            if existing not in self.files:
                self.last_error = 2
                return 0
            self.files[new] = self.files.pop(existing)
            self.marker |= new == MARKER
            return 1
        assert flags == 1
        if self.wide(new).lower() in self.readonly:
            self.last_error = 5
            return 0
        self.files[self.wide(new)] = self.files.pop(self.wide(existing))
        return 1

    def GetProcessHeap(self):
        return 0x7000

    def HeapAlloc(self, heap, flags, size):
        address, self.heap = self.heap, self.heap + ((size + 15) & ~15)
        self.live.add(address)
        return address

    def HeapFree(self, heap, flags, address):
        self.live.remove(address)
        return 1

    def GetModuleHandleA(self, name):
        return {'kernel32.dll': 0x7100, 'user32.dll': 0x7200, 'shell32.dll': 0x7300}[self.ansi(name).lower()]

    def GetProcAddress(self, module, name):
        name = self.ansi(name)
        assert (module, name) in {(0x7100, 'GetUserDefaultLCID'), (0x7100, 'MoveFileExW'), (0x7100, 'DeleteFileW'),
                                  (0x7300, 'SHGetFolderPathW'), (0x7300, 'SHCreateDirectoryExW'),
                                  (0x7300, 'SHFileOperationW'),
                                  (0x7200, 'CreatePopupMenu'), (0x7200, 'AppendMenuW'),
                                  (0x7200, 'TrackPopupMenu'), (0x7200, 'DestroyMenu')}, name
        return STUBS + 4 * NAMES.index(name)

    def GetUserDefaultLCID(self):
        return self.lcid

    def CreatePopupMenu(self):
        self.menu = []
        return 0x900

    def AppendMenuW(self, menu, flags, command, text):
        assert menu == 0x900
        self.menu.append((flags, command, self.wide(text)))
        return 1

    def GetWindowRect(self, window, rect):
        assert window == 0x777
        self.u.mem_write(rect, struct.pack('<iiii', 766, 12, 800, 30))
        return 1

    def TrackPopupMenu(self, menu, flags, x, y, reserved, window, rect):
        assert (menu, flags, x, y, window) == (0x900, 0x180, 766, 30, 0x777)
        return self.pick

    def DestroyMenu(self, menu):
        assert menu == 0x900
        self.menu_destroyed = True
        return 1

    # --- the launcher's code ---
    def run(self, start, eax=0, args=(), stop_at=STOP, esi=0):
        sp = STACK - 4 * (len(args) + 1)
        self.word(sp, STOP)
        for i, value in enumerate(args):
            self.word(sp + 4 + 4 * i, value)
        self.u.reg_write(UC_X86_REG_ESP, sp)
        self.u.reg_write(UC_X86_REG_EAX, eax)
        self.u.reg_write(UC_X86_REG_ESI, esi)
        self.u.emu_start(start + self.delta, stop_at if stop_at == STOP else stop_at + self.delta, count=200000)
        return self.u.reg_read(UC_X86_REG_EAX), self.u.reg_read(UC_X86_REG_ESP) - sp

    def reload(self):
        self.word(SETTINGS + 0x1C, 0xEEEE)
        _, moved = self.run(0x1D852, eax=SETTINGS)
        assert moved == 4, 'reload_language returns as it was called'
        assert not self.live, 'a buffer left unfreed'
        return self.word(SETTINGS + 0x1C)

    def save(self, index):
        self.word(SETTINGS + 0x1C, index)
        _, moved = self.run(0x1D8DA, args=(SETTINGS,))
        assert moved == 8, 'save_language takes its argument (ret 4)'
        assert not self.live and not self.handles, 'a buffer or a file left open'


def check(data, delta):
    names = [name for name, *_ in LANGUAGES]
    index = names.index
    count = 0

    def launcher(files=None, lcid=0x0409, folder=True):
        launcher = Launcher(data, delta)
        launcher.files = dict(files or {})
        if not folder:
            launcher.folders.clear()
        launcher.lcid = lcid
        return launcher

    # The start: the line, else the locale, else English; nothing written.
    cases = [
        ({CFG: b'account_name x\r\nlocalization czech\r\nr_fullscreen on\r\n'}, 0x0419, 'czech'),
        ({CFG: b'localization belarusian'}, 0x0409, 'belarusian'),
        ({CFG: b'localization\tukrainian\r\n'}, 0x0409, 'ukrainian'),
        ({CFG: b'localization original\r\n'}, 0x0419, 'russian'),
        ({CFG: b'localization Czech\r\n'}, 0x0411, 'english'),
        ({CFG: b'localizations czech\r\n# localization german\r\n'}, 0x0405, 'czech'),
        ({CFG: b'a 1\nlocalization hungarian\n'}, 0x0409, 'hungarian'),
        ({}, 0x081A, 'serbian'),
        ({}, 0x0C1A, 'serbian'),
        ({}, 0x141A, 'serbian'),
        ({}, 0x041A, 'croatian'),
        ({}, 0x101A, 'croatian'),
        ({}, 0x1041A, 'croatian'),
        ({CFG: b'localization croatian\r\n'}, 0x081A, 'croatian'),
        ({CFG: b'localization serbian\r\n'}, 0x041A, 'serbian'),
        ({}, 0x0C07, 'german'),
        ({}, 0x0411, 'english'),
    ]
    for files, lcid, expected in cases:
        one = launcher(files, lcid)
        assert one.reload() == index(expected), (files, lcid, expected, one.word(SETTINGS + 0x1C))
        assert one.files == files, 'the start writes nothing'
        assert not one.documents_asked and not one.deleted, 'the folder there: Documents not asked'
        count += 1

    # The folder made: the settings of Documents moved into it, its bake cache deleted, once.
    old = {f'{OLD}\\{name}': f'{name}\n'.encode() for name in TAKEN}
    old[f'{OLD}\\user.cfg'] = b'r_fullscreen on\r\nlocalization ukrainian\r\n'
    for kept in (TAKEN, TAKEN[:1], TAKEN[1:], ()):
        files = {path: data for path, data in old.items() if path.rsplit('\\', 1)[1] in kept}
        one = launcher(files, 0x0405, folder=False)
        one.marker = False
        expected = 'ukrainian' if 'user.cfg' in kept else 'czech'
        assert one.reload() == index(expected), (kept, one.word(SETTINGS + 0x1C))
        moved = {f'{USER}\\{path.rsplit(chr(92), 1)[1]}': data for path, data in files.items()}
        # no marker came along: the one-time reset writes its line (check_torrent_box_026g.py)
        written = {} if MARKER in moved else {CFG: moved.get(CFG, b'') + b'enable_torrent_seeding off\r\n'}
        assert {**moved, **written} == one.files, (kept, one.files)
        assert one.folders == {USER.lower()} and one.documents_asked == 1
        assert one.deleted == [(0, 3, f'{OLD}\\streamed_textures\0\0', 0, 0x414)], one.deleted
        before = dict(one.files)
        one.reload()
        assert one.files == before and one.documents_asked == 1 and len(one.deleted) == 1, 'moved once'
        count += 1
    one = launcher(old, 0x0405)
    assert one.reload() == index('czech') and not one.documents_asked and not one.deleted
    assert one.files == old, 'the folder there: what Documents holds is left alone'
    count += 1

    # A choice: the line replaced, added, or the file made; others kept.
    body = b'account_name x\r\nbind artefact kH\r\nlocalization polish\r\nr_fullscreen on\r\n'
    for chosen in names:
        one = launcher({CFG: body})
        one.save(index(chosen))
        assert one.files == {CFG: body.replace(b'polish', chosen.encode())}, one.files
        assert one.reload() == index(chosen)
        count += 1
    for before, after in [
            (b'a 1\r\nb 2\r\n', b'a 1\r\nb 2\r\nlocalization finnish\r\n'),
            (b'a 1\r\nb 2', b'a 1\r\nb 2\r\nlocalization finnish\r\n'),
            (b'', b'localization finnish\r\n'),
            (b'localization   english   \r\nz 1', b'localization finnish\r\nz 1'),
            (b'x 1\nlocalization english\nz 1\n', b'x 1\nlocalization finnish\nz 1\n')]:
        one = launcher({CFG: before})
        one.save(index('finnish'))
        assert one.files == {CFG: after}, (before, one.files)
        count += 1
    one = launcher({})
    one.save(index('czech'))
    assert one.files == {CFG: b'localization czech\r\n'}
    count += 1
    big = b'#' * L_CFG_SIZE + b'\r\nlocalization polish\r\n'
    one = launcher({CFG: big})
    one.save(index('czech'))
    assert one.files == {CFG: big}, 'a file too big to read whole is left alone'
    one = launcher({CFG: body})
    one.locked.add(CFG.lower())
    one.save(index('czech'))
    assert one.files == {CFG: body}, 'a file that cannot be opened is left alone'
    count += 2

    # The menu: every language by its own name, the current one checked.
    for current in (0, index('czech')):
        for pick in (0, index('belarusian') + 1, 1):
            one = launcher()
            one.word(SETTINGS + 0x1C, current)
            one.word(MENU + 0x4, 0x777)
            one.word(MENU + 0x154, SETTINGS)
            one.pick = pick
            _, moved = one.run(0x19A08, args=(MENU,))
            assert moved == 4, 'the click returns as it was called (cdecl)'
            assert one.menu == [(8 if i == current else 0, i + 1, native)
                                for i, (_, native, *_) in enumerate(LANGUAGES)], one.menu
            assert one.selected == ([(MENU, pick - 1)] if pick else [])
            count += 1

    # The launcher's own log's folder (get_user_data_folder 0x11000): the game's logs, made once.
    logs = (SELF.rsplit('\\', 3)[0] + '\\logs').encode('ascii', 'replace')
    one = launcher()
    folder, moved = one.run(0x11000)
    again, _ = one.run(0x11000)
    assert moved == 4 and folder == again == 0x488E0 + delta and one.ansi(folder).encode('latin-1') == logs, \
        one.ansi(folder)
    assert not one.documents_asked and not one.files
    count += 1

    # The label, the LANGID and the page's code of every language.
    for i, (name, native, windows, code) in enumerate(LANGUAGES):
        one = launcher()
        label, _ = one.run(0x19663, eax=i, stop_at=0x1966A)
        assert one.wide(label) == code.upper(), (name, one.wide(label))
        one.run(0x150B3, eax=i, stop_at=0x150BB)
        assert one.u.reg_read(UC_X86_REG_ESI) == LAUNCHER_UI.get(code, 0x0409), name
        one.word(0x4819C + delta, i)
        page, _ = one.run(0x1A84B)
        assert one.wide(page) == (code if code in LAUNCHER_UI else 'en'), name
        count += 1
    return count



def use_game(folders):
    global SELF, USER, CFG, MARKER, DOCUMENTS, OLD
    game, DOCUMENTS = folders
    SELF, USER, OLD = game + '\\binaries\\x86\\launcher_skhid.exe', game + '\\user', DOCUMENTS + '\\survarium'
    CFG = USER + '\\user.cfg'
    # "Allow torrent"'s one-time reset done (check_torrent_box_026g.py runs it).
    MARKER = USER + '\\launcher_skhid.torrent_reset'


def main():
    original = Path(sys.argv[1]).read_bytes()
    code = L.code()
    patched, _ = L.build(original, code)
    for folders in GAME_FOLDERS:
        use_game(folders)
        for delta in (0, 0x100000):
            count = check(bytes(patched), delta)
            print(f'{folders[0]}, base+{delta:#x}: {count} language cases pass')
    print('ALL LANGUAGE CASES PASSED')


if __name__ == '__main__':
    main()
