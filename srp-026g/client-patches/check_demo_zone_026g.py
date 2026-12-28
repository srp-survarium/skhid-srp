#!/usr/bin/env python3
"""Patch 900, the zone of the anomaly demos (docs/notes/anomaly-demos.md; the Rust patch demo_zone).

    python check_demo_zone_026g.py <original survarium.exe>

Requires Python `unicorn`. check_console_where_026g.py's harness and stubs (the exe's sections and the arena loaded as
they are, the original beside the build; the log's write and srp_patches.log's bytes kept). The game's own code runs
the rest: on_configs_loaded's start, the console's execute, render_flash_ui's first instructions. Checked:

- on_configs_loaded's start: `srp_demo` and `srp_demo_zone`, and both in capitals, registered once in the console's
  list, each a cc_delegate whose vtable is our copy of cc_delegate's (RTTI and every slot the game's but execute, ours
  in the arena); the original has none of them;
- each line's answer, in any case, to the game's log and to srp_patches.log: `srp_demo` alone lists every demo and says
  what is on, `srp_demo next` goes through them all, `srp_demo_zone` takes the same words; a line that is no request
  gives the list and changes nothing;
- the gate of the frame's handlers and mt_draw's: shut from the start (they are passed over while no demo is on), open from
  the line that puts a zone or picks a demo, open after `srp_demo off` until a frame's end has let go, then shut.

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
LIST = (
    b"srp_demo crumble: your view crumbles when you turn, and settles when you hold still",
    b"srp_demo dark: a dark spot that eats the light around it",
    b"srp_demo bent: space bends towards the middle",
    b"srp_demo deep: what is in front of you gets two or three times as long",
    b"srp_demo late [ghost]: people are seen where they were a moment ago; ghost marks where they are",
    b"srp_demo fog: glowing fog that pours down a stair (Vector Laboratory only)",
    b"srp_demo field [open|shut]: a field that spreads through rooms and doors (Vector Laboratory only)",
    b"srp_demo orbit: three moving lights eat different colours and leave a pale wake",
    b"srp_demo chladni: dust collects where the room stops vibrating",
    b"srp_demo wick: wet luminous fronts split and die against the room's edges",
    b"srp_demo strain: pressure brings out coloured fringes in glass and wood",
    b"srp_demo etch: branching charge runs along the walls and scorches them",
    b"srp_demo pollen: a photographic stain passes from one surface to another",
    b"srp_demo dew: dew climbs the walls and scatters light by drop size",
    b"srp_demo grain: microscopic cuts split the light along the grain",
    b"srp_demo rill: ink streams along the lines in each surface",
    b"srp_demo show: where the zone is, with a line each metre",
    b"srp_demo bent-away: bent the other way round (next leaves it out)",
    b"srp_demo next: the one after this. srp_demo off. A number after a name is its strength, 0.05 to 10",
    b"srp_demo here 8: the zone is here for the next ones too, 8 m each way (0.5 to 200). srp_demo at x y z 8: there",
)
NONE = b"demo: not one of these, nothing is changed"
STEP_BACK, ROUND, WALK = b"step back and look at it", b"look at it, and walk round it", b"walk through it"
CORRIDOR = b"best down a corridor: look, then walk in"
FOG = b"; only in Vector Laboratory, the stair from the boiler hall down to the cellar"
FIELD = b"; only in Vector Laboratory, the room with the two pressure chambers"


def on(demo, strength, zone, how):
    return b"demo: %s, strength %s; zone: %s; %s" % (demo, strength, zone, how)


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

    def says(line, answer, is_open, listed=()):
        writes, logged = new.execute(line)
        lines = (*listed, answer)
        check([write["argument"] for write in writes] == list(lines) and logged == b"".join(map(new.patches_log, lines))
              and new.read(gate, 1) == bytes([is_open]),
              f"{line!r}: {'the list, then ' if listed else ''}{answer.decode()!r}, the gate {'open' if is_open else 'shut'}")

    def frame_ends():
        sp = hide.STACK + 0x8000
        for i, value in enumerate((hide.SENTINEL, 0, 0)):
            new.word(sp + 4 * i, value)
        new.run(FLASH_UI, (FLASH_UI_ON,), sp, dict(hide.GAME))
        check(new.stopped == FLASH_UI_ON, "render_flash_ui's start runs on")

    check(new.read(gate, 1) == b"\0", "no demo from the start: the frame's handlers and mt_draw's are passed over")
    says("srp_demo", b"demo: off", False, LIST)
    says("srp_demo off", b"demo: off", False)
    says("srp_demo nothing", NONE, False, LIST)
    says("srp_demo_zone 8", NONE, False, LIST)
    here = b"8.0 m around where you are"
    says("srp_demo next", on(b"crumble", b"1.00", here, b"turn round in it"), True)
    says("SRP_DEMO NEXT", on(b"dark", b"1.00", here, STEP_BACK), True)
    says("srp_demo next", on(b"bent", b"1.00", b"8.0 m, its middle 4.8 m in front of you", ROUND), True)
    says("srp_demo next", on(b"deep", b"1.00", b"8.0 m, its middle 8.0 m in front of you", CORRIDOR), True)
    says("srp_demo next", on(b"late", b"1.00", here, b"watch people run in it"), True)
    says("srp_demo next", b"demo: fog, strength 1.00" + FOG, True)
    says("srp_demo next", b"demo: field open, strength 1.00" + FIELD, True)
    ahead = b"8.0 m, its middle 6.0 m in front of you"
    says("srp_demo next", on(b"orbit", b"1.00", ahead, b"watch the floor by a low wall"), True)
    says("srp_demo next", on(b"chladni", b"1.00", ahead, b"watch the floor, then try chladni 2"), True)
    says("srp_demo next", on(b"wick", b"1.00", ahead, b"look down a broken wall to the floor"), True)
    says("srp_demo next", on(b"strain", b"1.00", ahead, b"try window frames, bark and broken glass"), True)
    says("srp_demo next", on(b"etch", b"1.00", ahead, b"watch how a path forks around obstacles"), True)
    says("srp_demo next", on(b"pollen", b"1.00", ahead, b"put the centre between greenery and a wall"), True)
    says("srp_demo next", on(b"dew", b"1.00", ahead, b"look across the grass and move a little to the side"), True)
    says("srp_demo next", on(b"grain", b"1.00", ahead, b"look at bark, boards or a scratched metal frame"), True)
    says("srp_demo next", on(b"rill", b"1.00", ahead, b"follow a knot in the timber or a fold in a coat"), True)
    says("srp_demo next", on(b"show", b"1.00", here, WALK), True)
    says("srp_demo next", on(b"crumble", b"1.00", here, b"turn round in it"), True)
    says("srp_demo OFF", b"demo: off", True)
    frame_ends()
    says("srp_demo", b"demo: off", False, LIST)
    here = b"5.0 m around where you are"
    says("srp_demo here 5", b"demo: none picked yet (srp_demo next); zone: " + here, True)
    says("SRP_DEMO DARK 0.5", on(b"dark", b"0.50", here, STEP_BACK), True)
    says("srp_demo Bent-Away", on(b"bent-away", b"1.00", b"5.0 m, its middle 3.0 m in front of you", ROUND), True)
    says("SRP_DEMO LATE GHOST 2", on(b"late ghost", b"2.00", here, b"watch people run in it"), True)
    says("srp_demo fog 3", b"demo: fog, strength 3.00" + FOG, True)
    says("SRP_DEMO FIELD SHUT 0.5", b"demo: field shut, strength 0.50" + FIELD, True)
    says("srp_demo field shut open", NONE, True, LIST)
    says("srp_demo Crumble 2", on(b"crumble", b"2.00", here, b"turn round in it"), True)
    says("srp_demo crumble 100", NONE, True, LIST)
    there = b"4.0 m around 1.00 -2.50 3.00"
    says("SRP_DEMO_ZONE AT 1 -2.5 3 4", on(b"crumble", b"2.00", there, b"turn round in it"), True)
    says("srp_demo", on(b"crumble", b"2.00", there, b"turn round in it"), True, LIST)
    says("SRP_DEMO ORBIT 1.5", on(b"orbit", b"1.50", there, b"watch the floor by a low wall"), True)
    says("srp_demo etch ghost", NONE, True, LIST)
    says("srp_demo_zone off", b"demo: off", True)
    frame_ends()
    says("srp_demo", b"demo: off", False, LIST)


if __name__ == "__main__":
    main()
