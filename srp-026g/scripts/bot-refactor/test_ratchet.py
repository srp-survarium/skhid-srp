"""Unit tests of ratchet.py (`tools/check bot-refactor`)."""

import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cfg_boundary as cb  # noqa: E402
import ratchet  # noqa: E402

SPLIT = [("drive.rs", "tick", 8)]
TICK = "fn tick() {\n    run();\n}\n"


def consts(lines, name="C"):
    return "".join(f"const {name}{i}: u32 = {i};\n" for i in range(lines))


def fn(name, lines, gated=0, of="x"):
    """A function of `lines` production lines, its `fn` and `}` counted, with `gated` test-only ones more (even: each has its attribute)."""
    hooks = "".join(f"    #[cfg(test)]\n    hook({i});\n" for i in range(gated // 2))
    return f"fn {name}() {{\n{hooks}" + "".join(f"    {of}({i});\n" for i in range(lines - 2)) + "}\n"


class Ratchet(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.root = self._tmp.name
        self.git("init", "-q")

    def git(self, *args):
        r = subprocess.run(["git", "-C", self.root, "-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.autocrlf=false", *args], check=True, capture_output=True)
        return r.stdout.decode().strip()

    def put(self, **files):
        os.makedirs(f"{self.root}/bots", exist_ok=True)
        for name, text in files.items():
            with open(f"{self.root}/bots/{name}.rs", "w", encoding="utf-8", newline="\n") as f:
                f.write(text)

    def commit(self, message="x", **files):
        self.put(**files)
        self.git("add", "-A")
        self.git("commit", "--allow-empty", "-qm", message)
        return self.git("rev-parse", "HEAD")

    def check(self, base="HEAD"):
        return ratchet.check(self.root, base, "WORKTREE", "bots", SPLIT)

    def refused(self, base="HEAD"):
        return self.check(base)[0]

    # --- files

    def test_a_big_file_does_not_grow_by_a_line(self):
        self.commit(motor=consts(4_000))
        self.put(motor=consts(4_000).replace("= 7;", "= 8;"))
        self.assertEqual(self.refused(), [])
        self.put(motor=consts(4_001))
        self.assertEqual(len(self.refused()), 1)
        self.assertIn("Ratchet-exception: motor.rs +1: <why>", self.refused()[0])

    def test_a_small_file_may_grow_up_to_the_limit_and_a_new_one_is_held_to_it(self):
        self.commit(motor=consts(10))
        self.put(motor=consts(ratchet.FILE_LIMIT))
        self.assertEqual(self.refused(), [])
        self.put(motor=consts(10), fresh=consts(ratchet.FILE_LIMIT + 1))
        self.assertEqual(len(self.refused()), 1)

    def test_a_moved_file_keeps_its_old_size(self):
        self.commit(motor=consts(4_000))
        self.git("mv", "bots/motor.rs", "bots/engine.rs")
        self.assertEqual(self.refused(), [])
        self.put(engine=consts(4_001))
        self.assertEqual(len(self.refused()), 1)

    def test_test_code_and_comments_do_not_count(self):
        self.commit(motor=consts(3_500))
        gated = "#[cfg(test)]\nmod tests {\n" + consts(3_000, "T") + fn("big", 900) + "}\n"
        self.put(motor=consts(3_500) + gated + "// more\n" * 500)
        self.assertEqual(self.refused(), [])

    def test_an_untouched_file_is_not_spoken_of(self):
        self.commit(motor=consts(4_000), path=fn("pull", 500))
        self.put(other=consts(3))
        self.assertEqual(self.check(), ([], []))

    # --- functions

    def test_a_big_function_does_not_grow_by_a_line(self):
        self.commit(path=fn("pull", 400))
        self.put(path=fn("pull", 400, of="y"))
        self.assertEqual(self.refused(), [])
        self.put(path=fn("pull", 401))
        self.assertEqual(len(self.refused()), 1)
        self.assertIn("Ratchet-exception: path.rs pull +1: <why>", self.refused()[0])

    def test_a_function_may_grow_up_to_the_limit(self):
        self.commit(path=fn("pull", 20))
        self.put(path=fn("pull", ratchet.FN_LIMIT), fresh=fn("run", ratchet.FN_LIMIT))
        self.assertEqual(self.refused(), [])
        self.put(path=fn("pull", ratchet.FN_LIMIT + 4), fresh=fn("run", ratchet.FN_LIMIT + 1))
        self.assertEqual(["path.rs pull +4" in r or "fresh.rs run +1" in r for r in self.refused()], [True, True])

    def test_a_bench_hook_in_a_big_function_is_free(self):
        self.commit(path=fn("pull", 290))
        self.put(path=fn("pull", 290, gated=40))
        self.assertEqual(self.refused(), [])
        self.put(path=fn("pull", 291, gated=40))
        self.assertEqual(len(self.refused()), 1)

    def test_a_moved_or_renamed_function_keeps_its_old_size(self):
        self.commit(path=fn("pull", 400), route=consts(3))
        for lines, over in ((400, 0), (401, 1)):
            self.put(path=fn("drag", lines), route=consts(3))
            self.assertEqual(len(self.refused()), over)
            self.put(path="", route=consts(3) + fn("pull", lines))
            self.assertEqual(len(self.refused()), over)
            # Its old name goes on as a call of it.
            self.put(path=fn("pull", 3) + fn("pull_inner", lines), route=consts(3))
            self.assertEqual(len(self.refused()), over)

    def test_the_parts_of_a_split_function_share_its_size_and_a_copy_has_none(self):
        self.commit(path=fn("pull", 800))
        first, second = fn("first", 401), "fn second() {\n" + "".join(f"    x({i});\n" for i in range(399, 798)) + "}\n"
        self.put(path=first + second)
        self.assertEqual(len(self.refused()), 1, "two lines of a signature and a brace more")
        self.put(path=fn("first", 399) + second)
        self.assertEqual(self.refused(), [])
        self.put(path=fn("pull", 800) + fn("copy", 800))
        self.assertEqual(len(self.refused()), 1)
        # A line less in the old one buys no copy; half of it taken out is free.
        self.put(path=fn("pull", 799) + fn("copy", 799))
        self.assertEqual(len(self.refused()), 1)
        self.put(path=fn("pull", 401) + second)
        self.assertEqual(self.refused(), [])

    def test_a_line_of_the_server_build_alone_counts(self):
        hook = '    #[cfg(not(any(test, feature = "x")))]\n    serve();\n'
        self.commit(path=fn("pull", 400))
        self.put(path=fn("pull", 400).replace("    x(0);\n", "    x(0);\n" + hook))
        self.assertEqual(len(self.refused()), 1)

    def test_functions_of_one_name_are_told_apart_by_where_they_stand(self):
        two = "impl A {{\n{}}}\nimpl B {{\n{}}}\n"
        self.commit(path=two.format(fn("step", 400), fn("step", 10)))
        self.put(path=two.format(fn("step", 400), fn("step", 310, of="y")))
        self.assertEqual(len(self.refused()), 1)

    # --- the way out

    def test_an_exception_in_a_commit_message_is_taken_and_shown(self):
        base = self.commit(path=fn("pull", 400))
        self.put(path=fn("pull", 403))
        self.commit("Fix the pull\n\nRatchet-exception: path.rs pull +2: the corner is asked twice\n")
        self.assertEqual(len(self.refused(base)), 1, "three lines over, two said")
        self.commit("More\n\nRatchet-exception: path.rs pull +1: and once more")
        refused, said = self.check(base)
        self.assertEqual(refused, [])
        self.assertIn("EXCEPTION", said[0])
        self.assertIn("the corner is asked twice", said[0])
        # The next branch starts from the new size, and the old exception is not its.
        self.assertEqual(self.refused(), [])
        self.put(path=fn("pull", 404))
        self.assertEqual(len(self.refused()), 1)

    def test_a_functions_exception_counts_for_its_file_and_not_the_other_way_round(self):
        base = self.commit(path=consts(3_500) + fn("pull", 400))
        grown = consts(3_500) + fn("pull", 402)
        self.commit("f\n\nRatchet-exception: path.rs +2: a file's\n", path=grown)
        self.assertEqual(len(self.refused(base)), 1)
        self.git("commit", "--amend", "-qm", "f\n\nRatchet-exception: path.rs pull +2: a function's")
        self.assertEqual(self.refused(base), [])

    def test_an_exception_without_a_reason_is_none_and_is_named(self):
        base = self.commit(path=fn("pull", 400))
        self.commit("f\n\nRatchet-exception: path.rs pull +2:\n", path=fn("pull", 402))
        refused, said = self.check(base)
        self.assertEqual(len(refused), 1)
        self.assertIn("not read as an exception", said[0])

    # --- the functions split into stages

    def test_a_split_function_stays_under_its_own_limit(self):
        self.commit(drive=TICK)
        for more, over in ((5, 0), (6, 1)):
            self.put(drive=TICK.replace("    run();\n", "    run();\n" + "    more();\n" * more))
            self.assertEqual(len(self.refused()), over, more)

    def test_a_split_function_does_not_grow_a_little_with_each_branch(self):
        self.commit(drive=TICK.replace("    run();\n", "    run();\n" * 6))
        self.put(drive=TICK.replace("    run();\n", "    run();\n" * 7))
        self.assertEqual(len(self.refused()), 1)

    def test_a_split_function_that_is_gone_is_named_and_a_new_one_is_taken(self):
        self.commit(drive=TICK)
        self.put(drive=TICK.replace("fn tick", "fn tock"))
        self.assertIn("SPLIT", self.refused()[0])
        self.commit(drive=TICK.replace("fn tick", "fn tock"))
        self.put(drive=TICK)
        self.assertEqual(self.refused(), [])

    # --- the parse

    def test_functions_are_found_with_their_scope_and_lines(self):
        src = (
            "trait T { fn tick(a: [u8; 3]); }\n"
            "impl T for S<{ 3 }> {\n}\n"
            "impl T for S {\n"
            "    fn tick(\n        a: [u8; 3],\n    ) -> impl Fn(u8) -> u8 {\n\n        // a comment\n        if a { 1 } else { 2 }\n    }\n"
            "}\n"
            "type F = fn(u8) -> u8;\n"
            "mod inner {\n    pub fn tick() { fn deep() {} }\n}\n"
            "#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n"
        )
        self.commit(lib=src)
        found = ratchet.functions(cb.Tree("HEAD", self.root), "bots/lib.rs")
        self.assertEqual(
            [(f.scope, f.name, f.code, f.test) for f in found],
            [("impl T for S", "tick", 5, False), ("mod inner", "tick", 1, False), ("mod inner/tick", "deep", 1, False), ("mod tests", "t", 1, True)],
        )


if __name__ == "__main__":
    unittest.main()
