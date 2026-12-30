#!/usr/bin/env python3
"""Show that a skin scattering program with its Poisson table constant draws what the shipped one draws.

    skin_scattering_proof.py <old blob or DXBC> <new blob or DXBC>

Two comparisons of the SHDR tokens, both needed by `same`:

The lists. Without the old program's 16 stores into its indexable temp and the `mov` that reads it,
both are the same operations in the same order (opcode and saturation, instruction by instruction):
fxc moved nothing. The new program reads its immediate constant buffer only in products, where the old
one has a product of the `mov`'s register. In some programs fxc numbered the registers after the read
differently; the count of such instructions is returned, and what they compute is the next comparison's.
Whether every such product is the table by a literal is returned too ('by literals'): then the product
is one float whenever it is computed. Where the other operand is a register or a constant buffer's
value (the programs of the post-process quad, whose tap scale fxc folded), a compiler that regroups
products can fold the old program's stored literals with a later literal and not the new program's
rows, if it is given them as uniforms: the two then differ on a device that does not keep the
bytecode's order of operations (skin_scattering_pack.py leaves those programs as shipped).

The values. Both programs are run symbolically: a register component holds an expression, whatever
register fxc gave it. The loop is run as written: its counter starts from a literal and is added to
and compared with literals only, so every `breakc` has a known answer, the loop a known number of
turns, and each read of the table a known index, which must be inside the table. A read is then the
entry's 32 bits: the old program's from the literal it stored there, the new one's from its immediate
constant buffer's row. A product's two operands are sorted (fxc swaps them where it folds the read
into the multiply; a product is the same float either way, and with a NaN operand a NaN either way);
nothing else is reordered. A texture read is (the texture, the sampler, the two coordinates, the
level), and each program's reads are listed in the order it makes them, with the loop's turn.

`same` raises ValueError unless the reflection, both signatures and every declaration but the table's
(and the count of temps) are the same bytes, the stored table is the constant buffer's rows bit for
bit, every output component is the same expression, and the texture reads are the same list: the same
textures, samplers, coordinates and levels in the same turns of the loop, none with screen derivatives
inside it.
"""
import struct
import sys

COMPONENTWISE = {0: 'add', 1: 'and', 14: 'div', 24: 'eq', 25: 'exp', 29: 'ge', 30: 'iadd', 33: 'ige', 47: 'log',
                 49: 'lt', 50: 'mad', 51: 'min', 52: 'max', 54: 'mov', 55: 'movc', 56: 'mul', 57: 'ne', 68: 'rsq',
                 75: 'sqrt'}
DOTS = {15: 2, 16: 3, 17: 4}
FLOW = {3: 'breakc', 22: 'endloop', 48: 'loop', 62: 'ret'}
SAMPLES = {69: 'sample', 72: 'sample_l'}
CUSTOM_DATA, FIRST_DCL, LAST_DCL, DCL_RESOURCE, DCL_TEMPS, DCL_INDEXABLE_TEMP = 53, 88, 106, 88, 104, 105
IMMEDIATE_CONSTANT_BUFFER_DATA, TEXTURE2D = 3, 3
TEMP, INPUT, OUTPUT, INDEXABLE_TEMP, LITERAL, SAMPLER, RESOURCE, CONSTANTS, IMMEDIATE_CONSTANTS = 0, 1, 2, 3, 4, 6, 7, 8, 9
SATURATE, NONZERO = 1 << 13, 1 << 18
STEPS = 100000

# Expressions are numbers: the index of (operation, operands...) in `nodes`.
table, nodes = {}, []


def node(*key):
    if key not in table:
        table[key] = len(nodes)
        nodes.append(key)
    return table[key]


def need(condition, what):
    if not condition:
        raise ValueError(what)


def chunks(data):
    """{tag: bytes} of a DXBC container, or of a game blob (include records, then the container)."""
    if data[:4] != b'DXBC':
        data = data[4 + 264 * struct.unpack_from('<I', data)[0]:]
    need(data[:4] == b'DXBC', 'not a DXBC container')
    count, = struct.unpack_from('<I', data, 28)
    out = {}
    for at in struct.unpack_from(f'<{count}I', data, 32):
        size, = struct.unpack_from('<I', data, at + 4)
        out[data[at:at + 4]] = data[at + 8:at + 8 + size]
    return out


def operand(words, i):
    """(an operand, the index after it). A register's operand: (type, indices, components, mode, select,
    modifier), an index (number, the operand of the register added to it or None)."""
    token = words[i]
    i += 1
    modifier = 0
    if token >> 31:
        modifier = (words[i] >> 6) & 0xff
        i += 1
    components, mode, select = token & 3, (token >> 2) & 3, (token >> 4) & 0xff
    kind, dimension = (token >> 12) & 0xff, (token >> 20) & 3
    if kind == LITERAL:
        count = 4 if components == 2 else 1
        return (LITERAL, tuple(words[i:i + count])), i + count
    indices = []
    for d in range(dimension):
        form = (token >> (22 + 3 * d)) & 7
        need(form in (0, 2, 3), 'an operand index of a form not known here')
        number, relative = 0, None
        if form != 2:
            number = words[i]
            i += 1
        if form != 0:
            relative, i = operand(words, i)
        indices.append((number, relative))
    return (kind, tuple(indices), components, mode, select, modifier), i


def decode(words):
    """(declarations, the immediate constant buffer's rows, the indexable temps' sizes, code): the
    declarations but the table's and the count of temps as their tokens, the code as (name or dot size,
    the opcode's controls, [operand], the instruction's tokens)."""
    declarations, rows, arrays, code, at = [], None, {}, [], 2
    while at < len(words):
        token = words[at]
        opcode = token & 0x7ff
        if opcode == CUSTOM_DATA:
            length = words[at + 1]
            need(token >> 11 == IMMEDIATE_CONSTANT_BUFFER_DATA and rows is None and not (length - 2) % 4,
                 'custom data that is not the one immediate constant buffer')
            rows = [words[i:i + 4] for i in range(at + 2, at + length, 4)]
            at += length
            continue
        length = (token >> 24) & 0x7f
        need(length and not token >> 31, 'an instruction token not known here')
        if FIRST_DCL <= opcode <= LAST_DCL:
            if opcode == DCL_INDEXABLE_TEMP:
                arrays[words[at + 1]] = words[at + 2]
            elif opcode != DCL_TEMPS:
                need(opcode != DCL_RESOURCE or (token >> 11) & 31 == TEXTURE2D, 'a texture that is not 2D')
                declarations.append(words[at:at + length])
        else:
            name = COMPONENTWISE.get(opcode) or DOTS.get(opcode) or FLOW.get(opcode) or SAMPLES.get(opcode)
            need(name, f'instruction {opcode} is not known here')
            controls = token & 0xfff800
            need(not controls & ~(NONZERO if name == 'breakc' else SATURATE), 'an instruction control not known here')
            operands, i = [], at + 1
            while i < at + length:
                read, i = operand(words, i)
                operands.append(read)
            need(i == at + length, 'an instruction of another length than its operands')
            code.append((name, controls, operands, words[at:at + length]))
        at += length
    return declarations, rows, arrays, code


def signed(value):
    return value - (1 << 32) if value >> 31 else value


class Run:
    """A program's outputs as expressions, its table and its texture reads."""

    def __init__(self, words):
        self.declarations, self.rows, self.sizes, self.code = decode(words)
        self.temps, self.arrays, self.outputs = {}, {}, {}
        self.reads, self.samples, self.executed, self.turns = set(), [], 0, []
        ends = self.loop_ends()
        need(self.code and self.code[-1][0] == 'ret' and all(name != 'ret' for name, *_ in self.code[:-1]),
             'not one ret, at the end')
        at, self.loops = 0, []          # each open loop: [the index of its `loop`, its turn]
        while self.code[at][0] != 'ret':
            self.executed += 1
            need(self.executed < STEPS, 'the program does not end')
            name, controls, operands, _ = self.code[at]
            if name == 'loop':
                self.loops.append([at, 0])
            elif name == 'endloop':
                self.loops[-1][1] += 1
                at = self.loops[-1][0]
            elif name == 'breakc':
                test = nodes[self.read(operands[0], 0)]
                need(test[0] == 'literal' and self.loops, 'a break whose test is not known, or outside a loop')
                if bool(test[1]) == bool(controls & NONZERO):
                    start, turns = self.loops.pop()
                    self.turns.append(turns)
                    at = ends[start]
            elif name in ('sample', 'sample_l'):
                self.sample(name, operands)
            else:
                self.assign(name, controls, operands)
            at += 1
        self.executed += 1
        need(not self.loops, 'the program ends inside a loop')

    def loop_ends(self):
        """{the index of a `loop`: the index of its `endloop`}."""
        ends, open_loops = {}, []
        for at, (name, *_) in enumerate(self.code):
            if name == 'loop':
                open_loops.append(at)
            elif name == 'endloop':
                need(open_loops, 'an endloop without its loop')
                ends[open_loops.pop()] = at
        need(not open_loops, 'a loop without its endloop')
        return ends

    def destination(self, operand):
        kind, indices, components, mode, select, _ = operand
        need(components == 2 and mode == 0 and kind in (TEMP, OUTPUT, INDEXABLE_TEMP)
             and all(relative is None for _, relative in indices), 'a destination that is not a masked register')
        return kind, indices, [c for c in range(4) if select >> c & 1]

    def store(self, kind, indices, values):
        for c, value in values.items():
            if kind == TEMP:
                self.temps[(indices[0][0], c)] = value
            elif kind == OUTPUT:
                self.outputs[(indices[0][0], c)] = value
            else:
                need(not self.loops and nodes[value][0] == 'literal' and indices[1][0] < self.sizes[indices[0][0]],
                     'a store into an indexable temp that is not a literal before the loop')
                self.arrays[(indices[0][0], indices[1][0], c)] = value

    def assign(self, name, controls, operands):
        kind, indices, written = self.destination(operands[0])
        saturated = bool(controls & SATURATE)
        if isinstance(name, int):
            value = node('dot', name, saturated, *(tuple(self.read(o, p) for p in range(name)) for o in operands[1:]))
            return self.store(kind, indices, {c: value for c in written})
        values = {}
        for c in written:
            arguments = [self.read(o, c) for o in operands[1:]]
            literals = [nodes[a][1] for a in arguments if nodes[a][0] == 'literal']
            if name == 'mul':
                arguments.sort()
            if name == 'mov' and not saturated:
                values[c] = arguments[0]
            elif name == 'iadd' and len(literals) == 2:
                values[c] = node('literal', (literals[0] + literals[1]) & 0xffffffff)
            elif name == 'ige' and len(literals) == 2:
                values[c] = node('literal', 0xffffffff if signed(literals[0]) >= signed(literals[1]) else 0)
            else:
                values[c] = node(name, saturated, *arguments)
        self.store(kind, indices, values)

    def sample(self, name, operands):
        kind, indices, written = self.destination(operands[0])
        texture, sampler = operands[2], operands[3]
        need(texture[0] == RESOURCE and texture[3] == 1 and sampler[0] == SAMPLER, 'a texture read of another form')
        need(name == 'sample_l' or not self.loops, 'a texture read with screen derivatives inside a loop')
        level = (self.read(operands[4], 0),) if name == 'sample_l' else ()
        read = node(name, texture[1][0][0], sampler[1][0][0], self.read(operands[1], 0), self.read(operands[1], 1), *level)
        self.samples.append((tuple(turn for _, turn in self.loops), read))
        self.store(kind, indices, {c: node('texel', read, (texture[4] >> (2 * c)) & 3) for c in written})

    def read(self, operand, position):
        """The expression an operand gives the component at `position` of an instruction's destination."""
        if operand[0] == LITERAL:
            values = operand[1]
            return node('literal', values[position] if len(values) == 4 else values[0])
        kind, indices, components, mode, select, modifier = operand
        need(components == 2 and mode in (1, 2), 'a source operand that is neither a swizzle nor one component')
        component = (select >> (2 * position)) & 3 if mode == 1 else select & 3
        where = [(number, None if relative is None else self.read(relative, 0)) for number, relative in indices]
        if kind == TEMP:
            need((where[0][0], component) in self.temps, 'a temp read before it is written')
            value = self.temps[(where[0][0], component)]
        elif kind == INPUT:
            value = node('input', where[0][0], component)
        elif kind == CONSTANTS:
            need(where[0][1] is None and where[1][1] is None, 'a constant read by a register')
            value = node('constant', where[0][0], where[1][0], component)
        elif kind in (INDEXABLE_TEMP, IMMEDIATE_CONSTANTS):
            number, index = where[-1]
            need(index is not None and nodes[index][0] == 'literal', 'a table read whose index is not known')
            entry = number + signed(nodes[index][1])
            if kind == INDEXABLE_TEMP:
                need(0 <= entry < self.sizes[where[0][0]], f'a table read outside the table, at {entry}')
                need((where[0][0], entry, component) in self.arrays, 'a table read of a value never stored')
                value = self.arrays[(where[0][0], entry, component)]
            else:
                need(self.rows is not None and 0 <= entry < len(self.rows), f'a table read outside the table, at {entry}')
                value = node('literal', self.rows[entry][component])
            self.reads.add((tuple(turn for _, turn in self.loops), entry, component))
        else:
            raise ValueError(f'a source operand of type {kind}')
        if modifier & 2:
            value = node('abs', value)
        if modifier & 1:
            value = node('neg', value)
        return value


def lists(old, new):
    """(the products that take the table's read, whether each multiplies it by a literal, the other
    instructions whose tokens differ: fxc's register numbers); ValueError unless the two instruction
    lists are the same operations in the same order but the stores and the read."""
    stores = [i for i, (_, _, operands, _) in enumerate(old.code) if operands and operands[0][0] == INDEXABLE_TEMP]
    need(stores == list(range(len(stores))) and all(old.code[i][0] == 'mov' for i in stores),
         'the stores are not the first instructions')
    rest = old.code[len(stores):]
    moves = [i for i, (_, _, operands, _) in enumerate(rest) if any(o[0] == INDEXABLE_TEMP for o in operands)]
    need(len(moves) == 1 and rest[moves[0]][0] == 'mov' and not rest[moves[0]][1], 'not one mov that reads the table')
    register = rest[moves[0]][2][0][1][0][0]
    rest = rest[:moves[0]] + rest[moves[0] + 1:]
    need([(name, controls) for name, controls, *_ in rest] == [(name, controls) for name, controls, *_ in new.code],
         'other instructions, or another order, than the stores and the read explain')
    products, literal, renamed = 0, True, 0
    for (name, _, operands, tokens), (_, _, new_operands, new_tokens) in zip(rest, new.code):
        if any(o[0] == IMMEDIATE_CONSTANTS for o in new_operands):
            # A product of the register the mov wrote, now of the constant buffer.
            need(name == 'mul' and len(new_operands) == 3 and new_operands[0][0] == TEMP
                 and sum(o[0] == IMMEDIATE_CONSTANTS for o in new_operands[1:]) == 1
                 and sum(o[0] == TEMP and o[1][0][0] == register for o in operands[1:]) == 1,
                 'the constant buffer is read by something else than a product in the place of the read\'s register')
            products += 1
            literal = literal and all(o[0] in (LITERAL, IMMEDIATE_CONSTANTS) for o in new_operands[1:])
        elif tokens != new_tokens:
            renamed += 1
    need(products, 'no product takes the constant buffer')
    return products, literal, renamed


def program(data):
    parts = chunks(data)
    shdr = parts[b'SHDR']
    return parts, Run(struct.unpack_from(f'<{len(shdr) // 4}I', shdr))


def same(old, new):
    """What was shown, as a dict; ValueError if the programs differ."""
    (old_parts, old), (new_parts, new) = program(old), program(new)
    for tag in (b'RDEF', b'ISGN', b'OSGN'):
        need(old_parts[tag] == new_parts[tag], f'{tag.decode()} differs')
    need(old.declarations == new.declarations, 'a declaration differs')
    need(old.rows is None and len(old.sizes) == 1 and new.rows is not None and not new.sizes and not new.arrays,
         'not one indexable temp against a constant buffer')
    (register, size), = old.sizes.items()
    stored = {(entry, c): nodes[value][1] for (_, entry, c), value in old.arrays.items()}
    components = sorted({c for _, c in stored})
    need(len(new.rows) == size and stored == {(entry, c): new.rows[entry][c] for entry in range(size) for c in components},
         'the stored table is not the constant buffer\'s rows')
    need(all(not row[c] for row in new.rows for c in range(4) if c not in components),
         'the constant buffer holds more than the table')
    products, literal, renamed = lists(old, new)
    need(old.outputs.keys() == new.outputs.keys() and old.outputs, 'other outputs written')
    for key in sorted(old.outputs):
        need(old.outputs[key] == new.outputs[key], f'output o{key[0]}.{"xyzw"[key[1]]} is another expression')
    need(old.reads == new.reads and {(entry, c) for _, entry, c in new.reads} == set(stored), 'the table reads differ')
    need(old.samples == new.samples, 'the texture reads differ')
    need(old.turns == new.turns, 'the loops differ')
    return {'entries': size, 'floats': len(stored), 'turns': new.turns, 'products': products, 'by literals': literal, 'renamed': renamed,
            'texture reads': len(new.samples), 'in the loop': sum(1 for turns, _ in new.samples if turns),
            'run': (old.executed, new.executed), 'slots': (len(old.code), len(new.code))}


if __name__ == '__main__':
    shown = same(*(open(path, 'rb').read() for path in sys.argv[1:3]))
    print(f'the same outputs: a table of {shown["entries"]} entries ({shown["floats"]} floats, the same bits in both), '
          f'a loop of {shown["turns"]} turns, {shown["texture reads"]} texture reads a pixel ({shown["in the loop"]} in the '
          f'loop), {shown["products"]} products of the table{" by literals" if shown["by literals"] else ""}, {shown["renamed"]} other instructions with other register numbers; '
          f'instructions run a pixel {shown["run"][0]} -> {shown["run"][1]}')
