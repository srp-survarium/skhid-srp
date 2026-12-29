#!/usr/bin/env python3
"""Also check patch 386: which forward calls select a reticle and the Walther lens.

Run patch 213, the first person out of the hi-Z occlusion
(hiz_answers_026g.asm, also the two constant answers of patch 190,
../docs/notes/renderer-026g.md 5.7), in the default build beside the original exe.

    python check_first_person_occlusion_026g.py <original survarium.exe>

Requires Python `unicorn`. stage_visibility::get_results_and_prepare_bounds_models
(0x1B7A70, the function of the site `hiz.model_answer` 0x1B7AB7) runs whole, from
its entry to its `ret 8`, in both exes, over a made-up visibility stage, scene
view and camera list of eight surfaces (each with its render surface's box, an
identity world matrix and a model instance), the last query's answers, the
query's counter and its bounds buffer; every import a failure, GetCurrentThreadId
1.

- The original stores each surface's answer at +61h: occluded where the last
  query's byte at its index (+40h) is 0, visible where it is not or where the
  surface was never queried (-1). A first-person surface (its model's foreground
  byte +114h, or its own +63h) takes the world's answer like any other.
- The build stores every first-person surface visible, and every world surface's
  answer as the original does.
- Everything else is the original's in the build: the indices the surfaces take
  (+40h), the counter, the spheres written to the bounds buffer and its pointer,
  the registers the caller keeps and the stack pointer after the `ret 8`.
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EFLAGS, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base

PREPARE_MODELS, SITE = 0x1B7A70, 0x1B7AB7
THREAD_SLOT = 0x870118
ENGINE_TSV = "engine_026g.tsv"
DATA, STACK, STUBS, RETURN = 0x30000000, 0x21000000, 0x31000000, 0x32000000
FORBIDDEN, THREAD = STUBS, STUBS + 0x10
STAGE, RENDERER, VIEW = DATA, DATA + 0x100, DATA + 0x10000
LIST, RESULTS, BOUNDS, BOUNDS_AT, COUNTER = DATA + 0x20000, DATA + 0x20400, DATA + 0x20800, DATA + 0x21000, DATA + 0x21010
MATRIX = DATA + 0x21100
SURFACES, RENDER_SURFACES, MODELS = DATA + 0x22000, DATA + 0x24000, DATA + 0x26000
SP = STACK + 0x8000
COUNTER_START = 40                                            # the kinds before models took 0..39
NEVER = 0xFFFFFFFF
# (name, the model's foreground byte, the surface's own, its last index, the last query's byte there)
CASES = (
    ("a world surface answered occluded", 0, 0, 0, 0),
    ("a world surface answered visible", 0, 0, 1, 1),
    ("a first-person model's surface answered occluded", 1, 0, 2, 0),
    ("a first-person surface (its own byte) answered occluded", 0, 1, 3, 0),
    ("a first-person model's surface answered visible", 1, 0, 4, 1),
    ("a first-person surface never queried", 1, 0, NEVER, None),
    ("a world surface never queried", 0, 0, NEVER, None),
    ("a surface and its model both first person", 1, 1, 5, 0),
)
KEPT = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP)


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((DATA, 0x30000), (STACK, 0x10000), (STUBS, 0x1000), (RETURN, 0x1000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))     # GetCurrentThreadId: mov eax,1 / ret
        self.forbidden = []
        for line in open(ENGINE_TSV, encoding="utf-8"):
            cells = line.rstrip("\n").split("\t")
            if len(cells) > 4 and cells[4] == "import":
                self.word(int(cells[1], 16), FORBIDDEN)
        self.word(THREAD_SLOT, THREAD)
        emu.hook_add(UC_HOOK_CODE, self.stub, begin=FORBIDDEN, end=FORBIDDEN)
        self.site_runs = 0
        emu.hook_add(UC_HOOK_CODE, self.at_site, begin=SITE, end=SITE)
        self.made_up()

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", bytes(self.emu.mem_read(at, 4)))[0]

    def stub(self, emu, address, size, _):
        self.forbidden.append(hex(self.read(emu.reg_read(UC_X86_REG_ESP))))
        emu.emu_stop()

    def at_site(self, emu, address, size, _):
        self.site_runs += 1

    def made_up(self):
        emu = self.emu
        self.word(STAGE + 4, RENDERER)
        self.word(STAGE + 0x1C, RESULTS)                         # the last query's answers, a byte an index
        self.word(RENDERER + 0x4170, VIEW)
        emu.mem_write(MATRIX, struct.pack("<16f", *(1.0 if i % 5 == 0 else 0.0 for i in range(16))))
        emu.mem_write(RESULTS, bytes([0xFF]) * 0x100)
        for i, (_, model_byte, own_byte, index, answer) in enumerate(CASES):
            surface, render, model = SURFACES + 0x100 * i, RENDER_SURFACES + 0x100 * i, MODELS + 0x200 * i
            self.word(LIST + 4 * i, surface)
            self.word(surface + 0x38, render)
            self.word(surface + 0x3C, model)
            self.word(surface + 0x40, index)
            self.word(surface + 0x50, MATRIX)
            emu.mem_write(surface + 0x61, b"\x5a")                # a stale answer, stored over
            emu.mem_write(surface + 0x63, bytes([own_byte]))
            emu.mem_write(model + 0x114, bytes([model_byte]))
            # the render surface's box, min then max: one a metre apart along x
            emu.mem_write(render + 0x20, struct.pack("<6f", i - 0.25, -0.5, 1.0, i + 0.25, 0.5, 2.0))
            if answer is not None:
                emu.mem_write(RESULTS + index, bytes([answer]))
        self.word(VIEW + 0x44A0, LIST)
        self.word(VIEW + 0x44A4, LIST + 4 * len(CASES))
        self.word(BOUNDS_AT, BOUNDS)
        self.word(COUNTER, COUNTER_START)

    def run(self):
        emu = self.emu
        emu.mem_write(SP, struct.pack("<III", RETURN, STAGE, BOUNDS_AT))
        for reg in (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX):
            emu.reg_write(reg, 0x5A5A5A5A)
        kept = {UC_X86_REG_EBX: 0x11111111, UC_X86_REG_ESI: 0x22222222, UC_X86_REG_EDI: COUNTER,
                UC_X86_REG_EBP: 0x0019FF00}
        for reg, value in kept.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, SP)
        emu.emu_start(PREPARE_MODELS, RETURN, count=2_000_000)
        assert not self.forbidden, f"an import called: {self.forbidden}"
        assert emu.reg_read(UC_X86_REG_EIP) == RETURN, hex(emu.reg_read(UC_X86_REG_EIP))
        surfaces = [(bytes(emu.mem_read(SURFACES + 0x100 * i + 0x61, 1))[0], self.read(SURFACES + 0x100 * i + 0x40))
                    for i in range(len(CASES))]
        rest = {
            "kept registers": {reg: emu.reg_read(reg) for reg in KEPT},
            "stack pointer": emu.reg_read(UC_X86_REG_ESP) - SP,
            "counter": self.read(COUNTER),
            "bounds pointer": self.read(BOUNDS_AT) - BOUNDS,
            "bounds": bytes(emu.mem_read(BOUNDS, 0x10 * len(CASES))),
            "indices": [index for _, index in surfaces],
            "models and surfaces": bytes(emu.mem_read(MODELS, 0x200 * len(CASES)))
            + b"".join(bytes(emu.mem_read(SURFACES + 0x100 * i, 0x60)) for i in range(len(CASES))),
        }
        return [answer for answer, _ in surfaces], rest


def check_reticle(stock, build, case):
    """Run render_forward_models from loading the current surface through
    the foreground comparison. Stop at material selection or the next slot.
    Both paths still use ESI as the iterator, with no stack change."""
    select, advance = 0x1AB441, 0x1AB570
    frame, material = SP + 0x100, DATA + 0x28000
    for run in (stock, build):
        for stop in (select, advance):
            run.emu.hook_add(UC_HOOK_CODE, lambda emu, *args: emu.emu_stop(), begin=stop, end=stop)

    def visit(run, caller, model, surface, name):
        emu = run.emu
        run.word(frame + 4, caller)
        run.word(frame + 8, STAGE)
        run.word(frame + 0x10, int(caller not in (0x1ABB13, 0x1ABD8D)))
        emu.mem_write(MODELS + 0x114, bytes([model]))
        emu.mem_write(SURFACES + 0x63, bytes([surface]))
        run.word(RENDER_SURFACES + 0x1C, material if name is not None else 0)
        if name is not None:
            run.word(material + 0x108, material + 0x114)
            emu.mem_write(material + 0x114, name + b"\0")
        emu.reg_write(UC_X86_REG_EBP, frame)
        emu.reg_write(UC_X86_REG_ESP, SP)
        emu.reg_write(UC_X86_REG_ESI, LIST)
        emu.emu_start(0x1AB410, 0, count=20000)
        pc = emu.reg_read(UC_X86_REG_EIP)
        if pc not in (select, advance) or emu.reg_read(UC_X86_REG_ESI) != LIST or emu.reg_read(UC_X86_REG_ESP) != SP:
            raise AssertionError(f"unexpected forward loop exit at {pc:#x}")
        return pc == select

    # Return addresses of the world, early foreground and late foreground
    # calls, in that order. Each pair selects complementary material groups.
    callers = (0x1ABB13, 0x1ABD8D, 0x1ABB2C, 0x1ABDA5, 0x1AB88F, 0x1AB89D)
    markings = (b"weapons/reticles_069/reticle", b"weapons/modules_069/collimator_glowing_dot_red", b"weapons/loc2/collimator_glowing_dot_red",
                b"weapons/modules/scopes/scope_aimgrid", b"weapons/loc2/scope_reddot")
    walther = (b"weapons/attach/walther_comp2/walther_comp2_glass", b"weapons/attach/walther_comp2/walther_comp2_emissive")
    others = (None, b"weapons/loc2/scope_lense_1p", b"weapons/loc2/scope_reddot_extra", b"weapons/other/paint",
              b"weapons/pso_1_lens", walther[0] + b"_extra", walther[1][:-1])
    for model, surface in ((0, 0), (1, 0), (0, 1), (1, 1)):
        foreground = bool(model or surface)
        for name in markings + walther + others:
            before, after = ([visit(run, caller, model, surface, name) for caller in callers] for run in (stock, build))
            expected = [not foreground, foreground, foreground]
            selected = before
            if foreground and name in walther:
                selected = [False] * 4 + [True, True]
            elif foreground and name in markings:
                selected = [False] * 6
            case(f"forward model={model}, surface={surface}, {name!r}",
                 before == [v for v in expected for _ in range(2)]
                 and after == selected,
                 f"{before} -> {after}")


def check_bloom(run, case):
    """Run the actual foreground stage, then each post-process join. Stub
    PIX, projection, sorting and the final GPU submission. See which
    surfaces reach the material selector of each group, including nested
    hooks during the second invocation of execute_foreground.
    """
    emu = run.emu
    post, owner, stages = DATA + 0x9000, DATA + 0xA000, DATA + 0xB000
    run.word(STAGE + 8, owner)
    run.word(post + 8, owner)
    run.word(owner + 0x150, stages)
    run.word(stages + 0x3C, STAGE)
    run.word(0x2260490, DATA + 0x5000)  # backend
    run.word(RENDERER + 0x119C, DATA + 0xC000)
    emu.mem_write(0xA71BC6, bytes([0]))
    for address, pop in ((0x5044B9, 8), (0x5044C9, 0), (0x13BF50, 0)):
        emu.mem_write(address, struct.pack("<BH", 0xC2, pop))
    # Both draws must target the scene colour before it is sampled.
    target = DATA + 0xFD00
    run.word(DATA + 0xC000 + 0x22F8, target)
    run.word(target, 1)
    run.word(target + 0x14, 55)

    # Exercise the projection hook inside each call, on a private stack copy.
    projections = []
    emu.mem_write(0x13E010, bytes.fromhex("83 ec 68 e9") + struct.pack("<i", 0x13E0C2 - 0x13E018))
    emu.mem_write(0x13E0C9, bytes.fromhex("83 c4 68 c2 04 00"))

    def projection(uc, address, *_):
        at = uc.reg_read(UC_X86_REG_ESP) + 0x28
        if address == 0x13E0C2:
            uc.mem_write(at, struct.pack("<16f", *range(1, 17)))
        else:
            target = struct.unpack("<I", uc.mem_read(DATA + 0x5000 + 0x298C, 4))[0]
            projections.append((target, struct.unpack("<16f", uc.mem_read(at, 64))))

    for address in (0x13E0C2, 0x13E0C9):
        emu.hook_add(UC_HOOK_CODE, projection, begin=address, end=address)
    names = [b"weapons/reticles_069/reticle", b"weapons/loc2/scope_reddot",
             b"weapons/modules/scopes/scope_aimgrid", b"weapons/loc2/scope_lense_1p", None, b"paint",
             b"weapons/attach/walther_comp2/walther_comp2_glass", b"weapons/attach/walther_comp2/walther_comp2_emissive"]
    for i, name in enumerate(names):
        material = DATA + 0x28000 + 0x300 * i
        run.word(RENDER_SURFACES + 0x100 * i + 0x1C, material if name else 0)
        if name:
            emu.mem_write(material + 0x114, name + bytes([0]))
        emu.mem_write(MODELS + 0x200 * i + 0x114, bytes([1]))
    run.word(VIEW + 0xC4B8, LIST)
    run.word(VIEW + 0xC4BC, LIST + 4 * len(names))
    selected = []

    def submit(uc, *_):
        selected.append((uc.reg_read(UC_X86_REG_EBX) - SURFACES) // 0x100)
        uc.reg_write(UC_X86_REG_EIP, 0x1AB570)

    emu.hook_add(UC_HOOK_CODE, submit, begin=0x1AB441, end=0x1AB441)

    def visit(start, stop):
        selected.clear()
        emu.reg_write(UC_X86_REG_ESP, SP)
        run.word(SP, RETURN)
        emu.reg_write(UC_X86_REG_ECX, STAGE)
        emu.reg_write(UC_X86_REG_EBP, post)
        emu.emu_start(start, stop, count=500000)
        assert emu.reg_read(UC_X86_REG_EIP) == stop, hex(emu.reg_read(UC_X86_REG_EIP))
        assert emu.reg_read(UC_X86_REG_ESP) == SP + (4 if stop == RETURN else 0)
        return selected.copy()

    original = tuple(range(1, 17))
    centred = original[:8] + (0, 0) + original[10:]
    for label, site, past in (("after bloom", 0x1B29D3, 0x1B29DA), ("plain copy", 0x1B172E, 0x1B1734)):
        projections.clear()
        scene = visit(0x1AB750, RETURN)
        marks = visit(site, past)
        again = visit(site, past)
        case(f"{label}: both use scene colour, only the mark drops jitter",
             projections == [(55, original), (55, centred)], projections)
        case(f"{label}: only stock marks, stale custom model excluded from both selectors",
             scene == [3, 4, 5, 6, 7] * 2 and marks == [1, 2] * 2 and not again, (scene, marks, again))


def check_stores(run):
    """Stop immediately after each hook. The old handlers changed AL only,
    followed by the displaced store (and, for models, the index load)."""
    emu = run.emu
    checked = 0
    for end in (SITE + 5, 0x1B81E9, 0x1B8049):
        emu.hook_add(UC_HOOK_CODE, lambda uc, *_: uc.emu_stop(), begin=end, end=end)

    def store(site, size, offset, answer, expected, flags):
        nonlocal checked
        regs = {reg: i * 0x11111111 for i, reg in enumerate(KEPT, 1)}
        regs.update({UC_X86_REG_ESP: SP, UC_X86_REG_EAX: 0xCF005A00 | answer,
                     UC_X86_REG_ECX: SURFACES, UC_X86_REG_EDX: 0x12345678,
                     UC_X86_REG_EDI: COUNTER, UC_X86_REG_EFLAGS: flags})
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        emu.mem_write(SURFACES + offset, b"\x5a")
        before = bytearray(emu.mem_read(SURFACES, 0x400))
        before[offset] = expected
        regs[UC_X86_REG_EAX] = run.read(COUNTER) if site == SITE else 0xCF005A00
        emu.emu_start(site, site + size, count=64)
        assert emu.reg_read(UC_X86_REG_EIP) == site + size, (hex(site), hex(emu.reg_read(UC_X86_REG_EIP)))
        assert emu.mem_read(SURFACES, 0x400) == before, (hex(site), expected)
        for reg, value in regs.items():
            got = emu.reg_read(reg)
            assert got == value, (hex(site), reg, hex(got), hex(value))
        checked += 1

    for flags in (0x202, 0xAD7):
        for answer in (0, 1, 0xFF):
            store(0x1B81E3, 6, 0x384, answer, 0, flags)
            store(0x1B8043, 6, 0xA4, answer, 0, flags)
            for foreground in (None, 0, 1, 0xFF):
                run.word(SURFACES + 0x3C, 0 if foreground is None else MODELS)
                if foreground is not None:
                    emu.mem_write(MODELS + 0x114, bytes([foreground]))
                for own in (0, 1, 0xFF):
                    emu.mem_write(SURFACES + 0x63, bytes([own]))
                    store(SITE, 5, 0x61, answer, int(bool(answer) and not (foreground or own)), flags)
    print(f"patches 190 and 213: {checked} stores with registers and flags intact")


def check_particles(run, patched):
    """Run get_results_and_prepare_bounds_particles through ret 12. Then
    run filter_and_sort_particles' actual remove_if, including the native
    is_occluded at vtable +18h, with the global option both ways."""
    emu = run.emu
    start = DATA + 0x28000
    options = DATA + 0x2D000
    run.word(0x2260498, options)
    assert run.read(0x9F258C + 0x18) == 0x164500
    kept = {reg: i * 0x11111111 for i, reg in enumerate(KEPT, 1)}

    def call(func, *args):
        emu.mem_write(SP, struct.pack(f"<{1+len(args)}I", RETURN, *args))
        for reg, value in kept.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, SP)
        emu.emu_start(func, RETURN, count=100000)
        assert not run.forbidden and emu.reg_read(UC_X86_REG_EIP) == RETURN
        assert all(emu.reg_read(reg) == value for reg, value in kept.items())
        assert emu.reg_read(UC_X86_REG_ESP) == SP + (16 if func == 0x1B84C0 else 4)
        return emu.reg_read(UC_X86_REG_EAX)

    snapshots = []
    emitters = [start + 0x200 * i for i in range(7)]
    for i, ptr in enumerate(emitters):
        run.word(ptr, 0x9F258C)  # render_particle_emitter_instance's table at 0x1642E2
        run.word(ptr + 0x184, [5, 1, NEVER, 9, 2, 5, 4][i])
        run.word(ptr + 0x188, 0x5D1CA501)
        emu.mem_write(ptr + 0x9C, struct.pack("<6f", i - 2, -3, 5, i + 2, 3, 11))
    for frame, subset in enumerate(([], emitters, emitters[::-1], emitters[::2], emitters)):
        run.word(VIEW + 0x17D00, LIST)
        run.word(VIEW + 0x17D04, LIST + 4 * len(subset))
        run.word(BOUNDS_AT, BOUNDS)
        run.word(COUNTER, COUNTER_START)
        emu.mem_write(BOUNDS, bytes([0xA7]) * 128)
        answers = bytes((0, 1, 0, 255)[(i + frame) % 4] for i in range(256))
        emu.mem_write(RESULTS, answers)
        old = [run.read(ptr + 0x184) for ptr in subset]
        for i, ptr in enumerate(subset):
            run.word(LIST + 4 * i, ptr)
        call(0x1B84C0, STAGE, BOUNDS_AT, COUNTER)
        assert run.read(COUNTER) == COUNTER_START + len(subset)
        assert run.read(BOUNDS_AT) == BOUNDS + 16 * len(subset)
        snapshots.append(bytes(emu.mem_read(BOUNDS, 128)))
        expected = []
        for i, (ptr, index) in enumerate(zip(subset, old)):
            assert run.read(ptr + 0x184) == COUNTER_START + i
            hidden = not patched and index != NEVER and answers[index] == 0
            assert run.read(ptr + 0x188) == 0x5D1CA500 | hidden
            if not hidden:
                expected.append(ptr)
        for enabled in (0, 1):
            emu.mem_write(options + 0x12D, bytes([enabled]))
            end = call(0x1B8E00, LIST, LIST + 4 * len(subset), 0)
            assert [run.read(i) for i in range(LIST, end, 4)] == (expected if enabled else subset)
    return snapshots


def main():
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    failed = 0

    def case(what, ok, detail=""):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f"\n      {detail}" if not ok and detail else ""))

    stock_run, build_run = Run(original), Run(bytes(built))
    (stock, stock_rest), (new, new_rest) = stock_run.run(), build_run.run()
    case("the site runs once a surface in the build", build_run.site_runs == len(CASES), build_run.site_runs)
    for (what, model_byte, own_byte, index, answer), was, now in zip(CASES, stock, new):
        occluded_by_query = index != NEVER and answer == 0
        case(f"{what}: the original stores {int(occluded_by_query)}", was == int(occluded_by_query), was)
        first_person = model_byte or own_byte
        want = 0 if first_person else was
        case(f"{what}: the build stores {want}", now == want, now)
    for key in stock_rest:
        case(f"the {key} as the original's", stock_rest[key] == new_rest[key],
             f"{stock_rest[key]!r} / {new_rest[key]!r}")
    case("each surface takes the next index", new_rest["indices"] == list(range(COUNTER_START, COUNTER_START + len(CASES))),
         new_rest["indices"])
    case("a sphere a surface", new_rest["bounds pointer"] == 0x10 * len(CASES), new_rest["bounds pointer"])
    check_reticle(stock_run, build_run, case)
    check_bloom(Run(bytes(built)), case)
    # A fresh mapping keeps the model loop's already translated continuation
    # out of the three isolated store checks.
    check_stores(Run(bytes(built)))
    case("patch 431 keeps all emitters through the filter, with identical query bounds and indices",
         check_particles(Run(original), False) == check_particles(Run(bytes(built)), True))
    if failed:
        raise SystemExit(f"patches 213, 386 and 431: {failed} failed")
    print(f"patch 213: {len(CASES)} surfaces through get_results_and_prepare_bounds_models: the first-person ones "
          f"stored visible whatever the hi-Z answered, the world's as the original; indices, spheres, counter, "
          f"registers and stack the original's")


if __name__ == "__main__":
    main()
