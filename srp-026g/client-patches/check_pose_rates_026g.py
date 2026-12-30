#!/usr/bin/env python3
"""Exercise the optional distant pose rate in the built i686 client, without a window.

Invoke the generated Rust handlers for startup, camera, world frame and leave in isolation
from the other handlers at their shared sites. Call the local pose query at the real render
call instruction with the return addresses and frame layout of player::mt_draw. Compare
each matrix with a separate full-rate query at the expected time. The last bone is read
only for damage and starts with different bytes on every draw.
"""
import struct
import sys
from pathlib import Path

import calls_026g as calls
import check_poses_026g as poses
import native_run_026g as native
import patch_026g as patch
from check_bullet_flight_026g import Thing, f32

PLAYER = calls.BEYOND + poses.HEAP_SIZE
OPTIONS = PLAYER + 0x10000
GAME = OPTIONS + 0x58000
ROOM = GAME + 0x5400 - calls.BEYOND
DRAW, TABLE = calls.EXTRA, calls.EXTRA + 0x80


def bits(value):
    return struct.unpack("<I", f32(value))[0]


def frame(program, **regs):
    return program.put(Thing(8, _0=program.put(Thing(36, **regs)), _4=program.put(bytes(128))))


def player(program):
    # Two bones directly under the root. Only one participates in a render.
    first = program.put(bytes(0x110 + 3 * 28))
    root = first + 0x110
    program.fill(first, Thing(0x110, _108=3))
    program.fill(root, Thing(28, _8=root + 28, _C=root + 84, _10=1, _18=3))
    for i in (1, 2):
        program.fill(root + i * 28, Thing(28, _4=root, _10=1, _14=i - 1, _18=i))

    # One clip whose x translation changes every draw.
    data = 0x20 + 2 * 0x48
    clip = Thing(data, _0=0x20, _14=data)
    rows = bytearray()
    for channel in range(9):
        clip += struct.pack("<II", 2, (9 - channel) * 8 + len(rows))
        rows += f32(int(channel >= 6), int(channel == 0), 0, 0, 0, 0, 0, 0, 0, 30)
    clip += rows
    pin = program.put(bytes(0x34) + clip)
    resource = program.put(Thing(0xE0, _5C=len(clip), _D4=pin, _DC=1))
    interval = program.put(Thing(0x14, _0=resource))
    node = program.put(Thing(0x68, _18=interval, _30=PLAYER, _48=1, _58=1))
    state = program.put(Thing(0xB0, _68=1., _A8=node))
    tree = program.put(Thing(0x30, _0=1, _10=state, _20=1))
    for where, value in ((0x114, 2), (0x128, 1), (0x33C, 0xFF0000FF), (0xF290, 1),
                         (0x43C, bits(6.)), (0x444, bits(35.))):
        program.write(PLAYER + where, value)
    return first, tree, state, resource


def sequence(symbols, enabled):
    p = calls.Program("a player drawing")
    body, tree, state, resource = player(p)
    resolver = p.put(bytes(0x20))
    item = p.put(Thing(8, _4=0x2476AD))
    caller = p.put(Thing(20, _0=item, _4=0x295723, _10=2))
    client = p.put(Thing(8, _0=TABLE))
    p.write(GAME + 0x53AC, client)
    world = p.put(Thing(0xA0, _9C=GAME))
    clock = p.put(Thing(0x14, _8=8))
    director = p.put(Thing(0x84, _2C=1., _38=1.6, _58=1.57))
    saved = frame(p, _8=clock, _10=world, _14=director)

    def signal(name):
        p.call(symbols[f"hook_pose_rates_on_{name}"], saved)

    signal("start")
    drawings = []

    def step(what, reuse=False, *, camera=True, readers=1, query=DRAW):
        i = len(drawings)
        if camera:
            signal("camera")
        signal("frame")
        p.write(tree + 0x2C, 5000 + i * 8)
        p.write(state + 0x6C, bits(0.008 * (i + 1)))
        results = []
        for fn in (query, poses.PARENT_MATRICES):
            out = p.put(bytes([32 + i]) * 128)
            p.call(fn, PLAYER, body, out, readers, 0, ecx=tree, eax=resolver, edx=caller)
            results.append(out - calls.FRAME)
        drawings.append((what, enabled and reuse, *results))

    step("entry")
    step("reuse", True)
    step("next fresh")
    step("damage", readers=2)
    step("back to render")
    step("an unrelated caller", query=poses.PARENT_MATRICES)
    step("back to mt_draw")
    p.write(director + 0x58, bits(6.28))
    step("zoom")
    p.write(director + 0x58, bits(1.57))
    step("unzoom")
    step("no camera", camera=False)
    step("camera restored")
    p.write(clock + 8, 24)
    step("slow frame")
    p.write(clock + 8, 8)
    step("recovered")
    p.write(PLAYER + 0x328, 123)
    step("respawn")
    step("same life", True)
    step("fresh after reuse")
    p.write(PLAYER + 0x128, 2)
    step("new item")
    p.write(PLAYER + 0x43C, bits(0.))
    step("aimed")
    step("still aimed")
    p.write(PLAYER + 0x43C, bits(6.))
    step("away")
    p.write(client + 4, PLAYER)
    step("local")
    step("still local")
    p.write(client + 4, 0)
    step("remote")
    for what, at, during, after in (
        ("spectated", PLAYER + 0xF470, 1, 0),
        ("switching", PLAYER + 0x12C, 1, 0),
        ("culled", PLAYER + 0xF4E2, 0xFF, 0),
        ("dead", PLAYER + 0x33C, 0xFF000000, 0xFF0000FF),
        ("paused", clock + 0x10, 1, 0),
        ("wrong parent", item + 4, 0, 0x2476AD),
        ("wrong count", caller + 0x10, 1, 2),
    ):
        p.write(at, during)
        step(what)
        p.write(at, after)
        step(f"refresh after {what}")
    step("stable", True)
    step("fresh before exit")
    signal("leave")
    step("re-enter")
    step("reuse again", True)
    signal("leave")
    return p, drawings, resource - calls.FRAME


def check(built, symbols, enabled):
    program, drawings, resource = sequence(symbols, enabled)
    code = calls.code(poses.CHECK.setup + (f"    mov dword [{calls.ENVIRONMENT}], option\n" if enabled else ""), f"""
    push ebp
    mov ebp, edx
%rep 5
    push dword [esp + 24]
%endrep
    jmp 0x2FF6F1
option:
    push esi
    push edi
    mov esi, [esp + 12]
    mov edi, .name
    mov ecx, .end - .name
    repe cmpsb
    pop edi
    pop esi
    jne .absent
    cmp dword [esp + 12], 3
    jb .absent
    mov edx, [esp + 8]
    mov word [edx], 'on'
    mov byte [edx + 2], 0
    mov eax, 2
    ret 12
.absent:
    xor eax, eax
    ret 12
.name: db 'SKHID_DISTANT_POSES', 0
.end:
options:
    mov eax, {OPTIONS}
    ret
times {TABLE - calls.DATA} + 0x34 - ($ - $$) db 0
    dd options
{poses.laid.heap(calls.BEYOND, poses.HEAP_SIZE)}
""")
    made = calls.assembled(code)
    assert len(made) < calls.FRAME - calls.DATA
    memory = made.ljust(calls.BEYOND + ROOM - calls.DATA, b"\0")
    job = native.Job(calls.DATA, (), calls.DATA, memory, calls.FRAME, [program.frame()])
    [(frame, regs)] = native.Runner().run(built, job)
    assert native.keeps(regs, 0)
    assert struct.unpack_from("<I", frame, resource + 0xDC) == (1,)
    last = None
    for what, reuse, draw, reference in drawings:
        fresh = frame[reference:reference + 128]
        expected = last[:64] + fresh[64:] if reuse else fresh
        assert not reuse or fresh != expected, what
        assert frame[draw:draw + 128] == expected, (what, enabled, reuse)
        last = fresh
    print(f"{len(drawings)} draws with distant poses {'on' if enabled else 'off'}, "
          f"{sum(d[1] for d in drawings)} reuses, all matrices and unused slots correct")


def exercise(built, symbols):
    exe = bytearray(built)
    # Back to our caller on return from the genuine call at 0x2FF6F1.
    start = patch.file_offset(0x2FF6F1)
    assert exe[start:start + 5] == b"\xe8" + struct.pack("<i", poses.PARENT_MATRICES - 0x2FF6F6)
    exe[start + 5:start + 7] = b"\x5d\xc3"  # pop ebp / ret
    for enabled in (False, True):
        check(bytes(exe), symbols, enabled)


if __name__ == "__main__":
    section, late_join = (Path(f).read_bytes() for f in (patch.default_bin("section"), patch.late_join_bin()))
    built = patch.build(Path(sys.argv[1]).read_bytes(), "section", section, None, late_join)[0]
    exercise(built, patch.BUILT_ARENA[0].symbols)
