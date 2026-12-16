// The page: reads the controls, runs engine.js, draws the result.
const $ = id => document.getElementById(id);
const el = (tag, attrs = {}, ...kids) => {
  const n = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === "class") n.className = v; else if (k === "text") n.textContent = v;
    else if (k === "html") n.innerHTML = v; else if (k.startsWith("on")) n.addEventListener(k.slice(2), v);
    else n.setAttribute(k, v);
  }
  for (const kid of kids) if (kid != null) n.append(kid);
  return n;
};
// The page's language, as the site sets it; its words are the server's (site-texts/words.js:
// T, Tc, Tf).
const LANG = document.documentElement.lang || "en";
// A game text `field` of `o` in the page's language (the game's own localization: `<field>_<code>`).
const loc = (o, field) => o[`${field}_${LANG}`] || o[field];
const nm = o => loc(o, "name");
const equipmentLevel = ({ item_level: grade = 0 }) => grade <= 6 ? 1 : grade <= 10 ? 2 : 3;
const loadedLevel = (weapon, round) => Math.max(equipmentLevel(weapon), equipmentLevel(DATA.ammo[round]));
const M = Tc("unit", "m");
const hp = x => (x * 100).toFixed(x * 100 >= 10 ? 1 : 2).replace(/\.0+$/, "");
const pct = x => Math.round(x * 100) + "%";
const fx = (x, d = 2) => Number(x).toFixed(d);

const CLASSES = [
  [T("Assault rifles"), ["wpn_aslt"]], [T("Submachine guns"), ["wpn_smg"]],
  [T("Shotguns"), ["wpn_asgn", "wpn_stgn", "wpn_dbrl"]], [T("Bolt-action & sniper rifles"), ["wpn_bolt"]],
  [T("Pistols & revolvers"), ["wpn_pstl", "wpn_apst", "wpn_rvlr"]],
];
const SLOTS = [["helmet", T("Helmet")], ["mask", T("Mask")], ["torso", T("Jacket")], ["gloves", T("Gloves")],
  ["legs", T("Trousers")], ["boots", T("Boots")], ["back", T("Backpack")]];
// Names by what each location's collision boxes sit on
// (base_character_full.skinned_model/hit_targets: location -> bones).
const PARTS = {
  front: T("Chest & neck"), back: T("Back"), brain: T("Head"), face: T("Face"),
  right_forearm: T("Right arm"), left_forearm: T("Left arm"), right_arm: T("Right hand"), left_arm: T("Left hand"),
  right_hip: T("Right leg"), left_hip: T("Left leg"), right_foot: T("Right foot"), left_foot: T("Left foot"),
};
const POOLS = { body: T("Body"), head: T("Head"), pain: T("Pain"), right_leg: T("Right leg"), left_leg: T("Left leg"),
  right_hand: T("Right hand"), left_hand: T("Left hand"), infection: T("Infection") };
const AFFECTS = { 0: T("death"), 1: T("bleeding"), 2: T("concussion"), 3: T("hand injury"),
  4: T("leg injury"), 6: T("infection"), 8: T("blindness") };
const poolColor = p => p === "pain" ? "var(--pool-pain)" : p === "body" ? "var(--pool-body)" : p === "head" ? "var(--pool-head)" : "var(--pool-limb)";

// A first visit's state; a later one's is what the browser kept of it, read by state.js.
const FIRST_VISIT = {
  weapon: "wpn_ak_74n", ammo: null, dist: 20, part: "front",
  armour: { helmet: "renesanse_helmet_3", mask: "", torso: "renesanse_torso_3", gloves: "", legs: "renesanse_legs_3", boots: "renesanse_boots_3", back: "" },
  cmpAmmo: "best", sort: { k: "shots", dir: 1 }, mapView: "minimap",
};
const kept = () => { try { return JSON.parse(localStorage.getItem("srp-dmg") || "{}"); } catch (e) { return {}; } };
const state = restoreState(kept(), DATA, FIRST_VISIT, Object.keys(PARTS), SLOTS.map(([slot]) => slot));
const save = () => { try { localStorage.setItem("srp-dmg", JSON.stringify(state)); } catch (e) {} };

const ammoFor = w => (DATA.compat && DATA.compat[w] && DATA.compat[w].length) ? DATA.compat[w] : Object.keys(DATA.ammo);
const defaultAmmo = w => (DATA.default_ammo && DATA.default_ammo[w]) || ammoFor(w)[0];

// ---------- shooter ----------
// Each class's weapons by level, then name.
function weaponGroups() {
  return CLASSES.map(([label, types]) => [label, Object.entries(DATA.weapons).filter(([, w]) => types.includes(w.type))
    .sort((a, b) => equipmentLevel(a[1]) - equipmentLevel(b[1]) || nm(a[1]).localeCompare(nm(b[1])))]);
}
function fillWeapons() {
  const s = $("weapon"); s.innerHTML = "";
  for (const [label, items] of weaponGroups()) {
    const g = el("optgroup", { label });
    items.forEach(([k, w]) => g.append(el("option", { value: k, text: nm(w) })));
    s.append(g);
  }
  s.value = state.weapon;
  buildWeaponPicker();
}
// A list with the lobby icons in place of a <select>, which cannot show them.
// The hidden select keeps the value and gets a "change" when one is picked,
// as if it had been used. groups: [[label or null, [[key, text, note]]]].
function makePicker(name, select, groups, searchable) {
  const host = $(name); host.innerHTML = "";
  // No icon (an empty slot's "none"): an empty space, not a broken image.
  const icon = k => { const src = DATA.icons && DATA.icons[k]; return src ? el("img", { alt: "", src }) : el("span", { class: "noimg" }); };
  const btn = el("button", { type: "button", class: "wpick-btn", id: name + "-btn", "aria-haspopup": "listbox", "aria-expanded": "false" });
  const list = el("div", { class: "wpick-list", role: "listbox", id: name + "-list", tabindex: "-1" });
  const search = searchable ? el("input", { type: "search", class: "wpick-search", role: "combobox", "aria-controls": name + "-list", "aria-expanded": "true",
    autocomplete: "off", placeholder: T("Search…"), "aria-label": T("Search") }) : null;
  const pop = el("div", { class: "wpick-pop", hidden: "" }, search, list);
  host.append(btn, pop);
  // Letters and digits only: "hk416" finds H&K 416A5, "ak74" the AK-74s.
  const bare = t => t.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "");
  const opts = [];
  let active = null;
  const keys = search || list;
  const activate = (x, scroll = true) => {
    if (active) active.o.classList.remove("active");
    active = x || null;
    if (!active) { keys.removeAttribute("aria-activedescendant"); return; }
    active.o.classList.add("active");
    keys.setAttribute("aria-activedescendant", active.o.id);
    if (scroll) active.o.scrollIntoView({ block: "nearest" });
  };
  for (const [label, items] of groups) {
    const group = label ? el("div", { class: "wpick-group", text: label }) : null;
    if (group) list.append(group);
    for (const [k, text, note, also] of items) {
      const o = el("div", { class: "wpick-opt", role: "option", id: `${name}-${k}`, "aria-selected": "false" },
        icon(k), el("span", { class: "n", text }), note ? el("small", { text: note }) : null);
      const x = { o, group, k, text: [text, also || ""].map(bare).join(" ") };
      // The row under the pointer is the one Enter takes, as the arrows' is.
      o.addEventListener("mousemove", () => { if (active !== x) activate(x, false); });
      o.addEventListener("mousedown", e => e.preventDefault());
      o.addEventListener("click", () => choose(k));
      list.append(o);
      opts.push(x);
    }
  }
  const visible = () => opts.filter(x => !x.o.hidden);
  const filter = () => {
    const q = search ? bare(search.value) : "";
    for (const x of opts) x.o.hidden = !!q && !x.text.includes(q);
    list.querySelectorAll(".wpick-group").forEach(g => { g.hidden = !opts.some(x => x.group === g && !x.o.hidden); });
    activate(visible().find(x => x.k === select.value) || visible()[0]);
  };
  const open = () => {
    pop.hidden = false; btn.setAttribute("aria-expanded", "true");
    // A list wider than its button, under one near the right edge, opens leftwards.
    pop.style.left = "";
    const over = pop.getBoundingClientRect().right - (document.documentElement.clientWidth - 16);
    if (over > 0) pop.style.left = -over + "px";
    if (search) search.value = "";
    filter(); keys.focus();
  };
  const close = refocus => {
    pop.hidden = true; btn.setAttribute("aria-expanded", "false");
    if (refocus) btn.focus();
  };
  function choose(k) {
    close(true);
    if (k === select.value) return;
    select.value = k;
    select.dispatchEvent(new Event("change"));
  }
  btn.addEventListener("click", () => pop.hidden ? open() : close(true));
  btn.addEventListener("keydown", e => { if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); open(); } });
  if (search) search.addEventListener("input", filter);
  keys.addEventListener("keydown", e => {
    const v = visible(), i = v.indexOf(active);
    if (e.key === "ArrowDown") { e.preventDefault(); activate(v[Math.min(v.length - 1, i + 1)]); }
    else if (e.key === "ArrowUp") { e.preventDefault(); activate(v[Math.max(0, i - 1)]); }
    else if (e.key === "Enter" || (!search && e.key === " ")) { e.preventDefault(); if (active) choose(active.k); }
    else if (e.key === "Escape") { e.preventDefault(); close(true); }
    else if (e.key === "Tab") close(false);
  });
  document.addEventListener("mousedown", e => { if (!pop.hidden && !host.contains(e.target)) close(false); });
  // The button shows the one in use.
  return {
    paint(k, text) {
      btn.innerHTML = "";
      const src = DATA.icons && DATA.icons[k];
      if (src) btn.append(el("img", { src, alt: "" }));
      btn.append(el("span", { class: "n", text }));
      for (const x of opts) x.o.setAttribute("aria-selected", String(x.k === k));
    },
  };
}
let weaponPicker = null, ammoPicker = null, ammoPickerFor = null;
function buildWeaponPicker() {
  weaponPicker = makePicker("wpick", $("weapon"), weaponGroups().map(([label, items]) =>
    [label, items.map(([k, w]) => [k, nm(w), Tf("lvl {n}", { n: equipmentLevel(w) }), w.name])]), true);
}
function paintWeaponPicker() {
  const w = DATA.weapons[state.weapon];
  if (weaponPicker && w) weaponPicker.paint(state.weapon, nm(w));
}
function fillAmmo() {
  const s = $("ammo");
  if (ammoPickerFor !== state.weapon) {
    // The weapon's ammo, in its own list.
    s.innerHTML = "";
    for (const k of ammoFor(state.weapon)) s.append(el("option", { value: k, text: nm(DATA.ammo[k]) }));
    ammoPicker = makePicker("apick", s, [[null, ammoFor(state.weapon).map(k => [k, nm(DATA.ammo[k]), Tf("lvl {n}", { n: loadedLevel(DATA.weapons[state.weapon], k) }), DATA.ammo[k].name])]], false);
    ammoPickerFor = state.weapon;
  }
  if (!ammoFor(state.weapon).includes(state.ammo)) state.ammo = defaultAmmo(state.weapon);
  s.value = state.ammo;
  const level = loadedLevel(DATA.weapons[state.weapon], state.ammo);
  ammoPicker.paint(state.ammo, nm(DATA.ammo[state.ammo]) + " · " + Tf("lvl {n}", { n: level }));
}

// The weapon's numbers after its bonuses. Bonuses come from DATA.weapon_mods
// once those are recovered; with none chosen this is the config as it is.
function effectiveWeapon(key, chosen = (state.wmods || {})[key] || {}) {
  const w = { ...DATA.weapons[key] };
  if (RULES.applyWeaponMods) RULES.applyWeaponMods(w, chosen);
  return w;
}

// ---------- target ----------
// Clicking a card aims at what the item covers, the next covered part on each
// click. An empty slot aims at the parts that slot would cover.
const SLOT_PARTS = {
  helmet: ["brain", "face"], mask: ["face"], torso: ["front", "back", "right_forearm", "left_forearm"],
  gloves: ["right_arm", "left_arm"], legs: ["right_hip", "left_hip"], boots: ["right_foot", "left_foot"], back: ["back"],
};
function slotParts(slot) {
  const key = state.armour[slot];
  if (!key) return SLOT_PARTS[slot];
  const cover = RULES.itemArmour(DATA.armour[key], (state.amods || {})[key] || {});
  const hit = Object.keys(cover).filter(p => p in PARTS && (cover[p].ranged || 0) > 0);
  const order = [...SLOT_PARTS[slot], ...Object.keys(PARTS)];
  return hit.length ? hit.sort((a, b) => order.indexOf(a) - order.indexOf(b)) : SLOT_PARTS[slot];
}
function aimAtSlot(slot) {
  const parts = slotParts(slot);
  const i = parts.indexOf(state.part);
  state.part = parts[(i + 1) % parts.length];
  update();
}
// The slot another worn item takes over (a closed helmet takes the mask).
function takenBy(slot) {
  for (const [s, label] of SLOTS) {
    const key = state.armour[s];
    if (s !== slot && key && (DATA.armour[key].takes_slots || []).includes(slot)) return nm(DATA.armour[key]);
  }
  return null;
}
// A slot's items as the weapons are: by level, then name, with their icons.
const slotItems = slot => Object.entries(DATA.armour).filter(([, a]) => a.slot === slot)
  .sort((a, b) => equipmentLevel(a[1]) - equipmentLevel(b[1]) || nm(a[1]).localeCompare(nm(b[1])));
const NONE = T("— none —");
const slotPickers = {};
function paintSlotPicker(slot) {
  const key = state.armour[slot] || "";
  slotPickers[slot].paint(key, key ? nm(DATA.armour[key]) : NONE);
}
function fillArmour() {
  const box = $("armour"); box.innerHTML = "";
  for (const [slot, label] of SLOTS) {
    const items = slotItems(slot);
    const sel = el("select", { id: "slot-" + slot, "aria-label": label, hidden: "" });
    sel.append(el("option", { value: "", text: NONE }));
    for (const [k, a] of items) sel.append(el("option", { value: k, text: nm(a) }));
    sel.value = state.armour[slot] || "";
    const pick = el("div", { class: "wpick", id: "spick-" + slot });
    sel.addEventListener("change", () => { state.armour[slot] = sel.value; update(); });
    const aim = el("div", { class: "aim", role: "button", tabindex: "0", id: "slotaim-" + slot },
      el("div", { class: "head" }, el("span", { class: "lbl", text: label }), el("span", { class: "v", id: "slotv-" + slot })),
      el("div", { class: "art" }, el("img", { id: "sloti-" + slot, alt: "" }), el("span", { class: "empty", id: "slote-" + slot, text: T("nothing worn") })));
    aim.addEventListener("click", () => aimAtSlot(slot));
    aim.addEventListener("keydown", e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); aimAtSlot(slot); } });
    box.append(el("div", { class: "slot", id: "slot-card-" + slot }, aim, sel, pick));
    slotPickers[slot] = makePicker("spick-" + slot, sel, [[null, [["", NONE, ""],
      ...items.map(([k, a]) => [k, nm(a), Tf("lvl {n}", { n: equipmentLevel(a) }), a.name])]]], true);
    $("spick-" + slot + "-btn").setAttribute("aria-label", label);
  }
}
function armourMap() {
  const out = {};
  for (const [slot] of SLOTS) {
    const key = state.armour[slot]; if (!key) continue;
    const item = DATA.armour[key];
    const params = RULES.itemArmour ? RULES.itemArmour(item, (state.amods || {})[key] || {}) : item.hit_params;
    for (const [part, types] of Object.entries(params)) {
      out[part] = out[part] || {};
      for (const [t, v] of Object.entries(types)) out[part][t] = (out[part][t] || 0) + v;
    }
  }
  return out;
}
function buildTarget() {
  const fxs = RULES.targetEffects ? RULES.targetEffects(state) : { incoming: [], final: [], hmax: {}, secondChance: null };
  // Pain already taken, in the page's x100 units.
  const painMax = fxs.hmax.pain ?? (DATA.body.find(r => r.name === "pain") || {}).health ?? 1;
  const start = state.pain ? { pain: painMax - state.pain / 100 } : {};
  return makeTarget({ body: DATA.body, armour: armourMap(), ...fxs, start });
}

// The doll: the HUD's own figure (hud.swf sprite 119), each part a red bitmap
// the game tints by its pool (CriticalIndicator.partHP, fed by the client at
// 0x2370e0 with H/Hmax and the pool's regeneration_threshold). The traced
// zones on top only take the clicks.
const HUD_POOL = { lHand: "left_hand", rHand: "right_hand", lLeg: "left_leg", rLeg: "right_leg", head: "head", body: "body" };
function hudTint(value, breakPoint) {
  const green = Math.min(value / breakPoint * 180, 180);
  const alpha = value < breakPoint ? 0.5 : 0.5 * ((1 - value) / (1 - breakPoint));
  return { fill: `rgb(255,${Math.round(green)},0)`, opacity: Math.max(0, alpha) };
}
function dollView(view) {
  const D = DATA.hud_doll;
  const id = n => `hd-${view}-${n}`;
  const defs = Object.entries(D.art).map(([n, src]) => {
    const p = D.parts.find(q => q.art === n) || { w: 63, h: 107 };
    return `<image id="${id("bm-" + n)}" width="${n === "outline" ? 63 : p.w}" height="${n === "outline" ? 107 : p.h}" href="${src}"/>`;
  }).join("") + D.parts.map(p => `<mask id="${id("m-" + p.name)}" mask-type="alpha" style="mask-type:alpha" maskUnits="userSpaceOnUse" x="0" y="-30" width="140" height="130"><use href="#${id("bm-" + p.art)}" transform="matrix(${p.matrix.join(" ")})"/></mask>`).join("");
  const mirror = view === "back" ? ` transform="translate(189 0) scale(-1 1)"` : "";
  const parts = D.parts.map(p => `<rect id="${id(p.name)}" mask="url(#${id("m-" + p.name)})" x="0" y="-30" width="140" height="130" fill="rgb(255,180,0)" fill-opacity="0"/>`).join("");
  const zones = D.zones[view].map(z => `<path data-part="${z.part}" transform="${z.transform}" d="${z.d}"/>`).join("");
  const caption = view === "back" ? T("back") : T("front");
  // The extracted zone paths use front-view coordinates. Mirror the figure,
  // damage tint and interactive selection together, preserving anatomical sides.
  return `<figure><svg viewBox="58 -28 73 114" role="group" aria-label="${caption}"><defs>${defs}</defs>
    <g${mirror}>${parts}<use href="#${id("bm-outline")}" x="63" y="-24.65"/>
    <g class="zones" transform="translate(63 -24.65)">${zones}</g></g></svg><figcaption>${caption}</figcaption></figure>`;
}
function drawDoll() {
  const host = $("dollsvg");
  host.innerHTML = DATA.hud_doll ? dollView("front") + dollView("back") : defaultDoll();
  host.querySelectorAll("[data-part]").forEach(n => {
    n.classList.add("part");
    n.setAttribute("tabindex", "0"); n.setAttribute("role", "button");
    n.setAttribute("aria-label", PARTS[n.dataset.part] || n.dataset.part);
    const pick = () => { state.part = n.dataset.part; update(); };
    n.addEventListener("click", pick);
    n.addEventListener("keydown", e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); pick(); } });
    n.append(el("title", { text: PARTS[n.dataset.part] }));
  });
}
// Colour the doll as the HUD would after `shot` hits.
function tintDoll(target, sim) {
  if (!DATA.hud_doll) return;
  const last = sim.history.length - 1;
  state.dollShot = clamp(state.dollShot || 1, 1, Math.max(1, last));
  const H = sim.history[state.dollShot];
  for (const view of ["front", "back"]) for (const [name, pool] of Object.entries(HUD_POOL)) {
    const r = $(`hd-${view}-${name}`); if (!r) continue;
    const row = target.rows[pool];
    const t = hudTint(H[pool] / target.max[pool], row.regeneration_threshold || 0.5);
    r.setAttribute("fill", t.fill); r.setAttribute("fill-opacity", t.opacity.toFixed(3));
  }
  const dead = isFinite(sim.shots) && state.dollShot >= sim.shots;
  $("dollshot").innerHTML = T("after shot") + ` <b class="num">${state.dollShot}</b> ${T("of")} ${isFinite(sim.shots) ? sim.shots : last}${dead ? " · " + T("dead") : ""}`;
  $("dollprev").disabled = state.dollShot <= 1;
  $("dollnext").disabled = state.dollShot >= last;
}
function setIcon(img, key) {
  const src = key && DATA.icons && DATA.icons[key];
  img.style.visibility = src ? "visible" : "hidden";
  if (src) img.src = src; else img.removeAttribute("src");
}

// The wall in front of the target (DATA.walls, by name), or none.
const wallOf = () => (DATA.walls || []).find(x => x.name === state.wall) || null;
// The walls' names (the game's material groups, gen_calc_data.py WALL_GROUPS), the site's words.
const WALLS = { "Glass": T("Glass"), "Car": T("Car"), "Plywood": T("Plywood"), "Tinplate": T("Tinplate"),
  "Brick, steel": T("Brick, steel"), "Concrete": T("Concrete"), "Stone": T("Stone") };
const wallName = x => WALLS[x.name] ?? x.name;
const wallArmour = () => { const x = wallOf(); return x ? x.armor : null; };
function fillWalls() {
  const s = $("wall");
  s.append(el("option", { value: "", text: T("<none>") }));
  for (const x of DATA.walls || []) s.append(el("option", { value: x.name, text: `${wallName(x)} (${T("armour")} ${hp(x.armor)})` }));
  if (!wallOf()) state.wall = "";
  s.addEventListener("change", e => { state.wall = e.target.value; update(); });
}

// ---------- result ----------
function shotFor(weaponKey, ammoKey, target, part) {
  const w = effectiveWeapon(weaponKey);
  const b = bulletAt(w, DATA.ammo[ammoKey], state.dist, wallArmour());
  const sim = simulate(target, b, part);
  return { w, b, sim };
}
function fatalHit(sim) {
  // The damage of one shot to the pool that ends the target.
  const s = sim.firstShot, k = sim.killer;
  if (k) return { pool: k, v: s[k] };
  let best = null;
  for (const p of ["body", "head", "pain"]) if (s[p] > (best ? best.v : 0)) best = { pool: p, v: s[p] };
  return best || { pool: "pain", v: 0 };
}
const ttk = (w, shots) => isFinite(shots) && w.rounds_per_minute ? (shots - 1) * 60 / w.rounds_per_minute : Infinity;

let modSig = "", mapSig = "";
let later = null, laterQueued = false;
function flushLater() { laterQueued = false; const f = later; later = null; if (f) f(); }
function update() {
  for (const [slot] of SLOTS) if (state.armour[slot] && takenBy(slot)) state.armour[slot] = "";
  const sigMap = JSON.stringify([state.map, state.mapA, state.mapB]);
  if (sigMap !== mapSig) { mapSig = sigMap; const d = mapDistance(); if (d != null) state.dist = Math.max(0, d); }
  save();
  const sig = state.weapon + "|" + state.part + "|" + SLOTS.map(([s]) => state.armour[s]).join(",");
  if (sig !== modSig && RULES.renderMods) { modSig = sig; RULES.renderMods(state, update); }
  $("weapon").value = state.weapon;
  paintWeaponPicker();
  fillAmmo();
  $("dist").value = state.dist;
  $("distout").textContent = state.dist + " " + M;
  state.pain = clamp(Math.round(state.pain || 0), 0, 99);
  $("pain").value = state.pain;
  $("painout").textContent = state.pain ? `${state.pain} · ${Tf("{n} left", { n: 100 - state.pain })}` : T("none");
  const target = buildTarget();
  const { w, b, sim } = shotFor(state.weapon, state.ammo, target, state.part);
  const a = DATA.ammo[state.ammo];

  $("wstats").innerHTML = [
    [T("damage"), hp(b.Dmax) + (b.pellets > 1 ? ` ×${b.pellets}` : "")], [T("penetration"), hp(b.Pmax)],
    [T("full damage to"), fx(b.r0, 0) + " " + M], [T("minimum from"), fx(b.r1, 0) + " " + M],
    [T("minimum"), hp(b.Dmin)], [T("muzzle"), a.muzzle_speed + " " + Tc("unit", "m/s")],
    [T("rate"), (w.rounds_per_minute || "—") + " " + Tc("unit", "rpm")], [T("magazine"), w.magazine_capacity],
  ].map(([k, v]) => `<span>${k} <b>${v}</b></span>`).join("");
  drawScale(b);
  $("wall").value = state.wall || "";
  $("wallnote").textContent = !b.wall ? "" : b.wall.k > 0
    ? Tf("Gets through: k {k}, D {D} · P {P}.", { k: fx(b.wall.k, 2), D: hp(b.D), P: hp(b.P) })
    : Tf("Does not get through: penetration {P}, armour {A}.", { P: hp(b.wall.P), A: hp(b.wall.A) });

  // Doll: selected and covered parts.
  const arm = target.armour;
  document.querySelectorAll("#dollsvg [data-part]").forEach(n => {
    n.classList.toggle("sel", n.dataset.part === state.part);
    n.classList.toggle("covered", ((arm[n.dataset.part] || {}).ranged || 0) > 0);
  });
  const A = (arm[state.part] || {}).ranged || 0;
  $("partname").textContent = `${PARTS[state.part]} · ${T("armour")} ${hp(A)}`;
  setIcon($("wicon"), state.weapon); setIcon($("aicon"), state.ammo);
  for (const [slot] of SLOTS) {
    const key = state.armour[slot];
    const v = key && RULES.itemArmour(DATA.armour[key], (state.amods || {})[key] || {})[state.part];
    setIcon($("sloti-" + slot), key);
    $("sloti-" + slot).hidden = !key; $("slote-" + slot).hidden = !!key;
    $("slotv-" + slot).textContent = key ? (v ? `${hp(v.ranged || 0)} ${T("here")}` : T("not here")) : "";
    const taken = takenBy(slot);
    $("slot-" + slot).value = key || "";
    $("slot-" + slot).disabled = !!taken;
    $("spick-" + slot + "-btn").disabled = !!taken;
    paintSlotPicker(slot);
    $("slot-card-" + slot).classList.toggle("taken", !!taken);
    $("slote-" + slot).textContent = taken ? Tf("taken by {item}", { item: taken }) : T("nothing worn");
    $("slot-card-" + slot).classList.toggle("hit", !!v);
    $("slot-card-" + slot).classList.toggle("miss", !!key && !v);
    const next = slotParts(slot), nextPart = next[(next.indexOf(state.part) + 1) % next.length];
    const here = PARTS[state.part].toLowerCase(), there = PARTS[nextPart].toLowerCase();
    $("slotaim-" + slot).title = (key ? (v ? Tf("Covers the {part}.", { part: here }) : Tf("Does not cover the {part}.", { part: here })) + " " : "")
      + Tf("Click to aim at the {part}.", { part: there });
    $("slotaim-" + slot).setAttribute("aria-label", `${SLOTS.find(s => s[0] === slot)[1]}: ${Tf("aim at the {part}", { part: there })}`);
  }

  tintDoll(target, sim);
  drawMapOver(b);
  drawVerdict(w, b, sim);
  drawTrace(b, sim);
  drawPools(target, sim);
  drawSequence(target);
  drawChart(w, a, target);
  drawExplain(target, b, sim);
  drawHealing();
  // The two big tables simulate every part and every gun: draw them a frame
  // later so a click paints first, once for several quick clicks.
  later = () => { drawParts(target); drawCompare(target); };
  if (!laterQueued) { laterQueued = true; requestAnimationFrame(flushLater); }
}

function drawScale(b) {
  const max = Number($("dist").max);
  const sc = $("scale"); sc.innerHTML = "";
  for (let m = 0; m <= max; m += 25) sc.append(el("i", { style: `left:${m / max * 100}%` + (m === max ? ";transform:translateX(-100%);border-left:0;border-right:1px solid var(--ink-3);padding:4px 2px 0 0" : ""), text: m }));
  sc.append(el("span", { class: "band", style: `left:${b.r0 / max * 100}%;width:${Math.max(0.5, (Math.min(b.r1, max) - b.r0) / max * 100)}%` }));
  const where = state.dist <= b.r0 ? T("Full damage at this range.") :
    state.dist >= b.r1 ? T("Fully fallen off: minimum damage.") :
    Tf("Falling off: {share} of the way from minimum to full.", { share: pct(b.u) });
  $("falloffnote").textContent = Tf("Orange band: damage falls from {from} m to {to} m.", { from: fx(b.r0, 0), to: fx(b.r1, 0) }) + " " + where;
}

function drawVerdict(w, b, sim) {
  const f = fatalHit(sim);
  const t = ttk(w, sim.shots);
  const per = b.pellets > 1 ? T("per shot (all pellets)") : T("per hit");
  const from = sim.history[0][f.pool], left = from < buildTarget().max[f.pool], pool = POOLS[f.pool].toLowerCase();
  $("verdict").innerHTML = `
    <div><div class="lbl">${Tf("{pool} damage {per}", { pool: POOLS[f.pool], per })}</div><div class="big num">${hp(f.v)}</div>
      <div class="sub">${(left ? Tf("of {n} {pool} left", { n: hp(from), pool }) : Tf("of {n} {pool}", { n: hp(from), pool }))}</div></div>
    <div><div class="lbl">${T("Hits to kill")}</div><div class="big num">${isFinite(sim.shots) ? sim.shots : "∞"}</div>
      <div class="sub">${sim.killer ? Tf("dies when {pool} reaches 0", { pool: POOLS[sim.killer].toLowerCase() }) : T("this shot cannot kill")}</div></div>
    <div><div class="lbl">${T("Time to kill")}</div><div class="big num">${isFinite(t) ? fx(t, 2) : "—"}<small> ${Tc("unit", "s")}</small></div>
      <div class="sub">${T("every shot lands, no reload")}</div></div>`;
}

function drawTrace(b, sim) {
  const list = $("trace"); list.innerHTML = "";
  const li = (what, vals, why, hot) => list.append(el("li", { class: hot ? "hot" : "" },
    el("span", { class: "what", text: what }), el("span", { class: "vals", html: vals }), why ? el("span", { class: "why", html: why }) : null));
  li(T("Leaves the barrel"), `D ${hp(b.Dmax)} · P ${hp(b.Pmax)}`,
    T("Weapon damage × ammo <code>k_damage</code>, weapon pierce × ammo <code>k_arp</code>.")
    + (b.pellets > 1 ? " " + Tf("Each of the {n} pellets carries this.", { n: b.pellets }) : ""));
  li(Tf("Flies {m} m", { m: state.dist }), `D ${hp(b.D)} · P ${hp(b.P)}`,
    Tf("Speed {v0} → {v} m/s. Damage slides from full ({full}) to minimum ({min}) by speed between {from} and {to} m: here {share}. Penetration stays.", { v0: fx(b.v0, 0), v: fx(b.v, 0), full: hp(b.Dmax), min: hp(b.Dmin), from: fx(b.r0, 0), to: fx(b.r1, 0), share: pct(b.u) }), b.u < 1);
  if (b.wall) li(Tf("Through {wall}", { wall: wallName(wallOf()).toLowerCase() }), b.wall.k > 0 ? `×${fx(b.wall.k, 3)} → D ${hp(b.D)} · P ${hp(b.P)}` : T("stopped"),
    b.wall.k > 0 ? Tf("Penetration {P}, armour {A}. Damage, penetration and speed × k; then damage no higher than at {v} m/s.", { P: hp(b.wall.P), A: hp(b.wall.A), v: fx(b.wall.v, 0) })
      : Tf("Penetration {P} is not above armour {A}: the bullet stops.", { P: hp(b.wall.P), A: hp(b.wall.A) }), true);
  // The first pellet of the first shot.
  const firstId = sim.firstLog.length ? 0 : null;
  let seenDepth1 = new Set();
  for (const e of sim.firstLog) {
    if (e.step === "callback") li(e.name, `D ${hp(e.before)} → ${hp(e.D)} · P ${hp(e.P)}`, e.note || "", true);
    else if (e.step === "armour" && e.depth === 0) {
      const gap = e.A - e.P;
      const why = e.A === 0 ? T("No armour here, the full amount goes in.") :
        gap <= 0 ? Tf("Armour {A} is not above penetration {P}: nothing is stopped.", { A: hp(e.A), P: hp(e.P) }) :
        gap >= 1 ? T("Armour exceeds penetration by a full 100: the bullet does nothing.") :
        Tf("Armour {A} − penetration {P} = {gap}% of the damage is stopped.", { A: hp(e.A), P: hp(e.P), gap: hp(gap) });
      li(Tf("Hits {part}", { part: PARTS[e.part].toLowerCase() }), `×${fx(e.k, 3)} → ${hp(e.D)}`, why, e.A > e.P);
    } else if (e.step === "pool" && e.depth >= 1) {
      if (seenDepth1.has(e.part)) continue; seenDepth1.add(e.part);
      li(`→ ${POOLS[e.part]}`, `−${hp(e.D)} (${hp(e.before)} → ${hp(e.after)})`,
        e.part === "pain" ? T("Every hit anywhere also drains the shared pain pool. Pain at 0 kills.") :
        e.part === "body" ? T("Body at 0 kills.") :
        e.part === "head" ? T("Head holds only 40: at 0 it kills, below 20 it concusses.") :
        T("Limbs do not kill by themselves: an empty limb injures, the pain it carries can kill."));
    } else if (e.step === "second_chance") li(T("Second chance"), `${hp(e.before)} → ${hp(e.D)}`, T("The skill leaves the target alive once."), true);
    if (b.pellets > 1 && e.step === "pool" && e.depth >= 1 && seenDepth1.size >= 2) break;
  }
  if (b.pellets > 1) li(Tf("× {n} pellets", { n: b.pellets }), "", T("Each pellet is its own bullet: when several land, their damage adds up."));
}

// Under the doll: the pool the hit part feeds and pain, after the shot the
// stepper shows, with what that shot took and when the pool kills or breaks.
function drawPools(target, sim) {
  const box = $("pools"); box.innerHTML = "";
  const routes = (target.rows[state.part].routes || {}).ranged || {};
  const own = Object.keys(routes).find(p => p !== "pain" && p in target.max);
  const n = clamp(state.dollShot || 1, 1, sim.history.length - 1);
  const before = sim.history[n - 1], after = sim.history[n];
  for (const p of [own, "pain"].filter(Boolean)) {
    const max = target.max[p], left = after[p], lost = Math.max(0, before[p] - left);
    const zero = sim.events.find(e => e.pool === p && e.threshold === 0);
    const kills = zero && zero.affects.includes(0);
    const tag = zero && n >= zero.shot ? el("span", { class: "tag " + (kills ? "kill" : "cripple"),
      text: `${kills ? T("kills") : T("breaks")} @${zero.shot}` }) : null;
    box.append(el("div", { class: "dpool", style: `color:${poolColor(p)}` },
      el("span", { class: "name" }, POOLS[p], tag),
      el("span", { class: "t", html: `${hp(left)}<small> / ${hp(max)}</small>${lost > 0 ? ` <small>−${hp(lost)}</small>` : ""}` }),
      el("div", { class: "bar", html: `<span style="width:${left / max * 100}%"></span><em style="left:${left / max * 100}%;width:${lost / max * 100}%"></em>` })));
  }
  const ev = $("events"); ev.innerHTML = "";
  for (const e of sim.events) {
    const below = T("below") + " ", empty = T("empty"), move = T("movement");
    const what = e.affects.includes(0) ? `${POOLS[e.pool]} ${empty}: ${AFFECTS[0]}` :
      e.affects.length ? `${POOLS[e.pool]} ${e.threshold ? below + pct(e.threshold) : empty}: ${e.affects.map(x => AFFECTS[x] || x).join(", ")}${e.movement ? `, ${move} ${pct(e.movement)}` : ""}` :
      e.movement ? `${POOLS[e.pool]} ${below}${pct(e.threshold)}: ${move} ${pct(e.movement)}` :
      `${POOLS[e.pool]} ${below}${pct(e.threshold)}`;
    if (e.pool === "pain" && !e.affects.length) continue;
    ev.append(el("li", { html: `<b class="num">${T("shot")} ${e.shot}</b> · ${what}` }));
  }
}

function drawChart(w, a, target) {
  const host = $("chart");
  const max = Number($("dist").max);
  const W = 520, H = 200, L = 34, R = 10, Tp = 10, B = 24;
  const A = (target.armour[state.part] || {}).ranged || 0;
  const pts = [];
  for (let d = 0; d <= max; d += 2) {
    const b = bulletAt(w, a, d, wallArmour());
    pts.push({ d, raw: b.D * b.pellets, hit: b.D * armourFactor(A, b.P) * b.pellets });
  }
  const ymax = Math.max(...pts.map(p => p.raw)) * 1.1 || 1;
  const x = d => L + d / max * (W - L - R), y = v => Tp + (1 - v / ymax) * (H - Tp - B);
  const line = k => pts.map((p, i) => (i ? "L" : "M") + x(p.d).toFixed(1) + " " + y(p[k]).toFixed(1)).join("");
  const b0 = bulletAt(w, a, 0);
  let grid = "";
  const step = ymax > 1.5 ? 0.5 : ymax > 0.6 ? 0.2 : 0.1;
  for (let v = 0; v <= ymax; v += step) grid += `<line x1="${L}" x2="${W - R}" y1="${y(v)}" y2="${y(v)}"/>`;
  let ax = "";
  for (let v = 0; v <= ymax; v += step) ax += `<text x="${L - 6}" y="${y(v) + 3}" text-anchor="end">${hp(v)}</text>`;
  for (let m = 0; m <= max; m += 25) ax += `<text x="${x(m)}" y="${H - 6}" text-anchor="middle">${m} ${M}</text>`;
  const cur = bulletAt(w, a, state.dist, wallArmour());
  host.innerHTML = `<svg viewBox="0 0 ${W} ${H}" role="img" aria-label="${T("Damage over distance")}">
    <rect class="zone" x="${x(Math.min(b0.r0, max))}" y="${Tp}" width="${Math.max(0, x(Math.min(b0.r1, max)) - x(Math.min(b0.r0, max)))}" height="${H - Tp - B}"/>
    <g class="grid">${grid}</g><g class="axis">${ax}</g>
    <path class="lineA" d="${line("raw")}"/><path class="lineB" d="${line("hit")}"/>
    <line class="cursor" x1="${x(Math.min(state.dist, max))}" x2="${x(Math.min(state.dist, max))}" y1="${Tp}" y2="${H - B}"/>
    <circle class="dotA" cx="${x(Math.min(state.dist, max))}" cy="${y(cur.D * cur.pellets)}" r="4"/>
    <circle class="dot" cx="${x(Math.min(state.dist, max))}" cy="${y(cur.D * armourFactor(A, cur.P) * cur.pellets)}" r="4.5"/>
    <rect x="${L}" y="0" width="${W - L - R}" height="${H}" fill="transparent" id="chart-hit"/></svg>
    <div class="tip" id="tip" hidden></div>`;
  const svg = host.querySelector("svg"), tip = $("tip");
  const toD = ev => { const r = svg.getBoundingClientRect(); const px = (ev.clientX - r.left) / r.width * W; return clamp(Math.round((px - L) / (W - L - R) * max), 0, max); };
  $("chart-hit").addEventListener("pointermove", ev => {
    const d = toD(ev), b = bulletAt(w, a, d, wallArmour()), r = svg.getBoundingClientRect();
    tip.hidden = false; tip.style.left = (x(d) / W * r.width) + "px"; tip.style.top = (y(b.D * b.pellets) / H * r.height) + "px";
    tip.textContent = `${d} ${M} · ${hp(b.D * b.pellets)} → ${hp(b.D * armourFactor(A, b.P) * b.pellets)} ${T("after armour")}`;
  });
  $("chart-hit").addEventListener("pointerleave", () => { tip.hidden = true; });
  $("chart-hit").addEventListener("click", ev => { state.dist = toD(ev); update(); });
}

// Several shots one after another at the target as it is picked above (its
// armour, drugs, artefacts, skills and pain): each its part and, if given,
// its own distance. After the list, its last shot again until the target
// falls (engine.js simulateSequence). A row a shot: the lethal pools after it.
const SEQ_PRESETS = [[T("Head + body"), ["brain", "front"]], [T("Body only"), ["front"]], [T("Arms"), ["right_forearm"]]];
const SEQ_POOLS = ["pain", "body", "head"], SEQ_ROWS = 5;
function drawSequence(target) {
  // At most SEQ_ROWS shots: a longer list saved by an older page starts again.
  if (!Array.isArray(state.seq) || !state.seq.length || state.seq.length > SEQ_ROWS || !state.seq.every(s => s && s.part in PARTS))
    state.seq = SEQ_PRESETS[0][1].map(part => ({ part }));
  const seq = state.seq, maxDist = Number($("dist").max);
  const w = effectiveWeapon(state.weapon), a = DATA.ammo[state.ammo];
  const shots = seq.map(s => ({ part: s.part, bullet: bulletAt(w, a, s.dist ?? state.dist, wallArmour()) }));
  const run = simulateSequence(target, shots);
  const redraw = () => update();

  const presets = $("seqpresets"); presets.innerHTML = "";
  const same = parts => parts.length === seq.length && parts.every((p, i) => p === seq[i].part && seq[i].dist == null);
  for (const [label, parts] of SEQ_PRESETS)
    presets.append(el("button", { type: "button", class: "chip", text: label, "aria-pressed": String(same(parts)),
      onclick: () => { state.seq = parts.map(part => ({ part })); redraw(); } }));
  presets.append(el("button", { type: "button", class: "chip", text: "+ " + T("Add shot"), ...(seq.length >= SEQ_ROWS ? { disabled: "" } : {}),
    onclick: () => { state.seq.push({ ...seq[seq.length - 1] }); redraw(); } }));

  $("seqverdict").innerHTML = run.killer
    ? `${Tf("Falls at shot {n}", { n: `<b>${run.shots}</b>` })} · ${POOLS[run.killer].toLowerCase()} ${T("at 0")}`
    : T("does not kill");

  const t = $("seq"); t.innerHTML = "";
  t.append(el("thead", {}, el("tr", {}, ...["#", T("Body part"), `${T("Distance")}, ${M}`, ...SEQ_POOLS.map(p => POOLS[p]), ""].map(h => el("th", { text: h })))));
  const body = el("tbody");
  // A row a bullet: the ones set (a part and a distance to pick, — once the target is down), then
  // the ones added until it falls, greyed, SEQ_ROWS rows at most (the line above says the shot that
  // kills). The killing bullet's row marked.
  const count = Math.max(seq.length, Math.min(SEQ_ROWS, run.killer ? run.rows.length : 0));
  for (let i = 0; i < count; i++) {
    const r = run.rows[i], own = i < seq.length;
    const tr = el("tr", { class: [own ? "" : "rep", r && r.killer ? "kill" : ""].join(" ").trim() });
    tr.append(el("td", { class: "n", text: `#${i + 1}` }));
    if (own) {
      const sel = el("select", { "aria-label": `${T("Body part")} #${i + 1}` });
      for (const [k, name] of Object.entries(PARTS)) sel.append(el("option", { value: k, text: name }));
      sel.value = seq[i].part;
      sel.addEventListener("change", () => { seq[i].part = sel.value; redraw(); });
      const d = el("input", { type: "number", min: "0", max: String(maxDist), step: "1", placeholder: String(state.dist),
        "aria-label": `${T("Distance")} #${i + 1}` });
      if (seq[i].dist != null) d.value = seq[i].dist;
      d.addEventListener("change", () => {
        seq[i].dist = d.value === "" ? null : clamp(Math.round(Number(d.value)) || 0, 0, maxDist); redraw();
      });
      tr.append(el("td", {}, sel), el("td", {}, d));
    } else tr.append(el("td", { text: PARTS[r.part] }), el("td", { text: String(seq[seq.length - 1].dist ?? state.dist) }));
    for (const p of SEQ_POOLS) {
      const cell = el("td", { class: "n", text: r ? hp(r.H[p]) : "—" });
      if (r && r.killer === p) cell.append(" ", el("span", { class: "tag kill", text: T("kills") }));
      tr.append(cell);
    }
    const x = own && seq.length > 1 ? el("button", { type: "button", class: "x", text: "×", "aria-label": `${T("Remove shot")} #${i + 1}`,
      onclick: () => { seq.splice(i, 1); redraw(); } }) : null;
    tr.append(el("td", {}, x));
    body.append(tr);
  }
  t.append(body);
}

function drawParts(target) {
  const t = $("parts");
  const pools = ["body", "head", "pain"];
  let h = `<thead><tr><th>${T("Body part")}</th><th>${T("Armour")}</th><th>${T("Stopped")}</th>${pools.map(p => `<th>${POOLS[p]}</th>`).join("")}<th>${T("Limb")}</th><th>${T("Hits to kill")}</th><th>${T("Also")}</th></tr></thead><tbody>`;
  for (const part of Object.keys(PARTS)) {
    const { b, sim } = shotFor(state.weapon, state.ammo, target, part);
    const A = (target.armour[part] || {}).ranged || 0;
    const limb = Object.keys(sim.firstShot).find(p => /leg|hand/.test(p) && sim.firstShot[p] > 0);
    const side = sim.events.filter(e => /leg|hand/.test(e.pool) && e.threshold === 0).map(e => `<span class="tag cripple">${AFFECTS[e.affects[0]] || T("injury")} @${e.shot}</span>`).join(" ");
    h += `<tr class="click${part === state.part ? " me" : ""}" data-part="${part}"><td>${PARTS[part]}</td><td class="n">${hp(A)}</td>
      <td class="n">${pct(1 - armourFactor(A, b.P))}</td>
      ${pools.map(p => `<td class="n">${sim.firstShot[p] > 0 ? hp(sim.firstShot[p]) : "·"}</td>`).join("")}
      <td class="n">${limb ? hp(sim.firstShot[limb]) : "·"}</td>
      <td class="n"><b>${isFinite(sim.shots) ? sim.shots : "∞"}</b> <span class="note">${sim.killer ? POOLS[sim.killer].toLowerCase() : ""}</span></td><td>${side}</td></tr>`;
  }
  t.innerHTML = h + "</tbody>";
  t.querySelectorAll("tr.click").forEach(r => r.addEventListener("click", () => { state.part = r.dataset.part; update(); }));
}

function drawCompare(target) {
  const modes = [["best", T("best ammo")], ["default", T("default ammo")]];
  const cm = $("cmpmode"); cm.innerHTML = "";
  for (const [k, l] of modes) cm.append(el("button", { class: "chip", "aria-pressed": String(state.cmpAmmo === k), text: l, onclick: () => { state.cmpAmmo = k; update(); } }));
  const rows = [];
  for (const [key, w0] of Object.entries(DATA.weapons)) {
    if (w0.premium) continue;
    const cands = state.cmpAmmo === "best" ? ammoFor(key) : [defaultAmmo(key)];
    let best = null;
    for (const ak of cands) {
      const r = shotFor(key, ak, target, state.part);
      const f = fatalHit(r.sim);
      const t = ttk(r.w, r.sim.shots);
      const cand = { key, ak, w: r.w, b: r.b, sim: r.sim, f, t };
      if (!best || r.sim.shots < best.sim.shots || (r.sim.shots === best.sim.shots && f.v > best.f.v)) best = cand;
    }
    rows.push(best);
  }
  const K = state.sort.k, dir = state.sort.dir;
  const val = r => K === "name" ? nm(r.w) : K === "ammo" ? nm(DATA.ammo[r.ak]) : K === "level" ? loadedLevel(r.w, r.ak) :
    K === "dmg" ? -r.f.v : K === "ttk" ? r.t : K === "rpm" ? -(r.w.rounds_per_minute || 0) : K === "pen" ? -r.b.P : r.sim.shots;
  rows.sort((a, b) => { const x = val(a), y = val(b); return (typeof x === "string" ? x.localeCompare(y) : (x - y) || (a.t - b.t)) * dir; });
  const th = (k, l) => `<th data-k="${k}">${l}${K === k ? (dir > 0 ? " ▲" : " ▼") : ""}</th>`;
  let h = `<thead><tr>${th("name", T("Weapon"))}${th("level", T("Level"))}${th("ammo", T("Ammo"))}${th("pen", T("Pen. here"))}${th("dmg", T("Damage / hit"))}${th("shots", T("Hits to kill"))}${th("rpm", T("RPM"))}${th("ttk", T("Time to kill"))}</tr></thead><tbody>`;
  for (const r of rows) {
    h += `<tr class="click${r.key === state.weapon ? " me" : ""}" data-w="${r.key}" data-a="${r.ak}"><td class="wname"><img class="wico" alt="" data-icon="${r.key}">${nm(r.w)}</td><td class="n">${loadedLevel(r.w, r.ak)}</td><td>${nm(DATA.ammo[r.ak])}</td>
      <td class="n">${hp(r.b.P)}</td><td class="n">${hp(r.f.v)}</td><td class="n"><b>${isFinite(r.sim.shots) ? r.sim.shots : "∞"}</b></td>
      <td class="n">${r.w.rounds_per_minute || "—"}</td><td class="n">${isFinite(r.t) ? fx(r.t, 2) + " " + Tc("unit", "s") : "—"}</td></tr>`;
  }
  const t = $("cmp"); t.innerHTML = h + "</tbody>";
  // The lobby icons, by reference: not copied into the table's markup.
  t.querySelectorAll("img.wico").forEach(img => {
    const src = DATA.icons && DATA.icons[img.dataset.icon];
    if (src) img.src = src; else img.remove();
  });
  t.querySelectorAll("th[data-k]").forEach(c => c.addEventListener("click", () => {
    state.sort = { k: c.dataset.k, dir: state.sort.k === c.dataset.k ? -state.sort.dir : 1 }; update();
  }));
  t.querySelectorAll("tr.click").forEach(r => r.addEventListener("click", () => {
    state.weapon = r.dataset.w; state.ammo = r.dataset.a; window.scrollTo({ top: 0, behavior: "smooth" }); update();
  }));
}

// The rules, step by step in the bullet's order, each with the numbers taken
// from the data where they live; beside it, the shot chosen above as a
// running chain: what the step does, then the D and P after it, each in its
// own column (the same `b` and `sim` the trace shows: the first pellet of the
// first shot).
function drawExplain(target, b, sim) {
  const onyx = DATA.artefacts && DATA.artefacts.onyx, pk = DATA.drugs && DATA.drugs.painkiller;
  const pkK = pk && pk.damage_protection[0].hit_coeff;
  const log = sim.firstLog;
  // D and P × one factor, or each its own.
  const by = (m, dm, pm) => dm === pm ? `${m} ${dm}` : `D ${m} ${dm}, P ${m} ${pm}`;
  const none = T("none");
  // A result cell: its name, then its value in bold, then what follows it.
  const val = (name, v, rest) => [name ? `${name} ` : "", el("b", { text: v }), rest ? el("small", { text: ` ${rest}` }) : null];
  const DP = (D, P) => ({ d: val("D", hp(D)), p: val("P", hp(P)) });
  const fired = b.wall || b;
  // A bullet the wall keeps reaches nothing: the steps after it show "—".
  const stopped = !!b.wall && !(b.wall.k > 0);
  const forestSkill = (DATA.skills || {}).forest_protection;
  const forest = forestSkill && log.find(e => e.step === "callback" && e.depth === 0 && e.name === nm(forestSkill));
  const onyxLog = log.filter(e => e.step === "callback" && e.depth === 0 && e !== forest);
  const armour = log.find(e => e.step === "armour" && e.depth === 0);
  const pool = log.find(e => e.step === "pool" && e.depth >= 1 && e.part !== "pain");
  const pain = log.find(e => e.step === "pool" && e.part === "pain");
  const drug = log.find(e => e.step === "callback" && e.part === "pain");
  const painK = armour && ((target.rows[armour.part].routes || {}).ranged || {}).pain;
  const onyxAfter = onyxLog.length ? onyxLog[onyxLog.length - 1] : { D: b.D, P: b.P };
  const onyxMul = onyx && (state.fx && state.fx.onyxMode === "active" ? onyx.active : onyx.passive).damage_mul;
  const sup = n => n > 1 ? String(n).replace(/\d/g, c => "⁰¹²³⁴⁵⁶⁷⁸⁹"[c]) : "";
  const after = (cond, shot) => stopped ? { in: null } : cond ? shot() : { in: null };
  // [label, rule, this shot: { in, d, p } or { in, dp }; in null: "—"]
  const steps = [
    [T("Bullet"), T("D, P = weapon × ammo, D falling with distance"),
      { in: `${state.dist} ${M}` + (b.pellets > 1 ? " · " + Tf("{n} pellets", { n: b.pellets }) : ""), ...DP(fired.D, fired.P) }],
    [T("Wall"), T("P ≤ A: the bullet stays in the wall · else D, P × (1 − q³ (2 − q)), q = A / P"),
      !b.wall ? { in: none, none: true, ...DP(b.D, b.P) } : stopped ? { in: T("stays in the wall") }
        : { in: `${wallName(wallOf()).toLowerCase()}, A ${hp(b.wall.A)}: × ${fx(b.wall.k, 2)}`, ...DP(b.D, b.P) }],
    onyx && [nm(onyx),
      `D, P ${by("×", onyx.passive.damage_mul, onyx.passive.armor_piercing_mul)} ${T("each")} · ${T("active")} ${by("×", onyx.active.damage_mul, onyx.active.armor_piercing_mul)}`,
      after(true, () => onyxLog.length ? { in: `× ${onyxMul}${sup(onyxLog.length)}`, ...DP(onyxAfter.D, onyxAfter.P) }
        : { in: none, none: true, ...DP(onyxAfter.D, onyxAfter.P) })],
    forestSkill && [nm(forestSkill), `D × (1 − ${forestSkill.step} × ${T("rank")}) · ${T("inside an anomaly")}`,
      after(true, () => forest ? { in: `× ${+(forest.before ? forest.D / forest.before : 1).toFixed(2)}`, ...DP(forest.D, forest.P) }
        : { in: none, none: true, ...DP(onyxAfter.D, onyxAfter.P) })],
    [T("Armour"), T("D × (1 − (armour − P) / 100)"),
      after(armour, () => ({ in: Tf("{part}, armour {A} − P {P}", { part: PARTS[armour.part].toLowerCase(), A: hp(armour.A), P: hp(armour.P) }), d: val(T("hit"), hp(armour.D)) }))],
    [T("Pools"), T("chest, back → body · head, face → head · leg, foot → leg · arm, hand → hand"),
      after(pool, () => ({ in: "", dp: val(POOLS[pool.part].toLowerCase(), `−${hp(pool.D)}`, `(${hp(pool.before)} → ${hp(pool.after)})`) }))],
    [T("Pain"), T("× 1 chest, head, arms · 0.9 legs · 0.8 hands, feet")
      + (pk ? ` · × ${pkK} ${nm(pk)}` : ""),
      after(pain, () => ({ in: `× ${painK}${drug ? ` × ${pkK} ${drug.name}` : ""}`, dp: val(POOLS.pain.toLowerCase(), `−${hp(pain.D)}`) }))],
    [T("Death"), T("body, head or pain at 0"),
      after(true, () => ({ in: "", dp: sim.killer ? [el("b", { text: Tf("{n} hits", { n: sim.shots }) }),
        el("small", { text: ` · ${POOLS[sim.killer].toLowerCase()} ${T("at 0")}` })] : [el("b", { text: T("does not kill") })] }))],
  ].filter(Boolean);
  const list = $("explain"); list.innerHTML = "";
  steps.forEach(([label, rule, ex], i) => list.append(el("li", {},
    el("span", { class: "n", text: `${i + 1}.` }), el("span", { class: "name", text: label }), el("span", { class: "rule", text: rule }),
    el("span", { class: ex.in == null || ex.none ? "in none" : "in", text: ex.in ?? "—" }),
    ...(ex.dp ? [el("span", { class: "dp" }, ...ex.dp)] : ex.d ? [el("span", { class: "d" }, ...ex.d), el("span", { class: "p" }, ...(ex.p || []))] : []))));
  const legend = $("explainlegend"); legend.innerHTML = "";
  [["D", T("damage")], ["P", T("penetration")], ["A", T("wall armour")]]
    .forEach(([k, v], i) => legend.append(i ? " · " : "", el("b", { text: k }), ` ${v}`));
  // hitPart: a pool takes one bullet's largest contribution, not their sum.
  $("explainnote").textContent = T("One bullet through several parts: each pool loses only its biggest hit, not the sum (hands 40 + 40, chest 35 → pain −40, not −115).");
}

// The healing section's picks, each on or off in any mix: the Larkspurs
// carried (none to four) and each booster as item tiles (each with its card
// on hover); then, as the lobby's
// bonus rows, the regeneration bonus of each slot with pieces that roll it or
// have it built in (a button per grade) and the medical skills (a button per
// rank). The picked button again clears it.
const larkspurs = () => clamp(state.larkspur ?? 1, 0, 4);
function fillHealPick() {
  const rec = DATA.recovery || {}, pick = state.heal = state.heal || {}, host = $("healpick");
  const lark = DATA.artefacts && DATA.artefacts.lifebone;
  const redraw = () => { save(); drawHealing(); };
  const tile = (key, label, on, click) => {
    const src = DATA.icons && DATA.icons[key];
    const b = el("button", { type: "button", class: "fxtile", title: label, "aria-label": label, "aria-pressed": String(on) },
      src ? el("img", { src, alt: "" }) : el("span", { text: label }));
    b.addEventListener("click", click);
    return b;
  };
  const items = el("div", { class: "fxrow" });
  if (lark) {
    const tiles = [1, 2, 3, 4].map(i => tile("artefact_lifebone", `${nm(lark)} ×${i}`, i <= larkspurs(), () => {
      state.larkspur = larkspurs() === i ? i - 1 : i;
      tiles.forEach((t, j) => t.setAttribute("aria-pressed", String(j < state.larkspur)));
      redraw();
    }));
    items.append(el("span", { class: "lbl", text: nm(lark) }), ...tiles.map(t => RULES.hinted(t, RULES.artefactCard(lark))));
  }
  pick.boosters = pick.boosters || {};
  // A booster's tile shows its card (what it gives) on hover or focus.
  for (const [key, b] of Object.entries(rec.boosters || {})) {
    const t = tile(key, nm(b), !!pick.boosters[key], function () {
      pick.boosters[key] = !pick.boosters[key]; this.setAttribute("aria-pressed", String(pick.boosters[key])); redraw();
    });
    items.append(el("span", { class: "lbl", text: nm(b) }), RULES.hinted(t, RULES.card(nm(b), b.card || [])));
  }
  const panel = el("div", { class: "gamemods rows" });
  if (rec.gear) {
    pick.gear = pick.gear || {};
    const src = DATA.mod_icons && DATA.mod_icons[rec.gear.icon], name = loc(rec.gear, "label");
    const text = id => `+${+(rec.gear.grades.find(g => g.id === id).value * 100).toFixed(1)}%`;
    // A slot's row: the grades a piece there can carry, rolled or built in
    // ("built in" when none rolls it); its card names the items that have one built in.
    for (const [slot, label] of SLOTS) {
      const s = rec.gear.slots.find(x => x.slot === slot); if (!s) continue;
      const row = `${name}, ${label.toLowerCase()}${s.rolls ? "" : ` (${Tc("regeneration", "built in")})`}`;
      const items = Object.entries(s.built_in).flatMap(([id, keys]) => [...new Set(keys.map(k => nm(DATA.armour[k])))]
        .map(item => ({ label: item, value: text(id), good: true })));
      const card = items.length ? RULES.card(row, items) : null;
      if (card) card.firstChild.after(el("span", { class: "gtext", text: T("Built into some items") }));
      panel.append(RULES.stepsRow(src ? el("img", { class: "gico", src, alt: "" }) : el("span", { class: "gico" }), row,
        s.grades.map(id => [id, text(id)]), pick.gear, slot, redraw, card));
    }
  }
  pick.skills = pick.skills || {};
  for (const [key, sign, unit] of [["metabolism", "−", ` ${Tc("unit", "s")}`], ["strong_bones", "+"], ["medical_training", "+"], ["take_cover", "+"], ["fast_bandaging", "−"], ["full_recovery", "+"]]) {
    const row = RULES.skillRow(key, sign, unit, pick.skills, redraw);
    if (row) panel.append(row);
  }
  host.append(items, ...(panel.children.length ? [panel] : []));
}
// Healing compared, with the picks above: recovering by itself, the Larkspurs
// carried and one activated, the medikits and bandages; every number from the
// data, every rule RULES' (regeneration, medicine). An activated Larkspur
// fills every pool at once (exe patch 54, no config says so: artefacts.md).
function drawHealing() {
  const row = n => DATA.body.find(r => r.name === n);
  const pools = ["body", "head", "right_leg", "pain"];
  // A speed is health a second, written out: "44.8/s" read as 44.8 seconds.
  const perS = " " + Tc("unit", "HP/s"), sec = Tc("unit", "s"), dash = "—";
  const full = T("full"), fixed = T("fixed");
  const kit = RULES.recoveryKit(state.heal), n = larkspurs();
  const num = x => String(+x.toFixed(2));
  const regen = count => pools.map(p => RULES.regeneration(row(p), kit, count));
  const cell = x => `+${num(x.speed * 100)}${perS} → ${x.cap >= 1 ? full : num(x.max * x.cap * 100)}`;
  const starts = x => Tf("{s} s without hits", { s: num(x.wait) });
  const rows = [];
  const own = regen(0);
  // A row's name with its item's lobby icon.
  const named = (text, key) => { const src = key && DATA.icons && DATA.icons[key]; return (src ? `<img class="wico" alt="" src="${src}">` : "") + `<b>${text}</b>`; };
  rows.push([named(T("By itself")), starts(own[0]), ...own.map(cell),
    Tf("ends after {s} s without hits", { s: num(own[0].wait) })]);
  const lark = DATA.artefacts && DATA.artefacts.lifebone;
  if (lark) {
    if (n) {
      const carried = regen(n);
      rows.push([named(`${nm(lark)} ×${n}, ${T("carried")}`, "artefact_lifebone"), starts(carried[0]), ...carried.map(cell), dash]);
    }
    const cures = (lark.active.remove_affects || []).length;
    rows.push([named(`${nm(lark)}, ${T("activated")}`, "artefact_lifebone"), Tf("at once, every {s} s", { s: lark.cooldown_s }), full, full, full, full, cures ? fixed : dash]);
  }
  for (const key of ["medkit", "military_medkit", "blackmarket_medkit", "science_medkit", "bandages"]) {
    const d = DATA.drugs && DATA.drugs[key]; if (!d) continue;
    const m = RULES.medicine(d, kit), heal = d.heal_total || {};
    const gains = (p, i) => {
      const gain = (heal[p] || 0) * m.heals;
      return gain <= 0 ? dash : gain >= own[i].max ? full : `+${hp(gain)}`;
    };
    rows.push([named(nm(d), key), Tf("{delay} s after use, for {s} s", { delay: num(m.delay_s), s: d.activity_s }),
      ...pools.map(gains), (d.remove_affects || []).length ? fixed : dash]);
  }
  // From empty to full: the wait, then the pool at its speed; a row for each
  // number of Larkspurs, the picked one marked.
  const cols = ["body", "right_leg", "pain"];
  const timeTo = (p, k) => { const x = RULES.regeneration(row(p), kit, k); return x.cap >= 1 ? x.wait + x.max / x.speed : { stops: x.max * x.cap }; };
  const table = (lark ? [0, 1, 2, 3, 4] : [0]).map(k => cols.map(p => timeTo(p, k)));
  const best = cols.map((_, c) => Math.min(...table.map(t => typeof t[c] === "number" ? t[c] : Infinity)));
  const fcell = (v, c) => typeof v === "number" ? (Math.abs(v - best[c]) < 1e-9 ? `<b>${fx(v, 1)} ${sec}</b>` : `${fx(v, 1)} ${sec}`)
    : Tf("stops at {n}", { n: num(v.stops * 100) });
  $("fulltime").innerHTML = `<thead><tr><th>${T("From empty to full")}</th>${[POOLS.body, T("Leg or hand"), POOLS.pain].map(h => `<th>${h}</th>`).join("")}</tr></thead><tbody>` +
    table.map((t, k) => `<tr${k === n ? ' class="me"' : ""}><td>${k ? `${nm(lark)} ×${k}` : T("No Larkspur")}</td>${t.map((v, c) => `<td class="n">${fcell(v, c)}</td>`).join("")}</tr>`).join("") + "</tbody>";
  const head = ["", T("Starts"), POOLS.body, POOLS.head, T("Legs, hands"), POOLS.pain, T("Broken leg, hand")];
  $("heal").innerHTML = `<thead><tr>${head.map(h => `<th>${h}</th>`).join("")}</tr></thead><tbody>` +
    rows.map(r => `<tr><td class="hname">${r[0]}</td>${r.slice(1).map(c => `<td>${c}</td>`).join("")}</tr>`).join("") + "</tbody>";
}

// ---------- map ----------
// Top-down renders on the in-game minimap's square: pixel <-> world metres is
// one affine per map (image right = +x, up = +z). Heights are a 64x64 grid of
// ground level, so the distance includes the slope (not floors in buildings).
const affine = (m, x, y) => [m[0] * x + m[1] * y + m[2], m[3] * x + m[4] * y + m[5]];
function groundAt(map, x, z) {
  const e = map.elevation; if (!e) return 0;
  const fc = (x - map.bounds.x_min) / e.cell_m - 0.5, fr = (map.bounds.z_max - z) / e.cell_m - 0.5;
  const c0 = clamp(Math.floor(fc), 0, e.grid - 1), r0 = clamp(Math.floor(fr), 0, e.grid - 1);
  const c1 = Math.min(c0 + 1, e.grid - 1), r1 = Math.min(r0 + 1, e.grid - 1);
  const tx = clamp(fc - c0, 0, 1), ty = clamp(fr - r0, 0, 1), h = e.heights;
  return (h[r0][c0] * (1 - tx) + h[r0][c1] * tx) * (1 - ty) + (h[r1][c0] * (1 - tx) + h[r1][c1] * tx) * ty;
}
function fillMaps() {
  if (!DATA.maps) { $("h-map").closest("section").hidden = true; return; }
  const s = $("mapsel"), vers = $("mapvers");
  // Each map once, by group (the Maps tab's: its places), its versions as chips beside it; a
  // page built without the Maps tab lists every map as its own.
  const groups = DATA.groups || [{ name: "", places: Object.entries(DATA.maps).map(([k, m]) => ({ ...m, maps: [k] })) }];
  const places = groups.flatMap(g => g.places);
  const placeOf = key => places.find(p => p.maps.includes(key));
  for (const g of groups) {
    const options = g.places.map(p => el("option", { value: p.maps[0], text: nm(p) }));
    if (g.name) s.append(el("optgroup", { label: g.name }, ...options)); else s.append(...options);
  }
  if (!DATA.maps[state.map]) state.map = Object.keys(DATA.maps)[0];
  const pick = key => { state.map = key; state.mapA = state.mapB = null; paintPlace(); paintViews(); drawMapBase(); update(); };
  const paintPlace = () => {
    const p = placeOf(state.map);
    s.value = p.maps[0];
    vers.style.display = p.maps.length < 2 ? "none" : "";
    vers.replaceChildren(...(p.maps.length < 2 ? [] : p.maps.map(key => {
      const c = el("button", { type: "button", class: "chip", text: DATA.maps[key].version, "aria-label": nm(DATA.maps[key]) });
      c.setAttribute("aria-pressed", String(key === state.map));
      c.addEventListener("click", () => pick(key));
      return c;
    })));
  };
  s.addEventListener("change", () => pick(s.value));
  $("mapclear").addEventListener("click", () => { state.mapA = state.mapB = null; update(); });
  // The render or the game's minimap (same frame), where the map has one.
  const views = $("mapviews");
  const paintViews = () => {
    views.hidden = !DATA.maps[state.map].minimap;
    for (const c of views.children) c.setAttribute("aria-pressed", String(c.dataset.view === state.mapView));
  };
  for (const [v, text] of [["minimap", T("Minimap")], ["render", T("From above")]]) {
    const c = el("button", { type: "button", class: "chip", text });
    c.dataset.view = v;
    c.addEventListener("click", () => { state.mapView = v; paintViews(); drawMapBase(); update(); });
    views.append(c);
  }
  paintPlace();
  paintViews();
  drawMapBase();
}
function drawMapBase() {
  const m = DATA.maps[state.map];
  // The play area (the native minimap's part of the render), not the whole square.
  const [vx, vy, vw, vh] = m.play || [0, 0, m.size[0], m.size[1]];
  $("mapview").innerHTML = `<svg viewBox="${vx} ${vy} ${vw} ${vh}" style="width:min(100%, calc(90vh * ${vw / vh}))" role="img" aria-label="${T("Top-down view of")} ${nm(m)}">
    <image href="${state.mapView === "minimap" && m.minimap ? m.minimap : m.image}" width="${m.size[0]}" height="${m.size[1]}" preserveAspectRatio="none"/><g id="mapover"></g></svg>`;
  const svg = $("mapview").querySelector("svg");
  svg.addEventListener("click", ev => {
    const r = svg.getBoundingClientRect();
    const px = vx + (ev.clientX - r.left) / r.width * vw, py = vy + (ev.clientY - r.top) / r.height * vh;
    const [x, z] = affine(m.p2w, px, py);
    if (!state.mapA || state.mapB) { state.mapA = [x, z]; state.mapB = null; }
    else state.mapB = [x, z];
    update();
  });
}
function drawMapOver(b) {
  if (!DATA.maps) return;
  const m = DATA.maps[state.map], g = $("mapover"); if (!g) return;
  const ppm = 1 / m.mpp;
  let h = "";
  const P = w => affine(m.w2p, w[0], w[1]);
  if (state.mapA) {
    const [ax, ay] = P(state.mapA);
    h += `<circle class="ring min" cx="${ax}" cy="${ay}" r="${b.r1 * ppm}"/><circle class="ring full" cx="${ax}" cy="${ay}" r="${b.r0 * ppm}"/>`;
    if (state.mapB) {
      const [bx, by] = P(state.mapB);
      h += `<line class="shotline" x1="${ax}" y1="${ay}" x2="${bx}" y2="${by}"/>`;
      h += `<circle class="pt b" cx="${bx}" cy="${by}" r="12"/><text x="${bx + 18}" y="${by - 14}">${mapDistance()} ${M}</text>`;
    }
    h += `<circle class="pt a" cx="${ax}" cy="${ay}" r="12"/>`;
  }
  g.innerHTML = h;
  const read = $("mapread");
  // Under the map, two lines whatever the state: what to do or what was
  // measured, then the rings' legend. The map never moves.
  let line;
  if (state.mapA && state.mapB) {
    const [x1, z1] = state.mapA, [x2, z2] = state.mapB;
    const flat = Math.hypot(x2 - x1, z2 - z1);
    const dh = groundAt(m, x2, z2) - groundAt(m, x1, z1);
    const slant = Math.hypot(flat, dh), sign = dh >= 0 ? "+" : "−";
    line = Tf("<b>{m} m</b> ({across} across, {sign}{height} height). Click again to start over.", { m: slant.toFixed(1), across: flat.toFixed(1), sign, height: Math.abs(dh).toFixed(1) });
  } else line = state.mapA ? T("Now click the target.") : T("Click the shooter, then the target.");
  read.innerHTML = line + "<br>" + Tf("Orange ring: full damage to {from} m; dashed: minimum from {to} m.", { from: b.r0.toFixed(0), to: b.r1.toFixed(0) });
}
// Move the target along the shooter's line until the slant distance is `dist`.
function slideMapTarget(dist) {
  if (!DATA.maps || !state.mapA || !state.mapB) return;
  const m = DATA.maps[state.map], [x1, z1] = state.mapA;
  const flat0 = Math.hypot(state.mapB[0] - x1, state.mapB[1] - z1);
  if (!(flat0 > 0)) return;
  const ux = (state.mapB[0] - x1) / flat0, uz = (state.mapB[1] - z1) / flat0, g0 = groundAt(m, x1, z1);
  let flat = dist;
  for (let i = 0; i < 6; i++) flat = Math.sqrt(Math.max(0, dist * dist - (groundAt(m, x1 + ux * flat, z1 + uz * flat) - g0) ** 2));
  state.mapB = [x1 + ux * flat, z1 + uz * flat];
  mapSig = JSON.stringify([state.map, state.mapA, state.mapB]);
}
// The measured distance, rounded to the metre the slider uses.
function mapDistance() {
  if (!DATA.maps || !state.mapA || !state.mapB) return null;
  const m = DATA.maps[state.map], [x1, z1] = state.mapA, [x2, z2] = state.mapB;
  return Math.round(Math.hypot(Math.hypot(x2 - x1, z2 - z1), groundAt(m, x2, z2) - groundAt(m, x1, z1)));
}

// ---------- wiring ----------
fillWeapons(); fillWalls(); fillArmour(); drawDoll(); fillMaps(); fillHealPick();
// The pain pool's own regeneration, from its row (no skills).
{ const p = DATA.body.find(r => r.name === "pain");
  $("painnote").textContent = Tf("Pain drains back to none at {rate} a second once {s} s pass without a hit.", { rate: hp(p.regeneration_speed), s: +p.regeneration_timeout.toFixed(2) }); }
$("dollprev").addEventListener("click", () => { state.dollShot = (state.dollShot || 1) - 1; update(); });
$("dollnext").addEventListener("click", () => { state.dollShot = (state.dollShot || 1) + 1; update(); });
if (RULES.renderExtras) RULES.renderExtras(state, update);
$("weapon").addEventListener("change", e => { state.weapon = e.target.value; state.ammo = defaultAmmo(state.weapon); update(); });
$("ammo").addEventListener("change", e => { state.ammo = e.target.value; update(); });
$("dist").addEventListener("input", e => { state.dist = Number(e.target.value); slideMapTarget(state.dist); update(); });
$("pain").addEventListener("input", e => { state.pain = Number(e.target.value); update(); });
if (!DATA.weapons[state.weapon]) state.weapon = Object.keys(DATA.weapons)[0];
update();
