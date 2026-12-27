"""A generated part must exactly match its definition, including nested, typed values."""
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build_content as bc  # noqa: E402

ce = bc.own_content_edit()


def config(value):
    data = bytearray(24)
    data[:24] = ce.value_record(data, ce.append(data, b'\0'), '', ce.as_table(value))
    return data


class DerivedWeaponStats(unittest.TestCase):
    def test_tactical_rifle_keeps_every_donor_cell_except_its_recoil_overrides(self):
        folder = Path(__file__).resolve().parents[1] / 'srp-026g/scripts/content-edit'
        category, columns, rows = ce.read_stats(str(folder / 'weapon-stats.tsv'))
        donor = rows['wpn_ak_74m'].copy()
        bc.late_weapon_rows(category, columns, rows, [folder / 'weapons-stk2-config-1.json'])
        self.assertEqual(rows['wpn_ak_74m'], donor)
        self.assertEqual(rows['wpn_ak74_tactical'], dict(
            donor, first_shot='0.24', first_shot_after='0.15', top_growth='0.3', top_growth_limit='1.44'))


class DictionaryOrder(unittest.TestCase):
    def test_an_item_after_a_higher_one_is_named_with_it(self):
        def order(ids):
            return bc.dictionary_order_problems(config({'items_dict': [dict(dict_id=i, cfg_name=str(i)) for i in ids]}))
        self.assertEqual(order([12, 21, 6000]), [])
        # revision 112's: the Tikhar's rows appended after the last item
        self.assertEqual(order([12, 6000, 4510, 4511, 21]), [(4510, 6000), (21, 4511)])


class PartStats(unittest.TestCase):
    def setUp(self):
        self.spec = dict(file=ce.DICTIONARY, key='gun', base=12, reload_by_size=0.5,
                         slots=[dict(slot=7, label='mag', parts=[21])],
                         modifications=[dict(part=21, id=10001, capacity=45)])
        self.dictionary = config({
            'items_dict': [dict(dict_id=i, cfg_name=str(i)) for i in [12, 21]],
            'items_compatibility': {},
        })
        self.mods = config({'modifications': [dict(id=25)]})
        gun = config({'parameters': dict(magazine_capacity=30, reload_time=2.4, reload_empty_time=3.4)})
        bufs = {ce.DICTIONARY: self.dictionary, ce.MODIFICATIONS: self.mods, '12': gun}
        ce.part_sets({'part_sets': [self.spec]}, {}, bufs.__getitem__, bufs, {}, {}, {})
        self.world = bc.World(None)
        self.world.put(ce.DICTIONARY, self.dictionary, 'fixture')
        self.world.put(ce.MODIFICATIONS, self.mods, 'fixture')
        self.base = SimpleNamespace(archives=[], game=SimpleNamespace(
            get=lambda archives, paths: {p: bufs[p] for p in paths}))

    def check_parts(self):
        return bc.generated_part_stats([self.spec], self.base, self.world)

    def test_only_checked_ids_leave_the_ordinary_stats_table(self):
        self.assertEqual(self.check_parts(), {'10001'})

    def test_nested_reload_factor_is_a_match_value(self):
        old = bc.part_match_values(self.mods)
        ce.set_number(self.mods, 'modifications[1]/modifiers[2]/value[1]', 1.25, 1.5)
        self.assertNotEqual(bc.part_match_values(self.mods), old)
        with self.assertRaisesRegex(bc.Problem, 'part modification 10001 differs'):
            self.check_parts()

    def test_dictionary_must_match_native_capacity(self):
        ce.set_number(self.dictionary, 'srp_module_sets/gun/modifications[0]/capacity', 45, 50)
        with self.assertRaisesRegex(bc.Problem, 'dictionary differs'):
            self.check_parts()

    def test_rejects_an_undeclared_hidden_row(self):
        ce.append_entry(self.mods, 'modifications', None, 'id', dict(id=10234, srp_part=21))
        with self.assertRaisesRegex(bc.Problem, 'part modification 10234 without'):
            self.check_parts()


if __name__ == '__main__':
    unittest.main()
