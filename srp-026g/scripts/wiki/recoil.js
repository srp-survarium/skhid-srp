// Model of the game's recoil as exe patch 274 runs it (the `recoil` crate,
// docs/notes/recoil.md; the game's own shot 0x331C50, tick 0x331A50 and
// recovery 0x3321E0 with two changes): a shot's kick arrives whole by the
// shot's time plus its kick time, whenever in a 50 ms tick the shot falls,
// and the recovery starts `compensation_delay` after the weapon could have
// fired again. A weapon's `recoil` block may also say `recoil_limit`,
// `side_recoil_limit` and `shake_recoil_limit` (how far along its axis a
// kick is nothing; 0: no taper, every kick whole; either way the axis stops
// at its clip's range), `first_shot_recoil_scale` and
// `first_shot_reset_time` (a run: shots each within it of the one before),
// `top_`, `left_` and `right_recoil_growth` and their `_limit` (shot n of a
// run draws that kick times first_shot_recoil_scale + n x growth, stopped at
// the limit and at 0; none: the first times its scale, every other 1),
// `aimed_recoil_scale`, `crouch_recoil_scale` and `kick_time`. With it, from the exe (re-kit rows of those addresses):
// - the camera shake, a third recoil axis `z` run like the climb (a draw in
//   [min_shake_recoil, max_shake_recoil] per shot, the same PID back to 0)
//   weighting the stock clip camerashake_v2 (CAMERA_SHAKE, degrees), which
//   only plays while firing from the hip, at shake_time_scale x 30 frames/s;
// - each axis's step a shot (the kick and the shake) times max(0, 1 + S18),
//   the kit's recoil modifier (apply_modifier, index 12h, weight 1, at
//   0x331DC7, 0x331EA5 and 0x331F5A); the ramp follows it, the recovery not;
// - the spread (spread.js: the state's parts, and the shots' part run here
//   at the ticks); a bullet tilts 0.5 x D x frac(N(0, 0.5)) degrees at a
//   uniform angle (get_dispersed_bullet_direction 0x2E1D50).
// Random draws are this file's own seeded ones, not the game's generator;
// the kick's draws are the same with or without spread and shake.
(() => {
  const TOP = 63.735, SIDE = 21.48, TICK = 50;
  const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
  const finite = (object, keys) => keys.every(key => typeof object[key] === 'number' && Number.isFinite(object[key]));
  function parseShake(raw) {
    if (!finite(raw, ['min_shake_recoil', 'max_shake_recoil', 'shake_time_scale'])) return null;
    return Object.freeze({range: [raw.min_shake_recoil, raw.max_shake_recoil], timeScale: raw.shake_time_scale});
  }
  // A weapon's own values over the rule (the crate's Tuning): STOCK for a
  // config with none of the keys; null (no model) with one that is no value,
  // as the crate refuses it (the game data never has one: a custom gun's). A limit is
  // in units (the clip's range is 1), null for none; a growth {perShot, limit
  // (null: not stopped)} of each drawn kick, null for none.
  const AXES = ['top', 'left', 'right'];
  const STOCK = Object.freeze({delayMs: 50, limit: 1, sideLimit: 1, shakeLimit: 1, firstAfterMs: 300, firstScale: 1,
    growth: Object.freeze({top: null, left: null, right: null}), aimedScale: 1, crouchScale: 1, kickMs: null});
  const GROWTH = AXES.flatMap(axis => [`${axis}_recoil_growth`, `${axis}_recoil_growth_limit`]);
  const KEYS = ['compensation_delay', 'recoil_limit', 'side_recoil_limit', 'shake_recoil_limit', 'first_shot_recoil_scale',
    'first_shot_reset_time', 'aimed_recoil_scale', 'crouch_recoil_scale', 'kick_time', ...GROWTH];
  function tuning(raw) {
    const given = KEYS.filter(key => raw[key] !== undefined);
    // A growth and its limit any number, every other key 0 or more; a limit without a growth (or 0) is no value.
    if (!given.every(key => typeof raw[key] === 'number' && Number.isFinite(raw[key]) && (GROWTH.includes(key) || raw[key] >= 0))) return null;
    const growth = Object.fromEntries(AXES.map(axis => {
      const perShot = raw[`${axis}_recoil_growth`] ?? 0, limit = raw[`${axis}_recoil_growth_limit`];
      return [axis, perShot === 0 ? (limit === undefined ? null : undefined) : {perShot, limit: limit ?? null}];
    }));
    if (Object.values(growth).includes(undefined)) return null;
    const value = (key, stock, of = v => v) => given.includes(key) ? of(raw[key]) : stock;
    const ms = seconds => Math.ceil(seconds * 1000);
    const limit = unit => v => v === 0 ? null : v / unit;
    return Object.freeze({delayMs: value('compensation_delay', STOCK.delayMs, ms),
      limit: value('recoil_limit', STOCK.limit, limit(TOP)), sideLimit: value('side_recoil_limit', STOCK.sideLimit, limit(SIDE)),
      shakeLimit: value('shake_recoil_limit', STOCK.shakeLimit, limit(1)),
      firstAfterMs: value('first_shot_reset_time', STOCK.firstAfterMs, ms),
      firstScale: value('first_shot_recoil_scale', STOCK.firstScale), growth: Object.freeze(growth),
      aimedScale: value('aimed_recoil_scale', STOCK.aimedScale), crouchScale: value('crouch_recoil_scale', STOCK.crouchScale),
      kickMs: value('kick_time', STOCK.kickMs, ms)});
  }
  function parse(raw) {
    const required = ['rpm', 'magazine', 'recoil_power', 'min_top_recoil', 'max_top_recoil',
      'min_left_recoil', 'max_left_recoil', 'min_right_recoil', 'max_right_recoil',
      'compensation_proportional_gain', 'compensation_integral_gain', 'compensation_derivational_gain'];
    if (!raw || required.some(k => typeof raw[k] !== 'number' || !Number.isFinite(raw[k])) ||
        raw.rpm <= 0 || raw.magazine < 1 || raw.recoil_power < 0) return null;
    for (const axis of ['top', 'left', 'right']) if (raw[`min_${axis}_recoil`] > raw[`max_${axis}_recoil`]) return null;
    const tuned = tuning(raw);
    if (tuned === null) return null;
    return Object.freeze({interval: 60000 / raw.rpm, magazine: Math.floor(raw.magazine), power: raw.recoil_power,
      top: [raw.min_top_recoil, raw.max_top_recoil], left: [raw.min_left_recoil, raw.max_left_recoil],
      right: [raw.min_right_recoil, raw.max_right_recoil],
      gains: [raw.compensation_proportional_gain, raw.compensation_integral_gain, raw.compensation_derivational_gain],
      tuning: tuned, shake: parseShake(raw)});
  }
  function generator(seed) {
    let state = seed >>> 0 || 1;
    return () => {
      state ^= state << 13; state ^= state >>> 17; state ^= state << 5;
      return (state >>> 0) / 4294967296;
    };
  }
  // The shake clip's view turn at `frame` (fractional, looping): [side, up] degrees.
  function shakeAt(frame) {
    const clip = globalThis.CAMERA_SHAKE;
    if (!clip) return [0, 0];
    const n = clip.period_frames, at = ((frame % n) + n) % n, i = Math.floor(at), f = at - i, j = (i + 1) % n;
    return [clip.yaw[i] + (clip.yaw[j] - clip.yaw[i]) * f, clip.pitch[i] + (clip.pitch[j] - clip.pitch[i]) * f];
  }
  // `firing`: `aim` (WeaponSpread.AIMS; the shake plays from the hip only,
  // the aimed scale off it), `stance` (WeaponSpread.STANCES; the crouch
  // scale in the two crouches), `spread` (WeaponSpread.condition, or null
  // for none) and `recoil`, the kit's recoil modifier sum (S18). `click`:
  // seconds between clicks for single shots (never faster than the weapon
  // fires), 0 to hold the trigger. The modes share every rule (the configs
  // have none per mode): only the shots' pace differs; a shot's kick still
  // takes its kick time (60/rpm unless the config says).
  function simulate(model, requestedShots, seed = 1, {aim = 'aimed', stance = 'idle', spread = null, recoil = 0} = {}, click = 0) {
    const hip = aim === 'hip', step = Math.max(0, 1 + recoil), tuned = model.tuning;
    const held = step * (hip ? 1 : tuned.aimedScale) * (stance.startsWith('crouch') ? tuned.crouchScale : 1);
    const intervalMs = Math.ceil(model.interval), kickMs = tuned.kickMs ?? intervalMs;
    const spacing = Math.max(model.interval, click * 1000);
    const shots = Math.min(model.magazine, Math.max(1, Math.floor(requestedShots)));
    const random = generator(seed), extra = generator((seed ^ 0x9e3779b9) >>> 0);
    const draw = range => range[0] + (range[1] - range[0]) * random();
    // N(0, sigma) by Box-Muller, from the second stream.
    const normal = sigma => Math.sqrt(-2 * Math.log(1 - extra())) * Math.cos(2 * Math.PI * extra()) * sigma;
    let state = {kind: 'rest'};
    // Axes: side, top, shake.
    const at = [0, 0, 0], speed = [0, 0, 0], error = [0, 0, 0], integral = [0, 0, 0];
    const frames = [], events = [];
    let fired = 0, shotSpread = 0, shakeFrame = 0;
    const spreadNow = () => spread ? spread.base + spread.k * (spread.stance + shotSpread) : 0;
    const lastShot = (shots - 1) * spacing;
    const end = Math.ceil(((shots - 1) * spacing + model.interval + 3000) / TICK) * TICK;
    for (let now = 0; now <= end; now += TICK) {
      if (now > 0) {
        const dt = TICK / 1000, from = now - TICK;
        // The kick until it has arrived; the recovery from the delay's end on.
        const arrived = state.kind === 'shot' ? state.time + kickMs : from;
        const back = state.kind === 'shot' ? Math.max(arrived, state.time + intervalMs + tuned.delayMs) : Infinity;
        const ramp = clamp(arrived - from, 0, TICK) / 1000, rest = clamp(now - Math.max(from, back), 0, TICK) / 1000;
        for (let axis = 0; axis < 3; axis++) {
          at[axis] += speed[axis] * ramp;
          if (ramp < dt) speed[axis] = 0;
          if (rest > 0) {
            const e = at[axis]; integral[axis] += e * rest;
            const derivative = (e - error[axis]) / rest; error[axis] = e;
            speed[axis] = -(model.gains[0] * e + model.gains[1] * integral[axis] + model.gains[2] * derivative);
            at[axis] += speed[axis] * rest;
          }
          at[axis] = axis === 2 ? clamp(at[axis], 0, 1) : clamp(at[axis], -1, 1);
        }
        if (spread) shotSpread = Math.max(0, shotSpread - spread.recovery * dt);
        // The clip runs while the weapon fires from the hip, and stops after.
        if (hip && model.shake && fired > 0 && now - TICK < lastShot + model.interval) shakeFrame += model.shake.timeScale * 30 * dt;
      }
      while (fired < shots && fired * spacing <= now + .001) {
        const time = fired * spacing;
        const top = draw(model.top) / TOP, right = draw(model.right), left = draw(model.left);
        const shake = model.shake ? model.shake.range[0] + (model.shake.range[1] - model.shake.range[0]) * extra() : 0;
        // Where the kick still on its way ends: the next one is on top of it.
        const before = state.kind === 'shot' ? Math.max(0, state.time + kickMs - now) / 1000 : 0;
        const to = at.map((value, axis) => value + speed[axis] * before);
        // Where in its run the shot is (0 its first), and a drawn kick's scale for it with `growth`.
        const streak = state.kind !== 'shot' || time - state.time >= tuned.firstAfterMs ? 0 : Math.min(255, state.streak + 1);
        const run = growth => {
          if (growth === null) return streak === 0 ? tuned.firstScale : 1;
          const grown = tuned.firstScale + streak * growth.perShot;
          const stopped = growth.limit === null ? grown : growth.perShot > 0 ? Math.min(grown, growth.limit) : Math.max(grown, growth.limit);
          return Math.max(0, stopped);
        };
        const grows = tuned.growth, scale = held * run(null);
        const side = (grows.left === null && grows.right === null ? (right - left) * run(null) : right * run(grows.right) - left * run(grows.left)) / SIDE;
        // What is left of a kick with its axis `soFar` along: 1 - (soFar / limit)^power, all of it with none.
        const kept = (soFar, limit) => limit === null ? 1 : 1 - Math.min(1, soFar / limit) ** model.power;
        const target = [clamp(to[0] + held * side * kept(Math.abs(to[0]), tuned.sideLimit), -1, 1),
          clamp(to[1] + held * run(grows.top) * top * kept(Math.max(to[1], 0), tuned.limit), -1, 1),
          clamp(to[2] + scale * shake * kept(to[2], tuned.shakeLimit), 0, 1)];
        const remaining = (time + kickMs - now) / 1000;
        for (let axis = 0; axis < 3; axis++) {
          if (remaining > 0) speed[axis] = (target[axis] - at[axis]) / remaining;
          else { at[axis] = target[axis]; speed[axis] = 0; }
          error[axis] = 0; integral[axis] = 0;
        }
        // The bullet leaves inside the spread of the moment, then the shot adds to it.
        const cone = spreadNow(), n = normal(.5), tilt = .5 * cone * (n - Math.trunc(n)), angle = 2 * Math.PI * extra();
        if (spread) shotSpread = Math.min(spread.max, shotSpread + spread.perShot);
        state = {kind: 'shot', time, streak}; fired++;
        // At the shot's own moment (60/rpm apart), not the tick that ran it.
        events.push({time: time / 1000, shot: fired, spread: cone, bullet: {side: tilt * Math.cos(angle), up: tilt * Math.sin(angle)}});
      }
      const [shakeSide, shakeUp] = hip ? shakeAt(shakeFrame).map(value => value * at[2]) : [0, 0];
      frames.push({time: now / 1000, vertical: at[1] * TOP, horizontal: at[0] * SIDE, shots: fired, z: at[2],
        spread: spreadNow(), shake: {side: shakeSide, up: shakeUp}});
    }
    // The clip's run (seconds, frames a second), for the shake at any moment.
    const shake = hip && model.shake ? {start: 0, stop: (lastShot + model.interval) / 1000, rate: model.shake.timeScale * 30} : null;
    return {frames, events, shots, shake, duration: end / 1000};
  }
  // What the new keys are for a weapon whose config has none (a custom gun's fields start there).
  const stock = raw => ({compensation_delay: STOCK.delayMs / 1000, recoil_limit: TOP, side_recoil_limit: SIDE,
    shake_recoil_limit: STOCK.shakeLimit, first_shot_recoil_scale: STOCK.firstScale,
    ...Object.fromEntries(GROWTH.map(key => [key, key.endsWith('_limit') ? '' : 0])),
    first_shot_reset_time: STOCK.firstAfterMs / 1000, aimed_recoil_scale: STOCK.aimedScale, crouch_recoil_scale: STOCK.crouchScale,
    kick_time: +(60 / raw.rpm).toFixed(3)});
  globalThis.WeaponRecoil = Object.freeze({parse, simulate, shakeAt, stock});
})();
