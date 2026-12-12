#!/usr/bin/env python3
"""Move named column-0 items of a bot file, verbatim, to the end of another file (bot refactor Phase 2, S10).

  move_items.py <from.rs> <to.rs> <item> [<item> ...]

An item is `Name` (its `struct`, `enum`, `type`, `const` or `static` with every `impl .. Name` block of the file: `impl Name`,
`impl Default for Name`, `impl Trait for Name`) or `fn:name` (a free function). Each block goes with the doc comments
and attributes right above it, from its first line to the `}` (or `;`) that closes it at column 0, byte for byte, in
the order the blocks stand in <from.rs>; the blank line after a block goes with it. <to.rs> is made if missing; the
moved blocks are appended, a blank line between them. Imports, `mod`/`pub use` lines and paths are not touched: the
PR's next commit does those by hand, so this commit only moves.
"""
import os, re, sys

VIS = r'(?:pub(?:\([^)]*\))?\s+)?'


def starts(name):
    """Regexes of the first line of each block of an item."""
    if name.startswith('fn:'):
        return [re.compile(rf'^{VIS}(?:const\s+)?fn {re.escape(name[3:])}\b')]
    n = re.escape(name)
    return [re.compile(rf'^{VIS}(?:struct|enum|type|const|static) {n}\b'),
            re.compile(rf'^impl(?:<[^>]*>)?\s+(?:[\w:<>, ]+\s+for\s+)?{n}\b(?:<[^>]*>)?\s*\{{')]


def block(lines, at):
    """(first, end): the block starting at `at`, with its doc comments and attributes, to its closing line."""
    first = at
    while first > 0 and re.match(r'^(///|#\[|#!\[)', lines[first - 1]) and not lines[first - 1].startswith('#!['):
        first -= 1
    if lines[at].rstrip().endswith(';'):
        return first, at
    end = next(j for j in range(at, len(lines)) if lines[j].rstrip('\n') in ('}', '};'))
    return first, end


def main():
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    src, dst, items = sys.argv[1], sys.argv[2], sys.argv[3:]
    lines = open(src, encoding='utf-8', newline='').read().splitlines(keepends=True)
    taken = []
    for item in items:
        regs = starts(item)
        found = [k for k, l in enumerate(lines) if any(r.match(l) for r in regs)]
        if not found:
            sys.exit(f'move_items: {src}: no block of {item}')
        for k in found:
            taken.append(block(lines, k))
    taken.sort()
    for (a, b), (c, _) in zip(taken, taken[1:]):
        if c <= b:
            sys.exit(f'move_items: {src}: blocks overlap at lines {a + 1}-{b + 1} and {c + 1}')
    moved, keep, last = [], [], 0
    for a, b in taken:
        keep += lines[last:a]
        if moved:
            moved.append('\n')
        moved += lines[a:b + 1]
        last = b + 1
        if last < len(lines) and lines[last].strip() == '':
            last += 1  # the blank line after the block goes with it
    keep += lines[last:]
    old = open(dst, encoding='utf-8', newline='').read() if os.path.exists(dst) else ''
    with open(dst, 'w', encoding='utf-8', newline='\n') as f:
        f.write(old + ('\n' if old else '') + ''.join(moved))
    with open(src, 'w', encoding='utf-8', newline='\n') as f:
        f.write(''.join(keep))
    print(f'move_items: {src} -> {dst}: {len(taken)} blocks, {sum(b - a + 1 for a, b in taken)} lines')


if __name__ == '__main__':
    main()
