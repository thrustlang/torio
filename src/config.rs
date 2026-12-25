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

use serde::{Deserialize, Serialize};

use crate::compilation::CompilationMethod;
use crate::dependencies;
use crate::variant;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProjectType {
    Executable,
    Library,
}

impl ProjectType {
    pub fn source_file_name(&self, project_name: &str) -> String {
        match self {
            ProjectType::Executable => "main.thrust".to_string(),
            ProjectType::Library => format!("{project_name}.thrust"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BuildProfile {
    Dev,
    Release,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema: u32,
    pub project: ProjectConfiguration,
    pub toolchain: ToolchainConfiguration,
    pub sources: SourcesConfiguration,
    pub compiler: CompilerConfiguration,
    pub linker: LinkerConfiguration,
    pub profiles: ProfilesConfiguration,
    #[serde(default)]
    build: BuildConfiguration,
    #[serde(default)]
    pub dependencies: Vec<DependencyConfiguration>,
}

impl Manifest {
    #[inline]
    pub fn get_build(&self) -> &BuildConfiguration {
        &self.build
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectConfiguration {
    pub name: String,
    pub version: semver::Version,
    #[serde(rename = "type")]
    pub project_type: ProjectType,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolchainConfiguration {
    pub version: semver::Version,
    #[serde(default, rename = "compiler-variant")]
    compiler_variant: Option<variant::CompilerVariant>,
}

impl ToolchainConfiguration {
    pub fn new(
        version: semver::Version,
        compiler_variant: Option<variant::CompilerVariant>,
    ) -> Self {
        Self {
            version,
            compiler_variant,
        }
    }
}

impl ToolchainConfiguration {
    #[inline]
    pub fn get_compiler_variant(&self) -> Option<variant::CompilerVariant> {
        self.compiler_variant
    }
}

impl ToolchainConfiguration {
    #[inline]
    pub fn get_compiler_variant_mut(&mut self) -> &mut Option<variant::CompilerVariant> {
        &mut self.compiler_variant
    }
}

impl ToolchainConfiguration {
    #[inline]
    pub fn set_compiler_variant(&mut self, compiler_variant: Option<variant::CompilerVariant>) {
        self.compiler_variant = compiler_variant;
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcesConfiguration {
    pub directory: std::path::PathBuf,
    #[serde(default)]
    pub lib: Option<std::path::PathBuf>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct CompilerConfiguration {
    #[serde(default)]
    pub warnings: bool,
    #[serde(default)]
    pub general: Vec<String>,
    #[serde(default)]
    pub target: Vec<String>,
    #[serde(default)]
    pub optimization: Vec<String>,
    #[serde(default)]
    pub code_generation: Vec<String>,
    #[serde(default)]
    pub debug: Vec<String>,
    #[serde(default)]
    pub sanitizers: Vec<String>,
    #[serde(default)]
    pub diagnostics: Vec<String>,
    #[serde(default)]
    pub emission: Vec<String>,
    #[serde(default)]
    pub experimental: Vec<String>,
    #[serde(default)]
    pub extra_args: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct LinkerConfiguration {
    #[serde(default)]
    pub compiler: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub cc_args: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BuildConfiguration {
    script: Option<std::path::PathBuf>,
    enabled: bool,
    #[serde(rename = "auto-link")]
    auto_link: bool,
    #[serde(rename = "search-paths")]
    search_paths: Vec<std::path::PathBuf>,
    libraries: Vec<String>,
    arguments: Vec<String>,
    environment: std::collections::BTreeMap<String, String>,
    #[serde(rename = "rerun-if-changed")]
    rerun_if_changed: Vec<std::path::PathBuf>,
    #[serde(default, rename = "compilation-method")]
    compilation_method: Option<CompilationMethod>,
}

impl Default for BuildConfiguration {
    fn default() -> Self {
        Self {
            script: None,
            enabled: true,
            auto_link: true,
            search_paths: Vec::new(),
            libraries: Vec::new(),
            arguments: Vec::new(),
            environment: std::collections::BTreeMap::new(),
            rerun_if_changed: Vec::new(),
            compilation_method: None,
        }
    }
}

impl BuildConfiguration {
    #[inline]
    pub fn new() -> Self {
        Self {
            script: None,
            enabled: true,
            auto_link: true,
            search_paths: Vec::new(),
            libraries: Vec::new(),
            arguments: Vec::new(),
            environment: std::collections::BTreeMap::new(),
            rerun_if_changed: Vec::new(),
            compilation_method: None,
        }
    }
}

impl BuildConfiguration {
    #[inline]
    pub fn get_script(&self) -> &Option<std::path::PathBuf> {
        &self.script
    }

    #[inline]
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    #[inline]
    pub fn is_auto_link(&self) -> bool {
        self.auto_link
    }

    #[inline]
    pub fn get_search_paths(&self) -> &[std::path::PathBuf] {
        &self.search_paths
    }

    #[inline]
    pub fn get_libraries(&self) -> &[String] {
        &self.libraries
    }

    #[inline]
    pub fn get_arguments(&self) -> &[String] {
        &self.arguments
    }

    #[inline]
    pub fn get_environment(&self) -> &std::collections::BTreeMap<String, String> {
        &self.environment
    }

    #[inline]
    pub fn get_rerun_if_changed(&self) -> &[std::path::PathBuf] {
        &self.rerun_if_changed
    }

    #[inline]
    pub fn get_compilation_method(&self) -> Option<CompilationMethod> {
        self.compilation_method
    }
}

impl BuildConfiguration {
    #[inline]
    pub fn get_script_mut(&mut self) -> &mut Option<std::path::PathBuf> {
        &mut self.script
    }

    #[inline]
    pub fn get_enabled_mut(&mut self) -> &mut bool {
        &mut self.enabled
    }

    #[inline]
    pub fn get_auto_link_mut(&mut self) -> &mut bool {
        &mut self.auto_link
    }

    #[inline]
    pub fn get_search_paths_mut(&mut self) -> &mut Vec<std::path::PathBuf> {
        &mut self.search_paths
    }

    #[inline]
    pub fn get_libraries_mut(&mut self) -> &mut Vec<String> {
        &mut self.libraries
    }

    #[inline]
    pub fn get_arguments_mut(&mut self) -> &mut Vec<String> {
        &mut self.arguments
    }

    #[inline]
    pub fn get_environment_mut(&mut self) -> &mut std::collections::BTreeMap<String, String> {
        &mut self.environment
    }

    #[inline]
    pub fn get_rerun_if_changed_mut(&mut self) -> &mut Vec<std::path::PathBuf> {
        &mut self.rerun_if_changed
    }

    #[inline]
    pub fn get_compilation_method_mut(&mut self) -> &mut Option<CompilationMethod> {
        &mut self.compilation_method
    }
}

impl BuildConfiguration {
    #[inline]
    pub fn set_script(&mut self, value: Option<std::path::PathBuf>) {
        self.script = value;
    }

    #[inline]
    pub fn set_enabled(&mut self, value: bool) {
        self.enabled = value;
    }

    #[inline]
    pub fn set_auto_link(&mut self, value: bool) {
        self.auto_link = value;
    }

    #[inline]
    pub fn set_search_paths(&mut self, value: Vec<std::path::PathBuf>) {
        self.search_paths = value;
    }

    #[inline]
    pub fn set_libraries(&mut self, value: Vec<String>) {
        self.libraries = value;
    }

    #[inline]
    pub fn set_arguments(&mut self, value: Vec<String>) {
        self.arguments = value;
    }

    #[inline]
    pub fn set_environment(&mut self, value: std::collections::BTreeMap<String, String>) {
        self.environment = value;
    }

    #[inline]
    pub fn set_rerun_if_changed(&mut self, value: Vec<std::path::PathBuf>) {
        self.rerun_if_changed = value;
    }

    #[inline]
    pub fn set_compilation_method(&mut self, value: Option<CompilationMethod>) {
        self.compilation_method = value;
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfilesConfiguration {
    pub dev: ProfileConfiguration,
    pub release: ProfileConfiguration,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ProfileConfiguration {
    pub optimization: String,
    pub debug: bool,
    #[serde(default)]
    pub compiler_args: Vec<String>,
    #[serde(default)]
    pub cc_args: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DependencyConfiguration {
    pub name: String,
    pub version: semver::Version,
    pub url: String,
    pub branch: String,
    pub directory: String,
}

#[derive(Debug)]
struct DependenciesBlock;

fn validate(root: &std::path::Path, manifest: &Manifest) -> Result<(), String> {
    if manifest.schema != 1 {
        return Err(format!(
            "Unsupported torio.yml schema '{}'. This Torio version supports schema 1.",
            manifest.schema
        ));
    }

    if manifest.build.get_compilation_method().is_none() {
        return Err(format!(
            "The project manifest is out of date: 'build.compilation-method' is missing.\nAdd it with 'aot' or 'jit'. Default manifest:\n\n{}",
            self::template(
                &manifest.project.name,
                &manifest.project.version,
                manifest.project.project_type,
            )
        ));
    }

    let name: &str = manifest.project.name.as_str();
    let valid_name: bool = !name.is_empty()
        && name.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == '-'
        });

    if !valid_name {
        return Err(format!("Invalid project name '{name}'."));
    }

    if manifest.sources.directory.is_absolute()
        || manifest
            .sources
            .directory
            .components()
            .any(|component| !matches!(component, std::path::Component::Normal(_)))
    {
        return Err(format!(
            "Source directory '{}' must be a relative path contained by the project.",
            manifest.sources.directory.display()
        ));
    }

    let root: std::path::PathBuf = root
        .canonicalize()
        .map_err(|error| format!("Cannot resolve project root '{}': {error}.", root.display()))?;
    let sources: std::path::PathBuf = root.join(&manifest.sources.directory);

    if !sources.is_dir() {
        return Err(format!(
            "The source directory '{}' does not exist.",
            sources.display()
        ));
    }

    let source_metadata: std::fs::Metadata = std::fs::symlink_metadata(&sources)
        .map_err(|error| format!("Cannot inspect '{}': {error}.", sources.display()))?;

    if source_metadata.file_type().is_symlink() {
        return Err(format!(
            "Source directory '{}' cannot be a symbolic link.",
            sources.display()
        ));
    }

    let canonical_sources: std::path::PathBuf = sources
        .canonicalize()
        .map_err(|error| format!("Cannot resolve '{}': {error}.", sources.display()))?;

    if !canonical_sources.starts_with(&root) {
        return Err(format!(
            "Source directory '{}' escapes the project root.",
            sources.display()
        ));
    }

    if let Some(library) = manifest.sources.lib.as_ref() {
        if library.as_os_str().is_empty()
            || library.is_absolute()
            || library
                .components()
                .any(|component| !matches!(component, std::path::Component::Normal(_)))
        {
            return Err(format!(
                "The 'sources.lib' entry '{}' must be a relative path inside the source directory.",
                library.display()
            ));
        }

        let extension: Option<&str> = library.extension().and_then(std::ffi::OsStr::to_str);

        if !matches!(extension, Some("thrust" | "tht" | "🐦")) {
            return Err(format!(
                "The 'sources.lib' entry '{}' must be a Thrust source file.",
                library.display()
            ));
        }

        let entry: std::path::PathBuf = canonical_sources.join(library);

        if !entry.is_file() {
            return Err(format!(
                "The 'sources.lib' entry '{}' does not exist in '{}'.",
                library.display(),
                manifest.sources.directory.display()
            ));
        }

        let entry_metadata: std::fs::Metadata = std::fs::symlink_metadata(&entry)
            .map_err(|error| format!("Cannot inspect '{}': {error}.", entry.display()))?;

        if entry_metadata.file_type().is_symlink() {
            return Err(format!(
                "The 'sources.lib' entry '{}' cannot be a symbolic link.",
                library.display()
            ));
        }

        let canonical_entry: std::path::PathBuf = entry
            .canonicalize()
            .map_err(|error| format!("Cannot resolve '{}': {error}.", entry.display()))?;

        if !canonical_entry.starts_with(&canonical_sources) {
            return Err(format!(
                "The 'sources.lib' entry '{}' escapes the source directory.",
                library.display()
            ));
        }
    }

    let linker: &str = manifest.linker.compiler.as_str();

    if !matches!(linker, "" | "auto" | "clang" | "gcc") {
        return Err(format!(
            "Invalid linker compiler '{linker}'. Expected auto, clang or gcc."
        ));
    }

    let compiler_arguments: Vec<String> = self::compiler_arguments(&manifest.compiler);
    let forbidden_compiler_flags: [&str; 6] =
        ["-o", "-output", "-L", "-l", "-no-executable", "-cc-args"];

    for argument in compiler_arguments {
        if forbidden_compiler_flags.contains(&argument.as_str()) {
            return Err(format!(
                "Compiler argument '{argument}' must be placed under linker.cc-args."
            ));
        }
    }

    for profile in [&manifest.profiles.dev, &manifest.profiles.release] {
        for argument in profile.compiler_args.iter() {
            if forbidden_compiler_flags.contains(&argument.as_str()) {
                return Err(format!(
                    "Profile compiler argument '{argument}' must be placed under the profile cc-args list."
                ));
            }
        }
    }

    if let Some(script) = manifest.build.get_script() {
        if script.as_os_str().is_empty()
            || script.is_absolute()
            || script
                .components()
                .any(|component| !matches!(component, std::path::Component::Normal(_)))
        {
            return Err(format!(
                "The 'build.script' entry '{}' must be a relative path inside the project.",
                script.display()
            ));
        }

        let extension: Option<&str> = script.extension().and_then(std::ffi::OsStr::to_str);

        if !matches!(extension, Some("thrust" | "tht" | "🐦")) {
            return Err(format!(
                "The 'build.script' entry '{}' must be a Thrust source file.",
                script.display()
            ));
        }

        let script_path: std::path::PathBuf = root.join(script);

        if !script_path.is_file() && script.as_path() != std::path::Path::new("build.thrust") {
            return Err(format!(
                "The 'build.script' entry '{}' does not exist.",
                script.display()
            ));
        }
    }

    for library in manifest.build.get_libraries().iter() {
        if library.is_empty() || library.starts_with('-') {
            return Err(format!(
                "The build library '{library}' must be a non-empty library name."
            ));
        }
    }

    for search_path in manifest.build.get_search_paths().iter() {
        if search_path.as_os_str().is_empty() {
            return Err("A 'build.search-paths' entry cannot be empty.".to_string());
        }
    }

    dependencies::validate_dependencies(&manifest.dependencies)?;

    Ok(())
}

pub fn write_dependencies(
    root: &std::path::Path,
    dependencies: &[DependencyConfiguration],
) -> Result<(), String> {
    let manifest_path: std::path::PathBuf = root.join("torio.yml");
    let content: String = std::fs::read_to_string(&manifest_path)
        .map_err(|error| format!("Cannot read '{}': {error}.", manifest_path.display()))?;
    let block: String = DependenciesBlock::render(dependencies);
    let updated: String = DependenciesBlock::splice(&content, &block);
    let _: Manifest = serde_yaml::from_str(&updated)
        .map_err(|error| format!("Cannot update '{}': {error}.", manifest_path.display()))?;
    let temporary: std::path::PathBuf = root.join("torio.yml.tmp");

    std::fs::write(&temporary, &updated)
        .map_err(|error| format!("Cannot write '{}': {error}.", temporary.display()))?;

    #[cfg(windows)]
    if manifest_path.exists() {
        std::fs::remove_file(&manifest_path)
            .map_err(|error| format!("Cannot replace '{}': {error}.", manifest_path.display()))?;
    }

    std::fs::rename(&temporary, &manifest_path)
        .map_err(|error| format!("Cannot update '{}': {error}.", manifest_path.display()))?;

    Ok(())
}

impl DependenciesBlock {
    fn render(dependencies: &[DependencyConfiguration]) -> String {
        if dependencies.is_empty() {
            return "dependencies: []\n".to_string();
        }

        let serialized: String = serde_yaml::to_string(dependencies).unwrap_or_default();
        let mut rendered: String = String::from("dependencies:\n");

        for line in serialized.lines() {
            rendered.push_str("  ");
            rendered.push_str(line);
            rendered.push('\n');
        }

        rendered
    }

    fn splice(content: &str, block: &str) -> String {
        let lines: Vec<&str> = content.lines().collect();
        let start: Option<usize> = lines
            .iter()
            .position(|line| line.starts_with("dependencies:"));

        let Some(start) = start else {
            let mut rendered: String = content.trim_end().to_string();

            rendered.push_str("\n\n");
            rendered.push_str(block);

            return rendered;
        };

        let mut end: usize = start + 1;

        while end < lines.len() && lines[end].starts_with(' ') {
            end += 1;
        }

        let mut rendered: String = String::new();

        for line in &lines[..start] {
            rendered.push_str(line);
            rendered.push('\n');
        }

        rendered.push_str(block);

        for line in &lines[end..] {
            rendered.push_str(line);
            rendered.push('\n');
        }

        rendered
    }
}

pub fn template(name: &str, version: &semver::Version, project_type: ProjectType) -> String {
    let project_type_name: &str = match project_type {
        ProjectType::Executable => "executable",
        ProjectType::Library => "library",
    };

    let sources_directory: &str = match project_type {
        ProjectType::Executable => "src",
        ProjectType::Library => "lib",
    };

    let sources_lib: String = match project_type {
        ProjectType::Executable => String::new(),
        ProjectType::Library => format!(
            "\n  lib: {} # Library entry file, relative to directory.",
            project_type.source_file_name(name)
        ),
    };

    format!(
        r#"# Torio project manifest.
schema: 1

project:
  name: {name}
  version: 0.1.0
  type: {project_type_name} # executable | library

toolchain:
  version: {version}
  # compiler-variant: release # release | stripped

sources:
  directory: {sources_directory}{sources_lib}

compiler:
  warnings: false
  general: [] # Example: ["-mode", "stable", "-abi", "system-v"]
  target: [] # Example: ["-target", "x86_64", "-cpu", "haswell"]
  optimization: [] # Example: ["--opt-passes", "-p{{instcombine,simplifycfg}}"]
  code-generation: [] # Example: ["-reloc-model", "pic", "-code-model", "small"]
  debug: [] # Example: ["-dbg", "-dbg-dwarf-version", "v5"]
  sanitizers: [] # Example: ["--sanitizer", "address"]
  diagnostics: [] # Example: ["--enable-ansi-color", "--export-compiler-errors"]
  emission: [] # Example: ["-emit", "llvm-ir"]
  experimental: [] # Example: ["-mode", "unstable"]
  extra-args: [] # Example: ["--disable-frame-pointer"]

linker:
  compiler: auto # auto | clang | gcc
  path: null # Example: "/usr/bin/clang"
  cc-args: [] # Example: ["-lm", "-lpthread", "-L/usr/local/lib"]

build:
  script: build.thrust
  enabled: true
  auto-link: true # Resolve libraries names to file paths automatically. Set false to pass -l<name> to the linker.
  compilation-method: jit # aot | jit
  search-paths: [] # Example: ["/usr/local/lib", "vendor/lib"]
  libraries: [] # Example: ["m", "ssl"]
  arguments: [] # Example: ["--release"]
  environment: {{}} # Example: {{"PKG_CONFIG_PATH": "/usr/lib/pkgconfig"}}
  rerun-if-changed: [] # Example: ["include/config.h"]

# Project configuration above is shared. Profiles only override build behavior.
profiles:
  dev:
    optimization: O0 # Example: O1, O2, O3, Oz
    debug: true
    compiler-args: [] # Example: ["-cpu", "haswell"]
    cc-args: [] # Example: ["-lm"]
  release:
    optimization: O3
    debug: false
    compiler-args: [] # Example: ["--disable-frame-pointer"]
    cc-args: [] # Example: ["-flto"]

# Remote dependencies on third-party libraries management. torio add writes this block.
# Note: torio and thrustc automatically links thrust files from thirdparty/, that is why Torio and torio.yml does not have
# local dependecies management. This section is only for remote management on thirdparty/
# dependencies:
#   - name: examplelib # Library name, read from its torio.yml.
#     version: 1.2.2 # Installed version; update and downgrade compare against it.
#     url: https://github.com/example-org/examplelib # Repository to clone: GitHub, GitLab or Codeberg.
#     branch: main # Branch that update follows; override it with --branch.
#     directory: examplelib
"#
    )
}

pub fn load() -> Result<(std::path::PathBuf, Manifest), String> {
    let current_directory: std::path::PathBuf = std::env::current_dir()
        .map_err(|error| format!("Cannot determine the current directory: {error}."))?;
    let mut candidate: std::path::PathBuf = current_directory;

    loop {
        let manifest_path: std::path::PathBuf = candidate.join("torio.yml");

        if manifest_path.is_file() {
            let manifest: Manifest = self::load_from(&candidate)?;

            return Ok((candidate, manifest));
        }

        if !candidate.pop() {
            break;
        }
    }

    Err("No 'torio.yml' was found in the current directory or its parents.".into())
}

pub fn load_from(root: &std::path::Path) -> Result<Manifest, String> {
    let manifest_path: std::path::PathBuf = root.join("torio.yml");

    if !manifest_path.is_file() {
        return Err(format!("No 'torio.yml' was found in '{}'.", root.display()));
    }

    let content: String = std::fs::read_to_string(&manifest_path)
        .map_err(|error| format!("Cannot read '{}': {error}.", manifest_path.display()))?;
    let manifest: Manifest = serde_yaml::from_str(&content).map_err(|error| {
        format!(
            "Invalid Torio manifest '{}': {error}.",
            manifest_path.display()
        )
    })?;

    self::validate(root, &manifest)?;

    Ok(manifest)
}

pub fn compiler_arguments(configuration: &CompilerConfiguration) -> Vec<String> {
    let mut arguments: Vec<String> = Vec::new();

    arguments.extend(configuration.general.iter().cloned());
    arguments.extend(configuration.target.iter().cloned());
    arguments.extend(configuration.optimization.iter().cloned());
    arguments.extend(configuration.code_generation.iter().cloned());
    arguments.extend(configuration.debug.iter().cloned());
    arguments.extend(configuration.sanitizers.iter().cloned());
    arguments.extend(configuration.diagnostics.iter().cloned());
    arguments.extend(configuration.emission.iter().cloned());
    arguments.extend(configuration.experimental.iter().cloned());
    arguments.extend(configuration.extra_args.iter().cloned());
    arguments
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dependencies;
    use crate::variant;

    #[test]
    fn constructs_toolchain_configuration() {
        let configuration: ToolchainConfiguration = ToolchainConfiguration::new(
            semver::Version::new(0, 2, 4),
            Some(variant::CompilerVariant::Stripped),
        );

        assert_eq!(configuration.version, semver::Version::new(0, 2, 4));
        assert_eq!(
            configuration.get_compiler_variant(),
            Some(variant::CompilerVariant::Stripped)
        );
    }

    #[test]
    fn parses_stripped_compiler_variant() {
        let configuration: ToolchainConfiguration =
            serde_yaml::from_str("version: 0.2.4\ncompiler-variant: stripped\n").unwrap();

        assert_eq!(
            configuration.get_compiler_variant(),
            Some(variant::CompilerVariant::Stripped)
        );
    }

    #[test]
    fn defaults_compiler_variant_to_none() {
        let configuration: ToolchainConfiguration =
            serde_yaml::from_str("version: 0.2.4\n").unwrap();

        assert_eq!(configuration.get_compiler_variant(), None);
    }

    #[test]
    fn sets_compiler_variant() {
        let mut configuration: ToolchainConfiguration =
            serde_yaml::from_str("version: 0.2.4\n").unwrap();

        configuration.set_compiler_variant(Some(variant::CompilerVariant::Release));

        assert_eq!(
            configuration.get_compiler_variant(),
            Some(variant::CompilerVariant::Release)
        );

        *configuration.get_compiler_variant_mut() = Some(variant::CompilerVariant::Stripped);

        assert_eq!(
            configuration.get_compiler_variant(),
            Some(variant::CompilerVariant::Stripped)
        );
    }

    #[test]
    fn renders_dependencies_into_a_template() {
        let template: String = template(
            "app",
            &semver::Version::new(0, 2, 7),
            ProjectType::Executable,
        );
        let dependencies: Vec<DependencyConfiguration> = vec![DependencyConfiguration {
            name: "examplelib".into(),
            version: semver::Version::new(1, 2, 2),
            url: "https://github.com/example-org/examplelib".into(),
            branch: "main".into(),
            directory: "examplelib".into(),
        }];
        let block: String = DependenciesBlock::render(&dependencies);
        let updated: String = DependenciesBlock::splice(&template, &block);
        let manifest: Manifest = serde_yaml::from_str(&updated).unwrap();

        assert_eq!(manifest.dependencies.len(), 1);
        assert_eq!(manifest.dependencies[0].name, "examplelib");
        assert_eq!(
            manifest.dependencies[0].version,
            semver::Version::new(1, 2, 2)
        );
        assert_eq!(updated.matches("\ndependencies:").count(), 1);
    }

    #[test]
    fn replaces_an_existing_dependencies_block() {
        let template: String = template(
            "app",
            &semver::Version::new(0, 2, 7),
            ProjectType::Executable,
        );
        let first: String = DependenciesBlock::render(&[DependencyConfiguration {
            name: "examplelib".into(),
            version: semver::Version::new(1, 2, 2),
            url: "https://github.com/example-org/examplelib".into(),
            branch: "main".into(),
            directory: "examplelib".into(),
        }]);
        let updated: String = DependenciesBlock::splice(&template, &first);
        let second: String = DependenciesBlock::render(&[
            DependencyConfiguration {
                name: "examplelib".into(),
                version: semver::Version::new(1, 3, 0),
                url: "https://github.com/example-org/examplelib".into(),
                branch: "main".into(),
                directory: "examplelib".into(),
            },
            DependencyConfiguration {
                name: "examplelib".into(),
                version: semver::Version::new(1, 2, 2),
                url: "https://codeberg.org/example-org/examplelib".into(),
                branch: "main".into(),
                directory: "examplelib-3f2a9c1d".into(),
            },
        ]);
        let replaced: String = DependenciesBlock::splice(&updated, &second);
        let manifest: Manifest = serde_yaml::from_str(&replaced).unwrap();

        assert_eq!(manifest.dependencies.len(), 2);
        assert_eq!(manifest.dependencies[1].directory, "examplelib-3f2a9c1d");
        assert_eq!(replaced.matches("\ndependencies:").count(), 1);
    }

    #[test]
    fn clears_the_dependencies_block() {
        let template: String = template(
            "app",
            &semver::Version::new(0, 2, 7),
            ProjectType::Executable,
        );
        let block: String = DependenciesBlock::render(&[DependencyConfiguration {
            name: "examplelib".into(),
            version: semver::Version::new(1, 2, 2),
            url: "https://github.com/example-org/examplelib".into(),
            branch: "main".into(),
            directory: "examplelib".into(),
        }]);
        let updated: String = DependenciesBlock::splice(&template, &block);
        let cleared: String = DependenciesBlock::splice(&updated, "dependencies: []\n");
        let manifest: Manifest = serde_yaml::from_str(&cleared).unwrap();

        assert!(manifest.dependencies.is_empty());
        assert!(cleared.contains("dependencies: []"));
        assert_eq!(cleared.matches("\ndependencies:").count(), 1);
    }

    #[test]
    fn rejects_dependency_directory_escape() {
        let dependencies: Vec<DependencyConfiguration> = vec![DependencyConfiguration {
            name: "examplelib".into(),
            version: semver::Version::new(1, 2, 2),
            url: "https://github.com/example-org/examplelib".into(),
            branch: "main".into(),
            directory: "../examplelib".into(),
        }];

        assert!(dependencies::validate_dependencies(&dependencies).is_err());
    }

    #[test]
    fn rejects_duplicate_dependency_directories() {
        let dependencies: Vec<DependencyConfiguration> = vec![
            DependencyConfiguration {
                name: "examplelib".into(),
                version: semver::Version::new(1, 2, 2),
                url: "https://github.com/example-org/examplelib".into(),
                branch: "main".into(),
                directory: "examplelib".into(),
            },
            DependencyConfiguration {
                name: "otherlib".into(),
                version: semver::Version::new(2, 0, 0),
                url: "https://codeberg.org/example-org/otherlib".into(),
                branch: "main".into(),
                directory: "examplelib".into(),
            },
        ];

        assert!(dependencies::validate_dependencies(&dependencies).is_err());
    }

    #[test]
    fn loads_a_manifest_from_a_specific_root() {
        let unique: u128 = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root: std::path::PathBuf = std::env::temp_dir().join(format!("torio-config-{unique}"));

        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(
            root.join("torio.yml"),
            template(
                "app",
                &semver::Version::new(0, 2, 7),
                ProjectType::Executable,
            ),
        )
        .unwrap();

        let manifest: Manifest = load_from(&root).unwrap();

        assert_eq!(manifest.project.name, "app");
        assert!(manifest.dependencies.is_empty());

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn names_source_files_after_the_project() {
        assert_eq!(
            ProjectType::Library.source_file_name("mathVec3D"),
            "mathVec3D.thrust"
        );
        assert_eq!(
            ProjectType::Executable.source_file_name("app"),
            "main.thrust"
        );
    }

    #[test]
    fn library_template_declares_the_entry_file() {
        let library_template: String = template(
            "mathVec3D",
            &semver::Version::new(0, 2, 7),
            ProjectType::Library,
        );
        let library_manifest: Manifest = serde_yaml::from_str(&library_template).unwrap();

        assert_eq!(
            library_manifest.sources.lib,
            Some(std::path::PathBuf::from("mathVec3D.thrust"))
        );
        assert!(library_template.contains("lib: mathVec3D.thrust"));

        let executable_template: String = template(
            "app",
            &semver::Version::new(0, 2, 7),
            ProjectType::Executable,
        );
        let executable_manifest: Manifest = serde_yaml::from_str(&executable_template).unwrap();

        assert_eq!(executable_manifest.sources.lib, None);
    }

    #[test]
    fn loads_library_manifests_with_and_without_the_entry() {
        let unique: u128 = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root: std::path::PathBuf = std::env::temp_dir().join(format!("torio-library-{unique}"));
        let manifest_content = |lib_line: &str| {
            format!(
                r#"schema: 1
project:
  name: mathVec3D
  version: 0.1.0
  type: library
toolchain:
  version: 0.2.7
sources:
  directory: lib
{lib_line}
compiler:
  warnings: false
linker:
  compiler: auto
build:
  compilation-method: jit
profiles:
  dev:
    optimization: O0
    debug: true
  release:
    optimization: O3
    debug: false
"#
            )
        };

        std::fs::create_dir_all(root.join("lib")).unwrap();
        std::fs::write(
            root.join("lib").join("mathVec3D.thrust"),
            "fn f() s32 @public { return 0; }\n",
        )
        .unwrap();
        std::fs::write(
            root.join("torio.yml"),
            manifest_content("  lib: mathVec3D.thrust"),
        )
        .unwrap();

        let manifest: Manifest = load_from(&root).unwrap();

        assert_eq!(
            manifest.sources.lib,
            Some(std::path::PathBuf::from("mathVec3D.thrust"))
        );

        std::fs::write(root.join("torio.yml"), manifest_content("")).unwrap();

        let legacy: Manifest = load_from(&root).unwrap();

        assert_eq!(legacy.sources.lib, None);

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_invalid_library_entries() {
        let unique: u128 = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root: std::path::PathBuf =
            std::env::temp_dir().join(format!("torio-library-invalid-{unique}"));
        let manifest_content = |lib_line: &str| {
            format!(
                r#"schema: 1
project:
  name: mathVec3D
  version: 0.1.0
  type: library
toolchain:
  version: 0.2.7
sources:
  directory: lib
{lib_line}
compiler:
  warnings: false
linker:
  compiler: auto
build:
  compilation-method: jit
profiles:
  dev:
    optimization: O0
    debug: true
  release:
    optimization: O3
    debug: false
"#
            )
        };

        std::fs::create_dir_all(root.join("lib")).unwrap();
        std::fs::write(root.join("lib").join("entry.rs"), "fn f() {}\n").unwrap();

        for lib_line in [
            "  lib: missing.thrust",
            "  lib: ../escape.thrust",
            "  lib: entry.rs",
            "  lib: sub/../../escape.thrust",
        ] {
            std::fs::write(root.join("torio.yml"), manifest_content(lib_line)).unwrap();

            assert!(load_from(&root).is_err(), "{lib_line}");
        }

        std::fs::remove_dir_all(root).unwrap();
    }
}
