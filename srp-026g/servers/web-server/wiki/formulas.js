"use strict";
// The wiki's formulas page (src/formulas.rs): each card with a `data-fx` box gets its controls
// and its live result here, from the page's game data (#formulas-data) and the damage
// calculator's engine (/wiki/formulas-engine.js: scripts/damage-calc/engine.js, loaded first).
// The page's own words in the reader's language (site-texts/words.js).
const PAGE_WORDS = JSON.parse(document.getElementById("page-words").textContent);
const Tc = (context, english) => PAGE_WORDS[context]?.[english] ?? english;
const T = english => PAGE_WORDS[""]?.[english] ?? english;
const Tf = (english, values) => (PAGE_WORDS[""]?.[english] ?? english)
  .replace(/\{(\w+)\}/g, (place, name) => (name in values ? String(values[name]) : place));

const DATA = JSON.parse(document.getElementById("formulas-data").textContent);
const S = Tc("unit", "s"), M = Tc("unit", "m"), KG = Tc("unit", "kg");
const num = (x, d = 1) => String(+Number(x).toFixed(d));
const hp = x => num(x * 100);
const pct = x => num(x * 100) + "%";
const signed = x => (x > 0 ? "+" : x < 0 ? "−" : "") + pct(Math.abs(x));

function el(tag, attrs = {}, ...kids) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === "text") node.textContent = v; else node.setAttribute(k, v);
  }
  for (const kid of kids) if (kid != null) node.append(kid);
  return node;
}

// A row of controls: a label and its control(s).
const row = (label, ...kids) => el("div", { class: "fx-row" }, el("span", { class: "fx-label", text: label }), ...kids);

// Chips, one picked (`value` their values, `labels` their texts); onChange(value).
function chips(values, labels, picked, onChange) {
  const box = el("span", { class: "fx-chips", role: "group" });
  const paint = v => { for (const b of box.children) b.setAttribute("aria-pressed", String(b.dataset.v === String(v))); };
  values.forEach((v, i) => {
    const b = el("button", { type: "button", class: "fx-chip", text: labels[i] });
    b.dataset.v = String(v);
    b.addEventListener("click", () => { paint(v); onChange(v); });
    box.append(b);
  });
  paint(picked);
  return box;
}

// An on/off chip.
function toggle(label, on, onChange) {
  const b = el("button", { type: "button", class: "fx-chip", text: label, "aria-pressed": String(on) });
  b.addEventListener("click", () => { on = !on; b.setAttribute("aria-pressed", String(on)); onChange(on); });
  return b;
}

// A slider with its value shown by `show`.
function slider(min, max, step, value, show, onChange) {
  const out = el("b", { class: "fx-value", text: show(value) });
  const input = el("input", { type: "range", min, max, step, value, class: "fx-range" });
  input.addEventListener("input", () => { const v = +input.value; out.textContent = show(v); onChange(v); });
  return el("span", { class: "fx-slide" }, input, out);
}

// A weapon and its round, as two selects; onChange(weapon, round).
function gunPicker(state, onChange) {
  const weapon = el("select", { class: "fx-select", "aria-label": T("Weapon") });
  const round = el("select", { class: "fx-select", "aria-label": T("Round") });
  for (const w of DATA.weapons) weapon.append(el("option", { value: w.key, text: w.name }));
  const fillRounds = () => {
    const w = DATA.weapons.find(x => x.key === state.weapon);
    round.replaceChildren(...w.rounds.map(r => el("option", { value: r, text: DATA.ammo[r].name })));
    if (!w.rounds.includes(state.round)) state.round = w.rounds[0];
    round.value = state.round;
  };
  weapon.value = state.weapon;
  fillRounds();
  weapon.addEventListener("change", () => { state.weapon = weapon.value; fillRounds(); onChange(); });
  round.addEventListener("change", () => { state.round = round.value; onChange(); });
  return el("div", { class: "fx-row fx-gun" }, weapon, round);
}

const gun = state => {
  const w = DATA.weapons.find(x => x.key === state.weapon);
  return { w, a: DATA.ammo[state.round] };
};
const startGun = () => ({ weapon: DATA.example.weapon, round: DATA.example.round });

// An SVG line chart: `points` [[x, y]], x in [0, xMax], y in [0, yMax]; marks at x; labels.
function chart(points, xMax, yMax, { mark = null, cap = null, xLabel = "", yLabels = [] } = {}) {
  const W = 240, H = 100, x0 = 34, x1 = 232, y0 = 84, y1 = 10;
  const X = x => x0 + (x / xMax) * (x1 - x0), Y = y => y0 - (y / yMax) * (y0 - y1);
  const d = points.map(([x, y], i) => `${i ? "L" : "M"}${X(x).toFixed(1)} ${Y(y).toFixed(1)}`).join("");
  let svg = `<svg viewBox="0 0 ${W} ${H}" aria-hidden="true"><path class="sim-grid" d="M${x0} ${y0}H${x1}M${x0} ${y0}V${y1}"/>`;
  if (cap != null) svg += `<path class="sim-cursor" d="M${x0} ${Y(cap).toFixed(1)}H${x1}"/>`;
  svg += `<path class="sim-curve" d="${d}"/>`;
  if (mark != null) svg += `<path class="sim-cursor" d="M${X(mark[0]).toFixed(1)} ${y0}V${y1}"/><circle class="sim-shot" cx="${X(mark[0]).toFixed(1)}" cy="${Y(mark[1]).toFixed(1)}" r="3.5"/>`;
  for (const [y, text] of yLabels) svg += `<text x="${x0 - 4}" y="${(Y(y) + 3).toFixed(1)}" text-anchor="end">${text}</text>`;
  svg += `<text x="${x1}" y="96" text-anchor="end">${xLabel}</text></svg>`;
  const box = el("div", { class: "fx-chart" });
  box.innerHTML = svg;
  return box;
}

const CARDS = {
  // Damage over distance, then armour.
  bullet(box) {
    const state = { ...startGun(), distance: DATA.example.distance, armour: DATA.example.armour };
    const out = el("div", { class: "fx-out" });
    const paint = () => {
      const { w, a } = gun(state);
      const end = Math.max(100, Math.min(600, Math.ceil(w.w.min_damage_distance * a.k_min_damage_distance * 1.3 / 50) * 50));
      const curve = [];
      for (let d = 0; d <= end; d += end / 60) curve.push([d, bulletAt(w.w, a, d).D]);
      const b = bulletAt(w.w, a, state.distance);
      const after = b.D * armourFactor(state.armour, b.P);
      out.replaceChildren(
        chart(curve, end, b.Dmax * 1.1, { mark: [Math.min(state.distance, end), b.D], xLabel: `${end} ${M}`, yLabels: [[b.Dmax, hp(b.Dmax)], [b.Dmin, hp(b.Dmin)]] }),
        el("p", { class: "fx-result", text: Tf("Damage {damage}, penetration {pierce}: after armour {after}", { damage: hp(b.D), pierce: hp(b.P), after: hp(after) }) }));
    };
    box.append(gunPicker(state, paint),
      row(T("Distance"), slider(0, 400, 5, state.distance, v => `${v} ${M}`, v => { state.distance = v; paint(); })),
      row(T("Armour"), slider(0, 100, 1, Math.round(state.armour * 100), v => String(v), v => { state.armour = v / 100; paint(); })),
      out);
    paint();
  },

  // What a wall keeps, with the wall penetration roll.
  walls(box) {
    const state = { ...startGun(), wall: 0.2, roll: 0 };
    const out = el("div", { class: "fx-out" });
    const paint = () => {
      const { w, a } = gun(state);
      const rolled = { ...w.w, srp_wall_pierce: state.roll };
      const curve = [];
      for (let i = 0; i <= 70; i++) { const b = bulletAt(rolled, a, 0, i / 100); curve.push([i / 100, Math.max(0, b.wall.k)]); }
      const b = bulletAt(rolled, a, 0, state.wall);
      const k = Math.max(0, b.wall.k);
      out.replaceChildren(
        chart(curve, 0.7, 1, { mark: [state.wall, k], xLabel: "70", yLabels: [[1, "100%"], [0, "0"]] }),
        el("p", { class: "fx-result", text: k > 0 ? Tf("Keeps {kept}: damage {before} → {after}", { kept: pct(k), before: hp(b.wall.D), after: hp(b.D) }) : T("Stopped") }));
    };
    box.append(gunPicker(state, paint),
      row(T("Wall armour"), slider(0, 70, 1, 20, v => String(v), v => { state.wall = v / 100; paint(); })),
      row(T("Wall penetration"), chips([0, ...DATA.rolls.wall], ["0", ...DATA.rolls.wall.map(signed)], 0, v => { state.roll = v; paint(); })),
      out);
    paint();
  },

  // The slowdown of a burst of hits over time.
  slow(box) {
    const state = { ...startGun(), roll: 0, hits: 3, spring: false, unflinching: 0, painkiller: false };
    const out = el("div", { class: "fx-out" });
    const { cap, window } = DATA.stagger;
    const paint = () => {
      const { w, a } = gun(state);
      let each = w.stopping_power * (1 + state.roll) * a.k_power;
      if (state.spring) each *= DATA.spring.on;
      if (state.painkiller) each *= 1 - state.unflinching * DATA.unflinching;
      const gap = window / 4, times = Array.from({ length: state.hits }, (_, i) => i * gap);
      const end = times[times.length - 1] + window + 0.2;
      const at = t => Math.min(cap, times.filter(h => h <= t && t < h + window).length * each);
      const curve = [];
      for (let t = 0; t <= end; t += 0.005) curve.push([t, at(t)]);
      const most = Math.max(...curve.map(([, s]) => s));
      out.replaceChildren(
        chart(curve, end, cap, { cap, xLabel: `${num(end)} ${S}`, yLabels: [[cap, pct(cap)], [0, "0"]] }),
        el("p", { class: "fx-result", text: Tf("A hit {each}; the most {most}", { each: pct(each), most: pct(most) }) }));
    };
    box.append(gunPicker(state, paint),
      row(T("Stopping power"), chips([0, ...DATA.rolls.stopping], ["0", ...DATA.rolls.stopping.map(signed)], 0, v => { state.roll = v; paint(); })),
      row(T("Hits"), slider(1, 6, 1, state.hits, v => String(v), v => { state.hits = v; paint(); })),
      row(DATA.names.unflinching, chips([0, 1, 2, 3, 4], ["0", "1", "2", "3", "4"], 0, v => { state.unflinching = v; paint(); }),
        toggle(DATA.names.painkiller, false, v => { state.painkiller = v; paint(); })),
      row("", toggle(DATA.names.spring, false, v => { state.spring = v; paint(); })),
      out);
    paint();
  },

  // Carried weight: speed, sprint stamina, sprint.
  weight(box) {
    const p = DATA.player, state = { kg: 25, bonus: 0 };
    const out = el("p", { class: "fx-result" });
    const paint = () => {
      const most = p.max_weight + state.bonus;
      const share = Math.min(1, Math.max(0, (state.kg - p.min_weight) / (most - p.min_weight)));
      out.textContent = Tf("Speed {speed}, sprint stamina ×{spend}, {sprint}", {
        speed: signed(p.weight_speed * share), spend: num(1 + p.weight_spend * share, 2),
        sprint: state.kg >= most ? T("no sprint") : T("sprint"),
      });
    };
    box.append(
      row(T("Weight"), slider(0, 45, 0.5, state.kg, v => `${v} ${KG}`, v => { state.kg = v; paint(); })),
      row(T("Capacity bonus"), slider(0, 10, 1, 0, v => `+${v} ${KG}`, v => { state.bonus = v; paint(); })),
      out);
    paint();
  },

  // Sprint stamina with the stamina-use rolls.
  stamina(box) {
    const p = DATA.player, state = { bonus: 0 };
    const out = el("p", { class: "fx-result" });
    const paint = () => {
      const use = p.sprint * Math.max(0, 1 + state.bonus);
      out.textContent = Tf("Sprint −{use} a second: a full bar lasts {time}", { use: num(use, 2), time: `${num(100 / use)} ${S}` });
    };
    box.append(row(T("Stamina use"), chips([0, ...DATA.rolls.spend], ["0", ...DATA.rolls.spend.map(signed)], 0, v => { state.bonus = v; paint(); })), out);
    paint();
  },

  // Regeneration with Metabolism, the regeneration bonuses and Full Recovery.
  regeneration(box) {
    const state = { metabolism: 0, bonus: 0, full: false };
    const out = el("div", { class: "fx-out" });
    const paint = () => {
      const lines = DATA.pools.map(pool => {
        const rate = pool.rate * Math.max(0, 1 + state.bonus);
        const delay = Math.max(0, pool.delay - state.metabolism * DATA.metabolism);
        const limit = state.full ? 1 : pool.limit;
        return el("tr", {}, el("th", { text: pool.name }), el("td", { text: `${num(delay)} ${S}` }),
          el("td", { text: `${hp(pool.health * limit)}` }), el("td", { text: `${num(pool.health * limit / rate)} ${S}` }));
      });
      out.replaceChildren(el("div", { class: "table-scroll" }, el("table", { class: "protection" },
        el("thead", {}, el("tr", {}, el("th"), el("th", { text: T("Starts") }), el("th", { text: T("Up to") }), el("th", { text: T("From 0") }))),
        el("tbody", {}, ...lines))));
    };
    box.append(
      row(DATA.names.metabolism, chips([0, 1, 2, 3], ["0", "1", "2", "3"], 0, v => { state.metabolism = v; paint(); })),
      row(T("Regeneration"), chips([0, ...DATA.rolls.regen], ["0", ...DATA.rolls.regen.map(signed)], 0, v => { state.bonus = v; paint(); })),
      row("", toggle(DATA.names.full_recovery, false, v => { state.full = v; paint(); })),
      out);
    paint();
  },

  // The pain a hit takes under the painkiller and the Black Market medkit's relief.
  pain(box) {
    const d = DATA.drugs, state = { painkiller: false, relief: false, potent: 0 };
    const out = el("p", { class: "fx-result" });
    const paint = () => {
      let k = 1;
      if (state.painkiller) k *= Math.max(0, d.painkiller - state.potent * d.potent);
      if (state.relief) k *= d.relief;
      out.textContent = Tf("Pain taken ×{k}", { k: num(k, 3) });
    };
    box.append(
      row("", toggle(d.painkiller_name, false, v => { state.painkiller = v; paint(); }), toggle(d.relief_name, false, v => { state.relief = v; paint(); })),
      row(DATA.names.potent_painkiller, chips([0, 1, 2, 3], ["0", "1", "2", "3"], 0, v => { state.potent = v; paint(); })),
      out);
    paint();
  },

  // The overdose: infection lost over the two reliefs' overlap.
  overdose(box) {
    const out = el("p", { class: "fx-result" });
    const paint = s => {
      const lost = DATA.drugs.overdose * s;
      out.textContent = lost >= 1 ? T("Dead") : Tf("Infection −{lost}", { lost: hp(lost) });
    };
    box.append(row(T("Both at once"), slider(0, 10, 0.5, 2, v => `${v} ${S}`, paint)), out);
    paint(2);
  },
};

// A whole reload with the weapon's reload roll and the kit's reload speed.
CARDS.reload = box => {
  const state = { ...startGun(), roll: 0, speed: 0 };
  const out = el("p", { class: "fx-result" });
  const paint = () => {
    const { w, a } = gun(state);
    const time = w.reload * Math.max(0, 1 + state.roll) / Math.max(0.01, 1 + state.speed);
    out.textContent = w.chamber > 0
      ? Tf("Reload {time}, chambering {chamber}", { time: `${num(time, 2)} ${S}`, chamber: `${num(w.chamber * a.chamber_k, 2)} ${S}` })
      : Tf("Reload {time}", { time: `${num(time, 2)} ${S}` });
  };
  box.append(gunPicker(state, paint),
    row(T("Weapon's roll"), chips([0, ...DATA.rolls.reload], ["0", ...DATA.rolls.reload.map(signed)], 0, v => { state.roll = v; paint(); })),
    row(T("Reload speed"), chips([0, ...DATA.rolls.reload_speed], ["0", ...DATA.rolls.reload_speed.map(signed)], 0, v => { state.speed = v; paint(); })),
    out);
  paint();
};

// A hit's stamina drain, with the trousers' protection roll.
CARDS.stamina_hit = box => {
  const state = { ...startGun(), roll: 0 };
  const out = el("p", { class: "fx-result" });
  const paint = () => {
    const { w, a } = gun(state);
    const drain = w.stamina_damage * a.k_stamina_damage * Math.max(0, 1 + state.roll);
    out.textContent = Tf("A hit: stamina −{drain}", { drain: num(drain) });
  };
  box.append(gunPicker(state, paint),
    row(T("Protection"), chips([0, ...DATA.rolls.stamina_hit], ["0", ...DATA.rolls.stamina_hit.map(signed)], 0, v => { state.roll = v; paint(); })),
    out);
  paint();
};

// A grenade's damage by distance, with the blast protection roll.
CARDS.grenade = box => {
  const g = DATA.grenade, state = { d: 3, roll: 0 };
  const out = el("p", { class: "fx-result" });
  const paint = () => {
    const at = state.d > g.radius ? 0 : g.min + (g.max - g.min) * (g.radius - state.d) / g.radius;
    out.textContent = Tf("A body part takes {damage}", { damage: hp(at * Math.max(0, 1 + state.roll)) });
  };
  box.append(
    row(T("Distance"), slider(0, Math.ceil(g.radius), 0.5, state.d, v => `${v} ${M}`, v => { state.d = v; paint(); })),
    row(T("Blast protection"), chips([0, ...DATA.rolls.blast], ["0", ...DATA.rolls.blast.map(signed)], 0, v => { state.roll = v; paint(); })),
    out);
  paint();
};

// A kill's pay by match level.
CARDS.pay = box => {
  const out = el("p", { class: "fx-result" });
  const top = DATA.pay.length - 1;
  const paint = level => {
    const [silver, xp] = DATA.pay[level];
    out.textContent = Tf("A kill: {silver} silver, {xp} experience", { silver, xp });
  };
  box.append(row(T("Match level"), slider(0, top, 1, top, v => String(v), paint)), out);
  paint(top);
};

// Reroll and upgrade prices by item level.
CARDS.prices = box => {
  const out = el("p", { class: "fx-result" });
  const paint = level => {
    const [reroll, upgrade] = DATA.prices[level];
    out.textContent = Tf("Reroll {reroll}, upgrade {upgrade} silver", { reroll, upgrade });
  };
  box.append(row(T("Item level"), slider(0, DATA.prices.length - 1, 1, 10, v => String(v), paint)), out);
  paint(10);
};

for (const box of document.querySelectorAll("[data-fx]")) {
  const make = CARDS[box.dataset.fx];
  if (make) make(box);
}
