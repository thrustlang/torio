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

#![allow(clippy::too_many_arguments)]

use std::io::Write;

use crate::build_script;
use crate::cli::BuildScriptArguments;
use crate::dependencies;
use crate::{config, toolchain, variant};

const TESTS_DIRECTORY: &str = "tests";
const THIRDPARTY_DIRECTORY: &str = "thirdparty";

pub fn execute(
    profile: config::BuildProfile,
    command_line_cc_args: Vec<String>,
    command_line_compiler_variant: Option<variant::CompilerVariant>,
    build_script_arguments: BuildScriptArguments,
) -> Result<i32, String> {
    let (project_root, manifest): (std::path::PathBuf, config::Manifest) = config::load()?;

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

    let build_script_linker_arguments: Vec<String> =
        build_script_output.get_linker_arguments().to_vec();

    let tests_root: std::path::PathBuf = project_root.join(TESTS_DIRECTORY);

    if !tests_root.exists() {
        std::fs::create_dir_all(&tests_root).map_err(|error| {
            format!(
                "Cannot create test directory '{}': {error}.",
                tests_root.display()
            )
        })?;
    }

    let tests_metadata: std::fs::Metadata = std::fs::symlink_metadata(&tests_root)
        .map_err(|error| format!("Cannot inspect '{}': {error}.", tests_root.display()))?;

    if tests_metadata.file_type().is_symlink() {
        return Err(format!(
            "Test directory '{}' cannot be a symbolic link.",
            tests_root.display()
        ));
    }

    let tests: Vec<std::path::PathBuf> = self::discover_test_sources(&tests_root, true, &[])?;
    let mut failures: Vec<(std::path::PathBuf, String)> = Vec::new();

    println!(
        "running {} test{}",
        tests.len(),
        if tests.len() == 1 { "" } else { "s" }
    );

    for test_path in tests.iter() {
        let relative: &std::path::Path = test_path
            .strip_prefix(&project_root)
            .unwrap_or(test_path.as_path());

        print!("test {} ... ", relative.display());

        std::io::stdout()
            .flush()
            .map_err(|error| format!("Cannot write test progress: {error}."))?;

        match self::run_test(
            &project_root,
            &manifest,
            profile,
            &compiler,
            test_path,
            &command_line_cc_args,
            &build_script_linker_arguments,
        ) {
            Ok(()) => println!("ok"),
            Err(message) => {
                println!("FAILED");
                failures.push((relative.to_path_buf(), message));
            }
        }
    }

    println!();

    if failures.is_empty() {
        println!(
            "test result: ok. {} passed; 0 failed; 0 ignored",
            tests.len()
        );

        return Ok(0);
    }

    println!("failures:");

    for (path, message) in failures.iter() {
        println!("---- {} ----", path.display());
        println!("{message}");
        println!();
    }

    println!("failures:");

    for (path, _) in failures.iter() {
        println!("    {}", path.display());
    }

    println!();
    println!(
        "test result: FAILED. {} passed; {} failed; 0 ignored",
        tests.len() - failures.len(),
        failures.len()
    );

    Ok(1)
}

fn run_test(
    project_root: &std::path::Path,
    manifest: &config::Manifest,
    profile: config::BuildProfile,
    compiler: &std::path::Path,
    test_path: &std::path::Path,
    command_line_cc_args: &[String],
    build_script_linker_arguments: &[String],
) -> Result<(), String> {
    if !self::has_main_function(test_path)? {
        return Err("Test file must define 'fn main'.".into());
    }

    let test_id: String = self::get_test_id(project_root, test_path);

    let output_directory: std::path::PathBuf = project_root.join("dist").join("test");
    let build_directory: std::path::PathBuf = output_directory.join("build").join(&test_id);
    let binary_directory: std::path::PathBuf = output_directory.join("bin");
    let suffix: &str = if cfg!(windows) { ".exe" } else { "" };
    let artifact: std::path::PathBuf = binary_directory.join(format!("{test_id}{suffix}"));

    std::fs::create_dir_all(&build_directory)
        .map_err(|error| format!("Cannot create '{}': {error}.", build_directory.display()))?;
    std::fs::create_dir_all(&binary_directory)
        .map_err(|error| format!("Cannot create '{}': {error}.", binary_directory.display()))?;

    if artifact.exists() {
        std::fs::remove_file(&artifact)
            .map_err(|error| format!("Cannot replace '{}': {error}.", artifact.display()))?;
    }

    let sources: Vec<std::path::PathBuf> =
        self::collect_compilable_sources(project_root, manifest, test_path)?;

    self::compile_test(
        project_root,
        manifest,
        profile,
        compiler,
        &sources,
        &build_directory,
        &artifact,
        command_line_cc_args,
        build_script_linker_arguments,
    )?;

    let status: std::process::ExitStatus = std::process::Command::new(&artifact)
        .current_dir(project_root)
        .status()
        .map_err(|error| format!("Cannot execute '{}': {error}.", artifact.display()))?;

    if !status.success() {
        return Err(format!(
            "Test exited with status {}.",
            status.code().unwrap_or(1)
        ));
    }

    Ok(())
}

pub(crate) fn collect_compilable_sources(
    project_root: &std::path::Path,
    manifest: &config::Manifest,
    test_path: &std::path::Path,
) -> Result<Vec<std::path::PathBuf>, String> {
    let mut sources: Vec<std::path::PathBuf> = Vec::new();
    let mut seen: std::collections::HashSet<std::path::PathBuf> = std::collections::HashSet::new();

    let project_sources_root: std::path::PathBuf = project_root.join(&manifest.sources.directory);

    if !project_sources_root.is_dir() {
        return Err(format!(
            "The source directory '{}' does not exist.",
            project_sources_root.display()
        ));
    }

    for source in self::discover_test_sources(&project_sources_root, false, &[])? {
        if self::has_main_function(&source)? {
            continue;
        }

        self::push_unique(&mut sources, &mut seen, source)?;
    }

    let thirdparty_root: std::path::PathBuf = project_root.join(THIRDPARTY_DIRECTORY);

    let installed_dependencies: Vec<dependencies::InstalledDependency> =
        dependencies::resolve_installed(project_root, &manifest.dependencies)?;

    for dependency in installed_dependencies.iter() {
        let dependency_sources: std::path::PathBuf = dependency
            .get_root()
            .join(&dependency.get_manifest().sources.directory);

        for source in self::discover_test_sources(&dependency_sources, true, &[])? {
            self::push_unique(&mut sources, &mut seen, source)?;
        }
    }

    if thirdparty_root.is_dir() {
        let excluded_roots: Vec<std::path::PathBuf> = installed_dependencies
            .iter()
            .map(|dependency| dependency.get_root().clone())
            .collect();

        for source in self::discover_test_sources(&thirdparty_root, true, &excluded_roots)? {
            self::push_unique(&mut sources, &mut seen, source)?;
        }
    }

    self::push_unique(&mut sources, &mut seen, test_path.to_path_buf())?;

    Ok(sources)
}

fn push_unique(
    sources: &mut Vec<std::path::PathBuf>,
    seen: &mut std::collections::HashSet<std::path::PathBuf>,
    source: std::path::PathBuf,
) -> Result<(), String> {
    let canonical: std::path::PathBuf = source
        .canonicalize()
        .map_err(|error| format!("Cannot resolve '{}': {error}.", source.display()))?;

    if seen.insert(canonical) {
        sources.push(source);
    }

    Ok(())
}

fn compile_test(
    project_root: &std::path::Path,
    manifest: &config::Manifest,
    profile: config::BuildProfile,
    compiler: &std::path::Path,
    sources: &[std::path::PathBuf],
    build_directory: &std::path::Path,
    artifact: &std::path::Path,
    command_line_cc_args: &[String],
    build_script_linker_arguments: &[String],
) -> Result<(), String> {
    let (configured_profile, _profile_name): (&config::ProfileConfiguration, &str) = match profile {
        config::BuildProfile::Dev => (&manifest.profiles.dev, "dev"),
        config::BuildProfile::Release => (&manifest.profiles.release, "release"),
    };

    let mut cc_args: Vec<String> = Vec::new();

    cc_args.extend(manifest.linker.cc_args.iter().cloned());
    cc_args.extend(configured_profile.cc_args.iter().cloned());
    cc_args.extend(command_line_cc_args.iter().cloned());
    cc_args.extend(build_script_linker_arguments.iter().cloned());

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

    let mut compiler_arguments: Vec<String> = vec![
        "-build-dir".into(),
        build_directory.to_string_lossy().to_string(),
        "-opt".into(),
        configured_profile.optimization.clone(),
    ];

    if configured_profile.debug {
        compiler_arguments.push("-dbg".into());
    }

    if !manifest.compiler.warnings {
        compiler_arguments.push("--disable-all-warnings".into());
    }

    compiler_arguments.extend(config::compiler_arguments(&manifest.compiler));
    compiler_arguments.extend(configured_profile.compiler_args.iter().cloned());

    match manifest.linker.compiler.as_str() {
        "clang" => {
            compiler_arguments.push("-link-with-clang".into());
            compiler_arguments.push(manifest.linker.path.clone());
        }
        "gcc" => {
            compiler_arguments.push("-link-with-gcc".into());
            compiler_arguments.push(manifest.linker.path.clone());
        }
        _ => {}
    }

    for source in sources.iter() {
        compiler_arguments.push(source.to_string_lossy().to_string());
    }

    compiler_arguments.push("-cc-args".into());
    compiler_arguments.push(serialized_cc_args);

    let output: std::process::Output = std::process::Command::new(compiler)
        .args(&compiler_arguments)
        .current_dir(project_root)
        .output()
        .map_err(|error| format!("Cannot execute '{}': {error}.", compiler.display()))?;

    if !output.stderr.is_empty() {
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
    }

    if !output.status.success() {
        return Err(format!("thrustc failed with status {}.", output.status));
    }

    if !artifact.is_file() {
        return Err(format!(
            "thrustc did not produce expected artifact '{}'.",
            artifact.display()
        ));
    }

    Ok(())
}

fn discover_test_sources(
    directory: &std::path::Path,
    skip_hidden: bool,
    excluded_roots: &[std::path::PathBuf],
) -> Result<Vec<std::path::PathBuf>, String> {
    let mut pending: Vec<std::path::PathBuf> = vec![directory.to_path_buf()];
    let mut sources: Vec<std::path::PathBuf> = Vec::new();

    while let Some(current) = pending.pop() {
        let entries: std::fs::ReadDir = std::fs::read_dir(&current)
            .map_err(|error| format!("Cannot read '{}': {error}.", current.display()))?;

        for entry in entries {
            let entry: std::fs::DirEntry = entry.map_err(|error| {
                format!(
                    "Cannot read an entry from '{}': {error}.",
                    current.display()
                )
            })?;
            let path: std::path::PathBuf = entry.path();
            let file_type: std::fs::FileType = entry
                .file_type()
                .map_err(|error| format!("Cannot inspect '{}': {error}.", path.display()))?;

            if file_type.is_symlink() {
                return Err(format!(
                    "Symbolic links are not allowed inside '{}': '{}'.",
                    directory.display(),
                    path.display()
                ));
            }

            if file_type.is_dir() {
                let is_excluded: bool = excluded_roots
                    .iter()
                    .any(|root| path.as_path() == root.as_path());
                let hidden: bool = entry.file_name().to_string_lossy().starts_with('.');

                if !is_excluded && !(skip_hidden && hidden) {
                    pending.push(path);
                }
            } else if file_type.is_file() && self::is_supported_thrust_file_source(&path) {
                sources.push(path);
            }
        }
    }

    sources.sort();

    Ok(sources)
}

fn get_test_id(project_root: &std::path::Path, test_path: &std::path::Path) -> String {
    let relative: &std::path::Path = test_path.strip_prefix(project_root).unwrap_or(test_path);
    let mut identifier: String = String::new();

    for component in relative.components() {
        let value: String = component.as_os_str().to_string_lossy().to_string();

        for character in value.chars() {
            if character.is_ascii_alphanumeric() {
                identifier.push(character);
            } else {
                identifier.push('_');
            }
        }

        identifier.push('_');
    }

    while identifier.ends_with('_') {
        identifier.pop();
    }

    identifier
}

#[inline]
fn is_supported_thrust_file_source(path: &std::path::Path) -> bool {
    let extension: Option<&str> = path.extension().and_then(std::ffi::OsStr::to_str);

    matches!(extension, Some("thrust" | "tht" | "🐦"))
}

#[inline]
fn has_main_function(path: &std::path::Path) -> Result<bool, String> {
    let content: String = std::fs::read_to_string(path)
        .map_err(|error| format!("Cannot read '{}': {error}.", path.display()))?;

    Ok(content.contains("fn main"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_test_ids_from_relative_paths() {
        let root: std::path::PathBuf = std::path::PathBuf::from("/project");
        let path: std::path::PathBuf = std::path::PathBuf::from("/project/tests/math/add.thrust");

        assert_eq!(get_test_id(&root, &path), "tests_math_add_thrust");
    }

    #[test]
    fn filters_supported_source_extensions() {
        assert!(is_supported_thrust_file_source(&std::path::PathBuf::from(
            "a.thrust"
        )));
        assert!(is_supported_thrust_file_source(&std::path::PathBuf::from(
            "a.tht"
        )));
        assert!(!is_supported_thrust_file_source(&std::path::PathBuf::from(
            "a.rs"
        )));
    }
}
