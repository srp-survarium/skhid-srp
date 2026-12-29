#!/usr/bin/env python3
"""Patch 385 (first_person_emission, client_patch.md section 3.147): each
opaque surface's emission is drawn once, in its own pass: the world's in the
stage's own call of render_opaque_models, the first person's in the call the
patch makes after foreground_begin. In a frame with the temporal resolve
(patch 451) the opaque surfaces' is drawn before it and the one-layer glass's
after it, with the glass.

    python check_first_person_emission_026g.py <original survarium.exe> [<another build>]

Requires Python `unicorn`. Over made-up frames (the opaque list, scene view
+84ACh..+84B0h: empty, one surface, world and first-person surfaces mixed,
by the model's foreground byte +114h or the surface's own +63h, materials
that emit and that do not, from either material lookup, and a list of a
frame's size; every surface has its model, as the G-buffer's own walk of the
list reads it unchecked, 0x1773E3), each exe runs:

- the original: render_opaque_models (0x1AB5A0) from its call, whole;
- the build, and the other build when one is given: the same call (the
  world's pass), then stage_forward::execute from the site
  emission.first_person (0x1ABD96, the stage in EBX) to the call after its
  span (0x1ABDA0): the first person's pass, the patch's own call inside it;
- the build again, in the order of a frame with a resolve, EMISSION_PASS set as
  vostok/emission.rs's draw_early sets it: render_opaque_models at 2 (the
  opaque world), at 1 (the first person), then at 3 the stage's own call (the
  glass) and the first person's site, which draws nothing more.

Stubbed (each a `ret` of its own size): the material lookup (0x16B070; the
default materials' 0x34D7D0, a vertex key's bit, runs), the draw (set_w 0x149D10, apply_pass 0x3D7230, the geometry's
apply 0x3D1740, the model's virtual +50h, render_indexed 0x3C92F0), the
resource release 0x3BFBC0 and GetCurrentThreadId; any other import stops.

- The build: the world's pass draws the original's draws of the world's
  surfaces, the first person's pass those of the first-person surfaces, each
  in the original's order; after both the made-up memory is the original's
  after its one call; the registers the call keeps, and the stack, the
  original's; EMISSION_PASS 1 at each first-person draw, 0 at each world
  draw and after.
- With a resolve: at 2 the original's draws of the world's surfaces that are
  not one-layer glass, at 1 those of the first person's, at 3 those of the
  world's glass, at the site none; each in the original's order, so each
  surface's emission is drawn once in the frame; the memory after them the
  original's after its one call.
- With another build (a build of patch 385 as it was, its surface test a
  Rust lohook): every stubbed call with its arguments in the same order, the
  registers and flags at every exit of the loop (0x1AB738), at the return
  and at the end of the first person's site, the stack and the made-up
  memory, all the other build's.
- Printed: the instructions a list entry costs in each pass (the stubs one
  each), and those run in the arena.
"""
import random
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EFLAGS, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base

RENDER_OPAQUE, LOOP_EXIT, SITE, PAST_SITE = 0x1AB5A0, 0x1AB738, 0x1ABD96, 0x1ABDA0
BACKEND_GLOBAL, ONE_MATERIAL, DEFAULT_MATERIALS = 0x2260490, 0x1F1D991, 0x1E1B7BC
THREAD_SLOT, ENGINE_TSV = 0x870118, "engine_026g.tsv"
DATA, STACK, STUBS, RETURN = 0x30000000, 0x21000000, 0x31000000, 0x32000000
DATA_SIZE = 0x200000
FORBIDDEN, THREAD, MODEL_DRAW = STUBS, STUBS + 0x10, STUBS + 0x20
STAGE, RENDERER, HOLDER, TARGET = DATA, DATA + 0x100, DATA + 0x2000, DATA + 0x5000
BACKEND, VTABLE, MATERIALS, INSTANCES = DATA + 0x6000, DATA + 0x9000, DATA + 0xA000, DATA + 0xB000
VIEW, LIST, EFFECTS = DATA + 0x10000, DATA + 0x20000, DATA + 0x28000
SURFACES, RENDER_SURFACES, MODELS = DATA + 0x40000, DATA + 0x60000, DATA + 0x80000
FRAME = DATA + 0x1F0000
SURFACE_SIZE, RENDER_SIZE, MODEL_SIZE = 0x80, 0x60, 0x120
SP = STACK + 0x10000
REGS = (("eax", UC_X86_REG_EAX), ("ecx", UC_X86_REG_ECX), ("edx", UC_X86_REG_EDX), ("ebx", UC_X86_REG_EBX),
        ("esp", UC_X86_REG_ESP), ("ebp", UC_X86_REG_EBP), ("esi", UC_X86_REG_ESI), ("edi", UC_X86_REG_EDI))
ARITHMETIC_FLAGS = 0x8D5                                      # CF PF AF ZF SF OF
KEPT = ("ebx", "esi", "edi", "ebp")

# A material: (emits, its G-buffer effect's index or None, one-layer glass)
MATERIAL_KINDS = ((1, 0, 0), (1, 1, 0), (0, 0, 0), (1, None, 0), (0, None, 0), (1, 0, 1), (0, 1, 1))
EMITS, EMITS_OTHER, DARK, EMITS_NO_EFFECT, DARK_NO_EFFECT, GLASS, DARK_GLASS = range(len(MATERIAL_KINDS))
WORLD, FIRST_PERSON, OPAQUE, ONE_LAYER = range(4)               # vostok/emission.rs's Pass


class Surface:
    """One entry of the list: how it is drawn (its model's foreground byte
    and its own), its material and which lookup finds it."""

    def __init__(self, model, own, material, default_lookup=False):
        self.model, self.own, self.material, self.default_lookup = model, own, material, default_lookup

    @property
    def first_person(self):
        return bool(self.model) or bool(self.own)

    @property
    def glass(self):
        return bool(MATERIAL_KINDS[self.material][2])


def frame_list(count, first_person, seed):
    """A frame's opaque list: `count` surfaces, `first_person` of them the
    held gun's (strewn through the list, as the camera list has them), a few
    in twenty-five emitting (one in four of the gun's: its paint's glow),
    one in six by the default materials."""
    rng = random.Random(seed)
    held = set(rng.sample(range(count), first_person))
    out = []
    for i in range(count):
        material = rng.choice(((EMITS, EMITS_OTHER) if i in held else (EMITS, EMITS_OTHER, GLASS)) if rng.random() < (0.25 if i in held else 0.04) else (DARK,) if i in held else (DARK, DARK_GLASS))
        default = rng.random() < 1 / 6
        if i in held:
            model, own = rng.choice(((1, 0), (0, 1), (1, 1), (0xFF, 0), (0, 0xFF)))
        else:
            model, own = 0, 0
        out.append(Surface(model, own, material, default))
    return out


LISTS = (
    ("an empty list", []),
    ("one world surface that emits", [Surface(0, 0, EMITS)]),
    ("one first-person surface (its model's byte) that emits", [Surface(1, 0, EMITS)]),
    ("one first-person surface (its own byte) that does not emit", [Surface(0, 1, DARK)]),
    ("one first-person surface (its own byte), by the default materials, that emits",
     [Surface(0, 1, EMITS_OTHER, True)]),
    ("world and first person mixed, the last one first-person", [
        Surface(0, 0, EMITS), Surface(1, 0, EMITS), Surface(0, 1, EMITS_OTHER, True), Surface(0, 0, DARK),
        Surface(0, 0, EMITS, True), Surface(0xFF, 0xFF, DARK), Surface(0, 0, EMITS_NO_EFFECT),
        Surface(1, 1, EMITS_OTHER), Surface(0, 1, DARK_NO_EFFECT), Surface(0, 0, EMITS_OTHER, True),
        Surface(0, 0xFF, EMITS)]),
    ("world and first person mixed, the last one a world surface that does not emit", [
        Surface(1, 0, EMITS_OTHER, True), Surface(0, 0, EMITS), Surface(0, 1, DARK), Surface(0, 0, DARK)]),
    ("world and first person mixed, the last one a world surface drawn", [
        Surface(0, 1, EMITS), Surface(0, 0, DARK, True), Surface(1, 0, DARK), Surface(0, 0, EMITS_OTHER)]),
    ("one-layer glass among the world's and the first person's", [
        Surface(0, 0, GLASS), Surface(0, 0, EMITS), Surface(1, 0, EMITS), Surface(0, 0, DARK_GLASS),
        Surface(0, 0, GLASS, True), Surface(0, 0, DARK), Surface(0, 0, EMITS_OTHER, True), Surface(0, 0, GLASS)]),
    ("first-person surfaces only", [Surface(1, 0, EMITS), Surface(0, 1, EMITS_OTHER, True), Surface(1, 1, DARK)]),
    ("a frame's list: 1000 surfaces, 12 of them first-person", frame_list(1000, 12, 385)),
)


class Run:
    def __init__(self, data, surfaces, pass_byte=None):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((DATA, DATA_SIZE), (STACK, 0x20000), (STUBS, 0x1000), (RETURN, 0x1000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        self.surfaces, self.pass_byte = surfaces, pass_byte
        self.forbidden, self.calls, self.exits = [], [], []
        self.steps = self.arena_steps = 0
        for line in open(ENGINE_TSV, encoding="utf-8"):
            cells = line.rstrip("\n").split("\t")
            if len(cells) > 4 and cells[4] == "import":
                self.word(int(cells[1], 16), FORBIDDEN)
        self.word(THREAD_SLOT, THREAD)
        emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))     # GetCurrentThreadId: mov eax,1 / ret
        emu.hook_add(UC_HOOK_CODE, self.stop_forbidden, begin=FORBIDDEN, end=FORBIDDEN)
        stubs = {0x16B070: ("material", 4), 0x149D10: ("set_w", 4),
                 0x3D7230: ("apply_pass", 0), 0x3D1740: ("geometry", 4), MODEL_DRAW: ("model_draw", 8),
                 0x3C92F0: ("render_indexed", 12), 0x3BFBC0: ("release", 8)}
        for address, (name, pop) in stubs.items():
            emu.hook_add(UC_HOOK_CODE, lambda uc, _a, _s, _u, n=name, p=pop: self.stub(n, p), begin=address,
                         end=address)
        emu.hook_add(UC_HOOK_CODE, self.at_exit, begin=LOOP_EXIT, end=LOOP_EXIT)
        emu.hook_add(UC_HOOK_CODE, self.count)
        self.made_up()

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", bytes(self.emu.mem_read(at, 4)))[0]

    def regs(self):
        out = {name: self.emu.reg_read(reg) for name, reg in REGS}
        out["flags"] = self.emu.reg_read(UC_X86_REG_EFLAGS) & ARITHMETIC_FLAGS
        return out

    def count(self, emu, address, size, _):
        self.steps += 1
        self.arena_steps += address >= base.ARENA_VA

    def stop_forbidden(self, emu, address, size, _):
        self.forbidden.append(hex(self.read(emu.reg_read(UC_X86_REG_ESP))))
        emu.emu_stop()

    def at_exit(self, emu, address, size, _):
        self.exits.append(self.regs())

    def stub(self, name, pop):
        """A stubbed callee: recorded with what it takes, then its `ret`;
        the registers a callee may change are changed."""
        emu = self.emu
        esp, eax, ecx, esi = (emu.reg_read(r) for r in (UC_X86_REG_ESP, UC_X86_REG_EAX, UC_X86_REG_ECX,
                                                        UC_X86_REG_ESI))
        args = tuple(self.read(esp + 4 * (i + 1)) for i in range(pop // 4))
        result = 0xEAEAEAEA
        if name == "material":
            call, result = (name, esi, args), self.read(esi)
        elif name == "set_w":
            call = (name, eax, args)
        elif name == "apply_pass":
            call, result = (name, eax, self.read(eax + 0x5620)), 1
        elif name == "model_draw":
            call = (name, ecx, args)
        elif name == "render_indexed":
            call = (name, esi, eax, args)
        else:
            call = (name, args)
        if name == "set_w" and self.pass_byte is not None:
            call += (bytes(emu.mem_read(self.pass_byte, 1))[0],)
        self.calls.append(call)
        emu.reg_write(UC_X86_REG_EAX, result)
        emu.reg_write(UC_X86_REG_ECX, 0xC1C1C1C1)
        emu.reg_write(UC_X86_REG_EDX, 0xD1D1D1D1)
        emu.reg_write(UC_X86_REG_ESP, esp + 4 + pop)
        emu.reg_write(UC_X86_REG_EIP, self.read(esp))

    def made_up(self):
        emu = self.emu
        self.word(STAGE + 4, RENDERER)
        self.word(STAGE + 0x94, 0)                               # the opaque stage
        self.word(RENDERER + 0x4170, VIEW)
        self.word(RENDERER + 0x119C, HOLDER)
        self.word(HOLDER + 0x22F8, TARGET)
        self.word(TARGET, 5)                                     # its references: never the last
        self.word(TARGET + 0x14, 55)
        self.word(BACKEND_GLOBAL, BACKEND)
        for offset, value in ((0x298C, 9), (0x2990, 0x11), (0x2994, 0), (0x2998, 0x13), (0x299C, 1),
                              (0x29D4, 2)):
            self.word(BACKEND + offset, value)
        emu.mem_write(ONE_MATERIAL, b"\0")
        self.word(VTABLE + 0x50, MODEL_DRAW)
        for k, (emits, effect, glass) in enumerate(MATERIAL_KINDS):
            material = MATERIALS + 0x40 * k
            emu.mem_write(material, bytes([emits]))
            emu.mem_write(material + 0xB, bytes([glass]))
            self.word(material + 0x2C, 0 if effect is None else EFFECTS + 0x6000 * effect)
            self.word(INSTANCES + 0x10 * k, material)
        for index in range(15):                                  # the default materials, by vertex key
            self.word(DEFAULT_MATERIALS + 4 * index, MATERIALS + 0x40 * (index % len(MATERIAL_KINDS)))
        for i, s in enumerate(self.surfaces):
            surface, render, model = SURFACES + SURFACE_SIZE * i, RENDER_SURFACES + RENDER_SIZE * i, \
                MODELS + MODEL_SIZE * i
            self.word(LIST + 4 * i, surface)
            self.word(surface + 0x38, render)
            self.word(surface + 0x3C, model)
            emu.mem_write(surface + 0x48, struct.pack("<f", 1.5))
            self.word(surface + 0x50, surface + 0x70)            # its world matrix: the draw's tag
            emu.mem_write(surface + 0x63, bytes([s.own]))
            self.word(model, VTABLE)
            emu.mem_write(model + 0x114, bytes([s.model]))
            self.word(render + 0x4, render + 0x40)                # its geometry
            self.word(render + 0x18, 3 + i % 7)                   # its primitives
            if s.default_lookup:
                self.word(render + 0x1C, 0)
                self.word(render + 0x48, 1 << s.material)            # its vertex key: the table's index
            else:
                self.word(render + 0x1C, INSTANCES + 0x10 * s.material)
                self.word(render + 0x48, 0x4000)
        self.word(VIEW + 0x84AC, LIST)
        self.word(VIEW + 0x84B0, LIST + 4 * len(self.surfaces))

    def start(self, at, regs):
        for name, reg in REGS:
            self.emu.reg_write(reg, regs[name])
        self.emu.reg_write(UC_X86_REG_EFLAGS, 0x202 | regs["flags"])

    def world_pass(self):
        """The stage's own call (0x1ABD77: push ebx / call 0x1AB5A0)."""
        self.word(SP, RETURN)
        self.word(SP + 4, STAGE)
        self.start(RENDER_OPAQUE, {"eax": 0x5A5A5A5A, "ecx": 0x6B6B6B6B, "edx": 0x7C7C7C7C, "ebx": STAGE,
                                   "esp": SP, "ebp": FRAME, "esi": 0x22222222, "edi": 0, "flags": 0x45})
        return self.go(RENDER_OPAQUE, RETURN)

    def first_person_pass(self):
        """stage_forward::execute from right after its foreground_begin (the
        site emission.first_person) to its call of the first-person forward
        models."""
        self.start(SITE, {"eax": 0x5A5A5A5A, "ecx": 0x6B6B6B6B, "edx": 0x7C7C7C7C, "ebx": STAGE,
                          "esp": SP, "ebp": FRAME, "esi": 0x22222222, "edi": 0, "flags": 0x85})
        return self.go(SITE, PAST_SITE)

    def resolved_frame(self):
        """The calls of a frame with a resolve, in their order."""
        def call(which):
            self.emu.mem_write(self.pass_byte, bytes([which]))
            return self.world_pass()
        return [call(OPAQUE), call(FIRST_PERSON), call(ONE_LAYER), self.first_person_pass()]

    def go(self, at, stop):
        self.calls, self.exits = [], []
        self.steps = self.arena_steps = 0
        self.emu.emu_start(at, stop, count=5_000_000)
        assert not self.forbidden, f"an import called: {self.forbidden}"
        assert self.emu.reg_read(UC_X86_REG_EIP) == stop, hex(self.emu.reg_read(UC_X86_REG_EIP))
        return {"calls": self.calls, "exits": self.exits, "end": self.regs(), "steps": self.steps,
                "arena": self.arena_steps,
                "stack": bytes(self.emu.mem_read(SP - 0x10, 0x18)), "memory": bytes(self.emu.mem_read(DATA, DATA_SIZE))}


def draws(calls):
    """The draws of a pass: each surface's (set_w .. render_indexed), by the
    surface it draws (its world matrix's tag), the pass byte left out."""
    out = []
    for call in calls:
        if call[0] == "set_w":
            out.append(((call[1] - 0x70 - SURFACES) // SURFACE_SIZE, [call[:3]]))
        elif call[0] in ("apply_pass", "geometry", "model_draw", "render_indexed"):
            out[-1][1].append(call)
    return out


def main():
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    built = bytes(built)
    pass_byte = base.BUILT_ARENA[0].symbols["EMISSION_PASS"]
    other = open(sys.argv[2], "rb").read() if len(sys.argv) == 3 else None
    failed = 0

    def case(what, ok, detail=""):
        nonlocal failed
        failed += not ok
        if not ok:
            print(f"  FAIL  {what}" + (f"\n      {detail}" if detail else ""))
        return ok

    steps = {}
    for label, surfaces in LISTS:
        stock = Run(original, surfaces).world_pass()
        run = Run(built, surfaces, pass_byte)
        world, first = run.world_pass(), run.first_person_pass()
        stock_draws = draws(stock["calls"])
        held = {i for i, s in enumerate(surfaces) if s.first_person}
        ok = case(f"{label}: the world's pass draws the original's draws of the world's surfaces",
                  draws(world["calls"]) == [d for d in stock_draws if d[0] not in held],
                  f"{draws(world['calls'])} / {stock_draws}")
        ok &= case(f"{label}: the first person's pass draws the original's draws of its surfaces",
                   draws(first["calls"]) == [d for d in stock_draws if d[0] in held],
                   f"{draws(first['calls'])} / {stock_draws}")
        ok &= case(f"{label}: EMISSION_PASS 0 at each world draw, 1 at each first-person draw, 0 after",
                   all(c[-1] == 0 for c in world["calls"] if c[0] == "set_w")
                   and all(c[-1] == 1 for c in first["calls"] if c[0] == "set_w")
                   and run.emu.mem_read(pass_byte, 1) == b"\0")
        ok &= case(f"{label}: the memory after both passes is the original's after its call",
                   first["memory"] == stock["memory"])
        ok &= case(f"{label}: the kept registers and the stack pointer at the return the original's",
                   {r: world["end"][r] for r in KEPT + ("esp",)} == {r: stock["end"][r] for r in KEPT + ("esp",)},
                   f"{world['end']} / {stock['end']}")
        site_end = {"eax": FRAME - 0x2318, "ecx": 0x6B6B6B6B, "edx": 0x7C7C7C7C, "ebx": STAGE, "esp": SP - 12,
                "ebp": FRAME, "esi": 0x22222222, "edi": 0, "flags": 0x85}
        ok &= case(f"{label}: the first person's site leaves the registers and flags as its span does",
                   first["end"] == site_end and first["stack"][4:16] == struct.pack("<III", STAGE, 0, 1),
                   f"{first["end"]} / {site_end}")
        glass = {i for i, s in enumerate(surfaces) if s.glass}
        run = Run(built, surfaces, pass_byte)
        frame = run.resolved_frame()
        want = [[d for d in stock_draws if d[0] not in held | glass], [d for d in stock_draws if d[0] in held],
                [d for d in stock_draws if d[0] in glass - held], []]
        ok &= case(f"{label}: with a resolve, the opaque world, the first person, then the glass, each once",
                   [draws(p["calls"]) for p in frame] == want, f"{[draws(p['calls']) for p in frame]} / {want}")
        ok &= case(f"{label}: with a resolve, the memory after the frame is the original's after its call",
                   frame[-1]["memory"] == stock["memory"] and run.emu.mem_read(pass_byte, 1) == bytes([ONE_LAYER]))
        passes = {"build": (world, first)}
        if other is not None:
            run = Run(other, surfaces)
            then = run.world_pass(), run.first_person_pass()
            passes["other"] = then
            for name, mine, theirs in (("world's", world, then[0]), ("first person's", first, then[1])):
                for key in ("calls", "exits", "end", "stack"):
                    ok &= case(f"{label}: the {name} pass's {key} as the other build's",
                               [c[:-1] if c[0] == "set_w" else c for c in mine[key]] == theirs[key]
                               if key == "calls" else mine[key] == theirs[key],
                               f"{mine[key]} / {theirs[key]}" if key != "calls" else "")
            ok &= case(f"{label}: the memory after both passes as the other build's",
                       first["memory"] == then[1]["memory"])
        steps[label] = (len(surfaces), stock, passes)
        print(f"  {'ok' if ok else 'FAIL'}  {label}: {len(surfaces)} entries, {len(stock_draws)} drawn by the "
              f"original, {sum(d[0] not in held for d in stock_draws)} in the world's pass and "
              f"{sum(d[0] in held for d in stock_draws)} in the first person's; with a resolve "
              f"{' + '.join(str(len(w)) for w in want)}")

    (n, stock, passes), (_, stock0, passes0) = steps[LISTS[-1][0]], steps[LISTS[0][0]]
    print(f"instructions an entry, {n} entries ({LISTS[-1][0]}), each stubbed call one:")
    print(f"  original, its one call: {(stock['steps'] - stock0['steps']) / n:.1f}")
    for name, (world, first) in passes.items():
        (world0, first0) = passes0[name]
        print(f"  {name}: world's pass {(world['steps'] - world0['steps']) / n:.1f} "
              f"(arena {(world['arena'] - world0['arena']) / n:.1f}), first person's pass "
              f"{(first['steps'] - first0['steps']) / n:.1f} (arena {(first['arena'] - first0['arena']) / n:.1f})")
    if failed:
        raise SystemExit(f"patch 385: {failed} failed")
    print(f"patch 385: {len(LISTS)} lists, each surface's emission drawn once, in its own pass, in the original's "
          f"order; the memory after the frame's two calls the original's after its one"
          + ("; every call, register and flag at the loop's exits the other build's" if other else ""))


if __name__ == "__main__":
    main()
