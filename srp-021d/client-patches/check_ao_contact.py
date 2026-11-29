#!/usr/bin/env python3
"""Run patch 6, the contact ambient occlusion (README.md, 6), in the patched exe beside the original.

    python check_ao_contact.py <original survarium.exe>

Requires Python `unicorn`. Builds the patched image in memory with patch.py's tables (the sites
and the names are checked against the original bytes there), then runs
effect_ssao_accumulation::compile (0x13DF42) in both over a made-up effect compiler: every
effect_compiler call it makes returns at once with its own stack cleanup (each callee's `ret`
is checked in the image), and the call and its stack arguments are written down.

- Both make the same calls with the same arguments, in the same order, but for the pixel shader
  each begin_pass names (its fourth argument): `ssao_accumulation` and `ssao_accumulation_hq` in
  the original, `ssao_contact` and `ssao_contact_hq` in the patched exe, read as C strings from
  the image.
- Both techniques bind t_normal ($user$normal) in both exes: the contact program's normal is
  there at r_ambient_occlusion_quality 1 too.
- The new names sit in .rdata's raw data past its virtual size, where the loader maps the file's
  bytes as it does for the upload code in .text's (patches 2 and 3); a base relocation covers
  each patched imm32, so the names move with the image.
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_EIP, UC_X86_REG_EBP

import patch as base

COMPILE, COMPILE_SIZE = 0x13DF42, 0x238
# effect_compiler's calls from the compile: (name, its `ret` and the bytes it pops)
CALLEES = {
    0x27994D: ("begin_technique", 0x27996C, 0),
    0x279466: ("begin_pass", 0x2796D0, 0x20),
    0x278D0C: ("set_depth", 0x278D4F, 8),
    0x278DCB: ("set_alpha_blend", 0x278E21, 0x18),
    0x278E24: ("set_texture", 0x279154, 0x1C),
    0x279219: ("color_write_enable", 0x279259, 8),
    0x27974C: ("end_pass", 0x27994A, 4),
    0x27996D: ("end_technique", 0x2799EF, 0),
    0x278D52: ("set_stencil", 0x278DC8, 0x1C),
}
STACK, COMPILER, RETURN = 0x20000000, 0x30000000, 0x31000000
SP = STACK + 0x8000


def sections(data):
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count = struct.unpack_from("<H", data, pe + 6)[0]
    at = pe + 24 + struct.unpack_from("<H", data, pe + 20)[0]
    for i in range(count):
        name, vsize, rva, raw_size, raw = struct.unpack_from("<8sIIII", data, at + 40 * i)
        yield name.rstrip(b"\0").decode(), base.IMAGE_BASE + rva, vsize, raw, raw_size


def relocated(data):
    """The VAs the base relocations name."""
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    rva, size = struct.unpack_from("<II", data, pe + 24 + 136)
    at = next(raw + rva + base.IMAGE_BASE - va for _, va, vs, raw, rs in sections(data)
              if va <= rva + base.IMAGE_BASE < va + rs)
    out, end = set(), at + size
    while at < end:
        page, block = struct.unpack_from("<II", data, at)
        for k in range(8, block, 2):
            entry = struct.unpack_from("<H", data, at + k)[0]
            if entry >> 12 == 3:
                out.add(base.IMAGE_BASE + page + (entry & 0xFFF))
        at += block
    return out


def c_string(uc, va):
    s = bytes(uc.mem_read(va, 64))
    return s[:s.index(b"\0")].decode()


def run(data):
    uc = Uc(UC_ARCH_X86, UC_MODE_32)
    for _, va, vsize, raw, raw_size in sections(data):
        size = (max(vsize, raw_size) + 0xFFF) & ~0xFFF
        uc.mem_map(va, size, UC_PROT_ALL)
        uc.mem_write(va, bytes(data[raw:raw + raw_size]))
    uc.mem_map(STACK, 0x10000, UC_PROT_ALL)
    uc.mem_map(COMPILER, 0x1000, UC_PROT_ALL)
    uc.mem_map(RETURN, 0x1000, UC_PROT_ALL)
    for va, (name, ret, popped) in CALLEES.items():
        expected = b"\xc3" if popped == 0 else b"\xc2" + struct.pack("<H", popped)
        if bytes(uc.mem_read(ret, len(expected))) != expected:
            sys.exit(f"{name} {va:#x}: no ret {popped} at {ret:#x}")
    calls = []

    def code(uc, address, size, _):
        if address == RETURN:
            uc.emu_stop()
        elif address in CALLEES:
            name, _, popped = CALLEES[address]
            esp = uc.reg_read(UC_X86_REG_ESP)
            back, *args = struct.unpack("<%dI" % (1 + popped // 4), bytes(uc.mem_read(esp, 4 + popped)))
            calls.append((name, tuple(args)))
            uc.reg_write(UC_X86_REG_EAX, COMPILER)
            uc.reg_write(UC_X86_REG_ESP, esp + 4 + popped)
            uc.reg_write(UC_X86_REG_EIP, back)
        elif not COMPILE <= address < COMPILE + COMPILE_SIZE:
            sys.exit(f"the compile left for {address:#x}")

    uc.hook_add(UC_HOOK_CODE, code)
    # compile(effect_compiler&, ...): ret 0xc; esi = [ebp+8]
    uc.mem_write(SP, struct.pack("<IIII", RETURN, COMPILER, 0, 0))
    uc.reg_write(UC_X86_REG_ESP, SP)
    uc.reg_write(UC_X86_REG_EBP, SP + 0x100)
    uc.reg_write(UC_X86_REG_ESI, 0)
    uc.emu_start(COMPILE, RETURN, count=100000)
    if uc.reg_read(UC_X86_REG_ESP) != SP + 4 + 12:
        sys.exit("the compile did not return with its own stack cleanup")
    shaders = [c_string(uc, args[3]) for name, args in calls if name == "begin_pass"]
    textures = [[c_string(uc, args[1]) for name, args in calls[i:j] if name == "set_texture"]
                for i, j in technique_spans(calls)]
    return calls, shaders, textures


def technique_spans(calls):
    starts = [i for i, (name, _) in enumerate(calls) if name == "begin_technique"]
    return list(zip(starts, starts[1:] + [len(calls)]))


def main():
    original = bytearray(open(sys.argv[1], "rb").read())
    patched = bytearray(original)
    base.patch(patched, base.AO_NAMES_VA, bytes(len(base.AO_NAMES)), base.AO_NAMES)
    for va, before, after in base.AO_SITES:
        base.patch(patched, va, before, after)
    relocs = relocated(original)
    for va, _, _ in base.AO_SITES:
        if va + 1 not in relocs:
            sys.exit(f"{va + 1:#x}: no base relocation under the imm32")
    rdata = next(s for s in sections(original) if s[0] == ".rdata")
    if not rdata[1] + rdata[2] <= base.AO_NAMES_VA and base.AO_NAMES_VA + len(base.AO_NAMES) <= rdata[1] + rdata[4]:
        sys.exit("the names are not in .rdata's raw padding")

    calls_o, shaders_o, textures_o = run(original)
    calls_p, shaders_p, textures_p = run(patched)
    print(f"original: {len(calls_o)} calls, pixel shaders {shaders_o}")
    print(f"patched:  {len(calls_p)} calls, pixel shaders {shaders_p}")
    ok = shaders_o == ["ssao_accumulation", "ssao_accumulation_hq"] and \
        shaders_p == ["ssao_contact", "ssao_contact_hq"]
    differ = [(a, b) for a, b in zip(calls_o, calls_p) if a != b]
    same = len(calls_o) == len(calls_p) and all(
        a[0] == b[0] == "begin_pass" and a[1][:3] == b[1][:3] and a[1][4:] == b[1][4:] for a, b in differ)
    print(f"calls that differ: {len(differ)} (begin_pass's pixel shader only: {same})")
    for k, texture in enumerate(textures_p):
        print(f"technique {k} binds {', '.join(texture)}")
    normals = all("t_normal" in t for t in textures_o) and textures_o == textures_p and len(textures_p) == 2
    print(f"t_normal in both techniques, both exes: {normals}")
    if not (ok and same and normals and len(differ) == 2):
        sys.exit("FAIL")
    print("OK")


if __name__ == "__main__":
    main()
