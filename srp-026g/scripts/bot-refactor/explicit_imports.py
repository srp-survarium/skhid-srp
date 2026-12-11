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
`{float}` left ambiguous, wait for the next round, and stop it only when no name is missing); a name it cannot place (code gated on the test build outside a test module, or an
error it cannot read) stops it with the file and line.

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
TRAIT_RE = re.compile(r'trait `(?:[\w:]+::)?(\w+)` which provides')
TEST_MOD = re.compile(r'^(\s*)(?:pub(?:\([^)]*\))?\s+)?mod (\w+) \{\s*$')


def configs(files):
    """One cargo call a round: the lib and its test target, with the test-only features, which compile every bot file.
    Code gated on a feature being off would need a second call; the bot files have none."""
    return [['check', '--release', '-p', 'match-server', '--lib', '--tests', '--features', 'client-test,jump-test',
             '--message-format=json']]


def cargo_errors(files):
    """{(file, line 0-based): {names}}, and the errors it could not read, over every configuration."""
    found, unread = {}, []
    for args in configs(files):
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
            if names:
                found.setdefault((path, line), set()).update(names)
            else:
                unread.append(f'{path}:{line + 1}: {m["message"]}')
        if r.returncode != 0 and not found and not unread:
            sys.exit('explicit_imports: cargo failed outside the files:\n' + r.stderr[-3000:])
    return found, unread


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
        state[f] = {'top': set(), 'mods': {}, 'text': lines[:at] + ['\x00TOP\n'] + lines[at + 1:]}
    children = {}
    for rnd in range(8):
        write(state)
        write_children(children, state)
        found, unread = cargo_errors(files)
        if unread and not found:
            sys.exit('explicit_imports: errors it cannot place:\n' + '\n'.join(unread))
        if not found:
            print(f'explicit_imports: built after {rnd} round(s)')
            for f in files:
                s = state[f]
                mods = ', '.join(f'{k.strip()[:-2]}: {len(v - s["top"])}' for k, v in s['mods'].items())
                print(f'  {f}: {len(s["top"])} names' + (f'; test modules {mods}' if mods else ''))
            for f, c in children.items():
                print(f'  {f} (child of {parent_of(f)}): {len(c["names"] - state[parent_of(f)]["top"])} names')
            return
        seen, gated = {}, {}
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
            if f not in seen:  # the text cargo saw: adding names below moves the lines of this round's later errors
                lines = render(s)
                seen[f] = (lines, cb.scan(''.join(lines)).contexts)
            lines, ctx = seen[f]
            k = enclosing_test_module(lines, ctx, line)
            if k is not None:
                s['mods'].setdefault(lines[k], set()).update(names)
            elif ctx[line] == cb.PROD:
                s['top'].update(names)
            else:
                gated.setdefault(f, []).append((line, ctx[line], names))
        # Gated code (`#[cfg(test)] fn`, a bench hook) is fine when production code of the file uses the name too
        # (its error is in the same round): a name only gated code uses would need a gated import, placed by hand.
        alone = [f'{f}:{line + 1}: {sorted(names - state[f]["top"])} ({c})'
                 for f, rows in gated.items() for line, c, names in rows if names - state[f]['top']]
        if alone:
            sys.exit('explicit_imports: names only gated code uses, place by hand:\n' + '\n'.join(alone))
    sys.exit('explicit_imports: still failing after 8 rounds')


def render(s):
    out = []
    for l in s['text']:
        if l == '\x00TOP\n':
            if s['top']:
                out.append(use_line('super', s['top']))
            continue
        out.append(l)
        own = s['mods'].get(l, set()) - s['top']  # the top's names reach the module through its `use super::*;`
        if own:
            ind = TEST_MOD.match(l).group(1) + '    '
            out.append(use_line('super::super', own, ind))
    return out


def write_children(children, state):
    for f, c in children.items():
        own = c['names'] - state[parent_of(f)]['top']  # as in a test module: the parent's names come through the glob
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
