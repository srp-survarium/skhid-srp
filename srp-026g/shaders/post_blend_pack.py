"""Add the vignette branch after the lighting pack’s colour grading.

The source is the game's own, stock/sm_4_0/complex_post_process_blend.ps. Compiled as it is, all 12
permutations `__Q____________________DI...` (Q the post-process quality, D the bokeh depth of field,
I its image) must be the shipped bytecode, or nothing is built. /D SRP_VIGNETTE_BRANCH=1 makes the
vignette's `if` a [branch]; the pack holds the programs it changes (the six of quality 2 and 3).

A program the lighting pack replaces is that pack's (the stock program with a tone curve per map)
with its end changed: after the grading table's read, its last texture read, it ends as the stock
program does, token for token (checked), and that end reads nothing computed before the read but
the read's result; the end of the program compiled with the define takes its place. Its STAT chunk
stays as that pack left it (the stock program's). Every other program is the stock blob's include
records with the DXBC compiled with the define.
"""
import struct
import subprocess
import sys

from point_light_pack import HERE, checksum, instructions, program, windows

SOURCE = HERE / 'stock/sm_4_0/complex_post_process_blend.ps'
FAMILY = 'shaders/sm_4_0/complex_post_process_blend.ps/'
OPCODE = 0x7ff
SAMPLE_L = 0x48
FIRST_DCL = 0x58


def dxbc_at(blob):
    """Where a shipped blob's DXBC starts, after its include records."""
    return 4 + 264 * struct.unpack_from('<I', blob)[0]


def compiled(out, permutation, *defines):
    """The source's DXBC for a permutation's values."""
    values = zip(('GLOBAL_POST_PROCESS_QUALITY', 'CONFIG_USE_BOKEH_DOF', 'CONFIG_USE_BOKEH_IMAGE'),
                 (permutation[2], permutation[23], permutation[24]))
    run = subprocess.run([HERE / 'fxc.sh', '/nologo', '/Zpr', '/O3', '/T', 'ps_4_0', '/E', 'main',
                          *(arg for name, value in values for arg in ('/D', f'{name}={value}')),
                          *(arg for define in defines for arg in ('/D', define)),
                          '/Fo', windows(out), windows(SOURCE)], capture_output=True, text=True)
    if run.returncode:
        sys.exit(run.stdout + run.stderr)
    return out.read_bytes()


def parts(dxbc):
    """A compiled program's SHDR words: its declarations, and its code after the last texture read."""
    _, words = program(dxbc)
    ops = list(instructions(words))
    code = next(i for i, op in ops if op & OPCODE < FIRST_DCL)
    read = [i for i, op in ops if op & OPCODE == SAMPLE_L][-1]
    return words[2:code], words[read + (words[read] >> 24 & 127):]


def with_end(blob, old, new):
    """A blob whose program ends with the words `old`, ending with `new` instead."""
    start = dxbc_at(blob)
    dxbc = blob[start:]
    chunk, words = program(dxbc)
    if words[-len(old):] != old:
        raise ValueError('the program does not end as the stock one')
    size = len(words) - len(old) + len(new)
    code = struct.pack(f'<{size}I', words[0], size, *words[2:len(words) - len(old)], *new)
    dxbc = bytearray(dxbc[:chunk + 8] + code + dxbc[chunk + 8 + len(words) * 4:])
    # The container and SHDR change size; only the trailing STAT chunk moves.
    struct.pack_into('<I', dxbc, 24, len(dxbc))
    struct.pack_into('<I', dxbc, 32 + 4 * 4, chunk + 8 + size * 4)
    struct.pack_into('<I', dxbc, chunk + 4, size * 4)
    dxbc[4:20] = checksum(dxbc)
    return blob[:start] + dxbc


def update(work, stock, programs):
    """Branch at the end of the mapped and unmapped variants, keeping each tone curve."""
    paths = sorted(path for path in stock if path.startswith(FAMILY))
    if len(paths) != 12:
        raise ValueError(f'{len(paths)} stock complex_post_process_blend.ps programs, expected 12')
    changed = 0
    for path in paths:
        permutation = path.removeprefix(FAMILY)
        original = stock[path]
        rebuilt = compiled(work / 'post.dxbc', permutation)
        if rebuilt != original[dxbc_at(original):]:
            raise ValueError(f'{SOURCE.name} does not rebuild the shipped {permutation}')
        branch = compiled(work / 'post.dxbc', permutation, 'SRP_VIGNETTE_BRANCH=1')
        if branch == rebuilt:
            continue
        if path in programs:
            declarations, end = parts(rebuilt)
            branch_declarations, branch_end = parts(branch)
            if declarations != branch_declarations:
                raise ValueError(f'{permutation}: the define changes the declarations')
            programs[path] = with_end(programs[path], end, branch_end)
        else:
            programs[path] = original[:dxbc_at(original)] + branch
        changed += 1
    print(f'{SOURCE.name} rebuilds all 12 shipped programs, {changed} with the vignette branch')
