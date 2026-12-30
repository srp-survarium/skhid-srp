// SPDX-License-Identifier: GPL-3.0-or-later
//! WGSL on the processor, by Mesa's driver lavapipe.

use anyhow::{Context, Result, ensure};

/// Vulkan's loader reads these, each a list of files, and opens every driver they name. Without them it opens all there
/// are.
const ONLY: &str = "VK_DRIVER_FILES";
const ALSO: [&str; 2] = ["VK_ICD_FILENAMES", "VK_ADD_DRIVER_FILES"];

/// Fails unless lavapipe is the only driver that Vulkan is told of, so that no graphics card is opened, not even to ask
/// for its name.
pub fn is_the_only_card() -> Result<()> {
    let drivers = std::env::var_os(ONLY)
        .with_context(|| format!("{ONLY} has to name lavapipe's file, lvp_icd.*.json"))?;
    for driver in std::env::split_paths(&drivers) {
        let name = driver.file_name().and_then(|name| name.to_str());
        ensure!(
            name.is_some_and(|name| name.starts_with("lvp_icd.")) && driver.is_file(),
            "{ONLY} names {}, which is not lavapipe's",
            driver.display()
        );
    }
    for also in ALSO {
        ensure!(
            std::env::var_os(also).is_none(),
            "{also} names other drivers"
        );
    }
    Ok(())
}
