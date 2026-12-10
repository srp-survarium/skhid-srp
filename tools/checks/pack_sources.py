#!/usr/bin/env python3
"""pack_sources.py: every pack row of release/content.tsv whose pack has a pipeline in
release/pack-sources.tsv records the resource-porter commit it was built from, and that commit
is on the pipeline's branch (an ancestor of origin/<branch> in resource-porter); and a pack built
drawing files from an earlier pack (a `shares` row: resource-porter's --shared-pack) is listed with
exactly the version of that pack it was built against, after it, and its pack.json requires it.

    pack_sources.py [--content release/content.tsv] [--sources release/pack-sources.tsv]
                    [--porter <resource-porter git dir>] [--no-fetch]

The porter's checkout is $SKHID_PORTER (private/release/release.env) unless --porter names one;
each pipeline branch is fetched first with an explicit refspec (--no-fetch: the refs as they are).
A row marked `pending` passes and is listed: a pack listed before its pipeline recorded commits.
The pack folders ($SKHID_PACKS_DIR of release.env, --packs) are read for their pack.json's `requires`.
"""
import argparse
import json
import os
import re
import subprocess
import sys

KINDS = ('pipeline', 'built', 'pending', 'shares')
VERSIONED = r'[a-z0-9-]+@[0-9]+'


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
        if kind == 'shares':
            continue
        if kind == 'pipeline':
            if '@' in name or name in pipelines:
                errors.append(f'{where}: a pipeline names a pack id once, without a version')
            pipelines[name] = source
            continue
        if not re.fullmatch(VERSIONED, name):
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


def read_shares(path):
    """({id@v: [the id@v of each earlier pack it was built drawing files from]}, errors): the
    `shares <id>@<v> <earlier id>@<v> [what]` rows."""
    shares, errors = {}, []
    for n, cols in read_rows(path):
        if cols[0] != 'shares':
            continue
        where = f'{path}:{n}'
        if len(cols) < 3 or not re.fullmatch(VERSIONED, cols[1]) or not re.fullmatch(VERSIONED, cols[2]):
            errors.append(f'{where}: a shares row is shares <id>@<version> <earlier id>@<version> [what]')
            continue
        if cols[2] in shares.get(cols[1], []):
            errors.append(f'{where}: {cols[1]} shares {cols[2]} twice')
        shares.setdefault(cols[1], []).append(cols[2])
    return shares, errors


def read_requires(packs_dir, name):
    """The `requires` of the pack folder <packs_dir>/<id>-<version>, or None without its pack.json."""
    pid, version = name.split('@')
    path = os.path.join(packs_dir, f'{pid}-{version}', 'pack.json')
    if not os.path.isfile(path):
        return None
    with open(path, encoding='utf-8') as f:
        return json.load(f).get('requires', [])


def check_shares(packs, pipelines, shares, packs_dir):
    """Lines to print and whether every listed pack of a pipeline shares only what is listed: a
    pack that draws files from an earlier one names that pack's files by path, so the bytes it was
    built against are those of the version it was built with, listed before it. A rebuild of the
    earlier pack (a new version) means rebuilding the later one against it."""
    out, ok = [], True
    listed = {name.split('@')[0]: (i, name) for i, name in enumerate(packs)}
    for i, name in enumerate(packs):
        pid = name.split('@')[0]
        if pid not in pipelines:
            continue
        for earlier in shares.get(name, []):
            eid = earlier.split('@')[0]
            at, now = listed.get(eid, (None, None))
            if now != earlier:
                out.append(f'FAIL     {name}: built drawing files from {earlier}, but release/content.tsv lists '
                           f'{now or f"no {eid}"}: rebuild {pid} with that pack as --shared-pack (map-port skill)')
                ok = False
            elif at > i:
                out.append(f'FAIL     {name}: draws files from {earlier}, which release/content.tsv lists after it')
                ok = False
            else:
                out.append(f'shares   {name}: draws files from {earlier}, listed before it')
        if packs_dir is None:
            continue
        requires = read_requires(packs_dir, name)
        if requires is None:
            out.append(f'FAIL     {name}: no pack folder {pid}-{name.split("@")[1]} in {packs_dir}')
            ok = False
            continue
        drawn = {e.split('@')[0] for e in shares.get(name, [])}
        for eid in sorted(drawn - set(requires)):
            out.append(f'FAIL     {name}: draws files from {eid} but its pack.json does not require it')
            ok = False
        for eid in sorted(set(r for r in requires if r in pipelines) - drawn):
            out.append(f'FAIL     {name}: requires {eid}, with no shares row naming the version it was built against')
            ok = False
    return out, ok


def packs_from_env(root):
    if os.environ.get('SKHID_PACKS_DIR'):
        return os.environ['SKHID_PACKS_DIR']
    return env_value(root, 'SKHID_PACKS_DIR')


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


def env_value(root, key):
    """<key> of the main checkout's private/release/release.env, or None."""
    common = git(root, 'rev-parse', '--path-format=absolute', '--git-common-dir').stdout.strip()
    env = os.path.join(os.path.dirname(common), 'private', 'release', 'release.env')
    if os.path.exists(env):
        with open(env, encoding='utf-8') as f:
            for line in f:
                m = re.match(r'\s*(?:export\s+)?' + key + r'=["\']?([^"\'\s#]+)', line)
                if m:
                    return m.group(1)
    return None


def porter_from_env(root):
    if os.environ.get('SKHID_PORTER'):
        return os.environ['SKHID_PORTER']
    return env_value(root, 'SKHID_PORTER')


def main():
    root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    p = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    p.add_argument('--content', default=os.path.join(root, 'release', 'content.tsv'))
    p.add_argument('--sources', default=os.path.join(root, 'release', 'pack-sources.tsv'))
    p.add_argument('--porter')
    p.add_argument('--no-fetch', action='store_true')
    p.add_argument('--packs', help='the pack folders (default: $SKHID_PACKS_DIR of release.env)')
    a = p.parse_args()
    pipelines, built, pending, errors = read_sources(a.sources)
    shares, share_errors = read_shares(a.sources)
    errors += share_errors
    for e in errors:
        print(f'FAIL     {e}')
    porter = a.porter or porter_from_env(root)
    if not porter or not os.path.isdir(porter):
        print(f'FAIL     no resource-porter checkout (SKHID_PORTER, --porter): {porter}')
        return 1
    packs = content_packs(a.content)
    lines, ok = check(packs, pipelines, built, pending, porter, fetch=not a.no_fetch)
    packs_dir = a.packs or packs_from_env(root)
    if not packs_dir or not os.path.isdir(packs_dir):
        print(f'FAIL     no pack folders (SKHID_PACKS_DIR, --packs): {packs_dir}')
        return 1
    share_lines, share_ok = check_shares(packs, pipelines, shares, packs_dir)
    lines += share_lines
    ok = ok and share_ok
    for line in lines:
        print(line)
    counts = {k: sum(line.startswith(k) for line in lines) for k in ('ok', 'pending', 'shares', 'FAIL')}
    print(f'{counts["ok"]} recorded, {counts["pending"]} pending, {counts["shares"]} shared, '
          f'{counts["FAIL"] + len(errors)} failing')
    return 0 if ok and not errors else 1


if __name__ == '__main__':
    sys.exit(main())
