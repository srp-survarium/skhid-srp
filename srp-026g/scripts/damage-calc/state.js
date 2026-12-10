// What a browser kept of the page (localStorage "srp-dmg"), read once into a state the page can
// draw. A release retires items and bonuses, and an older page kept other shapes: a field that
// names something the game's data no longer has, or is not of its kind, gives way to the page's
// default (a worn piece to an empty slot, a bonus to none). The ammo, the wall, the map and the
// sequence are checked where the page uses them, against what it offers then.
// data: the page's DATA; defaults: the state of a first visit; parts and slots: the body parts and
// the armour slots the page has.
function restoreState(saved, data, defaults, parts, slots) {
  const state = JSON.parse(JSON.stringify(defaults));
  const obj = x => !!x && typeof x === "object" && !Array.isArray(x);
  if (!obj(saved)) saved = {};
  const str = x => typeof x === "string", num = x => typeof x === "number" && isFinite(x);
  const own = (o, k) => obj(o) && str(k) && Object.prototype.hasOwnProperty.call(o, k);
  const point = x => Array.isArray(x) && x.length === 2 && x.every(num);
  const take = (field, ok) => { if (ok(saved[field])) state[field] = saved[field]; };

  take("weapon", k => own(data.weapons, k));
  take("ammo", str);
  take("dist", num);
  take("part", k => parts.includes(k));
  take("cmpAmmo", k => k === "best" || k === "default");
  take("sort", s => obj(s) && str(s.k) && (s.dir === 1 || s.dir === -1));
  for (const field of ["mapView", "map", "wall"]) take(field, str);
  for (const field of ["pain", "dollShot", "larkspur"]) take(field, num);
  for (const field of ["mapA", "mapB"]) take(field, x => x === null || point(x));
  take("seq", Array.isArray);

  // A slot's piece: one the game still has, for that slot.
  if (obj(saved.armour))
    for (const slot of slots) {
      const key = saved.armour[slot];
      if (key === "" || (own(data.armour, key) && data.armour[key].slot === slot)) state.armour[slot] = key;
      else if (key !== undefined) state.armour[slot] = "";
    }

  // An item's picked bonuses: of an item the game has, a bonus of a type that item rolls.
  const picks = (kept, items) => {
    const out = {};
    if (!obj(kept)) return out;
    for (const [key, pick] of Object.entries(kept)) {
      if (!own(items, key) || !obj(pick) || !obj(pick.mod)) continue;
      const types = ((items[key].mod_types || {}).mod || []).map(String), mod = {};
      for (const [type, id] of Object.entries(pick.mod))
        if (types.includes(type) && own(data.mods, id) && data.mods[id].kind === "mod" && String(data.mods[id].type) === type)
          mod[type] = id;
      out[key] = { mod };
    }
    return out;
  };
  state.wmods = picks(saved.wmods, data.weapons);
  state.amods = picks(saved.amods, data.armour);

  // The protection's and the recovery's picks: maps of switches and ranks.
  const flags = x => obj(x) ? Object.fromEntries(Object.entries(x).filter(([, v]) => typeof v === "boolean")) : {};
  const ranks = x => obj(x) ? Object.fromEntries(Object.entries(x).filter(([, v]) => num(v))) : {};
  if (obj(saved.fx)) {
    const fx = saved.fx;
    state.fx = { drugs: flags(fx.drugs), skills: ranks(fx.skills) };
    if (Number.isInteger(fx.onyx) && fx.onyx >= 0 && fx.onyx <= 4) state.fx.onyx = fx.onyx;
    if (fx.onyxMode === "passive" || fx.onyxMode === "active") state.fx.onyxMode = fx.onyxMode;
  }
  if (obj(saved.heal)) {
    const gear = obj(saved.heal.gear) ? Object.fromEntries(Object.entries(saved.heal.gear).filter(([, v]) => str(v) || num(v))) : {};
    state.heal = { gear, boosters: flags(saved.heal.boosters), skills: ranks(saved.heal.skills) };
  }
  return state;
}

if (typeof module !== "undefined") module.exports = { restoreState };
