"""The last few SM4 instruction schedules for the 0.26g reference build.

Input is the DXBC just compiled from stock/. This module deliberately has no
access to resources.db, permutation names or expected outputs. An unfamiliar
program passes through unchanged. recover.py verify compares the *whole*
result with stock separately and reports direct and scheduled results apart.
The normal fxc, check, tables and content pack paths do not call this code.
"""
import hashlib
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'scripts/weapon-decal-uv'))
from shaders import Program, ins, dest, scalar, swizzled, value, vector, reswizzled, float_bits, uint, store


def arguments(op):
    """Split an ordinary instruction. We only change directly indexed operands."""
    at = 1
    while at < len(op):
        start = at
        token = op[at]
        at += 1
        while op[at - 1] >> 31:
            at += 1
        size = (token >> 20) & 3
        if any((token >> (22 + 3*i)) & 7 for i in range(size)):
            raise ValueError('relative index in scheduled instruction')
        at += size
        if (token >> 12) & 255 == 4:
            at += 1 if token & 3 == 1 else 4
        if at > len(op):
            raise ValueError('truncated operand')
        yield op[start:at]


def register(name, output=False):
    """r2.yz as a write mask, r2.y as a scalar read, r2.yzyy as a vector read."""
    number, components = name.removeprefix('-r' if name.startswith('-') else 'r').split('.')
    if output:
        return dest(int(number), sum(1 << 'xyzw'.index(c) for c in components))
    if len(components) == 1:
        arg = scalar(int(number), 'xyzw'.index(components))
    else:
        arg = swizzled(int(number), components)
    if name.startswith('-'):
        arg = [arg[0] | 1 << 31, 1 | (1 << 6), *arg[1:]]
    return arg


def place(op, *slots):
    """Change only the operands named. None keeps an operand. A swizzle
    without a register changes the lanes of an input or a literal vector.
    A 'breakc' takes a scalar input in its first slot.
    """
    args = list(arguments(op))
    for i, slot in enumerate(slots):
        if slot is None:
            continue
        if isinstance(slot, list):
            args[i] = slot
        elif slot.startswith('.'):
            if args[i][0] == 0x4002:
                args[i] = [args[i][0], *(args[i][1 + 'xyzw'.index(c)] for c in slot[1:])]
            else:
                args[i] = reswizzled(args[i], slot[1:])
        else:
            args[i] = register(slot, i == 0 and op[0] & 2047 != 3)
    return ins(op[0] & 0xffffff, *args)


def distortion(code, stats):
    # Two independent normal decodes. Keep the first reciprocal length in
    # r1.x while the second sample and its length use r3 and r0.w.
    code[15] = place(code[15], 'r1.x')
    code[16] = place(code[16], 'r3.xyzw')
    code[17] = place(code[17], 'r3.xy', 'r3.wyww')
    code[18] = place(code[18], 'r0.w', 'r3.xyxx', 'r3.xyxx')
    code[19] = place(code[19], 'r0.w', '-r0.w')
    code[20] = place(code[20], 'r0.w', 'r0.w')
    code[21] = place(code[21], 'r3.z', 'r0.w')
    code[22] = place(code[22], 'r3.w', '-r3.y')
    code[23] = place(code[23], 'r0.w', 'r3.xzwx', 'r3.xzwx')
    code[24] = place(code[24], 'r0.w', 'r0.w')
    code[25] = place(code[25], 'r1.yz', 'r0.wwww', 'r3.xxwx')
    code[26] = place(code[26], None, None, 'r1.xxxx', 'r1.yzyy')


def first_length(at, component):
    # The other two distortion variants keep the first squared length
    # in the free lane of the sample coordinates until the rsq.
    def schedule(code, stats):
        code[at] = place(code[at], component)
        code[at + 1] = place(code[at + 1], None, component)
    return schedule


def probe(code, stats):
    # Place the middle loop's count with its sum. Keep inner sum in r4.yzw,
    # count in r5.x and induction variable in r5.y. Accumulate before counting.
    code[16] = place(code[16], 'r3.w')
    code[17] = place(code[17], 'r4.x')
    for base, counter, test in ((19, 'r4.x', 'r4.y'), (27, 'r5.y', 'r5.z')):
        code[base] = place(code[base], test, None, counter)
        code[base + 1] = place(code[base + 1], test)
        code[base + 2] = place(code[base + 2], test, counter)
        code[base + 3] = place(code[base + 3], None, test)
    code[23] = place(code[23], 'r4.yzw', 'r3.xxyz')
    code[24] = place(code[24], 'r5.x', 'r3.w')
    code[25] = place(code[25], 'r5.y')
    code[31] = place(code[31], 'r5.z')
    code[32] = place(code[32], 'r5.z', 'r5.z')
    code[33] = place(code[33], None, None, 'r5.zzzz')
    code.insert(44, code.pop(39))
    code[41] = place(code[41], 'r6.xyz', 'r6.xyzx')
    code[42] = place(code[42], 'r6.xyz', None, 'r6.xyzx')
    code[43] = place(code[43], 'r4.yzw', 'r6.xxyz', '.wxyz', 'r4.yyzw')
    code[44] = place(code[44], 'r5.x', 'r5.x')
    code[45] = place(code[45], 'r5.y', 'r5.y')
    code[47] = place(code[47], None, 'r4.yzwy')
    code[48] = place(code[48], 'r3.w', 'r5.x')
    code[49] = place(code[49], 'r4.x', 'r4.x')
    code[52] = place(code[52], None, 'r3.w')
    adjust(stats, MOVES, -1)


def fog(code, stats):
    # Keep both coordinates together across the inner loop.
    code[9] = place(code[9], 'r2.x')
    code[10] = place(code[10], 'r2.x')
    code[12] = place(code[12], 'r2.xy', 'r1.xyxx', '.zwzz')
    code[13] = place(code[13], 'r2.xy', 'r2.xyxx', '.ywxz', '.xyxx')
    code[14] = place(code[14], None, 'r2.xyxx')


def hemisphere(code, stats):
    # Last of the 32 unrolled directions. Issue the long tap before
    # computing the expected depths, then keep the two short UVs in r0.
    depth, far, near, sample = code[748:752]
    code[748:752] = [
        place(far, 'r1.xy', 'r0.xyxx', '.zwxy', '.xyxx'),
        place(sample, 'r4.xyzw', 'r1.xyxx'),
        depth,
        place(near, 'r0.xyzw'),
    ]
    code[752] = place(code[752], None, 'r0.xyxx')
    code[753] = place(code[753], 'r0.xyzw', 'r0.zwzz')
    code[754] = place(code[754], 'r4.y', 'r0.x')
    code[755] = place(code[755], 'r4.x')
    code[756] = place(code[756], None, '-r4.xyzx')


def resolve(code, stats):
    # Both tables use corner = 3 - quadrant. Take it once before the
    # shift instead of -(quadrant << 2) + 12 and a separate 3 - quadrant.
    code[26] = place(code[47], None, None, '-r1.x')
    code[49] = place(code[49], None, 'r2.xyzw', 'r1.xyzw')
    del code[47], code[28]
    adjust(stats, INTEGER, -2)


def rain(code, stats):
    # Preserve the shipped evaluation order, including rounding. With v the
    # velocity, compute offset = 25 * (w + 1) and then
    # mad(50 * v, phase, -(offset * v)). fxc re-associates the products.
    velocity, scale, product, half, combine = code[20:25]
    code[20:25] = [
        place(half, 'r1.x', 'r1.x', value(float_bits(25.0))),
        velocity,
        place(product, 'r2.xyz', 'r1.xxxx', 'r1.yzwy'),
        place(scale, 'r3.xyz'),
        place(combine, None, 'r3.xyzx', None, '-r2.xyzx'),
    ]


def terrain(code, stats):
    # The degenerate post-process vertex type with height mask 3. Preserve
    # fxc's own NaN payloads. Pack the three live parallax results in y,z,x.
    code[11] = place(code[11], 'r0.y')
    code[12] = place(code[12], 'r1.x', None, 'r0.y')
    code[14] = place(code[14], 'r0.y', None, 'r0.y')
    code[15] = place(code[15], 'r0.y', None, 'r1.x', '-r0.y')
    code[16] = place(code[16], 'r0.z', None, 'r1.x')
    code[17] = place(code[17], 'r0.y', 'r0.y', 'r0.z')
    code[18] = place(code[18], 'r0.y', '-r0.y')
    # Layer 2's coordinate pair in zw, exit test in r1.z.
    code[19] = place(code[19], 'r0.zw')
    code[22] = place(code[22], 'r1.z')
    code[23] = place(code[23], 'r1.z')
    for at in (24, 29):
        code[at] = place(code[at], 'r0.zw', 'r0.zzzw', '.xwyz')
        code[at + 1] = place(code[at + 1], None, 'r0.zwzz')
    code[31] = place(code[31], 'r0.z')
    code[32] = place(code[32], 'r0.w', None, 'r0.z')
    code[33] = place(code[33], 'r1.x')
    code[34] = place(code[34], 'r0.z', 'r0.z', 'r1.x')
    code[35] = place(code[35], 'r0.z', None, 'r0.w', '-r0.z')
    code[36] = place(code[36], 'r0.w', 'r0.w', '-r1.x')
    code[37] = place(code[37], 'r0.z', 'r0.z', 'r0.w')
    code[38] = place(code[38], 'r0.z', '-r0.z')
    # Layer 3 can initialize (uv, height, bound) together in r1. The
    # executable STAT also counts four fewer internal moves.
    code[39:41] = [place(code[39], 'r1.xyzw', vector(0, 0, 0, 1))]
    adjust(stats, MOVES, -5)
    code[41] = place(code[41], 'r0.w', 'r1.z', 'r1.w')
    code[42] = place(code[42], 'r0.w')
    code[43] = place(code[43], 'r1.xy', 'r1.xyxx', '.zwxy')
    code[44] = place(code[44], None, 'r1.xyxx')
    code[45] = place(code[45], 'r1.w', 'r1.w')
    code[46] = place(code[46], 'r1.z')
    code[48] = place(code[48], 'r0.xw', 'r1.xxxy', '.zxyw')
    code[49] = place(code[49], None, 'r0.xwxx')
    code[50] = place(code[50], 'r0.x', 'r1.w')
    code[51] = place(code[51], None, None, 'r0.x')
    code[52] = place(code[52], None, '-r1.z', 'r1.w')
    code[53] = place(code[53], 'r0.x', 'r0.x')
    code[54] = place(code[54], 'r0.x', 'r1.w', None, '-r0.x')
    code[56] = place(code[56], 'r0.x', 'r0.x')
    code[57] = place(code[57], 'r0.x', '-r0.x')
    # Diffuse and normal lookups take those results in the same order.
    for diffuse, normal, component in ((66, 108, 'y'), (76, 136, 'z'), (81, 150, 'x')):
        for use in (diffuse, normal):
            code[use] = place(code[use], None, 'r0.' + component * 4)
    for dp2 in (110, 124, 138):
        code[dp2] = place(code[dp2], 'r0.y')
        code[dp2 + 1] = place(code[dp2 + 1], 'r0.y', '-r0.y')
        code[dp2 + 2] = place(code[dp2 + 2], 'r0.y', 'r0.y')
        code[dp2 + 3] = place(code[dp2 + 3], None, 'r0.y')
        code[dp2 + 5] = place(code[dp2 + 5], 'r0.y')
        code[dp2 + 6] = place(code[dp2 + 6], 'r0.y', 'r0.y')
        code[dp2 + 7] = place(code[dp2 + 7], None, 'r0.yyyy')


# STAT offsets, DWORDs. Program.finish accounts for the instruction total.
INTEGER, MOVES = 5, 19


def adjust(stats, field, delta):
    store(stats, 4 * field, uint(stats, 4 * field) + delta)


# SHA-256 of fxc's input to this step (SHDR only). Programs with different
# reflection can have the same executable instructions. Pin the entire
# stream before relying on any register assignment or instruction order.
SCHEDULES = {
    '7d641615a1196bb65b42f9d138981cf6063472f4230670483372d67d351c5d9b': distortion,
    '75d4db2872b40cba678eaa43714c73dc37daab288e147d21726cb817cad04962': first_length(14, 'r1.x'),
    'd185184069d0be900957bb94e54e0f90faead60b76e20264e4df48990e5dd7b2': first_length(23, 'r4.x'),
    '9c5d29b393f8d14f5923a6618bba06e1d03e585aad7007dd59da1d5ad7302fcb': probe,
    'cddeac8d1057d96e0b1deefef581971bba40341c36fb37f1760d74ac27f08625': fog,
    '338bb30d614f0981f76ee8d9536256ace396144b35b61fc47769197db48e5bee': hemisphere,
    '7eed515ee434a6d4bddfe87591745e1f0c181e7add8dc69b501cd22d3ed119df': resolve,
    '185be7f2ebc4aec8d61a3d32e7e1dc0aa12f8a89bc2f64d026bbf9f8d3a35352': rain,
    '565ff332e17a17071fe825fa7db8b6d268b6ec9b0cdfa665b882fa8f56f7e545': terrain,
}


def finish(compiled):
    """Emit the reference program, never a game resource or content pack."""
    key = hashlib.sha256(compiled.chunks['SHDR']).hexdigest()
    schedule = SCHEDULES.get(key)
    if schedule is None:
        return compiled.data
    # Program reads a 0.26g resource with an include count before the DXBC.
    program = Program(bytes(4) + compiled.data)
    declarations, _ = compiled.instructions()
    code = program.ops[len(declarations):]
    schedule(code, program.chunks[b'STAT'])
    program.ops[len(declarations):] = code
    return program.finish()[4:]
