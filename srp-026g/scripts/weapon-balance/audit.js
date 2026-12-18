'use strict';
// Development audit only. Gameplay continues to read the built resources.db.
const fs = require('node:fs');
const path = require('node:path');
const E = require('../damage-calc/engine.js');
const ROOT = path.resolve(__dirname, '../content-edit');
const REF = require('./reference.json');
const DISTANCES = [0, 10, 15, 20, 25, 30, 40, 50, 75, 100];
const WEAPONS = ['ak_12', 'ots14', 'scar_h', 'vhs_2', 'fn_minimi', 'mp5a1',
  'svu_a', 'l85a2', 'fort_401', 'jackhammer', 'cz_75', 'mp443', 'beretta93r',
  'glock_17', 'colt_m1911', 'akmsu', 'famas', 'g3sg1', 'mauser_m712', 'ks_23m',
  'ppsh_drum', 'pkp_pecheneg'].map(n => 'wpn_' + n);
function table(file) {
  const lines = fs.readFileSync(file, 'utf8').split(/\r?\n/).filter(l => l && !l.startsWith('#'));
  const header = lines.shift().split('\t');
  return Object.fromEntries(lines.map(line => {
    const cells = line.split('\t');
    if (cells.length !== header.length) throw new Error(`Invalid row in ${file}: ${cells[0]}`);
    return [cells[0], Object.fromEntries(header.slice(1).map((k, i) => {
      const cell = cells[i + 1];
      return [k, cell === '' ? null : Number.isFinite(Number(cell)) ? Number(cell) : cell];
    }))];
  }));
}
function weapon(r) {
  return {bullet_damage:r.damage, bullet_pierce:r.pierce, min_damage_amount:r.far_damage,
    max_damage_distance:r.near_m, min_damage_distance:r.far_m};
}
function ammo(r, key, reference = REF.ammo) {
  const a = reference[key];
  if (!a || !r) throw new Error(`Missing ammunition: ${key}`);
  return {k_damage:r.damage, k_arp:r.pierce, k_min_damage_amount:r.far_damage_k,
    k_max_damage_distance:r.near_k, k_min_damage_distance:r.far_k,
    muzzle_speed:r.speed, buck_shot:r.pellets, air_resistance:a.air_resistance, distance:a.distance};
}
function target() {
  const armour = {};
  const armourStats = table(path.join(ROOT, 'armor.tsv'));
  const modification = table(path.join(ROOT, 'modifications.tsv'))['1004'];
  if (modification.op !== 1) throw new Error('Expected an additive armour modifier');
  for (const [key, item] of Object.entries(REF.armour)) {
    const row = Object.entries(armourStats).find(([name]) => name.endsWith('/' + key))?.[1];
    if (!row) throw new Error(`Missing Zubr piece: ${key}`);
    for (const [part, types] of Object.entries(item.hit_params)) {
      const effect = REF.mods['1004'].effects.find(e => e.path === `hit_params/${part}/hit_types/ranged/armor`);
      if (!effect || effect.op !== 'add') throw new Error(`Missing the strongest armour modifier (1004): ${part}`);
      const base = part === 'back' && row.back !== null ? row.back
        : part.endsWith('_forearm') && row.arms !== null ? row.arms : row.armor;
      armour[part] = {ranged: base + modification.value};
    }
  }
  return E.makeTarget({body:REF.body, armour});
}
// Pump/bolt action cannot fire before chambering finishes. Burst/semi figures
// assume immediate re-trigger; actual input and animation scheduling add latency.
function interval(r) { return Math.max(60 / r.rpm, r.chamber ?? 0); }
function firingTime(r, shots) {
  // Avoid inventing timings for interruptible shell reloads or burst re-triggers.
  // A target requiring a reload has no single-magazine TTK in this audit.
  if (!Number.isFinite(shots) || shots > r.magazine) return Infinity;
  return (shots - 1) * interval(r);
}
function evaluate(r, a, distance, part, pellets = null, victim = target()) {
  const b = E.bulletAt(weapon(r), a, distance);
  // bulletAt clamps drag at lifetime; a bullet beyond that reach never arrives.
  const reachable = distance <= Math.min(b.reach, b.maxDistance);
  const result = reachable ? E.simulate(victim, b, part, 'ranged', 400, pellets) : {shots:Infinity};
  const shots = result.shots;
  return {shots, ttk:firingTime(r, shots), kills:Math.floor(r.magazine / shots),
    hit_damage:b.D * E.armourFactor(victim.armour[part].ranged, b.P),
    penetration:b.P, pellets:pellets ?? b.pellets};
}
// Both the imported-weapon snapshot and the site may predate a new round.
// Apply the content edits to weapons in each roster, retaining historical TSV support.
function applyAmmoChoices(data, ammos) {
  const items = table(path.join(ROOT, 'items.tsv'));
  const ammoKey = name => name === 'ammo_9x19_7n21' ? 'ammo_9x19p_7n21' : name;
  const price = Object.fromEntries(Object.values(items).map(item => [ammoKey(item.name), item.base_cost]));
  const additions = require('../content-edit/ammo-levels-1.json');
  for (const {like, values} of additions.add_entry) {
    // The copy inherits the source's drag and lifetime.
    data.ammo[values.name] ??= data.ammo[items[like.dict_id].name];
  }
  for (const {value} of additions.add_value) {
    const key = 'wpn_' + items[value.first_item].name;
    const round = ammoKey(items[value.second_item].name);
    const choices = data.compat[key];
    if (!choices || !ammos[round]) continue;
    if (!choices.includes(round)) choices.push(round);
    choices.sort((a, b) => price[a] - price[b] || a.localeCompare(b));
    if (data.default_ammo) data.default_ammo[key] = choices[0];
  }
}
function weaponStats(file) {
  const stats = table(file);
  // The retired PPSh Drum row now comes from the gun and its magazine.
  if (!stats.wpn_ppsh_drum && stats.wpn_ppsh) {
    const parts = require('../content-edit/weapon-parts-config-1.json').part_sets;
    const drum = parts.find(p => p.key === 'ppsh').modifications.find(m => m.part === 2740);
    stats.wpn_ppsh_drum = {...stats.wpn_ppsh, magazine: drum.capacity};
  }
  // The tactical AK-74 inherits the AK-74M's stats after the TSV step.
  for (const {from, to} of require('../content-edit/weapons-stk2-config-1.json').copy) {
    stats[path.basename(to, '.options')] ??= stats[path.basename(from, '.options')];
  }
  return stats;
}
function run(statsFile, ammoFile = path.join(ROOT, 'ammo.tsv')) {
  const stats = weaponStats(statsFile), ammos = table(ammoFile), victim = target();
  const roster = structuredClone(REF);
  applyAmmoChoices(roster, ammos);
  const out = [];
  for (const key of WEAPONS) {
    const r = stats[key];
    if (!r || !roster.compat[key]?.length) throw new Error(`Missing weapon or ammo compatibility: ${key}`);
    for (const distance of DISTANCES) for (const part of ['front', 'brain']) {
      const choices = roster.compat[key].map(ak => {
        const a = ammo(ammos[ak], ak, roster.ammo);
        return {ammo:ak, ...evaluate(r, a, distance, part, null, victim)};
      }).sort((a,b) => a.ttk-b.ttk || b.hit_damage*b.pellets-a.hit_damage*a.pellets || a.ammo.localeCompare(b.ammo));
      const best = choices[0];
      out.push({weapon:key, distance, part, ...best, magazine:r.magazine, interval:interval(r),
        kills_half_accuracy:Math.floor(r.magazine / (best.shots * 2)),
        half_pellets_shots:best.pellets > 1 ? evaluate(r, ammo(ammos[best.ammo], best.ammo, roster.ammo),
          distance, part, Math.floor(best.pellets / 2), victim).shots : null});
    }
  }
  return out;
}
function tsv(rows) {
  const fields = ['weapon','distance','part','ammo','shots','ttk','kills','magazine','interval','penetration','hit_damage','pellets','kills_half_accuracy','half_pellets_shots'];
  const cell = v => typeof v === 'number' ? (Number.isFinite(v) ? Number(v.toFixed(6)) : 'n/a') : v;
  return fields.join('\t')+'\n'+rows.map(r => fields.map(k=>cell(r[k])).join('\t')).join('\n')+'\n';
}
if (require.main === module) process.stdout.write(tsv(run(process.argv[2] || path.join(ROOT,'weapon-stats.tsv'), process.argv[3])));
module.exports = {run, applyAmmoChoices, weaponStats, table, weapon, ammo, target, interval, firingTime, evaluate, WEAPONS, DISTANCES, tsv};
