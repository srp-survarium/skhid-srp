#!/usr/bin/env python3
"""The 0.100b exe patch ao_contact (README.md section 4): apply it, or check it in Unicorn.

    python ao_contact_0100b.py apply <stock survarium.exe> <patched exe out>
    python ao_contact_0100b.py check <stock survarium.exe>

The patch is the four `ao_contact_*` pairs of ../../resources/patches (each `<name>_og.asm` and
`<name>_patch.asm`, its file offset on the first line: the format scripts/nasm-decompiler applies
on Windows). This script assembles them with `nasm` (PATH or $NASM), checks every original against
the stock exe byte for byte, and writes nothing over a byte it did not check.

`check` (needs Python `unicorn`) also:

- checks that the patched exe differs from the stock one only in the four ranges, that the new name
  lies inside .rdata's new VirtualSize and before .data, and that both pushes keep their base
  relocations (the image can still be loaded elsewhere);
- runs effect_ssao_accumulation::compile (0x7BE840) of both exes in Unicorn with every engine call
  it makes stubbed (each stub pops the arguments its call site pushes; the stack must come back
  where it was) and records what it asks for: both techniques' pixel shader (stock
  "ssao_accumulation", patched "ssao_contact"), their vertex shader ("post_process0") and every
  texture binding, which must be the same in both exes and include t_normal = $user$normal and
  t_position = $user$position in each technique.
"""
import hashlib
import os
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
PATCHES = HERE.parents[1] / 'resources' / 'patches'
NAMES = ('ao_contact_rdata_size', 'ao_contact_name', 'ao_contact_pass0', 'ao_contact_pass1')
STOCK_SHA256 = '6cde21fac0fc508c140814c83d8a9d0158c0bff8f99c322cd7454c3d3103f737'
IMAGE_BASE = 0x10000
NEW_NAME_VA, NEW_NAME = 0x9A9E10, b'ssao_contact\0'
PUSH_SITES = (0x7BE85B, 0x7BE942)

# effect_ssao_accumulation::compile and the engine calls it makes, with the arguments each call
# site pushes (the callee pops them, LTCG's convention here; tools/re-kit/v0100b/abi.tsv) or None for a
# caller-cleaned call.
COMPILE, COMPILE_SAVED, COMPILE_RESTORE = 0x7BE840, 0x7BE84F, 0x7BEA22
CALLS = {
    0x7A66C0: ('begin_technique', 0),
    0x7A6100: ('begin_pass', 5),      # (compiler, vs, NULL, ps, &configuration)
    0x7A5F10: ('set_alpha_blend', 6),
    0x7A6C70: ('set_texture', 4),     # (compiler, name, target, 0), eax -1
    0x7A68F0: ('end_pass', 1),
    0x7A6B70: ('end_technique', 0),
    0x7A5F80: ('set_stencil', 6),
    0x4E050: ('command_line::iterate_keys', None),  # cdecl, 1 argument: a key's first use
}


def assemble(path):
    nasm = os.environ.get('NASM', 'nasm')
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / 'out.bin'
        subprocess.run([nasm, '-f', 'bin', str(path), '-o', str(out)], check=True)
        return out.read_bytes()


def offset_of(path):
    first = path.read_text().splitlines()[0]
    prefix = '; rip = 0x'
    if not first.startswith(prefix):
        raise SystemExit(f'{path}: the first line is not "{prefix}<file offset>"')
    return int(first[len(prefix):], 16)


def pairs():
    for name in NAMES:
        og, patch = PATCHES / f'{name}_og.asm', PATCHES / f'{name}_patch.asm'
        at = offset_of(patch)
        if offset_of(og) != at:
            raise SystemExit(f'{name}: the original and the patch name different offsets')
        old, new = assemble(og), assemble(patch)
        if len(old) != len(new):
            raise SystemExit(f'{name}: {len(old)} original bytes, {len(new)} patched')
        yield name, at, old, new


def patched(stock):
    if hashlib.sha256(stock).hexdigest() != STOCK_SHA256:
        raise SystemExit('not the stock 0.100b survarium.exe (sha256 ' + STOCK_SHA256 + ')')
    out = bytearray(stock)
    ranges = []
    for name, at, old, new in pairs():
        if stock[at:at + len(old)] != old:
            raise SystemExit(f'{name}: the exe has {stock[at:at + len(old)].hex()} at 0x{at:x}, not {old.hex()}')
        out[at:at + len(new)] = new
        ranges.append((at, at + len(new)))
    return bytes(out), ranges


class Pe:
    def __init__(self, data):
        self.data = data
        pe = struct.unpack_from('<I', data, 0x3C)[0]
        count, optional = struct.unpack_from('<H', data, pe + 6)[0], struct.unpack_from('<H', data, pe + 20)[0]
        self.base = struct.unpack_from('<I', data, pe + 24 + 28)[0]
        self.sections = {}
        for i in range(count):
            at = pe + 24 + optional + 40 * i
            name = data[at:at + 8].rstrip(b'\0').decode()
            vsize, rva, rsize, raw = struct.unpack_from('<IIII', data, at + 8)
            self.sections[name] = (rva, vsize, raw, rsize)

    def file_offset(self, va):
        rva = va - self.base
        for rva0, vsize, raw, rsize in self.sections.values():
            if rva0 <= rva < rva0 + max(vsize, rsize):
                return raw + rva - rva0
        raise ValueError(hex(va))

    def relocations(self):
        rva0, vsize, raw, _ = self.sections['.reloc']
        block, at, out = self.data[raw:raw + vsize], 0, set()
        while at + 8 <= len(block):
            page, size = struct.unpack_from('<II', block, at)
            if size < 8:
                break
            for j in range((size - 8) // 2):
                entry = struct.unpack_from('<H', block, at + 8 + 2 * j)[0]
                if entry >> 12 == 3:
                    out.add(self.base + page + (entry & 0xFFF))
            at += size
        return out


def check_image(stock, exe, ranges):
    differs = [i for i in range(len(stock)) if stock[i] != exe[i]] if len(stock) == len(exe) else None
    assert differs is not None, 'the size changed'
    assert all(any(a <= i < b for a, b in ranges) for i in differs), 'a byte outside the patch changed'
    pe = Pe(exe)
    assert pe.base == IMAGE_BASE
    rva, vsize, raw, rsize = pe.sections['.rdata']
    end = NEW_NAME_VA - IMAGE_BASE + len(NEW_NAME)
    assert rva <= NEW_NAME_VA - IMAGE_BASE and end <= rva + vsize <= rva + rsize, '.rdata does not cover the name'
    assert rva + vsize <= pe.sections['.data'][0], '.rdata runs into .data'
    at = pe.file_offset(NEW_NAME_VA)
    assert exe[at:at + len(NEW_NAME)] == NEW_NAME
    relocs = pe.relocations()
    for site in PUSH_SITES:
        at = pe.file_offset(site)
        assert exe[at] == 0x68 and struct.unpack_from('<I', exe, at + 1)[0] == NEW_NAME_VA, hex(site)
        assert site + 1 in relocs, f'no relocation at 0x{site + 1:x}'
    print(f'image: {len(differs)} bytes differ, all inside the {len(ranges)} patch ranges; '
          f'.rdata VirtualSize 0x{vsize:x}; both pushes relocated')


def run_compile(exe):
    from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
    from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EIP, UC_X86_REG_ESP

    pe = Pe(exe)
    uc = Uc(UC_ARCH_X86, UC_MODE_32)
    for rva, vsize, raw, rsize in pe.sections.values():
        size = (max(vsize, rsize) + 0xFFF) & ~0xFFF
        uc.mem_map(pe.base + rva, size, UC_PROT_ALL)
        uc.mem_write(pe.base + rva, exe[raw:raw + min(rsize, size)])
    compiler, stack, done = 0x30000000, 0x21000000, 0x31000000
    uc.mem_map(compiler, 0x10000, UC_PROT_ALL)
    uc.mem_map(stack, 0x10000, UC_PROT_ALL)
    uc.mem_map(done, 0x1000, UC_PROT_ALL)
    esp = stack + 0x8000
    uc.mem_write(esp, struct.pack('<III', done, compiler, 0))   # return, compiler, custom_config
    uc.reg_write(UC_X86_REG_ESP, esp)

    def string(va):
        s = uc.mem_read(va, 128) if va else b''
        return bytes(s).split(b'\0')[0].decode() if va else None

    calls, depth = [], {}

    def hook(uc, address, size, _):
        if address == COMPILE_SAVED:
            depth['entry'] = uc.reg_read(UC_X86_REG_ESP)
        if address == COMPILE_RESTORE:
            depth['exit'] = uc.reg_read(UC_X86_REG_ESP)
        if address not in CALLS:
            return
        name, argc = CALLS[address]
        sp = uc.reg_read(UC_X86_REG_ESP)
        ret, *args = struct.unpack('<6I', uc.mem_read(sp, 24))
        if name == 'begin_pass':
            calls.append((name, string(args[1]), string(args[3]), sp))
        elif name == 'set_texture':
            calls.append((name, string(args[1]), string(args[2]), uc.reg_read(UC_X86_REG_EAX) & 0xFFFFFFFF))
        else:
            calls.append((name,))
        uc.reg_write(UC_X86_REG_ESP, sp + 4 + 4 * (argc or 0))
        uc.reg_write(UC_X86_REG_EIP, ret)

    uc.hook_add(UC_HOOK_CODE, hook)
    uc.emu_start(COMPILE, done, count=100000)
    assert depth.get('entry') == depth.get('exit'), f'the stubs left the stack at {depth}'
    assert uc.reg_read(UC_X86_REG_ESP) == esp + 4 + 8, 'compile did not return with ret 8'
    return calls


def check_compile(stock, exe):
    before, after = run_compile(stock), run_compile(exe)
    passes = lambda calls: [c for c in calls if c[0] == 'begin_pass']
    textures = lambda calls: [c for c in calls if c[0] == 'set_texture']
    assert [c[0] for c in before] == [c[0] for c in after], 'the call sequence changed'
    assert textures(before) == textures(after), 'the texture bindings changed'
    old, new = passes(before), passes(after)
    assert [p[2] for p in old] == ['ssao_accumulation'] * 2, old
    assert [p[2] for p in new] == ['ssao_contact'] * 2, new
    assert [p[1] for p in new] == ['post_process0'] * 2 and old[0][3] == old[1][3] == new[0][3] == new[1][3]
    bound = textures(after)
    assert len(bound) == 8
    for technique in (bound[:4], bound[4:]):
        pairs_ = {(c[1], c[2]) for c in technique}
        assert ('t_normal', '$user$normal') in pairs_ and ('t_position', '$user$position') in pairs_, technique
        assert all(c[3] == 0xFFFFFFFF for c in technique)
    print('compile: 2 techniques, pixel shader ssao_accumulation -> ssao_contact, vertex shader post_process0, '
          'textures ' + ', '.join(f'{c[1]}={c[2]}' for c in bound[:4]) + ' (both techniques, both exes), stack balanced')


def main():
    if len(sys.argv) < 3 or sys.argv[1] not in ('apply', 'check') or (sys.argv[1] == 'apply') != (len(sys.argv) == 4):
        raise SystemExit(__doc__)
    stock = Path(sys.argv[2]).read_bytes()
    exe, ranges = patched(stock)
    if sys.argv[1] == 'apply':
        out = Path(sys.argv[3])
        if out.exists():
            raise SystemExit(f'{out} is there already; never overwritten')
        out.write_bytes(exe)
        print(f'{out}: sha256 {hashlib.sha256(exe).hexdigest()}')
        return
    check_image(stock, exe, ranges)
    check_compile(stock, exe)
    print(f'ao_contact: ok (patched sha256 {hashlib.sha256(exe).hexdigest()})')


if __name__ == '__main__':
    main()
