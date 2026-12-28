"""London's 0.42 vertex programs (the pack london-v042: vertex_base.vs with wind_motion 3, grass and
coloured statics) with their position at the frame before's time as one more output, for exe patch
450's motion pass (renderer-026g.md 10.1, "The motion data").

The programs are 0.44a5's bytecode and have no source here, so nothing is compiled: the instructions
that make the world position are appended a second time, on temporaries of their own, reading the
frame before's wind and scene_time, and the result goes through the frame before's view into a new
output. The program's own instructions are not touched, so every pass draws what it drew.

The four values come in constants the programs already declare and do not use (the material's, which
no vertex program reads): specular_fresnel_roughness_parameters carries the frame before's wind (xyz)
and scene_time (w), detail_normal_parameters, sequence_parameters and uv_scrolling_parameters0 the
rows of the frame before's view. Patch 450 sets them, as its own names in the programs built from
source.

`proof` runs both programs' position instructions on random inputs: with the carried wind and time
set to this frame's and the rows to this frame's view, the new output must be the program's own
view-space position, bit for bit of a float32 interpreter's.
"""
import math
import random
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import OUTPUT, Program, dest, float_bits, ins, store, string, swizzled, uint, value, words  # noqa: E402

# SM4 opcodes
ADD, AND, DP2, DP3, DP4, FRC, MAD, MOV, MUL, NE, RET, RSQ, SINCOS, SQRT, UTOF = 0, 1, 15, 16, 17, 26, 50, 54, 56, 57, 62, 68, 77, 75, 86
FIRST_DECLARATION = 88
# operand types
TEMP, INPUT, IMMEDIATE, CONSTANT, NULL = 0, 1, 4, 8, 13
# The programs' constant buffers (their reflection is checked): 1 the material's, 2 static_globals.
MATERIAL, GLOBALS = 1, 2
WIND, SCENE_TIME = 12, 25          # deferred_material_parameters' wind_info_parameters, static_globals' row of scene_time (.y)
CARRIERS = ('specular_fresnel_roughness_parameters', 'detail_normal_parameters', 'sequence_parameters', 'uv_scrolling_parameters0')
CARRIED_WIND, CARRIED_VIEW = 0, (1, 2, 3)


def operands(op):
    """[(at, token, type, [index token places])] of an instruction's operands."""
    at, out = 1, []
    extended = op[0] >> 31
    while extended:
        extended = op[at] >> 31
        at += 1
    while at < len(op):
        token, start = op[at], at
        at += 1
        more = token >> 31
        while more:
            more = op[at] >> 31
            at += 1
        kind = (token >> 12) & 0xFF
        if kind == IMMEDIATE:
            at += 1 if token & 3 == 1 else 4
            out.append((start, token, kind, []))
            continue
        places = []
        for dimension in range((token >> 20) & 3):
            if (token >> (22 + 3 * dimension)) & 7:
                raise ValueError('a relative index: not one of these programs')
            places.append(at)
            at += 1
        out.append((start, token, kind, places))
    return out


def components(token):
    """The components a 4-component source operand reads."""
    mode = (token >> 2) & 3
    if mode == 1:
        return {(token >> (4 + 2 * i)) & 3 for i in range(4)}
    if mode == 2:
        return {(token >> 4) & 3}
    raise ValueError('a masked source operand')


def to_w(token):
    """A source operand reading only y, reading w."""
    if components(token) != {1}:
        raise ValueError('scene_time\'s row read for more than scene_time')
    if (token >> 2) & 3 == 2:
        return token & ~0x30 | 3 << 4
    return token | 0xFF0


def mark_used(rdef, names):
    count, start = struct.unpack_from('<II', rdef)
    left = set(names)
    for i in range(count):
        _, n, fields = struct.unpack_from('<3I', rdef, start + 24 * i)
        for j in range(n):
            at = fields + 24 * j
            name = string(rdef, uint(rdef, at))
            if name in left:
                if uint(rdef, at + 8) != 16:
                    raise ValueError(f'{name} is no float4')
                store(rdef, at + 12, uint(rdef, at + 12) | 2)
                left.remove(name)
    if left:
        raise ValueError(f'no constant {sorted(left)}')


def constant_places(rdef):
    """{name: (buffer's place in the reflection, row)} of the float constants."""
    count, start = struct.unpack_from('<II', rdef)
    out = {}
    for i in range(count):
        _, n, fields = struct.unpack_from('<3I', rdef, start + 24 * i)
        for j in range(n):
            at = fields + 24 * j
            out[string(rdef, uint(rdef, at))] = (i, uint(rdef, at + 4))
    return out


def add_output(program, semantic, register):
    """A TEXCOORD<semantic> output of four components in o<register>."""
    sig = program.chunks[b'OSGN']
    count, start = struct.unpack_from('<II', sig)
    end = start + 24 * count
    records = bytearray(sig[start:end])
    texcoord = None
    for off in range(0, len(records), 24):
        name = uint(records, off)
        if uint(records, off + 16) == register or (string(sig, name) == 'TEXCOORD' and uint(records, off + 4) == semantic):
            raise ValueError('the output is taken')
        if string(sig, name) == 'TEXCOORD':
            texcoord = name + 24
        store(records, off, name + 24)
    records.extend(struct.pack('<5IBBH', texcoord, semantic, 0, 3, register, 15, 0, 0))
    program.chunks[b'OSGN'] = words(count + 1, start) + records + sig[end:]
    program.declare(ins(101, dest(register, 15, OUTPUT)))


def position_block(program):
    """(first, end, world position temp) of the instructions that make the world position: those before
    the first read of the view or the view-projection."""
    first = next(i for i, op in enumerate(program.ops) if op[0] & 0x7FF < FIRST_DECLARATION)
    for end in range(first, len(program.ops)):
        op = program.ops[end]
        reads = [(token, [op[p] for p in places]) for _, token, kind, places in operands(op) if kind == CONSTANT]
        if any(index[0] == GLOBALS and index[1] != SCENE_TIME for _, index in reads):
            if op[0] & 0x7FF != DP4:
                raise ValueError('the position is not followed by a transform')
            source = operands(op)[2]
            if source[2] != TEMP:
                raise ValueError('the position is no temporary')
            return first, end, op[source[3][0]]
    raise ValueError('no transform of the position')


def splice(resource, semantic):
    """The program with its previous view-space position in a new TEXCOORD<semantic> output."""
    program = Program(resource)
    places = constant_places(program.chunks[b'RDEF'])
    expect = {'wind_info_parameters': (MATERIAL, WIND * 16), 'scene_time': (GLOBALS, SCENE_TIME * 16 + 4),
              **{name: (MATERIAL, 16 * i) for i, name in enumerate(CARRIERS)}}
    if any(places.get(name) != place for name, place in expect.items()):
        raise ValueError('not the constants of a 0.42 vertex program')
    first, end, position = position_block(program)
    declared = next(op for op in program.ops if op[0] == 0x02000068)
    shift = declared[1]
    view = 2 * shift
    declared[1] = view + 1
    copied = []
    for op in program.ops[first:end]:
        op = list(op)
        if op[0] & 0x7FF >= FIRST_DECLARATION or op[0] & 0x7FF == RET:
            raise ValueError('a declaration inside the position')
        for at, token, kind, index in operands(op):
            if kind == TEMP:
                op[index[0]] += shift
            elif kind == CONSTANT and (op[index[0]], op[index[1]]) == (GLOBALS, SCENE_TIME):
                op[at] = to_w(token)
                op[index[0]], op[index[1]] = MATERIAL, CARRIED_WIND
            elif kind == CONSTANT and (op[index[0]], op[index[1]]) == (MATERIAL, WIND):
                if not components(token) <= {0, 1, 2}:
                    raise ValueError('the wind read past its three floats')
                op[index[1]] = CARRIED_WIND
            elif kind not in (INPUT, IMMEDIATE, CONSTANT, NULL):
                raise ValueError('the position writes or reads something else')
        copied.append(op)
    # the transform that ends the block is the template of the three rows: dp4 <dest>.x, cb[row].xyzw, r<position>.xyzw
    template = program.ops[end]
    rows = []
    for component, row in enumerate(CARRIED_VIEW):
        op = list(template)
        target, matrix, source = operands(op)
        op[target[0]] = dest(view, 1 << component)[0]
        op[target[0] + 1:target[0] + 1 + len(target[3])] = [view]
        if len(target[3]) != 1:      # the template writes an output or a temporary: one index either way
            raise ValueError('an indexed destination')
        op[matrix[3][0]], op[matrix[3][1]] = MATERIAL, row
        op[source[3][0]] = position + shift
        rows.append(op)
    register = max(uint(program.chunks[b'OSGN'], 8 + 24 * i + 16) for i in range(uint(program.chunks[b'OSGN'], 0))) + 1
    tail = [ins(MOV, dest(register, 7, OUTPUT), swizzled(view, 'xyzx')), ins(MOV, dest(register, 8, OUTPUT), value(float_bits(1.0)))]
    last = len(program.ops) - 1
    if program.ops[last][0] & 0x7FF != RET:
        raise ValueError('the program does not end with ret')
    program.ops[last:last] = copied + rows + tail
    add_output(program, semantic, register)
    mark_used(program.chunks[b'RDEF'], CARRIERS)
    return program.finish(), (first, end, position, shift, view, register)


# ---- the proof: a float32 interpreter of the instructions these programs use ----

def f32(x):
    return struct.unpack('<f', struct.pack('<f', x))[0]


class Machine:
    def __init__(self, inputs, buffers):
        self.temps, self.outputs, self.inputs, self.buffers = {}, {}, inputs, buffers

    def read(self, op, operand):
        at, token, kind, index = operand
        if kind == IMMEDIATE:
            n = 1 if token & 3 == 1 else 4
            raw = [struct.unpack('<f', struct.pack('<I', w))[0] for w in op[at + 1 + (token >> 31):at + 1 + (token >> 31) + n]]
            return raw * 4 if n == 1 else raw
        if kind == TEMP:
            source = self.temps.get(op[index[0]], [0.0] * 4)
        elif kind == INPUT:
            source = self.inputs[op[index[0]]]
        elif kind == CONSTANT:
            source = self.buffers[op[index[0]]][op[index[1]]]
        else:
            raise ValueError(f'reads operand type {kind}')
        mode = (token >> 2) & 3
        if mode == 1:
            picked = [source[(token >> (4 + 2 * i)) & 3] for i in range(4)]
        elif mode == 2:
            picked = [source[(token >> 4) & 3]] * 4
        else:
            picked = list(source)
        extended = op[at + 1] if token >> 31 else 0
        if extended & 0x3F == 1:       # an operand modifier: neg (1), abs (2), abs then neg (3)
            modifier = (extended >> 6) & 0xFF
            if modifier & 2:
                picked = [abs(v) for v in picked]
            if modifier & 1:
                picked = [-v for v in picked]
        return picked

    def write(self, op, operand, values):
        at, token, kind, index = operand
        mask = (token >> 4) & 15
        store_in = self.temps if kind == TEMP else self.outputs
        target = store_in.setdefault(op[index[0]], [0.0] * 4)
        for i in range(4):
            if mask >> i & 1:
                target[i] = f32(values[i])

    def run(self, ops):
        for op in ops:
            code = op[0] & 0x7FF
            if code == RET:
                break
            if code >= FIRST_DECLARATION:
                continue
            args = operands(op)
            if code == SINCOS:
                a = self.read(op, args[2])
                for target, f in ((args[0], math.sin), (args[1], math.cos)):
                    if target[2] != NULL:
                        self.write(op, target, [f(v) for v in a])
                continue
            a = [self.read(op, arg) for arg in args[1:]]
            if code == MOV: r = a[0]
            elif code == ADD: r = [f32(x + y) for x, y in zip(*a)]
            elif code == MUL: r = [f32(x * y) for x, y in zip(*a)]
            elif code == MAD: r = [f32(f32(x * y) + z) for x, y, z in zip(*a)]
            elif code == DP2: r = [f32(f32(a[0][0] * a[1][0]) + f32(a[0][1] * a[1][1]))] * 4
            elif code == DP3: r = [f32(f32(f32(a[0][0] * a[1][0]) + f32(a[0][1] * a[1][1])) + f32(a[0][2] * a[1][2]))] * 4
            elif code == DP4: r = [f32(f32(f32(f32(a[0][0] * a[1][0]) + f32(a[0][1] * a[1][1])) + f32(a[0][2] * a[1][2])) + f32(a[0][3] * a[1][3]))] * 4
            elif code == SQRT: r = [math.sqrt(x) for x in a[0]]
            elif code == RSQ: r = [1.0 / math.sqrt(x) for x in a[0]]
            elif code == FRC: r = [x - math.floor(x) for x in a[0]]
            elif code == UTOF: r = a[0]
            elif code == NE: r = [struct.unpack('<f', struct.pack('<I', 0xFFFFFFFF if x != y else 0))[0] for x, y in zip(*a)]
            elif code == AND:
                r = [struct.unpack('<f', struct.pack('<I', struct.unpack('<I', struct.pack('<f', x))[0] & struct.unpack('<I', struct.pack('<f', y))[0]))[0]
                     for x, y in zip(*a)]
            else:
                raise ValueError(f'opcode {code} is not one the proof knows')
            self.write(op, args[0], r)


def proof(resource, spliced, facts, trials=200):
    """With this frame's wind, time and view carried, the new output is the program's own view position."""
    first, end, position, shift, view, register = facts
    before, after = Program(resource), Program(spliced)
    rng = random.Random(42)
    for _ in range(trials):
        inputs = {i: [f32(rng.uniform(-2, 2)) for _ in range(4)] for i in range(11)}
        inputs[10] = [float(rng.randrange(64))] * 4      # the instance's number, as utof reads it
        buffers = {b: {row: [f32(rng.uniform(-3, 3)) for _ in range(4)] for row in range(32)} for b in range(3)}
        placed = Machine(inputs, buffers)
        placed.run(before.ops[:end])       # the position as the block leaves it: the temporary is used again later
        world = placed.temps[position][:3] + [1.0]
        machine = Machine(inputs, buffers)
        machine.run(before.ops)
        # this frame's view (three rows of our own) and this frame's wind and time, carried
        rows = [[f32(rng.uniform(-1, 1)) for _ in range(4)] for _ in range(3)]
        carried = {b: dict(rows_) for b, rows_ in buffers.items()}
        carried[MATERIAL][CARRIED_WIND] = buffers[MATERIAL][WIND][:3] + [buffers[GLOBALS][SCENE_TIME][1]]
        for row, values in zip(CARRIED_VIEW, rows):
            carried[MATERIAL][row] = values
        again = Machine(inputs, carried)
        again.run(after.ops)
        expected = [f32(f32(f32(f32(r[0] * world[0]) + f32(r[1] * world[1])) + f32(r[2] * world[2])) + f32(r[3] * world[3])) for r in rows]
        if again.outputs[register][:3] != expected or again.outputs[register][3] != 1.0:
            raise ValueError('the previous position with this frame\'s wind and time is not the position')
        if any(again.outputs.get(o) != machine.outputs.get(o) for o in machine.outputs):
            raise ValueError('an output of the program changed')


if __name__ == '__main__':
    for path in sys.argv[1:]:
        data = Path(path).read_bytes()
        kind = 6 if '____11____' in path else 9
        if '_1_________________0_3' in path:
            continue        # the instanced program (r_instancing): its buffers are others, and the motion pass draws no instances
        out, facts = splice(data, kind)
        proof(data, out, facts)
        print(f'{Path(path).name[-40:]}: position r{facts[2]} from {facts[1] - facts[0]} instructions, output o{facts[5]}, {len(data)} -> {len(out)} bytes, proof holds')
