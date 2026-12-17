#!/usr/bin/env python3
"""Patch 398 (SCREEN_FACTOR_PHASES): the models' screen factors refreshed over five frames, not together.

    python check_screen_factor_phases_026g.py ORIGINAL

Runs scene::calculate_screen_factors (0x150270) from its entry, frame after frame, in the original and
in the build, on a made-up scene (more than one core, r_screen_factors_calculation_with_tasks off: the
serial loop) whose models' calculate_screen_factor (vtable +64h) records its call. The list changes as
a match's does: a level's models all at once, later ones appended at its end (a joining player's gear),
some erased from its middle. In both a model is refreshed on the frame it came in, with the matrix and
the eye the function was given, at most once a frame; the function returns as it should (`ret 0Ch`,
EBX ESI EDI EBP kept). The original refreshes all of the level's models on the same frame, one frame in
five (and twice in a row at the byte's wrap); the build refreshes each model within five frames of its
first, then every fifth frame, each frame about a fifth of the list, the byte 1..5. Outside the site
the function's bytes (the task path among them) are the original's; no base relocation under it.
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_EIP,
                               UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base

CALCULATE_SCREEN_FACTORS, END = 0x150270, 0x150459
CORES, WITH_TASKS = 0x1F1D634, 0x1F1D98F
PHASE = 0x25C                                   # render_model_instance_impl's byte
STACK, WORK, CODE, RETURN = 0x20000000, 0x20100000, 0x20200000, 0x20300000
LIST, MATRIX, EYE, VTABLE = WORK, WORK + 0x2000, WORK + 0x2100, WORK + 0x2200
SCENE, MODELS, MODEL_SIZE = 0x30000000, 0x31000000, 0x300
KEPT = {UC_X86_REG_EBX: 0x0B0B0B0B, UC_X86_REG_ESI: 0x05050505, UC_X86_REG_EDI: 0x0D0D0D0D,
        UC_X86_REG_EBP: 0x0E0E0E0E}
FRAMES = 300                                    # past the original's byte wrap (256)
# frame: ("add", count) at the list's end, or ("erase", place, count)
EVENTS = {0: ("add", 203), 37: ("add", 7), 53: ("erase", 80, 9), 71: ("add", 1), 90: ("add", 12),
          140: ("erase", 0, 3), 141: ("add", 5)}


class Scene:
    def __init__(self, data):
        self.u = u = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            u.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            u.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for region in (STACK, WORK, CODE, RETURN):
            u.mem_map(region, 0x10000, UC_PROT_ALL)
        u.mem_map(SCENE + 0x9B3000, 0x1000, UC_PROT_ALL)       # the model list's begin and end
        u.mem_map(MODELS, 0x100000, UC_PROT_ALL)
        # A model's calculate_screen_factor: EAX, ECX and EDX left changed, `ret 8`.
        u.mem_write(CODE, bytes.fromhex("b811111111" "b922222222" "ba33333333" "c20800"))
        u.mem_write(VTABLE + 0x64, struct.pack("<I", CODE))
        u.mem_write(CORES, struct.pack("<I", 4))
        u.mem_write(WITH_TASKS, b"\0")
        u.hook_add(UC_HOOK_CODE, self.called, begin=CODE, end=CODE)
        self.list, self.made, self.calls = [], 0, []

    def called(self, u, *_):
        _, matrix, eye = struct.unpack("<3I", u.mem_read(u.reg_read(UC_X86_REG_ESP), 12))
        self.calls.append((u.reg_read(UC_X86_REG_ECX), matrix, eye))

    def add(self, count):
        """New models at the list's end, the byte 0 as the constructor leaves it."""
        new = [MODELS + MODEL_SIZE * (self.made + i) for i in range(count)]
        self.made += count
        for model in new:
            self.u.mem_write(model, struct.pack("<I", VTABLE) + bytes(MODEL_SIZE - 4))
        self.list += new
        return new

    def erase(self, place, count):
        del self.list[place:place + count]

    def frame(self):
        """calculate_screen_factors once: the models it refreshed."""
        u = self.u
        u.mem_write(LIST, struct.pack(f"<{len(self.list)}I", *self.list))
        u.mem_write(SCENE + 0x9B358C, struct.pack("<2I", LIST, LIST + 4 * len(self.list)))
        esp = STACK + 0x8000
        u.mem_write(esp, struct.pack("<4I", RETURN, SCENE, MATRIX, EYE))
        u.reg_write(UC_X86_REG_ESP, esp)
        for register, value in KEPT.items():
            u.reg_write(register, value)
        self.calls = []
        u.emu_start(CALCULATE_SCREEN_FACTORS, RETURN, count=100 * len(self.list) + 1000)
        assert u.reg_read(UC_X86_REG_EIP) == RETURN and u.reg_read(UC_X86_REG_ESP) == esp + 16, "ret 0Ch"
        assert all(u.reg_read(register) == value for register, value in KEPT.items()), "EBX ESI EDI EBP"
        refreshed = [model for model, _, _ in self.calls]
        assert all((matrix, eye) == (MATRIX, EYE) for _, matrix, eye in self.calls), "the matrix and the eye"
        assert set(refreshed) <= set(self.list) and len(set(refreshed)) == len(refreshed), "once, a listed model"
        return set(refreshed)

    def phases(self):
        return [self.u.mem_read(model + PHASE, 1)[0] for model in self.list]


def run(data):
    """Every model's frames in the list and its refreshes; the list's length and refreshes per frame."""
    scene = Scene(data)
    assert scene.frame() == set(), "an empty scene"
    came, left, refreshes, frames = {}, {}, {}, []
    for f in range(FRAMES):
        event = EVENTS.get(f)
        if event and event[0] == "add":
            for model in scene.add(event[1]):
                came[model], refreshes[model] = f, []
        elif event:
            before = set(scene.list)
            scene.erase(*event[1:])
            for model in before - set(scene.list):
                left[model] = f
        for model in scene.frame():
            refreshes[model].append(f)
        frames.append((len(scene.list), sum(came[m] < f for m in scene.list), len(scene.calls), scene.phases()))
    return came, left, refreshes, frames


def main():
    original = open(sys.argv[1], "rb").read()
    va, old, new = base.SCREEN_FACTOR_PHASES
    assert not base.neutralize_relocs(bytearray(original), [(va, va + len(old))]), "a relocation under the site"
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    at, start, end = base.file_offset(va), base.file_offset(CALCULATE_SCREEN_FACTORS), base.file_offset(END)
    assert original[at:at + len(old)] == old and built[at:at + len(new)] == new, "the site"
    assert original[start:at] == built[start:at] and original[at + len(old):end] == built[at + len(old):end], \
        "the rest of calculate_screen_factors"

    stock, build = run(original), run(built)
    for name, (came, left, refreshes, _) in (("original", stock), ("build", build)):
        for model, at_frame in came.items():
            assert refreshes[model][0] == at_frame, f"{name}: {model:#x} not refreshed on its first frame"

    # The original: a byte counted from 0, a refresh at a multiple of 5. The level's models all on one frame.
    came, left, refreshes, frames = stock
    level = [m for m, f in came.items() if f == 0 and m not in left]
    assert all(refreshes[m] == refreshes[level[0]] for m in level)
    assert refreshes[level[0]][:4] == [0, 5, 10, 15] and [255, 256] == refreshes[level[0]][51:53], "the wrap"
    stock_most = max(called for _, _, called, _ in frames[1:])

    # The build: each model within five frames of its first refresh, then every fifth frame; each frame
    # about a fifth of the models already there; every byte 1..5 after a frame.
    came, left, refreshes, frames = build
    for model, frames_of in refreshes.items():
        gaps = [b - a for a, b in zip(frames_of, frames_of[1:])]
        last = left.get(model, FRAMES) - 1
        assert gaps and 1 <= gaps[0] <= 5 and all(g == 5 for g in gaps[1:]) and last - frames_of[-1] < 5, \
            f"{model:#x}: refreshed on frames {frames_of}"
    worst = 0
    for f, (count, there, called, phases) in enumerate(frames):
        assert all(1 <= p <= 5 for p in phases), f"frame {f}: a byte out of 1..5"
        if f:
            new = count - there
            worst = max(worst, abs(called - new - there / 5))
    assert worst <= 2, f"a frame {worst} models off a fifth of the list"
    print(f"ok: calculate_screen_factors on {len(came)} models over {FRAMES} frames (added at the end, erased "
          f"in the middle): each refreshed on its first frame in both; the original up to {stock_most} models on "
          f"one frame in five; the build every model every fifth frame, each frame within {worst:g} of a fifth "
          f"of the list; the rest of the function the original's")


if __name__ == "__main__":
    main()
