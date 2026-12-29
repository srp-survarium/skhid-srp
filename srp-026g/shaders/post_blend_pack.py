#!/usr/bin/env python3
"""Build post-blend: the post blend (complex_post_process_blend.ps) jumping over its vignette while the
environment's vignette power is 0, and past the tone curves of other maps on a map without a marker, as a
resource-porter pack. Run under tools/dev.

    post_blend_pack.py <stock resources.db> <three-maps-021-lighting pack folder> <new pack folder>

The source is the game's own, stock/sm_4_0/complex_post_process_blend.ps. Compiled as it is, all 12
permutations `__Q____________________DI...` (Q the post-process quality, D the bokeh depth of field,
I its image) must be the shipped bytecode, or nothing is built. /D SRP_VIGNETTE_BRANCH=1 makes the
vignette's `if` a [branch]; the pack holds the programs it changes (the six of quality 2 and 3) and those
of the lighting pack.

A program the lighting pack replaces is that pack's (the stock program with a tone curve per map)
with its end changed: after the grading table's read, its last texture read, it ends as the stock
program does, token for token (checked), and that end reads nothing computed before the read but
the read's result; the end of the program compiled with the define takes its place. Its STAT chunk
stays as that pack left it (the stock program's). That program asks for each map's marker in turn, every
pixel, and the game's own curve is the last answer: 27 questions, a third of the pass on every 0.26g map.
Here one question comes before them: a marker is further than 32000 from 0 (checked for each), so with
less the game's curve is taken at once, the same instructions again. Every other program is the stock blob's include
records with the DXBC compiled with the define.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

from point_light_pack import HERE, LIGHTING, instructions, listed_pack, program, windows, with_words, words_of
from unmarked import unmarked_first

sys.path.append(str(Path(__file__).resolve().parents[2] / 'release'))
import pack_manifest  # noqa: E402

SOURCE = HERE / 'stock/sm_4_0/complex_post_process_blend.ps'
FAMILY = 'shaders/sm_4_0/complex_post_process_blend.ps/'
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
VERSION = '3'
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
    """A blob whose program ends with the words `old`, ending with `new` instead, and asks for no marker first."""
    words = words_of(blob)
    if words[-len(old):] != old:
        raise ValueError('the program does not end as the stock one')
    return with_words(blob, unmarked_first(words[:len(words) - len(old)] + new))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('stock_db', type=Path)
    parser.add_argument('lighting', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    lighting = listed_pack(args.lighting, LIGHTING)
    if lighting['base_db_sha256'] != STOCK_DB:
        parser.error(f'{args.lighting} is not {LIGHTING} over the stock 0.26g resources.db')
    replaced = {op['path'] for op in lighting['operations'] if op['op'] == 'replace_file'}
    repo = Path(subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], cwd=HERE, text=True).strip()).parent
    dbgrab = os.environ.get('DBGRAB', repo / 'tools/re-kit/common/dbgrab/target/release/dbgrab')
    operations, made = [], {}
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        subprocess.run([dbgrab, args.stock_db, 'get', FAMILY, tmp / 'stock'], check=True, stdout=subprocess.DEVNULL)
        prefix = FAMILY.replace('/', '__')
        stocks = {file.name[len(prefix):]: file.read_bytes() for file in sorted((tmp / 'stock').glob(prefix + '*'))}
        if len(stocks) != 12:
            parser.error(f'{len(stocks)} stock complex_post_process_blend.ps programs, not 12')
        rebuilt = {}
        for permutation, stock in stocks.items():
            rebuilt[permutation] = compiled(tmp / 'out.dxbc', permutation)
            if rebuilt[permutation] != stock[dxbc_at(stock):]:
                parser.error(f'{SOURCE.name} does not rebuild the shipped {permutation}')
        print(f'{SOURCE.name} rebuilds the 12 shipped programs')
        for permutation, stock in stocks.items():
            branch = compiled(tmp / 'out.dxbc', permutation, 'SRP_VIGNETTE_BRANCH=1')
            if FAMILY + permutation in replaced:
                base = (args.lighting / 'files' / FAMILY / permutation).read_bytes()
                (declarations, end), (branch_declarations, branch_end) = parts(rebuilt[permutation]), parts(branch)
                if declarations != branch_declarations:
                    parser.error(f'{permutation}: the define changes the declarations')
                blob = with_end(base, end, branch_end)
            elif branch == rebuilt[permutation]:
                continue
            else:
                base = stock
                blob = stock[:dxbc_at(stock)] + branch
            made[permutation] = blob
            operations.append({'op': 'replace_file', 'path': FAMILY + permutation,
                               'base_sha256': hashlib.sha256(base).hexdigest()})
    blobs = hashlib.sha256()
    for permutation, blob in made.items():
        target = args.out / 'files' / FAMILY / permutation
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
        blobs.update(blob)
    pack = {
        'format_version': 1, 'id': 'post-blend', 'version': VERSION, 'target_build': '0.26g',
        'description': 'The post blend jumps over its vignette while the vignette power is 0, '
                       'and past the other maps\' tone curves on a map without a marker. Built by '
                       f'srp-026g/shaders/post_blend_pack.py over {LIGHTING}@{lighting["version"]}. '
                       f'SHA-256 of the {len(made)} blobs in order ' + blobs.hexdigest(),
        'requires': [LIGHTING],
        'base_db_sha256': STOCK_DB,
        'operations': operations,
    }
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    pack_manifest.seal(args.out)
    print(f'{manifest}: {hashlib.sha256(manifest.read_bytes()).hexdigest()}')


if __name__ == '__main__':
    main()
