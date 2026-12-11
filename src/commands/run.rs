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

use crate::cli::BuildScriptArguments;
use crate::commands::build;
use crate::{config, variant};

pub fn execute(
    profile: config::BuildProfile,
    command_line_cc_args: Vec<String>,
    command_line_compiler_variant: Option<variant::CompilerVariant>,
    build_script_arguments: BuildScriptArguments,
    arguments: Vec<std::ffi::OsString>,
) -> Result<i32, String> {
    let output: build::BuildOutput = build::compile(
        profile,
        command_line_cc_args,
        command_line_compiler_variant,
        build_script_arguments,
    )?;

    if output.get_project_type() != config::ProjectType::Executable {
        return Err("'torio run' is only available for executable projects.".into());
    }

    let status: std::process::ExitStatus = std::process::Command::new(output.get_artifact())
        .args(arguments)
        .current_dir(output.get_project_root())
        .status()
        .map_err(|error| {
            format!(
                "Cannot execute '{}': {error}.",
                output.get_artifact().display()
            )
        })?;

    Ok(status.code().unwrap_or(1))
}
