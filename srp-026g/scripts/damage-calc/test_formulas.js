// The wiki's formulas page computes walls with engine.js (wiki/formulas.js): its wall share k
// against the exe's, as the Unicorn check of patch 175 holds the build to it
// (client-patches/check_pierce_walls_026g.py: k = 1 - q^3 (2 - q), q = A / P, the bullet stopped
// when P <= A; its walls, piercings and pinned value are read from that file, not copied).
// node srp-026g/scripts/damage-calc/test_formulas.js
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { bulletAt } = require("./engine.js");

const check = fs.readFileSync(path.join(__dirname, "../../client-patches/check_pierce_walls_026g.py"), "utf8");
const tuple = name => {
  const found = check.match(new RegExp(`^${name} = \\(([^)]*)\\)`, "m"));
  assert.ok(found, `check_pierce_walls_026g.py has no ${name}`);
  return found[1].split(",").map(Number);
};
const walls = tuple("WALLS"), pierces = tuple("PIERCES");
assert.ok(walls.length > 3 && pierces.length > 3);

// The check's k of the build (k_built), in doubles: the check runs it in single precision.
const exe = (p, a) => (a === 0 ? 1 : a / p >= 1 ? 1 - a / p : 1 - (a / p) ** 3 * (2 - a / p));

const weapon = p => ({ bullet_damage: 1, bullet_pierce: p, min_damage_amount: 1, max_damage_distance: 1000, min_damage_distance: 1000, srp_wall_pierce: 0 });
const round = { k_damage: 1, k_arp: 1, k_min_damage_amount: 1, k_max_damage_distance: 1, k_min_damage_distance: 1, muzzle_speed: 900, air_resistance: 0.001, srp_wall_pierce: 0 };
const k = (p, a) => bulletAt(weapon(p), round, 0, a).wall.k;

for (const a of walls) {
  for (const p of pierces) {
    if (p === 0 && a === 0) continue;
    const pierced = a === 0 || p > a;
    const got = k(p, a);
    assert.equal(got > 0, pierced, `P ${p}, A ${a}: the page says ${got > 0 ? "through" : "stopped"}`);
    if (pierced) assert.ok(Math.abs(got - exe(p, a)) < 1e-6, `P ${p}, A ${a}: k ${got}, the exe's ${exe(p, a)}`);
  }
}
const pinned = check.match(/abs\(k_built\(([\d.]+), ([\d.]+)\) - ([\d.]+)\)/);
assert.ok(pinned, "check_pierce_walls_026g.py pins no k");
assert.ok(Math.abs(k(+pinned[1], +pinned[2]) - +pinned[3]) < 1e-6, `k(${pinned[1]}, ${pinned[2]}) is the check's ${pinned[3]}`);
console.log(`ok: the page's wall share, ${walls.length} walls x ${pierces.length} piercings, is the exe's`);
