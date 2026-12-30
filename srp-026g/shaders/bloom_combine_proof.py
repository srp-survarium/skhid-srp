#!/usr/bin/env python3
"""Show that the bloom combine without its level array draws what the shipped program draws.

    bloom_combine_proof.py <old blob or DXBC> <new blob or DXBC>

Both programs are straight-line code (no flow control: a `sample` takes its gradients from the same
coordinates in either). Each is run symbolically from its SHDR tokens: a register component holds an
expression, an operation with its operands in their order (x + y is not y + x here: which NaN a
sum of two keeps may depend on it). A texture read is its texture, sampler, coordinates and, for
`sample_l`, level.

The old program reads its indexable temps at computed indices. Each such index must be
`ftoi(min(max(x, 0), 5))` over an array of 6: 0 to 5 for every x (max gives 0 for a NaN), so no read
is out of bounds. For every value 0..5 of every index (6^n cases, more than can occur together)
the reads become the elements they name and the new program's `ieq` and `movc` over the same index
expressions become the operands they pick; the outputs must then be the same expressions: the
same arithmetic on the same values, bit for bit. `same` raises ValueError otherwise.
"""
import itertools
import struct
import sys

NAMES = {0: 'add', 26: 'frc', 27: 'ftoi', 32: 'ieq', 50: 'mad', 51: 'min', 52: 'max', 54: 'mov', 55: 'movc',
         56: 'mul', 62: 'ret', 65: 'round_ni', 69: 'sample', 72: 'sample_l'}
DCL_INDEXABLE_TEMP = 105
TEMP, INPUT, OUTPUT, ARRAY, LITERAL, SAMPLER, TEXTURE = 0, 1, 2, 3, 4, 6, 7
ZERO, FIVE = struct.unpack('<2I', struct.pack('<2f', 0, 5))

# Expressions are numbers: the index of (operation, its fixed part, operand expressions...) in `nodes`.
table, nodes = {}, []


def node(*key):
    if key not in table:
        table[key] = len(nodes)
        nodes.append(key)
    return table[key]


def need(condition, what):
    if not condition:
        raise ValueError(what)


def shdr(data):
    if data[:4] != b'DXBC':
        data = data[4 + 264 * struct.unpack_from('<I', data)[0]:]
    need(data[:4] == b'DXBC', 'not a DXBC container')
    count, = struct.unpack_from('<I', data, 28)
    for at in struct.unpack_from(f'<{count}I', data, 32):
        if data[at:at + 4] == b'SHDR':
            size, = struct.unpack_from('<I', data, at + 4)
            return struct.unpack_from(f'<{size // 4}I', data, at + 8)
    raise ValueError('no SHDR chunk')


def operand(words, i):
    """(the operand at words[i], the index after it). An index is a number, or a register operand."""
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
    index = []
    for d in range(dimension):
        how = (token >> (22 + 3 * d)) & 7
        need(how in (0, 2), 'an operand index of another form')
        one, i = (words[i], i + 1) if how == 0 else operand(words, i)
        index.append(one)
    return (kind, index, components, mode, select, modifier), i


def decode(words):
    """([(name, saturated, [operand])] of the code, {array: its size})."""
    code, arrays, at = [], {}, 2
    while at < len(words):
        token = words[at]
        opcode, length = token & 0x7ff, (token >> 24) & 0x7f
        if 88 <= opcode <= 106:
            if opcode == DCL_INDEXABLE_TEMP:
                arrays[words[at + 1]] = words[at + 2]
            at += length
            continue
        need(opcode in NAMES and not token >> 31 and length, f'instruction {opcode} is not known here')
        operands, i = [], at + 1
        while i < at + length:
            one, i = operand(words, i)
            operands.append(one)
        need(i == at + length, 'an instruction of another length than its operands')
        code.append((NAMES[opcode], (token >> 13) & 1, operands))
        at += length
    return code, arrays


def read(state, arrays, source, position):
    """The expression an operand gives the component at `position` of an instruction's destination."""
    if source[0] == LITERAL:
        values = source[1]
        return node('literal', values[position] if len(values) == 4 else values[0])
    kind, index, components, mode, select, modifier = source
    need(components == 2 and mode in (1, 2), 'a source operand that is neither a swizzle nor one component')
    component = (select >> (2 * position)) & 3 if mode == 1 else select & 3
    if kind == TEMP:
        value = state[(index[0], component)]
    elif kind == INPUT:
        value = node('input', (index[0], component))
    elif kind == ARRAY:
        array, element = index
        need(isinstance(element, tuple), 'an array read at another index than a register')
        at = read(state, arrays, element, 0)
        clamped, lowest = nodes[nodes[at][2]], None
        if nodes[at][:2] == ('ftoi', 0) and clamped[:2] == ('min', 0) and nodes[clamped[3]] == ('literal', FIVE):
            lowest = nodes[clamped[2]]
        need(lowest and lowest[:2] == ('max', 0) and nodes[lowest[3]] == ('literal', ZERO) and arrays[array] == 6,
             'an array index that is not ftoi(min(max(x, 0), 5)) over 6 elements')
        value = node('element', None, at, *(state[('array', array, i, component)] for i in range(6)))
    else:
        raise ValueError(f'a source operand of type {kind}')
    if modifier & 2:
        value = node('abs', None, value)
    if modifier & 1:
        value = node('neg', None, value)
    return value


def run(data):
    """({(output, component): expression}, whether the program has indexable temps)."""
    code, arrays = decode(shdr(data))
    state = {}
    for name, saturated, operands in code:
        if name == 'ret':
            break
        kind, index, components, mode, select, _ = operands[0]
        need(components == 2 and mode == 0 and kind in (TEMP, OUTPUT, ARRAY), 'a destination that is not a masked register')
        values = {}
        for c in (c for c in range(4) if select >> c & 1):
            if name in ('sample', 'sample_l'):
                coordinates, texture, sampler, *level = operands[1:]
                need(texture[0] == TEXTURE and sampler[0] == SAMPLER and texture[3] == 1, 'a texture read of another form')
                values[c] = node(name, (texture[1][0], sampler[1][0], (texture[4] >> (2 * c)) & 3),
                                 read(state, arrays, coordinates, 0), read(state, arrays, coordinates, 1),
                                 *(read(state, arrays, o, 0) for o in level))
            else:
                arguments = [read(state, arrays, o, c) for o in operands[1:]]
                values[c] = arguments[0] if name == 'mov' and not saturated else node(name, saturated, *arguments)
        for c, value in values.items():
            if kind == ARRAY:
                need(isinstance(index[1], int), 'an array written at a computed index')
                state[('array', index[0], index[1], c)] = value
            else:
                state[(index[0], c) if kind == TEMP else ('output', index[0], c)] = value
    return {k: v for k, v in state.items() if k[0] == 'output'}, bool(arrays)


def indices(e, found):
    """The index expressions of the array reads under an expression."""
    name, _, *operands = nodes[e]
    if name == 'element':
        found.add(operands[0])
    if name not in ('literal', 'input'):
        for o in operands:
            indices(o, found)
    return found


def reduced(e, values, done):
    """An expression with its indices at `values`: the array reads, `ieq` and `movc` over them resolved."""
    if e in values:
        return node('index', values[e])
    if e not in done:
        name, fixed, *operands = nodes[e]
        if name in ('literal', 'input', 'index'):
            done[e] = e
        elif name == 'element':
            done[e] = reduced(operands[1 + values[operands[0]]], values, done)
        else:
            operands = [reduced(o, values, done) for o in operands]
            first = nodes[operands[0]]
            if name == 'ieq' and first[0] == 'index' and nodes[operands[1]][0] == 'literal':
                done[e] = node('index', int(first[1] == nodes[operands[1]][1]))
            elif name == 'movc' and first[0] == 'index':
                done[e] = operands[1] if first[1] else operands[2]
            else:
                done[e] = node(name, fixed, *operands)
    return done[e]


def same(old, new):
    """Raise ValueError unless `new`, without indexable temps, computes `old`'s outputs. Returns the case count."""
    (old, _), (new, arrays) = run(old), run(new)
    need(not arrays, 'the new program has indexable temps')
    need(old.keys() == new.keys(), 'the programs write different outputs')
    found = set()
    for e in old.values():
        indices(e, found)
    found = sorted(found)
    cases = 0
    for case in itertools.product(range(6), repeat=len(found)):
        values = dict(zip(found, case))
        done_old, done_new = {}, {}
        for output in old:
            need(reduced(old[output], values, done_old) == reduced(new[output], values, done_new),
                 f'{output} differs with the indices at {case}')
        cases += 1
    return cases


if __name__ == '__main__':
    old, new = (open(path, 'rb').read() for path in sys.argv[1:3])
    print(f'the same outputs in {same(old, new)} cases of the indices')
