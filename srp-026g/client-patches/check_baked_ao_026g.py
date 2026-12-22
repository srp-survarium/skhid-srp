#!/usr/bin/env python3
"""Patch 446 (the Rust patch baked_ao, rust/patches/src/baked_ao.rs): the console command
`srp_baked_ao_status` (docs/notes/baked-ao.md).

    python check_baked_ao_026g.py <original survarium.exe>

Requires Python `unicorn`. check_console_where_026g.py's harness and stubs (the exe's sections and the arena
loaded as they are, the original beside the build; the log's write and srp_patches.log's bytes kept). The game's
own code runs the rest: on_configs_loaded's start and the console's execute. Checked:

- on_configs_loaded's start: `srp_baked_ao_status` registered once in the console's list, a cc_delegate whose
  vtable is our copy of cc_delegate's (RTTI and every slot the game's but execute, ours in the arena); the
  original has no such command;
- the line with no map loaded and the option at its default: "baked occlusion: on; no map loaded; no surface
  asked for; no movers' shapes asked for", to the game's log and to srp_patches.log; the original logs "unknown command [%s]".

Says nothing about a map's files, the render device or the stage's draw: those need a game (the headless loads
of docs/notes/baked-ao.md).
"""
import sys

import patch_026g as base
import check_console_where_026g as where
import check_language_026g as language
from check_console_where_026g import check

NAME = "srp_baked_ao_status"
LINE = b"baked occlusion: on; no map loaded; no surface asked for; no movers' shapes asked for"


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    built, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                          open(base.late_join_bin(), "rb").read())
    old, new = where.Run(original), where.Run(bytes(built))
    old.start()
    new.start()
    ours = new.commands().get(NAME)
    check(NAME not in old.commands() and ours is not None,
          f"configs.start: `{NAME}` in the console's list; the original has none")
    vtable = new.read(ours)
    slots = [new.read(vtable - 4 + 4 * i) for i in range(where.VTABLE_SLOTS + 1)]
    stock = [new.read(where.CC_DELEGATE_VTABLE - 4 + 4 * i) for i in range(where.VTABLE_SLOTS + 1)]
    arena = base.ARENA_VA if hasattr(base, "ARENA_VA") else 0xA42D000
    check(slots[:2] + slots[3:] == stock[:2] + stock[3:] and slots[2] != stock[2] and slots[2] >= arena
          and vtable != where.CC_DELEGATE_VTABLE,
          "its vtable: cc_delegate's RTTI and slots, execute (+4) ours in the arena")
    head = new.read(language.LIST_HEAD)
    new.start()
    check(new.read(language.LIST_HEAD) == head, "configs.start again: registered once")

    writes, logged = new.execute(NAME)
    check(len(writes) == 1 and writes[0]["argument"] == LINE and writes[0]["format"] == b"%s"
          and writes[0]["channel"] == b"game:" and logged == new.patches_log(LINE),
          f"{NAME} through console_commands::execute, no map loaded: {LINE.decode()!r} to the game's log and "
          "to srp_patches.log")
    writes, _ = old.execute(NAME)
    check(len(writes) == 1 and writes[0]["format"] == b"unknown command [%s]", f"the original: unknown command [{NAME}]")


if __name__ == "__main__":
    main()
