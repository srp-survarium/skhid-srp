"""Unit tests of move_items.py (`tools/check bot-refactor`)."""

import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import move_items as mi  # noqa: E402

SRC = '''use x::Y;

/// Kept.
pub struct Other;

/// The numbers.
#[derive(Clone)]
pub struct Tune {
    pub a: u32,
}

impl Default for Tune {
    fn default() -> Self {
        Self { a: 1 }
    }
}

fn helper() -> bool {
    true
}

impl Tune {
    pub fn ok(&self) -> bool {
        helper()
    }
}

fn kept() {}
'''


class MoveItems(unittest.TestCase):
    def test_an_item_moves_with_its_impls_docs_and_attributes_and_a_helper_fn(self):
        with tempfile.TemporaryDirectory() as d:
            src, dst = os.path.join(d, 'a.rs'), os.path.join(d, 'b.rs')
            with open(src, 'w', newline='\n') as f:
                f.write(SRC)
            sys.argv = ['move_items.py', src, dst, 'Tune', 'fn:helper']
            mi.main()
            left, moved = open(src).read(), open(dst).read()
        self.assertEqual(left, 'use x::Y;\n\n/// Kept.\npub struct Other;\n\nfn kept() {}\n')
        self.assertTrue(moved.startswith('/// The numbers.\n#[derive(Clone)]\npub struct Tune {\n'))
        self.assertIn('\n\nimpl Default for Tune {\n', moved)
        self.assertIn('\n\nfn helper() -> bool {\n    true\n}\n\nimpl Tune {\n', moved)
        self.assertEqual(sorted(l for l in (left + moved).splitlines() if l), sorted(l for l in SRC.splitlines() if l))


    def test_a_const_moves_with_its_doc(self):
        with tempfile.TemporaryDirectory() as d:
            src, dst = os.path.join(d, 'a.rs'), os.path.join(d, 'b.rs')
            with open(src, 'w', newline='\n') as f:
                f.write('/// How far.\nconst FAR_M: f32 = 20.0;\n\nfn kept() {}\n')
            sys.argv = ['move_items.py', src, dst, 'FAR_M']
            mi.main()
            self.assertEqual(open(src).read(), 'fn kept() {}\n')
            self.assertEqual(open(dst).read(), '/// How far.\nconst FAR_M: f32 = 20.0;\n')


if __name__ == '__main__':
    unittest.main()
