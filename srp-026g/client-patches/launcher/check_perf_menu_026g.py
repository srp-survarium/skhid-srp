#!/usr/bin/env python3
"""Runs the settings gear's "Measure performance" menu of the patched launcher
(patch 18, launcher_values_026g.asm "Measure performance") under Unicorn, at
its own base and rebased, with Windows' functions and the launcher's helpers
stubbed (check_relay_box_026g's), user.cfg check_language_026g's.

Usage: python check_perf_menu_026g.py ORIGINAL_survarium_launcher.exe

Checks:
- the gear (the settings button, form+1DCh) is at its own place in the top
  bar again: its rect 0x45814 819, 12;
- its click (0x1B810, the callback, the form its argument): a menu of one
  row under the gear, "Measure performance (sent to the server)" in the
  launcher's language (Russian, Ukrainian, German, Polish; English for the
  game's other languages), ticked while user.cfg's `srp_perf_collect` is
  `on` (none, `off`, another word, `on2`: not ticked);
- a pick writes the line the other way (`on` for not ticked, `off` for
  ticked), the file's other lines kept, the line added when there was none,
  user.cfg made when there was none; no pick writes nothing; the menu
  destroyed; the stack as it was.
"""
from pathlib import Path
import struct
import sys
import check_language_026g as C
import check_relay_box_026g as R
import patch_launcher_026g as L

GEAR = 0x1DC
GEAR_WINDOW = R.BOX_WINDOW
ROW = {'en': 'Measure performance (sent to the server)',
       'ru': 'Замерять производительность (отправляется на сервер)',
       'uk': 'Вимірювати продуктивність (надсилається на сервер)',
       'de': 'Leistung messen (wird an den Server gesendet)',
       'pl': 'Mierz wydajność (wysyłane na serwer)'}
BODY = b'account_name x\r\nlocalization russian\r\nr_fullscreen on\r\n'


def check(data, delta):
    count = 0
    one = R.Relay(data, delta)
    assert struct.unpack('<2i', one.u.mem_read(0x45814 + delta, 8)) == (819, 12), 'the gear at its place'
    cases = [(cfg, pick, index)
             for cfg in (None, BODY, BODY + b'srp_perf_collect on\r\n', BODY + b'srp_perf_collect off\r\n',
                         b'srp_perf_collect\ton', b'srp_perf_collect on2\r\n', b'srp_perf_collects on\r\n')
             for pick in (0, 1) for index in (0, 2)]
    cases += [(BODY, 0, index) for index in R.BY_INDEX]
    for cfg, pick, index in cases:
        one = R.Relay(data, delta)
        R.form(one, delta)
        one.word(R.LANGUAGE_GLOBAL + delta, index)
        one.word(R.FORM + GEAR + 4, GEAR_WINDOW)
        if cfg is not None:
            one.files[C.CFG] = cfg
        before = dict(one.files)
        one.log.clear()
        one.pick, one.menu_destroyed = pick, False
        assert one.go(0x1B810, C.STOP, args=(R.FORM,)), 'the stack as it was'
        ticked = cfg is not None and any(line.split() == [b'srp_perf_collect', b'on'] for line in cfg.splitlines())
        menus = [e for e in one.log if e[0] == 'menu']
        assert menus == [('menu', [(8 if ticked else 0, 1, ROW[R.BY_INDEX[index]])])], (cfg, menus)
        assert one.menu_destroyed
        if not pick:
            assert one.files == before, 'no pick writes nothing'
        else:
            value = b'off' if ticked else b'on'
            text = one.files[C.CFG]
            lines = [line for line in text.splitlines() if line.split()[:1] == [b'srp_perf_collect']]
            assert lines == [b'srp_perf_collect ' + value], (cfg, text)
            for line in (cfg or b'').splitlines():
                if line.split()[:1] not in ([b'srp_perf_collect'],):
                    assert line in text.splitlines(), (cfg, text)
        count += 1
    return count


def main():
    original = Path(sys.argv[1]).read_bytes()
    code = L.code()
    patched, _ = L.build(original, code)
    C.use_documents(C.DOCUMENTS_FOLDERS[0])
    for delta in (0, 0x100000):
        print(f'base+{delta:#x}: {check(bytes(patched), delta)} Measure performance cases pass')
    print('ALL MEASURE PERFORMANCE CASES PASSED')


if __name__ == '__main__':
    main()
