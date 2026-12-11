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

use crate::{config, toolchain};

pub fn create(name: &str, project_type: config::ProjectType) -> Result<(), String> {
    let valid_name: bool = !name.is_empty()
        && name.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == '-'
        });

    if !valid_name || matches!(name, "." | "..") {
        return Err(format!(
            "Invalid project name '{name}'. Use ASCII letters, numbers, '-' or '_'."
        ));
    }

    let current_directory: std::path::PathBuf = std::env::current_dir()
        .map_err(|error| format!("Cannot determine the current directory: {error}."))?;

    let project_directory: std::path::PathBuf = current_directory.join(name);

    if project_directory.exists() {
        return Err(format!(
            "Path '{}' already exists.",
            project_directory.display()
        ));
    }

    let version: semver::Version = match toolchain::active_version()? {
        Some(version) => version,
        None => toolchain::install(None)?,
    };

    let sources_name: &str = match project_type {
        config::ProjectType::Executable => "src",
        config::ProjectType::Library => "lib",
    };

    let source_file_name: String = project_type.source_file_name(name);

    let source: &str = match project_type {
        config::ProjectType::Executable => {
            "import std::io;\n\nfn main() s32 @public {\n    io::print(\"Hello, World!\\n\");\n    return 0;\n}\n"
        }
        config::ProjectType::Library => "fn doSomething() s32 @public {\n    return 0;\n}\n",
    };

    let sources_directory: std::path::PathBuf = project_directory.join(sources_name);
    let tests_directory: std::path::PathBuf = project_directory.join("tests");
    let source_path: std::path::PathBuf = sources_directory.join(&source_file_name);
    let manifest_path: std::path::PathBuf = project_directory.join("torio.yml");
    let manifest: String = config::template(name, &version, project_type);
    let build_script_path: std::path::PathBuf = project_directory.join("build.thrust");
    let build_script: &str = "// Torio build script.\n// It runs with the JIT only when this file defines fn main.\n//\n// Print directives to configure the project build:\n//   torio:link-search=/path/to/libraries\n//   torio:link-lib=z\n//   torio:link-lib-path=/path/to/library\n//   torio:cc-arg=-Wl,--as-needed\n//\n// fn main() s32 @public {\n//     io::print(\"torio:link-lib=z\\n\");\n//     return 0;\n// }\n";

    std::fs::create_dir_all(&sources_directory).map_err(|error| {
        format!(
            "Cannot create project directory '{}': {error}.",
            sources_directory.display()
        )
    })?;

    std::fs::create_dir_all(&tests_directory).map_err(|error| {
        format!(
            "Cannot create test directory '{}': {error}.",
            tests_directory.display()
        )
    })?;

    if let Err(error) = std::fs::write(&source_path, source) {
        let _ = std::fs::remove_dir_all(&project_directory);

        return Err(format!(
            "Cannot write '{}': {error}.",
            source_path.display()
        ));
    }

    if let Err(error) = std::fs::write(&manifest_path, manifest) {
        let _ = std::fs::remove_dir_all(&project_directory);

        return Err(format!(
            "Cannot write '{}': {error}.",
            manifest_path.display()
        ));
    }

    if let Err(error) = std::fs::write(&build_script_path, build_script) {
        let _ = std::fs::remove_dir_all(&project_directory);

        return Err(format!(
            "Cannot write '{}': {error}.",
            build_script_path.display()
        ));
    }

    println!(
        "Created Thrust project '{}' with compiler toolchain v{version}.",
        project_directory.display()
    );

    Ok(())
}
