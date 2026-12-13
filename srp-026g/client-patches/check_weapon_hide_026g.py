#!/usr/bin/env python3
"""Run weapon::on_hide of the original and of the build (patch 309, the Rust
patch weapon_hide, rust/patches/src/weapon_hide.rs; client_patch.md section
3.60) on check_weapon_show_026g.py's made-up weapons, with Unicorn (2.1.4).

    python check_weapon_hide_026g.py <original survarium.exe>

The game's own code runs, as in that check: on_show of an idle weapon, a
draw (which aims it when its scope view +181Eh is on), then weapon::on_hide (0x243FA0, ECX the
weapon, its was_visible argument on the stack, `ret 4`) to its return; the
scene renderer's add_model, remove_model and set_model_visible are that
check's stubs, which keep each model's in-scene byte and write down a model
added while in the scene or removed while out of it (the renderer's
assertion). The log's imports and GetCurrentThreadId are stubs here; the
bytes of WriteFile are kept.

A weapon with no optic, one that keeps the gun when aimed (a red dot,
hide_weapon_on_aim +11Ch 0) and one that hides it (1) is shown and drawn
idle or aimed in first person, then hidden as it is (first person), or
after the network client let its local player go (+4: out of first person,
as at a match's end), with was_visible 1 and 0:

- the original leaves in the scene: aimed, first person, a red dot: the
  body; aimed, out of first person: the aimed sight (and the body under a
  red dot), with a remove of the idle sight that is not in;
- the build leaves nothing in the scene in any case with was_visible 1,
  +181Dh 0, the hands shown again where the aim hid them, no model added or
  removed twice, and one line in the log for each of those hides;
- +181Eh after the hide is the original's in every case;
- a weapon not aimed, a full-screen scope aimed in first person (which the
  original hides right) and was_visible 0 (nothing done): the renderer's
  calls are the original's, nothing logged;
- the stack and EBX ESI EDI EBP are as the original leaves them.
"""
import sys

from unicorn.x86_const import UC_X86_REG_ECX, UC_X86_REG_ESP

import check_weapon_show_026g as show
import patch_026g as base

ON_HIDE = 0x243FA0
THREAD_ID, PROCESS_ID, CREATE_FILE, WRITE_FILE, CLOSE_HANDLE = 0x870118, 0x8701B8, 0x870048, 0x870108, 0x870040
COUNTER, FREQUENCY = 0x870158, 0x870150           # the crash breadcrumbs' clock, should a hook record one
STUBS = 0x410B0000


class Weapon(show.Weapon):
    def __init__(self, data, first_person, hide, aim):
        super().__init__(data, first_person, hide, aim)
        emu = self.emu
        emu.mem_map(STUBS, 0x1000)
        self.logged = b""
        returns = {THREAD_ID: ("b801000000 c3", 0), PROCESS_ID: ("b82a000000 c3", 0x10),
                   CREATE_FILE: ("b844000000 c21c00", 0x20), WRITE_FILE: ("b801000000 c21400", 0x30),
                   CLOSE_HANDLE: ("b801000000 c20400", 0x40)}
        for slot, (code, at) in returns.items():
            self.word(slot, STUBS + at)
            emu.mem_write(STUBS + at, bytes.fromhex(code))
        for n, slot in enumerate((COUNTER, FREQUENCY)):
            self.word(slot, STUBS + 0x60 + 0x20 * n)
            emu.mem_write(STUBS + 0x60 + 0x20 * n,
                          bytes.fromhex("8b442404 c70001000000 c7400400000000 b801000000 c20400"))
        emu.hook_add(show.UC_HOOK_CODE, self.written, begin=STUBS + 0x30, end=STUBS + 0x30)

    def written(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)               # WriteFile(handle, bytes, count, written, overlapped)
        self.logged += bytes(emu.mem_read(self.read(sp + 8), self.read(sp + 12)))

    def let_go(self):
        """The network client's local player gone (network_client::unload 0x27B4D3)."""
        self.word(show.NET + 4, 0)

    def hide(self, was_visible):
        sp = show.STACK - 8
        self.word(sp, show.RETURN)
        self.word(sp + 4, was_visible)
        self.start(ON_HIDE, show.RETURN, sp, {UC_X86_REG_ECX: show.WEAPON})
        assert self.emu.reg_read(UC_X86_REG_ESP) == sp + 8, "on_hide pops its argument (ret 4)"
        assert all(self.emu.reg_read(reg) == value for reg, value in show.KEPT.items()), "on_hide keeps ebx esi edi ebp"
        scene, aimed, calls = self.step()
        return scene, aimed, self.byte(show.WEAPON + show.AIM), calls, self.logged


# (the optic's +11Ch or None, the scope view when drawn, hidden out of first person, was_visible)
CASES = [(hide, aim, gone, visible) for hide in (None, 0, 1) for aim in (0, 1) for gone in (False, True)
         for visible in (1, 0)]


def run(data):
    out = {}
    for case in CASES:
        hide, aim, gone, visible = case
        weapon = Weapon(data, True, hide, 0)
        weapon.show()
        if aim:                                          # the tick's write at the aim's progress (0x244B26)
            weapon.emu.mem_write(show.WEAPON + show.AIM, b"\x01")
        before = weapon.draw()
        if gone:
            weapon.let_go()
        out[case] = (before, weapon.hide(visible))
    return out


def label(case):
    hide, aim, gone, visible = case
    optic = "no optic" if hide is None else f"+11Ch {hide}"
    return f"{optic}, {'aimed' if aim else 'idle'}, {'out of' if gone else 'in'} first person, was_visible {visible}"


def main():
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    late_join = open(base.late_join_bin(), "rb").read()
    patched, _ = base.build(original, "section", code, None, late_join)
    stock, built = run(original), run(patched)

    # what the original leaves of a weapon hidden while aimed; None: nothing, the build leaves it to the original
    left = {(0, False): {"body"}, (1, False): None, (0, True): {"aim", "body"}, (1, True): {"aim"}}
    for case in CASES:
        hide, aim, gone, visible = case
        (s_before, (s_scene, s_aimed, s_view, s_calls, s_logged)) = stock[case]
        (b_before, (b_scene, b_aimed, b_view, b_calls, b_logged)) = built[case]
        assert s_before[:2] == b_before[:2], f"{label(case)}: drawn as the original before the hide"
        in_scene, aimed_state = b_before[0], b_before[1]
        assert aimed_state == (1 if aim and hide is not None else 0), f"{label(case)}: the draw aims ({b_before})"
        assert s_view == b_view, f"{label(case)}: +181Eh after the hide is the original's ({s_view} / {b_view})"
        if not visible:
            assert s_calls == b_calls == () and s_scene == b_scene == in_scene and b_logged == b"", \
                f"{label(case)}: nothing done ({stock[case]} / {built[case]})"
            continue
        assert b_scene == set() and b_aimed == 0, f"{label(case)}: the build leaves nothing in the scene ({built[case]})"
        assert all(not c[0].endswith("again") for c in b_calls), \
            f"{label(case)}: no model added or removed twice ({b_calls})"
        if not aimed_state or left[hide, gone] is None:
            assert (s_scene, s_aimed, s_calls) == (b_scene, b_aimed, b_calls) and b_logged == b"", \
                f"{label(case)}: hidden as the original ({stock[case]} / {built[case]})"
            continue
        assert s_scene == left[hide, gone], f"{label(case)}: the original leaves {left[hide, gone]} ({stock[case]})"
        assert (("remove again", "idle") in s_calls) == gone, \
            f"{label(case)}: the original asks the idle sight out only out of first person ({s_calls})"
        hands = [c for c in b_calls if c[0] == "visible"]
        assert hands == ([("visible", "hands", 1, 3)] if hide else []), \
            f"{label(case)}: the hands the aim hid are shown again ({b_calls})"
        assert b_logged.count(b"\n") == 1 and b"weapon_hide: a weapon hidden while aimed" in b_logged, \
            f"{label(case)}: one line in the log ({b_logged})"

    print("patch 309: weapon::on_hide of a weapon whose aimed state is in the scene: the original leaves the body of "
          "a red-dot gun (first person), or the aimed sight and under a red dot the body with a remove of the idle "
          "sight that is not in (out of first person, as once the network client let its player go); the build "
          "leaves nothing in the scene, +181Dh 0, the hands shown again for hide_weapon_on_aim, no model added or "
          "removed twice, one log line; +181Eh as the original; an idle weapon, a full-screen scope aimed in first "
          "person and was_visible 0 as the original, nothing logged; the stack and the kept registers as the original leaves them")


if __name__ == "__main__":
    main()
