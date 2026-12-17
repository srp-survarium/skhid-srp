'use strict';
// Development model of the three equipment levels (docs/notes/three-level-play.md).
// Reads the content tables and the calculator's data; changes nothing in the game.
//   node scripts/kit-model/model.js [tables dir] > report.md
const fs = require('node:fs'), path = require('node:path');
const ROOT = path.resolve(__dirname, '..');
const DIR = (require.main === module && process.argv[2]) || path.join(ROOT, 'content-edit');
const E = require('../damage-calc/engine.js'), A = require('../weapon-balance/audit.js');
const DATA = JSON.parse(fs.readFileSync(path.join(ROOT, '../servers/web-server/damage/calc.js'), 'utf8').match(/^const DATA = (.+);$/m)[1]);
const rows = (f, dir = DIR) => fs.readFileSync(path.join(dir, f), 'utf8').split(/\r?\n/).filter(l => l && !l.startsWith('#')).map(l => l.split('\t'));
const level = g => g <= 6 ? 1 : g <= 10 ? 2 : 3;
const median = v => { const s = [...v].sort((a, b) => a - b), m = Math.floor(s.length / 2); return s.length ? (s[m] + s[s.length - 1 - m]) / 2 : NaN; };
const mean = v => v.reduce((a, b) => a + b, 0) / v.length;
const short = k => k.replace('parameters/', '').replace('_modifier', '').replace('srp_', '').replace('hit_params/back/hit_types/ranged/armor', 'back_armor');
// What the game's modifier names mean to a player, where the name misleads.
const LABEL = { artefact_synergy: 'hit_slow', engineer_success_chance: 'regen_delay', 'data/amount_time_sec': 'oxygen_s', ano_armor: 'isolation', mask_ano_armor: 'mask_isolation' };
const label = k => LABEL[short(k)] || short(k);

const mods = {}; for (const r of rows('modifications.tsv').slice(1)) mods[r[0]] = { kind: label(r[1]), value: +r[2], drop: +r[4] };
const typeKind = {}; for (const r of rows('types.tsv', __dirname).slice(1)) typeKind[r[0]] = label(r[1]);
const rolls = {}; // kind -> strengths that drop
for (const m of Object.values(mods)) if (m.drop > 0 && !(rolls[m.kind] || []).includes(m.value)) (rolls[m.kind] = rolls[m.kind] || []).push(m.value);

// Pieces
const AR = rows('armor.tsv'), H = AR[0]; const col = n => H.indexOf(n);
const pieces = {};
for (const r of AR.slice(1)) {
  const [slot, name] = r[0].split('/'); const grade = +r[col('level')] || 0;
  const p = { key: r[0], slot, name, grade, level: level(grade), kg: +r[col('weight')] || 0, armor: +r[1] || 0, iso: +r[col('ano')] || 0,
    back: r[col('back')] === '' ? +r[1] || 0 : +r[col('back')], arms: r[col('arms')] === '' ? +r[1] || 0 : +r[col('arms')],
    oxygen: +r[col('oxygen_s')] || 0, built: {}, rolls: [], copy: /_premium$|_special$/.test(name) };
  for (let i = col('mods') + 1; i < H.length; i++) { const m = mods[r[i]]; if (m) p.built[m.kind] = (p.built[m.kind] || 0) + m.value; }
  const mask = r[col('mods')] || '';
  for (let i = 0; i < mask.length; i++) if (mask[i] === '1') { const k = typeKind[i + 1]; if (k && rolls[k] && (p.built[k] === undefined || k === 'ammo_bags')) p.rolls.push(k); }
  pieces[r[0]] = p;
}
const byName = {}; for (const k in pieces) byName[pieces[k].name] = byName[pieces[k].name] || k;
const PRE = { bm: 'blackmarket', ren: 'renesanse', scav: 'scavenger' };
function find(n) {
  n = n.replace('edge_hunter_', 'edge_').replace('scav_toro_', 'scav_torso_').replace('scav_boot_', 'scav_boots_');
  const ex = n.match(/^(duty|freedom)_exo_(helmet|suit|gloves|boots)$/);
  if (ex) return ({ helmet: 'helmet', suit: 'torso', gloves: 'gloves', boots: 'boots' })[ex[2]] + '/' + ex[1] + '_exo_026';
  for (const s of ['torso', 'legs', 'helmet', 'mask', 'gloves', 'boots', 'back']) if (pieces[s + '/' + n]) return s + '/' + n;
  const p = n.split('_')[0]; if (PRE[p] && byName[n.replace(p + '_', PRE[p] + '_')]) return byName[n.replace(p + '_', PRE[p] + '_')];
  return byName[n] || null;
}
const sets = {};
for (const r of rows('sets.tsv').slice(1)) {
  const [s, f] = r[0].split('/'); sets[s] = sets[s] || { name: s, pieces: [], bonus: {} };
  if (f.startsWith('pieces')) { const k = find(r[1]); if (!k) throw new Error('no armour row for ' + r[1]); sets[s].pieces.push(k); pieces[k].set = s; }
  if (f.startsWith('bonus') && mods[r[1]]) sets[s].bonus[mods[r[1]].kind] = (sets[s].bonus[mods[r[1]].kind] || 0) + mods[r[1]].value;
}

// A kit: pieces by slot, a set bonus if the pieces are one whole set, optional best rolls.
// Isolation a rank of Resistance adds.
const RESISTANCE = 0.05;
const BASE = { pocket_slots: 1, pocket_slot_size: 1, ammo_bags: 3, artefact_slots: 0 };
function kit(keys, bonus = {}, gold = false) {
  const k = { kg: 0, oxygen: 0, zone: { chest: 0, back: 0, arms: 0, legs: 0, head: 0, hands: 0, feet: 0 }, iso: {}, m: { ...BASE } };
  const add = (kind, v) => { k.m[kind] = (k.m[kind] || 0) + v; };
  for (const key of keys) {
    const p = pieces[key]; if (!p) continue; k.kg += p.kg; k.oxygen += p.oxygen;
    let a = p.armor, iso = p.iso, back = p.back;
    for (const [kind, v] of Object.entries(p.built)) add(kind, v);
    if (gold) { // the three strongest rolls of the kinds that change a fight
      const pick = ['armor', 'isolation', 'back_armor', ...p.rolls.filter(x => !['armor', 'isolation', 'back_armor'].includes(x))].filter(x => p.rolls.includes(x)).slice(0, 3);
      for (const kind of pick) { const best = rolls[kind].reduce((x, y) => Math.abs(y) > Math.abs(x) ? y : x);
        if (kind === 'armor') a += best; else if (kind === 'isolation') iso += best; else if (kind === 'back_armor') back += best; else add(kind, best); }
    }
    if (p.slot === 'torso') { k.zone.chest = a; k.zone.back += back + (a - p.armor); k.zone.arms = p.arms + (a - p.armor); k.iso.body = iso; }
    if (p.slot === 'back') k.zone.back += (gold && p.rolls.includes('back_armor')) ? back : 0;
    if (p.slot === 'legs') { k.zone.legs = a; k.iso.legs = iso; }
    if (p.slot === 'helmet') { k.zone.head = a; k.iso.head = iso; }
    if (p.slot === 'mask') { k.iso.face = iso; }
    if (p.slot === 'gloves') { k.zone.hands = a; k.iso.hands = iso; }
    if (p.slot === 'boots') { k.zone.feet = a; k.iso.feet = iso; }
  }
  for (const [kind, v] of Object.entries(bonus)) add(kind, v);
  // An oxygen tank is always played with its skills (the owner, 2026-12-17): Tank Container's artefact
  // container and Tank Pocket's pockets, one rank with a level 1 tank, two above (docs/notes/technical-skills.md).
  // While the tank is on: Deep Breaths, sprint cost -40%; Steady Breath, sway -20%; Oxygen Rush, +10% speed
  // for 20 s after every 20 s of use.
  const tank = keys.map(key => pieces[key]).find(p => p && p.oxygen && p.slot === 'back');
  // Pockets and artefact containers share six quick places, and a pocket holds five units at most
  // (docs/notes/technical-skills.md): the tank's ranks go to pockets while there is room, else to depth.
  if (tank) { k.tank = tank; add('artefact_slots', 1); const ranks = tank.level === 1 ? 1 : 2;
    add(k.m.pocket_slots + ranks + k.m.artefact_slots <= 6 ? 'pocket_slots' : 'pocket_slot_size', ranks); }
  k.m.pocket_slots = Math.min(6, k.m.pocket_slots); k.m.pocket_slot_size = Math.min(5, k.m.pocket_slot_size);
  k.m.artefact_slots = Math.min(k.m.artefact_slots, 6 - k.m.pocket_slots);
  const parts = ['body', 'legs', 'head', 'hands', 'feet'].map(x => k.iso[x] || 0);
  k.isoMean = mean(parts); k.isoMin = Math.min(...parts);
  // Anomaly damage taken, averaged over the five covered parts, with r ranks of Resistance.
  k.anomaly = r => mean(parts.map(x => 1 - Math.min(1, x + RESISTANCE * r)));
  k.units = k.m.pocket_slots * k.m.pocket_slot_size;
  return k;
}

// Weapons
const stats = A.table(path.join(DIR, 'weapon-stats.tsv')), ammos = A.table(path.join(DIR, 'ammo.tsv'));
const CLASS = { 8: 'Rifle', 13: 'Sniper', 14: 'Shotgun', 15: 'SMG', 16: 'MG', 17: 'Pistol' };
const guns = Object.keys(DATA.weapons).filter(k => stats[k] && stats[k].level && ammos[DATA.default_ammo[k]]).map(k => {
  const w = stats[k], round = DATA.default_ammo[k];
  return { key: k, name: DATA.weapons[k].name, w, cls: CLASS[DATA.weapons[k].category], level: level(w.level), ammo: A.ammo(ammos[round], round, DATA.ammo) };
});
const target = (zone, a) => E.makeTarget({ body: DATA.body, armour: { [zone]: { ranged: a } } });
const hits = (g, zone, a, d = 20) => { const r = A.evaluate(g.w, g.ammo, d, zone, null, target(zone, a)); return Number.isFinite(r.shots) ? r.shots : 99; };
// Measured over 3.65 million shots of public matches, 2026-11-25 to 2026-12-16: automatic rifles hit 18.4% at an
// average kill distance of 16 m, whatever their fire rate above 350 rounds a minute; rifles at 350 or less hit
// 23.8%; bolt and semi-automatic sniper rifles 31.7% at 27 m. Only the average is measured: the shape by range
// is an assumption.
const ACC = { 10: 0.22, 20: 0.18, 40: 0.12, 70: 0.07 };
const interval = g => A.interval(g.w);
// Three things move the share of rounds that hit, all assumptions until measured shots and hits replace them:
// - a weapon at 350 rounds a minute or less has each shot better aimed: x1.3 (measured, above);
// - a shotgun's cone: half again;
// - a slow bullet needs a lead on a moving target (the owner, 2026-12-17: "bullet speed affects medium
//   range fights a lot", the VSS): its flight time against that of an 800 m/s round, 0.15 s costing half.
const REF_SPEED = 800, LEAD = 0.15;
const speedFactor = (g, d) => (1 + d / (REF_SPEED * LEAD)) / (1 + d / ((g.ammo.muzzle_speed || REF_SPEED) * LEAD));
const paceFactor = g => g.w.rpm <= 350 ? 1.3 : 1;
// - its recoil character, as measured in the camera model against a Normal weapon of the class at the same
//   fire rate (the recoil tests of scripts/weapon-balance/audit.test.js print these);
// - a scoped sniper rifle's aimed shot: its own row, before the bullet's speed.
const CHARACTER = { Tapper: { 10: 0.86, 20: 1.14, 40: 1.31, 70: 1.14 }, 'S curve': { 10: 0.97, 20: 0.95, 40: 0.94, 70: 0.98 },
  Laser: { 10: 1.27, 20: 1.25, 40: 1.23, 70: 1.08 }, Wild: { 10: 0.95, 20: 0.92, 40: 0.90, 70: 0.93 } };
const character = {}; for (const row of rows('characters.tsv', __dirname).slice(1)) character[row[0]] = row[1];
const charFactor = (g, d) => (CHARACTER[character[g.key]] || {})[d] || 1;
const SCOPED = { 10: 0.35, 20: 0.35, 40: 0.3, 70: 0.25 };
const acc = (g, d) => Math.min(0.9, (g.cls === 'Sniper' && g.w.rpm <= 350 ? SCOPED[d] : ACC[d] * paceFactor(g) * (g.cls === 'Shotgun' ? 1.5 : 1) * charFactor(g, d)) * speedFactor(g, d));
// A level's vests (copies left out), lightest first: the armour every kill time is measured against.
const levelVests = L => Object.values(pieces).filter(p => p.level === L && p.grade > 0 && !p.copy && p.slot === 'torso').map(p => p.armor).sort((a, b) => a - b);
// Aim, then the rounds a kill takes at that accuracy. Reloads are not counted (the owner, 2026-12-17:
// reloads do not decide medium range); a small magazine is judged by kills a magazine instead.
function killTime(g, a, d) {
  const h = hits(g, 'front', a, d); if (h > 90) return { time: NaN, rounds: NaN };
  const rounds = Math.ceil(h / acc(g, d));
  return { rounds, time: g.w.aim_time + (rounds - 1) * interval(g) };
}

const out = []; const P = s => out.push(s);
const f2 = v => Number.isFinite(v) ? (Math.round(v * 100) / 100).toString() : '-';
const pct = v => Math.round(v * 100) + '%';
const modText = m => Object.entries(m).filter(([k, v]) => !(k in BASE) && v).map(([k, v]) => `${k} ${v > 0 ? '+' : ''}${f2(v)}`).join(', ');

P('# Kit model report\n');
P(`Tables: \`${path.relative(process.cwd(), DIR)}\`. Base kit: ${BASE.pocket_slots} pocket of ${BASE.pocket_slot_size}, ${BASE.ammo_bags} ammo bags, no artefact container.`);
P("A kit with an oxygen tank is counted with the tank's skills: one more artefact container and one more pocket (two with a level 2 or 3 tank), or pocket depth when the six quick places are full. Pockets and containers are capped at six places together, a pocket at five units.");
P('Hits are chest hits at 20 m with default ammo unless said. "Gold" is every piece with its three strongest rolls.\n');

for (const L of [1, 2, 3]) {
  const own = guns.filter(g => g.level === L && g.cls !== 'Pistol');
  const cls = c => own.filter(g => g.cls === c);
  const medHits = (list, zone, a) => list.length ? median(list.map(g => hits(g, zone, a))) : NaN;
  P(`## Level ${L}\n`);
  P('### Sets\n');
  P('| Set | Gr. | Kg | Chest | Back | Arms | Legs | Head | Iso mean | Anomaly dmg, 0 / 5 Resistance | Pockets | Bags | Art. | Oxygen | SMG | Rifle | Shotgun | Sniper | Gold chest | Gold SMG | Bonuses | Set bonus |');
  P('|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|');
  const list = Object.values(sets).map(s => ({ s, g: Math.max(...s.pieces.map(k => pieces[k].grade)) })).filter(x => level(x.g) === L && x.g > 0).sort((a, b) => a.g - b.g);
  for (const { s, g } of list) {
    const k = kit(s.pieces, s.bonus), gk = kit(s.pieces, s.bonus, true), z = k.zone;
    P(`| ${s.name} | ${g} | ${f2(k.kg)} | ${f2(z.chest)} | ${f2(z.back)} | ${f2(z.arms)} | ${f2(z.legs)} | ${f2(z.head)} | ${f2(k.isoMean)} | ${pct(k.anomaly(0))} / ${pct(k.anomaly(5))} | ${k.m.pocket_slots} x ${k.m.pocket_slot_size} | ${k.m.ammo_bags} | ${k.m.artefact_slots} | ${k.tank ? k.oxygen + ' s' : '-'} | ${f2(medHits(cls('SMG'), 'front', z.chest))} | ${f2(medHits(cls('Rifle'), 'front', z.chest))} | ${f2(medHits(cls('Shotgun'), 'front', z.chest))} | ${f2(medHits(cls('Sniper'), 'front', z.chest))} | ${f2(gk.zone.chest)} | ${f2(medHits(cls('SMG'), 'front', gk.zone.chest))} | ${modText(kit(s.pieces).m)} | ${Object.entries(s.bonus).map(([kd, v]) => `${kd} ${v > 0 ? "+" : ""}${f2(v)}`).join(", ")} |`);
  }
  // Rule 5: a whole set against the best mixed kit, axis by axis.
  P('\n### A whole set against the best mixed kit\n');
  P('The best mixed kit takes, slot by slot, the level\'s best piece for that one measure (copies left out).\n');
  P('| Measure | Best mixed kit | Best set, no bonus | Best set, with bonus | Set |');
  P('|---|---:|---:|---:|---|');
  const pool = Object.values(pieces).filter(p => p.level === L && p.grade > 0 && !p.copy);
  const SLOTS = ['torso', 'legs', 'helmet', 'mask', 'gloves', 'boots', 'back'];
  const AX = [
    ['Chest armour', p => p.slot === 'torso' ? p.armor : 0, k => k.zone.chest],
    ['Back armour', p => p.slot === 'torso' ? p.back : 0, k => k.zone.back],
    ['Isolation, mean', p => p.iso, k => k.isoMean],
    ['Pocket units', null, k => k.units, ['pocket_slots', 'pocket_slot_size']],
    ['Ammo bags', null, k => k.m.ammo_bags, ['ammo_bags']],
    ['Artefact containers', null, k => k.m.artefact_slots, ['artefact_slots']],
    ['Movement speed', null, k => k.m.movement_speed || 0, ['movement_speed']],
    ['Quiet steps', null, k => k.m.quiet_steps || 0, ['quiet_steps']],
    ['Crouch speed', null, k => k.m.crouch_speed || 0, ['crouch_speed']],
    ['Backpedal speed', null, k => k.m.backpedal_speed || 0, ['backpedal_speed']],
    ['Sprint cost', null, k => -(k.m.stamina_spending_speed || 0), ['stamina_spending_speed']],
    ['Aim time', null, k => -(k.m.aim_time || 0), ['aim_time']],
    ['Recoil', null, k => -(k.m.recoil || 0), ['recoil']],
    ['Reload speed', null, k => k.m.reload_speed || 0, ['reload_speed']],
    ['Blast damage', null, k => -(k.m.blast_damage || 0), ['blast_damage']],
    ['Lightest full kit, kg', p => -p.kg, k => -k.kg],
  ];
  for (const [name, score, value, kinds] of AX) {
    const sc = score || (p => kinds.reduce((a, kd) => a + Math.abs(p.built[kd] || 0), 0));
    const mix = SLOTS.map(sl => pool.filter(p => p.slot === sl).sort((a, b) => sc(b) - sc(a) || a.kg - b.kg)[0]).filter(Boolean).map(p => p.key);
    const best = (withBonus) => list.map(({ s }) => ({ s, v: value(kit(s.pieces, withBonus ? s.bonus : {})) })).sort((a, b) => b.v - a.v)[0];
    const a = best(false), b = best(true);
    P(`| ${name} | ${f2(Math.abs(value(kit(mix))))} | ${a ? f2(Math.abs(a.v)) : '-'} | ${b ? f2(Math.abs(b.v)) : '-'} | ${b ? b.s.name : '-'} |`);
  }
  // Min-max: all in on one thing. Per slot the piece that gives most of it, built in or as its best roll
  // (a piece cannot roll a kind it has built in), plus the booster that feeds it.
  P('\n### All in on one thing\n');
  P('The most a kit of this level can stack of one bonus: per slot the best piece, built in or rolled, plus a booster. Then what that kit is left with.\n');
  P('| All in on | From pieces | Of that, rolls | Booster | Total | Chest armour of that kit | Its weight |'); P('|---|---:|---:|---:|---:|---:|---:|');
  const BOOST = { movement_speed: 0.05, stamina_regeneration_speed: 0.1, health_regeneration_speed: 0.3, max_carried_weight: 5, breath_vibration: -0.2, artefact_search_time: -0.25 };
  for (const kd of ['movement_speed', 'movement_speed_when_aiming', 'backpedal_speed', 'crouch_speed', 'quiet_steps', 'stamina_spending_speed', 'stamina_regeneration_speed', 'aim_time', 'recoil', 'reload_speed', 'dispersion', 'blast_damage', 'hit_slow', 'health_regeneration_speed', 'max_carried_weight', 'artefact_search_time']) {
    let total = 0, rolled = 0, chest = 0, kg = 0;
    for (const sl of SLOTS) {
      const best = pool.filter(p => p.slot === sl).map(p => { const b = Math.abs(p.built[kd] || 0); const ro = !b && p.rolls.includes(kd) ? Math.max(...rolls[kd].map(Math.abs)) : 0; return { p, v: b || ro, ro }; }).sort((a, b) => b.v - a.v || a.p.kg - b.p.kg)[0];
      if (!best || !best.v) continue; total += best.v; rolled += best.ro; kg += best.p.kg; if (sl === 'torso') chest = best.p.armor;
    }
    if (!total) continue; const bo = Math.abs(BOOST[kd] || 0);
    P(`| ${kd} | ${f2(total)} | ${f2(rolled)} | ${bo ? f2(bo) : '-'} | ${f2(total + bo)} | ${chest ? f2(chest) : 'any vest'} | ${f2(kg)} kg of those pieces |`);
  }
  // Rolls by slot
  P('\n### What each slot can roll\n');
  P('| Slot | Kinds (strengths) |'); P('|---|---|');
  for (const sl of SLOTS) {
    const kinds = new Map();
    for (const p of pool.filter(p => p.slot === sl)) for (const kd of p.rolls) kinds.set(kd, (kinds.get(kd) || 0) + 1);
    const n = pool.filter(p => p.slot === sl).length;
    P(`| ${sl} (${n}) | ${[...kinds].map(([kd, c]) => `${kd} ${rolls[kd].map(f2).join('/')}${c < n ? ` (${c} of ${n})` : ''}`).join('; ')} |`);
  }
  // Weapons
  const vests = levelVests(L);
  const light = vests[0], mid = median(vests), heavy = vests[vests.length - 1];
  const nextVests = Object.values(pieces).filter(p => p.level === L + 1 && p.slot === 'torso' && !p.copy).map(p => p.armor);
  const nextMid = nextVests.length ? median(nextVests) : NaN;
  P(`\n### Weapons\n\nVests of the level: lightest ${f2(light)}, median ${f2(mid)}, heaviest ${f2(heavy)}${nextVests.length ? `; next level's median ${f2(nextMid)}` : ''}.`);
  P('Rounds and time are at the accuracy assumed for the range (22%, 18%, 12%, 7% at 10, 20, 40, 70 m for an automatic weapon with an 800 m/s bullet, from measured hit shares; better for slow fire, worse for slower bullets, shotguns half again, and moved by the recoil character), with aim time, without reloads.\n');
  P('| Weapon | Class | Recoil | Gr. | Hits: light / median / heavy | Next level | Bullet m/s | Hit share at 40 m | Rounds at 20 m | Magazine | Kills a magazine | Kill time 10 m | 20 m | 40 m | 70 m | Ammo |');
  P('|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|');
  const t = (g, d) => { const k = killTime(g, mid, d); return Number.isFinite(k.time) ? f2(k.time) + ' s' : '-'; };
  for (const g of own.sort((a, b) => a.cls.localeCompare(b.cls) || a.w.level - b.w.level)) {
    const h = hits(g, 'front', mid), n = killTime(g, mid, 20).rounds;
    P(`| ${g.name} | ${g.cls} | ${character[g.key] || 'Normal'} | ${g.w.level} | ${hits(g, 'front', light)} / ${h} / ${hits(g, 'front', heavy)} | ${nextVests.length ? hits(g, 'front', nextMid) : '-'} | ${g.ammo.muzzle_speed} | ${pct(acc(g, 40))} | ${n} | ${g.w.magazine} | ${f2(g.w.magazine / n)} | ${t(g, 10)} | ${t(g, 20)} | ${t(g, 40)} | ${t(g, 70)} | ${(DATA.compat[g.key] || []).length} |`);
  }
  P('\n| Class | Weapons | Median kill time 10 m | 20 m | 40 m | 70 m |'); P('|---|---:|---:|---:|---:|---:|');
  for (const c of ['SMG', 'Rifle', 'Shotgun', 'Sniper', 'MG']) { const l = cls(c); if (!l.length) continue;
    const mt = d => { const v = l.map(g => killTime(g, mid, d).time).filter(Number.isFinite); return v.length ? f2(median(v)) + ' s' : '-'; };
    P(`| ${c} | ${l.length} | ${mt(10)} | ${mt(20)} | ${mt(40)} | ${mt(70)} |`); }
  // Every weapon playable: where each one is at its best, and whether a peer beats it on everything.
  P('\n### Is every weapon playable\n');
  P('Best range: where the weapon is closest to the fastest primary of its level. Behind best: how much slower it is there. Beaten by: a peer of its class and level at least as good on kill time at all four ranges, kills a magazine, aim time, reload and weight, and better on one.\n');
  P('| Weapon | Class | Best range | Behind the level\'s best there | Behind its class\'s best there | Beaten on everything by |'); P('|---|---|---:|---:|---:|---|');
  {
    const RANGES = [10, 20, 40, 70];
    const kt = new Map(own.map(g => [g.key, RANGES.map(d => killTime(g, mid, d).time)]));
    const bestAt = (list, i) => Math.min(...list.map(g => kt.get(g.key)[i]).filter(Number.isFinite));
    const measures = g => [...kt.get(g.key).map(v => Number.isFinite(v) ? v : 1e9), -g.w.magazine / killTime(g, mid, 20).rounds, g.w.aim_time, g.w.reload, g.w.weight];
    const flagged = [];
    for (const g of own) {
      const t = kt.get(g.key); let bi = 0, br = Infinity;
      RANGES.forEach((d, i) => { const ratio = t[i] / bestAt(own, i); if (ratio < br) { br = ratio; bi = i; } });
      const cr = t[bi] / bestAt(cls(g.cls), bi);
      const m = measures(g);
      const beaten = cls(g.cls).filter(o => o !== g).filter(o => { const n = measures(o); return n.every((v, i) => v <= m[i]) && n.some((v, i) => v < m[i]); }).map(o => o.name);
      flagged.push({ g, d: RANGES[bi], br, cr, beaten });
    }
    for (const x of flagged.sort((a, b) => b.br - a.br)) P(`| ${x.g.name} | ${x.g.cls} | ${x.d} m | ${Math.round((x.br - 1) * 100)}% | ${Math.round((x.cr - 1) * 100)}% | ${x.beaten.join(', ')} |`);
  }
  // Small magazines: what covers for the missing rounds.
  P('\n### Automatic weapons with a small magazine\n');
  P('Against its class at this level: a 20-round weapon should make up its kills a magazine with fewer hits, a faster reload, a faster aim or less weight.\n');
  P('| Weapon | Class | Magazine | Kills a magazine | Class median | Hits | Class median | Reload | Class median | Aim | Class median | Kg | Class median |'); P('|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|');
  for (const c of ['SMG', 'Rifle']) { const l = cls(c).filter(g => g.w.rpm >= 450); if (l.length < 2) continue;
    const big = l.filter(g => g.w.magazine >= 25); const ref = big.length ? big : l;
    const kpm = g => g.w.magazine / killTime(g, mid, 20).rounds;
    const md = fn => f2(median(ref.map(fn)));
    for (const g of l.filter(g => g.w.magazine < 25)) P(`| ${g.name} | ${c} | ${g.w.magazine} | ${f2(kpm(g))} | ${md(kpm)} | ${hits(g, 'front', mid)} | ${md(x => hits(x, 'front', mid))} | ${f2(g.w.reload)} s | ${md(x => x.w.reload)} s | ${f2(g.w.aim_time)} s | ${md(x => x.w.aim_time)} s | ${f2(g.w.weight)} | ${md(x => x.w.weight)} |`);
  }
  // Pieces outside sets
  P('\n### Pieces outside sets\n'); P('| Piece | Gr. | Kg | Armour | Iso | Built in |'); P('|---|---:|---:|---:|---:|---|');
  for (const p of pool.filter(p => !p.set).sort((a, b) => a.slot.localeCompare(b.slot) || a.grade - b.grade)) P(`| ${p.key} | ${p.grade} | ${f2(p.kg)} | ${f2(p.armor)} | ${f2(p.iso)} | ${modText(p.built)}${p.oxygen ? `, oxygen ${p.oxygen} s` : ''} |`);
  P('');
}
P('## Boosters\n'); P('| Booster | Effects |'); P('|---|---|');
const BR = rows('boosters.tsv'); for (const r of BR.slice(1)) P(`| ${r[0]} | ${r.slice(2).map(id => mods[id] ? `${mods[id].kind} ${mods[id].value > 0 ? '+' : ''}${f2(mods[id].value)}` : '').filter(Boolean).join(', ')} |`);
if (require.main === module) process.stdout.write(out.join('\n') + '\n');
module.exports = { sets, pieces, guns, kit, killTime, levelVests, median };
