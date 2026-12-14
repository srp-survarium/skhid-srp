"""Unit tests of ratchet.py (`tools/check bot-refactor`)."""

import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ratchet  # noqa: E402

SPLIT = [("drive.rs", "tick")]


def body(lines, gated=0):
    """A file with a 3-line `tick` and `lines` more production lines, `gated` test-only ones and a comment."""
    out = ["// a comment", "", "fn tick() {", "    run();", "}"]
    out += [f"const C{i}: u32 = {i};" for i in range(lines - 3)]
    if gated:
        out += ["#[cfg(test)]", "mod tests {", *[f"    const T{i}: u32 = {i};" for i in range(gated)], "}"]
    return "\n".join(out) + "\n"


class Ratchet(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.root = self._tmp.name
        self.git("init", "-q")

    def git(self, *args):
        subprocess.run(["git", "-C", self.root, "-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.autocrlf=false", *args], check=True, capture_output=True)

    def put(self, **files):
        os.makedirs(f"{self.root}/bots", exist_ok=True)
        for name, text in files.items():
            with open(f"{self.root}/bots/{name}.rs", "w", encoding="utf-8", newline="\n") as f:
                f.write(text)

    def commit(self, **files):
        self.put(**files)
        self.git("add", "-A")
        self.git("commit", "-qm", "x")

    def refused(self):
        return ratchet.check(self.root, "HEAD", "WORKTREE", "bots", SPLIT)[0]

    def test_a_big_file_may_take_a_small_fix_and_no_more(self):
        self.commit(drive=body(4_000))
        self.put(drive=body(4_000 + ratchet.FILE_SLACK))
        self.assertEqual(self.refused(), [])
        self.put(drive=body(4_001 + ratchet.FILE_SLACK))
        self.assertEqual(len(self.refused()), 1)

    def test_a_small_file_may_grow_up_to_the_limit_and_a_new_one_is_held_to_it(self):
        self.commit(drive=body(10))
        self.put(drive=body(ratchet.FILE_LIMIT))
        self.assertEqual(self.refused(), [])
        self.put(drive=body(10), fresh=body(ratchet.FILE_LIMIT + ratchet.FILE_SLACK + 1))
        self.assertEqual(len(self.refused()), 1)

    def test_a_moved_file_keeps_its_old_size(self):
        self.commit(drive=body(10), motor=body(4_000))
        self.git("mv", "bots/motor.rs", "bots/engine.rs")
        self.assertEqual(self.refused(), [])
        self.put(engine=body(4_001 + ratchet.FILE_SLACK))
        self.assertEqual(len(self.refused()), 1)

    def test_test_code_and_comments_do_not_count(self):
        self.commit(drive=body(2_900))
        self.put(drive=body(2_900, gated=3_000) + "// more\n" * 500)
        self.assertEqual(self.refused(), [])

    def test_a_split_function_takes_a_call_not_a_body(self):
        self.commit(drive=body(10))
        for more, over in ((ratchet.FN_SLACK, 0), (ratchet.FN_SLACK + 1, 1)):
            self.put(drive=body(10).replace("    run();\n", "    run();\n" + "    more();\n" * more))
            self.assertEqual(len(self.refused()), over, more)
        self.put(drive=body(10).replace("    run();\n", "    stage();\n"))
        self.assertEqual(self.refused(), [])

    def test_a_split_function_that_is_gone_is_named_and_a_new_one_is_taken(self):
        self.commit(drive=body(10))
        self.put(drive=body(10).replace("fn tick", "fn tock"))
        self.assertIn("SPLIT", self.refused()[0])
        self.commit(drive=body(10).replace("fn tick", "fn tock"))
        self.put(drive=body(10))
        self.assertEqual(self.refused(), [])

    def test_a_signature_with_brackets_is_no_body(self):
        src = "trait T { fn tick(a: [u8; 3]); }\nfn tick(\n    a: [u8; 3],\n) -> u32 {\n    if a { 1 } else { 2 }\n}\n"
        self.assertEqual(ratchet.fn_lines(src, "tick"), 5)
        self.assertIsNone(ratchet.fn_lines(src, "tock"))


if __name__ == "__main__":
    unittest.main()
