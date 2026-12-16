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
const results = A.run(path.join(root, 'weapon-stats.tsv'));

test('Zubr wears the strongest armour roll on its own armour, with a separate helmet', () => {
  const mods = A.table(path.join(root, 'modifications.tsv'));
  const strongest = Math.max(...Object.values(mods).filter(m => m.kind === 'armor' && m.op === 1).map(m => m.value));
  assert.equal(mods['1004'].value, strongest);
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
const armour = A.table(path.join(root, 'armor.tsv'));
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
const armour = A.table(path.join(root, 'armor.tsv'));
const RIFLE = 8, SMG = 15, SIDEARM = 17;

function median(values) {
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return (sorted[mid] + sorted[sorted.length - 1 - mid]) / 2;
}
const mean = values => values.reduce((a, b) => a + b, 0) / values.length;
const ms = seconds => Math.round(1000 * seconds);

function band(low, high) {
  const inBand = item => low <= item.level && item.level <= high;
  function targets(slot, part) {
    return Object.keys(data.armour).filter(k => data.armour[k].slot === slot && !data.armour[k].premium)
      .map(k => armour[slot + '/' + k.replace(/_exo_(suit|helmet)$/, '_exo_026')])
      .filter(inBand).map(piece => E.makeTarget({body:data.body, armour:{[part]:{ranged:piece.armor}}}));
  }
  const vests = targets('torso', 'front'), helmets = targets('helmet', 'brain');
  assert.ok(vests.length && helmets.length);
  // Compare the starters to low-band peers, but exclude them from pacing.
  return Object.keys(data.weapons).filter(k => inBand(stats[k]) || (low === 1 && stats[k].level === 0)).map(key => {
    const w = stats[key], round = data.default_ammo[key];
    const ammo = A.ammo(ammos[round], round, data.ammo);
    const front = {};
    for (const distance of [10, 20, 40, 70]) {
      front[distance] = vests.map(t => A.evaluate(w, ammo, distance, 'front', null, t));
    }
    const head = helmets.map(t => A.evaluate(w, ammo, 20, 'brain', null, t));
    return {key, w, category:data.weapons[key].category, front, head};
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

test('Vityaz and MP5 have a choice at each equipment level', () => {
  for (const key of ['wpn_vityaz', 'wpn_mp5a1']) {
    assert.deepEqual(data.compat[key], ['ammo_9x19p_para', 'ammo_9x19p_7n21', 'ammo_9x19p_7n31']);
    assert.deepEqual(data.compat[key].map(round => loadedLevel(key, round)), [1, 2, 3], key);
  }
});

test('level upgrades and alternatives for loaded kits', () => {
  for (const [key, expected] of [
    ['wpn_fn_fnc', [2, 3]],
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

test('the FNC upgrade belongs only to the FNC and leaves its standard round available', () => {
  const special = 'ammo_5.56x45_fnc';
  assert.equal(data.default_ammo.wpn_fn_fnc, 'ammo_5.56x45');
  assert.deepEqual(Object.keys(data.compat).filter(key => data.compat[key].includes(special)), ['wpn_fn_fnc']);
  assert.ok(ammos[special].damage > ammos['ammo_5.56x45'].damage);
  assert.ok(ammos[special].pierce > ammos['ammo_5.56x45'].pierce);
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

test('same-band fights get longer from low to middle to high at 10 and 20 m', t => {
  for (const distance of [10, 20, 40]) {
    const medians = bands.map(rows => median(rows.filter(r => r.w.level && r.category !== SIDEARM)
      .flatMap(r => times(r.front[distance]))));
    t.diagnostic(`${distance} m median TTK in ms, low to high: ${medians.map(ms).join(', ')}`);
    assert.ok(medians.every(Number.isFinite));
    if (distance <= 20) assert.ok(medians[0] < medians[1] && medians[1] < medians[2]);
  }
});

test('SMGs have a faster close-range start, with a crossover in the low band', t => {
  for (const [i, rows] of bands.entries()) {
    for (const distance of [10, 20, 40]) {
      const start = category => median(rows.filter(r => r.w.level && r.category === category)
        .map(r => r.w.aim_time + mean(times(r.front[distance]))));
      const smg = start(SMG), rifle = start(RIFLE);
      t.diagnostic(`Band ${i + 1} at ${distance} m including aim, SMG ${ms(smg)} ms, rifle ${ms(rifle)} ms`);
      if (distance === 10) assert.ok(smg < rifle);
      if (i === 0 && distance === 40) assert.ok(rifle < smg);
    }
  }
});

test('the level 15 Ash-12 keeps its one-hit helmet matchup', () => {
  const ash = bands[2].find(r => r.key === 'wpn_ash_12');
  assert.ok(ash.head.every(hit => hit.shots === 1));
});

// A peer must match or beat every measure and win at least one. Lower is
// better, so negate benefits. This flags overlap for review, not win rates.
function measures({w, front, head}) {
  return [10, 20, 40, 70].map(d => mean(times(front[d]))).concat([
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

function cameraPaths(w, early, middle) {
  require('../wiki/recoil.js');
  const model = WeaponRecoil.parse({
    rpm:w.rpm, magazine:w.magazine, recoil_power:w.recoil,
    compensation_proportional_gain:w.pid_p, compensation_integral_gain:w.pid_i, compensation_derivational_gain:w.pid_d,
    min_top_recoil:w.top_min, max_top_recoil:w.top_max,
    min_left_recoil:w.left_min, max_left_recoil:w.left_max,
    min_right_recoil:w.right_min, max_right_recoil:w.right_max,
    left_recoil_growth:w.left_growth, left_recoil_growth_limit:w.left_growth_limit,
    right_recoil_growth:w.right_growth, right_recoil_growth_limit:w.right_growth_limit,
  });
  assert.ok(model);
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
