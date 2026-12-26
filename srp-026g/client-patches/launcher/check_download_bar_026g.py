#!/usr/bin/env python3
"""Runs the updater's messages through the patched launcher (patch 20, the
bots' data under PLAY, its bar) under Unicorn, at its own base and rebased:
on_updater_message's dispatch (0x15BAC) to its end (0x16093), with
on_updater_state_changed, set_state, refresh_status, set_status_texts and
set_play_button_active as they are; Windows' functions, the launcher's text
helpers and the bar's pictures (0x1C1A1, 0x1C20D) stubbed
(check_relay_box_026g's and check_download_line_026g's harness). A language
picked is on_message_processed's form made anew: its PLAY (0x14FED to
set_play_button_active's return, 0x15006), then the new form in place of the
old one, as on_new_form_ready puts it.

Usage: python check_download_bar_026g.py ORIGINAL_survarium_launcher.exe

Checks, with one form and with a second one being made (a language picked),
the status bar's window (form+4ECh) at every refresh: shown only while the
updater downloads or installs.
- "Checking game version..." (02 04): hidden;
- an update (02 09, 0B, 01 ...): shown, the bar at its progress;
- "The latest version of the game is installed" (02 0E): hidden, one text,
  PLAY on;
- the bots' data after it (02 09, 0B, 01 ...): shown, the bar at its
  progress, "... left (1/67)" and "Speed ...", PLAY not touched;
- its end (0B 00, 02 0E): hidden again, PLAY on;
- "Server maintenance..." (02 16) during the bots' data: hidden, PLAY off;
- the update after the wait (02 04: still "Server maintenance...", hidden;
  02 09, 0B, 01 ...): the download shown at its progress, PLAY off; the
  server gone again (02 16): "Server maintenance..." again, hidden, PLAY
  off; a download again, then 02 0E: PLAY on;
- a language picked during the update, the bots' data, maintenance and the
  download in maintenance (one form): the new form's PLAY as the shown
  one's, off, on, off, off;
- each state the updater says (client/updater logic/src/pipe.rs) after a
  download in launcher state 4: shown in 8, 9 and 16 only, hidden in its
  error (01), checks (04, 05), retry (0A), "Download complete" (0C), 0F and
  13h;
- refresh_status alone with the updater downloading: shown in launcher
  state 4 only (hidden in 1, 2, 3, 5, 6, 7 and 8);
- ShowWindow is called for each bar once per refresh and for nothing else;
  the stack, ebx and ebp as they were (the dispatch's end pops the others).
It fails on the launcher without these parts of patch 20.
"""
from pathlib import Path
import struct
import sys
from unicorn.x86_const import UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_ESI, \
    UC_X86_REG_ESP
import check_download_line_026g as D
import check_language_026g as C
import check_torrent_box_026g as T
import patch_launcher_026g as L

LAUNCHER, FORM, PANEL = T.LAUNCHER, T.FORM, T.PANEL
FORMS = 0x2DC4                          # the launcher's form, then the one being made
LAUNCHER_STATE, UPDATER_STATE = 0x2DD4, 0x2DD8
BAR, BAR_VALUE = 0x4EC, 0x4F8           # form+4E8h: the status bar; its window, its value
SECOND = 0x33100000                     # the form being made
WINDOWS = {FORM: 0x4E81, SECOND: 0x4E82}
SW_HIDE, SW_SHOWNA = 0, 8
PLAY_CALLBACK = 0x638                   # form: PLAY's click callback, 0 while PLAY is off
SET_PLAY = 0x1B5E9                      # set_play_button_active(on), edi the form
# refresh_status runs here as it is (check_relay_box_026g stubs it).
del T.HELPERS[0x16811]
T.HELPERS.update({0x11F1D: ('image', 3), 0x1C1A1: ('bar_pictures', 0), 0x1C20D: ('bar_pictures', 0)})
for name, count in (('SetThreadExecutionState', 1), ('ShowWindow', 2)):
    if name not in C.ARGS:
        C.ARGS[name] = count
        C.NAMES.append(name)


class Bar(D.Line):
    def __init__(self, data, delta):
        super().__init__(data, delta)
        self.u.mem_map(SECOND, 0x2000)
        for slot, name in ((0x3B0C0, 'SetThreadExecutionState'), (0x3B358, 'ShowWindow')):
            self.word(slot + delta, C.STUBS + 4 * C.NAMES.index(name))
        self.refreshes = 0
        self.shown = {window: True for window in WINDOWS.values()}     # status_bar makes it visible

    def hook(self, u, address, size, user):
        if address == 0x16811 + self.delta:
            self.refreshes += 1
        if address == SET_PLAY + self.delta:
            self.log.append(('play', self.u.mem_read(self.reg(UC_X86_REG_ESP) + 4, 1)[0]))
        super().hook(u, address, size, user)

    def SetThreadExecutionState(self, flags):
        return 0

    def ShowWindow(self, window, how):
        self.log.append(('show', window, how))
        self.shown[window] = how != SW_HIDE
        return 1

    def image(self, number, kind, how):
        """image::image(id, type, kind), esi = the picture: its bitmap and size."""
        self.u.mem_write(self.reg(UC_X86_REG_ESI), struct.pack('<3I', 0x99, 899, 86))
        return self.reg(UC_X86_REG_ESI)

    def bar_pictures(self, *_):
        return 0

    def format(self, buffer, form, value, *_):
        """And " %d%%", state 8's percentage."""
        text = self.wide(form)
        if '%s' in text:
            text = text.replace('%s', self.wide(value))
        else:
            text = text.replace('%d', str(value)).replace('%%', '%')
        self.u.mem_write(buffer, text.encode('utf-16-le') + b'\0\0')
        return 0

    def load_string(self, number, buffer, size, *_):
        if number == 0xD3:
            return T.Box.load_string(self, number, buffer, size)
        text = D.TEXTS.get(number, f'string {number:#x}')
        self.u.mem_write(buffer, text.encode('utf-16-le') + b'\0\0')
        return 1


def form(one, at):
    one.u.mem_write(at, bytes(0x2000))
    one.word(at + 4, 0x444)
    one.word(at + 0xEC, PANEL)
    one.word(at + BAR, WINDOWS[at])
    one.u.mem_write(at + BAR_VALUE, b'\xFF\xFF')        # as status_bar makes it


def launcher(data, delta, forms):
    one = Bar(data, delta)
    one.u.mem_write(LAUNCHER, bytes(0x6000))
    for number, at in enumerate(forms):
        form(one, at)
        one.word(LAUNCHER + FORMS + 4 * number, at)
    one.word(LAUNCHER + LAUNCHER_STATE, 4)          # the updater connected
    return one


def message(one, kind, payload):
    """One message of the updater, from on_updater_message's dispatch to its end."""
    at = T.FRAME + 0x200
    one.u.mem_write(at, payload)
    sp = C.STACK - 0x100
    one.u.mem_write(sp, bytes(0x40))
    one.u.mem_write(sp + 0xF, bytes([kind]))
    one.word(sp + 0x18, at)
    one.reg(UC_X86_REG_ESP, sp)
    # The end pops edi, esi and ebx, then leaves by ebp: those two are kept.
    kept = {UC_X86_REG_EBX: LAUNCHER, UC_X86_REG_EBP: 0x9ABC}
    for register, value in kept.items():
        one.reg(register, value)
    one.u.emu_start(0x15BAC + one.delta, 0x16093 + one.delta, count=2000000)
    assert one.reg(UC_X86_REG_EIP) == 0x16093 + one.delta, hex(one.reg(UC_X86_REG_EIP))
    assert one.reg(UC_X86_REG_ESP) == sp, 'the stack as it was'
    assert all(one.reg(register) == value for register, value in kept.items()), 'the registers as they were'


def state(number):
    return 2, bytes([number])


def progress(done, total, speed):
    return 1, struct.pack('<4Q', done, total, speed, 0)


def count(file, of):
    return 0x0B, struct.pack('<2H', file, of)


def shown(one, forms):
    """Whether the forms' bars are shown (all, or none)."""
    seen = {one.shown[WINDOWS[at]] for at in forms}
    assert len(seen) == 1, one.shown
    return seen.pop()


def told_once(one, forms):
    """Whether ShowWindow told each bar what it is once per refresh, and nothing else."""
    how = SW_SHOWNA if shown(one, forms) else SW_HIDE
    return [entry for entry in one.log if entry[0] == 'show'] == \
        [('show', WINDOWS[at], how) for _ in range(one.refreshes) for at in forms]


def play_on(one, at):
    return one.word(at + PLAY_CALLBACK) != 0


def pick(one, forms):
    """A language picked: the form made anew gets PLAY, then is shown in place
    of the old one. -> the forms, the new one's."""
    new = SECOND if forms[0] == FORM else FORM
    form(one, new)
    one.shown[WINDOWS[new]] = True
    one.word(LAUNCHER + FORMS + 4, new)
    one.log.clear()
    assert one.go(0x14FED, 0x15006, ebx=LAUNCHER), 'the stack as it was'
    assert one.reg(UC_X86_REG_EBX) == LAUNCHER and one.reg(UC_X86_REG_EDI) == new
    one.word(LAUNCHER + FORMS, new)
    one.word(LAUNCHER + FORMS + 4, 0)
    return [new]


def value(one, at):
    return struct.unpack('<H', one.u.mem_read(at + BAR_VALUE, 2))[0]


def texts(one):
    return [entry[1] for entry in one.log if entry[0] == 'text' and entry[1] != 'Allow torrent']


DOWNLOADING = ['900 B left (1/67)', '', 'Speed 5000 B/s']
PICK = None                             # a language picked
# (what, the messages or PICK, the launcher's state after, the bars shown (PICK: the next refresh's),
#  what PLAY is told, PLAY on after, the texts drawn last)
STEPS = [
    ('checking the version', [state(4)], 4, False, [], False, ['string 0x86', '', '']),
    ('an update', [state(9), count(1, 67), progress(100, 1000, 5000)], 4, True, [], False, DOWNLOADING),
    ('a language picked during the update', PICK, 4, None, [], False, []),
    ('the latest version', [count(0, 0), state(14)], 6, False, [('play', 1)], True, ['string 0x87']),
    ("the bots' data", [state(9), count(1, 67), progress(100, 1000, 5000)], 4, True, [], True, DOWNLOADING),
    ("a language picked during the bots' data", PICK, 4, None, [], True, []),
    ("the bots' data on the new form", [progress(100, 1000, 5000)], 4, True, [], True, DOWNLOADING),
    ("the bots' data done", [count(0, 0), state(14)], 6, False, [('play', 1)], True, ['string 0x87']),
    ("the bots' data again", [progress(0, 0, 0), state(9), progress(0, 1000, 0)], 4, True, [], True, ['1000 B left', '', '']),
    ('server maintenance', [state(22)], 7, False, [('play', 0)], False, ['string 0xb2', '', '']),
    ('a language picked in maintenance', PICK, 7, None, [], False, []),
    ('checking after the wait', [state(4)], 7, False, [], False, ['string 0xb2', '', '']),
    ('a download in maintenance', [state(9), count(1, 67), progress(100, 1000, 5000)], 4, True, [], False,
     DOWNLOADING),
    ('a language picked during it', PICK, 4, None, [], False, []),
    ('the server gone again', [count(0, 0), state(22)], 7, False, [('play', 0)], False, ['string 0xb2', '', '']),
    ('a download in maintenance again', [state(9), progress(100, 1000, 5000)], 4, True, [], False,
     ['900 B left', '', 'Speed 5000 B/s']),
    ('the latest version after it', [state(14)], 6, False, [('play', 1)], True, ['string 0x87']),
]
# The states client/updater says (logic/src/pipe.rs) but 0E and 16h (STEPS),
# 0D (never said) and 11h (not either): the bar shown in 8, 9 and 16 only.
SAID = (1, 4, 5, 8, 9, 10, 12, 15, 16, 19)
DOWNLOADS = (8, 9, 16)


def check(data, delta):
    cases = 0
    for shown_forms in ([FORM], [FORM, SECOND]):
        forms = shown_forms
        # Asserted last: the bar's visibility is the first thing a launcher
        # without the patch gets wrong.
        not_once = []
        one = launcher(data, delta, forms)
        for what, messages, after, bar, play, on, drawn in STEPS:
            if messages is PICK:
                # With two forms the second is already one being made: no pick.
                if len(forms) == 1:
                    forms = pick(one, forms)
                    assert play_on(one, forms[0]) == on, (what, 'PLAY on' if on else 'PLAY off')
                    assert [entry for entry in one.log if entry[0] == 'play'] == [('play', int(on))], (what, one.log)
                    assert one.word(LAUNCHER + LAUNCHER_STATE) == after, what
                    cases += 1
                continue
            one.log.clear()
            for kind, payload in messages:
                one.refreshes = 0
                one.log = [entry for entry in one.log if entry[0] == 'play']
                message(one, kind, payload)
                if not told_once(one, forms):
                    not_once.append((what, kind, [entry for entry in one.log if entry[0] == 'show']))
                cases += 1
            assert shown(one, forms) == bar, (what, 'the bar shown' if bar else 'the bar hidden', one.shown)
            assert one.word(LAUNCHER + LAUNCHER_STATE) == after, (what, one.word(LAUNCHER + LAUNCHER_STATE))
            assert [entry for entry in one.log if entry[0] == 'play'] == play, (what, one.log)
            assert play_on(one, forms[0]) == on, (what, 'PLAY on' if on else 'PLAY off')
            assert texts(one)[-len(drawn):] == drawn, (what, texts(one))
            for at in forms:
                level = value(one, at)
                if after == 4 and messages[-1][0] == 1:
                    done, total = struct.unpack_from('<2Q', messages[-1][1])
                    assert abs(level - done * 0xFFFF // total) <= 1, (what, level)
                elif after in (6, 7):
                    assert level == 0xFFFF, (what, level)
        # Each state the updater says, after a download, in launcher state 4.
        forms = shown_forms
        for said in SAID:
            one = launcher(data, delta, forms)
            message(one, *state(9))
            assert shown(one, forms), 'a download: the bar shown'
            one.log.clear()
            one.refreshes = 0
            message(one, *state(said))
            assert one.word(LAUNCHER + LAUNCHER_STATE) == 4, said
            assert shown(one, forms) == (said in DOWNLOADS), (said, one.shown)
            if not told_once(one, forms):
                not_once.append((said, [entry for entry in one.log if entry[0] == 'show']))
            cases += 1
        # refresh_status alone with the updater downloading: launcher state 4 only.
        for number in (1, 2, 3, 4, 5, 6, 7, 8):
            one = launcher(data, delta, forms)
            one.word(LAUNCHER + LAUNCHER_STATE, number)
            one.word(LAUNCHER + UPDATER_STATE, 9)
            bar = number == 4
            one.log.clear()
            assert one.go(0x16811, C.STOP, esi=LAUNCHER, ebx=0x1111, edi=0x2222), 'the stack as it was'
            assert [one.reg(r) for r in (UC_X86_REG_ESI, UC_X86_REG_EBX, UC_X86_REG_EDI)] == \
                [LAUNCHER, 0x1111, 0x2222]
            assert one.refreshes == 1 and shown(one, forms) == bar, (number, one.shown)
            if not told_once(one, forms):
                not_once.append((number, [entry for entry in one.log if entry[0] == 'show']))
            cases += 1
        # OFFLINE has the line even if the updater was just downloading,
        # and a late LATEST cannot re-enable PLAY while it is stopping.
        one = launcher(data, delta, forms)
        message(one, *state(14))
        message(one, *state(9))
        message(one, *count(1, 67))
        message(one, *progress(100, 1000, 5000))
        one.word(0x4A814 + delta, 1)
        message(one, *state(14))
        assert not play_on(one, forms[0]) and not shown(one, forms)
        assert texts(one)[-3:] == ['Starting offline server...', '', ''], texts(one)
        # Without offline mode's files (message 0D) the press only asks for them.
        one.word(0x4A81C + delta, 1)
        message(one, *state(14))
        assert texts(one)[-3:] == ['Preparing the offline download...', '', ''], texts(one)
        one.word(0x4A81C + delta, 0)
        one.word(0x4A814 + delta, 2)
        for phase, seconds, label, clock in (
                (1, 0, 'Syncing offline rewards...', '0:00'),
                (2, 1, 'Starting offline server...', '0:01'),
                (2, 125, 'Starting offline server...', '2:05'),
                (2, 599, 'Starting offline server...', '9:59')):
            one.log.clear()
            message(one, 12, struct.pack('<BI', phase, seconds))
            assert texts(one) == [label, '', clock] * len(forms), texts(one)
            assert not shown(one, forms)
            cases += 1
        assert not not_once, not_once
    return cases


def main():
    original = Path(sys.argv[1]).read_bytes()
    patched, _ = L.build(original, L.code())
    C.use_game(C.GAME_FOLDERS[0])
    for delta in (0, 0x100000):
        print(f'base+{delta:#x}: {check(bytes(patched), delta)} download bar cases pass')
    print('ALL DOWNLOAD BAR CASES PASSED')


if __name__ == '__main__':
    main()
