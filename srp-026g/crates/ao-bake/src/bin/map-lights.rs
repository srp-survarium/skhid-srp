//! Prints the lights of a game folder's projects (`lights.rs`): how many of each kind, with `--each` every one, and with
//! `--at` the light of a point with nothing around it.

use std::collections::BTreeMap;
use std::error::Error;
use std::path::PathBuf;

use ao_bake::lights::{Effect, Glow, Kind, LeftOut, Light, Lights, PointShadows, Source, Surface};
use ao_bake::math::Vec3;
use ao_bake::probes::Volume;
use ao_bake::scene::Resources;
use clap::Parser;

#[derive(Parser)]
struct Arguments {
    /// The game folder: `resources.db` and its patches.
    #[arg(long)]
    game: PathBuf,
    /// `<level>/<weather>_<mode>`; none: every project.
    #[arg(long)]
    project: Vec<String>,
    /// Prints each source.
    #[arg(long)]
    each: bool,
    /// The light at a point with a normal (made unit), of a surface that mirrors 4 %: x,y,z,nx,ny,nz; more of them after.
    #[arg(long, value_delimiter = ',', allow_hyphen_values = true)]
    at: Vec<f32>,
}

fn surfaces(at: &[f32]) -> Result<Vec<Surface>, String> {
    let (places, []) = at.as_chunks::<6>() else {
        return Err("--at takes x,y,z,nx,ny,nz".to_owned());
    };
    let surfaces = places.iter().map(|&[x, y, z, a, b, c]| {
        let normal = Vec3::new(a, b, c);
        Surface {
            point: Vec3::new(x, y, z),
            normal: normal * (1.0 / normal.dot(normal).sqrt()),
            f0: 0.04,
        }
    });
    Ok(surfaces.collect())
}

fn what(source: &Source) -> (&'static str, bool, Option<Glow>) {
    match &source.kind {
        Kind::Point(lamp) => ("point", lamp.shadows != PointShadows::None, Some(lamp.glow)),
        Kind::Spot(lamp) => ("spot", lamp.shadows.is_some(), Some(lamp.glow)),
        Kind::Sun(sun) => ("sun", sun.shadows, None),
        Kind::Ambient(ambient) => match ambient.effect {
            Effect::Adds(_) => ("ambient, adds", false, None),
            Effect::Tints(_) => ("ambient, tints", false, None),
        },
        Kind::HeightAmbient(_) => ("height ambient", false, None),
        Kind::Skylight(_) => ("skylight", false, None),
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments = Arguments::parse();
    let at = surfaces(&arguments.at)?;
    let mut resources = Resources::of_game(&arguments.game)?;
    let projects = if arguments.project.is_empty() {
        resources.projects()
    } else {
        arguments.project
    };
    let mut failed = 0;
    for project in projects {
        let lights = match Lights::load(&mut resources, &project) {
            Ok(lights) => lights,
            Err(error) => {
                println!("{project}: {error}");
                failed += 1;
                continue;
            }
        };
        let mut counts: BTreeMap<&str, [usize; 4]> = BTreeMap::new();
        for source in &lights.sources {
            let (kind, shadows, glow) = what(source);
            let count = counts.entry(kind).or_default();
            count[0] += 1;
            count[1] += usize::from(shadows);
            count[2] += usize::from(matches!(glow, Some(Glow::Animated { .. })));
            count[3] += usize::from(source.fixture.is_some());
            if arguments.each {
                println!("  {source:?}");
            }
        }
        println!("{project}: {:?}", lights.sum);
        for (kind, [all, shadows, animated, breakable]) in counts {
            println!(
                "  {kind}: {all}, {shadows} with shadows, {animated} animated, {breakable} breakable"
            );
        }
        let of = |counted: fn(&Volume) -> bool| {
            let probes = lights.probes.iter();
            probes.filter(|probe| counted(&probe.volume)).count()
        };
        println!(
            "  probes: {} boxes ({} by the normal), {} balls, {} breakable",
            of(|volume| matches!(volume, Volume::Box { .. })),
            of(|volume| matches!(volume, Volume::Box { smart: true, .. })),
            of(|volume| matches!(volume, Volume::Sphere { .. })),
            lights
                .probes
                .iter()
                .filter(|probe| probe.fixture.is_some())
                .count(),
        );
        for surface in &at {
            let ambient = lights.ambient(surface);
            println!(
                "  ambient {:?}, {} left, on {:?}",
                ambient.light, ambient.rest, ambient.under
            );
            for (index, share) in ambient.probes {
                let probe = &lights.probes[index];
                println!("    {share} of {}: {:?}", probe.name, probe.light(surface));
            }
            for source in &lights.sources {
                if let (Kind::Point(_) | Kind::Spot(_) | Kind::Sun(_), Light::Adds(light)) =
                    (&source.kind, source.at(surface))
                    && light != [0.0; 3]
                {
                    println!("    {} adds {light:?}", source.name);
                }
            }
        }
        for left in [
            LeftOut::Disabled,
            LeftOut::Parallel,
            LeftOut::ParticleLight,
            LeftOut::OnlyReflects,
            LeftOut::Empty,
            LeftOut::StandIn,
        ] {
            let count = lights
                .left_out
                .iter()
                .filter(|(_, why)| *why == left)
                .count();
            if count > 0 {
                println!("  left out, {left:?}: {count}");
            }
        }
    }
    if failed > 0 {
        return Err(format!("{failed} projects could not be read").into());
    }
    Ok(())
}
