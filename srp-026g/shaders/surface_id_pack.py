#!/usr/bin/env python3
"""Give every G-buffer pixel program a fourth output: the record of the triangle it draws (#4567, #4569).

    surface_id_pack.py <stock resources.db> <content packs folder> <new pack folder> [--listings N]

Every installed program of FAMILIES, as the packs of LAYERS leave it, gets

    input signature    SV_PrimitiveID, uint, .x of the register after its last one (vN)
    output signature   SV_Target3, uint, .x of o3
    declarations       dcl_resource_buffer (uint,uint,uint,uint) t126
                       dcl_input_ps_sgv constant vN.x, primitive_id
                       dcl_output o3.x
    before each ret    ld o3.x, vN.xxxx, t126.xyzw

so a pixel's record is the exe's buffer at slot 126 read at the triangle's number, and 0 where
the exe binds nothing there. The buffer is declared in the code alone: the engine builds a
program's texture and constant tables from the reflection, which stays as it was. Every other
declaration and instruction stays where it was, token for token; no temporary is used. A
discarded pixel writes nothing and needs nothing.

The signature rows are fxc's own for `uint id : SV_PrimitiveID` and `uint id : SV_Target3`
(system value 7 and 0, component type 1, the output's never-written mask 0xE), and so are the
three declarations. Two things are not what fxc writes for the same source. It reads the buffer
into a temporary and moves that to o3 (`ld rT.xyzw, ...`, `mov o3.x, rT.x`); here the `ld`
writes o3, as the stock hiz_merge_mip.ps's does. And beside SV_IsFrontFace it packs the
triangle's number into that register's .y; here it has a register of its own.

STAT, as fxc counts (the stock programs, and a source compiled with and without the output):
  [0] instructions   + one per ret (the `ld`; declarations are not counted)
  [3] declarations   + 2 (it counts the input and output declarations, not the resource's)
`ld` is in no other count (fxc's "texture load" count [15] stays as it is with one added); fxc's
own form would add its `mov` to [19] and to [0]. The temporaries' count [1] stays.

Each result is read again and checked against its base before anything is written: the two
signatures are the base's and the two rows, the reflection is the base's bytes, the code without
the three declarations and the `ld`s is the base's token for token, one `ld` stands before each
ret and nowhere else, STAT differs in [0] and [3] alone, the container's chunks, size and
checksum hold. --listings programs (24, spread over the families and their input registers) are
then given to fxc itself (/dumpbin, which refuses a container it cannot read): its listing must
show the two signature rows, the three declarations and the `ld` before each ret, and be the
base's listing without them. Needs Wine and fxc (fxc.sh) for those. Any program refused: all are
listed by reason and nothing is written.
"""
import argparse
import collections
import json
from pathlib import Path
import sys
from typing import NamedTuple

from gbuffer_inputs import MATERIAL_PACKS, installed, sha
from post_blend_pack import HERE, STOCK_DB, dxbc_at
from recover import Db, Dxbc, Fxc

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from dxbc_checksum import checksum  # noqa: E402
from shaders import INPUT, OUTPUT, Program, dest, ins, store, string, swizzled, uint, words  # noqa: E402

# Every pixel program the G-buffer stage draws a surface's three targets with (renderer-026g.md 3.1,
# 3.4, 9.3; the two spec_aa families are patch 438's choice of the same).
FAMILIES = {'gbuffer_pass.ps': 9058, 'gbuffer_spec_aa.ps': 9058, 'gbuffer_nomaterial_pass.ps': 30,
            'terrain_gbuffer_pass.ps': 60, 'terrain_gbuffer_spec_aa.ps': 60}
# Every pack of release/content.tsv that makes or replaces a program of the families, in its order.
# glass-layer (#4569) goes at the end when it is listed: it edits the same programs, before this.
LAYERS = MATERIAL_PACKS + ('terrain-detail', 'parallax-near', 'static-detail', 'olta-coverage', 'srgb-albedo',
                           'specular-aa', 'grass-edges')
INPUTS = '3c7ef54ea29038480faf14da63a00b9216fa6b61610843e691d18b62f838d8d1'
SLOT = 126
TARGET = 3
PRIMITIVE_ID = 7  # D3D_NAME_PRIMITIVE_ID, in a signature and in a declaration alike
UINT32 = 1  # D3D_REGISTER_COMPONENT_UINT32
PS_4_0 = 0x40
INPUT_REGISTERS = 32  # D3D10_PS_INPUT_REGISTER_COUNT
CALL, CALLC, LABEL, LD, CUSTOM_DATA, RET, RETC = 4, 5, 44, 45, 53, 62, 63
RESOURCE, CONSTANT_BUFFER, SAMPLER, INPUT_PS_SGV, OUTPUT_FIRST, OUTPUT_LAST, TEMPS, GLOBAL_FLAGS = (
    88, 89, 90, 99, 101, 103, 104, 106)
BUFFER, CONSTANT = 1 << 11, 1 << 11  # a resource's dimension, an input's interpolation
PLAIN_RET = [0x0100003e]
# What fxc declares before a program's inputs.
BOUND = {GLOBAL_FLAGS, CUSTOM_DATA, CONSTANT_BUFFER, SAMPLER, RESOURCE}
INSTRUCTIONS, DECLARATIONS = 0, 3  # STAT


class Element(NamedTuple):
    """A signature's row."""
    name: str
    index: int
    system: int
    kind: int
    register: int
    mask: int
    used: int  # an input's components read, an output's never written


def number(register):
    return Element('SV_PrimitiveID', 0, PRIMITIVE_ID, UINT32, register, 1, 1)


RECORD = Element('SV_Target', TARGET, 0, UINT32, TARGET, 1, 14)


def elements(signature):
    if uint(signature, 4) != 8:
        raise ValueError('expected an SM4 signature')
    rows = []
    for at in range(8, 8 + 24 * uint(signature, 0), 24):
        if signature[at+22:at+24] != bytes(2):
            raise ValueError('unexpected signature row')
        rows.append(Element(string(signature, uint(signature, at)),
                            *(uint(signature, at + 4 * i) for i in range(1, 5)), signature[at+20], signature[at+21]))
    return rows


def with_element(signature, element):
    """The signature with one more row at its end, its name beside the others if it is new."""
    end = 8 + 24 * uint(signature, 0)
    rows, names = bytearray(signature[8:end]), bytes(signature[end:]).rstrip(b'\xab')
    at = {row.name: uint(signature, 8 + 24 * i) for i, row in enumerate(elements(signature))}.get(element.name)
    if at is None:
        at = end + len(names)
        names += element.name.encode() + b'\0'
    for row in range(0, len(rows), 24):
        store(rows, row, uint(rows, row) + 24)
    rows += words(at + 24, *element[1:5]) + bytes([element.mask, element.used, 0, 0])
    return bytearray(words(len(rows) // 24, 8) + rows + names + b'\xab' * (-len(names) % 4))


def added(register):
    """The buffer's, the input's and the output's declarations, and the instruction."""
    return (ins(RESOURCE | BUFFER, [0x107000, SLOT], [0x4444]),
            ins(INPUT_PS_SGV | CONSTANT, dest(register, 1, INPUT), [PRIMITIVE_ID]),
            ins(OUTPUT_FIRST, dest(TARGET, 1, OUTPUT)),
            ins(LD, dest(TARGET, 1, OUTPUT), swizzled(register, 'xxxx', INPUT), swizzled(SLOT, 'xyzw', 7)))


def kind(op):
    return op[0] & 2047


def declared(ops):
    """How many of a program's operations are its declarations: all of them stand first."""
    count = next(i for i, op in enumerate(ops) if kind(op) < RESOURCE and kind(op) != CUSTOM_DATA)
    if any(kind(op) >= RESOURCE or kind(op) == CUSTOM_DATA for op in ops[count:]):
        raise ValueError('a declaration after the first instruction')
    return count


def free_register(inputs):
    if any(row.system == PRIMITIVE_ID or row.name == 'SV_PrimitiveID' for row in inputs):
        raise ValueError('reads SV_PrimitiveID already')
    register = 1 + max((row.register for row in inputs), default=-1)
    if register >= INPUT_REGISTERS:
        raise ValueError('no free input register')
    return register


def refuse_outputs(outputs):
    """The layout assumed: SV_Target0..2 at o0..o2 and nothing else, so o3 is free and its
    declaration goes after the last one."""
    if any(row.register == TARGET for row in outputs):
        raise ValueError('an output at register 3 already')
    if sum(row.name == 'SV_Target' for row in outputs) > 3:
        raise ValueError('more than three colour outputs')
    if any(row.name != 'SV_Target' for row in outputs):
        raise ValueError('an output that is no colour (depth, coverage): where o3 is declared then was not read')
    if [(row.index, row.register) for row in outputs] != [(i, i) for i in range(3)]:
        raise ValueError('expected SV_Target0..2 at o0..o2')


def finish(p):
    """Program.finish(), which takes the temporaries' count from a dcl_temps: a program without
    one (gbuffer_nomaterial_pass) is put together here, the same way."""
    if any(kind(op) == TEMPS for op in p.ops):
        return p.finish()[4:]
    tokens = [word for op in p.ops for word in op]
    p.chunks[b'SHDR'] = words(p.version, 2 + len(tokens), *tokens)
    stats = p.chunks[b'STAT']
    store(stats, 4 * INSTRUCTIONS, uint(stats, 4 * INSTRUCTIONS) + len(p.ops) - p.original_ops)
    code = bytearray(b'DXBC' + bytes(16) + words(1, 0, len(p.chunks)) + bytes(4 * len(p.chunks)))
    for i, (tag, data) in enumerate(p.chunks.items()):
        store(code, 32 + 4 * i, len(code))
        code.extend(tag + words(len(data)) + data)
    store(code, 24, len(code))
    code[4:20] = checksum(code)
    return bytes(code)


def surface_id(dx):
    p = Program(bytes(4) + dx)
    if p.version != PS_4_0:
        raise ValueError('not a ps_4_0 program')
    register = free_register(elements(p.chunks[b'ISGN']))
    refuse_outputs(elements(p.chunks[b'OSGN']))
    ops = p.ops
    count = declared(ops)
    if any(kind(op) == RESOURCE and op[2] == SLOT for op in ops[:count]):
        raise ValueError('occupied texture slot')
    buffer, primitive, target, load = added(register)
    code = []
    for op in ops[count:]:
        if kind(op) in (RETC, CALL, CALLC, LABEL):
            raise ValueError('a conditional ret or a subroutine: its returns were not read')
        if kind(op) == RET:
            if op != PLAIN_RET:
                raise ValueError('unexpected form of ret')
            code.append(load)
        code.append(op)
    if ops[-1] != PLAIN_RET:
        raise ValueError('expected a ret at the end')
    # fxc's order: what is bound, the inputs by register, the outputs, the temporaries.
    head = ops[:count]
    outputs = [i for i, op in enumerate(head) if OUTPUT_FIRST <= kind(op) <= OUTPUT_LAST]
    bound = max((i + 1 for i, op in enumerate(head) if kind(op) in BOUND), default=0)
    if not outputs or bound > outputs[0]:
        raise ValueError('unexpected order of declarations')
    p.ops = (head[:bound] + [buffer] + head[bound:outputs[0]] + [primitive] + head[outputs[0]:outputs[-1]+1]
             + [target] + head[outputs[-1]+1:] + code)
    p.original_ops += 3  # STAT's instruction count excludes declarations
    p.chunks[b'ISGN'] = with_element(p.chunks[b'ISGN'], number(register))
    p.chunks[b'OSGN'] = with_element(p.chunks[b'OSGN'], RECORD)
    stats = p.chunks[b'STAT']
    store(stats, 4 * DECLARATIONS, uint(stats, 4 * DECLARATIONS) + 2)
    return finish(p)


def tiled(dx):
    """Whether the container's chunks follow its table one after another to its end."""
    at = 32 + 4 * uint(dx, 28)
    for i in range(uint(dx, 28)):
        if uint(dx, 32 + 4 * i) != at:
            return False
        at += 8 + uint(dx, at + 4)
    return at == len(dx) == uint(dx, 24)


def check(base, made):
    """Read a result again and compare it with its base. Returns the triangle number's register and
    the number of rets."""
    if not tiled(made) or checksum(made) != made[4:20]:
        raise ValueError('check: the container or its checksum')
    old, new = Program(bytes(4) + base), Program(bytes(4) + made)
    if list(old.chunks) != list(new.chunks) or new.version != old.version:
        raise ValueError('check: the chunks')
    if new.chunks[b'RDEF'] != old.chunks[b'RDEF']:
        raise ValueError('check: the reflection changed')
    inputs = elements(old.chunks[b'ISGN'])
    register = 1 + max((row.register for row in inputs), default=-1)
    if elements(new.chunks[b'ISGN']) != inputs + [number(register)]:
        raise ValueError('check: the input signature')
    if elements(new.chunks[b'OSGN']) != elements(old.chunks[b'OSGN']) + [RECORD]:
        raise ValueError('check: the output signature')
    extra = added(register)
    load = extra[3]
    if any(op in extra for op in old.ops) or any(new.ops.count(op) != 1 for op in extra[:3]):
        raise ValueError('check: the declarations')
    if [op for op in new.ops if op not in extra] != old.ops:
        raise ValueError('check: an instruction of the base changed')
    rets = [i for i, op in enumerate(new.ops) if kind(op) in (RET, RETC)]
    if not rets or any(new.ops[i-1] != load for i in rets) or new.ops.count(load) != len(rets):
        raise ValueError('check: the load before each ret')
    if any(kind(op) == LD and (op[1] >> 12 & 255, op[2]) == (OUTPUT, TARGET) and op != load for op in new.ops):
        raise ValueError('check: another load into the output')
    stats = bytearray(old.chunks[b'STAT'])
    store(stats, 4 * INSTRUCTIONS, uint(stats, 4 * INSTRUCTIONS) + len(rets))
    store(stats, 4 * DECLARATIONS, uint(stats, 4 * DECLARATIONS) + 2)
    if new.chunks[b'STAT'] != stats:
        raise ValueError('check: STAT')
    return register, len(rets)


def listed(fxc, base, made, register):
    """fxc's own listing of a result: the base's, with the two signature rows, the three
    declarations and the load before each ret."""
    try:
        before, after = (fxc.disassembly(Dxbc(dx)) for dx in (base, made))
    except (RuntimeError, OSError) as exc:  # a container fxc cannot read gets no listing
        raise ValueError(f'fxc: {exc}') from exc
    rows = {' '.join(line.split()) for line in after if line.startswith('//')}
    if not {f'// SV_PrimitiveID 0 x {register} PRIMID uint x',
            f'// SV_Target {TARGET} x {TARGET} TARGET uint x'} <= rows:
        raise ValueError('fxc: the signature rows')
    before, after = ([line.strip() for line in lines if not line.startswith('//')] for lines in (before, after))
    declarations = [f'dcl_resource_buffer (uint,uint,uint,uint) t{SLOT}',
                    f'dcl_input_ps_sgv v{register}.x, primitive_id', f'dcl_output o{TARGET}.x']
    load = f'ld o{TARGET}.x, v{register}.xxxx, t{SLOT}.xyzw'
    if any(after.count(line) != 1 for line in declarations):
        raise ValueError('fxc: the declarations')
    rets = [i for i, line in enumerate(after) if line.split()[0] in ('ret', 'retc')]
    if not rets or any(after[i-1] != load for i in rets) or after.count(load) != len(rets):
        raise ValueError('fxc: the load before each ret')
    if [line for line in after if line not in declarations and line != load] != before:
        raise ValueError('fxc: the base\'s listing changed')


def spread(registers, count):
    """`count` programs over the families, each family's evenly over its programs in the order of
    their input registers."""
    families = collections.defaultdict(list)
    for path in sorted(registers, key=lambda path: (registers[path], path)):
        families[path.split('/')[2]].append(path)
    chosen = []
    for i, paths in enumerate(families.values()):
        share = min(len(paths), count // len(families) + (i < count % len(families)))
        chosen += [paths[j * (len(paths) - 1) // max(share - 1, 1)] for j in range(share)]
    return chosen


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('stock', type=Path)
    parser.add_argument('packs', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--listings', type=int, default=24, help='programs given to fxc (default 24)')
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    files = installed(Db(args.stock), args.packs, FAMILIES, LAYERS, INPUTS)
    outputs, operations, registers, refused = {}, [], {}, collections.defaultdict(list)
    rets = collections.Counter()
    for path, base in files.items():
        at = dxbc_at(base)
        try:
            made = surface_id(base[at:])
            registers[path], count = check(base[at:], made)
        except ValueError as exc:
            refused[str(exc)].append(path)
            continue
        rets[path.split('/')[2]] += count
        outputs[path] = base[:at] + made
        operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    sample = spread(registers, args.listings)
    fxc = Fxc(4) if sample else None
    for path in sample:
        base = files[path]
        at = dxbc_at(base)
        try:
            listed(fxc, base[at:], outputs[path][at:], registers[path])
        except ValueError as exc:
            refused[str(exc)].append(path)
    for family, total in FAMILIES.items():
        done = sum(path.split('/')[2] == family for path in outputs)
        print(f'{family}: {done} of {total} changed and checked, {rets[family]} loads, '
              f'{sum(path.split("/")[2] == family for path in sample)} listed by fxc')
    if refused:
        for reason, paths in refused.items():
            print(f'{len(paths)} refused, {reason}:\n  ' + '\n  '.join(paths), file=sys.stderr)
        parser.error(f'{sum(map(len, refused.values()))} programs refused, nothing written')
    pack = {
        'format_version': 1, 'id': 'surface-id', 'version': '1', 'target_build': '0.26g',
        'description': 'Every G-buffer pixel program writes a fourth target: the record of the triangle drawn, '
                       f'read from the buffer at slot {SLOT} at SV_PrimitiveID. '
                       'Built by srp-026g/shaders/surface_id_pack.py. '
                       f'SHA-256 of all {len(outputs)} resources in path order ' + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': LAYERS, 'operations': operations,
    }
    for path, data in outputs.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{len(outputs)} programs, {sum(map(len, outputs.values()))} bytes')
    print(f'{manifest}: {sha(manifest.read_bytes())}')


if __name__ == '__main__':
    main()
