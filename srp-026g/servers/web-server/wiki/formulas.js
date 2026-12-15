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

// `node`'s children replaced by `kids`, a null one left out (the browser's own replaceChildren
// writes "null" for it).
const fill = (node, ...kids) => node.replaceChildren(...kids.filter(kid => kid != null));

// A row of controls: a label (a text, or [icon, text]) and its control(s).
const row = (label, ...kids) => el("div", { class: "fx-row" }, el("span", { class: "fx-label" }, ...[label].flat()), ...kids);

// A thing's game icon before its name: an item's lobby picture, a skill's icon (none: nothing).
const icon = src => (src ? el("img", { class: "fx-icon", src, alt: "" }) : null);
// A modification kind's lobby glyph, drawn in the text's colour (none: nothing).
function glyph(src) {
  if (!src) return null;
  const node = el("span", { class: "glyph fx-glyph", "aria-hidden": "true" });
  node.style.setProperty("--icon", `url('${src}')`);
  return node;
}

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

// A skill's rank chips, 0 to `most` (its ranks in the tree); onChange(rank).
const rankChips = (most, onChange) => {
  const ranks = Array.from({ length: most + 1 }, (_, i) => i);
  return chips(ranks, ranks.map(String), 0, onChange);
};

// An on/off chip, with the icon `src` of what it names if it has one.
function toggle(label, on, onChange, src = null) {
  const b = el("button", { type: "button", class: "fx-chip", "aria-pressed": String(on) }, icon(src), label);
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
// The wiki's icon chooser (picker.js WikiWeaponPicker, the weapons and modifiers pages' own) over
// `entries` ({key, name, cls, level, icon}), put in `row`; it is made once `row` is in the page.
// onChange(the chosen key). Returns set(key) and offer(keys).
let choosers = 0;
function iconChooser(row, entries, value, label, words, onChange) {
  const id = `fx-pick-${choosers++}`;
  const select = el("select", { id, hidden: "" });
  for (const e of entries) select.append(el("option", { value: `${id}-${e.key}`, text: e.name }));
  select.value = `${id}-${value}`;
  const pool = el("div", { hidden: "" }, ...entries.map(e => el("div", {
    id: `${id}-${e.key}`, "data-class": e.cls, "data-level": String(e.level), "data-title": e.name, "data-search-name": e.key,
  }, e.icon ? el("img", { src: e.icon, alt: "" }) : null)));
  row.append(el("div", { class: "fx-pick" }, el("span", { class: "fx-label", id: `${id}-label`, text: label }),
    el("div", { class: "wpick", id: `${id}-picker` }), select, pool));
  let chooser = null;
  queueMicrotask(() => {
    chooser = WikiWeaponPicker(select, [...pool.children], new Intl.Collator(document.documentElement.lang), words);
    chooser.paint();
  });
  select.addEventListener("change", () => { onChange(select.value.slice(id.length + 1)); chooser?.paint(); });
  return {
    set(key) { select.value = `${id}-${key}`; chooser?.paint(); },
    offer(keys) { chooser?.offer(keys.map(key => `${id}-${key}`)); },
  };
}

// The wall armour slider: ticks at each of the game's surfaces (DATA.walls), the value snapping to
// one within 2, and the surfaces at the value named beside it.
function wallSlider(onChange) {
  const walls = DATA.walls.map(w => ({ ...w, at: Math.round(w.armour * 100) }));
  const list = el("datalist", { id: `fx-walls-${choosers++}` }, ...walls.map(w => el("option", { value: String(w.at), label: w.name })));
  const named = v => {
    const here = walls.filter(w => w.at === v).map(w => w.name);
    if (here.length) return here.join(", ");
    const below = walls.filter(w => w.at < v).pop(), above = walls.find(w => w.at > v);
    return [below?.name, above?.name].filter(Boolean).join(" … ");
  };
  const start = walls.find(w => w.at >= 20)?.at ?? 20;
  const most = Math.max(70, ...walls.map(w => w.at));
  const box = slider(0, most, 1, start, v => `${v} · ${named(v)}`, v => onChange(v));
  const input = box.querySelector("input");
  input.setAttribute("list", list.id);
  input.addEventListener("input", () => {
    const near = walls.find(w => Math.abs(w.at - +input.value) <= 2);
    if (near && +input.value !== near.at) { input.value = String(near.at); input.dispatchEvent(new Event("input")); }
  });
  box.append(list);
  queueMicrotask(() => onChange(start));
  return box;
}

// A weapon and (unless `withRound` is false) its round, as the wiki's icon choosers; onChange().
function gunPicker(state, onChange, withRound = true) {
  const row = el("div", { class: "fx-row fx-gun" });
  let round = null;
  const fillRounds = () => {
    const w = DATA.weapons.find(x => x.key === state.weapon);
    if (!w.rounds.includes(state.round)) state.round = w.rounds[0];
    if (round) { round.offer(w.rounds); round.set(state.round); }
  };
  iconChooser(row, DATA.weapons.map(w => ({ key: w.key, name: w.name, cls: w.class, level: w.level, icon: w.icon })),
    state.weapon, T("Weapon"), undefined, key => { state.weapon = key; fillRounds(); onChange(); });
  if (withRound) {
    round = iconChooser(row, Object.entries(DATA.ammo).map(([key, a]) => ({ key, name: a.name, cls: T("Round"), level: a.level, icon: a.icon })),
      state.round, T("Round"), { search: T("Search rounds"), none: T("No rounds match.") }, key => { state.round = key; onChange(); });
  }
  // After both choosers are made (each a microtask after `row` joins the page).
  queueMicrotask(() => queueMicrotask(fillRounds));
  return row;
}

const gun = state => {
  const w = DATA.weapons.find(x => x.key === state.weapon);
  return { w, a: DATA.ammo[state.round] };
};
const startGun = () => ({ weapon: DATA.example.weapon, round: DATA.example.round });
// The farthest a distance slider and the falloff chart go (the owner: no further than 120 m).
const MAX_DISTANCE = 120;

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

// Potent Painkiller lengthens the painkiller's active time by rank (exe patch 94's
// pain_duration_ms), its factor the same at every rank: "10 → 15/16/17 s", and the time a rank gives.
const potentLabel = () => {
  const d = DATA.drugs, ranks = d.potent_s.slice(1).map(s => num(d.painkiller_s + s)).join("/");
  return Tf("{name} (skill): {painkiller} lasts {base} → {ranks}", { name: DATA.names.potent_painkiller, painkiller: d.painkiller_name, base: num(d.painkiller_s), ranks: `${ranks} ${S}` });
};
const lasts = rank => Tf("{name} lasts {time}", { name: DATA.drugs.painkiller_name, time: `${num(DATA.drugs.painkiller_s + (DATA.drugs.potent_s[rank] ?? 0))} ${S}` });

const CARDS = {
  // Damage over distance, then armour.
  bullet(box) {
    const state = { ...startGun(), distance: DATA.example.distance, armour: DATA.example.armour };
    const out = el("div", { class: "fx-out" });
    const paint = () => {
      const { w, a } = gun(state);
      const end = MAX_DISTANCE;
      const curve = [];
      for (let d = 0; d <= end; d += end / 60) curve.push([d, bulletAt(w.w, a, d).D]);
      const b = bulletAt(w.w, a, state.distance);
      const after = b.D * armourFactor(state.armour, b.P);
      fill(out,
        chart(curve, end, b.Dmax * 1.1, { mark: [Math.min(state.distance, end), b.D], xLabel: `${end} ${M}`, yLabels: [[b.Dmax, hp(b.Dmax)], [b.Dmin, hp(b.Dmin)]] }),
        el("p", { class: "fx-result", text: Tf("Damage {damage}, penetration {pierce}: after armour {after}", { damage: hp(b.D), pierce: hp(b.P), after: hp(after) }) }));
    };
    box.append(gunPicker(state, paint),
      row(T("Distance"), slider(0, MAX_DISTANCE, 5, state.distance, v => `${v} ${M}`, v => { state.distance = v; paint(); })),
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
      fill(out,
        chart(curve, 0.7, 1, { mark: [state.wall, k], xLabel: "70", yLabels: [[1, "100%"], [0, "0"]] }),
        el("p", { class: "fx-result", text: k > 0 ? Tf("Keeps {kept}: damage {before} → {after}", { kept: pct(k), before: hp(b.wall.D), after: hp(b.D) }) : T("Stopped") }));
    };
    box.append(gunPicker(state, paint),
      row(T("Wall armour"), wallSlider(v => { state.wall = v / 100; paint(); })),
      row([glyph(DATA.roll_icons.wall), T("Wall penetration")], chips([0, ...DATA.rolls.wall], ["0", ...DATA.rolls.wall.map(signed)], 0, v => { state.roll = v; paint(); })),
      out);
    paint();
  },

  // Hits in a row at the weapon's rate of fire with the picked stopping power roll (0: none; it
  // adds to the weapon's), up to the hit that reaches the cap: the slow after each hit and how far
  // a target moves until the next bullet, running forward and strafing. The slow(t) of the bullets younger than the window; a forward run
  // is at its speed cap, max_speed's walk_fwd × (1 − slow), so it slows at once; a strafe is under
  // it: its clip's rate takes each change of the slow over the ramp, the changes adding up (a
  // second change during a ramp nests), and never above the cap (stagger_and_legs.md).
  slow(box) {
    const rolls = DATA.rolls.stopping;
    const state = { ...DATA.example.slow, roll: rolls[0] ?? 0, spring: false, unflinching: 0, painkiller: false, sum: 0 };
    const out = el("div", { class: "fx-out" });
    const { cap, window, ramp } = DATA.stagger, { run, strafe } = DATA.player;
    const RPM = Tc("unit", "rpm"), MS = Tc("unit", "m/s");
    const paint = () => {
      const { w, a } = gun(state);
      let k = Math.max(0, 1 + state.sum + (state.spring ? DATA.spring.mod : 0));
      if (state.painkiller) k *= 1 - state.unflinching * DATA.unflinching;
      const each = (w.stopping_power + state.roll) * a.k_power * k;
      if (!(each > 0)) { fill(out, el("p", { class: "fx-result", text: T("No slow") })); return; }
      // A hit counts while younger than the window: bullets `gap` apart, at most `fit` of them at once.
      const gap = 60 / w.rpm, fit = Math.max(1, Math.ceil(window / gap - 1e-6));
      // The table ends at the hit that reaches the cap, or at the most hits the window holds.
      const toCap = Math.ceil(cap / each - 1e-6), rows = Math.min(fit, toCap);
      // Bullets at 0, gap, 2 gap ...
      const times = Array.from({ length: rows + 1 }, (_, i) => i * gap);
      const slowAt = t => Math.min(cap, times.filter(h => h <= t && t < h + window).length * each);
      const changes = [...new Set(times.flatMap(h => [h, h + window]))].sort((x, y) => x - y)
        .map(t => [t, slowAt(t) - slowAt(t - 1e-9)]).filter(([, d]) => d !== 0);
      const forward = t => run * (1 - slowAt(t));
      const side = t => Math.min(forward(t), strafe * (1 - changes.reduce((s, [at, d]) => s + d * Math.min(1, Math.max(0, (t - at) / ramp)), 0)));
      // The cm a target moves from the n-th bullet to the next (0: the gap before the first), in
      // hundredths of the gap.
      const span = n => { let f = 0, s = 0; for (let i = 0.5; i < 100; i++) { const t = (n - 1 + i / 100) * gap; f += forward(t); s += side(t); } return [f * gap, s * gap]; };
      const body = Array.from({ length: rows + 1 }, (_, n) => {
        const [f, s] = span(n);
        return [String(n), num(Math.min(cap, n * each) * 100), num(f), num(s)];
      });
      const result = toCap === 1 ? T("One hit reaches the cap")
        : toCap > fit ? T("Never at the cap at its rate of fire")
          : Tf("Hits to the cap: {n}", { n: toCap });
      const target = { run: `${num(run, 2)} ${MS}`, strafe: `${num(strafe, 2)} ${MS}`, gap: `${num(gap, 3)} ${S}`, rpm: `${w.rpm} ${RPM}` };
      fill(out,
        table([T("Hits"), T("Slow, %"), T("Forward, cm"), T("Strafe, cm")], body),
        el("p", { style: "margin: 0.3em 0" }, el("small", { text: Tf("The target runs {run} forward, {strafe} sideways; a bullet every {gap} ({rpm})", target) })),
        el("p", { class: "fx-result", text: result }),
        toCap > fit ? el("p", { class: "f", text: Tf("At {rpm}, hits within {window}: at most {n}", { rpm: `${w.rpm} ${RPM}`, n: fit, window: `${num(window)} ${S}` }) }) : null);
    };
    box.append(gunPicker(state, paint),
      row([glyph(DATA.roll_icons.stopping), T("Weapon's stopping power roll")], chips([0, ...rolls], ["0", ...rolls.map(signed)], state.roll, v => { state.roll = v; paint(); })),
      out,
      sources("artefact_synergy", v => { state.sum = v; paint(); }),
      row([icon(DATA.icons.spring), Tf("{name} (artefact, while active): slow × {k}", { name: DATA.names.spring, k: num(Math.max(0, 1 + DATA.spring.mod)) })],
        toggle(DATA.names.spring, false, v => { state.spring = v; paint(); }, DATA.icons.spring)),
      row([icon(DATA.icons.unflinching), Tf("{name} (skill, with {painkiller} active): slow × {list} by rank", { name: DATA.names.unflinching, painkiller: DATA.names.painkiller,
        list: Array.from({ length: DATA.ranks.unflinching }, (_, i) => num(1 - (i + 1) * DATA.unflinching)).join(" / ") })],
        rankChips(DATA.ranks.unflinching, v => { state.unflinching = v; paint(); }),
        toggle(DATA.names.painkiller, false, v => { state.painkiller = v; paint(); }, DATA.icons.painkiller)));
    paint();
  },

  // Carried weight: speed, sprint stamina, sprint.
  // Carried weight (player_stamina::update_weight_modifiers 0x329B20): t = (W − min) ÷ (limit − min)
  // in [0, 1], the limit max + modifier 5; speed (modifier 4) −0.2 × max(0, 1 + modifier 26) × t,
  // none with modifier 32; sprint spending (modifier 19) × (1 + 1.5 t). No sprint at W ≥ limit
  // (is_overburdened 0x329C60) unless modifier 31, never with modifier 32 (can_sprint 0x2DBFC4).
  weight(box) {
    const p = DATA.player, state = { kg: 25, bonus: 0, cut: 0, overload: 0, heavy: 0 };
    const out = el("p", { class: "fx-result" });
    const flag = v => (v > 0 ? "1" : "0");
    const paint = () => {
      const most = p.max_weight + state.bonus;
      const t = Math.min(1, Math.max(0, (state.kg - p.min_weight) / (most - p.min_weight)));
      const speed = state.heavy > 0 ? 0 : p.weight_speed * Math.max(0, 1 + state.cut) * t;
      const sprints = state.heavy <= 0 && (state.kg < most || state.overload > 0);
      out.textContent = Tf("Capacity {most}: speed {speed}, sprint stamina ×{spend}, {sprint}", {
        most: `${num(most)} ${KG}`, speed: signed(speed), spend: num(1 + p.weight_spend * t, 2),
        sprint: sprints ? T("sprint") : T("no sprint"),
      });
    };
    box.append(
      row(T("Carried"), slider(0, 45, 0.5, state.kg, v => `${v} ${KG}`, v => { state.kg = v; paint(); })),
      sources("max_carried_weight", v => { state.bonus = v; paint(); }, v => `+${num(v)} ${KG}`),
      sources("overweight_penalty", v => { state.cut = v; paint(); }),
      sources("can_sprint", v => { state.overload = v; paint(); }, flag),
      sources("max_carried_weight_ultimate", v => { state.heavy = v; paint(); }, flag),
      out);
    paint();
  },

  // Sprint stamina.
  stamina(box) {
    const p = DATA.player, state = { gear: 0, skill: 0 };
    const out = el("p", { class: "fx-result" });
    const paint = () => {
      const k = Math.max(0, 1 + state.gear) * Math.max(0, 1 + state.skill);
      const use = p.sprint * k;
      out.textContent = Tf("Sprint {base} × {k} = −{use} a second: a full bar lasts {time}", {
        base: num(p.sprint), k: num(k, 2), use: num(use, 2), time: use > 0 ? `${num(100 / use)} ${S}` : "∞" });
    };
    box.append(sources("stamina_spending_speed", v => { state.gear = v; paint(); }),
      sources("stamina_spending_speed_skill", v => { state.skill = v; paint(); }), out);
    paint();
  },

  // Regeneration: Metabolism, the regeneration items, rolls and skills, the delay and limit ones.
  regeneration(box) {
    const state = { metabolism: 0, speed: 0, sooner: 0, raise: 0 };
    const out = el("div", { class: "fx-out" });
    const paint = () => {
      const lines = DATA.pools.map(pool => {
        const rate = pool.rate * Math.max(0, 1 + state.speed);
        const delay = Math.max(0, pool.delay - state.metabolism * DATA.metabolism + state.sooner);
        const limit = Math.min(1, pool.limit + Math.max(0, state.raise));
        return el("tr", {}, el("th", { text: pool.name }), el("td", { text: `${num(delay)} ${S}` }),
          el("td", { text: `${hp(pool.health * limit)}` }), el("td", { text: `${num(pool.health * limit / rate)} ${S}` }));
      });
      fill(out, el("div", { class: "table-scroll" }, el("table", { class: "protection" },
        el("thead", {}, el("tr", {}, el("th"), el("th", { text: T("Starts") }), el("th", { text: T("Up to") }), el("th", { text: T("From 0") }))),
        el("tbody", {}, ...lines))));
    };
    box.append(
      row([icon(DATA.icons.metabolism), Tf("{name} (skill): starts {s} sooner a rank", { name: DATA.names.metabolism, s: `${num(DATA.metabolism)} ${S}` })],
        rankChips(DATA.ranks.metabolism, v => { state.metabolism = v; paint(); })),
      sources("health_regeneration_speed", v => { state.speed = v; paint(); }),
      sources("engineer_success_chance", v => { state.sooner = v; paint(); }, v => `${num(v)} ${S}`),
      sources("engineer_use_time", v => { state.raise = v; paint(); }),
      out);
    paint();
  },

  // The pain a hit takes under the painkiller and the Black Market medkit's relief.
  pain(box) {
    const d = DATA.drugs, state = { painkiller: false, relief: false, potent: 0 };
    const out = el("p", { class: "fx-result" });
    const paint = () => {
      let k = 1;
      if (state.painkiller) k *= d.painkiller;
      if (state.relief) k *= d.relief;
      out.textContent = Tf("Pain taken ×{k}", { k: num(k, 3) }) + (state.painkiller ? `; ${lasts(state.potent)}` : "");
    };
    box.append(
      row([icon(DATA.icons.painkiller), Tf("{name}: pain × {k}", { name: d.painkiller_name, k: num(d.painkiller, 2) })], toggle(d.painkiller_name, false, v => { state.painkiller = v; paint(); }, DATA.icons.painkiller)),
      row([icon(DATA.icons.relief), Tf("{name}, after its heal: pain × {k}", { name: d.relief_name, k: num(d.relief, 2) })], toggle(d.relief_name, false, v => { state.relief = v; paint(); }, DATA.icons.relief)),
      row([icon(DATA.icons.potent_painkiller), potentLabel()],
        rankChips(DATA.ranks.potent_painkiller, v => { state.potent = v; paint(); })),
      out);
    paint();
  },

  // The overdose: infection lost over the two reliefs' overlap.
  overdose(box) {
    const out = el("p", { class: "fx-result" });
    const paint = s => {
      const lost = DATA.drugs.overdose * s;
      fill(out, Tf("Infection −{lost}", { lost: hp(Math.min(1, lost)) }), outcome("infection", lost, 1));
    };
    box.append(row(T("Both at once"), slider(0, 10, 0.5, 2, v => `${v} ${S}`, paint)), out);
    paint(2);
  },
};

// One button group ([node, value] pairs, or a bare node between them that is no choice):
// picking one clears the others; picking the picked one again clears it. onPick(its value, or
// null for none).
function oneOf(buttons, onPick) {
  const row = el("div", { class: "fx-items" });
  const choices = buttons.filter(Array.isArray).map(([node]) => node);
  for (const entry of buttons) {
    if (!Array.isArray(entry)) { row.append(entry); continue; }
    const [node, value] = entry;
    node.setAttribute("aria-pressed", "false");
    node.addEventListener("click", () => {
      const on = node.getAttribute("aria-pressed") !== "true";
      for (const other of choices) other.setAttribute("aria-pressed", "false");
      if (on) node.setAttribute("aria-pressed", "true");
      onPick(on ? value : null);
    });
    row.append(node);
  }
  return row;
}

// "roll" before a slot's roll grades, with the glyph of their kind.
const rollMark = src => el("span", { class: "fx-roll" }, glyph(src), el("small", { text: T("roll") }));

// Every source of a kit modifier (DATA.src[param]): each slot one row and one choice, its name once,
// then its pieces' built-in values (icon and value, every piece's name in the title), then "roll"
// and its grades (never both); the boosters and sets as toggles, the skills by rank; onSum(the sum
// the game adds up).
function sources(param, onSum, show = signed) {
  const src = DATA.src[param], parts = new Map();
  const sum = () => [...parts.values()].reduce((a, b) => a + b, 0);
  const set = (key, v) => { parts.set(key, v); onSum(sum()); };
  const box = el("div", { class: "fx-sources" });
  const group = (key, buttons) => oneOf(buttons, v => set(key, v ?? 0));
  // A named button (a booster, a set): its icon, name and value.
  const item = (icon, label, value, title) => el("button", { type: "button", class: "fx-item", title },
    icon ? el("img", { src: icon, alt: "" }) : null, el("span", { text: label }), el("b", { text: show(value) }));
  // A slot's built-in value: its icon and value; the slot's name is the row's.
  const piece = (icon, value, title) => el("button", { type: "button", class: "fx-item fx-piece", title },
    icon ? el("img", { src: icon, alt: "" }) : null, el("b", { text: show(value) }));
  src.slots.forEach((slot, i) => {
    const buttons = slot.built.map(b => [piece(b.icon, b.value, b.names.join(", ")), b.value]);
    if (slot.rolls.length) buttons.push(rollMark(src.roll_icon), ...slot.rolls.map(v => [el("button", { type: "button", class: "fx-chip", text: show(v) }), v]));
    const head = el("span", { class: "fx-label" }, slot.icon ? el("img", { class: "fx-slot", src: slot.icon, alt: "" }) : null, slot.name);
    box.append(el("div", { class: "fx-row" }, head, group(`slot${i}`, buttons)));
  });
  src.boosters.forEach((b, i) => box.append(group(`booster${i}`, [[item(b.icon, b.name, b.value, b.name), b.value]])));
  if (src.sets.length) box.append(group("set", src.sets.map(s => [item(s.icon, s.name, s.value, s.name), s.value])));
  for (const skill of src.skills) {
    box.append(row([icon(skill.icon), Tf("{name} (skill)", { name: skill.name })], chips([0, ...skill.ranks], ["0", ...skill.ranks.map(show)], 0, v => set(skill.name, v))));
  }
  return box;
}

// A whole reload with the weapon's reload roll and the kit's reload speed.
CARDS.reload = box => {
  const state = { ...startGun(), roll: 0, speed: 0 };
  const out = el("p", { class: "fx-result" });
  const paint = () => {
    const { w, a } = gun(state);
    const k = Math.max(0, 1 + state.roll) / Math.max(0.01, 1 + state.speed);
    const time = `${num(w.reload, 2)} × ${num(k, 2)} = ${num(w.reload * k, 2)} ${S}`;
    out.textContent = w.chamber > 0
      ? Tf("Reload {time}, chambering {chamber}", { time, chamber: `${num(w.chamber * a.chamber_k, 2)} ${S}` })
      : Tf("Reload {time}", { time });
  };
  box.append(gunPicker(state, paint),
    row([glyph(DATA.roll_icons.reload), T("Weapon's reload roll")], chips([0, ...DATA.rolls.reload], ["0", ...DATA.rolls.reload.map(signed)], 0, v => { state.roll = v; paint(); })),
    sources("reload_speed", v => { state.speed = v; paint(); }),
    out);
  paint();
};

// A hit's stamina drain, with the protection items and rolls.
CARDS.stamina_hit = box => {
  const state = { ...startGun(), sum: 0 };
  const out = el("p", { class: "fx-result" });
  const paint = () => {
    const { w, a } = gun(state);
    const k = Math.max(0, 1 + state.sum);
    out.textContent = Tf("A hit: stamina −{base} × {k} = −{drain}", { base: num(w.stamina_damage * a.k_stamina_damage), k: num(k, 2), drain: num(w.stamina_damage * a.k_stamina_damage * k) });
  };
  box.append(gunPicker(state, paint), sources("stamina_loss_on_hit", v => { state.sum = v; paint(); }), out);
  paint();
};

// A grenade's damage by distance, with the blast protection.
CARDS.grenade = box => {
  const g = DATA.grenade, state = { d: 3, sum: 0 };
  const out = el("p", { class: "fx-result" });
  const paint = () => {
    const at = state.d > g.radius ? 0 : g.min + (g.max - g.min) * (g.radius - state.d) / g.radius;
    const taken = at * Math.max(0, 1 + state.sum);
    const emptied = g.pools.filter((p, i, all) => all.findIndex(q => q.name === p.name) === i)
      .map(p => [p, outcome(p.key, taken, p.health)]).filter(([, tag]) => tag);
    fill(out, Tf("A body part takes {damage}", { damage: hp(taken) }),
      ...emptied.map(([p, tag]) => el("span", { class: "fx-emptied" }, ` · ${p.name} `, tag)));
  };
  box.append(
    row(T("Distance"), slider(0, Math.ceil(g.radius), 0.5, state.d, v => `${v} ${M}`, v => { state.d = v; paint(); })),
    sources("srp_blast_damage", v => { state.sum = v; paint(); }),
    out);
  paint();
};

// A hit on one body part: its damage, armour, the pool and the pain it takes, the painkillers,
// and how many such hits empty each (hit_by_type: armour, then each pool's share; a drug's
// protection acts on the pain pool's share, 0x33DB30).
CARDS.parts = box => {
  const d = DATA.drugs, state = { ...startGun(), part: 0, distance: DATA.example.distance, armour: 0, painkiller: false, potent: 0, relief: false, bones: 0, painMax: 0 };
  const out = el("div", { class: "fx-out" });
  const paint = () => {
    const { w, a } = gun(state);
    const p = DATA.parts[state.part];
    const b = bulletAt(w.w, a, state.distance);
    const after = b.D * armourFactor(state.armour, b.P);
    const steps = [Tf("Hits {part}: {damage} after its armour", { part: p.name, damage: hp(after) }),
      Tf("Pain takes {share} of it: {damage}", { share: pct(p.pain), damage: hp(after * p.pain) })];
    let pain = after * p.pain;
    if (state.painkiller) { pain *= d.painkiller; steps.push(Tf("{name} takes it to {damage}", { name: d.painkiller_name, damage: hp(pain) }), lasts(state.potent)); }
    if (state.relief) { pain *= d.relief; steps.push(Tf("{name} takes it to {damage}", { name: d.relief_name, damage: hp(pain) })); }
    const pool = after * p.share, poolMax = p.health * (p.limb ? 1 + state.bones * DATA.strong_bones : 1);
    const painMax = p.pain_health * Math.max(0, 1 + state.painMax);
    fill(out,
      stepList(steps),
      el("p", { class: "fx-tags" }, ...[[p.pool, outcome(p.key, pool, poolMax)], [T("Pain"), outcome("pain", pain, painMax)]]
        .filter(([, tag]) => tag).map(([name, tag]) => el("span", { class: "fx-emptied" }, `${name} `, tag))),
      el("p", { class: "fx-result", text: Tf("{pool} −{hit} of {max}: empty in {n}; pain empty in {m}", {
        pool: p.pool, hit: hp(pool), max: hp(poolMax), n: pool > 0 ? Math.ceil(poolMax / pool - 1e-9) : "∞", m: pain > 0 ? Math.ceil(painMax / pain - 1e-9) : "∞" }) }));
  };
  box.append(
    row(T("Body part"), chips(DATA.parts.map((_, i) => i), DATA.parts.map(p => p.name), 0, v => { state.part = v; paint(); })),
    gunPicker(state, paint),
    row(T("Distance"), slider(0, MAX_DISTANCE, 5, state.distance, v => `${v} ${M}`, v => { state.distance = v; paint(); })),
    row(T("Armour"), slider(0, 100, 1, 0, v => String(v), v => { state.armour = v / 100; paint(); })),
    row([icon(DATA.icons.painkiller), Tf("{name}: pain × {k}", { name: d.painkiller_name, k: num(d.painkiller, 2) })], toggle(d.painkiller_name, false, v => { state.painkiller = v; paint(); }, DATA.icons.painkiller)),
    row([icon(DATA.icons.potent_painkiller), potentLabel()],
      rankChips(DATA.ranks.potent_painkiller, v => { state.potent = v; paint(); })),
    row([icon(DATA.icons.relief), Tf("{name}, after its heal: pain × {k}", { name: d.relief_name, k: num(d.relief, 2) })], toggle(d.relief_name, false, v => { state.relief = v; paint(); }, DATA.icons.relief)),
    row([icon(DATA.icons.strong_bones), Tf("{name} (skill): arms' and legs' health +{p} a rank", { name: DATA.names.strong_bones, p: pct(DATA.strong_bones) })],
      rankChips(DATA.ranks.strong_bones, v => { state.bones = v; paint(); })),
    sources("pain_health", v => { state.painMax = v; paint(); }),
    out);
  paint();
};

// Respawn: the mode's time, the radios and skills.
CARDS.respawn = box => {
  const r = DATA.respawn, state = { base: r.bases[r.bases.length - 1].s, sum: 0 };
  const out = el("p", { class: "fx-result" });
  const paint = () => {
    const k = Math.max(0, 1 + state.sum);
    out.textContent = Tf("Respawn {base} × {k} = {time}", { base: `${state.base} ${S}`, k: num(k, 2), time: `${num(Math.ceil(state.base * k / r.step - 1e-9) * r.step, 2)} ${S}` });
  };
  box.append(
    ...r.bases.map(b => row(b.modes, chips([b.s], [`${b.s} ${S}`], state.base, v => { state.base = v; for (const c of box.querySelectorAll(".fx-base .fx-chip")) c.setAttribute("aria-pressed", String(+c.dataset.v === v)); paint(); }))),
    sources("respawn_time", v => { state.sum = v; paint(); }),
    out);
  for (const r0 of box.querySelectorAll(".fx-row")) if (r0.querySelector(".fx-chips")) r0.classList.add("fx-base");
  paint();
};

// A fall: each foot's damage, the pain, a broken leg, death.
CARDS.fall = box => {
  const f = DATA.falls, state = { h: 7, sum: 0 };
  const out = el("p", { class: "fx-result" });
  const speed = h => Math.sqrt(2 * f.gravity * h);
  const paint = () => {
    const share = Math.min(1, Math.max(0, (speed(state.h) - speed(f.safe)) / (speed(f.fatal) - speed(f.safe))));
    const foot = f.damage * Math.max(0, 1 + state.sum) * share;
    const pain = 2 * foot * f.pain_share, leg = foot * f.leg_share;
    const painTag = outcome("pain", pain, f.pain), legTag = outcome("right_leg", leg, f.leg);
    fill(out, Tf("Each foot {foot}, pain −{pain}", { foot: hp(foot), pain: hp(pain) }),
      painTag ? el("span", { class: "fx-emptied" }, ` · ${T("Pain")} `, painTag) : null,
      legTag ? el("span", { class: "fx-emptied" }, ` · ${T("Legs")} `, legTag) : null);
  };
  box.append(
    row(T("Height"), slider(0, 10, 0.25, state.h, v => `${v} ${M}`, v => { state.h = v; paint(); })),
    sources("fall_damage", v => { state.sum = v; paint(); }),
    out);
  paint();
};

// Aim time: the weapon's, its roll, the kit's aim time sum (items, rolls, skills) and Spring.
CARDS.aim = box => {
  const state = { ...startGun(), roll: 0, aim: 0, spring: 0 };
  const out = el("p", { class: "fx-result" });
  const paint = () => {
    const { w } = gun(state);
    const aim = w.aim_time * Math.max(0, 1 + state.roll) * Math.max(0, 1 + state.aim + state.spring);
    out.textContent = Tf("Aim time {time}", { time: `${num(aim, 2)} ${S}` });
  };
  box.append(gunPicker(state, paint, false),
    row([glyph(DATA.roll_icons.aim), T("Weapon's aim time roll")], chips([0, ...DATA.rolls.aim], ["0", ...DATA.rolls.aim.map(signed)], 0, v => { state.roll = v; paint(); })),
    sources("aim_time", v => { state.aim = v; paint(); }),
    row([icon(DATA.icons.spring), Tf("{name} (artefact): aim time {passive} carried, {active} more while active", { name: DATA.names.spring, passive: signed(DATA.spring.aim[0]), active: signed(DATA.spring.aim[1]) })],
      chips([0, DATA.spring.aim[0], DATA.spring.aim[0] + DATA.spring.aim[1]], ["0", T("carried"), T("active")], 0, v => { state.spring = v; paint(); })),
    out);
  paint();
};

// Breath hold: the player's, × (1 + the kit's breath holding sum).
CARDS.breath = box => {
  const state = { hold: 0 };
  const out = el("p", { class: "fx-result" });
  const paint = () => {
    out.textContent = Tf("Breath hold {time}", { time: `${num(DATA.player.breath_hold * Math.max(0, 1 + state.hold), 1)} ${S}` });
  };
  box.append(sources("breath_holding_time", v => { state.hold = v; paint(); }), out);
  paint();
};

// Sway: × (1 + the kit's breath vibration sum).
CARDS.sway = box => {
  const state = { sway: 0 };
  const out = el("p", { class: "fx-result" });
  const paint = () => { out.textContent = Tf("Sway × {k}", { k: num(Math.max(0, 1 + state.sway), 2) }); };
  box.append(sources("breath_vibration", v => { state.sway = v; paint(); }), out);
  paint();
};

// A sound's level in dB against metres (DATA.sounds: `db` every `step` metres): the normal one
// dashed, `yours` over it (null: not heard), the cut where a sound stops playing, and a dot where
// each curve meets it.
function levelChart(heard, yours) {
  const W = 240, H = 112, x0 = 34, x1 = 232, y0 = 92, y1 = 12, top = 0, floor = -50;
  const xMax = heard.step * (heard.db.length - 1), cut = DATA.sounds.cut;
  const X = x => x0 + (x / xMax) * (x1 - x0), Y = db => y0 - ((Math.max(floor, db) - floor) / (top - floor)) * (y0 - y1);
  const path = points => points.map(([x, db], i) => `${i ? "L" : "M"}${X(x).toFixed(1)} ${Y(db).toFixed(1)}`).join("");
  const dot = reach => (reach > 0 ? `<circle class="sim-shot" cx="${X(reach).toFixed(1)}" cy="${Y(cut).toFixed(1)}" r="3"/>` : "");
  const normal = heard.db.map((db, i) => [i * heard.step, db]);
  let svg = `<svg viewBox="0 0 ${W} ${H}" aria-hidden="true"><path class="sim-grid" d="M${x0} ${y0}H${x1}M${x0} ${y0}V${y1}"/>`;
  svg += `<path class="sim-cursor" d="M${x0} ${Y(cut).toFixed(1)}H${x1}"/>`;
  svg += `<path class="sim-curve series-1" d="${path(normal)}"/>${dot(heard.reach)}`;
  if (yours) svg += `<path class="sim-curve" d="${path(yours.points)}"/>${dot(yours.reach)}`;
  const label = db => (db < 0 ? "−" : "") + num(Math.abs(db), 0) + (db === 0 ? " dB" : "");
  for (const db of [0, -20, cut]) svg += `<text x="${x0 - 4}" y="${(Y(db) + 3).toFixed(1)}" text-anchor="end">${label(db)}</text>`;
  svg += `<text x="${x0}" y="${H - 6}">0</text><text x="${x1}" y="${H - 6}" text-anchor="end">${num(xMax, 0)} ${M}</text></svg>`;
  const box = el("div", { class: "fx-chart" });
  box.innerHTML = svg;
  return box;
}

// Steps and shots: how far the others hear them, outdoors (DATA.sounds, from the game's distance
// curves). Quiet steps (the kit's sum, and each carried Rattle's of the first `most`) play a step
// as a normal one 1 / (1 − q) times as far: heard (1 − q) as far, its curve (1 − q) as wide (a sum
// of 1 or more: as the stock, exe patch 259). An active Rattle multiplies its carrier's steps and
// shots (0: not heard, exe patch 59).
CARDS.steps = box => {
  const r = DATA.rattle, sounds = DATA.sounds;
  const state = { ...startGun(), kit: 0, rattles: 0, active: false, sound: 0 };
  const out = el("div", { class: "fx-out" });
  const gunRow = gunPicker(state, () => paint(), false);
  const paint = () => {
    const shot = state.sound === sounds.steps.length;
    gunRow.hidden = !shot;
    const heard = shot ? sounds.shots[DATA.weapons.find(w => w.key === state.weapon)?.shot] : sounds.steps[state.sound];
    if (!heard) { fill(out); return; }
    const share = r ? state.rattles * r.quiet : 0, q = shot ? 0 : state.kit + share;
    const k = q > 0 && q < 1 ? 1 - q : 1;
    const factor = state.active ? (shot ? r.shots : r.steps) : 1;
    // An active Rattle's factor lowers the curve; it is heard to where the lowered curve meets the cut.
    const lowered = factor > 0 ? 20 * Math.log10(factor) : null;
    let yours = null;
    if (lowered !== null) {
      const points = heard.db.map((db, i) => [i * heard.step * k, db + lowered]);
      const last = points.filter(([, db]) => db > sounds.cut).pop();
      yours = { points, reach: lowered === 0 ? heard.reach * k : last?.[0] ?? 0 };
    }
    const m = x => `${num(x)} ${M}`;
    const parts = [state.kit > 0 ? pct(state.kit) : null, state.rattles ? `${state.rattles} × ${pct(r.quiet)} ${r.name}` : null].filter(Boolean);
    const cut = sounds.cut;
    fill(out, levelChart(heard, yours),
      el("p", { style: "margin: 0" }, el("small", { text: Tf("{cut}: the game stops playing a sound under {share} of its full strength; where a curve crosses this line is how far it is heard",
        { cut: `−${num(-cut, 0)} dB`, share: pct(10 ** (cut / 20)) }) })),
      !shot && parts.length > 1 ? el("p", { class: "fx-chain", text: Tf("Quiet steps {parts} = {sum}", { parts: parts.join(" + "), sum: pct(q) }) }) : null,
      el("p", { class: "fx-result", text: yours && yours.reach > 0 ? Tf("Heard up to {reach} (normal {normal})", { reach: m(yours.reach), normal: m(heard.reach) }) : T("Not heard") }));
  };
  const names = [T("Walking"), T("Sprinting"), T("Crouching"), T("Shot")];
  box.append(sources("srp_quiet_steps", v => { state.kit = v; paint(); }),
    r ? row([icon(r.icon), Tf("{name} (artefact)", { name: r.name })], chips([...Array(r.most + 1).keys(), "active"], [...[...Array(r.most + 1).keys()].map(String), T("active")], 0,
      v => { state.active = v === "active"; state.rattles = state.active ? 0 : v; paint(); })) : null,
    row(T("Sound"), chips(names.map((_, i) => i), names, 0, v => { state.sound = v; paint(); })),
    gunRow, out);
  paint();
};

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

// A room of real players at a match level: their K/D there, who is strong, and the sides the
// lobby's own split deals them to (computed by the server, `rooms::sides`).
CARDS.teams = box => {
  const levels = DATA.teams;
  if (!levels.length) { box.append(el("p", { class: "fx-result", text: T("No players yet") })); return; }
  const out = el("div", { class: "fx-out" });
  const paint = i => {
    const room = levels[i];
    const side = s => room.players.filter(p => p.side === s).map(p => {
      const a = el("a", { href: `/stats?id=${p.id}&lang=${document.documentElement.lang}`, text: p.name });
      return el("li", {}, a, el("b", { text: ` ${num(p.kd, 2)}${p.strong ? " ★" : ""}` }));
    });
    fill(out, el("div", { class: "fx-sides" },
      el("div", {}, el("span", { class: "fx-label", text: Tf("Side {n}", { n: 1 }) }), el("ul", {}, ...side(0))),
      el("div", {}, el("span", { class: "fx-label", text: Tf("Side {n}", { n: 2 }) }), el("ul", {}, ...side(1)))),
      el("p", { class: "fx-chain", text: Tf("★: strong, K/D {kd} or more", { kd: num(DATA.strong_kd, 2) }) }));
  };
  const most = levels.reduce((best, room, i) => (room.players.length > levels[best].players.length ? i : best), 0);
  box.append(row(T("Match level"), slider(0, levels.length - 1, 1, most, v => String(levels[v].level), paint)), out);
  paint(most);
};

// A pool's bar: its loss of its health in its colour, and `dim` (a smaller share it did not take)
// greyed over it.
function poolBar(pool, loss, dim = null) {
  const fill = (v, cls) => {
    const node = el("i", { class: cls });
    node.style.width = `${Math.min(100, Math.max(0, v / pool.health * 100)).toFixed(1)}%`;
    return node;
  };
  return el("div", { class: "fx-bar" }, fill(loss, `fx-${pool.kind}`), dim != null ? fill(dim, "fx-dim") : null);
}

// What emptying the pool `key` does, when `lost` empties its `health` (DATA.outcomes, from its
// threshold at 0; the calculator's "kills" / "breaks" tags): a tag, and for a limb its wound.
function outcome(key, lost, health) {
  const o = DATA.outcomes[key];
  if (!o || !(lost >= health - 1e-9)) return null;
  return el("span", { class: "fx-outcome" }, el("span", { class: `fx-tag ${o.kills ? "kill" : "cripple"}`, text: o.kills ? T("kills") : T("breaks") }),
    o.note ? el("small", { text: o.note }) : null);
}

// Numbered steps, each a line of text.
const stepList = lines => el("ol", { class: "fx-steps" }, ...lines.map(line => el("li", { text: line })));

// A table: its head's texts, then rows of cells (a node or a text; a text starting "~" greyed).
function table(head, rows) {
  const cell = (tag, v) => (v instanceof Node ? el(tag, {}, v)
    : String(v).startsWith("~") ? el(tag, { class: "fx-dim-text", text: String(v).slice(1) }) : el(tag, { text: String(v) }));
  return el("div", { class: "table-scroll" }, el("table", { class: "protection" },
    el("thead", {}, el("tr", {}, ...head.map(h => el("th", { text: h })))),
    el("tbody", {}, ...rows.map(([first, ...rest]) => el("tr", {}, cell("th", first), ...rest.map(v => cell("td", v)))))));
}

// One bullet through two hit boxes (docs/notes/bullet_flight.md, "A body is always pierced",
// 0x32DA3C..0x32DA68): the first box takes the bullet's damage D and penetration P; then
// k = the weapon's least damage ÷ D, and the bullet goes on with D × k and P × k (patch 173 leaves
// that P as it is). Each box's own armour (hit_by_type 0x32A058). Each pool keeps the larger of
// the bullet's two shares, never their sum (its one record a bullet, 0x32A13F..0x32A215).
CARDS.through = box => {
  const X = DATA.through;
  if (!X.pairs.length) return;
  const state = { ...startGun(), distance: DATA.example.distance, pair: 0, armour: [0, DATA.example.armour] };
  const out = el("div", { class: "fx-out" });
  const labels = [el("span", { class: "fx-label" }), el("span", { class: "fx-label" })];
  // The doll from the front, each box of the pair in its pool's colour.
  const doll = parts => {
    if (!X.doll.length) return null;
    const kind = part => (part.pools.find(p => p.kind !== "pain") ?? part.pools[0]).kind;
    const cls = new Map(parts.map(p => [p.box, kind(p)]));
    const fig = el("div", { class: "fx-doll" });
    fig.innerHTML = `<svg viewBox="58 -28 73 114" aria-hidden="true"><g transform="translate(63 -24.65)">${X.doll.map(z =>
      `<path class="fx-zone${cls.has(z.part) ? ` fx-${cls.get(z.part)}` : ""}" data-part="${z.part}" transform="${z.transform}" d="${z.d}"/>`).join("")}</g></svg>`;
    return fig;
  };
  // A box's centre in the doll's frame, once it is laid out.
  const centre = (svg, part) => {
    const path = svg.querySelector(`[data-part="${part}"]`);
    try {
      const r = path.getBBox(), m = path.transform.baseVal.consolidate()?.matrix;
      const p = new DOMPoint(r.x + r.width / 2, r.y + r.height / 2);
      const q = m ? p.matrixTransform(m) : p;
      return [q.x + 63, q.y - 24.65];
    } catch { return null; }
  };
  // The bullet's line through both boxes, the damage each takes beside it (the first's on one side
  // of the line, the second's on the other).
  const shoot = (fig, parts, hits) => {
    const svg = fig?.querySelector("svg");
    const [a, b] = parts.map(p => svg && centre(svg, p.box));
    if (!a || !b) return;
    const len = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1, d = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
    const at = (p, s) => `${(p[0] + d[0] * s).toFixed(1)} ${(p[1] + d[1] * s).toFixed(1)}`;
    svg.insertAdjacentHTML("beforeend", `<path class="fx-shot" d="M${at(a, -22)}L${at(b, 8)}"/>`
      + [a, b].map((p, i) => `<circle class="sim-shot" cx="${p[0].toFixed(1)}" cy="${p[1].toFixed(1)}" r="1.6"/>`
        + `<text class="fx-hit" text-anchor="middle" x="${(p[0] - d[1] * (i ? 7 : -4)).toFixed(1)}" y="${(p[1] + d[0] * (i ? 7 : -4) + 2).toFixed(1)}">${hp(hits[i].after)}</text>`).join(""));
  };
  const paint = () => {
    const { w, a } = gun(state);
    const b = bulletAt(w.w, a, state.distance);
    const k = b.D > 0 ? b.Dmin / b.D : 0;
    const parts = X.pairs[state.pair];
    parts.forEach((p, i) => { labels[i].textContent = Tf("Armour on {part}", { part: p.name }); });
    const hits = [[b.D, b.P], [b.D * k, b.P * k]].map(([D, P], i) => ({ D, P, after: D * armourFactor(state.armour[i], P) }));
    const pools = new Map();
    parts.forEach((part, i) => part.pools.forEach(p => {
      const row = pools.get(p.key) ?? { ...p, by: [null, null] };
      row.by[i] = hits[i].after * p.share;
      pools.set(p.key, row);
    }));
    const rows = [...pools.values()].sort((x, y) => (x.kind === "pain") - (y.kind === "pain"));
    const most = r => Math.max(...r.by.filter(v => v != null));
    const both = r => r.by[0] != null && r.by[1] != null;
    const fig = doll(parts);
    const hit = i => Tf("Hits {part}: {damage} after its armour", { part: parts[i].name, damage: hp(hits[i].after) });
    fill(out,
      el("div", { class: "fx-through" }, fig, el("div", { class: "fx-bars" }, ...rows.map(r => el("div", {},
        el("span", {}, `${r.name} −${hp(most(r))} / ${hp(r.health)} `, outcome(r.key, most(r), r.health)),
        poolBar(r, most(r), both(r) ? Math.min(...r.by) : null))))),
      stepList([hit(0),
        Tf("Goes on at its far-range damage: {damage} (penetration drops with it: {from} → {to})", { damage: hp(hits[1].D), from: hp(hits[0].P), to: hp(hits[1].P) }),
        hit(1)]),
      ...rows.filter(both).map(r => el("p", { class: "fx-result", text: Tf("{pool}: {most} — only the bigger hit counts, not {a} + {b}", { pool: r.name, most: hp(most(r)), a: hp(r.by[0]), b: hp(r.by[1]) }) })));
    shoot(fig, parts, hits);
  };
  box.append(
    row(T("Parts"), chips(X.pairs.map((_, i) => i), X.pairs.map(([p, q]) => `${p.name} → ${q.name}`), 0, v => { state.pair = v; paint(); })),
    gunPicker(state, paint),
    row(T("Distance"), slider(0, MAX_DISTANCE, 5, state.distance, v => `${v} ${M}`, v => { state.distance = v; paint(); })),
    ...[0, 1].map(i => el("div", { class: "fx-row" }, labels[i],
      slider(0, 100, 1, Math.round(state.armour[i] * 100), v => String(v), v => { state.armour[i] = v / 100; paint(); }))),
    out);
  paint();
};

// The worn items' isolation against the zone `v` (DATA.hazards.slots), a row a slot: the pieces
// that cover a box it hits, alike ones (the same isolation on its boxes) one button with every name
// in its title, and the slot's isolation rolls, which add to the boxes the picked piece has keys
// for (with none picked, any of the slot's). onChange(armour), armour(box) the slots' sum there.
function isolationSlots(v, onChange) {
  const box = el("div", { class: "fx-sources" });
  const t = ["toxic", "radiation", "fire", "shock"].indexOf(v.hit);
  if (t < 0) { onChange(() => 0); return box; }
  const at = b => v.boxes.indexOf(b);
  const slots = DATA.hazards.slots.map(slot => {
    const groups = new Map();
    for (const p of slot.pieces) {
      const values = v.boxes.map(b => (b in p.iso ? p.iso[b][t] : null));
      if (!values.some(x => x > 0)) continue;
      const key = JSON.stringify(values);
      const g = groups.get(key) ?? { values, names: [], icon: p.icon };
      g.names.push(p.names.join(", "));
      groups.set(key, g);
    }
    const cover = new Set(slot.pieces.flatMap(p => v.boxes.filter(b => b in p.iso)));
    const rolls = slot.rolls.filter(r => r.boxes.some(b => cover.has(b)));
    return { slot, groups: [...groups.values()].sort((a, b) => Math.max(...a.values) - Math.max(...b.values)), cover, rolls, piece: null, roll: null };
  });
  const armour = b => slots.reduce((sum, s) => {
    const i = at(b), has = s.piece ? s.piece.values[i] != null : s.cover.has(b);
    return sum + (s.piece?.values[i] ?? 0) + (s.roll && has && s.roll.boxes.includes(b) ? s.roll.value : 0);
  }, 0);
  for (const s of slots.filter(s => s.groups.length || s.rolls.length)) {
    const shown = g => [...new Set(g.values.filter(x => x > 0))].map(x => `+${hp(x)}`).join("/");
    const buttons = s.groups.map(g => [el("button", { type: "button", class: "fx-item fx-piece", title: g.names.join(", ") },
      g.icon ? el("img", { src: g.icon, alt: "" }) : null, el("b", { text: shown(g) })), g]);
    const rolls = s.rolls.map(r => [el("button", { type: "button", class: "fx-chip", text: `+${hp(r.value)}` }), r]);
    box.append(el("div", { class: "fx-row" },
      el("span", { class: "fx-label" }, s.slot.icon ? el("img", { class: "fx-slot", src: s.slot.icon, alt: "" }) : null, s.slot.name),
      buttons.length ? oneOf(buttons, g => { s.piece = g; onChange(armour); }) : null,
      rolls.length ? oneOf([rollMark(s.rolls[0].icon), ...rolls], r => { s.roll = r; onChange(armour); }) : null));
  }
  onChange(armour);
  return box;
}

// A damage zone on a body (DATA.hazards; the client's damage_zone_core::hit_objects 0x319AF0): each
// box of the zone's filter takes its dose (a second, or a hit once an interval), × (1 + modifier 8)
// for an anomalous type (0x332890), the oxygen tank's filter on its box, then the box's isolation
// with Resistance's ranks against the zone's piercing (hit_by_type 0x32A058, 0x32A083); then each
// route's share into its pool (toxic and radiation into infection), toxic infection × (1 +
// modifier 51) (0x3328F0) and the drugs' protections (reduce_damage 0x33DB30). A zone's hits keep
// no record, so the boxes' shares add up.
CARDS.zones = box => {
  const H = DATA.hazards;
  if (!H.kinds.length) return;
  const state = { kind: 0, variant: 0, armour: () => 0, rank: 0, antitoxin: false, tank: false, m8: 0, m51: 0 };
  const out = el("div", { class: "fx-out" });
  const variants = el("div", { class: "fx-row" });
  const about = el("p", { class: "fx-chain" });
  const slots = el("div", { class: "fx-sources" });
  const HPS = Tc("unit", "HP/s");
  const dose = v => (v.every ? `${hp(v.dose)} / ${num(v.every)} ${S}` : `${hp(v.dose)} ${HPS}`);
  const fillVariants = () => {
    const vs = H.kinds[state.kind].variants, texts = vs.map(dose);
    const shown = texts.map((t, i) => (texts.indexOf(t) !== texts.lastIndexOf(t) ? `${t} · ${vs[i].parts}` : t));
    fill(variants, ...(vs.length > 1 ? [chips(vs.map((_, i) => i), shown, state.variant, i => { state.variant = i; fillSlots(); paint(); })] : []));
  };
  // What protects against the zone: the worn items' isolation and Resistance against an anomalous
  // type, the drugs' and the tank's filters that match its type and boxes.
  const fillSlots = () => {
    const v = H.kinds[state.kind].variants[state.variant];
    const antitoxin = H.antitoxin?.protections.find(p => p.hit === v.hit);
    const tank = H.tank?.filters.some(f => f.hit === v.hit && v.boxes.includes(f.box));
    fill(slots, isolationSlots(v, f => { state.armour = f; paint(); }),
      v.anomalous ? row([icon(H.resistance.icon), Tf("{name} (skill): isolation +{p} a rank", { name: H.resistance.name, p: hp(H.resistance.step) })],
        chips(Array.from({ length: H.resistance.ranks + 1 }, (_, i) => i), Array.from({ length: H.resistance.ranks + 1 }, (_, i) => String(i)), state.rank, r => { state.rank = r; paint(); })) : "",
      antitoxin ? row([icon(H.antitoxin.icon), Tf("{name}: infection from toxins × {k}", { name: H.antitoxin.name, k: num(antitoxin.k, 2) })],
        toggle(H.antitoxin.name, state.antitoxin, on => { state.antitoxin = on; paint(); }, H.antitoxin.icon)) : "",
      tank ? row([icon(H.tank.icon), Tf("{name}, while on: no toxins through the face", { name: H.tank.name })], toggle(H.tank.name, state.tank, on => { state.tank = on; paint(); }, H.tank.icon)) : "");
  };
  const paint = () => {
    const v = H.kinds[state.kind].variants[state.variant];
    fill(about, `${v.hit_name} → ${v.parts}: ${dose(v)}${v.pierce > 0 ? `, ${T("piercing")} ${hp(v.pierce)}` : ""}`, el("br"), el("small", { text: v.maps }));
    const loss = {}, steps = new Map();
    for (const b of v.boxes) {
      let D = v.dose;
      if (v.anomalous) D *= Math.max(0, 1 + state.m8);
      if (state.tank && H.tank) for (const f of H.tank.filters) if (f.box === b && f.hit === v.hit) D = D < f.threshold ? 0 : (D - f.threshold) * f.k;
      const A = state.armour(b) + (v.anomalous ? state.rank * H.resistance.step : 0);
      const after = D * armourFactor(A, v.pierce);
      steps.set(H.boxes[b], Tf("Hits {part}: {damage} after its armour", { part: H.boxes[b], damage: hp(after) }));
      for (const [pool, share] of H.routes[b]?.[v.hit] ?? []) {
        let d = after * share;
        if (pool === "infection" && v.hit === "toxic") d *= Math.max(0, 1 + state.m51);
        if (state.antitoxin && H.antitoxin) for (const p of H.antitoxin.protections) if (p.pool === pool && p.hit === v.hit) d = d < p.threshold ? 0 : p.k * (d - p.threshold);
        loss[pool] = (loss[pool] ?? 0) + d;
      }
    }
    // Pools of one name (both legs, both hands) one row: the one that empties first.
    const rows = new Map();
    for (const [key, l] of Object.entries(loss)) {
      const pool = H.pools[key];
      if (!(l > 0) || (rows.get(pool.name)?.l ?? 0) >= l) continue;
      const s = v.every ? (Math.ceil(pool.health / l - 1e-9) - 1) * v.every : pool.health / l;
      rows.set(pool.name, { pool, key, l, s });
    }
    const dead = Math.min(...[...rows.values()].filter(r => r.pool.lethal).map(r => r.s));
    fill(out,
      stepList([...steps.values()]),
      rows.size ? table([T("Pool"), v.every ? T("A hit") : T("A second"), T("Empty in")],
        [...rows.values()].map(r => [el("span", {}, `${r.pool.name} `, outcome(r.key, r.pool.health, r.pool.health)), `−${hp(r.l)} / ${hp(r.pool.health)}`, `${num(r.s)} ${S}`])) : null,
      el("p", { class: "fx-result", text: !rows.size ? T("No damage") : isFinite(dead) ? Tf("Dead in {time}", { time: `${num(dead)} ${S}` }) : T("Not lethal") }));
  };
  box.append(
    row(T("Zone"), chips(H.kinds.map((_, i) => i), H.kinds.map(k => k.name), 0, i => { state.kind = i; state.variant = 0; fillVariants(); fillSlots(); paint(); })),
    variants, about,
    slots,
    // Modifiers 8 and 51, when an item, set or skill of the data gives them (none today).
    ...[["anomaly_damage", v => { state.m8 = v; }], ["toxic_damage", v => { state.m51 = v; }]]
      .filter(([p]) => Object.values(DATA.src[p]).some(list => Array.isArray(list) && list.length))
      .map(([p, set]) => sources(p, v => { set(v); paint(); })),
    el("p", { class: "fx-chain" }, icon(H.forest_icon), Tf("{name} (skill): only bullets and fragments in a zone, not the zone itself", { name: H.forest })),
    out);
  fillVariants();
  fillSlots();
  paint();
};

// The HUD doll's tint of a part at `value` (health ÷ the pool's maximum) with the pool's break
// point, as flash/hud/src/survarium/controls/CriticalIndicator.as partHP (lines 102-113) paints it:
// green min(value ÷ breakPoint × 180, 180) of rgb(255, green, 0); alpha 0.5 under the break point,
// else 0.5 × (1 − value) ÷ (1 − breakPoint), so none at full.
function hudTint(value, breakPoint) {
  const GREEN_LIMIT = 180;
  const green = Math.min(value / breakPoint * GREEN_LIMIT, GREEN_LIMIT);
  const alpha = value < breakPoint ? 0.5 : 0.5 * ((1 - value) / (1 - breakPoint));
  return { fill: `rgb(255,${Math.round(green)},0)`, opacity: Math.max(0, alpha) };
}

// The body doll's colours: a pool and its health; the HUD doll tinted as the HUD tints it, what
// the pool's thresholds do at that health (the ones in force marked), and how far it regenerates.
CARDS.doll = box => {
  const D = DATA.doll, fig = D.figure;
  if (!D.pools.length) return;
  const start = D.pools.findIndex(p => p.hud.length > 1);
  const state = { pool: Math.max(0, start), share: 0 };
  state.share = Math.round(D.pools[state.pool].limit * 100);
  const out = el("div", { class: "fx-out" });
  const draw = (pool, value) => {
    if (!fig) return null;
    const node = el("div", { class: "fx-doll" });
    const defs = Object.entries(fig.art).map(([name, src]) => {
      const p = fig.parts.find(q => q.art === name) || { w: 63, h: 107 };
      return `<image id="fx-hd-${name}" width="${p.w}" height="${p.h}" href="${src}"/>`;
    }).join("") + fig.parts.map(p => `<mask id="fx-hd-m-${p.name}" style="mask-type:alpha" maskUnits="userSpaceOnUse" x="0" y="-30" width="140" height="130"><use href="#fx-hd-${p.art}" transform="matrix(${p.matrix.join(" ")})"/></mask>`).join("");
    const parts = fig.parts.filter(p => p.art !== "outline").map(p => {
      const t = hudTint(pool.hud.includes(p.name) ? value : 1, pool.break);
      return `<rect mask="url(#fx-hd-m-${p.name})" x="0" y="-30" width="140" height="130" fill="${t.fill}" fill-opacity="${t.opacity.toFixed(3)}"/>`;
    }).join("");
    const outline = fig.parts.find(p => p.art === "outline");
    node.innerHTML = `<svg viewBox="58 -28 73 114" aria-hidden="true"><defs>${defs}</defs>${parts}${outline ? `<rect class="fx-doll-outline" mask="url(#fx-hd-m-${outline.name})" x="0" y="-30" width="140" height="130"/>` : ""}</svg>`;
    return node;
  };
  const paint = () => {
    const pool = D.pools[state.pool], value = state.share / 100;
    const on = e => (e.at === 0 ? value <= 0 : value < e.at);
    fill(out, el("div", { class: "fx-through" }, draw(pool, value), el("ul", { class: "fx-states" },
      ...pool.effects.map(e => el("li", { class: on(e) ? "fx-on" : "", text: e.text })),
      el("li", { text: Tf("Regenerates up to {limit}", { limit: pct(pool.limit) }) }),
      pool.full > pool.limit ? el("li", {}, icon(D.full_recovery_icon), Tf("{name} (skill): up to {limit}", { name: D.full_recovery, limit: pct(pool.full) })) : null)));
  };
  const share = slider(0, 100, 1, state.share, v => `${v}%`, v => { state.share = v; paint(); });
  box.append(
    row(T("Pool"), chips(D.pools.map((_, i) => i), D.pools.map(p => p.name), state.pool, v => {
      state.pool = v; state.share = Math.round(D.pools[v].limit * 100);
      const input = share.querySelector("input"); input.value = String(state.share); input.dispatchEvent(new Event("input"));
    })),
    row(T("Health"), share),
    out);
  paint();
};

// Every card's box, once every card is defined.
for (const box of document.querySelectorAll("[data-fx]")) {
  const make = CARDS[box.dataset.fx];
  if (make) make(box);
}
