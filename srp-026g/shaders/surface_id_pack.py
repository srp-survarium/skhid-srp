#!/usr/bin/env python3
"""Give every G-buffer pixel program a fourth output: the record of the triangle it draws (#4567, #4569).

    surface_id_pack.py <stock resources.db> <content packs folder> <new pack folder> [--listings N]

Every installed program of FAMILIES, as the packs of LAYERS leave it, gets

    input signature    SV_PrimitiveID, uint, .x of the register after its last one (vN), and SV_IsFrontFace,
                       uint, .y of the same, unless the program has it already (vF is where it is; one
                       it has and does not read is marked read, and declared)
    output signature   SV_Target3, uint, .x of o3
    declarations       dcl_resource_buffer (uint,uint,uint,uint) t126
                       dcl_input_ps_sgv constant vN.x, primitive_id
                       dcl_input_ps_sgv constant vN.y, is_front_face
                       dcl_output o3.x
    before each ret    ld r0.xyzw, vN.xxxx, t126.xyzw
                       xor o3.x, r0.x, vF

so a pixel's record is the exe's buffer at slot 126 read at the triangle's number, all its bits turned
where the triangle is seen from its front (SV_IsFrontFace is all ones there, 0 on the back): a
two-sided surface has two sides in the bake, and a record's own top bit is 0 (ao_grid::surface). It is
the target's cleared 0 where the exe binds nothing (or that with its bits turned): no record. The buffer is
declared in the code alone: the engine builds a program's texture and constant tables from the
reflection, which stays as it was. Every other declaration and instruction stays where it was, token
for token; r0 holds nothing any more at a ret, and a program without temporaries gets one. A
discarded pixel writes nothing and needs nothing.

The signature rows, the declarations and the two instructions are fxc's own for `uint id :
SV_PrimitiveID`, `uint front : SV_IsFrontFace` and `uint id : SV_Target3`, written as
`records.Load(id).x ^ front` (system values 7, 9 and 0, component type 1, the output's never-written mask
0xE). One thing is not what fxc writes for the same source: beside an SV_IsFrontFace the program has it packs the
triangle's number into that register's .y; here it has a register of its own.

STAT, as fxc counts (a source compiled with and without the output):
  [0] instructions   + two per ret (declarations are not counted)
  [1] temporaries    1 where there was none
  [3] declarations   + 2, or 3 with the side's (it counts the input and output declarations, not the resource's)
  [6] on uints       + one per ret (the `xor`; the `ld` is in no other count)

Each result is read again and checked against its base before anything is written: the two
signatures are the base's and the added rows (or its unread side now read), the reflection is the base's bytes, the code without
the declarations and the pairs is the base's token for token, one pair stands before each
ret and nowhere else, STAT differs as above alone, the container's chunks, size and
checksum hold. --listings programs (24, spread over the families and their input registers) are
then given to fxc itself (/dumpbin, which refuses a container it cannot read): its listing must
show the signature rows, the declarations and the pair before each ret, and be the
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
from shaders import INPUT, OUTPUT, Program, dest, ins, scalar, store, string, swizzled, uint, words  # noqa: E402

# Every pixel program the G-buffer stage draws a surface's three targets with (renderer-026g.md 3.1,
# 3.4, 9.3; the two spec_aa families are patch 438's choice of the same).
FAMILIES = {'gbuffer_pass.ps': 9058, 'gbuffer_spec_aa.ps': 9058, 'gbuffer_nomaterial_pass.ps': 30,
            'terrain_gbuffer_pass.ps': 60, 'terrain_gbuffer_spec_aa.ps': 60}
# Every pack of release/content.tsv that makes or replaces a program of the families, in its order.
# glass-layer (#4569) edits the same programs before this one does.
LAYERS = MATERIAL_PACKS + ('terrain-detail', 'parallax-near', 'static-detail', 'olta-coverage', 'srgb-albedo',
                           'specular-aa', 'grass-edges', 'glass-layer')
INPUTS = '108cb4df1169b35a97f6a801bfbb667f9b8222958c99abe3d7a4bd5748cac3cc'
SLOT = 126
TARGET = 3
PRIMITIVE_ID, FRONT_FACE = 7, 9  # D3D_NAME_*, in a signature and in a declaration alike
UINT32 = 1  # D3D_REGISTER_COMPONENT_UINT32
PS_4_0 = 0x40
INPUT_REGISTERS = 32  # D3D10_PS_INPUT_REGISTER_COUNT
CALL, CALLC, LABEL, LD, CUSTOM_DATA, RET, RETC, XOR = 4, 5, 44, 45, 53, 62, 63, 87
RESOURCE, CONSTANT_BUFFER, SAMPLER, INPUT_PS_SGV, OUTPUT_FIRST, OUTPUT_LAST, TEMPS, GLOBAL_FLAGS = (
    88, 89, 90, 99, 101, 103, 104, 106)
BUFFER, CONSTANT = 1 << 11, 1 << 11  # a resource's dimension, an input's interpolation
PLAIN_RET = [0x0100003e]
# What fxc declares before a program's inputs.
BOUND = {GLOBAL_FLAGS, CUSTOM_DATA, CONSTANT_BUFFER, SAMPLER, RESOURCE}
INSTRUCTIONS, TEMPORARIES, DECLARATIONS, UINTS = 0, 1, 3, 6  # STAT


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


def front(register):
    return Element('SV_IsFrontFace', 0, FRONT_FACE, UINT32, register, 2, 2)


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


class Added(NamedTuple):
    """What a program gets: its input signature, the register of the triangle's number, the declarations and the pair
    before each ret."""
    signature: list
    register: int
    buffer: list
    inputs: list
    output: list
    pair: list


def added(inputs):
    """What a program with these inputs gets."""
    register = free_register(inputs)
    signature, declared = [*inputs, number(register)], [number(register)]
    faces = [i for i, row in enumerate(inputs) if row.system == FRONT_FACE or row.name == 'SV_IsFrontFace']
    if not faces:
        face = front(register)
        signature.append(face)
        declared.append(face)
    else:
        face = inputs[faces[0]]
        if len(faces) > 1 or face.mask not in (1, 2, 4, 8) or face.used not in (0, face.mask):
            raise ValueError('the triangle\'s side is an input of a form not read')
        if not face.used:
            signature[faces[0]] = face = face._replace(used=face.mask)
            declared.append(face)
    declared.sort(key=lambda row: (row.register, row.mask))
    return Added(signature, register, ins(RESOURCE | BUFFER, [0x107000, SLOT], [0x4444]),
                 [ins(INPUT_PS_SGV | CONSTANT, dest(row.register, row.mask, INPUT), [row.system]) for row in declared],
                 ins(OUTPUT_FIRST, dest(TARGET, 1, OUTPUT)),
                 [ins(LD, dest(0, 15), swizzled(register, 'xxxx', INPUT), swizzled(SLOT, 'xyzw', 7)),
                  ins(XOR, dest(TARGET, 1, OUTPUT), scalar(0, 0), scalar(face.register, face.mask.bit_length() - 1, INPUT))])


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
    """Program.finish(), whose STAT wants a dcl_temps, which each has now."""
    return p.finish()[4:]


def surface_id(dx):
    p = Program(bytes(4) + dx)
    if p.version != PS_4_0:
        raise ValueError('not a ps_4_0 program')
    new = added(elements(p.chunks[b'ISGN']))
    refuse_outputs(elements(p.chunks[b'OSGN']))
    ops = p.ops
    count = declared(ops)
    if any(kind(op) == RESOURCE and op[2] == SLOT for op in ops[:count]):
        raise ValueError('occupied texture slot')
    code = []
    for op in ops[count:]:
        if kind(op) in (RETC, CALL, CALLC, LABEL):
            raise ValueError('a conditional ret or a subroutine: its returns were not read')
        if kind(op) == RET:
            if op != PLAIN_RET:
                raise ValueError('unexpected form of ret')
            code += new.pair
        code.append(op)
    if ops[-1] != PLAIN_RET:
        raise ValueError('expected a ret at the end')
    # fxc's order: what is bound, the inputs by register, the outputs, the temporaries.
    head = ops[:count]
    outputs = [i for i, op in enumerate(head) if OUTPUT_FIRST <= kind(op) <= OUTPUT_LAST]
    bound = max((i + 1 for i, op in enumerate(head) if kind(op) in BOUND), default=0)
    if not outputs or bound > outputs[0]:
        raise ValueError('unexpected order of declarations')
    temps = [] if any(kind(op) == TEMPS for op in head) else [ins(TEMPS, [1])]
    p.ops = (head[:bound] + [new.buffer] + head[bound:outputs[0]] + new.inputs + head[outputs[0]:outputs[-1]+1]
             + [new.output] + head[outputs[-1]+1:] + temps + code)
    p.original_ops += 2 + len(new.inputs) + len(temps)  # STAT's instruction count excludes declarations
    signature = p.chunks[b'ISGN']
    for i, (old, row) in enumerate(zip(elements(signature), new.signature)):
        signature[8 + 24 * i + 21] = row.used
        if old._replace(used=row.used) != row:
            raise ValueError('an input changed')
    for row in new.signature[len(elements(signature)):]:
        signature = with_element(signature, row)
    p.chunks[b'ISGN'] = signature
    p.chunks[b'OSGN'] = with_element(p.chunks[b'OSGN'], RECORD)
    count_in(p.chunks[b'STAT'], new, code.count(new.pair[1]))
    return finish(p)


def count_in(stats, new, rets):
    """STAT's counts of the declarations and the xors; finish() counts the instructions and the temporaries."""
    store(stats, 4 * DECLARATIONS, uint(stats, 4 * DECLARATIONS) + 1 + len(new.inputs))
    store(stats, 4 * UINTS, uint(stats, 4 * UINTS) + rets)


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
    extra = added(inputs)
    if elements(new.chunks[b'ISGN']) != extra.signature:
        raise ValueError('check: the input signature')
    if elements(new.chunks[b'OSGN']) != elements(old.chunks[b'OSGN']) + [RECORD]:
        raise ValueError('check: the output signature')
    temps = [] if any(kind(op) == TEMPS for op in old.ops) else [ins(TEMPS, [1])]
    declarations = [extra.buffer, *extra.inputs, extra.output, *temps]
    if any(op in declarations + extra.pair[1:] for op in old.ops) or any(new.ops.count(op) != 1 for op in declarations):
        raise ValueError('check: the declarations')
    rets = [i for i, op in enumerate(new.ops) if kind(op) in (RET, RETC)]
    if not rets or any(new.ops[i-2:i] != extra.pair for i in rets) or new.ops.count(extra.pair[1]) != len(rets):
        raise ValueError('check: the pair before each ret')
    pairs = {at for i in rets for at in (i - 2, i - 1)}
    if [op for i, op in enumerate(new.ops) if i not in pairs and op not in declarations] != old.ops:
        raise ValueError('check: an instruction of the base changed')
    stats = bytearray(old.chunks[b'STAT'])
    store(stats, 4 * INSTRUCTIONS, uint(stats, 4 * INSTRUCTIONS) + 2 * len(rets))
    store(stats, 4 * TEMPORARIES, max(uint(stats, 4 * TEMPORARIES), 1))
    count_in(stats, extra, len(rets))
    if new.chunks[b'STAT'] != stats:
        raise ValueError('check: STAT')
    return extra.register, len(rets)


def listed(fxc, base, made):
    """fxc's own listing of a result: the base's, with the signature rows, the declarations and the
    pair before each ret."""
    try:
        before, after = (fxc.disassembly(Dxbc(dx)) for dx in (base, made))
    except (RuntimeError, OSError) as exc:  # a container fxc cannot read gets no listing
        raise ValueError(f'fxc: {exc}') from exc
    old = Program(bytes(4) + base)
    inputs = elements(old.chunks[b'ISGN'])
    new = added(inputs)
    register = new.register
    face = next(row for row in new.signature if row.system == FRONT_FACE)
    side = f'v{face.register}.{"xyzw"[face.mask.bit_length() - 1]}'
    rows = {' '.join(line.split()) for line in after if line.startswith('//')}
    want = {f'// SV_PrimitiveID 0 x {register} PRIMID uint x', f'// SV_Target {TARGET} x {TARGET} TARGET uint x'}
    declarations = [f'dcl_resource_buffer (uint,uint,uint,uint) t{SLOT}',
                    f'dcl_input_ps_sgv v{register}.x, primitive_id', f'dcl_output o{TARGET}.x']
    if len(new.inputs) == 2:
        want.add(f'// SV_IsFrontFace 0 {side[-1]} {face.register} FFACE uint {side[-1]}')
        declarations.append(f'dcl_input_ps_sgv {side}, is_front_face')
    if not any(kind(op) == TEMPS for op in old.ops):
        declarations.append('dcl_temps 1')
    if not want <= rows:
        raise ValueError('fxc: the signature rows')
    before, after = ([line.strip() for line in lines if not line.startswith('//')] for lines in (before, after))
    pair = [f'ld r0.xyzw, v{register}.xxxx, t{SLOT}.xyzw', f'xor o{TARGET}.x, r0.x, {side}']
    if any(after.count(line) != 1 for line in declarations):
        raise ValueError('fxc: the declarations')
    rets = [i for i, line in enumerate(after) if line.split()[0] in ('ret', 'retc')]
    if not rets or any(after[i-2:i] != pair for i in rets) or after.count(pair[1]) != len(rets):
        raise ValueError('fxc: the pair before each ret')
    pairs = {at for i in rets for at in (i - 2, i - 1)}
    if [line for i, line in enumerate(after) if i not in pairs and line not in declarations] != before:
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
            listed(fxc, base[at:], outputs[path][at:])
        except ValueError as exc:
            refused[str(exc)].append(path)
    for family, total in FAMILIES.items():
        done = sum(path.split('/')[2] == family for path in outputs)
        print(f'{family}: {done} of {total} changed and checked, {rets[family]} rets, '
              f'{sum(path.split("/")[2] == family for path in sample)} listed by fxc')
    if refused:
        for reason, paths in refused.items():
            print(f'{len(paths)} refused, {reason}:\n  ' + '\n  '.join(paths), file=sys.stderr)
        parser.error(f'{sum(map(len, refused.values()))} programs refused, nothing written')
    pack = {
        'format_version': 1, 'id': 'surface-id', 'version': '3', 'target_build': '0.26g',
        'description': 'Every G-buffer pixel program writes a fourth target: the record of the triangle drawn, '
                       f'read from the buffer at slot {SLOT} at SV_PrimitiveID, its bits turned on the front. '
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
