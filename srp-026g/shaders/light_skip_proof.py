#!/usr/bin/env python3
"""Show that a light program with the skip draws what the program without it draws.

    light_skip_proof.py <old blob or DXBC> <new blob or DXBC>

Both programs are run symbolically from their SHDR tokens, every path of each: a register component
holds an expression (commutative operands sorted, so the same arithmetic is the same expression
whatever registers fxc gave it). A condition only the new program tests must read
`A != 0 || B != 0`: the skip test. Then:

  * a new path with the test true must have an old path with the same other conditions and the same
    output expressions: the same arithmetic on the same values;
  * a new path with the test false: every old path that continues its conditions must have outputs
    that become the new path's once each `z * f`, with z one of A and B (or such a product) and f
    finite and not negative whatever its inputs (made of saturated values and literals), is
    replaced by z. With z = +0 or -0, `z * f` is z, bit for bit (no factor here is -0: a saturated
    value comes from a sum of compare reads, +0 or more, plus a constant).

`same` raises ValueError otherwise. A NaN term compares not equal to 0 and is on a path of the
first kind.
"""
import struct
import sys

NAMES = {0: 'add', 1: 'and', 14: 'div', 15: 'dp2', 16: 'dp3', 17: 'dp4', 18: 'else', 21: 'endif', 24: 'eq',
         25: 'exp', 29: 'ge', 31: 'if', 47: 'log', 49: 'lt', 50: 'mad', 51: 'min', 52: 'max', 54: 'mov',
         55: 'movc', 56: 'mul', 57: 'ne', 60: 'or', 62: 'ret', 68: 'rsq', 71: 'sample_c_lz', 72: 'sample_l',
         75: 'sqrt'}
COMMUTATIVE = {'add', 'and', 'eq', 'max', 'min', 'mul', 'ne', 'or'}
COMPONENTWISE = COMMUTATIVE | {'div', 'exp', 'ge', 'log', 'lt', 'mad', 'mov', 'movc', 'rsq', 'sqrt'}
DOTS = {'dp2': 2, 'dp3': 3, 'dp4': 4}
TEMP, INPUT, OUTPUT, LITERAL, SAMPLER, TEXTURE, CONSTANTS = 0, 1, 2, 4, 6, 7, 8

# Expressions are numbers: the index of (operation, saturated, operands...) in `nodes`.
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


def decode(words):
    """[(name, saturated, tests for not zero, [operand])] of the code, the declarations left out."""
    code, at = [], 2
    while at < len(words):
        token = words[at]
        opcode, length = token & 0x7ff, (token >> 24) & 0x7f
        if 88 <= opcode <= 106:
            at += length
            continue
        need(opcode in NAMES and not token >> 31 and length, f'instruction {opcode} is not known here')
        operands, i = [], at + 1
        while i < at + length:
            operand = words[i]
            i += 1
            modifier = 0
            if operand >> 31:
                modifier = (words[i] >> 6) & 0xff
                i += 1
            components, mode, select = operand & 3, (operand >> 2) & 3, (operand >> 4) & 0xff
            kind, dimension = (operand >> 12) & 0xff, (operand >> 20) & 3
            need(not operand & 0x7fc00000, 'an operand indexed by a register')
            if kind == LITERAL:
                count = 4 if components == 2 else 1
                operands.append((LITERAL, words[i:i + count]))
                i += count
            else:
                operands.append((kind, words[i:i + dimension], components, mode, select, modifier))
                i += dimension
        need(i == at + length, 'an instruction of another length than its operands')
        code.append((NAMES[opcode], (token >> 13) & 1, (token >> 18) & 1, operands))
        at += length
    return code


def read(state, operand, position):
    """The expression an operand gives the component at `position` of an instruction's destination."""
    if operand[0] == LITERAL:
        values = operand[1]
        return node('literal', values[position] if len(values) == 4 else values[0])
    kind, index, components, mode, select, modifier = operand
    need(components == 2 and mode in (1, 2), 'a source operand that is neither a swizzle nor one component')
    component = (select >> (2 * position)) & 3 if mode == 1 else select & 3
    if kind == TEMP:
        value = state[(index[0], component)]
    elif kind == INPUT:
        value = node('input', index[0], component)
    elif kind == CONSTANTS:
        value = node('constant', index[0], index[1], component)
    else:
        raise ValueError(f'a source operand of type {kind}')
    if modifier & 2:
        value = node('abs', value)
    if modifier & 1:
        value = node('neg', value)
    return value


def ordered(name, arguments):
    if name in COMMUTATIVE:
        return sorted(arguments)
    if name == 'mad':
        return sorted(arguments[:2]) + arguments[2:]
    return arguments


def run(code):
    """[(the conditions taken, {(output, component): expression})] of every path to a ret."""
    match, open_ifs = {}, []
    for i, (name, *_) in enumerate(code):
        if name == 'if':
            open_ifs.append([i, None])
        elif name == 'else':
            open_ifs[-1][1] = i
        elif name == 'endif':
            start, other = open_ifs.pop()
            match[start] = (other, i)
            if other is not None:
                match[other] = i
    paths, todo = [], [(0, {}, [])]
    while todo:
        at, state, conditions = todo.pop()
        while True:
            name, saturated, not_zero, operands = code[at]
            if name == 'ret':
                paths.append((conditions, {k: v for k, v in state.items() if k[0] == 'output'}))
                break
            if name == 'if':
                other, end = match[at]
                condition = read(state, operands[0], 0)
                todo.append(((end if other is None else other) + 1, dict(state), conditions + [(condition, not not_zero)]))
                conditions = conditions + [(condition, bool(not_zero))]
            elif name == 'else':
                at = match[at]
            elif name != 'endif':
                kind, index, components, mode, select, _ = operands[0]
                need(components == 2 and mode == 0 and kind in (TEMP, OUTPUT), 'a destination that is not a masked register')
                written = [c for c in range(4) if select >> c & 1]
                if name in COMPONENTWISE:
                    values = {}
                    for c in written:
                        arguments = ordered(name, [read(state, o, c) for o in operands[1:]])
                        values[c] = arguments[0] if name == 'mov' and not saturated else node(name, saturated, *arguments)
                elif name in DOTS:
                    value = node(name, saturated, *sorted(tuple(read(state, o, p) for p in range(DOTS[name]))
                                                           for o in operands[1:]))
                    values = {c: value for c in written}
                else:   # sample_l (its last operand the level) and sample_c_lz (the compared value)
                    coordinates, texture, sampler, last = operands[1:]
                    need(texture[0] == TEXTURE and sampler[0] == SAMPLER and texture[3] == 1, 'a texture read of another form')
                    key = (name, 0, read(state, coordinates, 0), read(state, coordinates, 1), read(state, last, 0),
                           texture[1][0], sampler[1][0])
                    values = {c: node(*key, (texture[4] >> (2 * c)) & 3) for c in written}
                for c, value in values.items():
                    state[(index[0], c) if kind == TEMP else ('output', index[0], c)] = value
            at += 1
    return paths


def bounds(e):
    """(lowest, highest) of an expression made of saturated values and literals, whatever its inputs; else None."""
    key = nodes[e]
    if key[0] == 'literal':
        value, = struct.unpack('<f', struct.pack('<I', key[1]))
        return (value, value) if abs(value) < float('inf') else None
    if (key[0] in COMPONENTWISE or key[0] in DOTS) and key[1]:
        return (0.0, 1.0)
    if key[0] in ('add', 'mul', 'movc'):
        a, b = bounds(key[-2]), bounds(key[-1])
        if a is None or b is None:
            return None
        if key[0] == 'add':
            return (a[0] + b[0], a[1] + b[1])
        products = [x * y for x in a for y in b] if key[0] == 'mul' else a + b
        return (min(products), max(products))
    return None


def reduced(e, zeros, factors, done):
    """The expression with every product of a zero term and a finite factor that is not negative replaced by the term."""
    if e in done:
        return done[e]
    key = nodes[e]
    if e in zeros or key[0] in ('literal', 'input', 'constant'):
        result = e
    elif key[0] in ('abs', 'neg'):
        result = node(key[0], reduced(key[1], zeros, factors, done))
    elif key[0] in DOTS:
        result = node(key[0], key[1], *sorted(tuple(reduced(a, zeros, factors, done) for a in v) for v in key[2:]))
    elif key[0] in ('sample_l', 'sample_c_lz'):
        result = node(*key[:2], *(reduced(a, zeros, factors, done) for a in key[2:5]), *key[5:])
    else:
        arguments = [reduced(a, zeros, factors, done) for a in key[2:]]
        result = None
        if key[0] == 'mul' and not key[1]:
            for term, factor in ((arguments[0], key[3]), (arguments[1], key[2])):
                box = bounds(factor)
                if term in zeros and box is not None and box[0] >= 0.0:
                    factors[factor] = box
                    result = term
                    break
        if result is None:
            result = node(key[0], key[1], *ordered(key[0], arguments))
    done[e] = result
    return result


def skip_terms(condition):
    """(A, B) of `A != 0 || B != 0`."""
    zero = node('literal', 0)
    key = nodes[condition]
    sides = [nodes[side] for side in key[2:]] if key[0] == 'or' else []
    need(len(sides) == 2 and all(side[0] == 'ne' and zero in side[2:] for side in sides),
         'the new program tests a condition that is not `A != 0 || B != 0`')
    return {side[3] if side[2] == zero else side[2] for side in sides}


def show(e, depth=3):
    key = nodes[e]
    if key[0] == 'literal':
        return f'{struct.unpack("<f", struct.pack("<I", key[1]))[0]:g}'
    if key[0] in ('input', 'constant'):
        return ('v' if key[0] == 'input' else 'cb') + '.'.join(map(str, key[1:]))
    if not depth:
        return '..'
    if key[0] in ('abs', 'neg'):
        return f'{key[0]}({show(key[1], depth)})'
    name = key[0] + '_sat' * key[1]
    if key[0] in DOTS:
        return name + '(..)'
    if key[0] in ('sample_l', 'sample_c_lz'):
        return f'{name}(t{key[5]})'
    return name + '(' + ', '.join(show(a, depth - 1) for a in key[2:]) + ')'


def same(old, new):
    """(paths with the reads taken, old paths equal to a skipping one, {factor: bounds}); ValueError if not the same picture."""
    old, new = (run(decode(shdr(data))) for data in (old, new))
    tested = {c for conditions, _ in old for c, _ in conditions}
    taken, skipped, factors = 0, 0, {}
    for conditions, outputs in new:
        kept = [(c, v) for c, v in conditions if c in tested]
        skips = [(c, v) for c, v in conditions if c not in tested]
        need(len(skips) <= 1, 'two skip tests on one path')
        zeros = skip_terms(skips[0][0]) if skips else set()
        if not skips or skips[0][1]:
            need([o for c, o in old if c == kept] == [outputs], 'a path with the reads taken differs')
            taken += 1
            continue
        need(conditions[-1] == skips[0], 'a condition is tested after a skip')
        continuing = [o for c, o in old if c[:len(kept)] == kept]
        need(continuing, 'a skipping path continues no old path')
        for o in continuing:
            done = {}
            need(o.keys() == outputs.keys(), 'other outputs written')
            for k in outputs:
                need(reduced(o[k], zeros, factors, done) == reduced(outputs[k], zeros, factors, done),
                     f'output {k[1:]}: {show(o[k], 6)} is not {show(outputs[k], 6)} where the tested terms are 0')
            skipped += 1
    kept = [[(c, v) for c, v in conditions if c in tested] for conditions, _ in new]
    need(all(any(c[:len(k)] == k for k in kept) for c, _ in old), 'an old path has no new one')
    return taken, skipped, factors


if __name__ == '__main__':
    taken, skipped, factors = same(*(open(path, 'rb').read() for path in sys.argv[1:3]))
    print(f'{taken} paths the same with the reads taken, {skipped} paths the same where the tested terms are 0')
    for factor, (low, high) in sorted(factors.items(), key=lambda item: item[1]):
        print(f'  a factor in {low:g}..{high:g}: {show(factor)}')
