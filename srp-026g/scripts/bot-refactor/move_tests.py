#!/usr/bin/env python3
"""Move a bot file's inline test modules out into their own files, verbatim (bot refactor Phase 2, S1).

  move_tests.py <file.rs> <module> [<module> ...]      move, then check
  move_tests.py --check <file.rs> <module> [...]       check an existing move against the file's parent commit (HEAD~1
                                                       by default; --base REV to name it)

For each module: the block `#[cfg(test)] [vis] mod <module> {` ... `}` (both at column 0) leaves `<file.rs>` and goes to
`<dir>/<stem>/<module>.rs`; the declaration keeps its attributes and visibility and becomes `[vis] mod <module>;`. The
module path is unchanged, so every test keeps its name. The body is moved as it is, only 4 spaces of indentation less
on each line that has them, except a line that starts inside a string literal (kept byte for byte). A relative
`include_str!`/`include_bytes!` path in the body gets one more `../` (the file is one folder deeper); nothing else is
edited.

The check, independent of how the move was made: the new file, wrapped back in the old header and `}`, against the old
block (its include paths one folder deeper): every string literal equal byte for byte, and everything else equal once
each run of whitespace is one space. So a move may change the width of whitespace outside strings and nothing else.

Run from the repository root, on any tip: the blocks are found by their headers, not by line numbers.
"""
import argparse, os, re, subprocess, sys

INCLUDE = re.compile(r'(include_(?:str|bytes)!\(\s*")((?:\.\./|\./)[^"]*")')
RAW = re.compile(r'b?r(#*)"')


def segments(text):
    """The text cut into ('code', ..) and ('str', ..) pieces: string, byte string and raw string literals are 'str'
    (quotes included); comments (nested block ones too), char literals and lifetimes are code."""
    out, n, i, start = [], len(text), 0, 0

    def cut(kind, end):
        nonlocal start
        if start < i0:
            out.append(('code', text[start:i0]))
        out.append((kind, text[i0:end]))
        start = end

    while i < n:
        c = text[i]
        if text.startswith('//', i):
            e = text.find('\n', i)
            i = n if e < 0 else e
        elif text.startswith('/*', i):
            depth, i = 1, i + 2
            while i < n and depth:
                if text.startswith('/*', i):
                    depth, i = depth + 1, i + 2
                elif text.startswith('*/', i):
                    depth, i = depth - 1, i + 2
                else:
                    i += 1
        elif (m := RAW.match(text, i)) and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == '_')):
            i0 = i
            e = text.index('"' + m.group(1), m.end()) + 1 + len(m.group(1))
            cut('str', e)
            i = e
        elif c == '"' or (c == 'b' and text.startswith('b"', i) and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == '_'))):
            i0 = i
            i = i + 1 if c == '"' else i + 2
            while text[i] != '"':
                i += 2 if text[i] == '\\' else 1
            cut('str', i + 1)
            i += 1
        elif c == "'" and text.startswith("'\\", i):
            i = text.index("'", i + 3) + 1
        elif c == "'" and i + 2 < n and text[i + 2] == "'":
            i += 3
        else:
            i += 1
    if start < n:
        out.append(('code', text[start:]))
    return out


def normal(text):
    return [(k, s if k == 'str' else re.sub(r'\s+', ' ', s)) for k, s in segments(text)]


def find_block(lines, module):
    head = re.compile(r'^((?:pub(?:\([^)]*\))?\s+)?)mod ' + re.escape(module) + r' \{\s*$')
    hits = [i for i, l in enumerate(lines) if head.match(l)]
    if len(hits) != 1:
        sys.exit(f'move_tests: {len(hits)} column-0 headers for `mod {module} {{`')
    i = hits[0]
    k = i - 1
    attrs = []
    while k >= 0 and (lines[k].startswith('#[') or lines[k].startswith('///')):
        attrs.append(lines[k].strip())
        k -= 1
    if '#[cfg(test)]' not in attrs:
        sys.exit(f'move_tests: `mod {module}` has no #[cfg(test)] right above it')
    j = next((n for n in range(i + 1, len(lines)) if lines[n].rstrip('\n') == '}'), None)
    if j is None:
        sys.exit(f'move_tests: no column-0 `}}` closes `mod {module}`')
    return i, j, head.match(lines[i]).group(1)


def deeper(text):
    return INCLUDE.sub(lambda m: m.group(1) + '../' + m.group(2), text)


def dedent(lines):
    """Each line 4 spaces less, except one that starts inside a string literal."""
    text = ''.join(lines)
    inside, pos = [], 0
    for kind, s in segments(text):
        if kind == 'str':
            inside.append((pos, pos + len(s)))
        pos += len(s)
    out, pos = [], 0
    for l in lines:
        in_str = any(a < pos < b for a, b in inside)
        out.append(l if in_str or not l.startswith('    ') else l[4:])
        pos += len(l)
    return out


def target(path, module):
    return os.path.join(os.path.splitext(path)[0], module + '.rs')


def check(old_lines, path, module):
    i, j, _ = find_block(old_lines, module)
    old = deeper(''.join(old_lines[i:j + 1]))
    new = open(target(path, module), encoding='utf-8', newline='').read()
    a, b = normal(old), normal(old_lines[i] + new + '}\n')
    strings = sum(1 for k, _ in a if k == 'str')
    includes = len(INCLUDE.findall(''.join(old_lines[i:j + 1])))
    if a != b:
        sys.exit(f'move_tests: {path} mod {module}: NOT equal')
    print(f'{path} mod {module}: equal ({j - i - 1} lines; {strings} string literals byte-equal; other text equal up to '
          f'whitespace width; {includes} include path(s) one folder deeper)')


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--check', action='store_true')
    ap.add_argument('--base', default='HEAD~1')
    ap.add_argument('file')
    ap.add_argument('modules', nargs='+')
    a = ap.parse_args()
    path = a.file.replace('\\', '/')
    if a.check:
        old = subprocess.run(['git', 'show', f'{a.base}:{path}'], capture_output=True, check=True).stdout.decode()
        old_lines = old.splitlines(keepends=True)
        for m in a.modules:
            check(old_lines, path, m)
        return
    lines = open(path, encoding='utf-8', newline='').read().splitlines(keepends=True)
    old_lines = list(lines)
    for m in a.modules:
        i, j, vis = find_block(lines, m)
        dest = target(path, m)
        if os.path.exists(dest):
            sys.exit(f'move_tests: {dest} exists')
        body = dedent([deeper(l) for l in lines[i + 1:j]])
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        with open(dest, 'w', encoding='utf-8', newline='\n') as f:
            f.write(''.join(body))
        lines[i:j + 1] = [f'{vis}mod {m};\n']
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        f.write(''.join(lines))
    for m in a.modules:
        check(old_lines, path, m)


if __name__ == '__main__':
    main()
