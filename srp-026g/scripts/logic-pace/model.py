"""The logic thread's tick started just in time (patch 349 with its setting off and
SKHID_LOGIC_JUST_IN_TIME=on; docs/notes/low-latency.md, "Just in time"), against the stock wait: a
timing model.

The recurrence, read from engine_world::logic (0x1A390):
- the logic may start tick f+1 once it has ended tick f and the render has ended frame f-1 (the lead
  of one frame: wait while ticked > ended + 1, 0x1A404 / 0x1A593);
- its wait polls: each turn the loop's work, then Sleep(1) (0x1A55D), then the test again;
- the render starts frame f once it has ended f-1 and tick f's commands are in; the input is read at
  the tick's start (game::tick, 0x1ECB67) and is on screen when the render ends the frame;
- the predictor is pace.rs's Pacer, ported line for line: the tick held until the first test at or past
  E(f-1) + (the shortest of the last 16 render frames) - (the longest tick, fading by 1/256 a tick) -
  1 ms - (the longest turn, fading the same); a held tick that ends after the render ended the frame
  before it backs off (16 frames unheld, the fading longest kept); a tick, turn or frame of 100 ms or
  more forgets all.

Run: tools/dev python srp-026g/scripts/logic-pace/model.py [--quick] [--validate]
(the cases' table and the worst cases; --validate prints the live traces' percentiles against the
measured)."""
import bisect, math, random, statistics, sys

WINDOW = 16           # pace.rs WINDOW: samples before a measure counts
FADE = 256            # pace.rs FADE: the longest tick (turn) fades by 1/FADE at each new tick (turn)
TOLERANCE = 1.0       # ms, pace.rs Scale::tolerance (DXVK's latencyTolerance default)
STALL = 100.0         # ms, pace.rs Scale::stall


class Longest:
    """pace.rs Longest: the longest length, fading by 1/FADE at each new one; counts once WINDOW seen."""
    def __init__(self, longest=0.0):
        self.seen, self.longest = 0, longest
    def push(self, x):
        self.longest = max(x, self.longest - self.longest / FADE)
        self.seen = min(self.seen + 1, WINDOW)
    def value(self):
        return self.longest if self.seen == WINDOW else None


class Shortest:
    """pace.rs Shortest: the shortest of the last WINDOW lengths."""
    def __init__(self):
        self.items = []
    def push(self, x):
        self.items.append(x)
        if len(self.items) > WINDOW:
            self.items.pop(0)
    def value(self):
        return min(self.items) if len(self.items) == WINDOW else None


class Pacer:
    """pace.rs Pacer::step, line for line (ms instead of counter ticks). The phase: ('unseen',),
    ('ticking', frame, started, held), ('waiting', tested), ('holding', tested, release)."""
    def __init__(self, tolerance=TOLERANCE):
        self.tolerance = tolerance
        self.phase = ('unseen',)
        self.forget()
        self.done = {}
        self.shown = None

    def forget(self):
        self.ticks, self.turns, self.frames = Longest(), Longest(), Shortest()

    def back_off(self):
        self.ticks, self.turns, self.frames = Longest(self.ticks.longest), Longest(self.turns.longest), Shortest()

    def step(self, tick_ended, now, ticked, rendered, allows, jit, shown):
        tick = self.tick_ended(now, ticked, rendered) if tick_ended else self.turned(now)
        frame = self.take(shown)
        return self.decide(now, ticked, rendered, allows, jit), tick, frame

    def tick_ended(self, now, ticked, rendered):
        phase, self.phase = self.phase, ('waiting', now)
        if phase[0] != 'ticking' or phase[1] != ticked:
            return None
        _, frame, started, held = phase
        late = held and rendered >= frame - 1
        length = now - started
        self.done[frame] = (started, now)
        if length >= STALL:
            self.forget()
        else:
            if late:
                self.back_off()
            self.ticks.push(length)
        return (held, late)

    def turned(self, now):
        if self.phase[0] in ('waiting', 'holding'):
            length = now - self.phase[1]
            if length >= STALL:
                self.forget()
            else:
                self.turns.push(length)
        return None

    def take(self, shown):
        if shown is None:
            return None
        last, self.shown = self.shown, shown
        if last is None or shown[0] != last[0] + 1:
            return None
        period = shown[1] - last[1]
        done = self.done.get(shown[0])
        waited = max(0.0, done[1] - last[1]) if done else 0.0
        own = max(0.0, period - waited)
        if own >= STALL:
            self.forget()
        else:
            self.frames.push(own)
        return (period, waited, shown[1] - done[0] if done else None)

    def release_from(self, ticked):
        if self.shown is None or self.shown[0] != ticked - 1:
            return None
        frame, tick, turn = self.frames.value(), self.ticks.value(), self.turns.value()
        if frame is None or tick is None or turn is None:
            return None
        hold = frame - tick - self.tolerance - turn
        return self.shown[1] + hold if hold > 0 else None

    def decide(self, now, ticked, rendered, allows, jit):
        if not allows:
            self.phase = ('waiting', now)
            return 'stock'
        held = self.phase[2] if self.phase[0] == 'holding' else None
        release = None if not jit else (held if held is not None else self.release_from(ticked))
        render_waits = rendered >= ticked
        if release is not None and not render_waits and now < release:
            self.phase = ('holding', now, release)
            return 'hold'
        self.phase = ('ticking', ticked + 1, now, held is not None)
        return 'stock'


# ---- tick-time traces (ms a frame); each a function (rnd, fps) -> generator of tick times -------------

def steady(L):
    def make(rnd, fps):
        while True:
            yield L
    return make

def jittered(L, sigma=0.11):
    # the shape of performance-026g.md's displayed frame times (match 4424, rev78: median 21.92,
    # p95 26.26 = 1.20x, p99 29.52 = 1.35x): lognormal sigma 0.11
    def make(rnd, fps):
        mu = math.log(L) - sigma * sigma / 2
        while True:
            yield rnd.lognormvariate(mu, sigma)
    return make

# netcode_port_069.md section 4, the live trace (the owner's game, revision 33, 100 fps, 49,212 frames):
# re-simulated steps a frame, over 48,187 frames
RESIM_HISTOGRAM = [(0, 18959), (1, 10375), (2, 12613), (3, 3677), (4, 1532), (5, 647), (6, 231), (7, 98),
                   (8, 34), (9, 21)]

def resim_sampler(rnd):
    rolled = [(k, n) for k, n in RESIM_HISTOGRAM if k > 0]
    total = sum(n for _, n in rolled)
    def sample():
        x = rnd.random() * total
        for k, n in rolled:
            x -= n
            if x < 0:
                return k
        return rolled[-1][0]
    return sample

def live(step, partial, load, capture, other, rollbacks_per_s, spikes_per_s=0.0, spike=(20.0, 37.3), burst=1,
         sigma=0.3):
    """A frame: the logic's other work, the world load (the move's restore, one a frame), the partial
    step; a whole grid step and its capture every 50 ms of play; a rollback (rollbacks_per_s, at most
    one a frame) re-runs k grid steps, k from the live histogram; rare spikes (the trace's max 37.3 ms).
    burst > 1 puts the rollbacks in runs of that many frames (the same rate)."""
    def make(rnd, fps):
        k_of = resim_sampler(rnd)
        p = rollbacks_per_s / fps
        game_ms, grid_next, run = 0.0, 50.0, 0
        while True:
            t = other + load + partial
            game_ms += 1000.0 / fps
            if game_ms >= grid_next:
                grid_next += 50.0
                t += step + capture
            if run > 0:
                run -= 1
                t += k_of() * step
            elif rnd.random() < p / burst:
                run = burst - 1
                t += k_of() * step
            if spikes_per_s and rnd.random() < spikes_per_s / fps:
                t += rnd.uniform(*spike)
            yield t * rnd.lognormvariate(-sigma ** 2 / 2, sigma)
    return make

# netcode_port_069.md 4 (revision 33, live, 100 fps): a step ~0.65 ms, a capture ~0.25, a world load
# ~0.47 (median 0.452), a frame's partial step median 0.848; the logic thread 358 ms/s of which the
# simulation 245: 1.13 ms a frame of other work; 60.7 frames a second with a re-simulation. With a step
# of 0.7 and the lognormal jitter of sigma 0.3 its simulation at 100 fps is p50 2.09, p90 4.00, p99 6.65
# ms against the trace's measured 2.27, 3.87, 6.71 (--validate); its rare long ticks as the trace's
# max, 37.3 ms, at an assumed 0.02 a second
LIVE_R33 = live(step=0.7, partial=0.85, load=0.47, capture=0.25, other=1.13, rollbacks_per_s=60.7,
                spikes_per_s=0.02)
# confirmed-view-trial.md (16 places, measured at 60 fps): a partial step 1.6, a whole tick 3.0, a re-run
# tick 2.1, a load 0.79, a capture 0.25; a live match's 100 re-run ticks a second (the same histogram:
# 100 / 2.03 = 49 rollbacks a second); the other work as revision 33's
LIVE_16 = live(step=2.1, partial=1.6, load=0.79, capture=0.25 + 0.9, other=1.13, rollbacks_per_s=49.0,
               spikes_per_s=0.02)
LIVE_16_BURSTS = live(step=2.1, partial=1.6, load=0.79, capture=0.25 + 0.9, other=1.13, rollbacks_per_s=49.0,
                      spikes_per_s=0.02, burst=4)


# ---- the render's frame -------------------------------------------------------------------------------

class CpuBound:
    """The render thread's own work is the frame (the measured headless runs: it ran the whole window):
    lognormal around R (sigma 0.11, the displayed frame times' shape), drifting +-15 % over seconds
    (where the camera looks), and its own rare stalls (performance-026g.md: a ready erasure up to 5.4 ms).
    Its own random stream, so the stock and the new run see the same frames."""
    def __init__(self, R, sigma=0.11, seed=3, steady=False):
        self.R, self.sigma, self.drift, self.steady = R, sigma, 0.0, steady
        self.rnd = random.Random(seed)
    def end(self, rnd, begin, f):
        if self.steady:
            return begin + self.R
        rnd = self.rnd
        self.drift = 0.995 * self.drift + rnd.gauss(0, 0.015)
        r = self.R * math.exp(self.drift) * rnd.lognormvariate(-self.sigma ** 2 / 2, self.sigma)
        stall = rnd.random() < 0.002
        extra = rnd.uniform(1.0, 5.4)
        return begin + r + (extra if stall else 0.0)

class Limited:
    """Patch 255's limiter: the render's work, then Present at the schedule's due moment (frame_limit.rs step)."""
    def __init__(self, work, fps):
        self.cpu, self.period, self.due = CpuBound(work), 1000.0 / fps, None
    def end(self, rnd, begin, f):
        present = self.cpu.end(rnd, begin, f)
        if self.due is None:
            self.due = present + self.period
            return present
        if present < self.due:
            at, self.due = self.due, self.due + self.period
            return at
        if present - self.due < self.period:
            self.due += self.period
        else:
            self.due = present + self.period
        return present

class GpuBound:
    """r_gpu_sync: the render's work and Present, then the wait for the GPU's frame before
    (renderer::render 0x13DE1F); the GPU takes G (sigma 0.11) for each."""
    def __init__(self, work, G):
        self.cpu, self.gpu, self.gpu_end = CpuBound(work), CpuBound(G, seed=5), 0.0
    def end(self, rnd, begin, f):
        present = self.cpu.end(rnd, begin, f)
        before = self.gpu_end
        self.gpu_end = self.gpu.end(rnd, max(present, self.gpu_end), f)
        return max(present, before)


# ---- the wait's turn ---------------------------------------------------------------------------------

def windows_turn(rnd):
    # Sleep(1) at the game's 1 ms timer resolution (timeBeginPeriod(1) at 0xE57B1): 1 to 2 ms
    return 0.05 + rnd.uniform(1.0, 2.0)

def wine_turn(rnd):
    return 0.05 + rnd.uniform(1.0, 1.1)


# ---- the recurrence ----------------------------------------------------------------------------------

def run(trace, render, turn, jit, frames=60000, seed=1, fps_guess=150.0, **pacer_args):
    """engine_world::logic's loop with the lead of one frame (the tests after the tick and after each
    turn), the render drawing frame f once it has ended f-1 and tick f is in."""
    rnd = random.Random(seed)
    ticks = trace(random.Random(seed + 7), fps_guess)
    pacer = Pacer(**pacer_args)
    E, S, C, held = [0.0], [0.0], [0.0], [False]          # frame 0 ended at 0
    late = holds = 0
    t = 0.0
    for f in range(0, frames):
        # tests from the tick's end (frame f ticked; the render's ends up to E[f] known)
        tick_ended, hold = True, False
        while True:
            rendered = bisect.bisect_right(E, t) - 1
            shown = (rendered, E[rendered]) if rendered > 0 else None
            allows = f <= rendered + 1
            verdict, tick, _ = pacer.step(tick_ended, t, f, rendered, allows, jit, shown)
            if tick is not None and tick[1]:
                late += 1
            if allows and verdict == 'stock':
                break
            hold |= verdict == 'hold'
            tick_ended = False
            d = turn(rnd); t += d
        holds += hold
        S.append(t); held.append(hold)
        t += next(ticks)
        C.append(t)
        E.append(render.end(rnd, max(E[f], t), f + 1))
    k = slice(1000, frames - 1)
    periods = [b - a for a, b in zip(E[:-1], E[1:])][k]
    ages = [E[f] - S[f] for f in range(1, frames)][k]
    waits = [max(0.0, C[f] - E[f - 1]) for f in range(1, frames)][k]
    # an input at a random moment: read at the next tick's start, on screen at that frame's end
    num = den = 0.0
    for f in range(1001, frames - 1):
        gap = S[f] - S[f - 1]
        num += gap * (E[f] - S[f]) + gap * gap / 2
        den += gap
    p = sorted(periods)
    return dict(periods=periods, frame=statistics.fmean(periods), p99=p[int(0.99 * len(p))], worst=p[-1],
                wait=statistics.fmean(waits), age=statistics.fmean(ages), press=num / den,
                late=late / frames, holds=holds / frames)


def case_rows(name, trace, render_of, R_label, frames, fps, **pacer_args):
    rows = []
    for turn_name, turn in (("Windows", windows_turn), ("Wine", wine_turn)):
        st = run(trace, render_of(), turn, False, frames=frames, fps_guess=fps)
        jt = run(trace, render_of(), turn, True, frames=frames, fps_guess=fps, **pacer_args)
        excess = [b - a for a, b in zip(st['periods'], jt['periods'])]
        jt['longer'] = 10000 * sum(e > 1.0 for e in excess) / len(excess)
        jt['most'] = max(excess)
        rows.append((name, R_label, turn_name, st, jt))
    return rows


def show(rows):
    print(f"{'case':34s} {'render':18s} {'sleep':7s} | {'frame ms':>18s} | {'p99 frame':>11s} | {'worst frame':>11s}"
          f" | {'tick after E':>12s} | {'age on screen':>11s} | {'press->screen':>11s} | held  late | >1ms longer /10k, most")
    for name, R_label, turn_name, st, jt in rows:
        print(f"{name:34s} {R_label:18s} {turn_name:7s} | {st['frame']:5.2f} {jt['frame']:5.2f} {100 * (jt['frame'] / st['frame'] - 1):+5.2f}%"
              f" | {st['p99']:5.2f} {jt['p99']:5.2f} | {st['worst']:5.1f} {jt['worst']:5.1f} | {st['wait']:5.3f} {jt['wait']:5.3f}"
              f" | {st['age']:5.2f} {jt['age']:5.2f} | {st['press']:5.2f} {jt['press']:5.2f} | {100 * jt['holds']:3.0f}% {100 * jt['late']:4.2f}%"
              f" | {jt['longer']:5.1f} {jt['most']:5.2f}")


# ---- the worst cases -----------------------------------------------------------------------------------

def sequence(of_frame):
    def make(rnd, fps):
        f = 0
        while True:
            f += 1
            yield of_frame(f)
    return make

class Switching:
    """A steady render that changes its frame at frame `at` (a frame rate limit turned off)."""
    def __init__(self, before, after, at):
        self.before, self.after, self.at = before, after, at
    def end(self, rnd, begin, f):
        return begin + (self.before if f < self.at else self.after)

def long_turn_at(moment, length):
    state = {"t": 0.0, "done": False}
    def turn(rnd):
        d = windows_turn(rnd)
        state["t"] += d
        if not state["done"] and state["t"] >= moment:
            state["done"] = True
            return length
        return d
    return turn

def compare(trace, render_of, turn_of, frames=3000, fps=60.0):
    st = run(trace, render_of(), turn_of(), False, frames=frames, fps_guess=fps)
    jt = run(trace, render_of(), turn_of(), True, frames=frames, fps_guess=fps)
    excess = [b - a for a, b in zip(st['periods'], jt['periods'])]
    return st, jt, excess

def worst_cases():
    print("\nworst cases (render CPU-bound and steady: no slack in its frame; Windows' Sleep(1) turns)")
    print(f"{'case':66s} | {'frame ms':>13s} | {'worst':>11s} | frames >1 ms longer /10k, most | age")
    rows = []
    rows.append(("a 1 ms tick, then one of 14 ms; render 16 ms",
                 compare(sequence(lambda f: 14.0 if f == 1600 else 1.0), lambda: CpuBound(16.0, steady=True), lambda: windows_turn)))
    for period, spike in ((17, 3.0), (17, 9.0), (34, 9.0), (60, 9.0), (250, 9.0), (1000, 9.0)):
        rows.append((f"a 1 ms tick, every {period}th of {spike:.0f} ms (just past the window); render 16 ms",
                     compare(sequence(lambda f, p=period, x=spike: x if f % p == 0 else 1.0), lambda: CpuBound(16.0, steady=True),
                             lambda: windows_turn, frames=21000)))
    rows.append(("the render from 16.7 to 6 ms a frame at once (a frame limit off); tick 1 ms",
                 compare(steady(1.0), lambda: Switching(16.7, 6.0, 1600), lambda: windows_turn)))
    rows.append(("one turn of 8 ms in a hold (the thread not run); tick 1 ms, render 16 ms",
                 compare(steady(1.0), lambda: CpuBound(16.0, steady=True), lambda: long_turn_at(25000.0, 8.0))))
    for name, (st, jt, excess) in rows:
        longer = 10000 * sum(e > 1.0 for e in excess) / len(excess)
        print(f"{name:66s} | {st['frame']:5.2f} {jt['frame']:5.2f}   | {st['worst']:5.1f} {jt['worst']:5.1f} | "
              f"{longer:6.1f} {max(excess):6.2f}                 | {st['age']:5.2f} {jt['age']:5.2f}")


def validate():
    q = lambda xs, p: xs[int(p * len(xs))]
    sim = live(step=0.7, partial=0.85, load=0.47, capture=0.25, other=0.0, rollbacks_per_s=60.7,
               spikes_per_s=0.02)(random.Random(3), 100.0)
    xs = sorted(next(sim) for _ in range(200000))
    print(f"revision 33's simulation at 100 fps: p50 {q(xs, .5):.2f} p90 {q(xs, .9):.2f} p99 {q(xs, .99):.2f} ms "
          f"(measured 2.27, 3.87, 6.71)")
    for fps in (60, 120, 165):
        ticks = LIVE_16(random.Random(3), fps)
        xs = sorted(next(ticks) for _ in range(200000))
        mean = statistics.fmean(xs)
        print(f"16 places at {fps} fps: p50 {q(xs, .5):.2f} p90 {q(xs, .9):.2f} p99 {q(xs, .99):.2f}, "
              f"{fps * mean:.0f} ms a second (the trial note's estimate at 60: 458)")


if __name__ == "__main__":
    if "--validate" in sys.argv:
        validate()
        sys.exit()
    frames = 20000 if "--quick" in sys.argv else 60000
    rows = []
    for name, trace in (("steady", None), ("jittered (sigma 0.11)", None)):
        for R, L in ((5.4, 1.6), (6.06, 2.99), (8.3, 4.0)):
            tr = steady(L) if name == "steady" else jittered(L)
            rl = (lambda R=R: CpuBound(R, steady=True)) if name == "steady" else (lambda R=R: CpuBound(R))
            rows += case_rows(f"{name} L {L}", tr, rl, f"cpu R {R}", frames, 1000 / R)
    for name, trace in (("live rev33 (netcode_port_069 4)", LIVE_R33), ("live 16 places (trial note)", LIVE_16),
                        ("live 16, rollbacks in runs of 4", LIVE_16_BURSTS)):
        for label, rl, fps in (("cpu R 6.06", lambda: CpuBound(6.06), 165), ("cpu R 8.3", lambda: CpuBound(8.3), 120),
                               ("cpu R 16 (weak PC)", lambda: CpuBound(16.0), 62),
                               ("gpu 4 + G 12", lambda: GpuBound(4.0, 12.0), 83), ("limit 60, work 6", lambda: Limited(6.0, 60), 60),
                               ("limit 144, work 4", lambda: Limited(4.0, 144), 144)):
            rows += case_rows(name, trace, rl, label, frames, fps)
    show(rows)
    worst_cases()
