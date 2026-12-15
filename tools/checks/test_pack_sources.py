#!/usr/bin/env python3
"""pack_sources.py against a throwaway resource-porter: a commit on the pipeline's branch passes,
one off it, a missing row, a short sha and a repeated row fail, a pending row passes; a pack that
draws files from an earlier one passes only with that version listed before it and required."""
import json
import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pack_sources  # noqa: E402


def git(repo, *args):
    return subprocess.run(['git', '-C', repo, *args], check=True, capture_output=True, text=True).stdout.strip()


class PackSources(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        t = self.tmp.name
        # "origin": the porter's remote with port/069d and a side branch.
        self.origin = os.path.join(t, 'origin')
        os.mkdir(self.origin)
        git(self.origin, 'init', '-q', '-b', 'port/069d')
        for k in ('user.name', 'user.email'):
            git(self.origin, 'config', k, 'test@example.invalid')
        git(self.origin, 'commit', '-q', '--allow-empty', '-m', 'base')
        self.on = git(self.origin, 'rev-parse', 'HEAD')
        git(self.origin, 'checkout', '-q', '-b', 'port/side')
        git(self.origin, 'commit', '-q', '--allow-empty', '-m', 'side')
        self.off = git(self.origin, 'rev-parse', 'HEAD')
        git(self.origin, 'checkout', '-q', 'port/069d')
        git(self.origin, 'commit', '-q', '--allow-empty', '-m', 'tip')
        self.porter = os.path.join(t, 'porter')
        subprocess.run(['git', 'clone', '-q', '--no-checkout', self.origin, self.porter], check=True)
        git(self.porter, 'fetch', '-q', 'origin', '+refs/heads/port/side:refs/remotes/origin/port/side')

    def tearDown(self):
        self.tmp.cleanup()

    def sources(self, text):
        path = os.path.join(self.tmp.name, 'pack-sources.tsv')
        with open(path, 'w') as f:
            f.write(text)
        return pack_sources.read_sources(path)

    def run_check(self, packs, text, fetch=True):
        pipelines, built, pending, errors = self.sources(text)
        lines, ok = pack_sources.check(packs, pipelines, built, pending, self.porter, fetch=fetch)
        return lines, ok and not errors, errors

    def test_on_the_branch_passes_and_others_are_not_checked(self):
        lines, ok, _ = self.run_check(['a@1', 'other@3'], f'pipeline\ta\tport/069d\nbuilt\ta@1\t{self.on}\tx\n')
        self.assertTrue(ok, lines)
        self.assertEqual(len(lines), 1)
        self.assertTrue(lines[0].startswith('ok'), lines)

    def test_off_the_branch_fails(self):
        lines, ok, _ = self.run_check(['a@1'], f'pipeline\ta\tport/069d\nbuilt\ta@1\t{self.off}\tx\n')
        self.assertFalse(ok)
        self.assertIn('not on port/069d', lines[0])

    def test_no_row_fails_and_pending_passes(self):
        text = 'pipeline\ta\tport/069d\npending\ta@1\t-\tlisted before\n'
        lines, ok, _ = self.run_check(['a@1', 'a@2'], text)
        self.assertFalse(ok)
        self.assertTrue(lines[0].startswith('pending'), lines)
        self.assertTrue(lines[1].startswith('FAIL') and 'a@2' in lines[1], lines)
        lines, ok, _ = self.run_check(['a@1'], text)
        self.assertTrue(ok, lines)

    def test_unfetched_branch_is_fetched(self):
        git(self.porter, 'update-ref', '-d', 'refs/remotes/origin/port/069d')
        lines, ok, _ = self.run_check(['a@1'], f'pipeline\ta\tport/069d\nbuilt\ta@1\t{self.on}\tx\n', fetch=False)
        self.assertFalse(ok)
        lines, ok, _ = self.run_check(['a@1'], f'pipeline\ta\tport/069d\nbuilt\ta@1\t{self.on}\tx\n')
        self.assertTrue(ok, lines)

    def test_malformed_rows_are_errors(self):
        _, _, _, errors = self.sources(f'pipeline\ta\tport/069d\nbuilt\ta@1\t{self.on[:10]}\nbuilt\ta@1\t{self.on}\n'
                                       'pending\ta@2\tabc\nwhat\ta@3\t-\n')
        self.assertEqual(len(errors), 4, errors)

    def test_content_packs_reads_pack_rows(self):
        path = os.path.join(self.tmp.name, 'content.tsv')
        with open(path, 'w') as f:
            f.write('# header\nbase\tresources.db.patch_1\tsha\tx\npack\ta@1\tsha\tx\nedit\tb.json\t-\tx\n')
        self.assertEqual(pack_sources.content_packs(path), ['a@1'])

    def shares_check(self, packs, text, requires):
        """check_shares over pack folders <id>-<v> whose pack.json requires `requires[name]`."""
        packs_dir = os.path.join(self.tmp.name, 'packs')
        for name in packs:
            folder = os.path.join(packs_dir, name.replace('@', '-'))
            os.makedirs(folder, exist_ok=True)
            spec = {'id': name.split('@')[0]}
            if requires.get(name):
                spec['requires'] = requires[name]
            with open(os.path.join(folder, 'pack.json'), 'w') as f:
                json.dump(spec, f)
        path = os.path.join(self.tmp.name, 'pack-sources.tsv')
        with open(path, 'w') as f:
            f.write(text)
        pipelines = pack_sources.read_sources(path)[0]
        shares, errors = pack_sources.read_shares(path)
        lines, ok = pack_sources.check_shares(packs, pipelines, shares, packs_dir)
        return lines, ok and not errors, errors

    PIPES = 'pipeline\tr\tport/069d\npipeline\tv\tport/069d\n'

    def test_shares_the_listed_earlier_version_passes(self):
        lines, ok, _ = self.shares_check(['r@2', 'v@3'], self.PIPES + 'shares\tv@3\tr@2\t5 textures\n', {'v@3': ['r']})
        self.assertTrue(ok, lines)
        self.assertEqual([line.split()[0] for line in lines], ['shares'])

    def test_a_rebuilt_earlier_pack_fails_the_later_one(self):
        lines, ok, _ = self.shares_check(['r@3', 'v@3'], self.PIPES + 'shares\tv@3\tr@2\n', {'v@3': ['r']})
        self.assertFalse(ok)
        self.assertIn('rebuild v', lines[0])

    def test_an_earlier_pack_listed_after_fails(self):
        lines, ok, _ = self.shares_check(['v@3', 'r@2'], self.PIPES + 'shares\tv@3\tr@2\n', {'v@3': ['r']})
        self.assertFalse(ok)
        self.assertIn('after it', lines[0])

    def test_requires_and_shares_rows_agree(self):
        lines, ok, _ = self.shares_check(['r@2', 'v@3'], self.PIPES + 'shares\tv@3\tr@2\n', {})
        self.assertFalse(ok)
        self.assertTrue(any('does not require' in line for line in lines), lines)
        lines, ok, _ = self.shares_check(['r@2', 'v@3'], self.PIPES, {'v@3': ['r', 'other']})
        self.assertFalse(ok)
        self.assertEqual(sum('no shares row' in line for line in lines), 1, lines)

    def test_a_missing_pack_folder_fails(self):
        lines, ok = pack_sources.check_shares(['r@2'], {'r': 'port/069d'}, {}, self.tmp.name)
        self.assertFalse(ok)
        self.assertIn('no pack folder', lines[0])

    def test_malformed_shares_rows_are_errors(self):
        _, ok, errors = self.shares_check([], self.PIPES + 'shares\tv@3\tr\nshares\tv@3\tr@2\nshares\tv@3\tr@2\n', {})
        self.assertEqual(len(errors), 2, errors)


if __name__ == '__main__':
    unittest.main()
