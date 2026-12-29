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

#![allow(clippy::vec_init_then_push)]

use std::io::{BufRead, IsTerminal};

use crate::build_script;
use crate::cli::BuildScriptArguments;
use crate::dependencies;
use crate::{config, toolchain, variant};

#[derive(Debug)]
pub struct BuildOutput {
    artifact: std::path::PathBuf,
    project_root: std::path::PathBuf,
    project_type: config::ProjectType,
}

impl BuildOutput {
    pub fn new(
        artifact: std::path::PathBuf,
        project_root: std::path::PathBuf,
        project_type: config::ProjectType,
    ) -> Self {
        Self {
            artifact,
            project_root,
            project_type,
        }
    }
}

impl BuildOutput {
    #[inline]
    pub fn get_artifact(&self) -> &std::path::PathBuf {
        &self.artifact
    }

    #[inline]
    pub fn get_project_root(&self) -> &std::path::PathBuf {
        &self.project_root
    }

    #[inline]
    pub fn get_project_type(&self) -> config::ProjectType {
        self.project_type
    }
}

impl BuildOutput {
    #[inline]
    pub fn get_mut_artifact(&mut self) -> &mut std::path::PathBuf {
        &mut self.artifact
    }

    #[inline]
    pub fn get_mut_project_root(&mut self) -> &mut std::path::PathBuf {
        &mut self.project_root
    }

    #[inline]
    pub fn get_mut_project_type(&mut self) -> &mut config::ProjectType {
        &mut self.project_type
    }
}

impl BuildOutput {
    #[inline]
    pub fn set_artifact(&mut self, artifact: std::path::PathBuf) {
        self.artifact = artifact;
    }

    #[inline]
    pub fn set_project_root(&mut self, project_root: std::path::PathBuf) {
        self.project_root = project_root;
    }

    #[inline]
    pub fn set_project_type(&mut self, project_type: config::ProjectType) {
        self.project_type = project_type;
    }
}

pub fn compile(
    profile: config::BuildProfile,
    command_line_cc_args: Vec<String>,
    command_line_compiler_variant: Option<variant::CompilerVariant>,
    build_script_arguments: BuildScriptArguments,
) -> Result<BuildOutput, String> {
    let (project_root, manifest): (std::path::PathBuf, config::Manifest) = config::load()?;

    let (configured_profile, profile_name): (&config::ProfileConfiguration, &str) = match profile {
        config::BuildProfile::Dev => (&manifest.profiles.dev, "dev"),
        config::BuildProfile::Release => (&manifest.profiles.release, "release"),
    };

    let compiler_variant: variant::CompilerVariant = command_line_compiler_variant
        .or(manifest.toolchain.get_compiler_variant())
        .unwrap_or(toolchain::compiler_variant()?);

    let compiler: std::path::PathBuf =
        toolchain::compiler_path(&manifest.toolchain.version, compiler_variant)?;

    let installed_dependencies: Vec<dependencies::InstalledDependency> =
        dependencies::resolve_installed(&project_root, &manifest.dependencies)?;

    let build_script_output: build_script::BuildScriptOutput = build_script::execute_all(
        &project_root,
        &manifest,
        &installed_dependencies,
        profile,
        &compiler,
        &build_script_arguments,
    )?;

    let sources_root: std::path::PathBuf = project_root.join(&manifest.sources.directory);
    let thirdparty_root: std::path::PathBuf = project_root.join("thirdparty");

    let mut pending_directories: Vec<std::path::PathBuf> = vec![sources_root.clone()];

    for dependency in installed_dependencies.iter() {
        let dependency_sources: std::path::PathBuf = dependency
            .get_root()
            .join(&dependency.get_manifest().sources.directory);

        pending_directories.push(dependency_sources);
    }

    if thirdparty_root.is_dir() {
        let thirdparty_metadata: std::fs::Metadata = std::fs::symlink_metadata(&thirdparty_root)
            .map_err(|error| format!("Cannot inspect '{}': {error}.", thirdparty_root.display()))?;

        if thirdparty_metadata.file_type().is_symlink() {
            return Err(format!(
                "'{}' cannot be a symbolic link.",
                thirdparty_root.display()
            ));
        }

        pending_directories.push(thirdparty_root.clone());
    }

    let mut sources: Vec<std::path::PathBuf> = Vec::new();
    let mut seen_sources: std::collections::HashSet<std::path::PathBuf> =
        std::collections::HashSet::new();

    while let Some(directory) = pending_directories.pop() {
        let entries: std::fs::ReadDir = std::fs::read_dir(&directory).map_err(|error| {
            format!(
                "Cannot read source directory '{}': {error}.",
                directory.display()
            )
        })?;

        for entry in entries {
            let entry: std::fs::DirEntry = entry.map_err(|error| {
                format!(
                    "Cannot read an entry from '{}': {error}.",
                    directory.display()
                )
            })?;

            let path: std::path::PathBuf = entry.path();

            let file_type: std::fs::FileType = entry
                .file_type()
                .map_err(|error| format!("Cannot inspect '{}': {error}.", path.display()))?;

            if file_type.is_symlink() {
                return Err(format!(
                    "Symbolic links are not allowed inside the source tree: '{}'.",
                    path.display()
                ));
            }

            if file_type.is_dir() {
                let is_dependency_root: bool = installed_dependencies
                    .iter()
                    .any(|dependency| path.as_path() == dependency.get_root().as_path());
                let hidden: bool = entry.file_name().to_string_lossy().starts_with('.');
                let inside_thirdparty: bool = path.starts_with(&thirdparty_root);

                if !is_dependency_root && !(hidden && inside_thirdparty) {
                    pending_directories.push(path);
                }
            } else if file_type.is_file() {
                let extension: Option<&str> = path.extension().and_then(std::ffi::OsStr::to_str);

                if matches!(extension, Some("thrust" | "tht" | "🐦")) {
                    let canonical: std::path::PathBuf = path.canonicalize().map_err(|error| {
                        format!("Cannot resolve '{}': {error}.", path.display())
                    })?;

                    if seen_sources.insert(canonical) {
                        sources.push(path);
                    }
                }
            }
        }
    }

    sources.sort();

    if sources.is_empty() {
        return Err(format!(
            "No Thrust source files were found in '{}'.",
            sources_root.display()
        ));
    }

    let dist_directory: std::path::PathBuf = project_root.join("dist");

    if dist_directory.exists() {
        let dist_metadata: std::fs::Metadata = std::fs::symlink_metadata(&dist_directory)
            .map_err(|error| format!("Cannot inspect '{}': {error}.", dist_directory.display()))?;

        if dist_metadata.file_type().is_symlink() {
            return Err(format!(
                "Build output directory '{}' cannot be a symbolic link.",
                dist_directory.display()
            ));
        }
    }

    let output_directory: std::path::PathBuf = dist_directory.join(profile_name);
    let build_directory: std::path::PathBuf = output_directory.join("build");

    std::fs::create_dir_all(&build_directory)
        .map_err(|error| format!("Cannot create '{}': {error}.", build_directory.display()))?;

    let artifact_name: String = match manifest.project.project_type {
        config::ProjectType::Executable if cfg!(windows) => {
            format!("{}.exe", manifest.project.name)
        }

        config::ProjectType::Executable => manifest.project.name.clone(),

        config::ProjectType::Library if cfg!(target_os = "windows") => {
            format!("{}.dll", manifest.project.name)
        }

        config::ProjectType::Library if cfg!(target_os = "macos") => {
            format!("lib{}.dylib", manifest.project.name)
        }

        config::ProjectType::Library => format!("lib{}.so", manifest.project.name),
    };

    let artifact: std::path::PathBuf = output_directory.join(artifact_name);

    if artifact.exists() {
        std::fs::remove_file(&artifact)
            .map_err(|error| format!("Cannot replace '{}': {error}.", artifact.display()))?;
    }

    let mut cc_args: Vec<String> = Vec::new();

    cc_args.extend(manifest.linker.cc_args.iter().cloned());
    cc_args.extend(configured_profile.cc_args.iter().cloned());
    cc_args.extend(command_line_cc_args);
    cc_args.extend(build_script_output.get_linker_arguments().iter().cloned());

    for argument in cc_args.iter() {
        let reserves_output: bool = argument == "-o"
            || argument == "--output"
            || argument.starts_with("-o=")
            || argument.starts_with("--output=")
            || (argument.starts_with("-o") && argument.len() > 2);

        if reserves_output {
            return Err(format!(
                "The C compiler argument '{argument}' is reserved. Torio controls output paths under dist/."
            ));
        }
    }

    if manifest.project.project_type == config::ProjectType::Library {
        if cfg!(target_os = "macos") {
            cc_args.push("-dynamiclib".into());
        } else {
            cc_args.push("-shared".into());
        }
    }

    cc_args.push("-o".into());
    cc_args.push(artifact.to_string_lossy().to_string());

    let mut serialized_cc_args: String = String::new();

    for argument in cc_args.iter() {
        if !serialized_cc_args.is_empty() {
            serialized_cc_args.push(';');
        }

        serialized_cc_args.push('"');

        for character in argument.chars() {
            if character == '\\' || character == '"' {
                serialized_cc_args.push('\\');
            }

            serialized_cc_args.push(character);
        }

        serialized_cc_args.push('"');
    }

    let mut compiler_arguments: Vec<String> = Vec::new();

    compiler_arguments.push("-build-dir".into());
    compiler_arguments.push(build_directory.to_string_lossy().to_string());
    compiler_arguments.push("-opt".into());
    compiler_arguments.push(configured_profile.optimization.clone());

    if configured_profile.debug {
        compiler_arguments.push("-dbg".into());
    }

    if !manifest.compiler.warnings {
        compiler_arguments.push("--disable-all-warnings".into());
    }

    if manifest.project.project_type == config::ProjectType::Library && cfg!(unix) {
        compiler_arguments.push("-reloc-model".into());
        compiler_arguments.push("pic".into());
    }

    let base_compiler_arguments: Vec<String> = config::compiler_arguments(&manifest.compiler);

    compiler_arguments.extend(base_compiler_arguments);
    compiler_arguments.extend(configured_profile.compiler_args.iter().cloned());

    match manifest.linker.compiler.as_str() {
        "clang" => {
            compiler_arguments.push("-link-with-clang".into());

            let path: String = manifest.linker.path;

            compiler_arguments.push(path);
        }
        "gcc" => {
            compiler_arguments.push("-link-with-gcc".into());

            let path: String = manifest.linker.path;

            compiler_arguments.push(path);
        }

        _ => {}
    }

    for source in sources.iter() {
        compiler_arguments.push(source.to_string_lossy().to_string());
    }

    compiler_arguments.push("-cc-args".into());
    compiler_arguments.push(serialized_cc_args);

    let mut command: std::process::Command = std::process::Command::new(&compiler);

    command.args(&compiler_arguments);
    command.current_dir(&project_root);
    command.stdout(std::process::Stdio::piped());
    command.stderr(std::process::Stdio::piped());

    let mut child: std::process::Child = command
        .spawn()
        .map_err(|error| format!("Cannot execute '{}': {error}.", compiler.display()))?;

    let stdout: std::process::ChildStdout = child
        .stdout
        .take()
        .ok_or_else(|| "Cannot capture thrustc stdout.".to_string())?;

    let stderr: std::process::ChildStderr = child
        .stderr
        .take()
        .ok_or_else(|| "Cannot capture thrustc stderr.".to_string())?;

    let stderr_reader: std::thread::JoinHandle<Result<String, std::io::Error>> =
        std::thread::spawn(move || {
            let mut reader: std::io::BufReader<std::process::ChildStderr> =
                std::io::BufReader::new(stderr);
            let mut content: String = String::new();

            std::io::Read::read_to_string(&mut reader, &mut content)?;

            Ok(content)
        });
    let interactive: bool = std::io::stdout().is_terminal();
    let mut spinner: Option<terminal_spinners::SpinnerHandle> = if interactive {
        let first_source: String = sources[0].display().to_string();

        Some(
            terminal_spinners::SpinnerBuilder::new()
                .spinner(&terminal_spinners::DOTS)
                .text(format!(" Compiling {first_source}"))
                .start(),
        )
    } else {
        None
    };
    let stdout_reader: std::io::BufReader<std::process::ChildStdout> =
        std::io::BufReader::new(stdout);

    for line in stdout_reader.lines() {
        let line: String = line.map_err(|error| format!("Cannot read thrustc output: {error}."))?;

        if let Some(handle) = spinner.as_ref() {
            if line.contains("Compilation")
                && (line.contains("STARTED") || line.contains("FINISHED"))
            {
                let file: &str = line.split_whitespace().last().unwrap_or("source");

                handle.text(format!(" Compiling {file}"));
            } else if line.contains("Linking") {
                handle.text(" Linking project");
            }
        }
    }

    let status: std::process::ExitStatus = child
        .wait()
        .map_err(|error| format!("Cannot wait for thrustc: {error}."))?;
    let stderr: String = stderr_reader
        .join()
        .map_err(|_| "The thrustc stderr reader thread failed.".to_string())?
        .map_err(|error| format!("Cannot read thrustc diagnostics: {error}."))?;

    if !status.success() || !artifact.is_file() {
        if let Some(handle) = spinner.take() {
            handle.error();
        }

        if !stderr.trim().is_empty() {
            eprintln!("{}", stderr.trim_end());
        }

        if status.success() {
            return Err(format!(
                "thrustc did not produce expected artifact '{}'.",
                artifact.display()
            ));
        }

        return Err(format!("thrustc failed with status {status}."));
    }

    if let Some(handle) = spinner.take() {
        handle.done();
    }

    if !stderr.trim().is_empty() {
        eprintln!("{}", stderr.trim_end());
    }

    Ok(BuildOutput::new(
        artifact,
        project_root,
        manifest.project.project_type,
    ))
}

pub fn execute(
    profile: config::BuildProfile,
    command_line_cc_args: Vec<String>,
    command_line_compiler_variant: Option<variant::CompilerVariant>,
    build_script_arguments: BuildScriptArguments,
) -> Result<(), String> {
    let output: BuildOutput = self::compile(
        profile,
        command_line_cc_args,
        command_line_compiler_variant,
        build_script_arguments,
    )?;

    println!("Built {}", output.get_artifact().display());

    Ok(())
}
