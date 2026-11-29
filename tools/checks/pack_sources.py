#!/usr/bin/env python3
"""pack_sources.py: every pack row of release/content.tsv whose pack has a pipeline in
release/pack-sources.tsv records the resource-porter commit it was built from, and that commit
is on the pipeline's branch (an ancestor of origin/<branch> in resource-porter).

    pack_sources.py [--content release/content.tsv] [--sources release/pack-sources.tsv]
                    [--porter <resource-porter git dir>] [--no-fetch]

The porter's checkout is $SKHID_PORTER (private/release/release.env) unless --porter names one;
each pipeline branch is fetched first with an explicit refspec (--no-fetch: the refs as they are).
A row marked `pending` passes and is listed: a pack listed before its pipeline recorded commits.
"""
import argparse
import os
import re
import subprocess
import sys

KINDS = ('pipeline', 'built', 'pending')


def read_rows(path):
    """The tab-separated rows of a file, '#' lines and blank lines left out."""
    with open(path, encoding='utf-8') as f:
        for n, line in enumerate(f, 1):
            line = line.rstrip('\n')
            if line.strip() and not line.startswith('#'):
                yield n, line.split('\t')


def content_packs(path):
    """`<id>@<version>` of every pack row of the content manifest, in its order."""
    return [cols[1] for _, cols in read_rows(path) if cols[0] == 'pack' and len(cols) > 1]


def read_sources(path):
    """(pipelines {id: branch}, built {id@v: commit}, pending {id@v: why}); a malformed or
    repeated row is an error."""
    pipelines, built, pending, errors = {}, {}, {}, []
    for n, cols in read_rows(path):
        where = f'{path}:{n}'
        if cols[0] not in KINDS or len(cols) < 3:
            errors.append(f'{where}: a row is <kind> <name> <source> [what], kind one of {", ".join(KINDS)}')
            continue
        kind, name, source = cols[0], cols[1], cols[2]
        if kind == 'pipeline':
            if '@' in name or name in pipelines:
                errors.append(f'{where}: a pipeline names a pack id once, without a version')
            pipelines[name] = source
            continue
        if not re.fullmatch(r'[a-z0-9-]+@[0-9]+', name):
            errors.append(f'{where}: {name}: not <id>@<version>')
            continue
        if name in built or name in pending:
            errors.append(f'{where}: {name} has a row already')
        if kind == 'built':
            if not re.fullmatch(r'[0-9a-f]{40}', source):
                errors.append(f'{where}: {name}: the commit is a full 40-digit sha, not {source!r}')
            built[name] = source
        else:
            if source != '-':
                errors.append(f'{where}: {name}: a pending row has no commit (`-`)')
            pending[name] = cols[3] if len(cols) > 3 else ''
    return pipelines, built, pending, errors


def git(porter, *args):
    return subprocess.run(['git', '-C', porter, *args], capture_output=True, text=True)


def check(packs, pipelines, built, pending, porter, fetch=True):
    """Lines to print and whether every row passes."""
    out, ok = [], True
    fetched = {}
    for name in packs:
        pid = name.split('@')[0]
        branch = pipelines.get(pid)
        if branch is None:
            continue
        if name in pending:
            out.append(f'pending  {name}: no commit recorded ({pending[name] or "listed before its pipeline"})')
            continue
        commit = built.get(name)
        if commit is None:
            out.append(f'FAIL     {name}: no row in release/pack-sources.tsv: record the resource-porter commit '
                       f'it was built from (a commit of {branch})')
            ok = False
            continue
        ref = f'refs/remotes/origin/{branch}'
        if branch not in fetched:
            note = ''
            if fetch:
                run = git(porter, 'fetch', '--quiet', 'origin', f'+refs/heads/{branch}:{ref}')
                if run.returncode != 0:
                    note = f' (fetch failed, the local ref: {run.stderr.strip().splitlines()[-1:] or ""})'
            tip = git(porter, 'rev-parse', '--verify', '--quiet', ref).stdout.strip()
            fetched[branch] = (tip, note)
        tip, note = fetched[branch]
        if not tip:
            out.append(f'FAIL     {name}: resource-porter has no {ref}{note}')
            ok = False
            continue
        if git(porter, 'cat-file', '-e', f'{commit}^{{commit}}').returncode != 0:
            out.append(f'FAIL     {name}: {commit[:10]} is not a commit of resource-porter ({porter})')
            ok = False
            continue
        if git(porter, 'merge-base', '--is-ancestor', commit, ref).returncode != 0:
            out.append(f'FAIL     {name}: {commit[:10]} is not on {branch} ({tip[:10]}){note}: '
                       f'build {pid} only from {branch}, or merge what it was built from into it')
            ok = False
            continue
        out.append(f'ok       {name}: {commit[:10]} on {branch} ({tip[:10]}){note}')
    return out, ok


def porter_from_env(root):
    if os.environ.get('SKHID_PORTER'):
        return os.environ['SKHID_PORTER']
    common = git(root, 'rev-parse', '--path-format=absolute', '--git-common-dir').stdout.strip()
    env = os.path.join(os.path.dirname(common), 'private', 'release', 'release.env')
    if os.path.exists(env):
        with open(env, encoding='utf-8') as f:
            for line in f:
                m = re.match(r'\s*(?:export\s+)?SKHID_PORTER=["\']?([^"\'\s#]+)', line)
                if m:
                    return m.group(1)
    return None


def main():
    root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    p = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    p.add_argument('--content', default=os.path.join(root, 'release', 'content.tsv'))
    p.add_argument('--sources', default=os.path.join(root, 'release', 'pack-sources.tsv'))
    p.add_argument('--porter')
    p.add_argument('--no-fetch', action='store_true')
    a = p.parse_args()
    pipelines, built, pending, errors = read_sources(a.sources)
    for e in errors:
        print(f'FAIL     {e}')
    porter = a.porter or porter_from_env(root)
    if not porter or not os.path.isdir(porter):
        print(f'FAIL     no resource-porter checkout (SKHID_PORTER, --porter): {porter}')
        return 1
    lines, ok = check(content_packs(a.content), pipelines, built, pending, porter, fetch=not a.no_fetch)
    for line in lines:
        print(line)
    counts = {k: sum(line.startswith(k) for line in lines) for k in ('ok', 'pending', 'FAIL')}
    print(f'{counts["ok"]} recorded, {counts["pending"]} pending, {counts["FAIL"] + len(errors)} failing')
    return 0 if ok and not errors else 1


if __name__ == '__main__':
    sys.exit(main())
