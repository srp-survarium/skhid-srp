#!/usr/bin/env python3
"""The bots' big files and functions do not grow, and the functions that were split into stages stay lists.

The branch's changed files against its merge-base with main; no sizes are checked in, so no PR has a list to update:
  - a file under `bots/` has at most FILE_LIMIT production lines; one over it has no more than at the merge-base;
  - a production function has at most FN_LIMIT lines of code; one over it has no more production lines than at the
    merge-base, so a bench hook in it is free;
  - a function of SPLIT is a list of stages now, with a limit of its own.
A line counts when it is not blank and not a comment. Production lines are those `cfg_boundary.py` calls P or N: no test
module, no `#[cfg(test)]` line. A function's lines of code are those and its gated ones. Test code is not held, save
the bench's own line in SPLIT. A moved or renamed function or file is held to its old size: a file by git's rename,
a function by its lines, when most of them were one function that is gone or smaller now; the parts of a split one
share its size, and what still stands under its old name has its part of it first.

What to do when a fix makes one grow:
  1. take the new work out: a function of its own in a smaller file, a stage, a feature's module (`bots/ARCHITECTURE.md`,
     "The ratchet"), or take as much out of the big one as goes in;
  2. or, when that would make the change worse (a fix of three lines in the middle of a search), say so in a commit
     message of the branch, one line an exception:
         Ratchet-exception: plays/collect.rs step +3: the take is asked again once the door is open
     the path under `bots/`, the function (none: the file alone), the lines, the reason. A function's line counts for its
     file too, and the lines of several commits add up. This check prints each one it goes by. After the merge the new
     size is the size at the merge-base: there is nothing to take back.

  ratchet.py [--base REV] [--head REV]
    --base   default: $CHECK_BASE (tools/check sets it: on an integration branch run `tools/check --base origin/<branch>
             bot-ratchet`, so that a PR answers for its own lines only), else origin/main; the merge-base with it counts
    --head   default: WORKTREE, the working tree (the exceptions are read from the commits up to HEAD)
Exit 0 when the rules hold, 1 when they do not, 2 on a usage or git error.
"""

from __future__ import annotations

import argparse
import collections
import os
import re
import subprocess
import sys
from dataclasses import dataclass

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cfg_boundary as cb  # noqa: E402

BOTS = "srp-026g/servers/match-server/src/v026g/bots"
FILE_LIMIT, FN_LIMIT = 3_000, 300
# (file under bots/, function, its most lines of code): each is a list of stages, or runs one. A stage more is a line in
# the list; the work itself goes into the stage.
SPLIT = [
    ("commander.rs", "commander", 70),
    ("drive.rs", "drive_tick_inner", 30),
    ("mod.rs", "drift_report", 20),
    ("mod.rs", "fixed", 20),
    ("tests/bench.rs", "real_bot_cost", 30),
    ("think.rs", "ticks", 75),
]
# A function over its limit that has no namesake at the merge-base came from the one most of its lines were in.
MOVED_SHARE = 0.5
# What may stay of a moved function under its old name for nothing: a signature and a call of the new one.
SHELL = 10
SERVER = (cb.PROD, cb.NOT_TEST)  # the contexts of `cfg_boundary.py` that are compiled into the server
TRAILER = "Ratchet-exception:"
_EXCEPTION = re.compile(r"(\S+\.rs)(?: (\w+))? \+(\d+): *(\S.*)")


def git(root: str, *args: str) -> str:
    r = subprocess.run(["git", "-C", root, *args], capture_output=True)
    if r.returncode:
        print(f"ratchet: git {' '.join(args)}: {r.stderr.decode('utf-8', 'replace').strip()}", file=sys.stderr)
        raise SystemExit(2)
    return r.stdout.decode("utf-8", "replace")


@dataclass
class Fn:
    path: str
    scope: str  # the `mod`, `impl` and `fn` it stands in, as written: two `new` of a file are told apart by it
    name: str
    test: bool
    code: int  # its counted lines, `fn` to the closing brace
    production: list[str]  # the ones compiled into the server

    @property
    def key(self) -> tuple[str, str, str]:
        return self.path, self.scope, self.name


def _body(toks: list[cb.Tok], i: int) -> int | None:
    """The index of the `{` that opens the body of the item at i; none where a `;` ends it first."""
    while i < len(toks) and toks[i].text not in ("{", ";"):
        i = cb._matching(toks, i) + 1 if toks[i].text in ("(", "[") else i + 1
    return i if i < len(toks) and toks[i].text == "{" else None


def functions(tree: cb.Tree, path: str) -> list[Fn]:
    """Every function of the file that has a body; one inside another counts in both."""
    src = tree.read(path)
    if src is None:
        return []
    toks = cb.lex(src)
    counted = {n - 1: (text, ctx) for text, ctx, n in tree.lines(path)}
    # Per token, the bracket that closes it: one pass, as `_matching` from each `fn` would read the file again.
    close, stack = {}, []
    for i, t in enumerate(toks):
        if t.kind == "punct" and t.text in "([{":
            stack.append(i)
        elif t.kind == "punct" and t.text in ")]}" and stack:
            close[stack.pop()] = i
    out, scopes, i = [], [], 0
    while i < len(toks):
        while scopes and i > scopes[-1][0]:
            scopes.pop()
        t = toks[i]
        if t.kind == "id" and t.text in ("fn", "impl", "mod", "trait") and i + 1 < len(toks):
            if t.text != "impl" and toks[i + 1].kind != "id":
                i += 1
                continue
            open_at = _body(toks, i + 1)
            if open_at is None:
                i += 1
                continue
            end = close.get(open_at, len(toks) - 1)
            if t.text == "fn":
                lines = [counted[n] for n in range(t.line, toks[end].line + 1) if n in counted]
                _, ctx = counted[t.line]
                production = [text for text, c in lines if c in SERVER]
                out.append(Fn(path, "/".join(s for _, s in scopes), toks[i + 1].text, ctx not in SERVER, len(lines), production))
                label = toks[i + 1].text
            else:
                label = " ".join(x.text for x in toks[i:open_at])
            scopes.append((end, label))
            i = open_at + 1
            continue
        i += 1
    return out


def production_lines(tree: cb.Tree, path: str) -> int:
    return sum(ctx in SERVER for _, ctx, _ in tree.lines(path))


def changed(root: str, base: str, head: str, bots: str) -> list[tuple[str | None, str | None]]:
    """(path before, path after) of each changed Rust file under `bots`; a file git calls a rename is one pair."""
    revs = [base] if head == "WORKTREE" else [base, head]
    out = git(root, "diff", "-M", "-l0", "--name-status", "-z", *revs, "--", bots).split("\0")
    pairs, i = [], 0
    while i + 1 < len(out):
        status = out[i][:1]
        if status in ("R", "C"):
            pairs.append((out[i + 1], out[i + 2]))
            i += 3
            continue
        pairs.append((None if status == "A" else out[i + 1], None if status == "D" else out[i + 1]))
        i += 2
    if head == "WORKTREE":
        new = git(root, "ls-files", "--others", "--exclude-standard", "-z", "--", bots).split("\0")
        pairs += [(None, path) for path in new if path]
    return [p for p in pairs if (p[1] or p[0]).endswith(".rs")]


def exceptions(root: str, base: str, head: str) -> tuple[list[tuple[str, str, int, str]], list[str]]:
    """The branch's exceptions, (file under bots/, function or "", lines, reason), and the lines that are none."""
    log = git(root, "log", "--format=%B", f"{base}..{'HEAD' if head == 'WORKTREE' else head}")
    good, bad = [], []
    for line in log.split("\n"):
        if not line.strip().startswith(TRAILER):
            continue
        m = _EXCEPTION.fullmatch(line.strip()[len(TRAILER) :].strip())
        if m:
            good.append((m[1], m[2] or "", int(m[3]), m[4]))
        else:
            bad.append(line.strip())
    return good, bad


def came_from(fn: Fn, gone: list[Fn]) -> Fn | None:
    """The function of `gone` that most of `fn`'s production lines were in."""
    lines = collections.Counter(fn.production)
    best, most = None, MOVED_SHARE * len(fn.production)
    for old in gone:
        shared = sum((lines & collections.Counter(old.production)).values())
        if shared >= most:
            best, most = old, shared
    return best


def check(
    root: str, base: str, head: str, bots: str = BOTS, split: list[tuple[str, str, int]] | None = None
) -> tuple[list[str], list[str]]:
    """(what is refused, what is only said)."""
    split = SPLIT if split is None else split
    before, after = cb.Tree(base, root), cb.Tree(head, root)
    granted, unread = exceptions(root, base, head)
    refused, said = [], [f"not read as an exception: {line!r}" for line in unread]
    pairs = changed(root, base, head, bots)
    old_path = {new: old for old, new in pairs if new is not None}
    is_split = {(f"{bots}/{rel}", name): most for rel, name, most in split}

    def judge(path: str, name: str, over: int, line: str, way_out: str) -> None:
        rel = path[len(bots) + 1 :]
        rows = [g for g in granted if g[0] == rel and (g[1] == name or not name)]
        if over <= 0:
            said.append(line)
        elif sum(g[2] for g in rows) >= over:
            said.append(f"EXCEPTION {line}, {over} over: " + "; ".join(f"+{g[2]} {g[3]}" for g in rows))
        else:
            trailer = f"{TRAILER} {rel}{' ' + name if name else ''} +{over}: <why>"
            also = "" if name else " (the line of a function in it counts too)"
            refused.append(f"{line}, {over} over: {way_out}; or a line in a commit message{also}: `{trailer}`")

    # Files.
    for path in sorted(old_path):
        if after.file_context(path) == cb.TEST_MOD or (after.read(path) or "").count("\n") <= FILE_LIMIT:
            continue
        now = production_lines(after, path)
        if now <= FILE_LIMIT:
            continue
        was = production_lines(before, old_path[path]) if old_path[path] else 0
        line = f"{path}: {now} production lines, {was} at the merge-base (limit {FILE_LIMIT})"
        judge(path, "", now - max(was, FILE_LIMIT), line, "put the new code into a file of its own (a stage, a feature's module)")

    # Functions.
    new_fns = [fn for path in sorted(old_path) for fn in functions(after, path)]
    big = [fn for fn in new_fns if not fn.test and (fn.path, fn.name) not in is_split and fn.code > FN_LIMIT]
    if big:
        sizes: dict[tuple[str, str, str], int] = {}
        for fn in new_fns:
            sizes[fn.key] = max(sizes.get(fn.key, 0), len(fn.production))
        old_fns: dict[tuple[str, str, str], Fn] = {}
        gone: list[Fn] = []
        left: dict[int, int] = {}  # of each gone one, the lines that no function has answered with yet
        for old, new in pairs:
            for fn in functions(before, old) if old else []:
                if fn.test:
                    continue
                if (key := (new or old, fn.scope, fn.name)) not in old_fns or len(old_fns[key].production) < len(fn.production):
                    old_fns[key] = fn
                if (stands := sizes.get(key, 0)) < len(fn.production):
                    gone.append(fn)
                    left[id(fn)] = len(fn.production) - max(stands - SHELL, 0)
        for fn in sorted(big, key=lambda fn: -len(fn.production)):
            here = old_fns.get(fn.key)
            was, source = (len(here.production) if here else 0), ""
            now = len(fn.production)
            if now > was and (moved := came_from(fn, gone)) is not None and left[id(moved)] > was:
                was = left[id(moved)]
                left[id(moved)] = max(was - now, 0)
                source = f" (from `{moved.name}` of {moved.path[len(bots) + 1 :]})"
            line = f"{fn.path}: `{fn.name}` has {fn.code} lines of code (limit {FN_LIMIT}), {now} of them production, {was} at the merge-base{source}"
            judge(fn.path, fn.name, min(fn.code - FN_LIMIT, now - was), line, "put the new work into a function of its own")
    for (path, name), most in is_split.items():
        if path not in old_path and not any(old == path for old, _ in pairs):
            continue
        fns = [fn for fn in new_fns if fn.path == path and fn.name == name]
        if not fns:
            refused.append(f"{path}: no `fn {name}`: it moved or was renamed; change its line in ratchet.py's SPLIT")
            continue
        now = max(fn.code for fn in fns)
        line = f"{path}: `{name}`, a list of stages, has {now} lines of code (limit {most})"
        judge(path, name, now - most, line, "put the new code into a stage")
    return refused, said


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--base")
    ap.add_argument("--head", default="WORKTREE")
    args = ap.parse_args()
    root = git(".", "rev-parse", "--show-toplevel").strip()
    tip = "HEAD" if args.head == "WORKTREE" else args.head
    base = git(root, "merge-base", tip, args.base or os.environ.get("CHECK_BASE") or "origin/main").strip()
    refused, said = check(root, base, args.head)
    for line in said:
        print(f"  {line}")
    for line in refused:
        print(f"GREW {line}")
    print(f"ratchet {'REFUSED: ' + str(len(refused)) + ' over' if refused else 'OK'} ({base[:10]}..{args.head})")
    return 1 if refused else 0


if __name__ == "__main__":
    sys.exit(main())
