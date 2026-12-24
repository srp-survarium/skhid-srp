"""The missions' Rudnya is Batteries' with what a mission needs, and no other map is touched."""
import json
import math
import struct
import sys
import unittest

import church
import depot
import make_rudnya as m
import outside

sys.path.insert(0, str(m.HERE.parents[2] / 'release'))
import build_content  # noqa: E402

ROOM = 0.6  # free ground between a crate and a place where bodies appear, m
CRATE_HALF = (0.85, 0.6)  # a crate's foot, half its length and half its depth, m
KEPT_VISUALS = 512  # the day's visuals that stay where they are, before the skeleton of the wreck by the start
STAIRS = ('render_visuals', 'collision_objects')
LANGUAGES = sorted((m.HERE.parents[1] / 'client-patches/localization').glob('*.tsv'))


def visual(name, at=0):
    return {'lib_name': name, 'position': [at, 0.0, 0.0]}


class Tilts(unittest.TestCase):
    """A thing on ground that is not level: the engine's three angles for a turn and then a tilt."""

    def same(self, one, other):
        for row, expected in zip(one, other):
            for value, wanted in zip(row, expected):
                self.assertAlmostEqual(value, wanted, places=6)

    def test_three_angles_are_x_then_y_then_z(self):
        each = depot.after(depot.after(depot.rotation(0.3, 0, 0), depot.rotation(0, -1.1, 0)), depot.rotation(0, 0, 2.0))
        self.same(depot.rotation(0.3, -1.1, 2.0), each)

    def test_the_angles_of_a_tilted_thing_turn_it_and_then_tilt_it(self):
        for turn in (0.0, math.pi / 2 + 0.06, math.pi, -2.2):
            tilted = depot.after(depot.after(depot.rotation(0, turn, 0), depot.rotation(0.05, 0, 0)),
                                 depot.rotation(0, 0, -0.07))
            self.same(depot.rotation(*depot.angles(turn, (0.05, -0.07))), tilted)

    def test_a_level_thing_keeps_its_turn_alone(self):
        self.assertEqual(depot.angles(2.5, (0, 0)), (0.0, 2.5, 0.0))

    def test_a_tilted_seat_stays_where_it_is_sat_on(self):
        level = ((-28.6, -87.42, 22.4), (-28.64, -88.4, 22.41), (-24.5, -89.5, 22.93))  # where the seats were measured
        for seat, (x, z, y) in zip(depot.seats(), level):
            self.assertEqual((seat.position[0], seat.position[2]), (x, z))
            top = depot.rotation(*seat.seen()['rotation'])[1]  # where the box's upright axis goes
            self.assertLess(math.hypot(top[0], top[2]) * outside.WRECK_BOX_TOP, 0.03)
            self.assertTrue(0 <= seat.position[1] - y <= 0.0201, seat)


class Places(unittest.TestCase):
    """A lamp of the day names its visual by its index."""
    DAY = [visual(name) for name in ('a', 'b', 'skeleton', 'c', 'lit', 'd', 'crate')]
    LAMPS = {'cap': {'visuals': {'intact0': {'index': 4}}}}

    @staticmethod
    def composed(day, leaving, new):
        matchers, coming = leaving, new
        return [v for v in day if m.placed(v) not in matchers] + coming

    def test_what_is_named_stays_at_its_index_when_a_visual_before_it_leaves(self):
        new = [visual('n1'), visual('n2')]
        matchers, coming = m.in_their_places(self.DAY, self.LAMPS, [m.placed(self.DAY[2]), m.placed(self.DAY[6])], new)
        composed = self.composed(self.DAY, matchers, coming)
        self.assertEqual([v['lib_name'] for v in composed], ['a', 'b', 'n1', 'c', 'lit', 'd', 'n2'])

    def test_nothing_comes_again_when_all_that_leaves_is_behind_the_named(self):
        leaving = [m.placed(self.DAY[6])]
        self.assertEqual(m.in_their_places(self.DAY, self.LAMPS, leaving, [visual('n')]), (leaving, [visual('n')]))

    def test_a_named_visual_cannot_leave_and_its_place_must_be_filled(self):
        for leaving, new in (([m.placed(self.DAY[4])], [visual('n')]), ([m.placed(self.DAY[2])], [])):
            with self.assertRaises(ValueError):
                m.in_their_places(self.DAY, self.LAMPS, leaving, new)


class Rows(unittest.TestCase):
    """A lamp's row names its visuals by their index: its own, its unlit glass and its loose pieces."""
    DAY = [visual(name, 1.0) for name in ('a', 'skeleton', 'b', 'shard', 'unlit', 'c')]
    LAMPS = {'pot': {'loose': {'piece0': {'index': 3}}, 'unlit': {'unlit0': {'index': 4}}}}

    def test_pieces_and_unlit_glass_keep_their_places_as_a_lamps_own_visual_does(self):
        leaving = [m.placed(self.DAY[1])]
        matchers, coming = m.in_their_places(self.DAY, self.LAMPS, leaving, [visual('n', 1.0)])
        m.check_rows(self.DAY, self.LAMPS, matchers, coming)

    def test_a_row_that_would_name_another_visual_stops_the_generator(self):
        with self.assertRaisesRegex(ValueError, 'lamp rows that name another visual: 2'):
            m.check_rows(self.DAY, self.LAMPS, [m.placed(self.DAY[1])], [visual('n', 1.0)])


class Committed(unittest.TestCase):
    """The list as it lies in the repository, against the day's visuals and lamps as the generator last read them."""

    def test_no_lamp_of_the_day_names_another_visual(self):
        m.check_list(json.loads(m.DAY.read_text(encoding='utf-8')), json.loads(m.OUTPUT.read_text(encoding='utf-8')))


class Drops(unittest.TestCase):
    """The game and the server drop by equal floats of 32 bits (`map-part`)."""
    # as they are read from a project: floats of 32 bits widened
    PROJECT = {'render_visuals': [{'lib_name': 'a', 'position': [m.layouts.f32(x) for x in (54.964, -0.000012345678, 16.32)]},
                                  {'lib_name': 'b', 'position': [m.layouts.f32(1 / 3), 0.0, 1e-7]}]}

    def test_a_written_position_reads_back_to_the_same_bits(self):
        for entry in self.PROJECT['render_visuals']:
            written = json.loads(json.dumps(m.placed(entry)))['position']
            self.assertEqual([struct.pack('f', x) for x in written], [struct.pack('f', x) for x in entry['position']])
        self.assertEqual(m.shortest(m.layouts.f32(54.964)), 54.964)

    def test_a_drop_that_matches_nothing_or_too_much_stops_the_generator(self):
        items = self.PROJECT['render_visuals']
        m.check_drops(self.PROJECT, {('render_visuals',): [m.placed(v) for v in items]})
        rounded = {'lib_name': 'b', 'position': [round(x, 4) for x in items[1]['position']]}
        for dropped in ([rounded], [{'lib_name': 'a'}, {'lib_name': 'a'}], [{'lib_name': 'c'}]):
            with self.assertRaisesRegex(ValueError, 'drops that do not match'):
                m.check_drops(self.PROJECT, {('render_visuals',): dropped})
        with self.assertRaisesRegex(ValueError, '2 items for 1 matchers'):
            m.check_drops({'render_visuals': items[:1] * 2}, {('render_visuals',): [m.placed(items[0])]})


class Rudnya(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.list = json.loads(m.OUTPUT.read_text(encoding='utf-8'))

    def new_values(self, file):
        return {e['key']: e for e in self.list['add_value'] if e['files'] == [file]}

    def part(self, action):
        return self.new_values(m.BATTERIES)[m.PART]['value']['mission'][action]

    def left(self, section):
        """The entries that leave a list for good: not those that only come again further on."""
        again = self.part('add')[section]

        def comes_again(gone):
            return any(e['lib_name'] == gone['lib_name'] and math.dist(e['position'], gone['position']) < 0.001 for e in again)

        return [e for e in self.part('drop')[section] if 'lib_name' not in e or not comes_again(e)]

    def added(self):
        add = self.part('add')
        return {section: add[section] for section in ('render_visuals', 'collision_objects', 'client_objects')}

    def test_of_the_days_project_nothing_changes_but_one_new_key(self):
        self.assertEqual(self.list['copy'], [{'files': m.CONFIG_FROM, 'from': m.CONFIG_FROM, 'to': m.CONFIG}])
        self.assertEqual(set(self.list), {'_about', 'copy', 'set', 'add_value', 'replace_string', 'add_entry'})
        self.assertEqual([(e['table'], e['key']) for e in self.list['add_value'] if m.BATTERIES in e['files']],
                         [('', m.PART)])
        changed = set()
        for action in ('set', 'add_value', 'replace_string', 'add_entry'):
            for edit in self.list[action]:
                files = edit['files'] if 'files' in edit else edit['file']
                changed.update([files] if isinstance(files, str) else files)
        self.assertEqual(changed, {m.BATTERIES, m.CONFIG, m.DICTIONARY})
        self.assertEqual([e['values']['id'] for e in self.list['add_entry']], [m.MAP_ID])
        self.assertEqual([e['to'] for e in self.list['replace_string'] if e['from'] == 'level_01/day_4'],
                         ['level_01/day_2'])

<<<<<<< HEAD
    def test_the_config_is_a_missions_with_the_carried_things_rule_for_the_tickets_one(self):
=======
    def test_the_release_reads_the_project_that_the_stairs_come_from(self):
        sources = {e['source'] for e in self.list['copy_entries']}
        self.assertTrue(sources)
        self.assertLessEqual(sources, set(build_content.edit_paths(self.list, [m.BATTERIES, m.CONFIG_FROM, *sources])))

    def test_the_config_is_a_missions_without_the_tickets_rule(self):
>>>>>>> 34c3958160 (The release reads the file that a list copies entries from)
        self.assertEqual({e['path']: e['to'] for e in self.list['set']},
                         {'mode/mode': m.MISSION_MODE, 'mode/parameters/match_time': m.MATCH_TIME,
                          'mode/parameters/wait_player_percent': 0.0, 'mode/rules[2]': m.THING_RULE})
        self.assertEqual(self.new_values(m.CONFIG)['victory_items_count'],
                         {'files': [m.CONFIG], 'table': 'mode/parameters', 'key': 'victory_items_count', 'value': 1})

    def test_its_name_and_description_are_the_missions_in_every_language(self):
        named = {e['from']: e['to'] for e in self.list['replace_string']}
        keys = {named['st_mode_04_name'], named['st_mode_04_description']}
        self.assertEqual(keys, {f'st_mode_{m.MISSION_MODE}_name', f'st_mode_{m.MISSION_MODE}_description'})
        self.assertEqual(len(LANGUAGES), 12)
        for table in LANGUAGES:
            texts = dict(line.split('\t') for line in table.read_text(encoding='utf-8').splitlines())
            for key in keys:
                self.assertTrue(texts.get(key), f'{table.name}: {key}')

    def test_both_stairs_have_three_boxes_that_stop_bodies_and_bullets(self):
        (west, east), (south, north) = m.DEPOT
        again = [(e.get('lib_name'), e['position']) for e in self.part('drop')['render_visuals']]
        boxes, solid = ([e for e in self.added()[section] if e['lib_name'].removeprefix(
            'resources/models/').split('.model/')[0] in m.STAIR_BOXES
            and west < e['position'][0] < east and south < e['position'][2] < north
            and (e['lib_name'], e['position']) not in again] for section in STAIRS)
        self.assertEqual(len(boxes), 6)
        stopping = {(c['lib_name'], tuple(c['position'])) for c in solid}
        for box in boxes:
            for kind in ('collision', 'walker_collision'):
                self.assertIn((m.model_files(box['lib_name']) + kind, tuple(box['position'])), stopping)

    def test_team_0_has_the_start_alone(self):
        dropped = [p['point_id'] for p in self.part('drop')['server_objects']['respawn_points']]
        points = self.part('add')['server_objects']['respawn_points']
        self.assertEqual([tuple(p['position']) for p in points], m.STARTS)
        self.assertEqual({p['team'] for p in points}, {0})
        # All of team 0's leave, and the four at the start keep the first ids, so they stay without a gap.
        self.assertEqual([p['point_id'] for p in points], sorted(dropped)[:len(m.STARTS)])

    def test_the_camps_radio_stands_in_the_place_of_the_lorrys_own(self):
        for section in ('render_visuals', 'collision_objects'):
            gone = [e for e in self.left(section) if m.LORRY_RADIO in e.get('lib_name', '')]
            self.assertEqual(len(gone), 1, section)
        # The sets stop bullets and bodies where their missions' points stand, and face the points' way.
        bodies = [c for c in self.part('add')['collision_objects']
                  if c['lib_name'].startswith((m.model_files(m.RADIO), m.model_files(m.RELAY)))]
        self.assertEqual(len(bodies), len(m.SETS) * len(depot.SOLID))
        for model, place, heading in m.SETS:
            with self.subTest(set=model, place=place):
                own = [c for c in bodies if c['lib_name'].startswith(m.model_files(model))
                       and math.dist(c['position'], place) < 0.01]
                self.assertEqual({(c['lib_name'].rpartition('/')[2], c['cgroup'], c['cmask']) for c in own},
                                 {('collision', 8, 16), ('walker_collision', 2, 4)})
                for body in own:
                    self.assertAlmostEqual(body['rotation'][1], -math.radians(heading), places=3)

    def test_no_base_and_no_battery_search_is_left(self):
        dropped = self.part('drop')
        gone = {o['full_name'].rpartition('/')[2] for o in dropped['client_objects']}
        self.assertLessEqual({'effect_zone', 'inv_collision_geometry', 'container_collision'}, gone)
        self.assertEqual(len(dropped['server_objects']['victory_items_containers']), 2)
        self.assertTrue(dropped['server_objects']['victory_item_spawners'])
        self.assertNotIn('victory_items_containers', self.part('add')['server_objects'])

    def test_each_crate_serves_both_teams_and_moved_whole(self):
        for folder, (place, _) in m.CRATES.items():
            with self.subTest(crate=folder):
                old, new = ([o for o in self.part(action)['client_objects'] if o['full_name'].startswith(folder)]
                            for action in ('drop', 'add'))
                self.assertEqual(sorted(o['full_name'] for o in old), sorted(o['full_name'] for o in new))
                self.assertEqual(len(new), 3)
                self.assertEqual([o['team'] for o in new if o['game_object_type'] == 'resupply_zone'], [m.BOTH_TEAMS])
                for piece in new:
                    self.assertLess(math.dist(piece['position'], place), 1.2)
        for section in STAIRS:
            others = (m.LORRY_RADIO, church.CHURCH)  # what leaves and is no crate's
            moved = [e['lib_name'] for e in self.left(section)
                     if not any(other in e['lib_name'] for other in (*others, outside.SKELETON))]
            self.assertEqual(len(moved), len(m.CRATES))  # a copy's model drops nothing
            for name, (place, _) in zip(moved, m.CRATES.values()):
                self.assertIn((name, list(place)),
                              [(e['lib_name'], [round(x, 3) for x in e['position']]) for e in self.added()[section]])

    def test_the_middle_camps_crate_is_a_whole_copy_that_names_its_own_shape(self):
        for folder, (place, _) in m.MORE_CRATES.items():
            new = [o for o in self.part('add')['client_objects'] if o['full_name'].startswith(f'{folder}/')]
            self.assertEqual(sorted(o['game_object_type'] for o in new), ['collision_geometry', 'decal', 'resupply_zone'])
            zone = next(o for o in new if o['game_object_type'] == 'resupply_zone')
            self.assertEqual(zone['team'], m.BOTH_TEAMS)
            self.assertEqual([g['name'] for g in zone['collision_geometries']],
                             [o['full_name'] for o in new if o['game_object_type'] == 'collision_geometry'])
            self.assertFalse([o for o in self.part('drop')['client_objects'] if o['full_name'].startswith(folder)])
            for section in STAIRS:
                models = [e['lib_name'] for e in self.added()[section]
                          if math.dist(e['position'], place) < 0.001 and 'container_closed' in e['lib_name']]
                self.assertEqual(len(models), 1, section)

    def test_no_body_appears_in_a_crate(self):
        for place, turn in (m.CRATES | m.MORE_CRATES).values():
            for x, y, z in m.STARTS + self.depot_points():
                if abs(y - place[1]) > 2:
                    continue
                c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
                along, across = (x - place[0]) * c + (z - place[2]) * s, (z - place[2]) * c - (x - place[0]) * s
                self.assertGreater(max(abs(along) - CRATE_HALF[0], abs(across) - CRATE_HALF[1]), ROOM)

    @staticmethod
    def depot_points():
        """Team 1's respawn points in the back room with the crate, as Batteries has them."""
        return [(-44.2, 22.36, -100.8), (-45.78, 22.33, -103.62), (-42.98, 22.36, -102.43), (-46.67, 22.46, -101.11)]

    def test_the_camps_fire_is_laid_cold_for_the_mission_to_light(self):
        added = {section: [e for e in entries if math.dist(e['position'], m.FIRE) < 0.8]
                 for section, entries in self.added().items()}
        self.assertEqual([o['game_object_type'] for o in added['client_objects']], ['light'],
                         'nothing of the map burns or sounds there; its light is a hearth\'s')
        self.assertEqual([v['lib_name'] for v in added['render_visuals']], [m.LOGS])
        self.assertEqual(sorted(c['lib_name'] for c in added['collision_objects']),
                         [f'{m.model_files(m.LOGS)}{part}' for part in ('collision', 'walker_collision')])

    def test_every_piece_of_the_depot_stops_bodies_and_bullets(self):
        solid = [(c['lib_name'].split('.model/'), c['position'], c['scale']) for c in self.added()['collision_objects']]
        poses = [depot.courier_leaf().pose(number) for number in range(depot.LEAF_POSES)]
        outdoors = [outside.wreck_box(), *outside.bank_stack(), *outside.middle_camp()]
        for piece in depot.wall() + depot.seats() + poses + [depot.dog_leaf().pose(n) for n in range(depot.LEAF_POSES)] + outdoors:
            seen = piece.seen()
            scaled = '' if piece.scale == (1.0, 1.0, 1.0) else '#' + ''.join(f'[{s:.2f}]' for s in piece.scale)
            for part in ('collision', 'walker_collision'):
                name = [f"resources/models/{seen['lib_name']}", part + scaled]
                self.assertIn((name, seen['position'], seen['scale']), solid)
            # The name of a scaled shape has two digits, so the scale may have no more.
            self.assertEqual(seen['scale'], [round(s, 2) for s in seen['scale']])

    def test_the_wall_leaves_the_doorway_alone_open(self):
        frame_c, frame_d, *sheets = depot.wall()
        front_sheets = [s for s in sheets if abs(s.turn - depot.ASKEW) < 0.1 or abs(abs(s.turn - depot.ASKEW) - math.pi) < 0.1]
        shut = sorted(self.span(sheet) for sheet in front_sheets) + [self.span(frame_c, 1.34), self.span(frame_d, 1.34)]
        shut.sort()
        # From the west outer wall to the east pillar, with zero gaps between sheets and frames.
        for before, after in zip(shut, shut[1:]):
            self.assertLess(after[0] - before[1], 0.01, (before, after))

    def test_the_game_draws_the_leaf_so_the_map_has_it_shut_in_its_frame_as_bodies_only(self):
        self.assertNotIn(depot.DOOR + 'leaf', [v['lib_name'] for v in self.added()['render_visuals']])
        shut, frame = depot.courier_leaf().pose(0), depot.wall()[0]
        x, y, z = (seen - at for seen, at in zip(shut.position, frame.position))
        # the model stands back from its origin along the leaf, so the origin lies as far past the frame's middle
        x += depot.LEAF_SET_BACK * math.sin(shut.turn)
        z -= depot.LEAF_SET_BACK * math.cos(shut.turn)
        self.assertEqual((round(x, 2), round(y - depot.SILL, 2), round(z, 2)), (0.0, 0.0, 0.0))
        self.assertAlmostEqual(shut.turn, frame.turn, places=3)

    def test_the_leaf_stands_solid_in_five_even_turns_about_one_pivot_and_only_it_is_marked_a_doors(self):
        solid = self.added()['collision_objects']
        marked = [c for c in solid if c.get('srp_door')]
        leaves = [depot.DOOR + 'leaf', *(church.model(jamb) for jamb in church.JAMBS)]
        self.assertEqual(marked, [c for c in solid if c['lib_name'].split('.model/')[0].endswith(tuple(leaves))])
        # Both depot doors (courier + dog) share the leaf model, plus the two church leaves.
        self.assertEqual(len(marked), 2 * depot.LEAF_POSES * (2 + len(church.JAMBS)))
        marked = [c for c in marked if f"/{depot.DOOR}leaf.model/" in c['lib_name']]
        self.assertEqual(len(marked), 4 * depot.LEAF_POSES)
        leaf = depot.courier_leaf()
        px, _, pz = leaf.pivot
        courier_poses = [c for c in marked[::2] if math.hypot(c['position'][0] - px, c['position'][2] - pz) < 0.7]
        self.assertEqual(len(courier_poses), depot.LEAF_POSES)
        headings = []
        for pose in courier_poses:
            x, _, z = pose['position']
            self.assertAlmostEqual(math.hypot(x - px, z - pz), depot.LEAF_ARM, places=2)
            headings.append(math.atan2(z - pz, x - px))
        turns = [(after - before) % (2 * math.pi) for before, after in zip(headings, headings[1:])]
        for turn in turns:
            self.assertAlmostEqual(turn, (math.pi / 2 - depot.AJAR) / 4, places=2)

    def test_no_pose_of_the_leaf_runs_into_the_jamb_it_hangs_on(self):
        leaf = depot.courier_leaf()
        frame = depot.wall()[0]
        jamb = -depot.LEAF_HALF_WIDE  # across the doorway from its middle, and 0.146 deep to each side
        for number in (0, depot.LEAF_POSES - 1):
            piece = leaf.pose(number)
            x, _, z = (p - f for p, f in zip(piece.position, frame.position))
            across = x * math.cos(depot.ASKEW) + z * math.sin(depot.ASKEW)
            turn = piece.turn - frame.turn
            # the corners of the leaf's hinge end, while they are in the frame's depth
            for side in (-1, 1):
                corner = (across - (depot.LEAF_HALF_WIDE + depot.LEAF_SET_BACK) * math.cos(turn)
                          + side * depot.LEAF_HALF_THICK * math.sin(turn))
                self.assertGreater(corner, jamb - 0.005, (number, side))  # an open leaf leans 4 mm into it

    def test_the_church_without_its_old_leaf_takes_the_churchs_place(self):
        dropped, added = self.part('drop'), self.added()
        self.assertIn(church.CHURCH, [v['lib_name'] for v in self.left('render_visuals')])
        self.assertIn(church.OPEN_CHURCH, [v['lib_name'] for v in added['render_visuals']])
        old = [c['lib_name'] for c in dropped['collision_objects'] if f'/{church.CHURCH}.model/' in c['lib_name']]
        new = [c['lib_name'] for c in added['collision_objects'] if f'/{church.OPEN_CHURCH}.model/' in c['lib_name']]
        self.assertEqual(new, [name.replace(church.CHURCH, church.OPEN_CHURCH) for name in old])
        self.assertEqual(len(new), len(depot.SOLID))

    def test_the_churchs_two_leaves_meet_when_shut_and_open_into_the_church(self):
        def edge(leaf, pose):
            """Where the leaf's free edge stands in a pose."""
            piece = leaf.pose(pose)
            return [2 * piece.position[axis] - leaf.pivot[axis] for axis in (0, 2)]

        def out(x, z):
            return (x - church.MIDDLE[0]) * church.OUT[0] + (z - church.MIDDLE[1]) * church.OUT[1]

        left, right = church.leaves()
        self.assertLess(math.dist(edge(left, 0), edge(right, 0)), 0.01)
        for leaf in (left, right):
            self.assertAlmostEqual(out(*edge(leaf, 0)), church.PLANE, places=3)
            self.assertAlmostEqual(out(*edge(leaf, depot.LEAF_POSES - 1)), church.PLANE - 2 * leaf.arm, places=3)

    def test_the_churchs_leaves_turn_past_their_jambs_and_not_through_them(self):
        for jamb in church.JAMBS:
            furthest = max(jamb.face, key=lambda point: -jamb.side * point[1])[1]
            self.assertGreaterEqual((jamb.pivot - furthest) * jamb.side, church.THICK / 2 - 0.005, jamb.name)

    @staticmethod
    def span(piece, width=None):
        """From where to where a piece reaches across the depot."""
        x, _, z = (p - o for p, o in zip(piece.position, depot.ORIGIN))
        middle = x * math.cos(depot.ASKEW) + z * math.sin(depot.ASKEW)
        if width:
            edges = -width / 2, width / 2
        else:
            edges = {depot.SHEET: depot.SHEET_EDGES, depot.STRIP: (-0.14, 0.14)}[piece.model]
            if abs(piece.turn - depot.ASKEW) > 1:  # turned round
                edges = -edges[1], -edges[0]
        return tuple(middle + edge * piece.scale[0] for edge in edges)

    def test_no_broken_corner_of_a_sheet_is_open_to_look_through(self):
        frame_c, frame_d, *pieces = depot.wall()
        sheets = [piece for piece in pieces if piece.model == depot.SHEET
                  and (abs(piece.turn - depot.ASKEW) < 0.1 or abs(abs(piece.turn - depot.ASKEW) - math.pi) < 0.1)]
        whole, corners = [self.span(frame_c, 1.34), self.span(frame_d, 1.34)], []
        for sheet in sheets:
            left, right = self.span(sheet)
            wide = depot.SHEET_CORNER * sheet.scale[0]
            turned = abs(sheet.turn - depot.ASKEW) > 1
            corners.append((right - wide, right) if turned else (left, left + wide))
            whole.append((left, right - wide) if turned else (left + wide, right))
        for start, end in corners:
            in_the_outer_wall = end <= depot.ROOM_SPAN[0] or start >= depot.ROOM_SPAN[1]
            self.assertTrue(in_the_outer_wall or any(a <= start and end <= b for a, b in whole), (start, end))

    def test_a_bullet_that_breaks_a_lantern_puts_out_its_own_glass_and_flame(self):
        seen = self.added()['render_visuals']
        flames = {o['full_name']: o for o in self.added()['client_objects'] if o['lib_name'] == 'fx/lights/oil_lamp'}
        rows = self.part('add')['srp_lamps']['lamps']
        self.assertEqual(set(rows), set(depot.LANTERNS) | set(depot.ELECTRIC_LAMPS))
        for name in depot.LANTERNS:
            row = rows[name]
            glass = seen[row['visuals']['intact0']['index'] - KEPT_VISUALS]
            self.assertEqual(glass['lib_name'], f'{depot.LANTERN}_glass_emit')
            unlit = seen[row['unlit']['unlit0']['index'] - KEPT_VISUALS]
            self.assertEqual(unlit['lib_name'], depot.UNLIT_GLASS)
            self.assertEqual(unlit['position'], glass['position'])
            flame = row['particles']['particle0']
            self.assertEqual(flames[flame['name']]['position'], [flame[axis] for axis in 'xyz'])
            for place in (glass['position'], [flame[axis] for axis in 'xyz']):
                for at, axis in zip(place, 'xyz'):
                    self.assertTrue(row[f'min_{axis}'] - 0.001 <= at <= row[f'max_{axis}'], (name, axis))
        for name, (mount, kind, _rot, bulb, _reach) in depot.ELECTRIC_LAMPS.items():
            row = rows[name]
            unlit = seen[row['unlit']['unlit0']['index'] - KEPT_VISUALS]
            if kind == 'pendant':
                self.assertEqual(seen[row['visuals']['intact0']['index'] - KEPT_VISUALS]['lib_name'], depot.ELECTRIC_INTACT)
                self.assertEqual(seen[row['visuals']['broken0']['index'] - KEPT_VISUALS]['lib_name'], depot.ELECTRIC_BROKEN)
                self.assertEqual(unlit['lib_name'], depot.ELECTRIC_BROKEN)
            else:
                self.assertEqual(seen[row['visuals']['intact0']['index'] - KEPT_VISUALS]['lib_name'], depot.WALL_SCONCE_BODY)
                self.assertEqual(seen[row['visuals']['intact1']['index'] - KEPT_VISUALS]['lib_name'], depot.WALL_SCONCE_GLASS)
                self.assertEqual(seen[row['visuals']['broken0']['index'] - KEPT_VISUALS]['lib_name'], depot.WALL_SCONCE_BROKEN)
                self.assertEqual(unlit['lib_name'], depot.WALL_SCONCE_BODY)
            self.assertEqual(unlit['position'], list(mount))
            self.assertEqual(seen[row['visuals']['intact0']['index'] - KEPT_VISUALS]['position'], list(mount))
            l0 = row['lights']['light0']
            self.assertEqual([l0['x'], l0['y'], l0['z']], list(bulb))

    def test_each_fires_light_is_a_hearths_for_the_game_to_draw_while_that_fire_burns(self):
        rows = self.part('add')['srp_lamps']['hearths']
        lights = [o for o in self.added()['client_objects']
                  if o.get('game_object_type') == 'light' and o['full_name'].endswith('/fire_light')]
        self.assertEqual([list(row['lights'].values()) for row in rows.values()],
                         [[dict(zip('xyz', light['position']))] for light in lights])
        self.assertEqual(list(rows), [m.HEARTH, m.MIDDLE_HEARTH])
        for light, fire in zip(lights, (m.FIRE, outside.FIRE)):
            self.assertLess(math.dist(light['position'], fire), 1, 'over its fire')
            self.assertEqual((light['color'][0], light['range'], light['intensity'], light['is_cast_shadow']),
                             (1.0, 6.0, 3.0, 0))

    def test_the_middle_camps_things_stand_under_what_lies_on_them(self):
        barrel, _, _, note_crate, radio_crate, _ = outside.middle_camp()
        self.assertEqual((barrel.position[0], barrel.position[2]), (outside.FIRE[0], outside.FIRE[2]))
        (x, _, z), = [place for model, place, _ in m.SETS if model == m.RADIO and place[0] > 0]  # the camp's radio
        for crate, (x, z) in ((note_crate, (25.7, -71.8)), (radio_crate, (x, z))):
            across = x - crate.position[0] - outside.CRATE_TOP[0], z - crate.position[2] - outside.CRATE_TOP[1]
            self.assertLess(math.hypot(*across), 0.2)

    def test_the_skeleton_by_the_start_is_gone_with_its_bodies(self):
        for section in ('render_visuals', 'collision_objects'):
            self.assertEqual([e['position'][0] > 0 for e in self.left(section) if outside.SKELETON in e['lib_name']],
                             [True] * (1 if section == 'render_visuals' else len(depot.SOLID)))
            self.assertFalse([e for e in self.added()[section] if outside.SKELETON in e['lib_name']
                              and math.dist(e['position'], outside.SKELETON_AT) < 0.5])

    def test_the_lantern_by_the_wreck_stands_on_its_box(self):
        self.assertAlmostEqual(depot.LANTERNS['lantern_car'][1], outside.WRECK_BOX[1] + outside.WRECK_BOX_TOP, places=2)

    def test_the_crates_of_the_bank_stand_on_one_another_from_under_the_ground_to_the_top(self):
        crates = outside.bank_stack()
        feet = [crate.position[1] for crate in crates]
        self.assertAlmostEqual(feet[-1] + outside.AMMO_CRATE_HIGH, outside.BANK_STACK_TOP, places=3)
        for lower, upper in zip(feet, feet[1:]):
            self.assertAlmostEqual(upper - lower, outside.AMMO_CRATE_HIGH, places=3)
        self.assertLess(feet[0], 15.48)  # the lowest ground under them
        # One scale on every axis: the collision's box is turned within the model.
        self.assertEqual({crate.scale for crate in crates}, {(outside.AMMO_CRATE_SCALE,) * 3})

    def test_the_bag_on_the_table_is_the_missions_own_scenery_and_not_the_maps(self):
        # It is opened in the story, so the mission switches it; a bag of the map's would stand through both.
        for section in ('render_visuals', 'collision_objects'):
            self.assertFalse([v for v in self.added()[section] if 'goggles' in v['lib_name']])

    def test_the_days_environment_has_the_moons_and_the_stars_textures_for_a_missions_night(self):
        dropped = [o for o in self.part('drop')['client_objects'] if o['full_name'] == m.ENVIRONMENT]
        self.assertEqual(len(dropped), 1)
        environment = [o for o in self.added()['client_objects'] if o['full_name'] == m.ENVIRONMENT]
        self.assertEqual(len(environment), 1)
        self.assertEqual({key: environment[0]['properties'][key] for key in m.NIGHT_SKY}, m.NIGHT_SKY)

    def test_the_days_sounds_and_flies_leave_and_each_day_bed_gives_way_to_a_nights(self):
        sound = lambda name, layer, heard: {'full_name': name, 'game_object_type': 'object_sound', 'layer': layer,
                                            'sound_name': heard}
        objects = [sound('cicadas', 'day', 'scapes/creatures/cicadas'), sound('buzz', 'default', m.FLY_SOUND),
                   sound('wolf', 'default', 'scapes/creatures/wolves'),
                   {'full_name': 'flies', 'game_object_type': 'particle', 'lib_name': m.FLIES}]
        rooms = {'rudnya_outdoor': {'ambient_sound': f'{m.DAY_BEDS}outdoor'},
                 'house': {'ambient_sound': f'{m.DAY_BEDS}houses'}, 'hall': {}}
        left, beds = m.night_quiet({'client_objects': objects, 'srp_sound_environments': {'environments': rooms}})
        self.assertEqual([o['full_name'] for o in left[('client_objects',)]], ['cicadas', 'buzz', 'flies'])
        self.assertEqual({path[2]: value for path, value in beds.items() if path[3] == 'ambient_sound'},
                         {'rudnya_outdoor': m.NIGHT_BEDS['rudnya_outdoor'], 'house': m.INDOOR_NIGHT_BED})

    def test_the_list_drops_the_days_sounds_and_gives_four_rooms_a_nights_bed(self):
        gone = [o['full_name'] for o in self.part('drop')['client_objects']]
        self.assertEqual(sum(name.startswith(('sounds/day/', 'sounds/fly_', 'fx/fly')) for name in gone), 18)
        rooms = self.part('add')['srp_sound_environments']['environments']
        self.assertEqual(len(rooms), 4)
        for room in rooms.values():
            self.assertIn('/wind_bed_', room['ambient_sound'])

    def test_who_sits_by_the_fire_is_near_it_and_does_not_burn(self):
        for seat in depot.seats():
            self.assertTrue(1.5 < math.dist(seat.position, m.FIRE) < 3, seat)


def visual(name, at=0):
    return {'lib_name': name, 'position': [at, 0.0, 0.0]}


class Places(unittest.TestCase):
    """A lamp of the day names its visual by its index."""
    DAY = [visual(name) for name in ('a', 'b', 'skeleton', 'c', 'lit', 'd', 'crate')]
    LAMPS = {'cap': {'visuals': {'intact0': {'index': 4}}}}

    @staticmethod
    def composed(day, leaving, new):
        matchers, coming = leaving, new
        return [v for v in day if m.placed(v) not in matchers] + coming

    def test_what_is_named_stays_at_its_index_when_a_visual_before_it_leaves(self):
        new = [visual('n1'), visual('n2')]
        matchers, coming = m.in_their_places(self.DAY, self.LAMPS, [m.placed(self.DAY[2]), m.placed(self.DAY[6])], new)
        composed = self.composed(self.DAY, matchers, coming)
        self.assertEqual([v['lib_name'] for v in composed], ['a', 'b', 'n1', 'c', 'lit', 'd', 'n2'])

    def test_nothing_comes_again_when_all_that_leaves_is_behind_the_named(self):
        leaving = [m.placed(self.DAY[6])]
        self.assertEqual(m.in_their_places(self.DAY, self.LAMPS, leaving, [visual('n')]), (leaving, [visual('n')]))

    def test_a_named_visual_cannot_leave_and_its_place_must_be_filled(self):
        for leaving, new in (([m.placed(self.DAY[4])], [visual('n')]), ([m.placed(self.DAY[2])], [])):
            with self.assertRaises(ValueError):
                m.in_their_places(self.DAY, self.LAMPS, leaving, new)


class Rows(unittest.TestCase):
    """A lamp's row names its visuals by their index: its own, its unlit glass and its loose pieces."""
    DAY = [visual(name, 1.0) for name in ('a', 'skeleton', 'b', 'shard', 'unlit', 'c')]
    LAMPS = {'pot': {'loose': {'piece0': {'index': 3}}, 'unlit': {'unlit0': {'index': 4}}}}

    def test_pieces_and_unlit_glass_keep_their_places_as_a_lamps_own_visual_does(self):
        leaving = [m.placed(self.DAY[1])]
        matchers, coming = m.in_their_places(self.DAY, self.LAMPS, leaving, [visual('n', 1.0)])
        m.check_rows(self.DAY, self.LAMPS, matchers, coming)

    def test_a_row_that_would_name_another_visual_stops_the_generator(self):
        with self.assertRaisesRegex(ValueError, 'lamp rows that name another visual: 2'):
            m.check_rows(self.DAY, self.LAMPS, [m.placed(self.DAY[1])], [visual('n', 1.0)])


class Committed(unittest.TestCase):
    """The list as it lies in the repository, against the day's visuals and lamps as the generator last read them."""

    def test_no_lamp_of_the_day_names_another_visual(self):
        m.check_list(json.loads(m.DAY.read_text(encoding='utf-8')), json.loads(m.OUTPUT.read_text(encoding='utf-8')))


class Drops(unittest.TestCase):
    """The game and the server drop by equal floats of 32 bits (`map-part`)."""
    # as they are read from a project: floats of 32 bits widened
    PROJECT = {'render_visuals': [{'lib_name': 'a', 'position': [m.layouts.f32(x) for x in (54.964, -0.000012345678, 16.32)]},
                                  {'lib_name': 'b', 'position': [m.layouts.f32(1 / 3), 0.0, 1e-7]}]}

    def test_a_written_position_reads_back_to_the_same_bits(self):
        for entry in self.PROJECT['render_visuals']:
            written = json.loads(json.dumps(m.placed(entry)))['position']
            self.assertEqual([struct.pack('f', x) for x in written], [struct.pack('f', x) for x in entry['position']])
        self.assertEqual(m.shortest(m.layouts.f32(54.964)), 54.964)

    def test_a_drop_that_matches_nothing_or_too_much_stops_the_generator(self):
        items = self.PROJECT['render_visuals']
        m.check_drops(self.PROJECT, {('render_visuals',): [m.placed(v) for v in items]})
        rounded = {'lib_name': 'b', 'position': [round(x, 4) for x in items[1]['position']]}
        for dropped in ([rounded], [{'lib_name': 'a'}, {'lib_name': 'a'}], [{'lib_name': 'c'}]):
            with self.assertRaisesRegex(ValueError, 'drops that do not match'):
                m.check_drops(self.PROJECT, {('render_visuals',): dropped})
        with self.assertRaisesRegex(ValueError, '2 items for 1 matchers'):
            m.check_drops({'render_visuals': items[:1] * 2}, {('render_visuals',): [m.placed(items[0])]})


if __name__ == '__main__':
    unittest.main()
