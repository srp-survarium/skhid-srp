"""Unit tests of explicit_imports.py (`tools/check bot-refactor`): the parts that need no cargo."""

import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cfg_boundary as cb  # noqa: E402
import explicit_imports as ei  # noqa: E402


class UseLine(unittest.TestCase):
    def test_short_lists_are_one_sorted_line_with_self_first(self):
        self.assertEqual(ei.use_line('super', {'Zone', 'self', 'Act'}), 'use super::{self, Act, Zone};\n')

    def test_one_name_needs_no_braces(self):
        self.assertEqual(ei.use_line('super::super', {'Go'}, '    '), '    use super::super::Go;\n')

    def test_long_lists_wrap_at_the_width_and_keep_every_name(self):
        names = {f'Name{i:03}' for i in range(40)}
        out = ei.use_line('super::super', names, '    ')
        rows = out.splitlines()
        self.assertEqual(rows[0], '    use super::super::{')
        self.assertEqual(rows[-1], '    };')
        self.assertTrue(all(len(r) <= ei.WIDTH for r in rows))
        self.assertTrue(rows[-2].endswith(','))
        got = ' '.join(rows[1:-1]).replace(',', ' ').split()
        self.assertEqual(got, sorted(names))


class Names(unittest.TestCase):
    def names(self, msg):
        return {x for rx in ei.NAME_RES for x in rx.findall(msg)}

    def test_missing_items_are_names_and_a_derive_helper_attribute_is_not(self):
        self.assertEqual(self.names('cannot find type `Ctx` in this scope'), {'Ctx'})
        self.assertEqual(self.names('cannot find function, tuple struct or tuple variant `Some2` in this scope'), {'Some2'})
        self.assertEqual(self.names('cannot find derive macro `Serialize` in this scope'), {'Serialize'})
        self.assertEqual(self.names('cannot find attribute `serde` in this scope'), set())

    def test_a_super_path_is_its_own_kind(self):
        self.assertEqual(ei.SUPER_RE.findall('cannot find `UnstickKind` in `super`'), ['UnstickKind'])
        self.assertEqual(ei.SUPER_RE.findall('cannot find struct, variant or union type `Assignment` in module `super`'),
                         ['Assignment'])
        self.assertEqual(ei.SUPER_RE.findall('cannot find type `Ctx` in this scope'), [])
        self.assertEqual(self.names('cannot find `UnstickKind` in `super`'), set())


class ParentOf(unittest.TestCase):
    def test_a_child_file_belongs_to_its_stem_file_or_to_mod_rs(self):
        old = os.getcwd()
        with tempfile.TemporaryDirectory() as d:
            os.chdir(d)
            try:
                os.makedirs('bots/plays/collect')
                open('bots/plays/collect.rs', 'w').close()
                self.assertEqual(ei.parent_of('bots/plays/collect/tests.rs'), 'bots/plays/collect.rs')
                self.assertEqual(ei.parent_of('bots/plays/ambush.rs'), 'bots/plays/mod.rs')
                self.assertEqual(ei.parent_of('bots/plays/mod.rs'), 'bots/mod.rs')
            finally:
                os.chdir(old)


class TestModule(unittest.TestCase):
    SRC = 'use super::*;\n\nfn a() {}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    fn b() {}\n}\n\nfn c() {}\n'

    def test_a_line_inside_the_cfg_test_module_finds_its_header(self):
        lines = self.SRC.splitlines(keepends=True)
        ctx = cb.scan(self.SRC).contexts
        self.assertEqual(ei.enclosing_test_module(lines, ctx, 8), 5)
        self.assertIsNone(ei.enclosing_test_module(lines, ctx, 2))
        self.assertIsNone(ei.enclosing_test_module(lines, ctx, 11))

    def test_inline_modules_are_found_by_their_braces(self):
        lines = self.SRC.splitlines(keepends=True)
        self.assertTrue(ei.inside_inline_module(lines, 8))
        self.assertFalse(ei.inside_inline_module(lines, 2))
        self.assertFalse(ei.inside_inline_module(lines, 11))

    def test_render_puts_the_names_where_the_globs_were(self):
        lines = self.SRC.splitlines(keepends=True)
        at = lines.index(ei.GLOB)
        s = {'top': {'Zone', 'Act'}, 'mods': {'mod tests {\n': {'Helper', 'Zone'}}, 'gated': {},
             'text': lines[:at] + ['\x00TOP\n'] + lines[at + 1:]}
        out = ''.join(ei.render(s))
        self.assertTrue(out.startswith('use super::{Act, Zone};\n\nfn a() {}'))
        # Zone is the top's: the module's `use super::*;` brings it, so only Helper is named there.
        self.assertIn('mod tests {\n    use super::super::Helper;\n    use super::*;\n', out)
        s['mods']['mod tests {\n'] = {'Zone'}
        self.assertIn('mod tests {\n    use super::*;\n', ''.join(ei.render(s)))


class Gated(unittest.TestCase):
    SRC = ('use super::*;\n\nfn a() {\n    #[cfg(test)]\n    {\n        why::count();\n    }\n'
           '    // a hook\n    #[cfg(any(test, feature = "client-test"))]\n    if hook::on() {}\n}\n')

    def test_the_cfg_of_a_gated_line_is_its_nearest_attribute(self):
        lines = self.SRC.splitlines(keepends=True)
        ctx = cb.scan(self.SRC).contexts
        self.assertEqual(ei.cfg_of(lines, ctx, 5), 'test')
        self.assertEqual(ei.cfg_of(lines, ctx, 9), 'any(test, feature = "client-test")')
        self.assertIsNone(ei.cfg_of(lines, ctx, 2))

    def test_a_statement_or_block_cfg_is_found_above_it(self):
        src = ('fn a() {\n    // the hook\n    #[cfg(feature = "x")]\n    let s = hook();\n'
               '    #[cfg(not(feature = "x"))]\n    let s: Option<Decision> = None;\n'
               '    #[cfg(not(test))]\n    {\n        if go {\n            plain(1);\n        }\n    }\n    other();\n}\n')
        lines = src.splitlines(keepends=True)
        self.assertEqual(ei.attr_cfg(lines, 3), 'feature = "x"')
        self.assertEqual(ei.attr_cfg(lines, 5), 'not(feature = "x")')
        self.assertEqual(ei.attr_cfg(lines, 9), 'not(test)')
        self.assertIsNone(ei.attr_cfg(lines, 12))

    def test_which_predicates_every_test_build_has(self):
        self.assertTrue(ei.holds_in_test('test'))
        self.assertTrue(ei.holds_in_test('any(test, feature = "client-test")'))
        self.assertFalse(ei.holds_in_test('feature = "client-test"'))
        self.assertFalse(ei.holds_in_test('all(test, feature = "x")'))
        self.assertEqual(ei.gate_pred({'test'}), 'test')
        self.assertEqual(ei.gate_pred({'test', 'feature = "x"'}), 'any(feature = "x", test)')

    def test_render_puts_gated_names_under_their_cfg_after_the_top_line(self):
        lines = TestModule.SRC.splitlines(keepends=True)
        at = lines.index(ei.GLOB)
        s = {'top': {'Act'}, 'mods': {'mod tests {\n': {'why', 'hook', 'Helper'}},
             'gated': {'why': {'test'}, 'hook': {'any(test, feature = "client-test")'}, 'Act': {'test'}},
             'text': lines[:at] + ['\x00TOP\n'] + lines[at + 1:]}
        out = ''.join(ei.render(s))
        self.assertTrue(out.startswith('use super::Act;\n#[cfg(any(test, feature = "client-test"))]\nuse super::hook;\n'
                                       '#[cfg(test)]\nuse super::why;\n\nfn a() {}'))
        # The test module sees the gated names through its glob: only Helper is its own.
        self.assertIn('mod tests {\n    use super::super::Helper;\n    use super::*;\n', out)


if __name__ == '__main__':
    unittest.main()
