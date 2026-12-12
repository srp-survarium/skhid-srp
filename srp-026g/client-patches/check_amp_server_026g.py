#!/usr/bin/env python3
"""Patch 376 (no Scaleform AMP server) in Unicorn, the original exe beside the build.

Usage: python check_amp_server_026g.py <original survarium.exe>

Runs the end of GFx's System::Init (0x505802), the static's exit handler
(0x86EF50), present's call of AdvanceFrame (0x2AF0F1..0x2AF0FF) and the
movie's question before it registers (IsEnabled, slot +38h). Only
AMP::Server::Init (0x542600, the original's way) and the CRT's atexit
(0x421D91) are stubs.
"""
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_ESP

import patch_026g as patch
from check_memory_defaults_026g import Machine, STACK, STOP

SERVER_INIT, ATEXIT, GET_INSTANCE = 0x542600, 0x421D91, 0x50E9C0
SINGLETON, NULL_SERVER, NULL_VTABLE, ABSTRACT_VTABLE = 0xAF3128, 0xAF312C, 0x8BDD30, 0x8BDC40
EXIT_HANDLER = 0x86EF50


def call(machine, begin, *arguments):
    """Runs from `begin` until it returns to STOP; the bytes its ret popped."""
    uc = machine.uc
    sp = STACK - 4 * len(arguments) - 4
    machine.word(sp, STOP)
    for index, value in enumerate(arguments):
        machine.word(sp + 4 + 4 * index, value)
    uc.reg_write(UC_X86_REG_ESP, sp)
    machine.run(begin, STOP)
    return uc.reg_read(UC_X86_REG_ESP) - sp - 4


def started(data):
    machine, seen = Machine(data), []

    def visit(uc, address, _size, _context):
        if address == SERVER_INIT:
            seen.append("server")
            machine.returned(0)
        elif address == ATEXIT:
            seen.append(machine.read(uc.reg_read(UC_X86_REG_ESP) + 4))
            machine.returned(0)

    machine.uc.hook_add(UC_HOOK_CODE, visit)
    assert call(machine, 0x505802) == 0
    return machine, seen


def main():
    stock = Path(sys.argv[1]).read_bytes()
    built, _ = patch.build(stock, 'section', Path(patch.default_bin('section')).read_bytes(),
                           late_join=Path(patch.late_join_bin()).read_bytes())

    machine, seen = started(stock)
    assert seen == ["server"] and machine.read(SINGLETON) == 0

    machine, seen = started(built)
    assert seen == [EXIT_HANDLER], seen
    assert machine.read(SINGLETON) == NULL_SERVER and machine.read(NULL_SERVER) == NULL_VTABLE
    # The handler leaves the null server's vtable; the original's makes it the abstract base's.
    assert call(machine, EXIT_HANDLER) == 0 and machine.read(NULL_SERVER) == NULL_VTABLE
    original = Machine(stock)
    assert call(original, EXIT_HANDLER) == 0 and original.read(NULL_SERVER) == ABSTRACT_VTABLE
    # present: GetInstance, then slot +4 (a ret) with the stack as it was; no second atexit.
    uc = machine.uc
    uc.reg_write(UC_X86_REG_ESP, STACK)
    machine.run(0x2AF0F1, 0x2AF0FF)
    assert uc.reg_read(UC_X86_REG_ESP) == STACK and uc.reg_read(UC_X86_REG_ECX) == NULL_SERVER
    assert seen == [EXIT_HANDLER]
    # A new movie asks IsEnabled (0x520635): no, so it never registers (AddMovie, slot +90h, pops 4).
    uc.reg_write(UC_X86_REG_EAX, 0xFFFFFFFF)
    uc.reg_write(UC_X86_REG_ECX, NULL_SERVER)
    assert call(machine, machine.read(NULL_VTABLE + 0x38)) == 0 and uc.reg_read(UC_X86_REG_EAX) & 0xFF == 0
    assert call(machine, machine.read(NULL_VTABLE + 0x90), 0x1234) == 4
    print('PASS: no server made at System::Init; the null server answers present and a new movie, '
          'and keeps its vtable past the exit handler')


if __name__ == '__main__':
    main()
