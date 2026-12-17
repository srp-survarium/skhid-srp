#!/usr/bin/env python3
"""Exercise patch 111's four birth hooks, resource callback and frame in Unicorn.

Capture the actual game's point-sound request. Run the native listener, pan,
room hook and output matrix with the mono pack's channel counts. The resource
loader, proxy allocation and XAudio2 device remain fixtures.
"""
import hashlib
import json
import math
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX,
                               UC_X86_REG_EDI, UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_ESP,
                               UC_X86_REG_XMM0)

from check_artefact_hunt_026g import AFTER_MOVE_ON, ARENA, CORE, Run, base, research


def check_recordings(pack):
    """The four skill sounds and their 20 ms RMS caches in the release pack."""
    manifest = json.loads((pack / 'pack.json').read_text())
    paths = {op['path'] for op in manifest['operations'] if op['op'] == 'add_file'}
    names = ('artefact_appear_01', 'artefact_appear_02', 'artefact_appear_distant_01', 'artefact_appear_distant_02')
    stems = [f'sounds/single/artefacts/sense/{name}.high' for name in names]
    options = {stem.removesuffix('.high') + '.raw_options' for stem in stems}
    assert paths == options | {stem + suffix for stem in stems for suffix in ('.ogg', '.rms')}
    for path in options:
        # The stock settings with pan_3d on and just spl_preset changed to artefact_sense.
        digest = hashlib.sha256((pack / 'files' / path).read_bytes()).hexdigest()
        assert digest == 'c0ea86e48a3dc057306b7b51870b3ffb03e421bc099583b418ead0bca3eedd87', path
    for stem in stems:
        ogg = (pack / 'files' / (stem + '.ogg')).read_bytes()
        channels, rate = struct.unpack_from('<BI', ogg, ogg.index(b'\x01vorbis') + 11)
        assert (channels, rate) == (1, 44100), stem
        samples, = struct.unpack_from('<Q', ogg, ogg.rindex(b'OggS') + 6)
        cache = (pack / 'files' / (stem + '.rms')).read_bytes()
        period, ms, count = struct.unpack_from('<fII', cache)
        assert abs(period - .02) < 1e-6 and count == math.ceil(samples / 882)
        assert ms == samples * 1000 // rate and len(cache) == 12 + count * 4
    print('ok: four mono 44.1 kHz recordings and matching 20 ms RMS durations')
    return stems


def check_direction(run, scene, audio, point, stems):
    """The captured point, after a listener turn, and in both distance bands."""
    proxy, sound, voice, bridge = (run.allocate(0x100) for _ in range(4))
    sample, frame, vectors, xaudio, table, output = (run.allocate(0x80) for _ in range(6))
    run.word(scene + 0x11C, audio)
    run.call(0x5E150, [audio + 0xCC])  # panning_lut
    run.word(frame + 8, scene)
    run.word(sound + 4, voice)
    run.word(sound + 8, proxy)
    run.word(voice + 0x14, bridge)
    run.word(bridge + 0x10, xaudio)
    run.word(bridge + 0x28, 2)
    run.word(xaudio, table)
    run.word(table + 0x40, output)
    run.emu.mem_write(proxy + 0x40, struct.pack('<3e', *point))
    # Stock cook initializes the pan byte. The room patch can override it
    # for converted donor samples only. Keep the final byte for the mixer.
    sp = research.STACK + 0x6000
    for stem in stems:
        run.emu.mem_write(sp + 0x84, stem.removeprefix('sounds/single/').removesuffix('.high').encode() + b'\0')
        assert run.span(0x6129A, 0x612A9, {}) == (0x612A9, 0)
        assert run.span(0x6144E, 0x61454, {UC_X86_REG_EBX: sample}) == (0x61454, 0)
        pan = run.read(sp + 0x24, 1)
        assert pan == 1
        run.word(sample + 0x10, pan)
    matrices = []

    def set_matrix(emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        inputs, outputs, values = (run.read(sp + offset) for offset in (12, 16, 20))
        assert inputs in (1, 2) and outputs == 2
        matrices.append(struct.unpack(f'<{inputs * 2}f', emu.mem_read(values, inputs * 8)))
        run.ret(0, 24)

    run.emu.hook_add(UC_HOOK_CODE, set_matrix, begin=output, end=output)

    def mix(listener, front, channels=1, forced=False):
        run.emu.mem_write(vectors, struct.pack('<9f', *listener, *front, 0, 1, 0))
        run.call(0x587D0, [vectors + 12, vectors + 24], {UC_X86_REG_ESI: scene, UC_X86_REG_EAX: vectors})
        run.word(proxy + 0x8C, int(forced))
        run.word(bridge + 8, channels)
        run.emu.mem_write(bridge + 0x30, struct.pack('<4f', *([-2.] * 4)))  # invalidate cached gains
        distance, = struct.unpack('<I', struct.pack('<f', math.dist(listener, point)))
        # notify_listener2's sample switch through voice_bridge::set_output_matrix_impl.
        regs = {UC_X86_REG_EDI: sound, UC_X86_REG_EBP: frame, UC_X86_REG_EDX: sample,
                UC_X86_REG_ECX: channels, UC_X86_REG_XMM0: distance}
        assert run.span(0x5C35D, 0x5C710, regs) == (0x5C710, 0)
        matrix, = matrices
        matrices.clear()
        return matrix

    facing = (0, 0, 1)
    for distance in (10, 37, 55, 74):
        listener = (point[0] - distance, point[1], point[2])
        right = mix(listener, facing)
        assert right[0] < .001 and right[1] > .999, right
        assert mix(listener, facing, forced=True) == right
        left = mix(listener, (0, 0, -1))
        assert left[0] > .999 and left[1] < .001, left
        ahead = mix(listener, (1, 0, 0))
        assert all(abs(gain - math.sqrt(.5)) < .001 for gain in ahead), ahead
        front_filter, = struct.unpack('<f', run.emu.mem_read(sp + 0x5C, 4))
        assert mix(listener, (-1, 0, 0)) == ahead
        rear_filter, = struct.unpack('<f', run.emu.mem_read(sp + 0x5C, 4))
        assert rear_filter < front_filter == 1., (front_filter, rear_filter)
        diagonal = mix(listener, (1 / math.sqrt(2), 0, 1 / math.sqrt(2)))
        assert .37 < diagonal[0] < .40 and .91 < diagonal[1] < .94, diagonal
    # Native stereo retained a quarter of the opposite channel at the side.
    assert mix(listener, facing, channels=2) == (.25, 0., 0., 1.)
    print('ok: point pans through the actual output matrix at 10/37/55/74 m, including force_mono')
    print(f'    right {right}, left {left}, ahead {ahead}, diagonal {diagonal}')
    print(f'    native low-pass coefficients ahead {front_filter}, behind {rear_filter}')


def main(exe, pack):
    stems = check_recordings(pack)
    built, _ = base.build(Path(exe).read_bytes(), "section", Path(base.default_bin("section")).read_bytes(),
                          None, Path(base.late_join_bin()).read_bytes())
    run = Run(bytes(built))
    players, _ = research.world(run)
    for participant in players:
        run.word(participant + 0xD0, 2)  # the world owns its players outside the temporary lookup
    game, client = run.allocate(0x6000), run.allocate(0x200000)
    world, player = game + 0x18, players[0]
    audio, scene, table = run.allocate(0x6000), run.allocate(0x400), run.allocate(0x40)
    run.word(game + 0x5350, audio)
    run.word(world + 0x94, scene)
    run.word(audio, table)
    run.word(table + 8, 0x9F7E0)  # get_logic_world_user
    run.word(audio + 0xB0, run.allocate(0x40))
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
        assert run.read(sp + 12) == 0  # a point, never a HUD sound
        sounds.append((run.read(emu.reg_read(UC_X86_REG_ECX)), run.read(sp + 4),
                       struct.unpack("<3f", emu.mem_read(run.read(sp + 8), 12))))
        run.ret(0, 12)

    run.emu.hook_add(UC_HOOK_CODE, play, begin=0x657C0, end=0x657C0)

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
    assert sounds == [(scene, emitter, point)], sounds
    print("ok: a birth during the asynchronous sound load reaches the scene once at its original position")
    check_direction(run, scene, audio, sounds[0][2], stems)
    for site in (spring, lifebone, onyx, rattle):
        sounds.clear()
        birth(site, point)
        assert sounds == [(scene, emitter, point)], (hex(site), sounds)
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
    main(sys.argv[1], Path(sys.argv[2]))
