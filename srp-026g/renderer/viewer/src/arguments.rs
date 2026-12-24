// SPDX-License-Identifier: GPL-3.0-or-later
use std::path::PathBuf;
use std::str::FromStr;

use anyhow::{Context, Result, bail};
use frame::{Camera, Detail, Eye, Lens, Shot, Size, Stripes};
use scene::space::World;
use shaders::show::Show;
use shaders::surface::Radians;
use shaders::view::Seconds;

pub const USAGE: &str = "\
viewer <folder with resources.db> <level>/<variant> --at x,y,z --look x,y,z
  --at         where the eye is, in metres
  --look       which way it looks: a direction, not a place
  --show       kind, still, model, level, depth, albedo, normal, roughness, fresnel, specular, emission or
               translucency; several with commas between them make a file each. albedo unless said
  --fov        from the lower to the upper edge, in degrees; 65 unless said
  --size       1600x900 unless said
  --detail     normal, high or maximum, the game's Distance detail; maximum unless said
  --time       seconds, for what flickers
  --stripes    off: none over what lacks a part of its material
  --over       a folder of files in the place of the archives'
  --card       a part of the graphics card's name; the processor unless said
  --headless   the PNG to write, instead of opening a window
  --stages     the folder to write what each pixel holds into, instead of opening a window";

pub struct Arguments {
    pub game: PathBuf,
    pub project: String,
    pub over: Option<PathBuf>,
    pub card: Option<String>,
    pub to: Where,
    pub size: Size,
    /// The first picture. A window goes on from there.
    pub shot: Shot,
    /// One at least.
    pub shows: Vec<Show>,
}

pub enum Where {
    Files(PathBuf),
    Stages(PathBuf),
    Window,
}

impl Arguments {
    pub fn parse(mut given: impl Iterator<Item = String>) -> Result<Self> {
        let game = PathBuf::from(given.next().context(USAGE)?);
        let project = given.next().context(USAGE)?;
        let (mut at, mut look, mut fov, mut time) = (None, None, 65.0, 0.0);
        let mut size = [1600, 900];
        let (mut over, mut card, mut to) = (None, None, Where::Window);
        let (mut detail, mut stripes) = (Detail::Maximum, Stripes::Drawn);
        let mut shows = vec![Show::Albedo];
        while let Some(name) = given.next() {
            let value = given.next().with_context(|| format!("{name} what?"))?;
            let wrong = || format!("{name} {value}");
            match name.as_str() {
                "--at" => at = Some(numbers::<f32, 3>(&value, ',').with_context(wrong)?),
                "--look" => look = Some(numbers::<f64, 3>(&value, ',').with_context(wrong)?),
                "--fov" => fov = value.parse::<f64>().with_context(wrong)?,
                "--time" => time = value.parse::<f32>().with_context(wrong)?,
                "--size" => size = numbers(&value, 'x').with_context(wrong)?,
                "--over" => over = Some(value.into()),
                "--card" => card = Some(value),
                "--headless" => to = Where::Files(value.into()),
                "--stages" => to = Where::Stages(value.into()),
                "--detail" => {
                    detail = match value.as_str() {
                        "normal" => Detail::Normal,
                        "high" => Detail::High,
                        "maximum" => Detail::Maximum,
                        _ => bail!("{name} {value}\n{USAGE}"),
                    }
                }
                "--stripes" if value == "off" => stripes = Stripes::Off,
                "--show" => shows = value.split(',').map(show).collect::<Result<_>>()?,
                _ => bail!("{name} {value}\n{USAGE}"),
            }
        }
        let size = Size::new(size[0], size[1]).context("a picture without a pixel")?;
        let eye = Eye::looking(
            World(at.context("--at where?")?),
            look.context("--look which way?")?,
        );
        Ok(Self {
            game,
            project,
            over,
            card,
            to,
            size,
            shot: Shot {
                camera: Camera {
                    eye: eye.context("--look is no direction")?,
                    lens: Lens::new(size, Radians(fov.to_radians()))
                        .context("--fov is between 0 and 180 degrees")?,
                },
                time: Seconds(time),
                detail,
                show: shows[0],
                stripes,
            },
            shows,
        })
    }
}

fn numbers<N: FromStr<Err: std::error::Error + Send + Sync + 'static>, const COUNT: usize>(
    text: &str,
    between: char,
) -> Result<[N; COUNT]> {
    let numbers: Vec<N> = (text.split(between).map(str::parse)).collect::<Result<_, _>>()?;
    let count = numbers.len();
    (numbers.try_into().ok()).with_context(|| format!("{count} numbers and not {COUNT}"))
}

pub fn name(show: Show) -> String {
    format!("{show:?}").to_lowercase()
}

fn show(wanted: &str) -> Result<Show> {
    let mut all = Show::ALL.into_iter();
    (all.find(|show| name(*show) == wanted))
        .with_context(|| format!("there is nothing to show by the name {wanted}\n{USAGE}"))
}
