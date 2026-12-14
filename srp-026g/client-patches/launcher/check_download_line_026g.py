#!/usr/bin/env python3
"""Runs the downloading line of the patched launcher (patch 22, its three
sites in refresh_status) under Unicorn, at its own base and rebased, the
launcher's text helpers stubbed (check_relay_box_026g's harness).

Usage: python check_download_line_026g.py ORIGINAL_survarium_launcher.exe

Checks, refresh_status from the updater's states 8 and 9 (0x16926) to the
texts drawn (0x16F2C), in state 9, for the progress message's bytes, speed
and file count (patch 17):
- the line's left text is "... left" (with "(5/69)" while a count is kept)
  while the total is known, else nothing; the middle text is nothing;
  "Estimated time < ..." is never loaded;
- its right text is "Speed ..." while the speed is not 0 (either dword),
  else nothing;
- the stack as it was.
"""
from pathlib import Path
import sys
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EDI, UC_X86_REG_ESI
import check_language_026g as C
import check_relay_box_026g as R
import check_torrent_box_026g as T
import patch_launcher_026g as L

LAUNCHER = T.LAUNCHER
PROGRESS, UPDATER_STATE = 0x2B80, 0x2DD8
FILE_COUNT = 0x4A810
TEXTS = {0x8D: '%s left', 0xD5: 'Speed %s', 0xD6: 'Estimated time < %s'}
# refresh_status' three texts, from its esp: left, middle, right.
LEFT, MIDDLE, RIGHT = 0x30, 0x530, 0x630
T.HELPERS.update({0x1DA4B: ('size_text', None), 0x1D942: ('speed_text', None), 0x17AFA: ('format', None)})
# (done, total, speed, (file, of) or None)
CASES = [(0, 0, 0, None), (0, 0, 5000, None), (100, 1000, 0, None), (100, 1000, 5000, None),
         (100, 1000, 5000, (5, 69)), (1000, 1000, 0, (69, 69)), (1 << 32, 1 << 33, 1 << 32, None)]


class Line(R.Relay):
    def load_string(self, number, buffer, size, *_):
        self.log.append(('load', number))
        self.u.mem_write(buffer, TEXTS[number].encode('utf-16-le') + b'\0\0')
        return 1

    def size_text(self, low, high, buffer, *_):
        self.u.mem_write(buffer, f'{high << 32 | low} B'.encode('utf-16-le') + b'\0\0')
        return 0

    def speed_text(self, *_):
        """eax the speed's low dword, edi the buffer (kept)."""
        self.u.mem_write(self.reg(UC_X86_REG_EDI), f'{self.reg(UC_X86_REG_EAX)} B/s'.encode('utf-16-le') + b'\0\0')
        return 0

    def format(self, buffer, form, value, *_):
        self.u.mem_write(buffer, self.wide(form).replace('%s', self.wide(value)).encode('utf-16-le') + b'\0\0')
        return 0


def check(data, delta):
    count = 0
    for done, total, speed, file_of in CASES:
        one = Line(data, delta)
        one.u.mem_write(LAUNCHER + PROGRESS, b''.join(v.to_bytes(8, 'little') for v in (done, total, speed, 0)))
        one.word(LAUNCHER + UPDATER_STATE, 9)
        file, of = file_of or (0, 0)
        one.word(FILE_COUNT + delta, of << 16 | file)
        sp = C.STACK
        one.u.mem_write(sp, b'\xEE' * 0xB40)
        for text in (LEFT, MIDDLE, RIGHT):
            one.u.mem_write(sp + text, b'\0\0')
        one.log.clear()
        assert one.go(0x16926, 0x16F2C, esi=LAUNCHER), 'the stack as it was'
        assert one.reg(UC_X86_REG_ESI) == LAUNCHER
        left = f'{total - done} B left' + (f' ({file}/{of})' if file_of else '') if total else ''
        right = f'Speed {speed & 0xFFFFFFFF} B/s' if speed else ''
        texts = [one.wide(sp + text) for text in (LEFT, MIDDLE, RIGHT)]
        assert texts == [left, '', right], (done, total, speed, texts)
        assert ('load', 0xD6) not in one.log, one.log
        count += 1
    return count


def main():
    original = Path(sys.argv[1]).read_bytes()
    patched, _ = L.build(original, L.code())
    C.use_game(C.GAME_FOLDERS[0])
    for delta in (0, 0x100000):
        print(f'base+{delta:#x}: {check(bytes(patched), delta)} downloading line cases pass')
    print('ALL DOWNLOADING LINE CASES PASSED')


if __name__ == '__main__':
    main()
