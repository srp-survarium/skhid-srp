"""Unit tests of moves/ffa-s1-sides-in-tests.py (`tools/check bot-refactor`)."""

import importlib.util
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("sides_in_tests", HERE / "moves/ffa-s1-sides-in-tests.py")
st = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(st)


class SidesInTests(unittest.TestCase):
    def asked(self, src, message, code, label="", offer=""):
        """The source after the edit that the error at the text between the `^` marks asks for; None when no rule is for it."""
        before, marked, after = src.split("^")
        data = (before + marked + after).encode()
        start = len(before.encode())
        span = {"file_name": "a.rs", "line_start": 1, "byte_start": start, "byte_end": start + len(marked.encode()), "is_primary": True, "label": label}
        children = [{"spans": [{"byte_start": offer[0], "suggested_replacement": offer[1]}]}] if offer else []
        got = st.edit({"message": message, "level": "error", "code": {"code": code}, "spans": [span], "children": children}, lambda _: data)
        if got is None:
            return None
        _, start, end, new = got
        return (data[:start] + new.encode() + data[end:]).decode()

    def field(self, src):
        return self.asked(src, "no field `team` on type `&PlaceView`", "E0609")

    def mismatch(self, src, want, found):
        return self.asked(src, "mismatched types", "E0308", f"expected `{want}`, found {found}")

    def test_accesses(self):
        for src, want in [
            ("// ї\nif me.^team^ == 0 {", "// ї\nif me.side == 0 {"),
            ("a[usize::from(v.places[at(x)].^team^ & 1)] += 1", "a[two_teams::index(v.places[at(x)].side)] += 1"),
            ("a[usize::from(b.^team^).min(1)]", "a[two_teams::index(b.side)]"),
            ("a[usize::from(b.^team^.min(1))]", "a[two_teams::index(b.side)]"),
            ("a[usize::from(b.^team^)]", "a[two_teams::index(b.side)]"),
            ("a[(b.^team^ & 1) as usize]", "a[two_teams::index(b.side)]"),
            ("a[b.^team^ as usize]", "a[two_teams::index(b.side)]"),
            ("bots.each(|b| b\n    .x()\n    .^team^ == t)", "bots.each(|b| b\n    .x()\n    .side == t)"),
        ]:
            self.assertEqual(self.field(src), want)

    def test_what_is_written_out_is_the_byte(self):
        for src, want in [
            ('format!("team {}", bot.^team^)', 'format!("team {}", bot.side.byte())'),
            ('json!({"team": bot.^team^, "a": [1]})', 'json!({"team": bot.side.byte(), "a": [1]})'),
            ('println!("a (b; \\"{}", // [\n    bot.^team^,\n)', 'println!("a (b; \\"{}", // [\n    bot.side.byte(),\n)'),
            ('println!("{}", of(bot.^team^))', 'println!("{}", of(bot.side))'),
            ('println!("{}", bot.^team^ == me.team)', 'println!("{}", bot.side == me.team)'),
            ("assert_eq!(bot.^team^, 0)", "assert_eq!(bot.side, 0)"),
            ("let a = (bot.^team^, 0);", "let a = (bot.side, 0);"),
        ]:
            self.assertEqual(self.field(src), want)

    def test_literals_and_patterns(self):
        no_field = "struct `PlaceView` has no field named `team`"
        self.assertEqual(self.asked("PlaceView { ^team^: t }", no_field, "E0560"), "PlaceView { side: t }")
        self.assertEqual(self.asked("PlaceView { ^team^, x }", no_field, "E0560"), "PlaceView { side: team, x }")
        self.assertEqual(self.asked("PlaceView { ^team^: 1, x }", no_field, "E0560"), "PlaceView { side: Side::SECOND, x }")
        self.assertIsNone(self.asked("Spawn { ^point^: t }", "struct `Spawn` has no field named `point`", "E0560"))

    def test_values(self):
        for src, want, found, new in [
            ("me.side == ^0^", "Side", "integer", "me.side == Side::FIRST"),
            ("f(^1u8^)", "Side", "`u8`", "f(Side::SECOND)"),
            ("side: ^team^,", "Side", "`u8`", "side: Side::of_byte(team),"),
            ("f(^team & 1^)", "Side", "`u8`", "f(Side::of_byte(team))"),
            ("f(^team^)", "Side", "`&u8`", "f(Side::of_byte(*team))"),
            ("new([1], &[^0^, 1])", "Side", "integer", "new([1], &[Side::FIRST, Side::SECOND])"),
            ("[(^1^, at)]", "Team", "integer", "[(Team::Second, at)]"),
            ("new(^&teams^)", "&[Side]", "`&[u8; 2]`", "new(&Side::of_bytes(&teams))"),
            ("new(^&teams^)", "&[Side]", "`&Vec<u8>`", "new(&Side::of_bytes(&teams))"),
            ("f(^me.side^)", "u8", "`Side`", "f(me.side.byte())"),
        ]:
            self.assertEqual(self.mismatch(src, want, found), new)
        self.assertIsNone(self.mismatch("f(^team^)", "Team", "`u8`"))
        self.assertIsNone(self.mismatch("f(^x^)", "Option<Side>", "`Option<u8>`"))

    def test_a_byte_on_the_left(self):
        message = "can't compare `u8` with `side::Side`"
        self.assertEqual(self.asked("if game.bodies[i].team ^==^ me.side {", message, "E0277"), "if Side::of_byte(game.bodies[i].team) == me.side {")
        self.assertEqual(self.asked("a.filter(|t| *t ^!=^ me.side)", message, "E0277"), "a.filter(|t| Side::of_byte(*t) != me.side)")

    def lacks(self, src, name, offered="crate::v026g::bots::side::"):
        at = len(src[: src.index("    use ")].encode()) + 4
        return self.asked(src + f"    ^{name}^::X\n}}\n", f"cannot find `{name}`", "E0433", offer=(at, f"use {offered}{name};\n"))

    def test_imports_in_order(self):
        head = "mod tests {\n    use super::*;\n"
        said = lambda uses: self.lacks(head + uses, "Side").split("    Side::X")[0]
        self.assertEqual(said("    use crate::v026g::bots::view;\n"), head + "    use crate::v026g::bots::side::Side;\n    use crate::v026g::bots::view;\n")
        self.assertEqual(said("    use crate::v026g::bots::plays;\n"), head + "    use crate::v026g::bots::plays;\n    use crate::v026g::bots::side::Side;\n")
        self.assertEqual(said("\n    use mapdata::Vec3;\n    #[cfg(test)]\n    use crate::a;\n\n    use crate::a::B;\n"), head + "\n    use mapdata::Vec3;\n    #[cfg(test)]\n    use crate::a;\n\n    use crate::a::B;\n    use crate::v026g::bots::side::Side;\n")
        self.assertEqual(said("    use crate::v026g::bots::side::two_teams;\n"), head + "    use crate::v026g::bots::side::{Side, two_teams};\n")

    def test_the_bots_side_is_imported_whatever_is_offered(self):
        head = "mod tests {\n    use super::*;\n"
        self.assertIn(head + "    use crate::v026g::bots::side::Side;\n", self.lacks(head, "Side", "crate::v026g::bots::apart::"))
        self.assertIsNone(self.asked("^Side^::X", "cannot find type `Side`", "E0433"))


if __name__ == "__main__":
    unittest.main()
