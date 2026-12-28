#!/usr/bin/env python3
"""Patch 900, the zone of the anomaly demos (docs/notes/anomaly-demos.md; the Rust patch demo_zone).

    python check_demo_zone_026g.py <original survarium.exe>

Requires Python `unicorn`. check_console_where_026g.py's harness and stubs (the exe's sections and the arena loaded as
they are, the original beside the build; the log's write and srp_patches.log's bytes kept). The game's own code runs
the rest: on_configs_loaded's start, the console's execute, render_flash_ui's first instructions. Checked:

- on_configs_loaded's start: `srp_demo` and `srp_demo_zone`, and both in capitals, registered once in the console's
  list, each a cc_delegate whose vtable is our copy of cc_delegate's (RTTI and every slot the game's but execute, ours
  in the arena); the original has none of them;
- each line's answer, in any case, to the game's log and to srp_patches.log; a line that is no request changes nothing;
- the gate of the two frame handlers: shut from the start (they are passed over while no demo is on), open from the
  line that puts a zone or picks a demo, open after `srp_demo off` until a frame's end has let go, then shut.

Says nothing about the render device: the draws need a game (the captures of docs/notes/anomaly-demos.md).
"""
import sys

import patch_026g as base
import check_console_where_026g as where
import check_hide_ui_026g as hide
import check_language_026g as language
from check_console_where_026g import check

NAMES = ("srp_demo", "srp_demo_zone", "SRP_DEMO", "SRP_DEMO_ZONE")
FLASH_UI, FLASH_UI_ON = 0x13CED0, 0x13CED6
DEMOS = b"show|bent|bent-away|deep"
HELP = b"srp_demo " + DEMOS + b" [strength] or srp_demo off; a strength is 0.05 to 10"
ZONE_HELP = (b"srp_demo_zone here [radius], srp_demo_zone at x y z [radius] or srp_demo off; a radius is 0.5 to 200 m")
HERE = b" m around where you are"


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    built, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                          open(base.late_join_bin(), "rb").read())
    old, new = where.Run(original), where.Run(bytes(built))
    old.start()
    new.start()
    ours = [new.commands().get(name) for name in NAMES]
    check(None not in ours and not set(NAMES) & set(old.commands()),
          f"configs.start: {', '.join(NAMES)} in the console's list; the original has none")
    stock = [new.read(where.CC_DELEGATE_VTABLE - 4 + 4 * i) for i in range(where.VTABLE_SLOTS + 1)]
    for name, command in zip(NAMES, ours):
        vtable = new.read(command)
        slots = [new.read(vtable - 4 + 4 * i) for i in range(where.VTABLE_SLOTS + 1)]
        check(slots[:2] + slots[3:] == stock[:2] + stock[3:] and slots[2] != stock[2] and slots[2] >= base.ARENA_VA,
              f"{name}: cc_delegate's RTTI and slots, execute (+4) ours in the arena")
    head = new.read(language.LIST_HEAD)
    new.start()
    check(new.read(language.LIST_HEAD) == head, "configs.start again: registered once")

    gate = base.arena().symbols["demo_zone_gate_State"]

    def says(line, answer, is_open):
        writes, logged = new.execute(line)
        check(len(writes) == 1 and writes[0]["argument"] == answer and logged == new.patches_log(answer)
              and new.read(gate, 1) == bytes([is_open]), f"{line!r}: {answer.decode()!r}, the gate {'open' if is_open else 'shut'}")

    def frame_ends():
        sp = hide.STACK + 0x8000
        for i, value in enumerate((hide.SENTINEL, 0, 0)):
            new.word(sp + 4 * i, value)
        new.run(FLASH_UI, (FLASH_UI_ON,), sp, dict(hide.GAME))
        check(new.stopped == FLASH_UI_ON, "render_flash_ui's start runs on")

    check(new.read(gate, 1) == b"\0", "no demo from the start: the frame's two handlers are passed over")
    says("srp_demo", b"demo: off", False)
    says("srp_demo off", b"demo: off", False)
    says("srp_demo nothing", HELP, False)
    says("srp_demo_zone 8", ZONE_HELP, False)
    says("srp_demo_zone here 12", b"demo: none picked yet (srp_demo " + DEMOS + b"); zone: 12.0" + HERE, True)
    says("srp_demo show 0.5", b"demo: show, strength 0.50; zone: 12.0" + HERE, True)
    says("SRP_DEMO SHOW", b"demo: show, strength 1.00; zone: 12.0" + HERE, True)
    says("srp_demo bent", b"demo: bent, strength 1.00; zone: 12.0" + HERE, True)
    says("srp_demo Bent-Away 0.5", b"demo: bent-away, strength 0.50; zone: 12.0" + HERE, True)
    says("srp_demo deep 2", b"demo: deep, strength 2.00; zone: 12.0" + HERE, True)
    says("srp_demo show", b"demo: show, strength 1.00; zone: 12.0" + HERE, True)
    says("srp_demo show 100", HELP, True)
    says("SRP_DEMO_ZONE AT 1 -2.5 3 4", b"demo: show, strength 1.00; zone: 4.0 m around 1.00 -2.50 3.00", True)
    says("srp_demo", b"demo: show, strength 1.00; zone: 4.0 m around 1.00 -2.50 3.00", True)
    says("srp_demo OFF", b"demo: off", True)
    frame_ends()
    says("srp_demo", b"demo: off", False)


if __name__ == "__main__":
    main()
