#!/usr/bin/env python3
"""Replace a module file's `use <child>::*;` with one `use <child>::<name>;` line per name used (bot refactor P2.12, S18).

  glob_imports.py <file.rs> <child> [<child> ...]      e.g. glob_imports.py .../bots/mod.rs commander drive search

Run from the repository root inside the srp-026g dev shell (cargo on the PATH), after explicit_imports.py. For each
child in turn, the column-0 line `use <child>::*;` of the file goes; then `cargo check` (explicit_imports.py's calls: the
lib and its test target, with the client-test and jump-test features and without) names what no longer resolves, in
the file or in any file under its directory (a child's `use super::{..}`, a test file's `use super::*;` chain, a
`super::name` path), and each name comes back as `use <child>::<name>;` where the glob was, the lines sorted. A name
only test code uses (a test file, a test module, a `#[cfg(test)]` item) comes back under `#[cfg(test)]`, in the same
sorted run, so the build without tests has no unused import. Every name that fails is one the glob gave (the tree built before), so it
comes back from the same child. Repeats until the files build (at most 8 rounds a child); a name used only by other
gated code (`#[cfg(not(test))]`), or an error it cannot read when no name is missing, stops it with the file and line.

Nothing else is edited. An explicit import resolves the name to the item the glob gave, which also outranks the
prelude; a name the glob gave but that no code fails without keeps resolving as before (check the children's item
names against the prelude, the primitives and the crates before running it, as the PR does).
"""
import json, os, re, subprocess, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cfg_boundary as cb  # noqa: E402
import explicit_imports as ei  # noqa: E402

OTHER_RES = [
    re.compile(r'(?:cannot|could not) find (?:[a-z ,]+ )?`(\w+)` in (?:module |crate )?`'),  # `super::name`, `super::name::item`
]
UNRESOLVED = re.compile(r'unresolved imports? ((?:`[^`]+`(?:, )?)+)')
PATH_TAIL = re.compile(r'`(?:[\w]+::)*(\w+)`')


def names_of(message):
    """The names an error says no longer resolve (empty: an error it cannot read)."""
    names = {x for rx in ei.NAME_RES + OTHER_RES for x in rx.findall(message)}
    for group in UNRESOLVED.findall(message):
        names.update(PATH_TAIL.findall(group))
    return names


def cargo_errors(under):
    """[(file, line 0-based, {names})] of the errors in files under `under`, and the errors it could not read."""
    found, unread = [], []
    for args in ei.configs(None):
        r = subprocess.run(['cargo'] + args, cwd='srp-026g', capture_output=True, text=True)
        for raw in r.stdout.splitlines():
            try:
                msg = json.loads(raw)
            except ValueError:
                continue
            if msg.get('reason') != 'compiler-message' or msg['message']['level'] != 'error':
                continue
            m = msg['message']
            spans = [s for s in m['spans'] if s.get('is_primary')]
            if not spans:
                continue
            path = 'srp-026g/' + spans[0]['file_name'].replace('\\', '/')
            line = spans[0]['line_start'] - 1
            names = names_of(m['message'])
            if names and path.startswith(under):
                found.append((path, line, names))
            else:
                unread.append(f'{path}:{line + 1}: {m["message"]}')
        if r.returncode != 0 and not found and not unread:
            sys.exit('glob_imports: cargo failed outside the files:\n' + r.stderr[-3000:])
    return found, unread


def context(tree, path, line):
    """PROD, TEST (test-only code: a test file, a test module, a `#[cfg(test)]` item) or the gate's kind."""
    if tree.file_context(path) == cb.TEST_MOD:
        return cb.TEST
    c = tree.scan(path).contexts[line]
    return cb.TEST if c in (cb.TEST, cb.TEST_MOD) else c


def lines_for(child, plain, test):
    """The lines in one sorted run (byte order, as `tests/sorted_use.rs` checks: an attribute does not end a run)."""
    out = []
    for n in sorted(plain | test):
        out += ([] if n in plain else ['#[cfg(test)]\n']) + [f'use {child}::{n};\n']
    return out


def one(file, child):
    glob = f'use {child}::*;\n'
    text = open(file, encoding='utf-8', newline='').read().splitlines(keepends=True)
    if text.count(glob) != 1:
        sys.exit(f'glob_imports: {file}: {text.count(glob)} column-0 `{glob.strip()}` lines')
    at = text.index(glob)
    under = os.path.dirname(file) + '/'
    plain, test = set(), set()
    for rnd in range(8):
        with open(file, 'w', encoding='utf-8', newline='\n') as fh:
            fh.write(''.join(text[:at] + lines_for(child, plain, test) + text[at + 1:]))
        found, unread = cargo_errors(under)
        if unread and not found:
            sys.exit('glob_imports: errors it cannot place:\n' + '\n'.join(unread))
        if not found:
            print(f'glob_imports: {child}: built after {rnd} round(s): {len(plain)} names, {len(test - plain)} test-only')
            return
        tree = cb.Tree('WORKTREE', '.')
        alone = []
        for path, line, names in found:
            c = context(tree, path, line)
            if c == cb.PROD:
                plain.update(names)
            elif c == cb.TEST:
                test.update(names)
            else:
                alone.append((path, line, c, names))
        alone = [f'{p}:{l + 1}: {sorted(n - plain)} ({c})' for p, l, c, n in alone if n - plain]
        if alone:
            sys.exit('glob_imports: names only gated code uses, place by hand:\n' + '\n'.join(alone))
    sys.exit(f'glob_imports: {child}: still failing after 8 rounds')


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    file = sys.argv[1].replace('\\', '/')
    for child in sys.argv[2:]:
        one(file, child)


if __name__ == '__main__':
    main()
