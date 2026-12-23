"""The marker tests of three-maps-021-lighting's programs, asked once where a weather has no marker.

A port's weather names its map to the shared programs by a marker in atmosphere_parameters3.w. The programs
ask for one map's marker after another, every pixel, and the game's own instructions come last. Every marker
is further than 32000 from 0 (checked here for each), so one test tells that none of them will answer.
"""
import struct

from point_light_pack import ENDIF, instructions

IF_NZ, IF_Z, ELSE, RET = 0x0304001f, 0x0300001f, 0x01000012, 0x0100003e
EQ = 0x08000018
MARKER = (0x0020803a, 1, 18)    # atmosphere_parameters3.w
LEAST_MARKER = 32000.0
READ = {0x00100012: 0x0010000a, 0x00100022: 0x0010001a, 0x00100042: 0x0010002a, 0x00100082: 0x0010003a}
"""A temporary's component as an operand to read, by the operand that writes it."""


def is_test(ops, n):
    """Whether instruction n and the next are `eq r, marker, value` and `if_nz r`."""
    return (n + 1 < len(ops) and ops[n][1][0] == EQ and ops[n][1][3:6] == MARKER
            and ops[n + 1][1] == (IF_NZ, READ.get(ops[n][1][1]), ops[n][1][2]))


def block(ops, n):
    """The `else` (None without one) and the `endif` of the `if` that is instruction n."""
    depth, other = 0, None
    for m in range(n, len(ops)):
        op = ops[m][1][0]
        depth += (op in (IF_NZ, IF_Z)) - (op == ENDIF)
        if op == ELSE and depth == 1:
            other = m
        if not depth:
            return other, m
    raise ValueError('an if without its endif')


def no_marker(ops, tests):
    """`lt r, 32000, |marker|` in the register the first test writes. Without a marker it leaves 0
    there, as that test does."""
    if any(abs(struct.unpack('<f', struct.pack('<I', ops[n][1][7]))[0]) <= LEAST_MARKER for n in tests):
        raise ValueError('a marker nearer to 0 than all others')
    least = struct.unpack('<I', struct.pack('<f', LEAST_MARKER))[0]
    write, scratch = ops[tests[0]][1][1:3]
    return (0x09000031, write, scratch, 0x00004001, least, 0x8020803a, 0x81, 1, 18), (READ[write], scratch)


def unmarked_first(words):
    """The program with the last `else` of each chain of tests ahead of the chain:
    `if (a) A else if (b) B else own` becomes `if (none) own else if (a) A else if (b) B else own`."""
    ops = [(i, words[i:i + (op >> 24 & 127)]) for i, op in instructions(words)]
    out, taken, n = (), 0, 0
    while n < len(ops):
        if not is_test(ops, n):
            n += 1
            continue
        tests, other = [n], None
        while True:
            other, end = block(ops, tests[-1] + 1)
            if other is None or not is_test(ops, other + 1) or block(ops, other + 2)[1] + 1 != end:
                break
            tests.append(other + 1)
        after = block(ops, n + 1)[1] + 1
        if len(tests) > 1:
            if other is None:
                raise ValueError('the last test has no else')
            test, scratch = no_marker(ops, tests)
            first, last = ops[n][0], ops[after][0]
            own = words[ops[other][0] + 1:ops[end][0]]
            out += words[taken:first] + test + (IF_Z,) + scratch + own + (ELSE,) + words[first:last] + (ENDIF,)
            taken = last
        n = after
    if not taken:
        raise ValueError('expected tests of the markers')
    return out + words[taken:]


def marked_apart(words):
    """The program with its leading tests, `if (a) { A; return; }` one after another, in one `if (any)`."""
    ops = [(i, words[i:i + (op >> 24 & 127)]) for i, op in instructions(words)]
    n = next(n for n in range(len(ops)) if is_test(ops, n))
    tests, start = [], ops[n][0]
    while is_test(ops, n):
        other, end = block(ops, n + 1)
        if other is not None or ops[end - 1][1][0] != RET:
            break
        tests.append(n)
        n = end + 1
    if len(tests) < 2:
        raise ValueError('expected tests that return')
    test, scratch = no_marker(ops, tests)
    return words[:start] + test + (IF_NZ,) + scratch + words[start:ops[n][0]] + (ENDIF,) + words[ops[n][0]:]
