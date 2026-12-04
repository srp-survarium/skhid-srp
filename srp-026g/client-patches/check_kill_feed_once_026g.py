#!/usr/bin/env python3
"""Patch 281 (kill_feed_once): one kill feed line a death
(docs/notes/kill-feed-icons.md, "One line a death"); the default build beside
the original.

    python check_kill_feed_once_026g.py <original survarium.exe>

Requires Python `unicorn`. The game's own code makes the kill events and walks
them to the kill feed, on a made-up world core, hud and players, the build's
patch state kept from run to run as a game keeps it:

- a death: generate_killed_event from its new node (0x2DA3AD: the node as
  new_world_event leaves it, +0, +4, +8, +1Ch, +20h and +28h zeroed, the rest
  a recycled node's bytes) through its queueing (0x2D0A60, the core's list in
  time order) to 0x2DA3DF, with patch 67's and patch 143's hooks inside;
- a frame: process_world_events (0x1FB660) as game_world's tick calls it
  (0x1F7FB4: the hud's last time +2D8h as the bound, the core's max ticked
  the frame's time, its horizon 500 ms), through on_world_event (0x23B5F0)
  to on_player_killed (0x237C70): a line is its body reached (0x237C76),
  whose arguments are kept, then its `ret 14h`;
- a late input's rollback: game_world_core's drop of the events after the
  loaded world (0x2D3700), as move's rollback calls it (0x2D2FFE).

Each frame the game loads its newest world (the last 50 ms tick) and steps it
to the frame's time, and drops no event (move 0x2D3565); a death in the last
part of a tick is made again at each frame's time and once by the tick. The
cases:
- one player, a death re-stepped by three frames and its tick (the copies at
  42561, 42575, 42590 and 42600, as in the 2026-12-03 overdose test): the
  original shows four lines, the build one;
- the same with a late input's rollback before they are sealed (many
  players): the copies dropped, one line in both;
- a death the rollback remakes later than the line shown (a rollback deeper
  than the horizon): two lines in the original, one in the build;
- two lives of a place, deaths with no killer (cause 3), team kills, two
  victims in one tick: each its own line, in both;
- every line's arguments the original's; the registers the game keeps the
  original's; the event's +8 the victim's life in the build.
"""
import os
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI,
                               UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EIP)

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])    # a span hook's bytes (patch_026g.RUST_HOOKS)
import patch_026g as base

EVENT_FROM, EVENT_DONE = 0x2DA3AD, 0x2DA3DF    # generate_killed_event after new_world_event, after its queueing
WALK = 0x1FB660                                # game_world::process_world_events
DROP = 0x2D3700                                # game_world_core::drop_world_events_after
LINE, LINE_BODY, LINE_RETURN = 0x237C70, 0x237C76, 0x238224    # on_player_killed, past its sub esp, its ret 14h
SITES = {0x237C70: "kill_feed.line", 0x2DA3CB: "kill_feed.weapon_icon"}
THREAD_SLOT = 0x870118
HEAP, STUBS, STACK = 0x30000000, 0x38000000, 0x39000000
CORE, HUD, PLAYERS, NODES = HEAP, HEAP + 0x20000, HEAP + 0x21000, HEAP + 0x40000
POOL = HEAP + 0x30000
RETURN = STUBS + 0xF00
EVENTS, MAX_TICKED, HORIZON, DISCARD = 0x12740, 0x18FC4, 0x18FB4, 0x18FE0
LAST = 0x2D8                                   # the hud's last line time (game_world+4D4h)
PLACE, WORLD, SPAWNED, DAMAGE_MODEL = 0x114, 0x120, 0x328, 0x2E0
NO_KILLER, NO_CAUSE = 0xFF, 3
KEPT = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP)

failed = 0


def check(ok, what):
    global failed
    failed += not ok
    print(f"  {'ok' if ok else 'FAIL'}  {what}")


class Game:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(HEAP, 0x80000, UC_PROT_ALL)
        for at in (STUBS, STACK):
            emu.mem_map(at, 0x10000, UC_PROT_ALL)
        self.u32(THREAD_SLOT, STUBS + 0x80)
        emu.mem_write(STUBS + 0x80, b"\xB8\x01\x00\x00\x00\xC3")    # GetCurrentThreadId: mov eax,1 / ret
        self.u32(CORE + HORIZON, 500)
        self.u32(CORE + EVENTS + 0x10, POOL)    # the free nodes a drop gives its events back to (+20h, count +24h)
        emu.mem_write(CORE + DISCARD, b"\x00")
        emu.hook_add(UC_HOOK_CODE, self.line, begin=LINE_BODY, end=LINE_BODY)
        self.nodes = 0
        self.lines = []

    def u32(self, at, value=None):
        if value is None:
            return struct.unpack("<I", self.emu.mem_read(at, 4))[0]
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def line(self, emu, *_):
        """on_player_killed's body reached: a line (its five arguments), then
        its return as its `ret 14h` makes it."""
        entry = emu.reg_read(UC_X86_REG_ESP) + 0xE0
        self.lines.append(struct.unpack("<5I", emu.mem_read(entry + 4, 20)))
        emu.reg_write(UC_X86_REG_ESP, entry)
        emu.reg_write(UC_X86_REG_EIP, LINE_RETURN)

    def run(self, start, regs, count=2_000_000):
        emu = self.emu
        hits = []
        hook = emu.hook_add(UC_HOOK_CODE, lambda e, a, *_: (hits.append(a), e.emu_stop()) if a in (RETURN, EVENT_DONE) else None)
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        emu.emu_start(start, 0, count=count)
        emu.hook_del(hook)
        assert hits, f"stopped at {emu.reg_read(UC_X86_REG_EIP):#x}"
        return {reg: emu.reg_read(reg) for reg in KEPT}

    def player(self, place, spawned):
        player = PLAYERS + 0x800 * place
        self.emu.mem_write(player + PLACE, bytes([place]))
        self.u32(player + WORLD, CORE)
        self.u32(player + SPAWNED, spawned)
        self.u32(player + DAMAGE_MODEL, 0)    # patch 67: no pools to read
        return player

    def death(self, victim, spawned, killer, time, icon=31):
        """generate_killed_event's event of a death at `time`: the node, the
        registers the game keeps."""
        node = NODES + 0x40 * self.nodes
        self.nodes += 1
        self.emu.mem_write(node, b"\xCC" * 0x40)    # a recycled node
        for at in (0, 4, 8, 0x1C, 0x20):
            self.u32(node + at, 0)
        self.emu.mem_write(node + 0x28, b"\x00")
        cause = NO_CAUSE if killer in (NO_KILLER, victim) else 0
        sp = STACK + 0x8000
        self.emu.mem_write(sp, bytes(0x60))
        self.u32(sp + 0x44, time)
        self.emu.mem_write(sp + 0x48, bytes([killer]))
        self.emu.mem_write(sp + 0x4C, bytes([icon]))
        kept = self.run(EVENT_FROM, {UC_X86_REG_EAX: node, UC_X86_REG_ESI: self.player(victim, spawned), UC_X86_REG_EBX: cause,
                                     UC_X86_REG_EBP: 0, UC_X86_REG_EDI: 0x0D0D0D0D, UC_X86_REG_ESP: sp})
        return node, kept

    def frame(self, time):
        """game_world's tick at `time` (the core's max ticked) handing the
        world's events to the kill feed: its new lines, the registers kept."""
        self.u32(CORE + MAX_TICKED, time)
        sp = STACK + 0x8000
        self.u32(sp, RETURN)
        self.u32(sp + 4, HUD)
        self.lines = []
        kept = self.run(WALK, {UC_X86_REG_ECX: CORE, UC_X86_REG_EDX: self.u32(HUD + LAST), UC_X86_REG_EBX: 0x0B0B0B0B,
                               UC_X86_REG_ESI: 0x05050505, UC_X86_REG_EDI: 0x0D0D0D0D, UC_X86_REG_EBP: 0x0E0E0E0E,
                               UC_X86_REG_ESP: sp})
        return self.lines, kept

    def rollback(self, loaded):
        """move's rollback to a world at `loaded`: the events after it dropped."""
        sp = STACK + 0x8000
        self.u32(sp, RETURN)
        self.u32(sp + 4, loaded)
        return self.run(DROP, {UC_X86_REG_EDX: CORE, UC_X86_REG_EBP: 0x0E0E0E0E, UC_X86_REG_ESP: sp})


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    built = bytes(built)
    installs = {h[0]: h for h in base.rust_hooks(original)}
    for va, site in SITES.items():
        at = base.file_offset(va)
        check(va in installs and built[at] == 0xE9 and original[at] != 0xE9, f"{site} ({va:#x}): a jump to the build's hook")

    def story(what, steps, stock_lines, ours_lines):
        """Runs the steps (("death", victim, life, killer, time), ("frame",
        time), ("rollback", time)) in a new game of each: the lines each
        showed, as (victim, killer) in order."""
        seen, regs, lives = [], [], []
        for data in (original, built):
            game, shown, kept, life = Game(data), [], [], []
            for step in steps:
                if step[0] == "death":
                    node, k = game.death(*step[1:])
                    life.append(game.u32(node + 8))
                elif step[0] == "frame":
                    lines, k = game.frame(step[1])
                    shown += lines
                else:
                    k = game.rollback(step[1])
                kept.append(k)
            seen.append(shown)
            regs.append(kept)
            lives.append(life)
        stock, ours = ([(line[1], line[2] & 0xFF) for line in lines] for lines in seen)
        check(stock == stock_lines and ours == ours_lines,
              f"{what}: the original shows {stock}, the build {ours} (expected {stock_lines} and {ours_lines})")
        check(all(line in seen[0] for line in seen[1]), f"{what}: each line of the build's as the original's")
        check(regs[0] == regs[1], f"{what}: the registers the game keeps are the original's")
        deaths = [s for s in steps if s[0] == "death"]
        check(lives[0] == [0] * len(deaths) and lives[1] == [s[2] for s in deaths],
              f"{what}: the event's +8 the victim's life in the build ({lives[1]}), 0 in the original")

    def frames(start, end, step=50):
        return [("frame", t) for t in range(start, end + 1, step)]

    # one player's overdose (no killer): three frames re-step the tick after 42550, then the tick
    copies = [("death", 0, 400, NO_KILLER, 42561), ("frame", 42561), ("death", 0, 400, NO_KILLER, 42575), ("frame", 42575),
              ("death", 0, 400, NO_KILLER, 42590), ("frame", 42590), ("death", 0, 400, NO_KILLER, 42600), ("frame", 42612)]
    story("a death re-stepped by three frames and its tick", copies + frames(42650, 43200),
          [(0, NO_KILLER)] * 4, [(0, NO_KILLER)])
    story("the same, a late input's rollback to 42550 at 42640, the tick making it again",
          copies + [("rollback", 42550), ("death", 0, 400, NO_KILLER, 42600), ("frame", 42640)] + frames(42700, 43200),
          [(0, NO_KILLER)], [(0, NO_KILLER)])
    story("a death shown, a deeper rollback making it again later",
          [("death", 4, 400, 2, 42600)] + frames(42600, 43150) + [("rollback", 42550), ("death", 4, 400, 2, 42650)]
          + frames(43200, 43400), [(4, 2), (4, 2)], [(4, 2)])
    story("two lives of a place",
          [("death", 4, 400, 2, 42600)] + frames(42600, 43200) + [("death", 4, 47600, 2, 60000)] + frames(60000, 60600),
          [(4, 2), (4, 2)], [(4, 2), (4, 2)])
    story("a suicide, a team kill, two victims in one tick, each re-stepped",
          [("death", 3, 400, 3, 30010), ("frame", 30010), ("death", 3, 400, 3, 30050), ("frame", 30060),
           ("death", 6, 900, 7, 30120), ("death", 9, 1200, NO_KILLER, 30120), ("frame", 30120),
           ("death", 6, 900, 7, 30150), ("death", 9, 1200, NO_KILLER, 30150)] + frames(30150, 30700),
          [(3, 3), (3, 3), (6, 7), (9, NO_KILLER), (6, 7), (9, NO_KILLER)], [(3, 3), (6, 7), (9, NO_KILLER)])

    print(f"{failed} failed" if failed else "all ok")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
