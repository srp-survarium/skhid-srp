#!/usr/bin/env python3
"""The bots' big files and the functions that were split into stages do not grow back.

Two rules, on the branch against its merge-base with main (no numbers are checked in, so no PR has a list to update):
  - a file under `bots/` has at most FILE_LIMIT production lines, or at most what it had at the merge-base, plus
    FILE_SLACK for a small fix;
  - a function of SPLIT is at most FN_SLACK lines longer than at the merge-base: room for a call or a stage's line,
    not for the work itself, which goes into a stage (or a new one).
A line counts when it is not blank and not a comment. Production lines are those `cfg_boundary.py` calls P: no test
module, no `#[cfg(test)]` line.

  ratchet.py [--base REV] [--head REV]
    --base   default: $CHECK_BASE (tools/check sets it: on an integration branch run `tools/check --base origin/<branch>
             bot-ratchet`, so that a PR answers for its own lines only), else origin/main; the merge-base with it counts
    --head   default: WORKTREE, the working tree
Exit 0 when the rules hold, 1 when they do not, 2 on a usage or git error.
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cfg_boundary as cb  # noqa: E402

BOTS = "srp-026g/servers/match-server/src/v026g/bots"
FILE_LIMIT, FILE_SLACK, FN_SLACK = 3_000, 20, 10
# (file under bots/, function): each is a list of stages now.
SPLIT = [
    ("commander.rs", "commander"),
    ("drive.rs", "drive_tick_inner"),
    ("mod.rs", "drift_report"),
    ("mod.rs", "fixed"),
    ("tests/bench.rs", "real_bot_cost"),
    ("think.rs", "ticks"),
]


def git(root: str, *args: str) -> str:
    r = subprocess.run(["git", "-C", root, *args], capture_output=True)
    if r.returncode:
        print(f"ratchet: git {' '.join(args)}: {r.stderr.decode('utf-8', 'replace').strip()}", file=sys.stderr)
        raise SystemExit(2)
    return r.stdout.decode("utf-8", "replace")


def production_lines(tree: cb.Tree, path: str) -> int:
    return sum(ctx == cb.PROD for _, ctx, _ in tree.lines(path))


def fn_lines(src: str, name: str) -> int | None:
    """The counted lines of `fn name` in `src`, from its `fn` to the brace that closes its body; none without one."""
    toks = cb.lex(src)
    for i, t in enumerate(toks[:-1]):
        if t.kind != "id" or t.text != "fn" or toks[i + 1].text != name:
            continue
        j = i + 2
        while j < len(toks) and toks[j].text not in ("{", ";"):
            j = cb._matching(toks, j) + 1 if toks[j].text in ("(", "[") else j + 1
        if j >= len(toks) or toks[j].text == ";":
            continue
        end = toks[cb._matching(toks, j)].line
        return sum(cb.norm(line) is not None for line in src.split("\n")[t.line : end + 1])
    return None


def rust_files(root: str, rev: str, bots: str) -> list[str]:
    if rev == "WORKTREE":
        out = git(root, "ls-files", "--cached", "--others", "--exclude-standard", "--", bots)
    else:
        out = git(root, "ls-tree", "-r", "--name-only", rev, "--", bots)
    return sorted({p for p in out.split("\n") if p.endswith(".rs")})


def moved_from(root: str, base: str, head: str, bots: str) -> dict[str, str]:
    """new path -> old path of each file under `bots` that git calls a rename (a moved file is held to its old size)."""
    revs = [base] if head == "WORKTREE" else [base, head]
    out = git(root, "diff", "-M", "-l0", "--diff-filter=R", "--name-status", "-z", *revs, "--", bots).split("\0")
    return {out[i + 2]: out[i + 1] for i in range(0, len(out) - 2, 3)}


def check(root: str, base: str, head: str, bots: str = BOTS, split: list[tuple[str, str]] | None = None) -> tuple[list[str], list[str]]:
    """(what is refused, what is only said)."""
    before, after = cb.Tree(base, root), cb.Tree(head, root)
    refused, said = [], []
    old = moved_from(root, base, head, bots)
    for path in rust_files(root, head, bots):
        src = after.read(path)
        # The raw count bounds the production count: most files stop here, unread on the base side.
        if src is None or src.count("\n") <= FILE_LIMIT or after.file_context(path) == cb.TEST_MOD:
            continue
        now = production_lines(after, path)
        if now <= FILE_LIMIT + FILE_SLACK:
            continue
        was = production_lines(before, old.get(path, path))
        most = max(was, FILE_LIMIT) + FILE_SLACK
        line = f"{path}: {now} production lines, {was} at the merge-base (at most {most})"
        if now > most:
            refused.append(f"{line}: put the new code into a file of its own (a stage, a feature's module)")
        else:
            said.append(line)
    for rel, name in SPLIT if split is None else split:
        path = f"{bots}/{rel}"
        was = fn_lines(before.read(path) or "", name)
        now = fn_lines(after.read(path) or "", name)
        if now is None:
            refused.append(f"{path}: no `fn {name}`: it moved or was renamed; change its line in ratchet.py's SPLIT")
        elif was is None:
            said.append(f"{path}: `{name}` is new here: {now} lines")
        elif now > was + FN_SLACK:
            refused.append(f"{path}: `{name}` has {now} lines, {was} at the merge-base (at most {was + FN_SLACK}): it is a list of stages; put the new code into a stage")
        else:
            said.append(f"{path}: `{name}` {was} -> {now} lines")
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
