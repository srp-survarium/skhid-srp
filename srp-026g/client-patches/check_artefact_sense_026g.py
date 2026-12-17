#!/usr/bin/env python3
"""Exercise patch 111's four birth hooks, resource callback and frame in Unicorn.

The inventory, network client and game world are fixtures. The game supplies
the skill lookup and the hook code. Capture play_sound's emitter and position
at entry, before the game hands the sound to the mixer.
"""
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_ESP

from check_artefact_hunt_026g import AFTER_MOVE_ON, ARENA, CORE, Run, base, research


def main(exe):
    built, _ = base.build(Path(exe).read_bytes(), "section", Path(base.default_bin("section")).read_bytes(),
                          None, Path(base.late_join_bin()).read_bytes())
    run = Run(bytes(built))
    players, _ = research.world(run)
    for participant in players:
        run.word(participant + 0xD0, 2)  # the world owns its players outside the temporary lookup
    game, client = run.allocate(0x6000), run.allocate(0x200000)
    world, player = game + 0x18, players[0]
    run.word(0x1F1D9C4, run.allocate(0x100))
    run.word(world + 0x9C, game)
    renderer = run.allocate(0x200100)
    run.word(game + 0x5360, renderer)
    run.word(renderer + 0x200064, run.allocate(0x100))
    run.word(world + 0x4D4C, CORE - 0x1F8)
    run.word(game + 0x53AC, client)
    run.word(client, 0x9FFB14)
    run.word(client + 0x14, game)
    run.word(client + 0x1F1C48, run.allocate(0x60000))
    run.word(client + 4, player)
    run.word(player + 0x120, CORE)
    run.word(CORE + 0x18FC4, 500)
    ranks = run.read(player + 0x6B8) + 0xF4 + 0xA0
    run.emu.mem_write(ranks, struct.pack("<f", 65536.0))
    callback = run.allocate(0x1000) + 0xF20
    run.word(callback + 0xC, world)
    emitter = run.allocate(0x100)
    sounds = []

    def play(emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        sounds.append((emu.reg_read(UC_X86_REG_ECX), run.read(run.read(sp + 4)),
                       struct.unpack("<3f", emu.mem_read(run.read(sp + 8), 12))))
        run.ret(0, 8)

    run.emu.hook_add(UC_HOOK_CODE, play, begin=0x25B940, end=0x25B940)

    def frame():
        assert run.span(0x1F7C3C, AFTER_MOVE_ON, {UC_X86_REG_EBX: world}, [0] * 8)[0] == AFTER_MOVE_ON

    def birth(site, point):
        position = struct.unpack("<3I", struct.pack("<3f", *point))
        assert run.span(site, site + 6, {UC_X86_REG_EBX: callback}, [0] * 36 + list(position)) == (site + 6, 0)

    frame()
    request = [("artefacts/artefact_appear_sense", 257)]
    assert run.queries.count(request) == 1, run.queries
    spring, lifebone, onyx, rattle = 0x25EE52, 0x25F3A2, 0x25F8E2, 0x25FE22
    point = (55., 1., -2.)
    birth(spring, point)
    assert not sounds
    result = run.allocate(0x410)
    run.word(result + 0x38, 1)
    run.word(result + 0x12C, emitter)
    run.call(ARENA.symbols["artefact_sense_on_loaded"], args=(result, 4))
    assert run.read(emitter + 0xD0) == 1
    run.word(CORE + 0x18FC4, 550)
    frame()
    frame()
    assert sounds == [(world, emitter, point)], sounds
    print("ok: a birth during the asynchronous sound load reaches play_sound once at the original position")
    for site in (spring, lifebone, onyx, rattle):
        sounds.clear()
        birth(site, point)
        assert sounds == [(world, emitter, point)], (hex(site), sounds)
    print("ok: all four native birth sites use the skill's emitter and the world's point sound")
    sounds.clear()
    run.emu.mem_write(ranks, struct.pack("<f", 131072.0))
    birth(spring, point)
    run.emu.mem_write(ranks, struct.pack("<f", 65536.0))
    run.emu.mem_write(player + 0x33C, b"\0")
    birth(onyx, point)
    run.word(client + 4, 0)
    birth(lifebone, point)
    assert not sounds
    print("ok: no extra birth sound with Gifts alone, a dead player or no local player")


if __name__ == "__main__":
    main(sys.argv[1])
