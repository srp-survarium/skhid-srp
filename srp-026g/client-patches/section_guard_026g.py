#!/usr/bin/env python3
"""The section guard of the Unicorn checks: nothing is written into a section
that is not writable, and nothing is run in one that is not executable.

No section of the exe is both writable and executable (patch_026g.py
refuse_writable_code): the arena's code blocks (their .text and .rodata) are
`.srpx`, read and execute, its data and state blocks `.srpxd`, read and
write. In the game a write into `.srpx` (a constant the game caches into, a
static without interior mutability handed to it) is an access violation, and
so is a jump into `.srpxd`. The checks map every section readable, writable
and executable, so they run clean over both. With the guard, every `Uc` made
watches the sections of the exe this tree builds (where the check loads the
image: two checks also run it 1 MiB higher, rebased):

- a write of the emulated code into a section without IMAGE_SCN_MEM_WRITE
  (the game's .text and .rdata, `.srp`, `.srpc`, `.srpx`);
- a write of the check's own stubs there while the emulator runs (a stub
  that stands for a game function writes where the game would);
- an instruction run in a section of ours without IMAGE_SCN_MEM_EXECUTE
  (`.srpd`, `.srpxd`).

    python section_guard_026g.py check_<patch>_026g.py <original survarium.exe> [its other arguments]

runs the check with the guard and fails (exit 1) when the check fails or the
guard saw anything. What it rightly sees: code that makes a page writable
first (VirtualProtect, which a check stubs), all of it vostok/hook.rs's and in
the game's .text: the hooks installed on demand (the memory profile's gates,
the lobby's timing) and the processor variants' jumps. Read those lines;
anything else is a fault in the game.

Requires Python `unicorn`.
"""
import os
import runpy
import sys

import unicorn

import patch_026g as base

IMAGE_SCN_MEM_EXECUTE, IMAGE_SCN_MEM_WRITE = 0x20000000, 0x80000000

READ_ONLY = []          # (lo, hi, section) of the sections that are not writable
NOT_CODE = []           # (lo, hi, section) of our sections that are not executable
WRITTEN = {}            # (section, who, the writer's EIP or None) -> [the first address, count]
RUN = {}                # (section, address) -> count
# (addresses as the image has them: less the machine's shift when it runs the image rebased)
_TEXT = []              # the VA of .text and its first bytes, in the built exe and in the original
_installed = []


def layout(original):
    """The sections of the exe this tree builds from `original`."""
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    for name, rva, vsize, raw, rsize, flags in base.Headers(built).sections(built):
        name = name.rstrip(b"\0").decode()
        if name == ".text":
            _TEXT.extend((base.IMAGE_BASE + rva, bytes(built[raw:raw + 64]), bytes(original[raw:raw + 64])))
        span = (base.IMAGE_BASE + rva, base.IMAGE_BASE + rva + ((max(vsize, rsize) + 0xFFF) & ~0xFFF), name)
        if not flags & IMAGE_SCN_MEM_WRITE:
            READ_ONLY.append(span)
        if not flags & IMAGE_SCN_MEM_EXECUTE and name.startswith(".srp"):
            NOT_CODE.append(span)


def _section(spans, address):
    return next((name for lo, hi, name in spans if lo <= address < hi), None)


def _note(who, address, eip):
    section = _section(READ_ONLY, address)
    if section is not None:
        WRITTEN.setdefault((section, who, eip), [address, 0])[1] += 1


def _write(uc, access, address, size, value, shift):
    _note("the emulated code", address - shift, uc.reg_read(unicorn.x86_const.UC_X86_REG_EIP) - shift)


def _code(uc, address, size, shift):
    key = (_section(NOT_CODE, address - shift), address - shift)
    RUN[key] = RUN.get(key, 0) + 1


def install(original):
    """Every `unicorn.Uc` made from now on is guarded (idempotent)."""
    if _installed:
        return
    layout(original)
    start, write = unicorn.Uc.emu_start, unicorn.Uc.mem_write
    running = []                    # the machines running now

    def guarded_start(self, *args, **kwargs):
        if not getattr(self, "_guard_on", False):      # watched from its first run: the image is loaded by then
            self._guard_on = True
            shift = getattr(self, "_guard_shift", 0)
            for lo, hi, _ in READ_ONLY:
                self.hook_add(unicorn.UC_HOOK_MEM_WRITE, _write, shift, lo + shift, hi + shift - 1)
            for lo, hi, _ in NOT_CODE:
                self.hook_add(unicorn.UC_HOOK_CODE, _code, shift, lo + shift, hi + shift - 1)
        running.append(self)
        try:
            return start(self, *args, **kwargs)
        finally:
            running.pop()

    def guarded_write(self, address, data):
        if running:                                    # a stub, standing for the game
            _note("a stub of the check", address - getattr(self, "_guard_shift", 0), None)
        elif bytes(data[:64]) in _TEXT[1:]:            # the check loads .text: where this machine has the image
            self._guard_shift = address - _TEXT[0]
        return write(self, address, data)

    unicorn.Uc.emu_start, unicorn.Uc.mem_write = guarded_start, guarded_write
    _installed.append(True)


def report(say):
    """Through `say(ok, text)`: what was written into a read-only section and
    what was run in a section that is no code; how many of them."""
    say(not WRITTEN, "nothing was written into a section that is not writable ("
        + ", ".join(name for _, _, name in READ_ONLY) + ")"
        + "".join(f"\n          {section}: {who}" + (f" at {eip:#x}" if eip is not None else "")
                  + f" wrote {first:#x} (x{count})" for (section, who, eip), (first, count) in sorted(
                      WRITTEN.items(), key=lambda item: (item[0][0], item[0][1], item[0][2] or 0))))
    say(not RUN, "nothing was run in a section of ours that is not executable ("
        + ", ".join(name for _, _, name in NOT_CODE) + ")"
        + "".join(f"\n          {section}: {address:#x} (x{count})" for (section, address), count in sorted(RUN.items())))
    return len(WRITTEN) + len(RUN)


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    check = os.path.abspath(sys.argv[1])
    install(open(sys.argv[2], "rb").read())
    sys.argv = [check] + sys.argv[2:]
    sys.path.insert(0, os.path.dirname(check))
    code = 0
    try:
        runpy.run_path(check, run_name="__main__")
    except SystemExit as stop:
        if isinstance(stop.code, str):
            print(stop.code, file=sys.stderr)          # the check's own last line
        code = stop.code if isinstance(stop.code, int) else (0 if stop.code is None else 1)
    seen = report(lambda ok, text: print(f"  {'ok' if ok else 'FAIL'}  {text}"))
    sys.exit(1 if code or seen else 0)


if __name__ == "__main__":
    main()
