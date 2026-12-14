"""Unit tests of cfg_boundary.py (`tools/check bot-refactor`)."""

import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cfg_boundary as cb  # noqa: E402

P, T, N, TM = cb.PROD, cb.TEST, cb.NOT_TEST, cb.TEST_MOD


def contexts(src):
    """{stripped line: context} of a snippet (lines are unique in the tests)."""
    s = cb.scan(src)
    return {line.strip(): s.contexts[n] for n, line in enumerate(src.split("\n")) if line.strip()}


class Scan(unittest.TestCase):
    def test_gated_field_statement_and_block(self):
        src = """struct Bot {
    pub speed: f32,
    #[cfg(test)]
    pub bench_seen: HashMap<u32, u32>,
    pub last: u8
}
fn tick(b: &mut Bot) {
    let a = 1;
    #[cfg(test)]
    {
        b.bench_seen.clear();
    }
    let c = a + 1;
    #[cfg(not(test))]
    let d = live_only();
    #[cfg(test)]
    if c > 2 {
        warn();
    } else {
        quiet();
    }
    done(c);
}"""
        c = contexts(src)
        self.assertEqual(c["pub speed: f32,"], P)
        self.assertEqual(c["pub bench_seen: HashMap<u32, u32>,"], T)
        self.assertEqual(c["pub last: u8"], P)
        self.assertEqual(c["b.bench_seen.clear();"], T)
        self.assertEqual(c["let c = a + 1;"], P)
        self.assertEqual(c["let d = live_only();"], N)
        self.assertEqual(c["quiet();"], T)
        self.assertEqual(c["done(c);"], P)

    def test_last_field_without_comma_and_match_arm(self):
        src = """fn f(x: u8) -> u8 {
    match x {
        0 => 1,
        #[cfg(test)]
        9 => bench_nine(),
        _ => 2,
    }
}
struct S {
    a: u8,
    #[cfg(test)]
    z: u8
}
const AFTER: u8 = 3;"""
        c = contexts(src)
        self.assertEqual(c["9 => bench_nine(),"], T)
        self.assertEqual(c["_ => 2,"], P)
        self.assertEqual(c["z: u8"], T)
        self.assertEqual(c["const AFTER: u8 = 3;"], P)

    def test_generic_item_runs_to_its_brace(self):
        src = """#[cfg(test)]
fn helper<A, B>(a: A, b: B) -> (A, B) {
    (a, b)
}
fn live() {}"""
        c = contexts(src)
        self.assertEqual(c["(a, b)"], T)
        self.assertEqual(c["fn live() {}"], P)

    def test_test_modules_inline_and_declared(self):
        src = """fn live() {}
#[cfg(test)]
mod tests {
    #[test]
    fn works() {}
}
#[cfg(test)]
mod bench_rows;
mod plain;"""
        s = cb.scan(src)
        c = contexts(src)
        self.assertEqual(c["fn works() {}"], TM)
        self.assertEqual(c["fn live() {}"], P)
        self.assertEqual(s.test_mods, {"bench_rows"})
        self.assertEqual(s.prod_mods, {"plain"})

    def test_a_bench_hook_is_gated_to_its_closing_bracket(self):
        src = """fn run(bot: &mut Bot) {
    let keys = 1;
    bench!(bot.bench.keys(keys, "a ) in a string"));
    bench!(hooks::seen(
        &mut bot.bench,
        keys,
    ));
    bot.send(keys);
    workbench(keys);
}"""
        c = contexts(src)
        self.assertEqual(c["let keys = 1;"], P)
        self.assertEqual(c['bench!(bot.bench.keys(keys, "a ) in a string"));'], T)
        self.assertEqual(c["&mut bot.bench,"], T)
        self.assertEqual(c["));"], T)
        self.assertEqual(c["bot.send(keys);"], P)
        self.assertEqual(c["workbench(keys);"], P)

    def test_cfg_macro_and_strings_and_feature_cfgs(self):
        src = """fn f() {
    let probe_other = cfg!(test);
    let s = "#[cfg(test)] { not code";
    let ch = '{';
    let live = cfg!(not(test));
    g::<'static>();
}
#[cfg(feature = "client-test")]
fn feature_gated() {}
#[cfg_attr(test, allow(dead_code))]
fn lint_only() {}
#[cfg(any(test, feature = "x"))]
fn probed() {}
#[cfg(not(any(test, feature = "x")))]
fn served() {}"""
        c = contexts(src)
        self.assertEqual(c["let probe_other = cfg!(test);"], T)
        self.assertEqual(c['let s = "#[cfg(test)] { not code";'], P)
        self.assertEqual(c["let ch = '{';"], P)
        self.assertEqual(c["let live = cfg!(not(test));"], N)
        self.assertEqual(c["g::<'static>();"], P)
        self.assertEqual(c["fn feature_gated() {}"], P)
        self.assertEqual(c["#[cfg_attr(test, allow(dead_code))]"], T)
        self.assertEqual(c["fn lint_only() {}"], P)
        self.assertEqual(c["fn probed() {}"], T)
        self.assertEqual(c["fn served() {}"], N)

    def test_a_raw_string_ends_at_its_own_quote(self):
        # Far into a file, a raw string with brackets in it: the module goes on past it (the end was searched from
        # twice the raw string's offset, so the rest of the file was one string).
        pad = "\n".join(f"fn pad_{n}() {{}}" for n in range(40))
        src = pad + """
#[cfg(test)]
mod tests {
    fn parses() {
        let fire = from_str(r#"{"burst_pause": {}}"#);
        let bytes = br"a{";
    }
    fn after_the_raw_strings() {}
}
fn production_after() {}"""
        c = contexts(src)
        self.assertEqual(c["fn after_the_raw_strings() {}"], TM)
        self.assertEqual(c["fn production_after() {}"], P)

    def test_a_gated_let_runs_to_its_semicolon(self):
        src = """fn serve() {
    #[cfg(not(test))]
    let handle_cmd = |cmd: BotCmd, games: &mut Games| -> bool {
        handle_bot_cmd(&ctx, cmd, games, last_now)
    };
    #[cfg(test)]
    let seen: HashMap<u32, u32> = build(
        side_effect(),
    );
    after_both();
}"""
        c = contexts(src)
        self.assertEqual(c["handle_bot_cmd(&ctx, cmd, games, last_now)"], N)
        self.assertEqual(c["};"], N)
        self.assertEqual(c["side_effect(),"], T)
        self.assertEqual(c["after_both();"], P)

    def test_a_gated_block_statement_ends_at_its_brace(self):
        src = """fn f(counter: &mut u32) {
    #[cfg(test)]
    {
        probe();
    }
    *counter += 1;
    match x {
        #[cfg(test)]
        A => { a(); }
        &B => { b(); }
    }
}
#[cfg(test)]
pub const fn helper() -> u32 {
    1
}
fn live_after() {}"""
        c = contexts(src)
        self.assertEqual(c["probe();"], T)
        self.assertEqual(c["*counter += 1;"], P)
        self.assertEqual(c["A => { a(); }"], T)
        self.assertEqual(c["&B => { b(); }"], P)
        self.assertEqual(c["fn live_after() {}"], P)

    def test_the_cfg_attribute_of_a_module_line_counts_as_gated(self):
        # Dropping `#[cfg(test)]` from `mod hooks;` puts a whole file into the server: refused.
        before = [(t, c, "m.rs") for t, c in contexts("#[cfg(test)]\nmod hooks;").items()]
        after = [(t, c, "m.rs") for t, c in contexts("mod hooks;").items()]
        self.assertTrue(cb.compare(before, after))
        # An inline test module moved out to its own file keeps its attribute: passes.
        before = [(t, c, "m.rs") for t, c in contexts("#[cfg(test)]\nmod tests {\n    fn t() {}\n}").items()]
        after = [(t, c, "m.rs") for t, c in contexts("#[cfg(test)]\nmod tests;").items()] + [("fn t() {}", TM, "m/tests.rs")]
        self.assertEqual(cb.compare(before, after), [])

    def test_if_cfg_test_gates_its_blocks(self):
        src = """fn f() {
    if cfg!(test) {
        test_only();
    } else {
        server_only();
    }
    both();
}"""
        c = contexts(src)
        self.assertEqual(c["test_only();"], T)
        self.assertEqual(c["server_only();"], N)
        self.assertEqual(c["both();"], P)

    def test_whole_file_inner_attribute_after_others(self):
        c = contexts("#![allow(dead_code)]\n#![cfg(test)]\nfn only_tests() {}")
        self.assertEqual(c["fn only_tests() {}"], TM)

    def test_whole_file_inner_attribute(self):
        c = contexts("#![cfg(test)]\nfn only_tests() {}")
        self.assertEqual(c["fn only_tests() {}"], TM)


class Compare(unittest.TestCase):
    def test_moves_within_a_context_pass(self):
        before = [("let x = compute(a, b);", P, "a.rs:1"), ("pub bench_seen: u32,", T, "a.rs:2")]
        after = [("let x = compute(a, b);", P, "b.rs:9"), ("pub bench_seen: u32,", T, "b.rs:3")]
        self.assertEqual(cb.compare(before, after), [])

    def test_gated_line_added_removed_or_moved_is_refused(self):
        line = "probe(&mut self.bench_rows);"
        self.assertEqual(len(cb.compare([], [(line, T, "a.rs:1")])), 1)
        self.assertEqual(len(cb.compare([(line, N, "a.rs:1")], [])), 1)
        self.assertEqual(len(cb.compare([(line, T, "a.rs:1")], [(line, P, "a.rs:1")])), 1)

    def test_production_to_test_module_is_refused_but_short_lines_are_not(self):
        line = "let steps = route.steps_within(3.0);"
        self.assertEqual(len(cb.compare([(line, P, "a.rs:1")], [(line, TM, "a/tests.rs:1")])), 1)
        self.assertEqual(cb.compare([("}", P, "a.rs:1")], [("}", TM, "a/tests.rs:1")]), [])
        # New tests and new production code alone are fine.
        self.assertEqual(cb.compare([], [(line, TM, "t.rs:1"), ("fn new_code() -> u32 {", P, "a.rs:2")]), [])


class Git(unittest.TestCase):
    def run_git(self, root, *args):
        subprocess.run(["git", "-C", root, *args], check=True, capture_output=True)

    def write(self, root, path, text):
        full = os.path.join(root, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)

    def test_end_to_end_on_a_repository(self):
        with tempfile.TemporaryDirectory() as root:
            self.run_git(root, "init", "-q")
            self.run_git(root, "config", "user.email", "t@example.invalid")
            self.run_git(root, "config", "user.name", "t")
            src = "srp-026g/servers/match-server/src"
            self.write(root, f"{src}/bots/mod.rs", "mod drive;\n#[cfg(test)]\nmod tests;\n")
            self.write(root, f"{src}/bots/drive.rs", "fn tick() {\n    let a = step_once(1);\n    #[cfg(test)]\n    bench_probe(a);\n}\n")
            self.write(root, f"{src}/bots/tests.rs", "fn helper_for_tests() -> u32 { 1 }\n")
            self.run_git(root, "add", "-A")
            self.run_git(root, "commit", "-qm", "base")
            base = subprocess.run(["git", "-C", root, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
            # A pure move of the production function to a new file: passes.
            self.write(root, f"{src}/bots/drive.rs", "")
            self.write(root, f"{src}/bots/drive/tick.rs", "fn tick() {\n    let a = step_once(1);\n    #[cfg(test)]\n    bench_probe(a);\n}\n")
            files, breaches = cb.check(root, base, "WORKTREE", [src])
            self.assertEqual(breaches, [], breaches)
            # The bench probe's line ungated: refused.
            self.write(root, f"{src}/bots/drive/tick.rs", "fn tick() {\n    let a = step_once(1);\n    bench_probe(a);\n}\n")
            files, breaches = cb.check(root, base, "WORKTREE", [src])
            self.assertTrue(any("gated" in b.why for b in breaches), breaches)
            # tests.rs is a test module by its `mod` line: production code moved into it is refused.
            self.write(root, f"{src}/bots/drive/tick.rs", "fn tick() {\n    #[cfg(test)]\n    bench_probe(a);\n}\n")
            self.write(root, f"{src}/bots/tests.rs", "fn helper_for_tests() -> u32 { 1 }\nlet a = step_once(1);\n")
            files, breaches = cb.check(root, base, "WORKTREE", [src])
            self.assertTrue(any("moved between" in b.why for b in breaches), breaches)


if __name__ == "__main__":
    unittest.main()
