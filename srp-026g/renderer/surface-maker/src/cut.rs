//! Where a surface with holes is there, asked of its program: the textures are ours to give, so which of them open a hole,
//! where on the surface it reads them and between which painted weights it draws are found by what it answers.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, bail};
use programs::number::Number;
use programs::textures::{Load, Measure, Sample, Size, TextureFault, Textures};
use programs::{Constants, Lane};
use surface_data::{Cut, There};

use crate::program::{Place, Prog, beside_the_textures, run};

/// The opacities between which a pane is glass; under and over them it is drawn whole (our glass pack,
/// renderer-026g.md 9.3).
const GLASS: std::ops::Range<f32> = 0.025..0.975;

/// A channel of one of the program's textures.
pub type Channel = (String, usize);

/// What a program draws by.
pub enum Holes {
    None,
    /// The layers' textures and channels in the cut's order; the cut names them 0 and 1.
    Some {
        by: Vec<Channel>,
        cut: Cut,
    },
}

/// Textures of one value each, and where they were read.
struct Given {
    all: BTreeMap<String, [f32; 4]>,
    read_at: BTreeMap<String, [f32; 2]>,
    glass_run: f32,
}

impl Textures for Given {
    fn sample(&mut self, ask: &Sample) -> Result<[Number; 4], TextureFault> {
        let name = &ask.texture.name;
        let at = [ask.point[0].nominal(), ask.point[1].nominal()];
        self.read_at.entry(name.clone()).or_insert(at);
        Ok((self.all.get(name).copied())
            .unwrap_or([0.5; 4])
            .map(Number::exact))
    }

    fn load(&mut self, ask: &Load) -> Result<[Lane; 4], TextureFault> {
        beside_the_textures(ask, self.glass_run)
    }

    fn size(&mut self, ask: &Measure) -> Result<Size, TextureFault> {
        Err(TextureFault::NoTexture(ask.texture.name.clone()))
    }
}

/// How much of the light the surface stops where the program's fourth colour says so.
pub fn stops(prog: &Prog, drawn: bool, opacity: f32) -> f32 {
    match (drawn, prog.is_pane()) {
        (false, _) => 0.0,
        (true, true) if GLASS.contains(&opacity) => opacity,
        (true, _) => 1.0,
    }
}

struct Asker<'a> {
    prog: &'a Prog,
    constants: &'a Constants<'a>,
    weights: Weights,
}

impl Asker<'_> {
    /// What the program stops with these textures at a painted weight. A mesh with no colours has its coordinate's u for it.
    fn ask(&self, all: &BTreeMap<String, [f32; 4]>, [u, v]: [f32; 2], weight: f32) -> Result<f32> {
        let u = match self.weights {
            Weights::Painted => u,
            Weights::UpTo(_) => weight,
        };
        Ok(self.look(all, [u, v], weight)?.0)
    }

    /// The same with the coordinate as it is, and where the program read the textures.
    fn look(
        &self,
        all: &BTreeMap<String, [f32; 4]>,
        uv: [f32; 2],
        weight: f32,
    ) -> Result<(f32, BTreeMap<String, [f32; 2]>)> {
        let mut given = Given {
            all: all.clone(),
            read_at: BTreeMap::new(),
            glass_run: 0.0,
        };
        let place = Place::flat(uv, weight);
        let mut one = run(self.prog, self.constants, &place, &mut given)?;
        if !one.drawn && self.prog.is_pane() {
            given.glass_run = 1.0;
            one = run(self.prog, self.constants, &place, &mut given)?;
        }
        Ok((stops(self.prog, one.drawn, one.colour[3]), given.read_at))
    }
}

/// Numbers that look drawn, the same each time.
struct Random(u64);

impl Random {
    fn next(&mut self) -> f32 {
        self.0 = (self.0)
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// How many mixes of textures and weights a program is asked with in search of what its holes hang on, and as many again to
/// hold the found cut to it.
const TRIALS: usize = 48;

/// The holes of a program with its numbers.
pub fn holes(
    prog: &Prog,
    constants: &Constants<'_>,
    weights: Weights,
    threads: usize,
) -> Result<Holes> {
    let asker = Asker {
        prog,
        constants,
        weights,
    };
    let mut random = Random(5);
    let names: Vec<String> = prog.textures().map(str::to_owned).collect();
    let mix = |random: &mut Random| -> BTreeMap<String, [f32; 4]> {
        let of = |name: &String| (name.clone(), [0; 4].map(|_| random.next()));
        names.iter().map(of).collect()
    };
    // Which channels, and whether the weight, change what it stops.
    let (mut by, mut by_weight, mut always, mut never) = (BTreeSet::new(), false, true, true);
    for _ in 0..TRIALS {
        let (mut all, weight) = (mix(&mut random), weights.one(random.next()));
        let uv = [random.next(), random.next()];
        let here = asker.ask(&all, uv, weight)?;
        always &= here == 1.0;
        never &= here == 0.0;
        for end in weights.ends() {
            by_weight |= asker.ask(&all, uv, end)? != here;
        }
        for name in &names {
            for channel in 0..4 {
                let was = all[name];
                for end in [0.0, 1.0] {
                    all.get_mut(name).expect("one of its own")[channel] = end;
                    if asker.ask(&all, uv, weight)? != here {
                        by.insert((name.clone(), channel));
                    }
                }
                all.insert(name.clone(), was);
            }
        }
    }
    if by.is_empty() && !by_weight {
        return match (always, never) {
            (true, _) => Ok(Holes::None),
            (_, true) => bail!("{}: it draws nothing at all", prog.key),
            _ => bail!("{}: its holes hang on where they are", prog.key),
        };
    }
    let by: Vec<Channel> = by.into_iter().collect();
    if by.len() > surface_data::LAYERS {
        bail!("{}: its holes hang on {by:?}, too many textures", prog.key);
    }
    let layers = (by.iter().enumerate())
        .map(|(at, (name, _))| {
            let along = lies(&asker, name)?;
            Ok(surface_data::Layer {
                picture: at as u32,
                along,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let held = |values: &[usize]| -> BTreeMap<String, [f32; 4]> {
        let mut all: BTreeMap<String, [f32; 4]> =
            names.iter().map(|name| (name.clone(), [0.5; 4])).collect();
        for ((name, channel), &value) in by.iter().zip(values) {
            all.get_mut(name).expect("one of its own")[*channel] = value as f32 / 255.0;
        }
        all
    };
    let ask = |values: &[usize], weight: f32| -> Result<f32> {
        asker.ask(&held(values), [0.3, 0.7], weight)
    };
    let rows = if by.len() == 2 { 256 } else { 1 };
    let row = |first: usize| -> Result<Vec<There>> {
        let count = if by.is_empty() { 1 } else { 256 };
        let mut near = Vec::new();
        (0..count)
            .map(|second| {
                let values = [first, second];
                let values = &values[2 - by.len()..];
                if by_weight {
                    between(&prog.key, &|weight| ask(values, weight), weights, &mut near)
                } else {
                    Ok(match ask(values, 0.5)? {
                        0.0 => There::NOWHERE,
                        stops => There::always(stops),
                    })
                }
            })
            .collect()
    };
    let there = parallel(threads, rows, row)
        .into_iter()
        .collect::<Result<Vec<_>>>()?
        .concat();
    let cut = Cut { layers, there };
    // The cut against the program, at mixes that found nothing out before.
    for trial in 0..8 * TRIALS {
        let values: Vec<usize> = by
            .iter()
            .map(|_| (random.next() * 256.0) as usize)
            .collect();
        let weight = weights.one(random.next());
        let mut all = mix(&mut random);
        for ((name, channel), &value) in by.iter().zip(&values) {
            all.get_mut(name).expect("one of its own")[*channel] = value as f32 / 255.0;
        }
        let says = asker.ask(&all, [random.next(), random.next()], weight)?;
        let entry = values.iter().fold(0, |entry, value| entry * 256 + value);
        let there = &cut.there[entry];
        let edge = [there.from, there.to].map(|edge| (weight - edge).abs() < 2.0 * STEP);
        let found = there.at(weight);
        if (found - says).abs() > 0.002 && !edge.contains(&true) {
            bail!(
                "{}: at {values:?} of {by:?} and the weight {weight} it stops {says}, and the cut made of it {found} \
                 (trial {trial})",
                prog.key
            );
        }
    }
    Ok(Holes::Some { by, cut })
}

/// How a texture lies on the surface's coordinate: read where the program reads it at three corners, and held to a fourth.
fn lies(asker: &Asker<'_>, name: &str) -> Result<[[f32; 3]; 2]> {
    let at = |uv: [f32; 2]| -> Result<[f32; 2]> {
        let (_, read_at) = asker.look(&BTreeMap::new(), uv, 1.0)?;
        match read_at.get(name) {
            Some(at) => Ok(*at),
            None => bail!(
                "{}: it reads {name} at some textures and not at others",
                asker.prog.key
            ),
        }
    };
    let [o, x, y] = [at([0.0, 0.0])?, at([1.0, 0.0])?, at([0.0, 1.0])?];
    let along = [0, 1].map(|k| [x[k] - o[k], y[k] - o[k], o[k]]);
    for uv in [[0.37, 0.81], [2.6, -1.3]] {
        let (says, layer) = (at(uv)?, along.map(|[a, b, c]| a * uv[0] + b * uv[1] + c));
        if (0..2).any(|k| (says[k] - layer[k]).abs() > 1e-3 * (1.0 + layer[k].abs())) {
            bail!(
                "{}: {name} does not lie evenly on the surface: at {uv:?} it is read at {says:?}, not {layer:?}",
                asker.prog.key
            );
        }
    }
    Ok(along)
}

/// How finely a painted weight is told: a vertex has a byte of it, and between two it runs evenly.
const STEP: f32 = 1.0 / 4096.0;

/// The weights a mesh's surface has: a byte's where its vertices have colours, else its coordinate's, on both sides of 0.
#[derive(Clone, Copy)]
pub enum Weights {
    Painted,
    UpTo(f32),
}

impl Weights {
    /// Places among them, from the lowest on, close enough that nothing begins and ends again between two.
    fn places(self) -> Vec<f32> {
        let eighths = (0..=8).map(|k| k as f32 / 8.0);
        match self {
            Self::Painted => eighths.collect(),
            Self::UpTo(most) => {
                let mut up: Vec<f32> = eighths.collect();
                while up[up.len() - 1] < most {
                    up.push(up[up.len() - 1] * 1.5);
                }
                let down = up.iter().rev().map(|weight| -weight);
                down.chain(up.iter().copied().skip(1)).collect()
            }
        }
    }
}

impl Weights {
    fn ends(self) -> [f32; 2] {
        match self {
            Self::Painted => [0.0, 1.0],
            Self::UpTo(most) => [-most, most],
        }
    }

    /// The one a share of the way from the lowest to the highest.
    fn one(self, share: f32) -> f32 {
        let [low, high] = self.ends();
        low + (high - low) * share
    }
}

/// At which weights a surface is there.
fn between(
    key: &str,
    stops: &dyn Fn(f32) -> Result<f32>,
    weights: Weights,
    near: &mut Vec<f32>,
) -> Result<There> {
    let places = weights.places();
    let at = (places.iter().map(|&weight| stops(weight))).collect::<Result<Vec<f32>>>()?;
    // Between two places, one where it is there and one where it is not: the last weight at which it is.
    let edge = |k: usize| -> Result<f32> {
        let (mut inside, mut outside) = (places[k], places[k + 1]);
        if at[k] == 0.0 {
            std::mem::swap(&mut inside, &mut outside);
        }
        // Another's edge is likely close to this one's.
        let guess = near
            .iter()
            .copied()
            .find(|guess| (guess - inside) * (guess - outside) < 0.0);
        if let Some(guess) = guess {
            let towards = STEP * 4.0 * (outside - inside).signum();
            for guess in [guess + towards, guess - towards] {
                if (guess - inside) * (guess - outside) < 0.0 {
                    if stops(guess)? > 0.0 {
                        inside = guess;
                    } else {
                        outside = guess;
                    }
                }
            }
        }
        while (inside - outside).abs() > STEP {
            let middle = 0.5 * (inside + outside);
            if stops(middle)? > 0.0 {
                inside = middle;
            } else {
                outside = middle;
            }
        }
        Ok(inside)
    };
    let changes: Vec<usize> = (0..places.len() - 1)
        .filter(|&k| (at[k] > 0.0) != (at[k + 1] > 0.0))
        .collect();
    let edges = changes
        .iter()
        .map(|&k| edge(k))
        .collect::<Result<Vec<f32>>>()?;
    let most = at.iter().copied().fold(0.0, f32::max);
    if at.iter().any(|&one| one > 0.0 && most - one > 0.002) {
        bail!("{key}: a pane whose opacity hangs on a painted weight");
    }
    let begins = at[0] > 0.0;
    let [from, to] = match (edges[..].as_ref(), begins) {
        ([], false) => return Ok(There::NOWHERE),
        ([], true) => return Ok(There::always(most)),
        ([one], true) => [f32::NEG_INFINITY, *one],
        ([one], false) => [*one, f32::NEG_INFINITY],
        ([first, last], false) => [*first, *last],
        ([first, last], true) => [*last, *first],
        _ => bail!("{key}: a surface that comes and goes with a painted weight more than twice"),
    };
    // Half of all the weights there are: the rest of that side is with it.
    let [from, to] = match ([from, to], begins) {
        ([from, f32::NEG_INFINITY], false) => [from, f32::INFINITY],
        both => both.0,
    };
    *near = edges;
    Ok(There {
        from,
        to,
        stops: most,
    })
}

/// So many threads at work at a time, however many wait.
pub struct Crew {
    free: std::sync::Mutex<usize>,
    freed: std::sync::Condvar,
}

/// One of a crew's places, until it is dropped.
pub struct Turn<'a>(&'a Crew);

impl Crew {
    pub fn new(threads: usize) -> Self {
        Self {
            free: std::sync::Mutex::new(threads),
            freed: std::sync::Condvar::new(),
        }
    }

    pub fn turn(&self) -> Turn<'_> {
        let free = self.free.lock().expect("no thread panics with it");
        let mut free = (self.freed.wait_while(free, |free| *free == 0)).expect("nor here");
        *free -= 1;
        Turn(self)
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *self.0.free.lock().expect("no thread panics with it") += 1;
        self.0.freed.notify_one();
    }
}

/// `of` of each number under `count`, on some threads, in order.
pub fn parallel<T: Send>(threads: usize, count: usize, of: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::with_capacity(count));
    std::thread::scope(|scope| {
        for _ in 0..threads.min(count) {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if at >= count {
                        return;
                    }
                    let one = of(at);
                    done.lock()
                        .expect("no thread panics with it")
                        .push((at, one));
                }
            });
        }
    });
    let mut done = done.into_inner().expect("no thread panicked");
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, one)| one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a surface is found to be that is there at the weights `is` says.
    fn found(weights: Weights, is: impl Fn(f32) -> bool) -> Result<There> {
        let stops = |weight: f32| Ok(if is(weight) { 1.0 } else { 0.0 });
        between("a sheet", &stops, weights, &mut Vec::new())
    }

    fn close(there: There, [from, to]: [f32; 2]) {
        let near = |a: f32, b: f32| a == b || (a - b).abs() <= STEP;
        assert!(
            near(there.from, from) && near(there.to, to),
            "{there:?}, not {from} to {to}"
        );
    }

    #[test]
    fn a_surface_is_found_where_its_program_draws_it() {
        const ALL: f32 = f32::INFINITY;
        let painted = Weights::Painted;
        assert_eq!(found(painted, |_| false).unwrap(), There::NOWHERE);
        assert_eq!(found(painted, |_| true).unwrap(), There::always(1.0));
        close(
            found(painted, |weight| weight >= 0.31).unwrap(),
            [0.31, ALL],
        );
        close(
            found(painted, |weight| weight <= 0.77).unwrap(),
            [-ALL, 0.77],
        );
        let middle = |weight: f32| (0.2..=0.9).contains(&weight);
        close(found(painted, middle).unwrap(), [0.2, 0.9]);
        // By a mesh's coordinate, on both sides of 0: there but about 0, and there about 0 alone.
        let coordinate = Weights::UpTo(6.0);
        let beyond = found(coordinate, |weight| weight.abs() >= 0.4).unwrap();
        close(beyond, [0.4, -0.4]);
        assert_eq!(
            [-6.0, 0.0, 6.0].map(|weight| beyond.at(weight)),
            [1.0, 0.0, 1.0]
        );
        close(
            found(coordinate, |weight| weight.abs() <= 0.4).unwrap(),
            [-0.4, 0.4],
        );
    }

    #[test]
    fn an_edge_like_the_one_before_it_is_found_as_well() {
        let mut near = Vec::new();
        for at in [0.4, 0.401, 0.39, 0.7, 0.05] {
            let stops = |weight: f32| Ok(if weight >= at { 1.0 } else { 0.0 });
            let there = between("a sheet", &stops, Weights::Painted, &mut near).unwrap();
            close(there, [at, f32::INFINITY]);
        }
    }

    #[test]
    fn what_no_cut_can_say_is_refused() {
        let twice = |weight: f32| (0.1..=0.3).contains(&weight) || weight >= 0.6;
        assert!(found(Weights::Painted, twice).is_err());
        let pane = |weight: f32| Ok(weight);
        assert!(between("a pane", &pane, Weights::Painted, &mut Vec::new()).is_err());
    }

    #[test]
    fn many_threads_give_the_same_order() {
        assert_eq!(
            parallel(4, 100, |at| at * at),
            (0..100).map(|at| at * at).collect::<Vec<_>>()
        );
        assert!(parallel(4, 0, |at| at).is_empty());
        // Eight at it, and no more than two at work.
        let (crew, most) = (Crew::new(2), std::sync::Mutex::new((0, 0)));
        parallel(8, 64, |_| {
            let _turn = crew.turn();
            {
                let mut most = most.lock().unwrap();
                *most = (most.0 + 1, most.1.max(most.0 + 1));
            }
            std::thread::yield_now();
            most.lock().unwrap().0 -= 1;
        });
        let (left, most) = *most.lock().unwrap();
        assert!(left == 0 && (1..=2).contains(&most), "{most}");
    }
}
