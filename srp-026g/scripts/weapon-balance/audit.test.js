'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const E = require('../damage-calc/engine.js');
const A = require('./audit.js');
const root = path.resolve(__dirname, '../content-edit');
const stats = A.table(path.join(root, 'weapon-stats.tsv'));
const ammos = A.table(path.join(root, 'ammo.tsv'));
const armour = A.table(path.join(root, 'armor.tsv'));
const results = A.run(path.join(root, 'weapon-stats.tsv'));

test('Zubr wears the strongest armour roll on its own armour, with a separate helmet', () => {
  const mods = A.table(path.join(root, 'modifications.tsv'));
  const strongest = Math.max(...Object.values(mods).filter(m => m.kind === 'armor' && m.op === 1).map(m => m.value));
  assert.equal(mods['1004'].value, strongest);
  const target = A.target().armour;
  assert.equal(target.front.ranged, armour['torso/renesanse_torso_6'].armor + strongest);
  assert.equal(target.brain.ranged, armour['helmet/renesanse_helmet_6'].armor + strongest);
});
test('shots never fall with distance; TTK only within one magazine, at the chambering interval', () => {
  assert.equal(results.length, A.WEAPONS.length * A.DISTANCES.length * 2);
  for (const r of results) {
    const s = stats[r.weapon];
    assert.equal(r.interval, Math.max(60 / s.rpm, s.chamber ?? 0));
    assert.equal(r.ttk, r.shots <= r.magazine ? (r.shots - 1) * r.interval : Infinity);
    assert.equal(r.kills, Math.floor(r.magazine / r.shots));
    assert.ok(r.kills_half_accuracy <= r.kills);
    if (r.half_pellets_shots !== null) assert.ok(r.half_pellets_shots >= r.shots);
    const nearer = results.find(n => n.weapon === r.weapon && n.part === r.part
      && n.distance === A.DISTANCES[A.DISTANCES.indexOf(r.distance) - 1]);
    if (nearer) assert.ok(r.shots >= nearer.shots, `${r.weapon} ${r.part} ${r.distance} m`);
  }
});
test('a one-shot kill starts at zero; a round beyond drag lifetime never arrives', () => {
  assert.equal(A.firingTime(stats.wpn_svu_a, 1), 0);
  const r = A.evaluate(stats.wpn_mp5a1, A.ammo(ammos.ammo_9x19p_7n31, 'ammo_9x19p_7n31'), 1000, 'front');
  assert.equal(r.shots, Infinity);
  assert.equal(r.kills, 0);
});

test('lower-band copies keep their base damage and level', () => {
  for (const {name, like} of Object.values(items)) {
    const copy = stats[`wpn_${name}`];
    if (!like || !copy || copy.level < 1 || copy.level > 10) continue;
    const base = stats[`wpn_${like}`];
    assert.equal(copy.level, base.level, name);
    assert.equal(copy.damage, base.damage, name);
  }
});

// Start with the site's released roster. Apply new dictionary pairs before the
// next site snapshot, following gen_calc_data.py's cheapest-first rule.
const page = fs.readFileSync(path.resolve(__dirname, '../../servers/web-server/damage/calc.js'), 'utf8');
const data = JSON.parse(page.match(/^const DATA = (.+);$/m)[1]);
const items = A.table(path.join(root, 'items.tsv'));
const ammoKey = name => name === 'ammo_9x19_7n21' ? 'ammo_9x19p_7n21' : name;
const price = Object.fromEntries(Object.values(items).map(item => [ammoKey(item.name), item.base_cost]));
const additions = require('../content-edit/ammo-levels-1.json');
for (const {like, values} of additions.add_entry) {
  assert.equal(items[values.dict_id].name, values.name);
  assert.equal(items[values.dict_id].base_cost, values.base_cost);
  const original = items[like.dict_id].name;
  assert.ok(additions.copy.some(c => c.from.endsWith('/' + original + '.options') && c.to === values.cfg_name));
  // The new item inherits the source's drag and lifetime until the next site build.
  data.ammo[values.name] ??= data.ammo[original];
}
for (const edit of additions.add_value) {
  assert.equal(edit.table, 'items_compatibility');
  const key = 'wpn_' + items[edit.value.first_item].name;
  const round = ammoKey(items[edit.value.second_item].name);
  const choices = data.compat[key];
  if (!choices.includes(round)) choices.push(round);
  choices.sort((a, b) => price[a] - price[b] || a.localeCompare(b));
  data.default_ammo[key] = choices[0];
}
const SIDEARM = 17;

function median(values) {
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return (sorted[mid] + sorted[sorted.length - 1 - mid]) / 2;
}
const mean = values => values.reduce((a, b) => a + b, 0) / values.length;
const ms = seconds => Math.round(1000 * seconds);

function band(low, high) {
  const inBand = item => low <= item.level && item.level <= high;
  function targets(slot) {
    return Object.keys(data.armour).filter(k => data.armour[k].slot === slot && !data.armour[k].premium)
      .map(k => armour[slot + '/' + k.replace(/_exo_(suit|helmet)$/, '_exo_026')])
      .filter(inBand).map(piece => {
        const zones = slot === 'torso'
          ? {front:{ranged:piece.armor}, back:{ranged:piece.back}, left_forearm:{ranged:piece.arms}}
          : {brain:{ranged:piece.armor}};
        return {piece, target:E.makeTarget({body:data.body, armour:zones})};
      });
  }
  const vests = targets('torso'), helmets = targets('helmet');
  assert.ok(vests.length && helmets.length);
  // Compare the starters to low-band peers, but exclude them from pacing.
  return Object.keys(data.weapons).filter(k => inBand(stats[k]) || (low === 1 && stats[k].level === 0)).map(key => {
    const w = stats[key], round = data.default_ammo[key];
    const ammo = A.ammo(ammos[round], round, data.ammo);
    const front = {}, vestHits = {};
    for (const distance of [10, 20, 40, 70]) {
      const hits = part => vests.map(({piece, target}) => ({
        piece, zone:part, ...A.evaluate(w, ammo, distance, part, null, target),
      }));
      front[distance] = hits('front');
      // One sample per distinct vest zone. The left and right forearms share a rating.
      vestHits[distance] = [...front[distance], ...hits('back'), ...hits('left_forearm')];
    }
    const head = helmets.map(({target}) => A.evaluate(w, ammo, 20, 'brain', null, target));
    return {key, w, category:data.weapons[key].category, front, vestHits, head};
  });
}
const bands = [band(1, 6), band(7, 10), band(11, 15)];
const times = hits => hits.map(hit => hit.ttk);

test('each level has its own sidearms and each works against that level’s armour', t => {
  const pools = [
    ['colt_m1911', 'fort_17', 'pm', 'tt_33'],
    ['aps', 'cz_75', 'magnum', 'mp443'],
    ['beretta93r', 'glock_17', 'mauser_m712'],
  ];
  for (const [i, rows] of bands.entries()) {
    const pistols = rows.filter(r => r.category === SIDEARM);
    assert.deepEqual(pistols.map(r => r.key.slice(4)).sort(), pools[i]);
    for (const {key, w, front, head} of pistols) {
      assert.equal(w.level, w.mm_level, key);
      const scores = [front[10], front[20], front[40], head];
      const medians = scores.map(hits => ms(median(times(hits))));
      t.diagnostic([i + 1, key, 'median ms at 10/20/40 and helmet at 20', ...medians].join(' '));
      assert.ok(front[20].every(hit => hit.shots <= w.magazine), key);
    }
  }
});

const playLevel = grade => grade <= 6 ? 1 : grade <= 10 ? 2 : 3;

function loadedLevel(key, round) {
  return playLevel(Math.max(stats[key].mm_level, ammos[round].mm_level));
}

test('Army has the level 1 top chest and back at once, with 0.21d\'s 0.50 and the exposed forearms', () => {
  const name = 'torso/renesanse_torso_1';
  const army = armour[name];
  assert.equal(playLevel(army.mm_level), 1);
  assert.deepEqual([army.armor, army.back, army.arms], [0.5, 0.5, 0.01]);
  for (const [other, piece] of Object.entries(armour)) {
    if (other !== name && other.startsWith('torso/') && playLevel(piece.mm_level) === 1) {
      // The chest specialist (Corsair) ties its chest, the back one (Hunter jacket) its back.
      assert.ok(army.armor >= piece.armor && army.back >= piece.back, other);
      assert.ok(army.armor > piece.armor || army.back > piece.back, other);
    }
  }
});

test('each level has distinct vest choices for chest and back protection', () => {
  for (const [i, [chest, back]] of [
    ['blackmarket_torso_3', 'edge_torso_8'],
    ['renesanse_torso_3', 'scavenger_torso_7'],
    ['scavenger_torso_10', 'edge_torso_4'],
  ].entries()) {
    const strongFront = armour['torso/' + chest], strongBack = armour['torso/' + back];
    assert.equal(playLevel(strongFront.mm_level), i + 1);
    assert.equal(playLevel(strongBack.mm_level), i + 1);
    assert.ok(strongFront.armor > strongFront.back && strongFront.back > strongFront.arms);
    assert.ok(strongBack.back > strongBack.armor);
    // Compare the same opponents in each zone. Each advantage should change
    // the number of hits in at least one matchup with the standard gear.
    const encounters = bands[i].filter(r => r.category !== SIDEARM && r.w.level);
    const protectsBetter = (zone, stronger, weaker) => encounters.some(({vestHits}) => {
      const shots = piece => vestHits[20].find(hit => hit.piece === piece && hit.zone === zone).shots;
      return shots(stronger) > shots(weaker);
    });
    assert.ok(protectsBetter('front', strongFront, strongBack), chest);
    assert.ok(protectsBetter('back', strongBack, strongFront), back);
    assert.ok(protectsBetter('left_forearm', strongBack, strongFront), chest);
  }
});

test('Vityaz and MP5 have a choice at each equipment level', () => {
  for (const key of ['wpn_vityaz', 'wpn_mp5a1']) {
    assert.deepEqual(data.compat[key], ['ammo_9x19p_para', 'ammo_9x19p_7n21', 'ammo_9x19p_7n31']);
    assert.deepEqual(data.compat[key].map(round => loadedLevel(key, round)), [1, 2, 3], key);
  }
});

test('level upgrades and alternatives for loaded kits', () => {
  for (const [key, expected] of [
    ['wpn_akmn', [1, 2]],
    ['wpn_fn_fnc', [2, 3]],
    ['wpn_ump45', [2, 3]],
    ['wpn_rpd', [2, 3]],
    ['wpn_pp2000', [2, 3]],
    ['wpn_ak_74n', [2, 2, 3]],
    ['wpn_cz_75', [2, 2, 3]],
    ['wpn_mp443', [2, 2, 3]],
    ['wpn_sks', [1, 2]],
    ['wpn_ots14', [3, 3, 3]],
    ['wpn_vssk', [3, 3]],
  ]) {
    assert.deepEqual(data.compat[key].map(round => loadedLevel(key, round)).sort(), expected, key);
  }
});

test('each weapon-only upgrade belongs to its weapon alone and leaves its standard round the default', () => {
  for (const [key, standard, special] of [
    ['wpn_fn_fnc', 'ammo_5.56x45', 'ammo_5.56x45_fnc'],
    ['wpn_ump45', 'ammo_45acp', 'ammo_45acp_p'],
    ['wpn_rpd', 'ammo_7.62x39_m', 'ammo_7.62x39_m_7n23'],
  ]) {
    assert.equal(data.default_ammo[key], standard);
    assert.deepEqual(Object.keys(data.compat).filter(k => data.compat[k].includes(special)), [key]);
    assert.ok(ammos[special].damage >= ammos[standard].damage, special);
    assert.ok(ammos[special].pierce > ammos[standard].pierce, special);
  }
});

test('each changed range and minimum damage factor has a matching lobby card property', () => {
  const cards = require('../content-edit/ammo-cards-1.json').add_entry;
  for (const [key, round] of Object.entries(ammos)) {
    assert.equal(round.near_k, round.far_k, key + ' needs one range factor for the card');
    for (const [id, factor] of [[164, round.near_k], [176, round.far_damage_k]]) {
      if (factor === 1) continue;
      assert.ok(cards.some(row => row.files.endsWith('/' + key + '.options') && row.values.prop_id === id),
        [key, 'missing property', id].join(' '));
    }
  }
});

test('standard ammo fits the base level and an upgrade costs a level or has a tradeoff', t => {
  let pairs = 0, same = 0;
  for (const [key, choices] of Object.entries(data.compat)) {
    const w = stats[key];
    const level = round => loadedLevel(key, round);
    assert.equal(level(data.default_ammo[key]), playLevel(w.level), key);
    // Compare 1 and 3 directly too, provided this weapon also offers level 2.
    const levels = new Set(choices.map(level));
    assert.equal(levels.size, Math.max(...levels) - Math.min(...levels) + 1, key + ' skips a level');
    for (const [index, a] of choices.entries()) {
      assert.equal(ammos[a].level, ammos[a].mm_level, a);
      for (const b of choices.slice(index + 1)) {
        ++pairs;
        const higher = Math.max(level(a), level(b));
        if (level(a) === level(b)) {
          ++same;
          // Different pellet patterns and time between shots are distinct mechanics.
          if (ammos[a].pellets !== ammos[b].pellets || ammos[a].chamber_k !== ammos[b].chamber_k) continue;
        }
        const protection = [0, ...Object.values(armour)
          .filter(p => playLevel(p.level) === higher && p.armor > 0).map(p => p.armor)];
        const score = round => {
          const ammo = A.ammo(ammos[round], round, data.ammo);
          return [5, 15, 25, 40, 70, 100].flatMap(d => {
            const hit = E.bulletAt(A.weapon(w), ammo, d);
            return protection.map(p => hit.D * E.armourFactor(p, hit.P));
          });
        };
        const left = score(a), right = score(b);
        // An upgrade must offer a gain at its new level. Sidegrades need gains in both directions.
        for (const [round, other, hits, peer] of [[a, b, left, right], [b, a, right, left]]) {
          if (level(round) === higher) {
            assert.ok(hits.some((n, i) => n > peer[i] * 1.01),
              [key, round, 'has no advantage over', other, 'at level', higher].join(' '));
          }
        }
      }
    }
  }
  t.diagnostic([pairs, 'pairs,', pairs - same, 'change level,', same, 'same level'].join(' '));
});

test('median fight length increases across levels at 10 and 20 m for both chest and equal vest zones', t => {
  for (const distance of [10, 20, 40]) {
    const medians = zone => bands.map(rows => median(rows.filter(r => r.w.level && r.category !== SIDEARM)
      .flatMap(r => times(r[zone][distance]))));
    const chest = medians('front'), all = medians('vestHits');
    t.diagnostic(`${distance} m median ms, chest: ${chest.map(ms)}, equal vest zones: ${all.map(ms)}`);
    assert.ok([...chest, ...all].every(Number.isFinite));
    if (distance <= 20) {
      assert.ok(all[0] < all[1] && all[1] < all[2]);
      assert.ok(chest[0] < chest[1] && chest[1] < chest[2]);
    }
  }
});

test('no matchup against a vest of its own level requires a reload, save buckshot past 10 m', () => {
  // The two-shot doubles needed one against Army's 0.70 at 40 and 70 m; its 0.21d 0.50 takes two.
  // Buckshot is a close-range round (docs/notes/three-level-play.md, section 7): at levels 1 and 2 it
  // falls to 40% by 25 m (the sawn-off TOZ-66 to 30% by 20 m), so past 10 m a double may need its reload.
  for (const rows of bands) {
    for (const distance of [10, 20, 40, 70]) {
      const reloads = rows.flatMap(({key, w, front}) => front[distance]
        .filter(hit => hit.shots > w.magazine && !(hit.pellets > 1 && distance > 10)).map(hit => [key, hit.shots]));
      assert.deepEqual(reloads, [], `${distance} m`);
    }
  }
});

test('SMGs own 10 m and rifles 40 m by 10% at every level, at real accuracy', t => {
  // docs/notes/three-level-play.md, section 7: the kit model's kill time (aim, then the rounds a kill
  // takes at the assumed accuracy, moved by fire rate, bullet speed and recoil character) against the
  // level's median vest; the median weapon of each class.
  const model = require('../kit-model/model.js');
  for (const level of [1, 2, 3]) {
    const vest = model.median(model.levelVests(level));
    const time = (cls, distance) => model.median(model.guns.filter(g => g.level === level && g.cls === cls)
      .map(g => model.killTime(g, vest, distance).time).filter(Number.isFinite));
    const [smg10, rifle10, smg40, rifle40] = [time('SMG', 10), time('Rifle', 10), time('SMG', 40), time('Rifle', 40)];
    t.diagnostic(`Level ${level}: 10 m SMG ${ms(smg10)} ms, rifle ${ms(rifle10)} ms; 40 m SMG ${ms(smg40)} ms, rifle ${ms(rifle40)} ms`);
    assert.ok(smg10 <= 0.9 * rifle10, `level ${level} at 10 m`);
    assert.ok(rifle40 <= 0.9 * smg40, `level ${level} at 40 m`);
  }
});

test('the level 15 Ash-12 keeps its one-hit helmet matchup', () => {
  const ash = bands[2].find(r => r.key === 'wpn_ash_12');
  assert.ok(ash.head.every(hit => hit.shots === 1));
});

// A peer must match or beat every measure and win at least one. Lower is
// better, so negate benefits. This flags overlap for review, not win rates.
function measures({w, front, head}) {
  // The calculator deliberately returns Infinity when a reload is needed.
  // Count those matchups separately so dropping a slow result cannot dominate a peer.
  return [10, 20, 40, 70].flatMap(d => {
    const within = times(front[d]).filter(Number.isFinite);
    return [front[d].length - within.length, mean(within)];
  }).concat([
    mean(times(head)), -head.filter(h => h.shots === 1).length,
    -mean(front[20].map(h => h.kills)), -w.movement, w.weight, w.aim_time,
    w.show_time, w.spread, w.reload, (w.top_min + w.top_max) / 2, -w.stopping,
  ]);
}

test('sidearms and lower-band primaries have a tradeoff against each same-level peer', t => {
  for (const [i, rows] of bands.entries()) {
    for (const sidearm of [false, true]) {
      const peers = rows.filter(r => (r.category === SIDEARM) === sidearm)
        .map(r => ({key:r.key, level:r.w.level, scores:measures(r)}));
      for (const {key, level, scores} of peers) {
        assert.ok(scores.every(Number.isFinite), key);
        for (const peer of peers) {
          if (peer.scores.every((n, k) => n <= scores[k]) && peer.scores.some((n, k) => n < scores[k])) {
            const overlap = `${key} matched or beaten by ${peer.key}`;
            if (sidearm || (i < 2 && level > 0)) assert.fail(overlap);
            t.diagnostic(overlap);
          }
        }
      }
    }
  }
});

// A row's recoil keys as content_edit.py writes them into the weapon's config; an empty cell is no key.
const RECOIL_KEYS = {recoil_delay:'compensation_delay', kick_time:'kick_time', recoil_limit:'recoil_limit',
  side_limit:'side_recoil_limit', shake_limit:'shake_recoil_limit', first_shot:'first_shot_recoil_scale',
  first_shot_after:'first_shot_reset_time', top_growth:'top_recoil_growth', top_growth_limit:'top_recoil_growth_limit',
  left_growth:'left_recoil_growth', left_growth_limit:'left_recoil_growth_limit', right_growth:'right_recoil_growth',
  right_growth_limit:'right_recoil_growth_limit', aimed_recoil:'aimed_recoil_scale', crouch_recoil:'crouch_recoil_scale'};
const RECOIL_COLUMNS = ['recoil', 'top_min', 'top_max', 'left_min', 'left_max', 'right_min', 'right_max',
  'pid_p', 'pid_i', 'pid_d', 'shake_min', 'shake_max', 'shake_time', ...Object.keys(RECOIL_KEYS)];
function recoilModel(w, keys = RECOIL_KEYS) {
  require('../wiki/recoil.js');
  const raw = {
    rpm:w.rpm, magazine:w.magazine, recoil_power:w.recoil,
    compensation_proportional_gain:w.pid_p, compensation_integral_gain:w.pid_i, compensation_derivational_gain:w.pid_d,
    min_top_recoil:w.top_min, max_top_recoil:w.top_max,
    min_left_recoil:w.left_min, max_left_recoil:w.left_max,
    min_right_recoil:w.right_min, max_right_recoil:w.right_max,
  };
  for (const [column, key] of Object.entries(keys)) if (w[column] !== null) raw[key] = w[column];
  const model = WeaponRecoil.parse(raw);
  assert.ok(model);
  return model;
}
// `w` with `normal`'s recoil: a Normal gun of its class at w's own fire rate and magazine.
const withRecoilOf = (w, normal) => ({...w, ...Object.fromEntries(RECOIL_COLUMNS.map(c => [c, normal[c]]))});
// The camera, aimed, at each shot's moment (the first tick at or after it): [vertical, horizontal] in config units.
function shotCamera(model, shots, seed, firing = {}, click = 0) {
  const {frames, events} = WeaponRecoil.simulate(model, shots, seed, firing, click);
  return events.map(e => {
    const frame = frames.find(f => f.time >= e.time - 1e-9);
    return [frame.vertical, frame.horizontal];
  });
}
const SEEDS = Array.from({length:200}, (_, i) => i + 1);
const meanOf = values => values.reduce((a, b) => a + b, 0) / values.length;
// Degrees of view, as the site's simulator turns config units into the view.
const sideDegrees = h => h * (h >= 0 ? 2.22 : 2.44) / 21.48;

function cameraPaths(w, early, middle) {
  const model = recoilModel(w);
  // Sample before recovery. The end of the animation always returns to zero.
  return Array.from({length:200}, (_, i) => {
    const {frames} = WeaponRecoil.simulate(model, w.magazine, i + 1);
    return [early, middle, w.magazine].map(n => {
      const time = n * model.interval / 1000;
      return frames.reduce((p, q) => Math.abs(q.time - time) < Math.abs(p.time - time) ? q : p).horizontal;
    });
  });
}

function checkCurve(t, paths, direction) {
  const matches = paths.filter(([a, b, c]) => direction(a, b) && Math.abs(c) < Math.abs(b));
  t.diagnostic(`${matches.length} of ${paths.length} seeded paths follow the curve`);
  assert.ok(matches.length >= 0.9 * paths.length);
}

test('Kashtan horizontal camera path bends right, left and back towards centre', t => {
  checkCurve(t, cameraPaths(stats.wpn_aek_919k, 4, 13), (a, b) => a > 0 && b < 0);
});

test('FN FNC horizontal camera path bends left, right and back towards centre', t => {
  checkCurve(t, cameraPaths(stats.wpn_fn_fnc, 5, 19), (a, b) => a < 0 && b > 0);
});

// The S curves of three-level-play.md section 8, wider than the Kashtan's and the FN FNC's: neighbours
// of a level start to opposite sides (the Kashtan right, the Vityaz left; the MP7 left, the AS Val right).
for (const [key, name, early, middle, first] of [
  ['wpn_vityaz', 'Vityaz', 6, 21, -1],
  ['wpn_mp7', 'MP7', 5, 15, -1],
  ['wpn_val', 'AS Val', 5, 15, 1],
]) {
  test(`${name} horizontal camera path bends ${first < 0 ? 'left, right' : 'right, left'} and back towards centre, wide and the same each time`, t => {
    const paths = cameraPaths(stats[key], early, middle);
    checkCurve(t, paths, (a, b) => first * a > 0 && first * b < 0);
    // A quarter of a degree of view each way at least, the same on every path within a seventh of that.
    for (const k of [0, 1]) {
      const at = paths.map(p => sideDegrees(p[k]));
      const peak = meanOf(at), spread = Math.sqrt(meanOf(at.map(x => (x - peak) ** 2)));
      t.diagnostic(`${name}: ${peak.toFixed(2)}° (sd ${spread.toFixed(2)}°) after ${[early, middle][k]} shots`);
      assert.ok(Math.abs(peak) >= .25 && spread <= .15 * Math.abs(peak), `${name} sweep ${k + 1}`);
    }
  });
}

// Tappers: a run's first shots barely move the camera, then it climbs steeper than the same kicks under
// the game's own rule (the weapon without its run keys); a pause of first_shot_after starts a new run.
// The M4A1 keeps its own milder run of 2026-12-14.
test('Tappers barely move for their first shots, then climb steeper than their own kick; a pause starts flat again', t => {
  const plainKeys = Object.fromEntries(Object.entries(RECOIL_KEYS)
    .filter(([column]) => !['first_shot', 'first_shot_after', 'top_growth', 'top_growth_limit'].includes(column)));
  for (const [key, flat] of [['wpn_ak_74u', 4], ['wpn_ak_74n', 4], ['wpn_vepr', 3], ['wpn_ak_12', 4], ['wpn_rpk', 4]]) {
    const w = stats[key], tapper = recoilModel(w), plain = recoilModel(w, plainKeys);
    const climb = model => {
      const paths = SEEDS.map(seed => shotCamera(model, 12, seed));
      return Array.from({length:12}, (_, k) => meanOf(paths.map(p => p[k][0])));
    };
    const a = climb(tapper), b = climb(plain);
    const start = a[flat - 1] / b[flat - 1], steeper = (a[11] - a[5]) / (b[11] - b[5]);
    t.diagnostic(`${key}: shot ${flat} at ${start.toFixed(2)} of its plain kick, shots 6 to 12 climb ${steeper.toFixed(2)} times as steep`);
    assert.ok(start <= .4, key);
    assert.ok(steeper >= 1.4, key);
    // Taps a run's pause apart: each one kicks as a run's first.
    const taps = WeaponRecoil.simulate(tapper, 6, 1, {}, w.first_shot_after + .05).frames;
    assert.ok(Math.max(...taps.map(f => f.vertical)) <= .4 * w.top_max, key);
  }
});

// Each tuned character's weapons, by the Normal gun of their class and level they are measured against
// (its recoil at the weapon's own fire rate and magazine).
const CHARACTERS = {
  Tapper: {wpn_ak_74u:'wpn_akmn', wpn_ak_74n:'wpn_ak_74m', wpn_vepr:'wpn_ak_74m', wpn_ak_12:'wpn_hk416', wpn_rpk:'wpn_fort_401'},
  'S curve': {wpn_vityaz:'wpn_kiparis', wpn_mp7:'wpn_kriss_vector', wpn_val:'wpn_hk416'},
  Laser: {wpn_kedr:'wpn_kiparis', wpn_mp5a1:'wpn_kiparis', wpn_pp2000:'wpn_kiparis', wpn_l85a2:'wpn_ak_74m',
    wpn_fn_p90:'wpn_kriss_vector', wpn_a545:'wpn_hk416', wpn_vhs_2:'wpn_hk416', wpn_msbs_carbine:'wpn_hk416',
    wpn_fn_minimi:'wpn_fort_401', wpn_vss:'wpn_hk416', wpn_vsk_94:'wpn_hk416'},
  Wild: {wpn_ppsh_drum:'wpn_kiparis', wpn_akmsu:'wpn_akmn', wpn_vz58:'wpn_ak_74m', wpn_a9_91:'wpn_hk416', wpn_sr3m:'wpn_hk416'},
};
const normalOf = (character, key) => withRecoilOf(stats[key], stats[CHARACTERS[character][key]]);

test('Lasers move the camera at most 0.6 as far as a Normal gun of their class at the same fire rate', t => {
  const offset = w => {
    const model = recoilModel(w), shots = Math.min(20, w.magazine);
    return meanOf(SEEDS.flatMap(seed => shotCamera(model, shots, seed).map(([v, h]) => Math.hypot(v * 60 / 63.735, sideDegrees(h)))));
  };
  for (const key of Object.keys(CHARACTERS.Laser)) {
    const share = offset(stats[key]) / offset(normalOf('Laser', key));
    t.diagnostic(`${key}: ${share.toFixed(2)} of ${CHARACTERS.Laser[key]}'s camera movement over 20 rounds`);
    assert.ok(share <= .6, key);
  }
});

// Wild: side kicks of either direction, several times a Normal gun's, still on a torso at 10 m from the hip.
test('Wild guns kick sideways at random, four times as wide as a Normal gun, and keep 10 rounds on a torso at 10 m', t => {
  const sides = (w, firing) => SEEDS.map(seed => shotCamera(recoilModel(w), 10, seed, firing).map(p => sideDegrees(p[1])));
  const rms = paths => Math.sqrt(meanOf(paths.map(p => p[9] ** 2)));
  const torso = Math.atan(.2 / 10) * 180 / Math.PI;
  for (const key of Object.keys(CHARACTERS.Wild)) {
    const wild = sides(stats[key], {}), normal = sides(normalOf('Wild', key), {});
    const left = wild.filter(p => p[9] < 0).length / wild.length;
    const hip = meanOf(sides(stats[key], {aim:'hip'}).map(p => p.filter(h => Math.abs(h) <= torso).length / 10));
    t.diagnostic(`${key}: side ${rms(wild).toFixed(2)}° after 10 shots against ${rms(normal).toFixed(2)}°, ${Math.round(100 * left)}% to the left, ${Math.round(100 * hip)}% of 10 hip rounds inside 0.4 m at 10 m`);
    assert.ok(left >= .35 && left <= .65, key);
    assert.ok(rms(wild) >= 4 * rms(normal), key);
    assert.ok(hip >= .95, key);
  }
});

// Kickers whose next round waits for a bolt or lever: one kick larger than a Normal rifle's, back on the
// aim point before the next round. A semi-automatic or automatic Kicker cannot have the second: the way
// back starts only after the weapon could fire again (recoil.md), so they are not here.
test('bolt and lever Kickers kick harder than a Normal rifle and are back before the next round', t => {
  const firstKick = w => Math.max(...WeaponRecoil.simulate(recoilModel(w), 1, 1).frames.map(f => f.vertical));
  const normal = firstKick(stats.wpn_ak_74m);
  for (const key of ['wpn_toz_122', 'wpn_rem_700', 'wpn_sv_98', 'wpn_winchester_1894', 'wpn_vssk']) {
    const w = stats[key], kick = firstKick(w);
    const next = Math.max(60 / w.rpm, w.chamber);
    const left = WeaponRecoil.simulate(recoilModel(w), 1, 1).frames.find(f => f.time >= next - 1e-9).vertical / kick;
    t.diagnostic(`${key}: kick ${(kick / normal).toFixed(2)} of the AK-74M's, ${left.toFixed(2)} of it left after ${next} s`);
    assert.ok(kick >= 1.5 * normal, key);
    assert.ok(Math.abs(left) <= .25, key);
  }
});

// Section 8's multipliers of the share of rounds that hit. A burst from rest, aimed, at the full rate: 10
// rounds at 10 m, 6 at 20 m, 4 at 40 m, 2 at 70 m. The player pulls down at the slope of the weapon's mean
// climb over the burst, misjudged by 30% (a normal draw a burst), and does not follow it sideways; pulling
// down keeps the climb small, so its taper is off (recoil.md). Each round's aim errs by a normal spread on
// both axes, set at each range so the Normal gun at the same fire rate puts section 2's share of its
// rounds on a 0.4 x 0.6 m torso. A character's multiplier is its share over that.
const BURSTS = [[10, 10, .35], [20, 6, .25], [40, 4, .15], [70, 2, .08]];
const PULL_ERROR = .3;
function burstOffsets(w, rounds) {
  const model = recoilModel({...w, recoil_limit:0}), n = Math.min(rounds, w.magazine);
  const paths = SEEDS.map(seed => shotCamera(model, n, seed).map(([v, h]) => [v * 60 / 63.735, sideDegrees(h)]));
  const climb = Array.from({length:n}, (_, k) => meanOf(paths.map(p => p[k][0])));
  const rate = n > 1 ? climb.reduce((a, v, k) => a + k * v, 0) / climb.reduce((a, _, k) => a + k * k, 0) : 0;
  return paths.flatMap((path, i) => {
    let s = Math.imul(i + 1, 2654435761) >>> 0 || 1;
    const random = () => { s ^= s << 13; s ^= s >>> 17; s ^= s << 5; return (s >>> 0) / 4294967296; };
    const misjudged = 1 + PULL_ERROR * Math.sqrt(-2 * Math.log(1 - random())) * Math.cos(2 * Math.PI * random());
    return path.map(([v, h], k) => [v - rate * misjudged * k, h]);
  });
}
function onTorso(offsets, range, sigma) {
  const erf = x => { // Abramowitz and Stegun 7.1.26
    const t = 1 / (1 + .3275911 * Math.abs(x));
    return Math.sign(x) * (1 - ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - .284496736) * t + .254829592) * t * Math.exp(-x * x));
  };
  const inside = (r, half) => (erf((half - r) / (sigma * Math.SQRT2)) - erf((-half - r) / (sigma * Math.SQRT2))) / 2;
  const half = size => Math.atan(size / 2 / range) * 180 / Math.PI;
  return meanOf(offsets.map(([v, h]) => inside(v, half(.6)) * inside(h, half(.4))));
}
function hitShareMultipliers(w, normal) {
  return BURSTS.map(([range, rounds, share]) => {
    const reference = burstOffsets(normal, rounds);
    let low = 1e-3, high = 20;
    for (let i = 0; i < 50; i++) {
      const sigma = Math.sqrt(low * high);
      if (onTorso(reference, range, sigma) > share) low = sigma; else high = sigma;
    }
    return onTorso(burstOffsets(w, rounds), range, low) / share;
  });
}

test('recoil characters move the share of a burst on a torso as section 8 of three-level-play.md gives', t => {
  const means = {};
  for (const [character, weapons] of Object.entries(CHARACTERS)) {
    const each = Object.keys(weapons).map(key => hitShareMultipliers(stats[key], normalOf(character, key)));
    means[character] = BURSTS.map((_, r) => meanOf(each.map(m => m[r])));
    t.diagnostic(`${character} at 10/20/40/70 m: ${means[character].map(m => 'x' + m.toFixed(2)).join(' ')}`);
  }
  // Indices 0 and 2: 10 and 40 m.
  assert.ok(means.Tapper[0] < 1 && means.Tapper[2] >= 1.2, 'Tapper: worse held close, better in short bursts');
  assert.ok(means.Laser.every(m => m > 1), 'Laser: better everywhere');
  assert.ok(means['S curve'].every(m => m <= 1 && m >= .9), 'S curve: a little worse until learned');
  assert.ok(means.Wild[2] < means.Wild[0] && means.Wild[0] >= .9, 'Wild: fine close, worse with range');
});
