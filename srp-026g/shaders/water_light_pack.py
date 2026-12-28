#!/usr/bin/env python3
"""Build water-light: the forward water's programs that take their light from a constant (exe patch 635).

    python srp-026g/shaders/water_light_pack.py <stock resources.db> <new pack folder>

The shipped forward_water programs reflect a probe picture and tint by a `water_fog_color`, both fixed, so a pond
is as bright at night as by day. Their foam is drawn with the square root of the light at its pixel, which falls far
less than the light does, so by night its rims stand out. Each program is added again as forward_water_srp_light with
one constant, `float4 srp_water_light`, and three multiplications: the probe's decoded colour by .xyz, the fog colour
by .w, and the foam's light by .w before its root (the foam then falls as the light does: sqrt(w * light) with the
light itself already w of the day's). With all four 1 it draws what the shipped one draws. The shipped programs stay; patch 635 draws with the new ones only
where a mission sets the light.

The bytecode is edited (the game ships no HLSL for them). On Windows every program is also shown to
d3dcompiler_47's disassembler, which must give the shipped one's instructions plus the multiplications.
"""
import argparse
from dataclasses import dataclass
import hashlib
import itertools
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from dxbc_checksum import checksum  # noqa: E402

STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
# the SHA-256 of the 120 shipped programs, in the order of permutations()
STOCK_PROGRAMS = 'e2233f6109d840fbdeed7c65bf078ca6cdf84c8024ad270bc0888ceba5b89a4a'
FAMILY = 'forward_water'
TWIN = 'forward_water_srp_light'
# The game asks for a program by a key that has a slot for each macro `shaders/masks` lists for its family, and `_`
# in the others. A family the masks do not know has one key for every vertex input and quality, so the twins get the
# shipped family's list.
MACROS = ['CONFIG_TNORMAL', 'GLOBAL_SHADING_QUALITY', 'CONFIG_USE_SUBUV', 'GLOBAL_SHADOWMAP_QUALITY',
          'CONFIG_LOD_INDEX', 'CONFIG_USE_DISPLACEMENT', 'CONFIG_USE_INSTANCING', 'CONFIG_VERTEX_INPUT_TYPE',
          'CONFIG_WIND_MOTION']
CONSTANT = b'srp_water_light'
PROBE = b't_probe_specular'
FOAM_LIGHT = b't_diffuse_lighting'
WATER = b'packed_water_parameters_0'

# Instruction and operand tokens of shader model 4.
ADD, DIV, MAD, MUL, SAMPLE, SAMPLE_L = 0x00, 0x0E, 0x32, 0x38, 0x45, 0x48
CUSTOM_DATA, DCL_CONSTANT_BUFFER, DCL_TEMPS = 0x35, 0x59, 0x68
TEMP, IMMEDIATE, CONSTANT_BUFFER = 0, 4, 8
XYZW, WWWW = 0xE4, 0xFF
MASK, SWIZZLE = 0, 1


def permutations():
    """The 120 names of the family: the shading quality, its option and the vertex input (8 has its own flag)."""
    for quality, option, vertex in itertools.product((0, 3), range(4), range(15)):
        flag = 1 if vertex == 8 else 0
        name = f'_{quality}__{option}_1' + '_' * 10 + f'{flag}' + '_' * 4 + f'{vertex}' + '_' * 8 + '0_0'
        yield name + '_' * 17 + '0_0' + '_' * 13


def resource(family, permutation):
    return f'shaders/sm_4_0/{family}.ps/{permutation}'


def chunks(dxbc):
    if dxbc[:4] != b'DXBC' or dxbc[4:20] != checksum(dxbc):
        raise ValueError('bad DXBC checksum')
    offsets = struct.unpack_from(f'<{struct.unpack_from("<I", dxbc, 28)[0]}I', dxbc, 32)
    return [(dxbc[at:at + 4], dxbc[at + 8:at + 8 + struct.unpack_from('<I', dxbc, at + 4)[0]]) for at in offsets]


def container(parts):
    head = 32 + 4 * len(parts)
    offsets, body = [], b''
    for tag, data in parts:
        offsets.append(head + len(body))
        body += tag + struct.pack('<I', len(data)) + data
    rest = struct.pack('<III', 1, head + len(body), len(parts)) + struct.pack(f'<{len(parts)}I', *offsets) + body
    blob = b'DXBC' + bytes(16) + rest
    return blob[:4] + checksum(blob) + blob[20:]


def name_at(data, at):
    return data[at:data.index(b'\0', at)]


class Reflection:
    """The RDEF chunk: $Globals and the bindings."""

    def __init__(self, data):
        self.data = bytearray(data)
        buffers, buffers_at, bindings, bindings_at = struct.unpack_from('<4I', data)
        self.bindings = {}
        for i in range(bindings):
            entry = struct.unpack_from('<8I', data, bindings_at + 32 * i)
            self.bindings[name_at(data, entry[0])] = entry[5]   # the bind point
        for i in range(buffers):
            self.at = buffers_at + 24 * i
            name, self.count, self.variables_at, self.size = struct.unpack_from('<4I', data, self.at)
            if name_at(data, name) == b'$Globals':
                break
        else:
            raise ValueError('no $Globals')
        self.offsets = {}
        for i in range(self.count):
            name, offset = struct.unpack_from('<2I', data, self.variables_at + 24 * i)
            self.offsets[name_at(data, name)] = offset

    def with_constant(self):
        """A float4 more at the end of $Globals: (the chunk, its register)."""
        offset = (self.size + 15) & ~15
        data = bytearray(self.data)
        data.extend(bytes(-len(data) % 4))
        name = len(data)
        data.extend(CONSTANT + b'\0')
        data.extend(bytes(-len(data) % 4))
        kind = len(data)
        data.extend(struct.pack('<6HI', 1, 3, 1, 4, 0, 0, 0))   # a vector of 1x4 floats
        variables = len(data)
        data.extend(self.data[self.variables_at:self.variables_at + 24 * self.count])
        data.extend(struct.pack('<6I', name, offset, 16, 2, kind, 0))   # 2: the program reads it
        struct.pack_into('<3I', data, self.at + 4, self.count + 1, variables, offset + 16)
        return bytes(data), offset // 16


def instructions(words):
    at = 2
    while at < len(words):
        length = words[at + 1] if words[at] & 0x7FF == CUSTOM_DATA else words[at] >> 24 & 0x7F
        yield words[at:at + length]
        at += length


@dataclass(frozen=True)
class Operand:
    """An operand of an arithmetic or sample instruction."""
    at: int
    length: int
    kind: int
    components: int     # the written mask or the read swizzle
    index: int          # where its first index stands


def operands(instruction):
    at = 1
    while instruction[at - 1] >> 31:    # the opcode's extension tokens
        at += 1
    while at < len(instruction):
        token = instruction[at]
        extended, kind = token >> 31, token >> 12 & 0xFF
        length = 1 + extended + (token >> 20 & 3)
        if kind == IMMEDIATE:   # one number or four
            length += 4 if token & 3 == 2 else 1
        yield Operand(at, length, kind, token >> 4 & 0xFF, at + 1 + extended)
        at += length


def temporary(register, mode, components):
    return [2 | mode << 2 | components << 4 | TEMP << 12 | 1 << 20, register]


def constant(slot, register, swizzle):
    return [2 | SWIZZLE << 2 | swizzle << 4 | CONSTANT_BUFFER << 12 | 2 << 20, slot, register]


def multiply(destination, first, second):
    words = destination + first + second
    return [MUL | (1 + len(words)) << 24, *words]


@dataclass(frozen=True)
class Edit:
    """Where a program is changed: $Globals' buffer slot, the new constant's register, the fog colour's."""
    slot: int
    light: int
    fog: int | None


def lit(words, probe_slot, foam_slot, edit):
    """The program with its multiplications."""
    out = list(words[:2])
    probe = None    # the register the probe was sampled into, until its decode
    probes = fogs = foams = 0
    spare = None    # one temporary more, for the lit fog colour
    for instruction in instructions(words):
        opcode = instruction[0] & 0x7FF
        ops = list(operands(instruction)) if opcode in (ADD, DIV, MAD, SAMPLE, SAMPLE_L) else []
        if opcode == DCL_CONSTANT_BUFFER and instruction[2] == edit.slot:
            instruction = [*instruction[:3], edit.light + 1]
        elif opcode == DCL_TEMPS:
            spare = instruction[1]
            instruction = [instruction[0], spare + 1]
        elif edit.fog is not None and opcode in (ADD, MAD):
            reads = [o for o in ops[1:] if o.kind == CONSTANT_BUFFER and instruction[o.index] == edit.slot
                     and instruction[o.index + 1] == edit.fog]
            if reads:
                if fogs == 0:
                    out += multiply(temporary(spare, MASK, 7), constant(edit.slot, edit.fog, XYZW),
                                    constant(edit.slot, edit.light, WWWW))
                for read in reversed(reads):
                    token = instruction[read.at]
                    modifier = instruction[read.at + 1:read.index]
                    source = [token & ~(0xFF << 12 | 3 << 20) | TEMP << 12 | 1 << 20, *modifier, spare]
                    instruction = [*instruction[:read.at], *source, *instruction[read.at + read.length:]]
                instruction = [instruction[0] & ~(0x7F << 24) | len(instruction) << 24, *instruction[1:]]
                fogs += len(reads)
        out += instruction
        if opcode == SAMPLE and instruction[ops[2].index] == probe_slot:
            probe = instruction[ops[0].index]
        elif opcode == SAMPLE_L and instruction[ops[2].index] == foam_slot:
            register = instruction[ops[0].index]
            out += multiply(temporary(register, MASK, 7), temporary(register, SWIZZLE, XYZW),
                            constant(edit.slot, edit.light, WWWW))
            foams += 1
        elif probe is not None and opcode == DIV and instruction[ops[1].index] == probe:
            register = instruction[ops[0].index]
            out += multiply(temporary(register, MASK, ops[0].components), temporary(register, SWIZZLE, XYZW),
                            constant(edit.slot, edit.light, ops[1].components))
            probe, probes = None, probes + 1
    if probes != 1 or foams != 1 or fogs != (0 if edit.fog is None else 2):
        raise ValueError(f'the probe was found {probes} times, the foam light {foams} and the fog colour {fogs}')
    out[1] = len(out)
    return out


def twin(dxbc):
    """The program with the constant (the shipped chunks, RDEF and SHDR edited) and where."""
    parts = chunks(dxbc)
    data = dict(parts)
    reflection = Reflection(data[b'RDEF'])
    rdef, light = reflection.with_constant()
    fog = reflection.offsets.get(WATER)
    edit = Edit(reflection.bindings[b'$Globals'], light, None if fog is None else fog // 16)
    words = list(struct.unpack(f'<{len(data[b"SHDR"]) // 4}I', data[b'SHDR']))
    words = lit(words, reflection.bindings[PROBE], reflection.bindings[FOAM_LIGHT], edit)
    edited = {b'RDEF': rdef, b'SHDR': struct.pack(f'<{len(words)}I', *words)}
    return container([(tag, edited.get(tag, chunk)) for tag, chunk in parts]), edit


def disassembly(dxbc):
    import ctypes
    library = ctypes.WinDLL('d3dcompiler_47.dll')
    text = ctypes.c_void_p()
    if library.D3DDisassemble(dxbc, ctypes.c_size_t(len(dxbc)), 0, None, ctypes.byref(text)) < 0:
        raise ValueError('d3dcompiler does not read the program')
    table = ctypes.cast(text, ctypes.POINTER(ctypes.POINTER(ctypes.c_void_p))).contents
    return ctypes.string_at(ctypes.WINFUNCTYPE(ctypes.c_void_p, ctypes.c_void_p)(table[3])(text)).decode()


def proved(stock, made, edit):
    """By the disassembler's account the new program is the shipped one, the multiplications aside."""
    def code(text):
        return [line for line in text.splitlines() if line and not line.startswith('//')]

    before = code(disassembly(stock))
    text = disassembly(made)
    if CONSTANT.decode() not in text:
        raise ValueError('the constant is not named')
    after = code(text)
    light = f'cb{edit.slot}[{edit.light}].'
    added = [line for line in after if light in line and not line.startswith('dcl')]
    kept = [line for line in after if line not in added]
    if edit.fog is not None:
        spare = re.match(r'mul (r\d+)\.xyz', next(line for line in added if line.endswith('.wwww') and f'cb{edit.slot}[{edit.fog}]' in line))[1]
        kept = [re.sub(rf'\b{spare}\.', f'cb{edit.slot}[{edit.fog}].', line) for line in kept]
    declarations = ('dcl_temps', 'dcl_constantbuffer')
    differs = [(a, b) for a, b in zip(before, kept) if a != b and not a.startswith(declarations)]
    if len(added) != 2 + (edit.fog is not None) or len(before) != len(kept) or differs:
        raise ValueError(f'more changed than the light: {added} {differs[:3]}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    stocks, operations, blobs = hashlib.sha256(), [], hashlib.sha256()
    with tempfile.TemporaryDirectory() as work:
        for permutation in permutations():
            name = resource(FAMILY, permutation)
            subprocess.run([dbgrab, args.stock_db, 'get', name, work], check=True, stdout=subprocess.DEVNULL)
            stored = Path(work) / name.replace('/', '__')
            stock = stored.read_bytes()
            stored.unlink()
            stocks.update(stock)
            header = 4 + 264 * struct.unpack_from('<I', stock)[0]   # the include records before the DXBC
            try:
                made, edit = twin(stock[header:])
                if os.name == 'nt':
                    proved(stock[header:], made, edit)
            except ValueError as error:
                parser.error(f'{name}: {error}')
            path = resource(TWIN, permutation)
            target = args.out / 'files' / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(stock[:header] + made)
            blobs.update(stock[:header] + made)
            operations.append({'op': 'add_file', 'path': path})
    operations.append({'op': 'config_set', 'path': 'shaders/masks',
                       'values': {TWIN: {'table': {'ps': {'array': MACROS}}}}})
    if STOCK_PROGRAMS and stocks.hexdigest() != STOCK_PROGRAMS:
        parser.error(f'unexpected 0.26g water programs: {stocks.hexdigest()}')
    pack = {
        'format_version': 1, 'id': 'water-light', 'version': '1', 'target_build': '0.26g',
        'description': "The forward water's programs with the frame's light as a constant (exe patch 635). Built by "
                       f'srp-026g/shaders/water_light_pack.py. SHA-256 of the {len(operations) - 1} blobs in order '
                       + blobs.hexdigest(),
        'base_db_sha256': STOCK_DB,
        'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n', newline='')
    print(f'{len(operations) - 1} programs; shipped programs {stocks.hexdigest()}')
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
