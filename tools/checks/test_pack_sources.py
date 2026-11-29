#!/usr/bin/env python3
"""pack_sources.py against a throwaway resource-porter: a commit on the pipeline's branch passes,
one off it, a missing row, a short sha and a repeated row fail, a pending row passes."""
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


if __name__ == '__main__':
    unittest.main()
