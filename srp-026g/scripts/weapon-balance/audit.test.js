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
  const items = A.table(path.join(root, 'items.tsv'));
  for (const {name, like} of Object.values(items)) {
    const copy = stats[`wpn_${name}`];
    if (!like || !copy || copy.level < 1 || copy.level > 10) continue;
    const base = stats[`wpn_${like}`];
    assert.equal(copy.level, base.level, name);
    assert.equal(copy.damage, base.damage, name);
  }
});

// The site supplies the released roster and its calculator's initial ammo choice.
// The balance numbers come from this checkout, including the target's gear.
const page = fs.readFileSync(path.resolve(__dirname, '../../servers/web-server/damage/calc.js'), 'utf8');
const data = JSON.parse(page.match(/^const DATA = (.+);$/m)[1]);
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

test('each lower-band primary has a tradeoff against each same-band peer', t => {
  for (const [i, rows] of bands.entries()) {
    for (const sidearm of [false, true]) {
      const peers = rows.filter(r => (r.category === SIDEARM) === sidearm)
        .map(r => ({key:r.key, level:r.w.level, scores:measures(r)}));
      for (const {key, level, scores} of peers) {
        assert.ok(scores.every(Number.isFinite), key);
        for (const peer of peers) {
          if (peer.scores.every((n, k) => n <= scores[k]) && peer.scores.some((n, k) => n < scores[k])) {
            const overlap = `${key} matched or beaten by ${peer.key}`;
            if (!sidearm && i < 2 && level > 0) assert.fail(overlap);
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
