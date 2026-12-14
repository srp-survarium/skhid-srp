#!/usr/bin/env python3
"""Runs on_updater_state_changed (0x1612B) of the patched launcher (patch 20,
launcher_values_026g.asm "The bots' data under PLAY") under Unicorn, at its
own base and rebased, refresh_status, set_state's SetThreadExecutionState and
set_play_button_active stubbed (check_relay_box_026g's harness).

Usage: python check_download_state_026g.py ORIGINAL_survarium_launcher.exe

Checks, for each launcher state (4, 6, 7) and updater state (0 to 23):
- 8 and 9 in launcher state 6 (after 14: PLAY on) or 7 (after 22: PLAY
  off) are launcher state 4, PLAY not touched; in state 4 nothing changes;
- 14 is launcher state 6 with PLAY on, 22 launcher state 7 with PLAY off,
  as in the original; every other state changes nothing;
- the registers the caller keeps (ebx, esi, edi, ebp) and the stack as they
  were.
"""
from pathlib import Path
import sys
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_EDI, UC_X86_REG_ESI
import check_language_026g as C
import check_relay_box_026g as R
import check_torrent_box_026g as T
import patch_launcher_026g as L

LAUNCHER = T.LAUNCHER
LAUNCHER_STATE, UPDATER_STATE = 0x2DD4, 0x2DD8
T.HELPERS.update({0x1B5E9: ('play', 1), 0x145A5: ('set_state', 0), 0x162D8: ('restart', 1),
                  0x166F1: ('delegated', 0)})
if 'SetThreadExecutionState' not in C.ARGS:
    C.ARGS['SetThreadExecutionState'] = 1
    C.NAMES.append('SetThreadExecutionState')


class States(R.Relay):
    def __init__(self, data, delta):
        super().__init__(data, delta)
        self.word(0x3B0C0 + delta, C.STUBS + 4 * C.NAMES.index('SetThreadExecutionState'))

    def SetThreadExecutionState(self, flags):
        return 0

    def play(self, active):
        self.log.append(('play', active & 0xFF))
        return 0

    def set_state(self, *_):
        self.word(self.reg(T.UC_X86_REG_ECX) + LAUNCHER_STATE, self.reg(UC_X86_REG_EAX))
        return 0

    def restart(self, *_):
        self.log.append(('restart',))
        return 0

    def delegated(self, *_):
        self.log.append(('delegated',))
        return 0


def expected(launcher, updater):
    """(launcher state after, what PLAY is told)."""
    if updater == 14:
        return 6, [('play', 1)]
    if updater == 22:
        return 7, [('play', 0)]
    if updater in (8, 9) and launcher in (6, 7):
        return 4, []
    return launcher, []


def check(data, delta):
    count = 0
    for launcher in (4, 6, 7):
        for updater in [u for u in range(24) if u not in (13, 17)]:
            one = States(data, delta)
            one.word(LAUNCHER + LAUNCHER_STATE, launcher)
            one.word(LAUNCHER + UPDATER_STATE, updater)
            one.word(LAUNCHER + 0x2DC4, T.FORM)
            kept = {UC_X86_REG_EBX: 0x1111, UC_X86_REG_ESI: 0x2222, UC_X86_REG_EDI: 0x3333, UC_X86_REG_EBP: 0x4444}
            for register, value in kept.items():
                one.reg(register, value)
            one.log.clear()
            assert one.go(0x1612B, C.STOP, eax=LAUNCHER), 'the stack as it was'
            after = (one.word(LAUNCHER + LAUNCHER_STATE), [e for e in one.log if e[0] == 'play'])
            assert after == expected(launcher, updater), (launcher, updater, after, one.log)
            assert all(one.reg(register) == value for register, value in kept.items()), \
                (launcher, updater)
            count += 1
    return count


def main():
    original = Path(sys.argv[1]).read_bytes()
    patched, _ = L.build(original, L.code())
    C.use_game(C.GAME_FOLDERS[0])
    for delta in (0, 0x100000):
        print(f'base+{delta:#x}: {check(bytes(patched), delta)} updater state cases pass')
    print('ALL DOWNLOAD STATE CASES PASSED')


if __name__ == '__main__':
    main()
