#!/usr/bin/env python3
"""Patch 579 (statistics_start): the statistics' word of the players in the
match, m_active_in_match_players_mask (+31C4h, the last word of their tail in
a world), is 0 at a match's start (docs/notes/snapshot_rules.md section 3.3).

    python check_statistics_start_026g.py <original survarium.exe>

Requires Python `unicorn`. Runs the game's own code on made-up objects, in the
original exe and in the build, the same calls in both:
- the statistics' constructor (0x2F4B40), then the handler's start_match
  (0x26D8D0), whole, over a word left by an earlier match or by the memory:
  the original keeps it, the build writes 0; every register and every other
  byte of the game's objects are the original's;
- the statistics' serialize (0x2F5AC0): the world's bytes are the original's
  but for that word;
- the Team Deathmatch rule's on_player_entered_match (0x316590): the word is
  the rule's own mask in both;
- the statistics' deserialize (0x2F5BE0) of a world with another word: both
  take the world's, and write it again (a late joiner, a resync, a rollback);
- the reset between matches (0x2F4C20) and the next start_match: the original
  begins the next match with the last one's word, the build with 0.
"""
import struct
import sys

from unicorn.x86_const import UC_X86_REG_ECX, UC_X86_REG_EDI

import patch_026g as base
import check_weapon_stats_026g as stats

START_MATCH = 0x26D8D0                   # thiscall (ecx the handler; the core, the options); ret 8
ENTERED = 0x316590                       # thiscall (ecx the tdm rule; the place, the time); ret 8
ACTIVE = stats.SHARED + 0x31C4           # m_active_in_match_players_mask
WINNER = stats.SHARED + 0x31DC           # m_winner_team: 3 from start_match
ROSTER = stats.OPTIONS + 0x577B5         # the options' places, which start_match counts
RULE = stats.DATA + 0x180000             # a tdm rule: +120h, +124h its masks, +128h the core
LEFT = (0x6565, 0xFFFFFFFF, 0x00000001, 0)   # by an earlier match, by the memory
LOADED = 0x000A5A5A                      # a running match's word, in a world


def word(run, at):
    return struct.unpack("<I", run.read(at, 4))[0]


def start(run):
    return run.call(START_MATCH, {UC_X86_REG_ECX: stats.HANDLER}, (stats.CORE, stats.OPTIONS))


def play(run, left):
    """A game's first match, the same in either exe: after each call the
    registers and the game's bytes, and the word; then its worlds."""
    run.emu.mem_write(ROSTER, bytes([stats.COUNT]))
    run.emu.mem_write(RULE + 0x120, bytes(8))
    run.word(RULE + 0x128, stats.CORE)
    run.emu.mem_write(stats.READER, bytes(0x100))         # the last load's reader and bytes
    run.emu.mem_write(stats.STREAM, bytes(0x10000))
    steps, words = [], []

    def step(result):
        steps.append(result)
        words.append(word(run, ACTIVE))

    run.word(ACTIVE, left)
    step(run.call(stats.CONSTRUCT, {UC_X86_REG_EDI: stats.SHARED}))
    step(start(run))
    assert word(run, WINNER) == 3 and word(run, stats.CORE + 0x18FA8) == stats.HANDLER
    worlds = [run.serialize()]
    step(run.call(ENTERED, {UC_X86_REG_ECX: RULE}, (3, 5000)))
    worlds.append(run.serialize())
    return steps, words, worlds



def main():
    original = open(sys.argv[1], "rb").read()
    patched, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                            open(base.late_join_bin(), "rb").read())
    stock, build = stats.Run(original), stats.Run(patched)
    for left in LEFT:
        (before, was, native), (after, now, worlds) = play(stock, left), play(build, left)
        at = len(native[0]) - 4                  # the original's world ends with the tail's word
        offset = ACTIVE - stats.DATA
        for index, ((stock_regs, stock_data), (regs, data)) in enumerate(zip(before, after)):
            assert regs == stock_regs, (hex(left), index, regs, stock_regs)
            differ = [i for i in range(stats.SIZE) if data[i] != stock_data[i]]
            assert all(offset <= i < offset + 4 for i in differ), (hex(left), index, [hex(i) for i in differ[:8]])
        # the constructor leaves the word; start_match: the original too, the build 0; the rule: its own mask
        assert was == [left, left, 8], (hex(left), [hex(w) for w in was])
        assert now == [left, 0, 8], (hex(left), [hex(w) for w in now])
        for native_world, world, mask in zip(native, worlds, (0, 8)):
            assert world[:at] == native_world[:at] and len(world) >= len(native_world)
            assert native_world[at:] == struct.pack("<I", left if mask == 0 else mask)
            assert world[at:at + 4] == struct.pack("<I", mask)

        # a world of a running match, loaded: its word, in both, and written again
        for run, first in ((stock, native[0]), (build, worlds[0])):
            loaded = first[:at] + struct.pack("<I", LOADED) + first[at + 4:]
            assert run.deserialize(loaded) == len(loaded)
            assert word(run, ACTIVE) == LOADED
            assert run.serialize() == loaded

        # the next match of the same game: the reset, then start_match
        for run, want in ((stock, LOADED), (build, 0)):
            run.call(stats.RESET, {UC_X86_REG_EDI: stats.SHARED})
            assert word(run, ACTIVE) == LOADED       # the reset does not write it
            start(run)
            assert word(run, ACTIVE) == want, (hex(left), hex(word(run, ACTIVE)))
            assert run.serialize()[at:at + 4] == struct.pack("<I", want)
    print("patch 579: start_match over a word left by an earlier match or the memory (%s): the original keeps it "
          "in the match's worlds, the build starts at 0; every register and every other byte the original's; "
          "the tdm rule's entry writes its mask in both; a loaded world's word is kept and written again by "
          "both; the next match after the reset begins with the last one's in the original, with 0 in the build"
          % ", ".join("%X" % left for left in LEFT))


if __name__ == "__main__":
    main()
