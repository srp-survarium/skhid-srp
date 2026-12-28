// SPDX-License-Identifier: GPL-3.0-or-later
//! Opens a game folder's archives.

use std::error::Error;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use resources_db::overlay::Overlay;
use resources_db::{Archive, server};

pub fn open(game: &Path) -> Result<Overlay<BufReader<File>>, Box<dyn Error>> {
    let (base, patches) = server::archives_in(game)?;
    let (mut archives, mut names) = (Vec::new(), Vec::new());
    for path in std::iter::once(base).chain(patches) {
        archives.push(Archive::new(BufReader::new(File::open(&path)?))?);
        names.push(path.display().to_string());
    }
    Ok(Overlay::new(archives, &names)?)
}
