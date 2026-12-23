"""Unit tests of moves/ffa-p0-side-renames.py (`tools/check bot-refactor`)."""

import importlib.util
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("side_renames", HERE / "moves/ffa-p0-side-renames.py")
sr = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(sr)


class SideRenames(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def asked(self, message, code, src, name, file="a.rs"):
        """The source after the edit the error at the `name` between the `^` marks asks for."""
        before, marked, after = src.split("^")
        self.assertEqual(marked, name)
        path = self.root / file
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes((before + marked + after).encode())
        start = len(before.encode())
        span = {"file_name": file, "line_start": 1, "byte_start": start, "byte_end": start + len(name), "is_primary": True}
        got = sr.edit({"message": message, "level": "error", "code": {"code": code}, "spans": [span]}, self.root)
        if got is None:
            return None
        _, start, end, new = got
        data = path.read_bytes()
        return (data[:start] + new.encode() + data[end:]).decode()

    def test_struct_of(self):
        for ty, want in [("Bot", "Bot"), ("&mut Bot", "Bot"), ("&&'a Box<bots::Bot>", "Bot"), ("plays::BotFacts<'_>", "BotFacts"), ("&Access", "Access")]:
            self.assertEqual(sr.struct_of(ty), want, ty)

    def test_only_the_two_structs_fields(self):
        self.assertEqual(self.asked("no field `side` on type `&Bot`", "E0609", "// ї\nb.^side^;", "side"), "// ї\nb.map_side;")
        self.assertIsNone(self.asked("no field `side` on type `&Access`", "E0609", "a.^side^;", "side"))
        self.assertIsNone(self.asked("no field `team` on type `&Bot`", "E0609", "a.^team^;", "team"))

    def test_literals_and_patterns_keep_the_local(self):
        no_field = "struct `BotFacts<'_>` has no field named `side`"
        self.assertEqual(self.asked(no_field, "E0560", "F { ^side^: b.side }", "side"), "F { map_side: b.side }")
        self.assertEqual(self.asked(no_field, "E0560", "F { ^side^, x }", "side"), "F { map_side: side, x }")
        self.assertEqual(self.asked("struct `Bot` does not have a field named `side`", "E0026", "Bot { ^side^, .. }", "side"), "Bot { map_side: side, .. }")

    def test_types_by_their_module(self):
        said = "cannot find type `Side` in module `death_log`"
        self.assertEqual(self.asked(said, "E0412", "x: death_log::^Side^", "Side"), "x: death_log::Party")
        self.assertEqual(self.asked("undeclared type", "E0433", "use super::units::{Seen, UnitOwner};\n^Side^::Ours", "Side"), "use super::units::{Seen, UnitOwner};\nUnitOwner::Ours")
        self.assertEqual(self.asked("undeclared type", "E0433", "^Side^::Ours", "Side", sr.TYPES["units"][1].as_posix()), "UnitOwner::Ours")
        self.assertIsNone(self.asked("undeclared type", "E0433", "^Side^::Mates", "Side"))

    def test_comments_only(self):
        src = '/// By `Bot::side` and [`Side::speed`], Side 0\nlet a = Side::of(bot.side); // bot.side\nlet b = "// bot.side"; // bot.side\n'
        want = '/// By `Bot::map_side` and [`Party::speed`], Side 0\nlet a = Side::of(bot.side); // bot.map_side\nlet b = "// bot.side"; // bot.side\n'
        self.assertEqual(sr.comments(src, "Party"), want)
        self.assertIn("[`Side::speed`]", sr.comments(src))

    def test_definitions_once(self):
        files = {
            sr.STRUCTS["Bot"]: "struct Bots {\n    side: u8,\n}\nstruct Bot {\n    /// Its side.\n    side: Option<i32>,\n}\nstruct Other {\n    side: u8,\n}\n",
            sr.STRUCTS["BotFacts"]: "pub(super) struct BotFacts<'a> {\n    pub(super) side: Option<i32>,\n}\n",
            sr.TYPES["units"][1]: "pub(crate) enum Side {\n}\n",
            sr.TYPES["death_log"][1]: "pub(super) struct Side {\n}\n",
        }
        for file, text in files.items():
            (self.root / file).parent.mkdir(parents=True, exist_ok=True)
            (self.root / file).write_bytes(text.encode())
        for _ in range(2):  # the second time they are renamed already
            sr.define(self.root)
            got = [(self.root / file).read_text() for file in files]
            self.assertEqual(got[0], files[sr.STRUCTS["Bot"]].replace("    side: Option", "    map_side: Option"))
            self.assertIn("pub(super) map_side:", got[1])
            self.assertIn("enum UnitOwner {", got[2])
            self.assertIn("struct Party {", got[3])
        (self.root / sr.TYPES["units"][1]).write_text("enum Sides {\n}\n")
        self.assertRaises(sr.Unexpected, sr.define, self.root)


if __name__ == "__main__":
    unittest.main()
