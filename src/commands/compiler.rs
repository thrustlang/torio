/*

    Copyright (C) 2026  Stevens Benavides

    This program is free software: you can redistribute it and/or modify
    it under the terms of the GNU General Public License as published by
    the Free Software Foundation, either version 3 of the License, or
    (at your option) any later version.

    This program is distributed in the hope that it will be useful,
    but WITHOUT ANY WARRANTY; without even the implied warranty of
    MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
    GNU General Public License for more details.

    You should have received a copy of the GNU General Public License
    along with this program.  If not, see <https://www.gnu.org/licenses/>.

*/

use crate::{config, toolchain, variant};

pub fn execute(
    arguments: Vec<std::ffi::OsString>,
    requested_variant: Option<variant::CompilerVariant>,
) -> Result<i32, String> {
    let mut candidate: std::path::PathBuf = std::env::current_dir()
        .map_err(|error| format!("Cannot determine the current directory: {error}."))?;

    let mut manifest: Option<config::Manifest> = None;

    loop {
        let manifest_path: std::path::PathBuf = candidate.join("torio.yml");

        if manifest_path.is_file() {
            manifest = Some(config::load_from(&candidate)?);

            break;
        }

        if !candidate.pop() {
            break;
        }
    }

    let version: semver::Version = match manifest.as_ref() {
        Some(manifest) => manifest.toolchain.version.clone(),
        None => toolchain::active_version()?.ok_or_else(|| {
            "No active toolchain was found. Run 'torio toolchain install'.".to_string()
        })?,
    };

    let manifest_variant: Option<variant::CompilerVariant> = manifest
        .as_ref()
        .and_then(|manifest| manifest.toolchain.get_compiler_variant());

    let compiler_variant: variant::CompilerVariant = requested_variant
        .or(manifest_variant)
        .unwrap_or(toolchain::compiler_variant()?);

    let compiler: std::path::PathBuf = toolchain::compiler_path(&version, compiler_variant)?;

    let status: std::process::ExitStatus = std::process::Command::new(&compiler)
        .args(arguments)
        .status()
        .map_err(|error| format!("Cannot execute '{}': {error}.", compiler.display()))?;

    Ok(status.code().unwrap_or(1))
}
