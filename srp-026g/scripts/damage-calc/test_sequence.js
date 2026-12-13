// The shot sequence's pain math (engine.js simulateSequence, drugHit) on a
// body routed as the exe's hit_by_type routes it (docs/notes/damage_model.md):
// chest to body and pain x 1, head to head and pain x 1, forearm to hand and
// pain x 1, hand to hand and pain x 0.8; body, head and pain lethal at 0. The
// painkiller is a protection of the pain pool (0x33DB30): (D - 0) x 0.9.
// node srp-026g/scripts/damage-calc/test_sequence.js
const assert = require("node:assert/strict");
const { makeTarget, simulateSequence, drugHit } = require("./engine.js");

const pool = (name, health, lethal) => ({ name, health, thresholds: [{ value: 0, affects: lethal ? [0] : [3] }] });
const box = (name, ranged) => ({ name, health: 0, routes: { ranged } });
const body = [pool("body", 1, true), pool("head", 0.4, true), pool("right_hand", 0.5, false), pool("pain", 1, true),
  box("front", { body: 1, pain: 1 }), box("brain", { head: 1, pain: 1 }),
  box("right_forearm", { right_hand: 1, pain: 1 }), box("right_arm", { right_hand: 1, pain: 0.8 })];
const painkiller = { name: "painkiller", parts: ["pain"], types: ["ranged"], fn: (D, P) => ({ D: drugHit(D, 0, 0.9), P }) };
const target = (drug, armour = {}) => makeTarget({ body, armour, incoming: drug ? [painkiller] : [] });
const bullet = (D, P = 0) => ({ D, P, pellets: 1 });
const run = (drug, parts, D, armour) => simulateSequence(target(drug, armour), parts.map(part => ({ part, bullet: bullet(D) })));
const near = (a, b, what) => assert.ok(Math.abs(a - b) < 1e-9, `${what}: ${a} vs ${b}`);

// Head + body at 35: pain 100 - 35 - 35 - 35 is gone at the third shot. With
// the painkiller pain takes 31.5 a shot and holds (5.5 left); the body's
// fourth 35 kills.
{
  const plain = run(false, ["brain", "front"], 0.35);
  assert.equal(plain.shots, 3);
  assert.equal(plain.killer, "pain");
  [0.65, 0.3, 0].forEach((v, i) => near(plain.rows[i].H.pain, v, `pain after ${i + 1}`));
  near(plain.rows[0].H.head, 0.05, "head after the head shot");
  assert.deepEqual(plain.rows.map(r => r.part), ["brain", "front", "front"], "the last shot repeats");
  const pk = run(true, ["brain", "front"], 0.35);
  assert.equal(pk.shots, 4);
  assert.equal(pk.killer, "body");
  near(pk.rows[2].H.pain, 0.055, "pain after 3 with the painkiller");
}
// Body only: the body pool empties with pain, so the painkiller adds nothing.
assert.equal(run(false, ["front"], 0.35).shots, 3);
assert.equal(run(true, ["front"], 0.35).shots, 3);
// Arm hits: no lethal pool but pain. Forearm at 26: 4 x 26 = 104 kills;
// 4 x 23.4 = 93.6 does not, the fifth does. A hand at 35: 4 x 28 kills, and
// with the painkiller 4 x 25.2 = 100.8 still does.
assert.equal(run(false, ["right_forearm"], 0.26).shots, 4);
assert.equal(run(true, ["right_forearm"], 0.26).shots, 5);
assert.equal(run(true, ["right_forearm"], 0.26).killer, "pain");
assert.equal(run(false, ["right_arm"], 0.35).shots, 4);
assert.equal(run(true, ["right_arm"], 0.35).shots, 4);
// Each shot its own bullet (a distance of its own): 50, then 20 again and again.
{
  const r = simulateSequence(target(false), [{ part: "front", bullet: bullet(0.5) }, { part: "front", bullet: bullet(0.2) }]);
  assert.equal(r.shots, 4);
  near(r.rows[1].H.body, 0.3, "body after 50 + 20");
}
// A shot the armour stops whole never kills, and the repeat stops.
{
  const r = run(false, ["front"], 0.35, { front: { ranged: 1 } });
  assert.equal(r.shots, Infinity);
  assert.equal(r.killer, null);
  assert.equal(r.rows.length, 1);
}
// A drug's protection: nothing below its threshold, the rest times its coefficient.
assert.equal(drugHit(0.05, 0.1, 0.9), 0);
near(drugHit(0.3, 0.1, 0.5), 0.1, "over the threshold");
console.log("shot sequence: ok");
