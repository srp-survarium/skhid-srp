"""Patch the 0.26g one-weight SM4 shaders while preserving their existing program and reflection."""
import struct

from dxbc_checksum import checksum


def words(*values):
    return struct.pack(f'<{len(values)}I', *values)


def uint(data, offset):
    return struct.unpack_from('<I', data, offset)[0]


def store(data, offset, value):
    struct.pack_into('<I', data, offset, value)


def string(data, offset):
    return data[offset:data.index(0, offset)].decode('ascii')


def float_bits(value):
    return struct.unpack('<I', struct.pack('<f', value))[0]


class Program:
    def __init__(self, resource):
        pos = 4 + 264 * uint(resource, 0)
        self.header, code = resource[:pos], resource[pos:]
        if code[:4] != b'DXBC' or uint(code, 24) != len(code) or checksum(code) != code[4:20]:
            raise ValueError('invalid game shader container')
        self.chunks = {}
        for i in range(uint(code, 28)):
            offset = uint(code, 32 + 4*i)
            tag, length = struct.unpack_from('<4sI', code, offset)
            self.chunks[tag] = bytearray(code[offset+8:offset+8+length])
        data = self.chunks[b'SHDR']
        tokens = list(struct.unpack(f'<{len(data)//4}I', data))
        self.version = tokens[0]
        if tokens[1] != len(tokens):
            raise ValueError('invalid token count')
        self.ops = []
        i = 2
        while i < len(tokens):
            # Custom data (a program's immediate constant buffer) has its length in its second word.
            length = tokens[i+1] if tokens[i] & 2047 == 53 else (tokens[i] >> 24) & 127
            if not length or i+length > len(tokens):
                raise ValueError('invalid instruction length')
            self.ops.append(tokens[i:i+length])
            i += length
        self.original_ops = len(self.ops)

    def temp(self):
        declaration = next(op for op in self.ops if op[0] == 0x02000068)
        scratch = declaration[1]
        declaration[1] += 1
        return scratch

    def declare(self, instruction):
        i = next(i for i, op in enumerate(self.ops) if op[0] == 0x02000068)
        self.ops.insert(i, instruction)

    def varying(self, register, output, mask=3):
        tag = b'OSGN' if output else b'ISGN'
        sig = self.chunks[tag]
        count, start = struct.unpack_from('<II', sig)
        if start != 8:
            raise ValueError('expected an SM4 signature')
        records_end = start + 24*count
        records = bytearray(sig[start:records_end])
        texcoord = None
        for off in range(0, len(records), 24):
            name = uint(records, off)
            if uint(records, off+16) == register or (
                    string(sig, name) == 'TEXCOORD' and uint(records, off+4) == register):
                raise ValueError(f'varying {register} already in use')
            if string(sig, name) == 'TEXCOORD':
                texcoord = name + 24
            store(records, off, name+24)
        if texcoord is None:
            raise ValueError('expected TEXCOORD semantics')
        # The last byte: the components an output never writes, or those an input reads.
        records.extend(struct.pack('<5IBBH', texcoord, register, 0, 3, register, mask, 15 & ~mask if output else mask, 0))
        self.chunks[tag] = words(count+1, start) + records + sig[records_end:]
        if output:
            self.declare(ins(101, dest(register, mask, OUTPUT)))
        else:
            self.declare(ins(98 | (2 << 11), dest(register, mask, INPUT)))  # linear interpolation

    def vertex_input(self, name, needed):
        sig = self.chunks[b'ISGN']
        for i in range(uint(sig, 0)):
            off = 8+i*24
            if string(sig, uint(sig, off)) != name:
                continue
            register = uint(sig, off+16)
            if sig[off+20] & needed != needed:
                raise ValueError(f'{name} lacks the requested components')
            previous = sig[off+21]
            decl = ins(95, dest(register, previous, INPUT))
            self.ops[self.ops.index(decl)] = ins(95, dest(register, previous | needed, INPUT))
            sig[off+21] |= needed
            return register
        raise ValueError(f'missing input {name}')

    def finish(self):
        tokens = [word for op in self.ops for word in op]
        self.chunks[b'SHDR'] = words(self.version, 2+len(tokens), *tokens)
        stats = self.chunks[b'STAT']
        store(stats, 0, uint(stats, 0) + len(self.ops) - self.original_ops)
        store(stats, 4, next(op[1] for op in self.ops if op[0] == 0x02000068))
        code = bytearray(b'DXBC' + bytes(16) + words(1, 0, len(self.chunks)) + bytes(4*len(self.chunks)))
        for i, (tag, data) in enumerate(self.chunks.items()):
            store(code, 32+4*i, len(code))
            code.extend(tag + words(len(data)) + data)
        store(code, 24, len(code))
        code[4:20] = checksum(code)
        return self.header + code


# SM4 tokenized operands. Masks are XYZW bits; source swizzles below are used
# only on 2D coordinates or a single, explicitly selected component.
TEMP, INPUT, OUTPUT = 0, 1, 2


def ins(opcode, *operands):
    args = [word for operand in operands for word in operand]
    return [(1+len(args)) << 24 | opcode, *args]


def dest(register, mask, kind=TEMP):
    return [0x100002 | kind << 12 | mask << 4, register]


def scalar(register, component, kind=TEMP):
    return [0x10000a | kind << 12 | component << 4, register]


def pair(register, kind=TEMP):
    return [0x100046 | kind << 12, register]


def value(number):
    return [0x4001, number]


def swizzled(register, components, kind=TEMP):
    swizzle = sum('xyzw'.index(c) << 2*i for i, c in enumerate(components))
    return [0x100006 | kind << 12 | swizzle << 4, register]


def vector(*numbers):
    return [0x4002, *(float_bits(n) for n in numbers)]


def reswizzled(operand, components):
    return [operand[0] & ~0xff0 | swizzled(0, components)[0] & 0xff0, *operand[1:]]


def atlas(program, scratch, tag):
    """Decode exactly the six bytes that unwrap.cpp writes. tag.x is true for a tagged vertex."""
    bone = program.vertex_input('BLENDINDICES', 14)
    normal = program.vertex_input('NORMAL', 8)
    tangent = program.vertex_input('TANGENT', 8)
    binormal = program.vertex_input('BINORMAL', 8)
    # The three frame .w inputs are UNORM8. Round their decoded floats to
    # the nearest integer before comparing the tag or reconstructing V.
    body = []
    for component, register in enumerate((normal, tangent, binormal)):
        body.append(ins(50, dest(tag, 1 << component), scalar(register, 3, INPUT),
                        value(float_bits(255)), value(float_bits(.5))))
    body.extend([
        ins(28, dest(tag, 7), [0x100e46, tag]),  # ftou XYZ
        ins(35, dest(scratch, 1), scalar(bone, 2, INPUT), value(256), scalar(bone, 1, INPUT)),
        ins(35, dest(scratch, 2), scalar(tag, 1), value(256), scalar(bone, 3, INPUT)),
        ins(32, dest(tag, 1), scalar(tag, 0), value(ord('S'))),
        ins(32, dest(tag, 4), scalar(tag, 2), value(ord('D'))),
        ins(1, dest(tag, 1), scalar(tag, 0), scalar(tag, 2)),
        ins(86, dest(scratch, 3), pair(scratch)),
        ins(56, dest(scratch, 3), pair(scratch), value(float_bits(1 / 65535))),
    ])
    return body


def bake_vertex(resource):
    p = Program(resource)
    p.varying(8, output=True)
    p.varying(9, output=True, mask=15)
    p.varying(10, output=True, mask=7)
    scratch, tag = p.temp(), p.temp()
    decode = atlas(p, scratch, tag)
    position = p.vertex_input('POSITION', 7)
    normal = p.vertex_input('NORMAL', 7)
    # Native: clip.xy = 2 * frac(material_uv) - 1. The native Y flip follows
    # this block; o7.xy carries the source UV for the material (and an
    # untagged mesh's camouflage).
    indices = [i for i, op in enumerate(p.ops) if op[:5] == [0xf000032, 0x100032, 1, 0x100086, 0]
               and op[-4:] == [float_bits(-1), float_bits(-1), 0, 0]]
    if len(indices) != 1:
        raise ValueError('unrecognized native unwrap projection')
    at = indices[0]
    material = p.vertex_input('TEXCOORD', 3)
    old_projection, old_uv = p.ops[at:at+2]
    if old_uv != [0x5000036, 0x102032, 7, 0x100086, 0]:
        raise ValueError('unrecognized material coordinates')
    p.ops[at:at+2] = decode + [
        ins(55, dest(scratch, 3), scalar(tag, 0), pair(scratch), old_uv[3:]),
        ins(54, dest(8, 3, OUTPUT), pair(scratch)),
        old_projection[:3] + pair(scratch) + old_projection[5:],
        # Preserve unwrapped source coordinates on a triangle crossing a
        # sampler wrap boundary. Untagged assets get the stock shader result.
        ins(55, old_uv[1:3], scalar(tag, 0), pair(material, INPUT), old_uv[3:]),
        # For the camouflage's projection: o9 the bind-pose position and
        # whether the mesh is tagged (1.0) or not (0.0), o10 the normal, both
        # in the model's space, decoded as the native skinning does.
        ins(54, dest(9, 7, OUTPUT), swizzled(position, 'xyzx', INPUT)),
        ins(1, dest(9, 8, OUTPUT), scalar(tag, 0), value(float_bits(1))),
        ins(50, dest(10, 7, OUTPUT), swizzled(normal, 'zyxz', INPUT), vector(2, 2, 2, 0), vector(-1, -1, -1, 0)),
    ]
    return p.finish()


# A tagged mesh's camouflage is projected from the model's three axes (X across
# the gun, Y up, Z along the barrel; the bind pose, one space for every surface
# of the model), one tile every TILE metres divided by data/camo_scale (12 cm
# at the stock 4.0): its size, shape and continuity across parts follow the
# model, not the textures' layouts.
#
# Where a part turns from one axis to another (a round handguard, a grip) the
# three projections are not blended (a blend shows both patterns at once, a
# ghost along every 45-degree line) but chosen texel by texel by the pattern
# itself: projection i scores w_i * (LIFT + sqrt(luminance_i)), w_i the
# normal's squared component, and the projections within DEPTH of the best
# score are mixed by their margins. On a face along an axis that axis wins
# everywhere; in the band between two (about 15 degrees wide for the game's
# camouflages, 30 at most for black on white) the brighter shapes of either
# pattern win, so the change follows the pattern's own outlines, with a soft
# edge of DEPTH. The colour's choice is kept for the smoothness (the paint's
# finish follows its colour). An axis's weight is zero where its normal
# component is, so the projection of the side facing away from it, shifted
# half a tile so that the two sides of the gun are not mirror images, changes
# where it is never chosen.
TILE = 0.48
LIFT = 0.5
DEPTH = 0.05
LUMINANCE = (0.2126, 0.7152, 0.0722)
CAMOUFLAGE = ('t_camouflage_diffuse', 't_camouflage_smoothness')


def projected_camouflage(p):
    """Replace each camouflage colour and smoothness sample by the projection for a tagged mesh.

    The native sample stays as it was, in the else branch of the tag's test,
    and the instructions added before it write only temps of their own:
    untagged meshes (characters) bake as before.
    """
    slots = {name: slot for name, _, kind, slot, count in resources(p.chunks[b'RDEF'])
             if kind == 2 and name in CAMOUFLAGE and count == 1}
    # Native: camouflage_uv = material_uv * camouflage_scale, in .zw of a temp.
    scales = [i for i, op in enumerate(p.ops) if op[0] == 0x8000038 and op[1] == 0x1000c2
              and op[3:5] == swizzled(7, 'xxxy', INPUT) and op[5] == 0x208406]
    if len(scales) != 1:
        raise ValueError('unrecognized camouflage coordinates')
    at = scales[0]
    native, scale = swizzled(p.ops[at][2], 'zwzz'), p.ops[at][5:8]
    samples = [op for op in p.ops if op[0] & 2047 in (69, 70, 71, 72, 73, 74)
               and op[3:5] == native and op[6] in slots.values()]
    if any(op[0] != 0xb000048 or op[9:] != value(0) for op in samples):
        raise ValueError('unrecognized camouflage samples')
    colour = [op[5:] for op in samples if op[6] == slots.get(CAMOUFLAGE[0])]
    if not colour:
        raise ValueError('no camouflage colour sample')
    weight, near, far, scratch, score = (p.temp() for _ in range(5))
    tile = 1 / TILE
    setup = [
        ins(49, dest(weight, 8), value(float_bits(.5)), scalar(9, 3, INPUT)),  # tagged
        ins(56, dest(weight, 7), swizzled(10, 'xyzx', INPUT), swizzled(10, 'xyzx', INPUT)),
        ins(16, dest(scratch, 1), swizzled(weight, 'xyzx'), vector(1, 1, 1, 0)),
        ins(52, dest(scratch, 1), scalar(scratch, 0), value(float_bits(1e-30))),
        ins(14, dest(weight, 7), swizzled(weight, 'xyzx'), swizzled(scratch, 'xxxx')),
        ins(49, dest(scratch, 7), swizzled(10, 'xyzx', INPUT), vector(0, 0, 0, 0)),
        ins(1, dest(scratch, 7), swizzled(scratch, 'xyzx'), vector(.5, .5, .5, 0)),
        # X: (z, -y), Y: (z, x), Z: (x, -y), in tiles.
        ins(56, dest(near, 15), swizzled(9, 'zyzx', INPUT), vector(tile, -tile, tile, tile)),
        ins(56, dest(near, 15), swizzled(near, 'xyzw'), reswizzled(scale, 'xyxy')),
        ins(0, dest(near, 15), swizzled(near, 'xyzw'), swizzled(scratch, 'xxyy')),
        ins(56, dest(far, 3), swizzled(9, 'xyxx', INPUT), vector(tile, -tile, 0, 0)),
        ins(56, dest(far, 3), swizzled(far, 'xyxx'), reswizzled(scale, 'xyxx')),
        ins(0, dest(far, 3), swizzled(far, 'xyxx'), swizzled(scratch, 'zzzz')),
        # The scores, from the camouflage's colour in the three projections.
        ins(72, dest(scratch, 15), swizzled(near, 'xyxx'), *split(colour[0])),
        ins(16, dest(score, 1), swizzled(scratch, 'xyzx'), vector(*LUMINANCE, 0)),
        ins(72, dest(scratch, 15), swizzled(near, 'zwzz'), *split(colour[0])),
        ins(16, dest(score, 2), swizzled(scratch, 'xyzx'), vector(*LUMINANCE, 0)),
        ins(72, dest(scratch, 15), swizzled(far, 'xyxx'), *split(colour[0])),
        ins(16, dest(score, 4), swizzled(scratch, 'xyzx'), vector(*LUMINANCE, 0)),
        ins(75, dest(score, 7), swizzled(score, 'xyzx')),
        ins(0, dest(score, 7), swizzled(score, 'xyzx'), vector(LIFT, LIFT, LIFT, 0)),
        ins(56, dest(score, 7), swizzled(score, 'xyzx'), swizzled(weight, 'xyzx')),
        ins(52, dest(score, 8), scalar(score, 0), scalar(score, 1)),
        ins(52, dest(score, 8), scalar(score, 3), scalar(score, 2)),
        ins(50, dest(score, 8), scalar(score, 3), value(float_bits(-1)), value(float_bits(DEPTH))),
        ins(0, dest(score, 7), swizzled(score, 'xyzx'), swizzled(score, 'wwww')),  # DEPTH above the best
        ins(52, dest(score, 7), swizzled(score, 'xyzx'), vector(0, 0, 0, 0)),
        ins(16, dest(scratch, 1), swizzled(score, 'xyzx'), vector(1, 1, 1, 0)),
        ins(14, dest(weight, 7), swizzled(score, 'xyzx'), swizzled(scratch, 'xxxx')),
    ]
    edited = []
    for i, op in enumerate(p.ops):
        if op not in samples:
            edited.append(op)
            if i == at:
                edited.extend(setup)
            continue
        target, rest = op[1:3], op[5:]
        if (target[0] >> 12) & 255 != TEMP:
            raise ValueError('unrecognized camouflage sample destination')
        result = swizzled(target[1], 'xyzw')
        edited.extend([
            ins(31 | 1 << 18, scalar(weight, 3)),
            ins(72, target, swizzled(near, 'xyxx'), *split(rest)),
            ins(56, target, result, swizzled(weight, 'xxxx')),
            ins(72, dest(scratch, 15), swizzled(near, 'zwzz'), *split(rest)),
            ins(50, target, swizzled(scratch, 'xyzw'), swizzled(weight, 'yyyy'), result),
            ins(72, dest(scratch, 15), swizzled(far, 'xyxx'), *split(rest)),
            ins(50, target, swizzled(scratch, 'xyzw'), swizzled(weight, 'zzzz'), result),
            ins(18),
            op,
            ins(21),
        ])
    p.ops = edited


def split(operands):
    """A sample's resource, sampler and level operands, as ins() takes them."""
    return operands[:2], operands[2:4], operands[4:]


def bake_pixel(resource):
    p = Program(resource)
    p.varying(8, output=False)
    p.varying(9, output=False, mask=15)
    p.varying(10, output=False, mask=7)
    # Only the accumulated decal uses atlas_uv * viewport_size_scale.
    # AOAC and all four base texture channels use material_uv; the
    # camouflage, on tagged meshes, the model's position.
    matches = [op for op in p.ops if len(op) == 8 and op[0] & 2047 == 56
               and op[3:5] == pair(7, INPUT) and op[5:] == [0x208046, 0, 8]]
    if len(matches) != 1:
        raise ValueError('unrecognized decal accumulation lookup')
    matches[0][4] = 8
    projected_camouflage(p)
    return p.finish()


def draw_vertex(resource):
    p = Program(resource)
    p.varying(15, output=True)
    scratch, tag = p.temp(), p.temp()
    if p.ops[-1] != [0x0100003e]:
        raise ValueError('unexpected end of vertex shader')
    p.ops[-1:-1] = atlas(p, scratch, tag) + [
        ins(55, dest(15, 3, OUTPUT), scalar(tag, 0), pair(scratch), value(float_bits(-1)))]
    return p.finish()


CHANNELS = ('t_base', 't_normal', 't_fresnel', 't_roughness')


def resources(reflection):
    count, start = struct.unpack_from('<II', reflection, 8)
    for i in range(count):
        offset = start + i*32
        name, kind, _, _, _, slot, length, _ = struct.unpack_from('<8I', reflection, offset)
        yield string(reflection, name), name, kind, slot, length


# The float4 of deferred_material_parameters that carries the channel flags:
# unused by every gbuffer_pass.ps program the pack patches. Every patched
# program renames the same field, so the one buffer name has one layout.
CHANNEL_FIELD = 'sequence_parameters'
CHANNEL_HOST = b'srp_weapon_bake_channels'


def channel_constant(program):
    """Give the shader its own material buffer and the named four-channel host.

    CHANNEL_FIELD becomes srp_weapon_bake_channels. A distinct buffer name
    (as long as the original) keeps updates out of the engine's ordinary
    material buffer.
    """
    r = program.chunks[b'RDEF']
    source = 'deferred_material_parameters'
    target = b'srp_dual_material_parameters'
    bindings = list(resources(r))
    slot, = (slot for name, _, kind, slot, _ in bindings if name == source and kind == 0)
    count, start = struct.unpack_from('<II', r)
    buffer, = (start+i*24 for i in range(count) if string(r, uint(r, start+i*24)) == source)
    name, fields, field_start = struct.unpack_from('<3I', r, buffer)
    field, = (field_start+j*24 for j in range(fields) if string(r, uint(r, field_start+j*24)) == CHANNEL_FIELD)
    _, offset, size, flags, type_info, _ = struct.unpack_from('<6I', r, field)
    if flags & 2 or size != 16 or offset % 16 or struct.unpack_from('<4H', r, type_info) != (1, 3, 1, 4):
        raise ValueError(f'{CHANNEL_FIELD} is no unused float4')
    store(r, field, len(r))
    store(r, field+12, flags | 2)
    r.extend(CHANNEL_HOST + b'\0')
    r.extend(bytes(-len(r) % 4))
    for at in {name} | {at for text, at, kind, _, _ in bindings if kind == 0 and text == source}:
        r[at:at+len(target)] = target
    declaration, = (op for op in program.ops if op[0] & 2047 == 89 and op[2] == slot)
    index = offset // 16
    declaration[3] = max(declaration[3], index+1)
    return slot, index


def channel_offset(resource):
    """The byte offset of srp_weapon_bake_channels in a patched program's buffer."""
    r = Program(resource).chunks[b'RDEF']
    count, start = struct.unpack_from('<II', r)
    offsets = set()
    for i in range(count):
        _, fields, field_start = struct.unpack_from('<3I', r, start+i*24)
        for j in range(fields):
            field = field_start+j*24
            if string(r, uint(r, field)) == CHANNEL_HOST.decode():
                offsets.add(uint(r, field+4))
    offset, = offsets
    return offset


# An exact, nonzero Fresnel floor marks a four-pose colour sheet. The
# original Fresnel green is in the sheet's alpha at normal model UVs.
POSE_SHEET = 2 ** -17
POSE_SIZE = 2048
POSE_TILE = 24
POSE_BORDER = 4


def pose_samples(program, samples, cb, index, prefix):
    """A sparse, full-resolution overlay for the eleven crabs. Keep the native base draw."""
    by_channel = {c: op for op, c in samples}
    if not {0, 2} <= by_channel.keys():
        return
    base, fresnel = by_channel[0], by_channel[2]
    if (len(samples) != len(by_channel) or base[1] != 0x1000f2
            or fresnel[1] != 0x1000f2 or fresnel[5] != 0x107e46):
        raise ValueError('unexpected pose sample destinations or swizzle')
    r = program.chunks[b'RDEF']
    count, start = struct.unpack_from('<II', r)
    buf, = (start+i*24 for i in range(count) if string(r, uint(r, start+i*24)) == 'srp_dual_material_parameters')
    _, fields, first = struct.unpack_from('<3I', r, buf)
    spec, = (first+i*24 for i in range(fields)
             if string(r, uint(r, first+i*24)) == 'specular_fresnel_roughness_parameters')
    if uint(r, spec+4) != 0 or uint(r, spec+8) != 16 or not uint(r, spec+12) & 2:
        raise ValueError('unexpected material parameters')
    flags, uv = program.temp(), program.temp()
    # x is the tagged surface with the original Fresnel texture. y is
    # a fractional x coordinate sent only for unbaked foreground draws.
    prefix.extend([
        ins(32, dest(flags, 1), [0x20800a, cb, 0], value(float_bits(POSE_SHEET))),  # ieq
        ins(32, dest(flags, 2), [0x20802a, cb, index], value(0)),
        ins(1, dest(flags, 1), scalar(flags, 0), scalar(flags, 1)),
        ins(26, dest(flags, 2), [0x20800a, cb, index]),  # frc
        ins(1, dest(flags, 2), scalar(flags, 1), scalar(flags, 0)),
    ])
    after = program.ops.index(fresnel) + 1
    f = fresnel[2]
    program.ops[after:after] = [
        ins(55, dest(f, 2), scalar(flags, 0), scalar(f, 3), scalar(f, 1)),
    ]
    after = program.ops.index(base) + 1
    # The 2048 square holds four quadrants of padded tiles. A central
    # directory has one solid BC block for each 24x24 source tile. A zero
    # green channel leaves the native diffuse sample alone, including
    # while streaming (all lower mips have empty directories).
    stride = POSE_TILE + 2 * POSE_BORDER
    grid = (POSE_SIZE + POSE_TILE - 1) // POSE_TILE
    first = ((POSE_SIZE // 4 - grid) // 2 * 4 + 2) / POSE_SIZE
    addr, dx, dy = program.temp(), program.temp(), program.temp()
    tex = fresnel[5:7]
    sampler = base[7:]
    program.ops[after:after] = [
        ins(31 | (1 << 18), scalar(flags, 1)),  # if_nz, uniform over the draw
        # Derive the footprint before wrapping UVs or looking up the
        # individual tile. A tile boundary must never select a coarse mip.
        ins(11, dest(dx, 3), pair(7, INPUT)),
        ins(12, dest(dy, 3), pair(7, INPUT)),
        ins(15, dest(flags, 4), pair(dx), pair(dx)),
        ins(15, dest(flags, 8), pair(dy), pair(dy)),
        ins(52, dest(flags, 4), scalar(flags, 2), scalar(flags, 3)),
        ins(49, dest(flags, 4), scalar(flags, 2), value(float_bits((POSE_BORDER / POSE_SIZE)**2))),
        ins(26, dest(uv, 3), pair(7, INPUT)),
        ins(56, dest(uv, 3), pair(uv), value(float_bits(POSE_SIZE / POSE_TILE))),
        ins(65, dest(addr, 3), pair(uv)),  # floor
        ins(50, dest(addr, 3), pair(addr), value(float_bits(4 / POSE_SIZE)), value(float_bits(first))),
        ins(72, dest(addr, 15), pair(addr), tex, sampler, value(0)),
        ins(1, dest(flags, 4), scalar(flags, 2), scalar(addr, 1)),
        ins(31 | (1 << 18), scalar(flags, 2)),
        # The sheet uses the same sRGB read as the base. Recover the
        # directory's five-bit R and B coordinates. Rounding gives the
        # right answer even at codes 0 and 1 on the linear toe.
        ins(52, dest(addr, 3), swizzled(addr, 'xzxx'), value(float_bits(1e-6))),
        ins(47, dest(addr, 3), pair(addr)),
        ins(56, dest(addr, 3), pair(addr), value(float_bits(1 / 2.4))),
        ins(25, dest(addr, 3), pair(addr)),
        ins(50, dest(addr, 3), pair(addr), value(float_bits(31 * 1.055)), value(float_bits(-31 * .055))),
        ins(52, dest(addr, 3), pair(addr), value(0)),
        ins(64, dest(addr, 3), pair(addr)),  # round_ne
        # The two signed directions pick the quadrant, mirrored about
        # the sheet centre. Only the slot positions are mirrored.
        ins(50, dest(addr, 3), pair(addr), value(float_bits(-4 * stride / POSE_SIZE)),
            value(float_bits(2 - 2 * stride / POSE_SIZE))),
        ins(0, dest(flags, 12), [0x208406, cb, index], value(float_bits(-.5))),
        ins(50, dest(addr, 3), pair(addr), swizzled(flags, 'zwzw'), value(float_bits(.5))),
        ins(26, dest(uv, 3), pair(uv)),
        ins(0, dest(uv, 3), pair(uv), value(float_bits(-.5))),
        ins(50, dest(uv, 3), pair(uv), value(float_bits(POSE_TILE / POSE_SIZE)), pair(addr)),
        ins(73, dest(base[2], 7), pair(uv), [base[5], fresnel[6]], sampler, pair(dx), pair(dy)),
        ins(21),
        ins(21),
    ]


def draw_pixel(resource):
    p = Program(resource)
    slots = {slot: CHANNELS.index(name) for name, _, kind, slot, count in resources(p.chunks[b'RDEF'])
             if kind == 2 and name in CHANNELS and count == 1}
    if not slots:
        return resource
    samples = []
    for op in p.ops:
        # Every native gbuffer read of these texture slots is a 2D sample
        # from TEXCOORD6.xy (v7). Refuse a changed material program rather
        # than silently overriding e.g. a later parallax displacement.
        if op[0] & 2047 in (69, 70, 71, 72, 73, 74) and len(op) > 6 and (op[5] >> 12) & 255 == 7 and op[6] in slots:
            if op[0] & 2047 != 69 or op[3:5] != pair(7, INPUT):
                raise ValueError('unrecognized native material sample')
            samples.append((op, slots[op[6]]))
    if not samples:
        return resource
    p.varying(15, output=False)
    cb, index = channel_constant(p)
    mask = p.temp()
    valid = p.temp()
    prefix = [ins(29, dest(valid, 1), scalar(15, 0, INPUT), value(0)),
              ins(29, dest(mask, 15), [0x208e46, cb, index], value(float_bits(1))),
              ins(1, dest(mask, 15), scalar(valid, 0), swizzled(mask, 'xyzw'))]
    pose_samples(p, samples, cb, index, prefix)
    coordinates = {}
    for channel in sorted({channel for _, channel in samples}):
        uv = p.temp()
        coordinates[channel] = uv
        prefix.append(ins(55, dest(uv, 3), scalar(mask, channel), pair(15, INPUT), pair(7, INPUT)))
    for op, channel in samples:
        op[3:5] = pair(coordinates[channel])
    at = next(i for i, op in enumerate(p.ops) if op[0] == 0x02000068) + 1
    while at < len(p.ops) and p.ops[at][0] & 2047 in (105, 106):
        at += 1
    p.ops[at:at] = prefix
    return p.finish()


FAMILIES = {
    'vertex_base_unwrap.vs': bake_vertex,
    'bake_decal_composition.ps': bake_pixel,
    'vertex_base.vs': draw_vertex,
    'gbuffer_pass.ps': draw_pixel,
}
