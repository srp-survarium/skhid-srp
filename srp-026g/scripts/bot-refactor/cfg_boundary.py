#!/usr/bin/env python3
"""The cfg-boundary rule of a bot refactor PR: no line added to, removed from or moved across a
`#[cfg(test)]` / `#[cfg(not(test))]` boundary.

Why: the decision digests that prove a refactor changed no behaviour come from the test build. Production
files hold `#[cfg(test)]` bench hooks (fields, statements, whole blocks) and a few `#[cfg(not(test))]` lines,
so a refactor that moves a line into or out of such a region changes the server and the bench differently,
and the digest would not see it. This check reads both sides of a diff and refuses that.

Every line of a changed Rust file gets one context:
  P   production: compiled in both builds
  T   gated to the test build inside production code (`#[cfg(test)]` on an item, field, statement or
      arm, `cfg!(test)` on the line, a `bench!(..)` call: `bots/mod.rs` drops it from every other build)
  N   gated to the non-test build (`#[cfg(not(test))]`, `cfg!(not(test))`, `#[cfg(not(any(test, ..)))]`)
  TM  test code: a `#[cfg(test)]` module, or a file whose `mod` line is (`mod tests;`), or a file under a
      `tests/` folder or named `tests.rs`
A line is its text with the indentation and the ends' spaces cut; blank lines and comment-only lines
do not count.

Over all changed files together, per line text, the counts by context before and after must satisfy:
  - the T count and the N count are unchanged (no gated line added, removed, or moved in from P/TM);
  - no line leaves P while the same text arrives in TM, or the other way round (code moved between the
    server and a test module). Short lines (under 12 characters, or punctuation only) are not held to this
    second rule: `}` and `Ok(())` are in every file.
Moves inside one context, from file to file, are free: that is what a pure-move PR does.

  cfg_boundary.py [--base REV] [--head REV] [--path PREFIX ...] [--allow-gated]
    --base   the branch the PR goes into (default: the newest origin/refactor/bots-*, else origin/main); the diff is
             from its merge-base with the head
    --head   the PR's commit (default HEAD; WORKTREE reads the working tree)
    --path   only Rust files under these repo paths (default srp-026g/servers/match-server/src)
    --allow-gated  report but do not fail (the bench-hook step S6, whose job is to move them)
Exit 0 when the rule holds, 1 when it does not, 2 on a usage or git error.
"""

from __future__ import annotations

import argparse
import collections
import re
import subprocess
import sys
from dataclasses import dataclass, field

PROD, TEST, NOT_TEST, TEST_MOD = "P", "T", "N", "TM"
SHORT = 12
DEFAULT_PATH = "srp-026g/servers/match-server/src"

# --- lexing ------------------------------------------------------------------------------------


@dataclass
class Tok:
    kind: str  # "id", "punct", "lit" (string/char/number), "lifetime"
    text: str
    line: int  # 0-based


_ID = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
_NUM = re.compile(r"[0-9][0-9A-Za-z_.]*")
_RAW = re.compile(r'b?r(#*)"')
_CHAR = re.compile(r"(\\u\{[0-9a-fA-F]+\}|\\x[0-9a-fA-F]{2}|\\.|[^\\'\n])'")


def lex(src: str) -> list[Tok]:
    """Rust tokens with their line, comments dropped. Enough of Rust for brackets and attributes: strings,
    raw strings, chars and lifetimes are told apart so that a bracket inside them is not counted."""
    toks: list[Tok] = []
    i, n, line = 0, len(src), 0

    def advance_to(j: int) -> None:
        nonlocal i, line
        line += src.count("\n", i, j)
        i = j

    while i < n:
        c = src[i]
        if c == "\n":
            line += 1
            i += 1
        elif c.isspace():
            i += 1
        elif src.startswith("//", i):
            j = src.find("\n", i)
            advance_to(n if j < 0 else j)
        elif src.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if src.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif src.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            advance_to(j)
        elif (c == "r" or c == "b") and (m := _RAW.match(src, i)) is not None:
            hashes = m.group(1)
            end = src.find('"' + hashes, m.end())
            j = n if end < 0 else end + 1 + len(hashes)
            toks.append(Tok("lit", "<str>", line))
            advance_to(j)
        elif c == '"' or (c == "b" and src.startswith('b"', i)):
            j = i + (2 if c == "b" else 1)
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            toks.append(Tok("lit", "<str>", line))
            advance_to(min(j + 1, n))
        elif c == "'" or (c == "b" and src.startswith("b'", i)):
            j = i + (2 if c == "b" else 1)
            # A char literal: 'x', '\n', '\u{..}', '''; else a lifetime / label.
            m = _CHAR.match(src, j)
            if m is not None:
                toks.append(Tok("lit", "<char>", line))
                advance_to(m.end())
            else:
                m = _ID.match(src, j)
                end = m.end() if m else j
                toks.append(Tok("lifetime", src[i:end], line))
                advance_to(end)
        elif (m := _ID.match(src, i)) is not None:
            toks.append(Tok("id", m.group(0), line))
            i = m.end()
        elif (m := _NUM.match(src, i)) is not None:
            toks.append(Tok("lit", m.group(0), line))
            i = m.end()
        else:
            toks.append(Tok("punct", c, line))
            i += 1
    return toks


# --- contexts ----------------------------------------------------------------------------------

_OPEN = {"(": ")", "[": "]", "{": "}"}
_CLOSE = set(_OPEN.values())
_ITEM_WORDS = {"fn", "mod", "impl", "struct", "enum", "trait", "union", "macro_rules", "use", "static", "const", "type", "extern"}


def _matching(toks: list[Tok], i: int) -> int:
    """The index of the bracket closing the one at i."""
    depth = 0
    for j in range(i, len(toks)):
        t = toks[j]
        if t.kind == "punct" and t.text in _OPEN:
            depth += 1
        elif t.kind == "punct" and t.text in _CLOSE:
            depth -= 1
            if depth == 0:
                return j
    return len(toks) - 1


def _kind_of(predicate: str) -> str:
    """Which build a cfg predicate that names `test` is for; its text without spaces."""
    return NOT_TEST if "not(test)" in predicate or "not(any(test," in predicate else TEST


def _cfg_kind(attr: list[Tok]) -> str | None:
    """TEST or NOT_TEST when the attribute (the tokens inside `#[...]`) gates on the test build."""
    if not attr or attr[0].kind != "id" or attr[0].text not in ("cfg", "cfg_attr"):
        return None
    words = [t.text for t in attr if t.kind == "id"]
    if "test" not in words:
        return None
    if attr[0].text == "cfg_attr":
        return "attr"
    return _kind_of("".join(t.text for t in attr))


def _item_end(toks: list[Tok], i: int) -> int:
    """The last token of the item, statement, field or arm starting at i (after its attributes).

    - an item (`fn`, `struct`, `impl`, `mod`, ...) ends at its `;` or at the `}` that closes its body (`const`, `static`,
      `use` and `type` go on to their `;`; `const fn` is a function);
    - a `let` ends at its `;` only (a closure's `|a, b|`, a type's `<K, V>` and a block in its value stay inside);
    - a field, an arm or another statement ends at a `,` or `;` outside brackets, or at the `}` that closes a block of it
      unless `else`, `.` or `?` goes on from there;
    - each ends before a bracket that closes the enclosing one (a last field without its comma).
    """
    j = i
    while j < len(toks) and toks[j].kind == "id" and toks[j].text in ("pub", "unsafe", "async", "default", "extern"):
        j += 1
        if j < len(toks) and toks[j].text == "(":
            j = _matching(toks, j) + 1
    word = toks[j].text if j < len(toks) and toks[j].kind == "id" else ""
    if word == "const" and j + 1 < len(toks) and toks[j + 1].text in ("fn", "unsafe", "async", "extern"):
        word = "fn"
    is_item = word in _ITEM_WORDS
    is_let = word == "let"
    depth = 0
    for k in range(i, len(toks)):
        t = toks[k]
        if t.kind != "punct":
            continue
        if t.text in _OPEN:
            depth += 1
        elif t.text in _CLOSE:
            depth -= 1
            if depth < 0:
                return k - 1
            if depth == 0 and t.text == "}" and not is_let:
                nxt = toks[k + 1] if k + 1 < len(toks) else None
                if is_item:
                    # `struct S { .. }` ends here; `const X: T = T { .. };` goes on to its `;`.
                    if nxt is not None and nxt.text == ";":
                        return k + 1
                    if word not in ("const", "static", "use", "type"):
                        return k
                elif nxt is None:
                    return k
                elif nxt.text in (";", ","):
                    return k + 1
                elif nxt.text not in ("else", ".", "?"):
                    return k
        elif depth == 0 and (t.text == ";" or (t.text == "," and not is_item and not is_let)):
            return k
    return len(toks) - 1


@dataclass
class FileScan:
    contexts: list[str]  # per line
    test_mods: set[str] = field(default_factory=set)  # `mod name;` lines that are test-only
    prod_mods: set[str] = field(default_factory=set)
    whole_file_test: bool = False


def scan(src: str, base: str = PROD) -> FileScan:
    lines = src.split("\n")
    ctx = [base] * len(lines)
    toks = lex(src)
    out = FileScan(ctx)
    # `#![cfg(test)]` at the file's top: all of it is test code.
    at = 0
    while base == PROD and at + 3 < len(toks) and [t.text for t in toks[at : at + 3]] == ["#", "!", "["]:
        end = _matching(toks, at + 2)
        if _cfg_kind(toks[at + 3 : end]) == TEST:
            out.whole_file_test = True
            for n in range(len(ctx)):
                ctx[n] = TEST_MOD
            break
        at = end + 1

    def mark(a: int, b: int, kind: str) -> None:
        for n in range(a, b + 1):
            if ctx[n] == TEST_MOD:
                continue
            if kind == TEST_MOD or ctx[n] == PROD:
                ctx[n] = kind

    i = 0
    while i < len(toks):
        t = toks[i]
        if t.text == "#" and i + 1 < len(toks) and toks[i + 1].text in ("[", "!"):
            open_at = i + 1 if toks[i + 1].text == "[" else i + 2
            if open_at >= len(toks) or toks[open_at].text != "[":
                i += 1
                continue
            close = _matching(toks, open_at)
            kind = _cfg_kind(toks[open_at + 1 : close])
            if kind == "attr":
                mark(t.line, toks[close].line, TEST)
            elif kind is not None and toks[i + 1].text == "[":
                # Further attributes of the same item.
                j = close + 1
                while j + 1 < len(toks) and toks[j].text == "#" and toks[j + 1].text == "[":
                    j = _matching(toks, j + 1) + 1
                end = _item_end(toks, j)
                # A module (inline or `mod name;`) gated on the test build is test code.
                k = j
                while k < len(toks) and toks[k].kind == "id" and toks[k].text == "pub":
                    k += 1
                    if k < len(toks) and toks[k].text == "(":
                        k = _matching(toks, k) + 1
                is_mod = k + 1 < len(toks) and toks[k].text == "mod" and toks[k + 1].kind == "id"
                if is_mod and kind == TEST:
                    # The attribute's own lines count as gated (adding or dropping it moves a whole file in or out of
                    # the server); the module's lines after them are test code.
                    mark(t.line, toks[close].line, TEST)
                    if toks[end].line > toks[close].line:
                        mark(toks[close].line + 1, toks[end].line, TEST_MOD)
                    if k + 2 < len(toks) and toks[k + 2].text == ";":
                        out.test_mods.add(toks[k + 1].text)
                else:
                    mark(t.line, toks[end].line, kind)
                i = close + 1
                continue
            i = close + 1
            continue
        if t.text == "cfg" and i + 3 < len(toks) and toks[i + 1].text == "!" and toks[i + 2].text == "(":
            close = _matching(toks, i + 2)
            inner = "".join(x.text for x in toks[i + 3 : close])
            if "test" in [x.text for x in toks[i + 3 : close] if x.kind == "id"]:
                kind = _kind_of(inner)
                mark(t.line, t.line, kind)
                # `if cfg!(test) { .. } else { .. }`: the first block is the cfg's build only, the `else` block the other's.
                if i > 0 and toks[i - 1].text == "if" and close + 1 < len(toks) and toks[close + 1].text == "{":
                    body_end = _matching(toks, close + 1)
                    mark(toks[close + 1].line, toks[body_end].line, kind)
                    if body_end + 2 < len(toks) and toks[body_end + 1].text == "else" and toks[body_end + 2].text == "{":
                        other = TEST if kind == NOT_TEST else NOT_TEST
                        else_end = _matching(toks, body_end + 2)
                        mark(toks[body_end + 2].line, toks[else_end].line, other)
            i = close + 1
            continue
        if t.text == "bench" and i + 2 < len(toks) and toks[i + 1].text == "!" and toks[i + 2].text == "(":
            close = _matching(toks, i + 2)
            mark(t.line, toks[close].line, TEST)
            i = close + 1
            continue
        if t.text == "mod" and i + 2 < len(toks) and toks[i + 1].kind == "id" and toks[i + 2].text == ";":
            if ctx[t.line] == PROD:
                out.prod_mods.add(toks[i + 1].text)
        i += 1
    return out


def norm(line: str) -> str | None:
    s = line.strip()
    if not s or s.startswith("//"):
        return None
    return s


def is_short(text: str) -> bool:
    return len(text) < SHORT or not re.search(r"[A-Za-z0-9]", text)


# --- files and module parents ------------------------------------------------------------------


class Tree:
    """Rust files of one side of the diff (a commit, or the working tree)."""

    def __init__(self, rev: str, root: str):
        self.rev, self.root = rev, root
        self._scans: dict[str, FileScan | None] = {}
        self._file_ctx: dict[str, str] = {}

    def read(self, path: str) -> str | None:
        if self.rev == "WORKTREE":
            try:
                with open(f"{self.root}/{path}", encoding="utf-8") as f:
                    return f.read()
            except (FileNotFoundError, NotADirectoryError):
                return None
        r = subprocess.run(["git", "-C", self.root, "show", f"{self.rev}:{path}"], capture_output=True)
        return r.stdout.decode("utf-8", "replace") if r.returncode == 0 else None

    def file_context(self, path: str) -> str:
        """TEST_MOD when the file is test code by its place or its `mod` line, else PROD."""
        if path in self._file_ctx:
            return self._file_ctx[path]
        self._file_ctx[path] = PROD  # cycle guard
        parts = path.split("/")
        name = parts[-1]
        result = PROD
        if "tests" in parts[:-1] or name == "tests.rs":
            result = TEST_MOD
        elif name not in ("lib.rs", "main.rs"):
            if name == "mod.rs":
                mod_name, parent_dir = parts[-2], "/".join(parts[:-2])
            else:
                mod_name, parent_dir = name[: -len(".rs")], "/".join(parts[:-1])
            for parent in (f"{parent_dir}.rs", f"{parent_dir}/mod.rs", f"{parent_dir}/lib.rs", f"{parent_dir}/main.rs"):
                src = self.read(parent)
                if src is None:
                    continue
                if self.file_context(parent) == TEST_MOD:
                    result = TEST_MOD
                    break
                s = self.scan(parent)
                if s is not None and mod_name in s.test_mods and mod_name not in s.prod_mods:
                    result = TEST_MOD
                break
        self._file_ctx[path] = result
        return result

    def scan(self, path: str) -> FileScan | None:
        if path not in self._scans:
            src = self.read(path)
            self._scans[path] = None if src is None else scan(src, PROD)
        return self._scans[path]

    def lines(self, path: str) -> list[tuple[str, str, int]]:
        """(text, context, line number) of each counted line of the file."""
        src = self.read(path)
        if src is None:
            return []
        s = self.scan(path)
        assert s is not None
        whole = self.file_context(path)
        out = []
        for n, line in enumerate(src.split("\n")):
            text = norm(line)
            if text is None:
                continue
            out.append((text, TEST_MOD if whole == TEST_MOD else s.contexts[n], n + 1))
        return out


# --- the rule ----------------------------------------------------------------------------------


@dataclass
class Breach:
    text: str
    before: dict[str, int]
    after: dict[str, int]
    where: list[str]
    why: str


def compare(before: list[tuple[str, str, str]], after: list[tuple[str, str, str]]) -> list[Breach]:
    """before/after: (text, context, place) of every counted line of the changed files on each side."""
    count: dict[str, list[collections.Counter]] = collections.defaultdict(lambda: [collections.Counter(), collections.Counter()])
    places: dict[str, list[str]] = collections.defaultdict(list)
    for side, rows in ((0, before), (1, after)):
        for text, ctx, place in rows:
            count[text][side][ctx] += 1
            if ctx != PROD:
                places[text].append(("-" if side == 0 else "+") + f"{place} [{ctx}]")
    breaches = []
    for text, (b, a) in count.items():
        d = {k: a[k] - b[k] for k in (PROD, TEST, NOT_TEST, TEST_MOD)}
        why = None
        if d[TEST] or d[NOT_TEST]:
            why = "a line gated on the test build changed (cfg(test) %+d, cfg(not(test)) %+d)" % (d[TEST], d[NOT_TEST])
        elif not is_short(text) and ((d[PROD] < 0 < d[TEST_MOD]) or (d[TEST_MOD] < 0 < d[PROD])):
            why = "a line moved between production code and test code (production %+d, test module %+d)" % (d[PROD], d[TEST_MOD])
        if why:
            breaches.append(Breach(text, dict(b), dict(a), places[text][:6], why))
    breaches.sort(key=lambda x: x.text)
    return breaches


def git(root: str, *args: str) -> str:
    r = subprocess.run(["git", "-C", root, *args], capture_output=True, text=True)
    if r.returncode != 0:
        raise SystemExit(f"cfg_boundary: git {' '.join(args)}: {r.stderr.strip()}")
    return r.stdout


def changed_files(root: str, base: str, head: str, paths: list[str]) -> list[tuple[str | None, str | None]]:
    """(path before, path after) of each changed .rs file under paths (renames paired)."""
    args = ["diff", "--name-status", "-M", base] + ([] if head == "WORKTREE" else [head]) + ["--", *paths]
    pairs = []
    for row in git(root, *args).splitlines():
        cols = row.split("\t")
        status = cols[0]
        if status.startswith("R") or status.startswith("C"):
            old, new = cols[1], cols[2]
        elif status == "A":
            old, new = None, cols[1]
        elif status == "D":
            old, new = cols[1], None
        else:
            old = new = cols[1]
        if (old or "").endswith(".rs") or (new or "").endswith(".rs"):
            pairs.append((old if status != "A" else None, new if status != "D" else None))
    if head == "WORKTREE":
        # New files not yet added are part of the working tree's side too.
        for path in git(root, "ls-files", "--others", "--exclude-standard", "--", *paths).splitlines():
            if path.endswith(".rs"):
                pairs.append((None, path))
    return pairs


def check(root: str, base: str, head: str, paths: list[str]) -> tuple[int, list[Breach]]:
    pairs = changed_files(root, base, head, paths)
    tb, ta = Tree(base, root), Tree(head, root)
    before, after = [], []
    for old, new in pairs:
        if old is not None and old.endswith(".rs"):
            before += [(t, c, f"{old}:{n}") for t, c, n in tb.lines(old)]
        if new is not None and new.endswith(".rs"):
            after += [(t, c, f"{new}:{n}") for t, c, n in ta.lines(new)]
    return len(pairs), compare(before, after)


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--base")
    ap.add_argument("--head", default="HEAD")
    ap.add_argument("--path", action="append")
    ap.add_argument("--root", default=".")
    ap.add_argument("--allow-gated", action="store_true")
    a = ap.parse_args(argv)
    root = git(a.root, "rev-parse", "--show-toplevel").strip()
    # The diff is from the merge-base, so commits that landed on the base branch since are not counted reversed.
    head_rev = "HEAD" if a.head == "WORKTREE" else a.head
    if not a.base:
        # A refactor PR goes into the refactor branch: the newest origin/refactor/bots-<date>, else origin/main.
        refs = git(root, "for-each-ref", "--sort=-refname", "--format=%(refname:short)", "refs/remotes/origin/refactor/bots-*").split()
        a.base = refs[0] if refs else "origin/main"
    base = git(root, "merge-base", head_rev, a.base).strip()
    paths = a.path or [DEFAULT_PATH]
    files, breaches = check(root, base, a.head, paths)
    for b in breaches:
        print(f"BREACH {b.why}: {b.text!r}")
        print(f"   before {b.before}  after {b.after}")
        for w in b.where:
            print(f"   {w}")
    verdict = "OK" if not breaches else ("ALLOWED" if a.allow_gated else "REFUSED")
    print(f"cfg-boundary {verdict}: {files} changed Rust files, {len(breaches)} breaches ({base[:10]}..{a.head[:10]})")
    return 0 if not breaches or a.allow_gated else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
