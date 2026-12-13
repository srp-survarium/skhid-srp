#!/usr/bin/env python3
"""Replace a bot file's `use super::*;` with the names it uses from there (bot refactor Phase 2, S18).

  explicit_imports.py <file.rs> [<file.rs> ...]

Run from the repository root inside the srp-026g dev shell (cargo on the PATH). For each file the column-0 line
`use super::*;` goes; then `cargo check` (match-server's lib and its test target in one call, with the client-test and
jump-test features) names what no longer resolves, and each name comes back in one sorted
`use super::{..};` where the glob was. A name a file's inline `#[cfg(test)]` module used through its own
`use super::*` comes back in that module as `use super::super::{..};` (the glob's module seen from it), unless the file's own top line has it (then it comes through the module's
`use super::*;`); the same goes for a child module in its own file
(`<stem>/tests.rs` under `<stem>.rs`, whose `use super::*;` imported the parent's glob imports too): its names come
back as `use super::super::{..};` right after its own `use super::*;`, and that file is edited only so. Repeats until
the files build (at most 8 rounds; a round's other errors, often follow-ons of the missing names such as a
`{float}` left ambiguous, wait for the next round, and stop it only when no name is missing). Each round builds twice,
with the test-only features and without them; a name only the second build misses (code gated on a feature being off)
comes back under that code's own `#[cfg(..)]`. A name only code gated on
the test build uses outside a test module (a `#[cfg(test)]` item or block, a `#[cfg(any(test, feature = ..))]` hook)
comes back after the top line under that code's own `#[cfg(..)]` (several: `any(..)` of them), so no build has an
unused or a missing import. A name it cannot place (code gated on `not(test)`, a gate whose attribute it cannot find, or
an error it cannot read) stops it with the file and line. A `super::name` path that no longer resolves (in an inline
module of the file, or at the top of a test child file, where `super` is the file whose glob went) brings the name back
into that file: into its top line from production code (a counters module), else under the test code's cfg.

Nothing else is edited, and no name is added that the files do not use: the glob's module is the same, so every name
resolves to the item it resolved to before, unless the file also has a same-named item of its own or another import
(then the old code used that one and the name never failed). Branches open across this change run it on their tip.
"""
import json, os, re, subprocess, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cfg_boundary as cb  # noqa: E402

GLOB = 'use super::*;\n'
WIDTH = 120
NAME_RES = [
    # Not `cannot find attribute`: a derive's helper (`#[serde(..)]`) fails while the derive is out of scope, and
    # resolves once it is back; one still missing then stops the script as an error it cannot place.
    re.compile(r'cannot find (?!attribute)(?:[a-z ,]+) `(\w+)` in this scope'),
    re.compile(r'use of undeclared (?:type|crate or module|type or module) `(\w+)`'),
    re.compile(r'cannot find macro `(\w+)` in this scope'),
]
SUPER_RE = re.compile(r'(?:cannot|could not) find (?:[a-z ,]+ )?`(\w+)` in (?:module )?`super`')
TRAIT_RE = re.compile(r'trait `(?:[\w:]+::)?(\w+)` which provides')
TEST_MOD = re.compile(r'^(\s*)(?:pub(?:\([^)]*\))?\s+)?mod (\w+) \{\s*$')
CFG_ATTR = re.compile(r'^\s*#\[cfg\((.+)\)\]\s*$')


def configs(files):
    """Two cargo calls a round: the lib and its test target with the test-only features, which compile every bot file,
    then without them, for code gated on a feature being off (think.rs's `#[cfg(not(feature = "jump-test"))]`)."""
    lib = ['check', '--release', '-p', 'match-server', '--lib', '--tests', '--message-format=json']
    return [lib + ['--features', 'client-test,jump-test'], lib]


def cargo_errors(files):
    """{(file, line 0-based): {names}}, the same for `super::name` paths, the same for names only the build without
    the features misses (code gated on a feature being off), and the errors it could not read."""
    found, supers, unread = {}, {}, []
    off = {}
    for n, args in enumerate(configs(files)):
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
            if path not in files and parent_of(path) not in files:
                continue
            line = spans[0]['line_start'] - 1
            text = m['message'] + '\n' + '\n'.join(c['message'] for c in m.get('children', []))
            names = {x for rx in NAME_RES for x in rx.findall(m['message'])} | set(TRAIT_RE.findall(text))
            up = set(SUPER_RE.findall(m['message']))
            if names and n > 0 and (path, line) not in found:
                off.setdefault((path, line), set()).update(names)
            elif names:
                found.setdefault((path, line), set()).update(names)
            elif up:
                supers.setdefault((path, line), set()).update(up)
            else:
                unread.append(f'{path}:{line + 1}: {m["message"]}')
        if r.returncode != 0 and not found and not supers and not off and not unread:
            sys.exit('explicit_imports: cargo failed outside the files:\n' + r.stderr[-3000:])
    return found, supers, off, unread


def parent_of(path):
    """The file that declares the module `path` (`a/b/c.rs` -> `a/b.rs`, or `a/b/mod.rs` when that one exists)."""
    d = os.path.dirname(path)
    if os.path.basename(path) == 'mod.rs':
        d = os.path.dirname(d)
    return d + '.rs' if os.path.exists(d + '.rs') else os.path.join(d, 'mod.rs').replace('\\', '/')


def use_line(prefix, names, indent=''):
    names = sorted(names, key=lambda n: (n != 'self', n))
    if len(names) == 1 and names[0] != 'self':
        return f'{indent}use {prefix}::{names[0]};\n'
    one = f'{indent}use {prefix}::{{{", ".join(names)}}};\n'
    if len(one) - 1 <= WIDTH:
        return one
    rows, row = [], indent + '    '
    for n in names:
        item = n + ','
        if len(row) + len(item) + 1 > WIDTH and row.strip():
            rows.append(row.rstrip() + '\n')
            row = indent + '    '
        row += item + ' '
    rows.append(row.rstrip() + '\n')
    return f'{indent}use {prefix}::{{\n' + ''.join(rows) + f'{indent}}};\n'


def inside_inline_module(lines, line):
    """Whether `line` is inside an inline `mod name { .. }` of its file (then its `super` is that file)."""
    for k in range(line, -1, -1):
        m = re.match(r'^(\s*)(?:pub(?:\([^)]*\))?\s+)?mod \w+ \{\s*$', lines[k])
        if m:
            close = next((j for j in range(k + 1, len(lines)) if lines[j].rstrip('\n') == m.group(1) + '}'), None)
            if close is not None and close > line:
                return True
    return False


def enclosing_test_module(lines, contexts, line):
    """The header line of the inline test module around `line`, or None."""
    for k in range(line, -1, -1):
        m = TEST_MOD.match(lines[k])
        if m and k + 1 < len(contexts) and contexts[k + 1] == cb.TEST_MOD and contexts[line] == cb.TEST_MOD:
            ind = len(m.group(1))
            close = next((j for j in range(k + 1, len(lines)) if lines[j].rstrip('\n') == ' ' * ind + '}'), None)
            if close is not None and close > line:
                return k
    return None


def cfg_of(lines, contexts, line):
    """The predicate of the nearest `#[cfg(..)]` line above `line` in its gated run, or None."""
    for k in range(line, -1, -1):
        if contexts[k] == cb.PROD:
            return None
        m = CFG_ATTR.match(lines[k])
        if m:
            return m.group(1)
    return None


def indent(line):
    return len(line) - len(line.lstrip(' '))


def attr_cfg(lines, line):
    """The `#[cfg(..)]` on the statement or item at `line`, or on a block around it (the nearest), or None."""
    cur = line
    while cur > 0:
        ind = indent(lines[cur])
        k = cur - 1
        while k >= 0 and lines[k].strip().startswith('//'):
            k -= 1
        while k >= 0 and lines[k].strip().startswith('#['):
            m = CFG_ATTR.match(lines[k])
            if m and indent(lines[k]) == ind:
                return m.group(1)
            k -= 1
        if ind == 0:
            return None
        cur = next((j for j in range(cur - 1, -1, -1) if indent(lines[j]) < ind and lines[j].rstrip().endswith('{')), 0)
    return None


def holds_in_test(pred):
    """Whether the cfg predicate holds in every test build (`test`, or `any(..)` with `test` among its arms)."""
    if pred == 'test':
        return True
    m = re.fullmatch(r'any\((.*)\)', pred)
    return bool(m) and 'test' in [a.strip() for a in m.group(1).split(',')]


def gate_pred(preds):
    preds = sorted(preds)
    return preds[0] if len(preds) == 1 else f'any({", ".join(preds)})'


def test_visible(s):
    """The file's gated names a test module or test child sees through its `use super::*;`."""
    return {n for n, p in s['gated'].items() if holds_in_test(gate_pred(p))}


def main():
    files = [f.replace('\\', '/') for f in sys.argv[1:]]
    if not files:
        sys.exit(__doc__)
    state = {}
    for f in files:
        lines = open(f, encoding='utf-8', newline='').read().splitlines(keepends=True)
        if lines.count(GLOB) != 1:
            sys.exit(f'explicit_imports: {f}: {lines.count(GLOB)} column-0 `use super::*;` lines')
        at = lines.index(GLOB)
        state[f] = {'top': set(), 'mods': {}, 'gated': {}, 'text': lines[:at] + ['\x00TOP\n'] + lines[at + 1:]}
    children = {}
    for rnd in range(8):
        write(state)
        write_children(children, state)
        found, supers, off, unread = cargo_errors(files)
        found_any = found or supers or off
        if unread and not found_any:
            sys.exit('explicit_imports: errors it cannot place:\n' + '\n'.join(unread))
        if not found_any:
            print(f'explicit_imports: built after {rnd} round(s)')
            for f in files:
                s = state[f]
                mods = ', '.join(f'{k.strip()[:-2]}: {len(v - s["top"] - test_visible(s))}' for k, v in s['mods'].items())
                gated = len(set(s['gated']) - s['top'])
                print(f'  {f}: {len(s["top"])} names' + (f'; gated {gated}' if gated else '')
                      + (f'; test modules {mods}' if mods else ''))
            for f, c in children.items():
                p = state[parent_of(f)]
                print(f'  {f} (child of {parent_of(f)}): {len(c["names"] - p["top"] - test_visible(p))} names')
            return
        # The text cargo saw, before this round adds a name: an added line moves the lines of the round's later errors.
        seen = {}
        for f, s in state.items():
            lines = render(s)
            seen[f] = (lines, cb.scan(''.join(lines)).contexts)
        gated, alone = {}, []
        tree = cb.Tree('WORKTREE', '.')
        for (f, line), names in sorted(off.items()):
            # Only the build without the features misses these: code gated on a feature being off. Its own cfg gates them.
            pred = attr_cfg(seen[f][0], line) if f in state else None
            if pred is None:
                alone.append(f'{f}:{line + 1}: {sorted(names)} (without the features)')
                continue
            for n in names - state[f]['top']:
                state[f]['gated'].setdefault(n, set()).add(pred)
        for (f, line), names in sorted(supers.items()):
            # `super::name` from an inline module of a listed file, or from the top of a test child file: `super` is
            # the file whose glob went. Anywhere else the error is not the glob's.
            lines = open(f, encoding='utf-8', newline='').read().splitlines(keepends=True)
            if f in state and inside_inline_module(lines, line) and tree.file_context(f) == cb.PROD:
                ctx = cb.scan(''.join(lines)).contexts
                if enclosing_test_module(lines, ctx, line) is not None:
                    pred = 'test'
                elif ctx[line] == cb.PROD:
                    state[f]['top'].update(names)
                    continue
                else:
                    pred = cfg_of(lines, ctx, line) if ctx[line] == cb.TEST else None
                if pred is None:
                    alone.append(f'{f}:{line + 1}: {sorted(names)} (super::, {ctx[line]})')
                    continue
                owner = f
            elif f not in state and parent_of(f) in state and not inside_inline_module(lines, line) \
                    and tree.file_context(f) == cb.TEST_MOD:
                owner, pred = parent_of(f), 'test'
            else:
                alone.append(f'{f}:{line + 1}: {sorted(names)} (super::)')
                continue
            for n in names:
                state[owner]['gated'].setdefault(n, set()).add(pred)
        for (f, line), names in sorted(found.items()):
            if f not in state:
                if f not in children:
                    lines = open(f, encoding='utf-8', newline='').read().splitlines(keepends=True)
                    if lines.count(GLOB) != 1:
                        sys.exit(f'explicit_imports: {f}:{line + 1}: {sorted(names)}: a child file without one `use super::*;`')
                    children[f] = {'names': set(), 'lines': lines}
                children[f]['names'].update(names)
                continue
            s = state[f]
            lines, ctx = seen[f]
            k = enclosing_test_module(lines, ctx, line)
            if k is not None:
                s['mods'].setdefault(lines[k], set()).update(names)
            elif ctx[line] == cb.PROD:
                s['top'].update(names)
            else:
                gated.setdefault(f, []).append((line, ctx[line], cfg_of(lines, ctx, line), names))
        # Gated code (`#[cfg(test)] fn`, a bench hook) needs no line of its own when production code of the file uses
        # the name too (its error is in the same round); else the name comes back under the code's own cfg.
        for f, rows in gated.items():
            s = state[f]
            for line, c, pred, names in rows:
                rest = names - s['top']
                if not rest:
                    continue
                if c == cb.NOT_TEST or pred is None:
                    alone.append(f'{f}:{line + 1}: {sorted(rest)} ({c}, {pred})')
                    continue
                for n in rest:
                    s['gated'].setdefault(n, set()).add(pred)
        if alone:
            sys.exit('explicit_imports: names only gated code uses, place by hand:\n' + '\n'.join(alone))
    sys.exit('explicit_imports: still failing after 8 rounds')


def render(s):
    out = []
    for l in s['text']:
        if l == '\x00TOP\n':
            if s['top']:
                out.append(use_line('super', s['top']))
            groups = {}
            for n, preds in s['gated'].items():
                if n not in s['top']:
                    groups.setdefault(gate_pred(preds), set()).add(n)
            for pred in sorted(groups):
                out += [f'#[cfg({pred})]\n', use_line('super', groups[pred])]
            continue
        out.append(l)
        # The top's names, and the gated ones every test build has, reach the module through its `use super::*;`.
        own = s['mods'].get(l, set()) - s['top'] - test_visible(s)
        if own:
            ind = TEST_MOD.match(l).group(1) + '    '
            out.append(use_line('super::super', own, ind))
    return out


def write_children(children, state):
    for f, c in children.items():
        p = state[parent_of(f)]
        own = c['names'] - p['top'] - test_visible(p)  # as in a test module: the parent's names come through the glob
        out = []
        for l in c['lines']:
            out.append(l)
            if l == GLOB and own:
                out.append(use_line('super::super', own))
        with open(f, 'w', encoding='utf-8', newline='\n') as fh:
            fh.write(''.join(out))


def write(state):
    for f, s in state.items():
        with open(f, 'w', encoding='utf-8', newline='\n') as fh:
            fh.write(''.join(render(s)))


if __name__ == '__main__':
    main()
