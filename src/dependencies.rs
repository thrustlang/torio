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

use isahc::{config::RedirectPolicy, prelude::*};
use serde::Deserialize;

use crate::config;

pub const DEFAULT_BRANCHES: [&str; 2] = ["master", "main"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RemoteHost {
    GitHub,
    GitLab,
    Codeberg,
    Unknown,
}

#[derive(Clone, Debug)]
pub struct RemoteSource {
    clone_url: String,
    normalized_url: String,
    host: RemoteHost,
    owner: String,
    repository: String,
}

#[derive(Debug, Deserialize)]
struct RemoteProject {
    name: String,
    version: semver::Version,
    #[serde(rename = "type")]
    project_type: config::ProjectType,
}

#[derive(Debug, Deserialize)]
pub struct RemoteManifest {
    project: RemoteProject,
}

#[derive(Debug)]
pub struct Workspace {
    path: std::path::PathBuf,
}

#[derive(Debug)]
pub struct Git;

#[derive(Debug, Default)]
pub struct DependencySync {
    replace: Vec<std::path::PathBuf>,
    add: Vec<std::path::PathBuf>,
    delete: Vec<std::path::PathBuf>,
}

#[derive(Debug)]
pub struct InstalledDependency {
    directory: String,
    root: std::path::PathBuf,
    manifest: config::Manifest,
}

impl InstalledDependency {
    #[inline]
    pub fn new(
        directory: String,
        root: std::path::PathBuf,
        manifest: config::Manifest,
    ) -> Self {
        Self {
            directory,
            root,
            manifest,
        }
    }
}

impl InstalledDependency {
    #[inline]
    pub fn get_directory(&self) -> &str {
        &self.directory
    }

    #[inline]
    pub fn get_root(&self) -> &std::path::PathBuf {
        &self.root
    }

    #[inline]
    pub fn get_manifest(&self) -> &config::Manifest {
        &self.manifest
    }
}

impl RemoteSource {
    pub fn parse(url: &str) -> Result<Self, String> {
        let trimmed: &str = url.trim();

        let candidate: String = if let Some(rest) = trimmed.strip_prefix("git@") {
            match rest.split_once(':') {
                Some((host, path)) => format!("https://{host}/{path}"),
                None => {
                    return Err(format!(
                        "Invalid repository URL '{trimmed}'. Expected git@host:owner/repository."
                    ));
                }
            }
        } else if trimmed.starts_with("ssh://") {
            let rest: &str = trimmed.trim_start_matches("ssh://");
            let rest: &str = rest.strip_prefix("git@").unwrap_or(rest);

            format!("https://{rest}")
        } else if trimmed.starts_with("https://")
            || trimmed.starts_with("http://")
            || trimmed.starts_with("git://")
        {
            trimmed.to_string()
        } else {
            return Err(format!(
                "Invalid repository URL '{trimmed}'. Use an https, ssh or git URL."
            ));
        };

        let parsed: url::Url = url::Url::parse(&candidate)
            .map_err(|error| format!("Invalid repository URL '{trimmed}': {error}."))?;
        let host: String = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
        let host: &str = host.strip_prefix("www.").unwrap_or(&host);
        let path: &str = parsed.path().trim_matches('/');
        let path: &str = path.strip_suffix(".git").unwrap_or(path);
        let segments: Vec<&str> = path
            .split('/')
            .filter(|segment| !segment.is_empty())
            .collect();

        let remote_host: RemoteHost = match host {
            "github.com" => RemoteHost::GitHub,
            "gitlab.com" => RemoteHost::GitLab,
            "codeberg.org" => RemoteHost::Codeberg,
            _ => RemoteHost::Unknown,
        };

        let known_host: bool = remote_host != RemoteHost::Unknown;

        if segments.is_empty() || (known_host && segments.len() < 2) {
            return Err(format!(
                "Invalid repository URL '{trimmed}'. Expected an owner and a repository."
            ));
        }

        let repository: String = segments.last().copied().unwrap_or_default().to_string();

        let owner: String = segments[..segments.len() - 1].join("/");

        let port: String = parsed
            .port()
            .map(|port| format!(":{port}"))
            .unwrap_or_default();

        let normalized_url: String = if known_host {
            format!("https://{host}/{owner}/{repository}")
        } else {
            format!("https://{host}{port}/{path}")
        };

        Ok(Self {
            clone_url: trimmed.to_string(),
            normalized_url,
            host: remote_host,
            owner,
            repository,
        })
    }
}

impl RemoteSource {
    #[inline]
    pub fn get_clone_url(&self) -> &str {
        &self.clone_url
    }

    #[inline]
    pub fn get_normalized_url(&self) -> &str {
        &self.normalized_url
    }
}

impl RemoteSource {
    #[inline]
    pub fn fetch_manifest(&self, branch: &str) -> Result<Option<RemoteManifest>, String> {
        let Some(raw_url) = self.get_raw_manifest_url(branch) else {
            return Ok(None);
        };

        RemoteManifest::fetch(&raw_url)
    }

    #[inline]
    pub fn hash(&self) -> String {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;

        for byte in self.normalized_url.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }

        let short: u32 = ((hash >> 32) ^ hash) as u32;

        format!("{short:08x}")
    }

    fn get_raw_manifest_url(&self, branch: &str) -> Option<String> {
        match self.host {
            RemoteHost::GitHub => Some(format!(
                "https://raw.githubusercontent.com/{}/{}/{branch}/torio.yml",
                self.owner, self.repository
            )),
            RemoteHost::GitLab => Some(format!(
                "https://gitlab.com/{}/{}/-/raw/{branch}/torio.yml",
                self.owner, self.repository
            )),
            RemoteHost::Codeberg => Some(format!(
                "https://codeberg.org/{}/{}/raw/branch/{branch}/torio.yml",
                self.owner, self.repository
            )),
            RemoteHost::Unknown => None,
        }
    }
}

impl RemoteManifest {
    fn fetch(url: &str) -> Result<Option<Self>, String> {
        let request = isahc::Request::get(url)
            .header("User-Agent", format!("torio/{}", env!("CARGO_PKG_VERSION")))
            .redirect_policy(RedirectPolicy::Limit(10))
            .body(())
            .map_err(|error| format!("Cannot create a request for '{url}': {error}."))?;
        let mut response: isahc::Response<isahc::Body> = request
            .send()
            .map_err(|error| format!("Cannot read '{url}': {error}."))?;

        if response.status() == 404 {
            return Ok(None);
        }

        if !response.status().is_success() {
            return Err(format!("Cannot read '{url}': HTTP {}.", response.status()));
        }

        let content: String = response
            .text()
            .map_err(|error| format!("Cannot read '{url}': {error}."))?;
        let manifest: Self = serde_yaml::from_str(&content)
            .map_err(|error| format!("Invalid torio.yml at '{url}': {error}."))?;

        Ok(Some(manifest))
    }
}

impl RemoteManifest {
    #[inline]
    pub fn get_name(&self) -> &str {
        &self.project.name
    }

    #[inline]
    pub fn get_version(&self) -> &semver::Version {
        &self.project.version
    }

    #[inline]
    pub fn get_project_type(&self) -> config::ProjectType {
        self.project.project_type
    }
}

impl Workspace {
    pub fn create(thirdparty: &std::path::Path, label: &str) -> Result<Self, String> {
        let path: std::path::PathBuf = thirdparty.join(format!(".{label}-{}", std::process::id()));

        if path.exists() {
            std::fs::remove_dir_all(&path)
                .map_err(|error| format!("Cannot replace '{}': {error}.", path.display()))?;
        }

        std::fs::create_dir_all(&path)
            .map_err(|error| format!("Cannot create '{}': {error}.", path.display()))?;

        Ok(Self { path })
    }

    pub fn reset(&mut self) -> Result<(), String> {
        std::fs::remove_dir_all(&self.path)
            .map_err(|error| format!("Cannot clear '{}': {error}.", self.path.display()))?;
        std::fs::create_dir_all(&self.path)
            .map_err(|error| format!("Cannot create '{}': {error}.", self.path.display()))?;

        Ok(())
    }
}

impl Workspace {
    #[inline]
    pub fn get_path(&self) -> &std::path::Path {
        &self.path
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

impl Git {
    pub fn ensure_available() -> Result<(), String> {
        let status: std::io::Result<std::process::ExitStatus> = std::process::Command::new("git")
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();

        match status {
            Ok(status) if status.success() => Ok(()),
            Ok(_) => Err("Cannot execute 'git --version'.".to_string()),
            Err(error) => Err(format!(
                "Cannot execute 'git': {error}. Install Git and try again."
            )),
        }
    }

    pub fn clone(
        source: &str,
        branch: Option<&str>,
        destination: &std::path::Path,
    ) -> Result<(), String> {
        let mut command: std::process::Command = std::process::Command::new("git");

        command
            .arg("clone")
            .arg("--depth")
            .arg("1")
            .arg("--no-tags");

        if let Some(branch) = branch {
            command.arg("--branch").arg(branch);
        }

        command
            .arg("--")
            .arg(source)
            .arg(destination)
            .env("GIT_TERMINAL_PROMPT", "0");

        let output: std::process::Output = command.output().map_err(|error| {
            format!("Cannot execute 'git': {error}. Install Git and try again.")
        })?;

        if output.status.success() {
            return Ok(());
        }

        let stderr: String = String::from_utf8_lossy(&output.stderr).trim().to_string();

        if stderr.is_empty() {
            return Err(format!("git clone failed with status {}.", output.status));
        }

        Err(format!("Cannot clone '{source}': {stderr}"))
    }

    pub fn current_branch(directory: &std::path::Path) -> Result<String, String> {
        let output: std::process::Output = std::process::Command::new("git")
            .arg("-C")
            .arg(directory)
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .output()
            .map_err(|error| format!("Cannot execute 'git': {error}."))?;

        if !output.status.success() {
            return Err(format!(
                "Cannot determine the default branch of '{}'.",
                directory.display()
            ));
        }

        let branch: String = String::from_utf8_lossy(&output.stdout).trim().to_string();

        if branch.is_empty() || branch == "HEAD" {
            return Err(format!(
                "Cannot determine the default branch of '{}'.",
                directory.display()
            ));
        }

        Ok(branch)
    }

    pub fn discard_history(directory: &std::path::Path) -> Result<(), String> {
        let history: std::path::PathBuf = directory.join(".git");

        if history.exists() {
            std::fs::remove_dir_all(&history)
                .map_err(|error| format!("Cannot remove '{}': {error}.", history.display()))?;
        }

        Ok(())
    }
}

impl DependencySync {
    pub fn between(installed: &std::path::Path, source: &std::path::Path) -> Result<Self, String> {
        let mut installed_files: Vec<std::path::PathBuf> = Vec::new();
        let mut source_files: Vec<std::path::PathBuf> = Vec::new();

        Self::collect_files(installed, installed, &mut installed_files)?;
        Self::collect_files(source, source, &mut source_files)?;

        let mut plan: Self = Self::default();

        for relative in source_files.iter() {
            let origin: std::path::PathBuf = source.join(relative);
            let destination: std::path::PathBuf = installed.join(relative);

            if destination.is_file() {
                let origin_bytes: Vec<u8> = std::fs::read(&origin)
                    .map_err(|error| format!("Cannot read '{}': {error}.", origin.display()))?;
                let destination_bytes: Vec<u8> = std::fs::read(&destination).map_err(|error| {
                    format!("Cannot read '{}': {error}.", destination.display())
                })?;

                if origin_bytes != destination_bytes {
                    plan.replace.push(relative.clone());
                }
            } else {
                plan.add.push(relative.clone());
            }
        }

        for relative in installed_files.iter() {
            if !source.join(relative).is_file() {
                plan.delete.push(relative.clone());
            }
        }

        plan.replace.sort();
        plan.add.sort();
        plan.delete.sort();

        Ok(plan)
    }
}

impl DependencySync {
    fn collect_files(
        root: &std::path::Path,
        directory: &std::path::Path,
        files: &mut Vec<std::path::PathBuf>,
    ) -> Result<(), String> {
        let entries: std::fs::ReadDir = std::fs::read_dir(directory)
            .map_err(|error| format!("Cannot read '{}': {error}.", directory.display()))?;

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
                    "Symbolic links are not supported in third-party libraries: '{}'.",
                    path.display()
                ));
            }

            if file_type.is_dir() {
                if entry.file_name().to_string_lossy() != ".git" {
                    Self::collect_files(root, &path, files)?;
                }
            } else if file_type.is_file() {
                files.push(path.strip_prefix(root).unwrap_or(&path).to_path_buf());
            }
        }

        Ok(())
    }
}

impl DependencySync {
    #[inline]
    pub fn get_replace_count(&self) -> usize {
        self.replace.len()
    }

    #[inline]
    pub fn get_add_count(&self) -> usize {
        self.add.len()
    }

    #[inline]
    pub fn get_delete_count(&self) -> usize {
        self.delete.len()
    }
}

impl DependencySync {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.replace.is_empty() && self.add.is_empty() && self.delete.is_empty()
    }
}

impl DependencySync {
    pub fn apply(
        &self,
        installed: &std::path::Path,
        source: &std::path::Path,
    ) -> Result<(), String> {
        let mut writes: Vec<&std::path::PathBuf> = Vec::new();

        writes.extend(self.replace.iter());
        writes.extend(self.add.iter());

        for relative in writes {
            let origin: std::path::PathBuf = source.join(relative);
            let destination: std::path::PathBuf = installed.join(relative);

            if let Some(parent) = destination.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| format!("Cannot create '{}': {error}.", parent.display()))?;
            }

            std::fs::copy(&origin, &destination).map_err(|error| {
                format!(
                    "Cannot copy '{}' to '{}': {error}.",
                    origin.display(),
                    destination.display()
                )
            })?;
        }

        for relative in self.delete.iter() {
            let destination: std::path::PathBuf = installed.join(relative);

            if destination.exists() {
                std::fs::remove_file(&destination).map_err(|error| {
                    format!("Cannot remove '{}': {error}.", destination.display())
                })?;
            }
        }

        Self::remove_empty_directories(installed)?;

        Ok(())
    }

    fn remove_empty_directories(directory: &std::path::Path) -> Result<(), String> {
        let entries: std::fs::ReadDir = std::fs::read_dir(directory)
            .map_err(|error| format!("Cannot read '{}': {error}.", directory.display()))?;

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

            if file_type.is_dir() {
                Self::remove_empty_directories(&path)?;

                if std::fs::read_dir(&path)
                    .map_err(|error| format!("Cannot read '{}': {error}.", path.display()))?
                    .next()
                    .is_none()
                {
                    std::fs::remove_dir(&path)
                        .map_err(|error| format!("Cannot remove '{}': {error}.", path.display()))?;
                }
            }
        }

        Ok(())
    }
}

pub fn resolve_installed(
    project_root: &std::path::Path,
    dependencies: &[config::DependencyConfiguration],
) -> Result<Vec<InstalledDependency>, String> {
    let thirdparty: std::path::PathBuf = project_root.join("thirdparty");

    dependencies
        .iter()
        .map(|dependency| {
            let root: std::path::PathBuf = thirdparty.join(&dependency.directory);
            let metadata: std::fs::Metadata =
                std::fs::symlink_metadata(&root).map_err(|error| {
                    format!(
                        "Dependency '{}' is not installed at '{}': {error}.",
                        dependency.name,
                        root.display()
                    )
                })?;

            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(format!(
                    "Dependency '{}' at '{}' must be a real directory inside thirdparty.",
                    dependency.name,
                    root.display()
                ));
            }

            let manifest: config::Manifest =
                config::load_from(&root).map_err(|error| {
                    format!(
                        "Invalid manifest for dependency '{}': {error}",
                        dependency.name
                    )
                })?;

            if manifest.project.project_type != config::ProjectType::Library {
                return Err(format!(
                    "Dependency '{}' must declare type 'library'.",
                    dependency.name
                ));
            }

            if manifest.project.name != dependency.name {
                return Err(format!(
                    "Dependency '{}' declares '{}' in its torio.yml.",
                    dependency.name, manifest.project.name
                ));
            }

            if manifest.project.version != dependency.version {
                return Err(format!(
                    "Dependency '{}' is recorded as v{}, but its torio.yml declares v{}.",
                    dependency.name, dependency.version, manifest.project.version
                ));
            }

            Ok(InstalledDependency::new(
                dependency.directory.clone(),
                root,
                manifest,
            ))
        })
        .collect()
}

pub fn validate_dependencies(
    dependencies: &[config::DependencyConfiguration],
) -> Result<(), String> {
    for dependency in dependencies {
        let name: &str = dependency.name.as_str();
        let valid_name: bool = !name.is_empty()
            && name.chars().all(|character| {
                character.is_ascii_alphanumeric() || character == '_' || character == '-'
            });

        if !valid_name {
            return Err(format!("Invalid dependency name '{name}'."));
        }

        let directory: &std::path::Path = std::path::Path::new(&dependency.directory);

        if dependency.directory.is_empty()
            || directory.is_absolute()
            || directory
                .components()
                .any(|component| !matches!(component, std::path::Component::Normal(_)))
        {
            return Err(format!(
                "Dependency directory '{}' must be a single folder inside thirdparty.",
                dependency.directory
            ));
        }

        if dependency.url.trim().is_empty() || dependency.url.trim_start().starts_with('-') {
            return Err(format!("Invalid dependency URL '{}'.", dependency.url));
        }

        let branch: &str = dependency.branch.as_str();
        let valid_branch: bool = !branch.is_empty()
            && !branch.starts_with('-')
            && !branch.chars().any(char::is_whitespace);

        if !valid_branch {
            return Err(format!("Invalid dependency branch '{branch}'."));
        }
    }

    let mut directories: Vec<String> = dependencies
        .iter()
        .map(|dependency| dependency.directory.to_string())
        .collect();

    if cfg!(windows) {
        directories = directories
            .iter()
            .map(|directory| directory.to_lowercase())
            .collect();
    }

    directories.sort();

    if let Some(pair) = directories.windows(2).find(|pair| pair[0] == pair[1]) {
        return Err(format!(
            "Dependency directory '{}' is used more than once.",
            pair[0]
        ));
    }

    let mut sources: Vec<String> = dependencies
        .iter()
        .map(|dependency| format!("{}\n{}", dependency.name, dependency.url))
        .collect();

    sources.sort();

    if let Some(pair) = sources.windows(2).find(|pair| pair[0] == pair[1]) {
        let (name, url) = pair[0].split_once('\n').unwrap_or((pair[0].as_str(), ""));

        return Err(format!(
            "Dependency '{name}' from '{url}' is listed more than once."
        ));
    }

    Ok(())
}

pub fn reject_symbolic_links(root: &std::path::Path) -> Result<(), String> {
    let entries: std::fs::ReadDir = std::fs::read_dir(root)
        .map_err(|error| format!("Cannot read '{}': {error}.", root.display()))?;

    for entry in entries {
        let entry: std::fs::DirEntry = entry
            .map_err(|error| format!("Cannot read an entry from '{}': {error}.", root.display()))?;
        let path: std::path::PathBuf = entry.path();
        let file_type: std::fs::FileType = entry
            .file_type()
            .map_err(|error| format!("Cannot inspect '{}': {error}.", path.display()))?;

        if file_type.is_symlink() {
            return Err(format!(
                "Symbolic links are not supported in third-party libraries: '{}'.",
                path.display()
            ));
        }

        if file_type.is_dir() {
            self::reject_symbolic_links(&path)?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_repository_urls() {
        let github: RemoteSource =
            RemoteSource::parse("https://github.com/example-org/examplelib.git").unwrap();

        assert_eq!(
            github.get_normalized_url(),
            "https://github.com/example-org/examplelib"
        );
        assert_eq!(
            github.get_raw_manifest_url("main").unwrap(),
            "https://raw.githubusercontent.com/example-org/examplelib/main/torio.yml"
        );

        let gitlab: RemoteSource =
            RemoteSource::parse("git@gitlab.com:example-org/examplelib.git").unwrap();

        assert_eq!(
            gitlab.get_raw_manifest_url("main").unwrap(),
            "https://gitlab.com/example-org/examplelib/-/raw/main/torio.yml"
        );

        let codeberg: RemoteSource =
            RemoteSource::parse("ssh://git@codeberg.org/example-org/examplelib").unwrap();

        assert_eq!(
            codeberg.get_raw_manifest_url("main").unwrap(),
            "https://codeberg.org/example-org/examplelib/raw/branch/main/torio.yml"
        );

        let unknown: RemoteSource =
            RemoteSource::parse("https://git.example.com/example-org/examplelib").unwrap();

        assert!(unknown.get_raw_manifest_url("main").is_none());
    }

    #[test]
    fn accepts_unknown_hosts_with_a_single_path_segment() {
        let local: RemoteSource = RemoteSource::parse("http://127.0.0.1:8931/testlib.git").unwrap();

        assert_eq!(local.get_normalized_url(), "https://127.0.0.1:8931/testlib");
        assert!(local.get_raw_manifest_url("main").is_none());

        let daemon: RemoteSource = RemoteSource::parse("git://127.0.0.1:9418/testlib").unwrap();

        assert!(daemon.get_raw_manifest_url("main").is_none());
    }

    #[test]
    fn rejects_invalid_repository_urls() {
        assert!(RemoteSource::parse("examplelib").is_err());
        assert!(RemoteSource::parse("-o").is_err());
        assert!(RemoteSource::parse("https://github.com/example-org").is_err());
    }

    #[test]
    fn hashs_normalized_urls() {
        let left: RemoteSource =
            RemoteSource::parse("https://github.com/example-org/examplelib.git").unwrap();
        let right: RemoteSource =
            RemoteSource::parse("https://github.com/example-org/examplelib/").unwrap();
        let other: RemoteSource =
            RemoteSource::parse("https://github.com/example-org/otherlib").unwrap();

        assert_eq!(left.hash(), right.hash());
        assert_eq!(left.hash().len(), 8);
        assert_ne!(left.hash(), other.hash());
    }

    #[test]
    fn plans_added_replaced_and_deleted_files() {
        let unique: u128 = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base: std::path::PathBuf = std::env::temp_dir().join(format!("torio-mirror-{unique}"));
        let installed: std::path::PathBuf = base.join("installed");
        let source: std::path::PathBuf = base.join("source");

        std::fs::create_dir_all(&installed).unwrap();
        std::fs::create_dir_all(source.join("new")).unwrap();
        std::fs::write(installed.join("same.txt"), "same").unwrap();
        std::fs::write(installed.join("changed.txt"), "old").unwrap();
        std::fs::write(installed.join("gone.txt"), "gone").unwrap();
        std::fs::write(source.join("same.txt"), "same").unwrap();
        std::fs::write(source.join("changed.txt"), "new").unwrap();
        std::fs::write(source.join("new").join("deep.txt"), "deep").unwrap();

        let plan: DependencySync = DependencySync::between(&installed, &source).unwrap();

        assert_eq!(plan.get_replace_count(), 1);
        assert_eq!(plan.get_add_count(), 1);
        assert_eq!(plan.get_delete_count(), 1);

        plan.apply(&installed, &source).unwrap();

        assert_eq!(
            std::fs::read_to_string(installed.join("changed.txt")).unwrap(),
            "new"
        );
        assert!(installed.join("new").join("deep.txt").is_file());
        assert!(!installed.join("gone.txt").exists());

        std::fs::remove_dir_all(base).unwrap();
    }
}
