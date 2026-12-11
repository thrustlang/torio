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

use std::collections::HashSet;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use crate::cli::BuildScriptArguments;
use crate::config;
use crate::library_search;

#[derive(Debug)]
pub struct BuildScriptOutput {
    linker_arguments: Vec<String>,
    libraries: Vec<PathBuf>,
    search_paths: Vec<PathBuf>,
}

impl BuildScriptOutput {
    #[inline]
    pub fn new(
        linker_arguments: Vec<String>,
        libraries: Vec<PathBuf>,
        search_paths: Vec<PathBuf>,
    ) -> Self {
        Self {
            linker_arguments,
            libraries,
            search_paths,
        }
    }
}

impl BuildScriptOutput {
    #[inline]
    pub fn get_linker_arguments(&self) -> &[String] {
        &self.linker_arguments
    }

    #[inline]
    pub fn get_libraries(&self) -> &[PathBuf] {
        &self.libraries
    }

    #[inline]
    pub fn get_search_paths(&self) -> &[PathBuf] {
        &self.search_paths
    }
}

impl BuildScriptOutput {
    #[inline]
    pub fn get_linker_arguments_mut(&mut self) -> &mut Vec<String> {
        &mut self.linker_arguments
    }

    #[inline]
    pub fn get_libraries_mut(&mut self) -> &mut Vec<PathBuf> {
        &mut self.libraries
    }

    #[inline]
    pub fn get_search_paths_mut(&mut self) -> &mut Vec<PathBuf> {
        &mut self.search_paths
    }
}

impl BuildScriptOutput {
    #[inline]
    pub fn set_linker_arguments(&mut self, value: Vec<String>) {
        self.linker_arguments = value;
    }

    #[inline]
    pub fn set_libraries(&mut self, value: Vec<PathBuf>) {
        self.libraries = value;
    }

    #[inline]
    pub fn set_search_paths(&mut self, value: Vec<PathBuf>) {
        self.search_paths = value;
    }
}

pub fn execute(
    project_root: &Path,
    manifest: &config::Manifest,
    profile: config::BuildProfile,
    compiler: &Path,
    arguments: &BuildScriptArguments,
) -> Result<BuildScriptOutput, String> {
    let build_configuration: &config::BuildConfiguration = manifest.get_build();

    if arguments.is_no_build_script() || !build_configuration.is_enabled() {
        return Ok(BuildScriptOutput::new(Vec::new(), Vec::new(), Vec::new()));
    }

    let script: PathBuf = arguments
        .get_script()
        .clone()
        .or_else(|| build_configuration.get_script().clone())
        .unwrap_or_else(|| PathBuf::from("build.thrust"));

    let script_path: PathBuf = project_root.join(&script);

    if !script_path.is_file() {
        if script.as_path() != Path::new("build.thrust") {
            return Err(format!(
                "The build script '{}' does not exist.",
                script_path.display()
            ));
        }

        return Ok(BuildScriptOutput::new(Vec::new(), Vec::new(), Vec::new()));
    }

    let profile_name: &str = match profile {
        config::BuildProfile::Dev => "dev",
        config::BuildProfile::Release => "release",
    };

    let build_directory: PathBuf = project_root
        .join("dist")
        .join(profile_name)
        .join("build-script");

    std::fs::create_dir_all(&build_directory)
        .map_err(|error| format!("Cannot create '{}': {error}.", build_directory.display()))?;

    let mut search_paths: Vec<PathBuf> = Vec::new();
    let mut seen_paths: HashSet<PathBuf> = HashSet::new();

    for path in arguments.get_link_search().iter() {
        if seen_paths.insert(path.clone()) {
            search_paths.push(path.clone());
        }
    }

    for path in build_configuration.get_search_paths().iter() {
        if seen_paths.insert(path.clone()) {
            search_paths.push(path.clone());
        }
    }

    let mut script_arguments: Vec<String> = build_configuration.get_arguments().to_vec();
    script_arguments.extend(arguments.get_build_script_arg().iter().cloned());

    let mut jit_libraries: Vec<PathBuf> = Vec::new();
    let mut seen_libraries: HashSet<PathBuf> = HashSet::new();

    for library in library_search::platform::find_system_libraries(&search_paths) {
        if seen_libraries.insert(library.clone()) {
            jit_libraries.push(library);
        }
    }

    for library in arguments.get_link_lib_path().iter() {
        let path: PathBuf = if library.is_absolute() {
            library.clone()
        } else {
            project_root.join(library)
        };

        if !path.is_file() {
            return Err(format!(
                "The build library path '{}' does not exist.",
                path.display()
            ));
        }

        let file_name: String = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().to_string());

        let is_shared: bool = file_name.ends_with(".so")
            || file_name.contains(".so.")
            || file_name.ends_with(".dylib")
            || file_name.ends_with(".dll");

        if is_shared && seen_libraries.insert(path.clone()) {
            jit_libraries.push(path);
        }
    }

    let mut library_names: Vec<String> = build_configuration.get_libraries().to_vec();
    library_names.extend(arguments.get_link_lib().iter().cloned());

    for name in library_names.iter() {
        if let Some(path) = library_search::platform::find_shared_library(name, &search_paths) {
            if seen_libraries.insert(path.clone()) {
                jit_libraries.push(path);
            }
        }
    }

    let mut command: Command = Command::new(compiler);

    command.arg("-jit");
    command.arg(&script_path);
    command.arg("-build-dir");
    command.arg(&build_directory);

    if !script_arguments.is_empty() {
        command.arg("-jit-args");
        command.arg(script_arguments.join(";"));
    }

    for library in jit_libraries.iter() {
        command.arg("-jit-link");
        command.arg(library);
    }

    command.env("TORIO_MANIFEST_DIR", project_root);
    command.env("TORIO_PROJECT_NAME", &manifest.project.name);
    command.env(
        "TORIO_PROJECT_VERSION",
        manifest.project.version.to_string(),
    );
    command.env(
        "TORIO_PROJECT_TYPE",
        match manifest.project.project_type {
            config::ProjectType::Executable => "executable",
            config::ProjectType::Library => "library",
        },
    );
    command.env("TORIO_PROFILE", profile_name);
    command.env("TORIO_OUT_DIR", &build_directory);
    command.env(
        "TORIO_TARGET",
        std::env::consts::ARCH,
    );

    for variable in build_configuration.get_environment().iter() {
        command.env(variable.0, variable.1);
    }

    for variable in arguments.get_build_script_env().iter() {
        let Some((key, value)) = variable.split_once('=') else {
            return Err(format!(
                "The build script environment '{variable}' must use KEY=VALUE."
            ));
        };

        command.env(key, value);
    }

    command.current_dir(project_root);
    command.stdout(std::process::Stdio::piped());
    command.stderr(std::process::Stdio::piped());

    let output: std::process::Output = command
        .output()
        .map_err(|error| format!("Cannot execute '{}': {error}.", compiler.display()))?;

    let stdout: String = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr: String = String::from_utf8_lossy(&output.stderr).to_string();

    if !output.status.success() {
        if stderr.contains("E0121") || stderr.contains("Entrypoint can't be found.") {
            return Ok(BuildScriptOutput::new(Vec::new(), Vec::new(), Vec::new()));
        }

        return Err(format!(
            "The build script '{}' failed with status {}.\n{}",
            script_path.display(),
            output.status,
            stderr.trim_end()
        ));
    }

    let mut linker_arguments: Vec<String> = Vec::new();
    let mut libraries: Vec<PathBuf> = Vec::new();
    let mut script_paths: Vec<PathBuf> = Vec::new();
    let mut script_names: Vec<String> = Vec::new();
    let mut seen_linker_arguments: HashSet<String> = HashSet::new();

    for line in stdout.lines() {
        let Some(directive) = line.strip_prefix("torio:") else {
            println!("{line}");
            continue;
        };

        if let Some(value) = directive.strip_prefix("link-search=") {
            let path: PathBuf = PathBuf::from(value);

            let path: PathBuf = if path.is_absolute() {
                path
            } else {
                project_root.join(path)
            };

            if seen_paths.insert(path.clone()) {
                search_paths.push(path.clone());
            }

            script_paths.push(path);

            continue;
        }

        if let Some(value) = directive.strip_prefix("link-lib=") {
            if value.is_empty() || value.starts_with('-') {
                return Err(format!(
                    "The build script produced an invalid library name '{value}'."
                ));
            }

            script_names.push(value.to_string());

            continue;
        }

        if let Some(value) = directive.strip_prefix("link-lib-path=") {
            let path: PathBuf = PathBuf::from(value);

            let path: PathBuf = if path.is_absolute() {
                path
            } else {
                project_root.join(path)
            };

            if !path.is_file() {
                return Err(format!(
                    "The build script library path '{}' does not exist.",
                    path.display()
                ));
            }

            if seen_linker_arguments.insert(path.to_string_lossy().to_string()) {
                linker_arguments.push(path.to_string_lossy().to_string());
            }

            libraries.push(path);

            continue;
        }

        if let Some(value) = directive.strip_prefix("cc-arg=") {
            let reserves_output: bool = value == "-o"
                || value == "--output"
                || value.starts_with("-o=")
                || value.starts_with("--output=")
                || (value.starts_with("-o") && value.len() > 2);

            if reserves_output {
                return Err(format!(
                    "The build script cannot forward the reserved C compiler argument '{value}'."
                ));
            }

            if seen_linker_arguments.insert(value.to_string()) {
                linker_arguments.push(value.to_string());
            }

            continue;
        }

        if directive.starts_with("rerun-if-changed=") {
            continue;
        }

        return Err(format!(
            "The build script produced an unknown directive '{directive}'."
        ));
    }

    for name in script_names.iter() {
        let found: Option<PathBuf> = library_search::platform::find_library(name, &search_paths);

        let Some(path) = found else {
            return Err(format!(
                "The build library '{name}' could not be found."
            ));
        };

        if seen_linker_arguments.insert(path.to_string_lossy().to_string()) {
            linker_arguments.push(path.to_string_lossy().to_string());
        }

        libraries.push(path);
    }

    let auto_link: bool =
        build_configuration.is_auto_link() && !arguments.is_no_auto_link();

    for name in library_names.iter() {
        if auto_link {
            let found: Option<PathBuf> =
                library_search::platform::find_library(name, &search_paths);

            let Some(path) = found else {
                return Err(format!(
                    "The build library '{name}' could not be found."
                ));
            };

            if seen_linker_arguments.insert(path.to_string_lossy().to_string()) {
                linker_arguments.push(path.to_string_lossy().to_string());
            }

            libraries.push(path);
        } else {
            let argument: String = format!("-l{name}");

            if seen_linker_arguments.insert(argument.clone()) {
                linker_arguments.push(argument);
            }
        }
    }

    for library in arguments.get_link_lib_path().iter() {
        let path: PathBuf = if library.is_absolute() {
            library.clone()
        } else {
            project_root.join(library)
        };

        if seen_linker_arguments.insert(path.to_string_lossy().to_string()) {
            linker_arguments.push(path.to_string_lossy().to_string());
        }
    }

    if !stderr.trim().is_empty() {
        eprintln!("{}", stderr.trim_end());
    }

    Ok(BuildScriptOutput::new(
        linker_arguments,
        libraries,
        search_paths,
    ))
}
