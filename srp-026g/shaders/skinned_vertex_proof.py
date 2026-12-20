#!/usr/bin/env python3
"""Show that a skinned vertex program with its bone tables constant writes what the shipped one writes.

    skinned_vertex_proof.py <old blob or DXBC> <new blob or DXBC>

Both programs are run symbolically from their SHDR tokens (they have no branch): a register component
holds an expression, whatever register fxc gave it. A read of a table by a bone index is the
expression (the table's 80 values as their 32 bits, the index's expression): the old program's from
the literals it stores into its indexable temp before the read, the new one's from its immediate
constant buffer. A product's two operands are sorted (fxc swaps them where it folds the read into the
multiply; a product is the same float either way, and with a NaN operand a NaN either way); nothing
else is reordered, a `mad` keeps its operands as written.

`same` raises ValueError unless the reflection, both signatures and every declaration but the tables'
(and the count of temps) are the same bytes and every output component is the same expression: the
same operations on the same inputs, constants and table values, the table reads the same tables (bit
for bit) at the same indices.
"""
import struct
import sys

COMPONENTWISE = {0: 'add', 1: 'and', 14: 'div', 24: 'eq', 26: 'frc', 28: 'ftou', 29: 'ge', 30: 'iadd', 32: 'ieq',
                 35: 'imad', 41: 'ishl', 49: 'lt', 50: 'mad', 51: 'min', 52: 'max', 54: 'mov', 55: 'movc', 56: 'mul',
                 57: 'ne', 68: 'rsq', 75: 'sqrt', 86: 'utof'}
DOTS = {15: 2, 16: 3, 17: 4}
CUSTOM_DATA, RET, FIRST_DCL, LAST_DCL, DCL_TEMPS, DCL_INDEXABLE_TEMP = 53, 62, 88, 106, 104, 105
IMMEDIATE_CONSTANT_BUFFER_DATA = 3
TEMP, INPUT, OUTPUT, INDEXABLE_TEMP, LITERAL, CONSTANTS, IMMEDIATE_CONSTANTS = 0, 1, 2, 3, 4, 8, 9
ENTRIES = 80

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
        return (LITERAL, words[i:i + count]), i + count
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
    return (kind, indices, components, mode, select, modifier), i


def decode(words):
    """(declarations, the immediate constant buffer's rows, code): the declarations but the tables' and the
    count of temps as their tokens, the code as (name or dot size, saturated, [operand])."""
    declarations, rows, code, at = [], None, [], 2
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
            if opcode not in (DCL_TEMPS, DCL_INDEXABLE_TEMP):
                declarations.append(words[at:at + length])
        else:
            need(opcode in COMPONENTWISE or opcode in DOTS or opcode == RET, f'instruction {opcode} is not known here')
            operands, i = [], at + 1
            while i < at + length:
                read, i = operand(words, i)
                operands.append(read)
            need(i == at + length, 'an instruction of another length than its operands')
            code.append((COMPONENTWISE.get(opcode) or DOTS.get(opcode) or 'ret', (token >> 13) & 1, operands))
        at += length
    return declarations, rows, code


class Run:
    """A program's outputs as expressions, and its table reads."""

    def __init__(self, words):
        self.declarations, self.rows, code = decode(words)
        self.temps, self.arrays, self.outputs, self.reads = {}, {}, {}, set()
        need(code and code[-1][0] == 'ret' and all(name != 'ret' for name, *_ in code[:-1]), 'not one ret, at the end')
        for name, saturated, operands in code[:-1]:
            kind, indices, components, mode, select, _ = operands[0]
            need(components == 2 and mode == 0 and kind in (TEMP, OUTPUT, INDEXABLE_TEMP)
                 and all(relative is None for _, relative in indices), 'a destination that is not a masked register')
            written = [c for c in range(4) if select >> c & 1]
            if isinstance(name, int):
                value = node('dot', name, saturated, *(tuple(self.read(o, p) for p in range(name)) for o in operands[1:]))
                values = {c: value for c in written}
            else:
                values = {}
                for c in written:
                    arguments = [self.read(o, c) for o in operands[1:]]
                    if name == 'mul':
                        arguments.sort()
                    values[c] = arguments[0] if name == 'mov' and not saturated else node(name, saturated, *arguments)
            for c, value in values.items():
                if kind == TEMP:
                    self.temps[(indices[0][0], c)] = value
                elif kind == OUTPUT:
                    self.outputs[(indices[0][0], c)] = value
                else:
                    self.arrays[(indices[0][0], indices[1][0], c)] = value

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
            value = self.temps[(where[0][0], component)]
        elif kind == INPUT:
            value = node('input', where[0][0], component)
        elif kind == CONSTANTS:
            value = node('constant', *where[0], *where[1], component)
        elif kind in (INDEXABLE_TEMP, IMMEDIATE_CONSTANTS):
            if kind == INDEXABLE_TEMP:
                stored = [self.arrays.get((where[0][0], entry, component)) for entry in range(ENTRIES)]
                need(all(e is not None and nodes[e][0] == 'literal' for e in stored)
                     and not any(key[0] == where[0][0] and key[1] >= ENTRIES for key in self.arrays),
                     'a read of an indexable temp that is not 80 stored literals')
                values = tuple(nodes[e][1] for e in stored)
            else:
                need(self.rows is not None and len(self.rows) == ENTRIES, 'no immediate constant buffer of 80 rows')
                values = tuple(row[component] for row in self.rows)
            number, index = where[-1]
            need(number == 0 and index is not None, 'a table read that is not by a register alone')
            value = node('table', values, index)
            self.reads.add(value)
        else:
            raise ValueError(f'a source operand of type {kind}')
        if modifier & 2:
            value = node('abs', value)
        if modifier & 1:
            value = node('neg', value)
        return value


def program(data):
    parts = chunks(data)
    shdr = parts[b'SHDR']
    return parts, Run(struct.unpack_from(f'<{len(shdr) // 4}I', shdr))


def same(old, new):
    """(the tables read, the number of reads: a table and an index); ValueError if the programs differ."""
    (old_parts, old), (new_parts, new) = program(old), program(new)
    for tag in (b'RDEF', b'ISGN', b'OSGN'):
        need(old_parts[tag] == new_parts[tag], f'{tag.decode()} differs')
    need(old.declarations == new.declarations, 'a declaration differs')
    need(old.rows is None and new.rows is not None and not new.arrays, 'not indexable temps against a constant buffer')
    need(old.outputs.keys() == new.outputs.keys(), 'other outputs written')
    for key in sorted(old.outputs):
        need(old.outputs[key] == new.outputs[key], f'output o{key[0]}.{"xyzw"[key[1]]} is another expression')
    need(old.reads == new.reads and old.reads, 'the table reads differ')
    return {nodes[e][1] for e in new.reads}, len(new.reads)


if __name__ == '__main__':
    tables, reads = same(*(open(path, 'rb').read() for path in sys.argv[1:3]))
    print(f'the same outputs: {len(tables)} tables of {ENTRIES} floats, the same bits in both, read {reads} times')
