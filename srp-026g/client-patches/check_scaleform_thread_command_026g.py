"""Exercise publication, execution and disposal of the native Scaleform callback."""
import os
from pathlib import Path
import struct
import sys

from unicorn import UC_HOOK_CODE
from unicorn import x86_const as x

os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
from check_fov_026g import RETURN, STACK, THIS, base, image

# The image's own allocator call, channel push, thread-name lookup and
# kernel32 interlocked import are the boundaries of the emulated renderer.
SUBMIT, PUSH, RELEASE = 0x1FD50, 0x1F2C0, 0x505CB0
RENDERER = 0x24000000
COMMAND, VTABLE, ALLOCATOR_VTABLE = THIS, THIS + 0x20, THIS + 0x40
NODE, COPY = THIS + 0x100, THIS + 0x200
ALLOCATE, EXECUTE, DESTROY, XADD = (RETURN + n for n in (16, 32, 48, 64))
SAVED = (x.UC_X86_REG_EBX, x.UC_X86_REG_ESI, x.UC_X86_REG_EDI, x.UC_X86_REG_EBP)


class Queue:
    def __init__(self, data):
        self.cpu = cpu = image(data)
        cpu.mem_map(RENDERER + 0x200000, 4096)
        self.word(RENDERER + 0x200040, ALLOCATOR_VTABLE)
        self.word(ALLOCATOR_VTABLE + 16, ALLOCATE)
        self.word(COMMAND, VTABLE)
        self.word(VTABLE, DESTROY)
        self.word(VTABLE + 4, EXECUTE)
        # Labels for the emulated heap allocator, command methods and Win32.
        cpu.mem_write(ALLOCATE, b'\xc2\x14\x00')
        cpu.mem_write(EXECUTE, b'\xc3')
        cpu.mem_write(DESTROY, b'\xc2\x04\x00')
        cpu.mem_write(0x420789, b'\xc3')
        cpu.mem_write(PUSH, b'\xc3')
        self.word(0x870094, XADD)
        # InterlockedExchangeAdd(address, delta): return the previous value.
        cpu.mem_write(XADD, bytes.fromhex("8b542404 8b442408 f00fc102 c20800"))
        for hook in (ALLOCATE, PUSH, EXECUTE, DESTROY):
            cpu.hook_add(UC_HOOK_CODE, self.observe, begin=hook, end=hook)
        self.published = []
        self.events = []

    def word(self, address, value):
        self.cpu.mem_write(address, struct.pack("<I", value))

    def read(self, address):
        return struct.unpack("<I", self.cpu.mem_read(address, 4))[0]

    def observe(self, cpu, address, size, user):
        obj = cpu.reg_read(x.UC_X86_REG_ECX)
        if address == ALLOCATE:
            assert self.read(cpu.reg_read(x.UC_X86_REG_ESP) + 4) == 0x98
            cpu.reg_write(x.UC_X86_REG_EAX, self.allocation)
        elif address == PUSH:
            self.published.append((obj, self.read(COMMAND + 4)))
        else:
            assert obj == COMMAND
            self.events.append((address, self.read(COMMAND + 4)))

    def call(self, address, obj=0, args=(), *, pops=None, esi=None):
        sp = STACK + 0x8000
        cpu = self.cpu
        for i, word in enumerate((RETURN, *args)):
            self.word(sp + i * 4, word)
        cpu.reg_write(x.UC_X86_REG_ESP, sp)
        cpu.reg_write(x.UC_X86_REG_ECX, obj)
        saved = [0x12340000 + i for i in range(len(SAVED))]
        if esi is not None:
            saved[1] = esi
        for reg, value in zip(SAVED, saved):
            cpu.reg_write(reg, value)
        cpu.emu_start(address, RETURN, count=2000)
        assert cpu.reg_read(x.UC_X86_REG_EIP) == RETURN
        assert cpu.reg_read(x.UC_X86_REG_ESP) == sp + 4 + (len(args) * 4 if pops is None else pops)
        assert [cpu.reg_read(r) for r in SAVED] == saved

    def submit(self, node):
        self.allocation = node
        self.call(SUBMIT, args=(RENDERER, COMMAND))

    def virtual(self, node, slot, *args):
        self.call(self.read(self.read(node) + slot), node, args)


def check(original, patched):
    stock = Queue(original)
    stock.word(COMMAND + 4, 1)
    stock.submit(NODE)
    assert stock.published == [(NODE, 1)]  # the original borrows the issuer's reference

    q = Queue(patched)
    for execute in (True, False):
        q.word(COMMAND + 4, 1)
        q.submit(0)
        q.submit(NODE)
        assert q.published == [(0, 1), (NODE, 2)]
        q.call(RELEASE, COMMAND)          # issuer unloads its movie
        assert q.read(COMMAND + 4) == 1
        if execute:
            q.virtual(NODE, 0)
        q.virtual(NODE, 8, 0)             # scalar deleting destructor, caller owns storage
        assert q.events == ([(EXECUTE, 1)] if execute else []) + [(DESTROY, 0)]
        q.events.clear()
        q.published.clear()

    # Two pending submissions and a copy of one boost::function. Each holds one
    # reference. Boost's move operation transfers the copy's binding unchanged.
    q.word(COMMAND + 4, 1)
    q.submit(NODE)
    q.submit(COPY)
    q.call(0x28F040, NODE + 0x58, esi=THIS + 0x300)  # native function copy
    assert q.published == [(NODE, 2), (COPY, 3)] and q.read(COMMAND + 4) == 4
    manager = q.read(q.read(THIS + 0x300))
    q.call(manager, args=(THIS + 0x308, THIS + 0x348, 1), pops=0)
    assert q.cpu.mem_read(THIS + 0x348, 12) == q.cpu.mem_read(NODE + 0x60, 12)
    assert q.read(COMMAND + 4) == 4
    q.call(RELEASE, COMMAND)
    q.virtual(COPY, 8, 0)
    q.virtual(NODE, 0)
    q.virtual(NODE, 8, 0)
    q.call(manager, args=(THIS + 0x348, THIS + 0x348, 2), pops=0)
    assert q.events == [(EXECUTE, 2), (DESTROY, 0)]


if __name__ == "__main__":
    original = Path(sys.argv[1]).read_bytes()
    patched, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(),
                            None, Path(base.late_join_bin()).read_bytes())
    check(original, patched)
    print("Scaleform queue ownership passed for publication, execution, cancellation, allocation failure, clone and move")
