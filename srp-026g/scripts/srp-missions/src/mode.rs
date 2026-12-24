//! The config of a map's mode, as the game reads it.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use binary_config_parser::{ConfigError, ConfigValue};
use mission::Seconds;

use crate::folder::Unusable;

/// Why a config does not say how long a match is.
#[derive(Debug)]
pub enum NoMode {
    Unusable(Unusable),
    NoTime { config: PathBuf, why: ConfigError },
}

/// After this time a match with the `config` ends.
pub fn match_time(config: &Path) -> Result<Seconds, NoMode> {
    let bytes = fs::read(config).map_err(Unusable::new(config))?;
    let time = ConfigValue::parse(&bytes).and_then(|config| {
        let parameters = config.req("mode")?.req("parameters")?;
        parameters.i32_at("match_time")
    });
    match time {
        Ok(seconds) => Ok(Seconds(seconds.into())),
        Err(why) => Err(NoMode::NoTime {
            config: config.to_owned(),
            why,
        }),
    }
}

impl From<Unusable> for NoMode {
    fn from(unusable: Unusable) -> NoMode {
        NoMode::Unusable(unusable)
    }
}

impl fmt::Display for NoMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoMode::Unusable(unusable) => unusable.fmt(f),
            NoMode::NoTime { config, why } => write!(
                f,
                "{}: it does not say how long a match is: {why}",
                config.display()
            ),
        }
    }
}
