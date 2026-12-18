"""A compatible part changes the one weapon through a hidden modification."""
import json
from pathlib import Path
import unittest

import content_edit as ce
from test_content_edit import config, value


class PartSets(unittest.TestCase):
    def test_published_ids_and_legacy_links(self):
        path = Path(__file__).with_name('weapon-parts-config-1.json')
        seen, legacy = set(), set()
        for spec in json.loads(path.read_text())['part_sets']:
            slots = {part: s['slot'] for s in spec['slots'] for part in s['parts']}
            self.assertLessEqual(len(spec['slots']), 5)
            self.assertCountEqual([m['part'] for m in spec['modifications']], slots.keys())
            for link in spec['modifications']:
                self.assertNotIn(link['id'], seen)
                seen.add(link['id'])
            for old in spec['legacy']:
                self.assertNotIn(old['id'], legacy)
                legacy.add(old['id'])
                self.assertEqual(len(old['parts']), len({slots[p] for p in old['parts']}))
        self.assertEqual(legacy, set(range(3501, 3854)))

    def test_one_modification_per_link_no_new_dictionary_items_or_configs(self):
        spec = dict(file=ce.DICTIONARY, key='gun', base=12,
                    slots=[dict(slot=7, label='mag', parts=[21, 22]), dict(slot=11, label='forend', parts=[23])],
                    modifications=[dict(part=21, id=10001, capacity=45), dict(part=22, id=10002, capacity=30),
                                   dict(part=23, id=10003)],
                    reload_by_size=0.5, legacy=[dict(id=3501, parts=[21, 23])])
        d = config({'items_dict': [dict(dict_id=i, cfg_name=str(i)) for i in [12, 21, 22, 23]],
                    'items_compatibility': {'old': dict(first_item=12, second_item=23)}})
        mods = config({'modifications': [dict(id=25)]})
        base = config({'parameters': dict(magazine_capacity=30, reload_time=2.4, reload_empty_time=3.4)})
        bufs = {ce.DICTIONARY: d, ce.MODIFICATIONS: mods, '12': base}
        original = bytes(base)
        clips = {}
        ce.part_sets({'part_sets': [spec]}, {}, bufs.__getitem__, bufs, {}, {}, clips)
        self.assertEqual(set(bufs), {ce.DICTIONARY, ce.MODIFICATIONS, '12'})
        self.assertEqual(bytes(base), original)
        self.assertEqual(clips, {})
        self.assertEqual(len(ce.children(d, ce.find(d, 'items_dict'))), 4)
        self.assertEqual(len(ce.children(d, ce.find(d, 'items_compatibility'))), 3)
        prefix = 'srp_module_sets/gun/'
        self.assertEqual(value(d, prefix + 'legacy[0]/parts[1]'), 23)
        for i, link in enumerate(spec['modifications']):
            fit = prefix + f'modifications[{i}]/'
            row = f'modifications[{i + 1}]/'
            self.assertEqual(value(mods, row + 'srp_part'), link['part'])
            self.assertEqual(value(mods, row + 'srp_base'), 12)
            self.assertEqual(value(mods, row + 'id'), value(d, fit + 'id'))
            self.assertEqual(value(mods, row + 'drop_weight'), 0)
            self.assertEqual(value(mods, row + 'modifiers[0]/value[1]'), link['part'])
            if i == 0:
                self.assertEqual(value(d, fit + 'capacity'), 45)
                self.assertAlmostEqual(value(d, fit + 'reload_time'), 3)
                self.assertAlmostEqual(value(d, fit + 'reload_empty_time'), 4.25)
                self.assertEqual(value(mods, row + 'modifiers[1]/value'), 45)
                self.assertEqual(value(mods, row + 'modifiers[2]/value[0]'), 'srp_reload_factor')
                self.assertEqual(value(mods, row + 'modifiers[2]/value[1]'), 1.25)
            else:
                self.assertEqual(len(ce.children(mods, ce.find(mods, row + 'modifiers'))), 1)

    def test_magazine_clips_use_integer_path_components(self):
        base = config({'parameters': dict(magazine_capacity=30, reload_time=2.4, reload_empty_time=3.4),
                       'states': {'reload': {'user_animations': ['hand'] * 8, 'animations': ['item'] * 2}}})
        link = dict(id=9990, part=2682, paired=True, reload_time=2.0, reload_empty_time=3.2,
                    clips=dict(hands=['a', 'b', 'c', 'd'], item=['x', 'y']))
        fit, row = ce.part_modification({'base': 2296}, {'slot': 7, 'label': 'paired'}, link, base, {}, {})
        self.assertEqual(fit['capacity'], 30)
        paths = {tuple(m['path']): m['value'] for m in row['modifiers'] if m['type'] == 0}
        self.assertEqual(len(paths), 10)
        self.assertEqual(paths['states', 'reload', 'user_animations', 7], 'resources/d')
        self.assertEqual(paths['states', 'reload', 'animations', 0], 'resources/x')
