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
use crate::compilation;
use crate::config;
use crate::dependencies;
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

impl BuildScriptOutput {
    pub fn combine_output(&mut self, output: BuildScriptOutput) {
        for argument in output.linker_arguments {
            if !self.linker_arguments.contains(&argument) {
                self.linker_arguments.push(argument);
            }
        }

        for library in output.libraries {
            if !self.libraries.contains(&library) {
                self.libraries.push(library);
            }
        }

        for path in output.search_paths {
            if !self.search_paths.contains(&path) {
                self.search_paths.push(path);
            }
        }
    }
}

pub fn execute_all(
    project_root: &Path,
    manifest: &config::Manifest,
    installed: &[dependencies::InstalledDependency],
    profile: config::BuildProfile,
    compiler: &Path,
    arguments: &BuildScriptArguments,
) -> Result<BuildScriptOutput, String> {
    if arguments.is_no_build_script() {
        return Ok(BuildScriptOutput::new(Vec::new(), Vec::new(), Vec::new()));
    }

    let mut combined: BuildScriptOutput =
        BuildScriptOutput::new(Vec::new(), Vec::new(), Vec::new());

    let dependency_arguments: BuildScriptArguments = arguments.for_dependency();

    installed
        .iter()
        .try_for_each(|dependency| -> Result<(), String> {
            let output_directory: PathBuf = project_root
                .join("dist")
                .join(match profile {
                    config::BuildProfile::Dev => "dev",
                    config::BuildProfile::Release => "release",
                })
                .join("deps")
                .join(dependency.get_directory())
                .join("build-script");

            let output: BuildScriptOutput = self::execute_only_build_script(
                dependency.get_root(),
                dependency.get_manifest(),
                profile,
                compiler,
                &dependency_arguments,
                output_directory,
            )
            .map_err(|error| {
                format!(
                    "The build script for dependency '{}' failed: {error}",
                    dependency.get_directory()
                )
            })?;

            combined.combine_output(output);

            Ok(())
        })?;

    let root_build_directory: PathBuf = project_root
        .join("dist")
        .join(match profile {
            config::BuildProfile::Dev => "dev",
            config::BuildProfile::Release => "release",
        })
        .join("build-script");

    let root_output: BuildScriptOutput = self::execute_only_build_script(
        project_root,
        manifest,
        profile,
        compiler,
        arguments,
        root_build_directory,
    )?;

    let mut output: BuildScriptOutput = BuildScriptOutput::new(Vec::new(), Vec::new(), Vec::new());

    output.combine_output(root_output);
    output.combine_output(combined);

    Ok(output)
}

fn execute_only_build_script(
    project_root: &Path,
    manifest: &config::Manifest,
    profile: config::BuildProfile,
    compiler: &Path,
    arguments: &BuildScriptArguments,
    build_directory: PathBuf,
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

    let compilation_method: compilation::CompilationMethod = arguments
        .get_compilation_method()
        .or_else(|| build_configuration.get_compilation_method())
        .unwrap_or_default();

    let mut environment: Vec<(String, String)> = vec![
        (
            String::from("TORIO_MANIFEST_DIR"),
            project_root.to_string_lossy().to_string(),
        ),
        (
            String::from("TORIO_PROJECT_NAME"),
            manifest.project.name.clone(),
        ),
        (
            String::from("TORIO_PROJECT_VERSION"),
            manifest.project.version.to_string(),
        ),
        (
            String::from("TORIO_PROJECT_TYPE"),
            match manifest.project.project_type {
                config::ProjectType::Executable => String::from("executable"),
                config::ProjectType::Library => String::from("library"),
            },
        ),
        (String::from("TORIO_PROFILE"), profile_name.to_string()),
        (
            String::from("TORIO_OUT_DIR"),
            build_directory.to_string_lossy().to_string(),
        ),
        (
            String::from("TORIO_TARGET"),
            std::env::consts::ARCH.to_string(),
        ),
    ];

    for variable in build_configuration.get_environment().iter() {
        environment.push((variable.0.clone(), variable.1.clone()));
    }

    for variable in arguments.get_build_script_env().iter() {
        let Some((key, value)) = variable.split_once('=') else {
            return Err(format!(
                "The build script environment '{variable}' must use KEY=VALUE."
            ));
        };

        environment.push((key.to_string(), value.to_string()));
    }

    let output: std::process::Output = match compilation_method {
        compilation::CompilationMethod::Jit => {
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

            for (key, value) in environment.iter() {
                command.env(key, value);
            }

            command.current_dir(project_root);

            command.stdout(std::process::Stdio::piped());
            command.stderr(std::process::Stdio::piped());

            command
                .output()
                .map_err(|error| format!("Cannot execute '{}': {error}.", compiler.display()))?
        }

        compilation::CompilationMethod::Aot => {
            let configured_profile: &config::ProfileConfiguration = match profile {
                config::BuildProfile::Dev => &manifest.profiles.dev,
                config::BuildProfile::Release => &manifest.profiles.release,
            };

            let sources: Vec<PathBuf> =
                self::collect_build_script_and_thrust_source_dependencies(&script_path)?;

            let binary: PathBuf =
                build_directory.join(format!("build.thrust{}", std::env::consts::EXE_SUFFIX));

            let mut cc_args: Vec<String> = Vec::new();

            cc_args.extend(manifest.linker.cc_args.iter().cloned());
            cc_args.extend(configured_profile.cc_args.iter().cloned());
            cc_args.push("-o".into());
            cc_args.push(binary.to_string_lossy().to_string());

            let mut serialized_cc_args: String = String::new();

            for argument in cc_args.iter() {
                if !serialized_cc_args.is_empty() {
                    serialized_cc_args.push(';');
                }

                serialized_cc_args.push('"');

                for character in argument.chars() {
                    if character == '"' || character == '\\' {
                        serialized_cc_args.push('\\');
                    }

                    serialized_cc_args.push(character);
                }

                serialized_cc_args.push('"');
            }

            let mut compile_command: Command = Command::new(compiler);

            compile_command.arg("-build-dir");
            compile_command.arg(&build_directory);
            compile_command.arg("-opt");
            compile_command.arg(&configured_profile.optimization);

            if configured_profile.debug {
                compile_command.arg("-dbg");
            }

            if !manifest.compiler.warnings {
                compile_command.arg("--disable-all-warnings");
            }

            compile_command.args(config::compiler_arguments(&manifest.compiler));
            compile_command.args(configured_profile.compiler_args.iter().cloned());

            match manifest.linker.compiler.as_str() {
                "clang" => {
                    compile_command.arg("-link-with-clang");
                    compile_command.arg(&manifest.linker.path);
                }
                "gcc" => {
                    compile_command.arg("-link-with-gcc");
                    compile_command.arg(&manifest.linker.path);
                }
                _ => {}
            }

            for source in sources.iter() {
                compile_command.arg(source);
            }

            compile_command.arg("-cc-args");
            compile_command.arg(&serialized_cc_args);

            for (key, value) in environment.iter() {
                compile_command.env(key, value);
            }

            compile_command.current_dir(project_root);
            compile_command.stdout(std::process::Stdio::piped());
            compile_command.stderr(std::process::Stdio::piped());

            let compile_output: std::process::Output = compile_command
                .output()
                .map_err(|error| format!("Cannot execute '{}': {error}.", compiler.display()))?;

            if !compile_output.status.success() {
                return Err(format!(
                    "The build script '{}' failed to compile with status {}.\n{}",
                    script_path.display(),
                    compile_output.status,
                    String::from_utf8_lossy(&compile_output.stderr).trim_end()
                ));
            }

            let mut run_command: Command = Command::new(&binary);

            run_command.args(script_arguments.iter());

            for (key, value) in environment.iter() {
                run_command.env(key, value);
            }

            run_command.current_dir(project_root);
            run_command.stdout(std::process::Stdio::piped());
            run_command.stderr(std::process::Stdio::piped());

            run_command
                .output()
                .map_err(|error| format!("Cannot execute '{}': {error}.", binary.display()))?
        }
    };

    let stdout: String = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr: String = String::from_utf8_lossy(&output.stderr).to_string();

    if !output.status.success() {
        if compilation_method == compilation::CompilationMethod::Jit
            && (stderr.contains("E0121") || stderr.contains("Entrypoint can't be found."))
        {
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
            return Err(format!("The build library '{name}' could not be found."));
        };

        if seen_linker_arguments.insert(path.to_string_lossy().to_string()) {
            linker_arguments.push(path.to_string_lossy().to_string());
        }

        libraries.push(path);
    }

    let auto_link: bool = build_configuration.is_auto_link() && !arguments.is_no_auto_link();

    for name in library_names.iter() {
        if auto_link {
            let found: Option<PathBuf> =
                library_search::platform::find_library(name, &search_paths);

            let Some(path) = found else {
                return Err(format!("The build library '{name}' could not be found."));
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

fn get_build_script_imports(content: &str) -> Vec<String> {
    let mut imports: Vec<String> = Vec::new();

    for line in content.lines() {
        let trimmed: &str = line.trim();

        if trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') {
            continue;
        }

        let bytes: &[u8] = trimmed.as_bytes();
        let mut search: usize = 0;

        while let Some(offset) = trimmed[search..].find("import") {
            let index: usize = search + offset;
            let after: usize = index + "import".len();

            let before_is_identifier: bool =
                index > 0 && (bytes[index - 1].is_ascii_alphanumeric() || bytes[index - 1] == b'_');

            let after_is_identifier: bool = after < bytes.len()
                && (bytes[after].is_ascii_alphanumeric() || bytes[after] == b'_');

            search = after;

            if before_is_identifier || after_is_identifier {
                continue;
            }

            let rest: &str = trimmed[after..].trim_start();

            if rest.starts_with("std::") {
                continue;
            }

            let Some(quoted) = rest.strip_prefix('"') else {
                continue;
            };

            let Some(end) = quoted.find('"') else {
                continue;
            };

            let path: &str = &quoted[..end];

            if !path.is_empty() {
                imports.push(path.to_string());
            }
        }
    }

    imports
}

fn collect_build_script_and_thrust_source_dependencies(
    script_path: &std::path::Path,
) -> Result<Vec<std::path::PathBuf>, String> {
    let root: std::path::PathBuf = script_path
        .canonicalize()
        .map_err(|error| format!("Cannot resolve '{}': {error}.", script_path.display()))?;

    let mut sources: Vec<std::path::PathBuf> = Vec::new();
    let mut visited: HashSet<std::path::PathBuf> = HashSet::new();
    let mut pending: Vec<std::path::PathBuf> = vec![script_path.to_path_buf()];

    while let Some(path) = pending.pop() {
        let canonical: std::path::PathBuf = path
            .canonicalize()
            .map_err(|error| format!("Cannot resolve '{}': {error}.", path.display()))?;

        if !visited.insert(canonical.clone()) {
            continue;
        }

        let content: String = std::fs::read_to_string(&path)
            .map_err(|error| format!("Cannot read '{}': {error}.", path.display()))?;

        let is_root: bool = canonical == root;
        let extension: Option<&str> = path.extension().and_then(std::ffi::OsStr::to_str);
        let supported: bool = matches!(extension, Some("thrust" | "tht" | "🐦"));

        let has_main: bool = {
            let bytes: &[u8] = content.as_bytes();

            let mut search: usize = 0;
            let mut found: bool = false;

            while let Some(offset) = content[search..].find("fn main") {
                let index: usize = search + offset;
                let after: usize = index + "fn main".len();

                let before_is_identifier: bool = index > 0
                    && (bytes[index - 1].is_ascii_alphanumeric() || bytes[index - 1] == b'_');
                let after_is_identifier: bool = after < bytes.len()
                    && (bytes[after].is_ascii_alphanumeric() || bytes[after] == b'_');

                if !before_is_identifier && !after_is_identifier {
                    found = true;

                    break;
                }

                search = after;
            }

            found
        };

        if supported && (is_root || !has_main) {
            sources.push(path.clone());
        }

        let parent: &std::path::Path = path.parent().unwrap_or_else(|| std::path::Path::new("."));

        for imported in self::get_build_script_imports(&content) {
            let imported_path: std::path::PathBuf = std::path::PathBuf::from(&imported);

            let dependency: std::path::PathBuf = if imported_path.is_absolute() {
                imported_path
            } else {
                parent.join(imported_path)
            };

            if dependency.is_file() {
                pending.push(dependency);
            }
        }
    }

    let head: Option<std::path::PathBuf> = sources.first().cloned();

    if let Some(head) = head {
        let mut tail: Vec<std::path::PathBuf> = sources.into_iter().skip(1).collect();

        tail.sort();

        sources = std::iter::once(head).chain(tail).collect();
    }

    Ok(sources)
}
