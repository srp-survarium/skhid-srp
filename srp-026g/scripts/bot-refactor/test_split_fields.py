"""Unit tests of split_fields.py and its maps (`tools/check bot-refactor`)."""

import contextlib
import glob
import io
import json
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import split_fields as sf  # noqa: E402

SRC = "// naïve\nfn f(bot: &mut Bot, o: &Other) {\n    bot.route = o.route;\n    bot.route.end(bot.steer);\n}\n"


def message(text, code, start=0, end=0, level="error"):
    span = {"file_name": "a.rs", "line_start": 1, "column_start": 1, "byte_start": start, "byte_end": end, "is_primary": True}
    return json.dumps({"reason": "compiler-message", "message": {"message": text, "level": level, "code": {"code": code}, "spans": [span]}})


class SplitFields(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.root = self._tmp.name
        self.write("a.rs", SRC)
        self.write("map.tsv", "# a comment\nroute\trouting\nsteer\tmotor.steering  # a path\n")

    def write(self, name, text):
        with open(f"{self.root}/{name}", "w", encoding="utf-8", newline="\n") as f:
            f.write(text)

    def at(self, text, nth=0):
        """The bytes of the nth `text`, as rustc gives them."""
        data, i = SRC.encode(), -1
        for _ in range(nth + 1):
            i = data.index(text.encode(), i + 1)
        return i + text.encode().index(b".") + 1, i + len(text.encode())

    def run_on(self, *lines, apply=True):
        self.write("check.json", "\n".join(["   Compiling x", *lines, '{"reason":"build-finished"}']) + "\n")
        out = io.StringIO()
        args = ["--struct", "Bot", "--map", f"{self.root}/map.tsv", "--root", self.root, f"{self.root}/check.json"]
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            code = sf.main(args + (["--apply"] if apply else []))
        with open(f"{self.root}/a.rs", encoding="utf-8") as f:
            return code, f.read(), out.getvalue()

    def test_only_the_structs_mapped_fields_are_renamed(self):
        lines = [
            message("no field `route` on type `&mut Bot`", "E0609", *self.at("bot.route")),
            message("no field `route` on type `&mut Bot`", "E0609", *self.at("bot.route")),  # the same one, of the test build
            message("no field `route` on type `&bots::Bot`", "E0609", *self.at("bot.route", 1)),
            message("attempted to take value of method `steer` on type `Box<Bot>`", "E0615", *self.at("bot.steer")),
            message("no field `route` on type `&Other`", "E0609", *self.at("o.route")),
            message("no field `other` on type `&mut Bot`", "E0609", *self.at("bot.route")),
        ]
        code, text, _ = self.run_on(*lines)
        self.assertEqual(code, 1)
        self.assertEqual(text, SRC.replace("bot.route", "bot.routing.route").replace("bot.steer", "bot.motor.steering.steer"))

    def test_a_dry_run_writes_nothing_and_a_clean_check_ends_it(self):
        code, text, out = self.run_on(message("no field `route` on type `Bot`", "E0609", *self.at("bot.route")), apply=False)
        self.assertEqual((code, text), (1, SRC))
        self.assertIn("would rename 1 in a.rs", out)
        self.assertEqual(self.run_on()[0], 0)

    def test_a_check_of_other_files_changes_nothing(self):
        start, end = self.at("bot.route")
        code, text, out = self.run_on(message("no field `route` on type `Bot`", "E0609", start + 1, end + 1))
        self.assertEqual((code, text), (2, SRC))
        self.assertIn("PLACE a.rs:1:1", out)

    def test_literals_and_patterns_are_named_for_the_hand(self):
        code, text, out = self.run_on(
            message("struct `Bot` has no field named `route`", "E0560"), message("struct `Bottle` has no field named `route`", "E0560")
        )
        self.assertEqual((code, text), (0, SRC))
        self.assertEqual(out.count("HAND"), 1)

    def test_a_map_line_that_is_none_is_refused(self):
        for bad in ("route routing\n", "a\tb\na\tc\n"):
            self.write("map.tsv", bad)
            with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
                sf.load_map(f"{self.root}/map.tsv")

    def test_the_shipped_maps_read_and_no_field_is_named_as_a_sub_state(self):
        maps = sorted(glob.glob(f"{HERE}/field-maps/*.tsv"))
        self.assertEqual([os.path.basename(m) for m in maps], ["bot.tsv", "know.tsv", "motor.tsv", "reflex.tsv"])
        for path in maps:
            mapping = sf.load_map(path)
            self.assertGreater(len(mapping), 40, path)
            # An old access of such a field would name the sub-state and be no E0609: the script would not see it.
            self.assertEqual(set(mapping) & set(mapping.values()), set(), path)


if __name__ == "__main__":
    unittest.main()
