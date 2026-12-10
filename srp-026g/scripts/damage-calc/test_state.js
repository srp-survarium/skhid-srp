// What the page keeps in the browser, read back (state.js restoreState): a kept state from before a
// release that retired what it names, or of another shape, becomes one the page can draw.
// node srp-026g/scripts/damage-calc/test_state.js
const assert = require("node:assert/strict");
const { restoreState } = require("./state.js");

const data = {
  weapons: { rifle: { mod_types: { default: [], mod: ["accuracy"] } }, pistol: { mod_types: { default: [], mod: [] } } },
  armour: {
    vest: { slot: "torso", mod_types: { default: [], mod: ["armor"] } },
    cap: { slot: "helmet", mod_types: { default: [], mod: [] } },
  },
  mods: { 10: { kind: "mod", type: "accuracy" }, 20: { kind: "mod", type: "armor" }, 30: { kind: "default", type: "armor" } },
};
const first = { weapon: "rifle", ammo: null, dist: 20, part: "front", armour: { helmet: "cap", torso: "vest" },
  cmpAmmo: "best", sort: { k: "shots", dir: 1 }, mapView: "minimap" };
const read = saved => restoreState(saved, data, first, ["front", "brain"], ["helmet", "torso"]);

// Nothing kept, or not a state at all: the first visit's.
for (const saved of [{}, null, [], "x", 7]) assert.deepEqual(read(saved), { ...first, wmods: {}, amods: {} });

// A state of today's game comes back as it was kept.
const kept = { weapon: "pistol", ammo: "9x19", dist: 55, part: "brain", armour: { helmet: "", torso: "vest" },
  cmpAmmo: "default", sort: { k: "ttk", dir: -1 }, mapView: "satellite", map: "school", mapA: [1, 2], mapB: null,
  wall: "brick", pain: 30, dollShot: 2, larkspur: 3, seq: [{ part: "brain" }],
  wmods: { rifle: { mod: { accuracy: "10" } } }, amods: { vest: { mod: { armor: "20" } } },
  fx: { onyx: 2, onyxMode: "active", drugs: { painkiller: true }, skills: { forest_protection: 2 } },
  heal: { gear: { torso: "4" }, boosters: { ration: true }, skills: { metabolism: 1 } } };
assert.deepEqual(read(JSON.parse(JSON.stringify(kept))), kept);

// A retired weapon gives way to the first visit's; a retired piece, or one of another slot, to an
// empty slot; the slots the kept state says nothing of stay the first visit's.
const retired = read({ weapon: "rifle_premium", armour: { torso: "vest_premium", helmet: "vest" } });
assert.equal(retired.weapon, "rifle");
assert.deepEqual(retired.armour, { helmet: "", torso: "" });
assert.deepEqual(read({ armour: { torso: "" } }).armour, { helmet: "cap", torso: "" });
// A name that is only an object's built-in is no item.
assert.equal(read({ weapon: "constructor" }).weapon, "rifle");
assert.deepEqual(read({ armour: { torso: "toString" } }).armour, { helmet: "cap", torso: "" });

// Bonuses: of an item the game has, of a type it rolls, a bonus the game has of that type.
const mods = read({
  wmods: { rifle: { mod: { accuracy: "99", armor: "20" } }, rifle_premium: { mod: { accuracy: "10" } }, pistol: 5 },
  amods: { vest: { mod: { armor: "30" } }, cap: { mod: { armor: "20" } }, vest_premium: { mod: { armor: "20" } } },
});
assert.deepEqual(mods.wmods, { rifle: { mod: {} } });
assert.deepEqual(mods.amods, { vest: { mod: {} }, cap: { mod: {} } });

// Values not of their kind give way, each alone.
const odd = read({ dist: "far", part: "tail", cmpAmmo: 3, sort: "shots", mapA: [1, "2"], mapB: [1], pain: null, seq: {},
  armour: "none", fx: { onyx: 9, onyxMode: "off", drugs: [], skills: { forest_protection: "" } }, heal: { gear: 1 } });
assert.deepEqual({ ...odd, fx: undefined, heal: undefined }, { ...first, wmods: {}, amods: {}, fx: undefined, heal: undefined });
assert.deepEqual(odd.fx, { drugs: {}, skills: {} });
assert.deepEqual(odd.heal, { gear: {}, boosters: {}, skills: {} });
console.log("state: ok");
