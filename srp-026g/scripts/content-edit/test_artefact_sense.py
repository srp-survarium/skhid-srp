"""The skill's distant birth must clear the game's voice threshold (#4204)."""
import json
from pathlib import Path
import unittest


class SenseOfNature(unittest.TestCase):
    def test_pack_owns_recordings_rms_and_playback_options(self):
        edits = json.loads(Path(__file__).with_name('artefact-sense-1.json').read_text())
        copies = [op for op in edits['copy'] if op['to'] == 'sounds/single/artefacts/sense/']
        self.assertEqual(copies, [])
        sources = {op['to'] for op in edits['replace_string'] if op['to'].startswith('artefacts/sense/')}
        self.assertEqual(sources, {'artefacts/sense/artefact_appear_' + suffix
                                   for suffix in ('01', '02', 'distant_01', 'distant_02')})

    def test_gain_through_the_distant_layer(self):
        edits = json.loads(Path(__file__).with_name('artefact-sense-1.json').read_text())
        layers = {edit['path'].split('/')[-2]: edit['to'] for edit in edits['set']
                  if edit['path'].endswith('/max_distance')}
        self.assertEqual(layers, {'sound_items[0]': 37.5, 'sound_items[1]': 75})
        volume = {edit['path']: edit['to'] for edit in edits['set_vector']
                  if edit['file'] == 'sounds/spl/artefact_sense.spl' and edit['path'].startswith('volume/')}
        # With horizontal tangents the native Hermite segments are monotone between keys.
        # Keep a margin above 0.01 even with the much quieter distant samples.
        previous = volume['volume/key4/position']
        for i in range(5, 11):
            key = 'volume/key%d/' % i
            x, gain = volume[key + 'position']
            self.assertGreater(x, previous[0])
            self.assertLess(gain, previous[1])
            for side in ('left_tangent', 'right_tangent'):
                self.assertEqual(volume[key + side][1], gain)
            if i < 10:
                self.assertGreaterEqual(gain, .15)
            previous = (x, gain)
        self.assertEqual(volume['volume/key9/position'][0], 74)
        self.assertEqual(previous, (75, 0))
