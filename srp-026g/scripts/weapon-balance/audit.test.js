'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const path = require('node:path');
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
