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

use crate::{config, dependencies};

pub fn downgrade(
    name: &str,
    requested_version: &str,
    requested_branch: Option<&str>,
) -> Result<(), String> {
    let (project_root, mut manifest): (std::path::PathBuf, config::Manifest) = config::load()?;

    let thirdparty: std::path::PathBuf = self::create_third_party_folder(&project_root)?;
    let version: semver::Version =
        semver::Version::parse(requested_version.trim_start_matches('v'))
            .map_err(|error| format!("Invalid version '{requested_version}': {error}."))?;

    let index: usize = self::select_dependency_index(&manifest, name)?;
    let entry: config::DependencyConfiguration = manifest.dependencies[index].clone();

    if version >= entry.version {
        return Err(format!(
            "v{version} is not older than the installed v{}.",
            entry.version
        ));
    }

    dependencies::Git::ensure_available()?;

    let source: dependencies::RemoteSource = dependencies::RemoteSource::parse(&entry.url)?;
    let candidates: Vec<String> = match requested_branch {
        Some(branch) => vec![branch.to_string()],
        None => {
            let mut candidates: Vec<String> = vec![format!("v{version}"), version.to_string()];

            for branch in dependencies::DEFAULT_BRANCHES.iter() {
                if !candidates
                    .iter()
                    .any(|candidate| candidate.as_str() == *branch)
                {
                    candidates.push((*branch).to_string());
                }
            }

            candidates
        }
    };

    let mut workspace: dependencies::Workspace =
        dependencies::Workspace::create(&thirdparty, "downgrade")?;
    let mut resolved: Option<(String, config::Manifest)> = None;

    for candidate in candidates.iter() {
        if resolved.is_none() {
            if let Ok(Some(remote)) = source.fetch_manifest(candidate) {
                if remote.get_project_type() == config::ProjectType::Library
                    && remote.get_version() == &version
                {
                    resolved = Some(self::clone_branch(
                        &source,
                        Some(candidate),
                        &mut workspace,
                    )?);
                }
            }
        }
    }

    for candidate in candidates.iter() {
        if resolved.is_none() {
            workspace.reset()?;

            if dependencies::Git::clone(
                source.get_clone_url(),
                Some(candidate),
                workspace.get_path(),
            )
            .is_ok()
            {
                let package: config::Manifest = config::load_from(workspace.get_path())?;

                if package.project.project_type == config::ProjectType::Library
                    && package.project.version == version
                {
                    resolved = Some((candidate.clone(), package));
                }
            }
        }
    }

    let (branch, package): (String, config::Manifest) = resolved.ok_or_else(|| {
        format!(
            "No branch publishes version v{version} for '{}'. Tried: {}.",
            source.get_clone_url(),
            candidates.join(", ")
        )
    })?;

    if package.project.name != entry.name {
        return Err(format!(
            "Branch '{branch}' declares '{}', not '{}'.",
            package.project.name, entry.name
        ));
    }

    if package.project.version != version {
        return Err(format!(
            "Branch '{branch}' publishes v{}, not v{version}.",
            package.project.version
        ));
    }

    let folder: std::path::PathBuf = thirdparty.join(&entry.directory);

    if !folder.is_dir() {
        return Err(format!(
            "The folder '{}' does not exist. Run 'torio add {}' first.",
            folder.display(),
            entry.name
        ));
    }

    let metadata: std::fs::Metadata = std::fs::symlink_metadata(&folder)
        .map_err(|error| format!("Cannot inspect '{}': {error}.", folder.display()))?;

    if metadata.file_type().is_symlink() {
        return Err(format!(
            "'{}' is a symbolic link; refusing to update it.",
            folder.display()
        ));
    }

    let plan: dependencies::DependencySync = dependencies::DependencySync::between(&folder, workspace.get_path())?;

    plan.apply(&folder, workspace.get_path())?;

    manifest.dependencies[index].version = version.clone();
    manifest.dependencies[index].branch = branch.clone();

    config::write_dependencies(&project_root, &manifest.dependencies)?;

    println!(
        "Downgraded {} v{} to v{version} from branch '{branch}'.",
        entry.name, entry.version
    );

    Ok(())
}

fn locate_package(
    source: &dependencies::RemoteSource,
    requested_branch: Option<&str>,
    requested_version: Option<&semver::Version>,
    workspace: &mut dependencies::Workspace,
) -> Result<(String, config::Manifest), String> {
    if let Some(branch) = requested_branch {
        let remote: Option<dependencies::RemoteManifest> = source.fetch_manifest(branch).ok().flatten();

        let (branch, package): (String, config::Manifest) =
            self::clone_branch(source, Some(branch), workspace)?;

        if let Some(remote) = remote {
            if remote.get_project_type() != config::ProjectType::Library {
                return Err(
                    "The torio.yml declares type 'executable'; third-party dependencies must be libraries."
                        .to_string(),
                );
            }

            if remote.get_name() != package.project.name
                || remote.get_version() != &package.project.version
            {
                return Err(format!(
                    "Branch '{branch}' changed while cloning. Try again."
                ));
            }
        }

        if let Some(version) = requested_version {
            if &package.project.version != version {
                return Err(format!(
                    "Branch '{branch}' publishes v{}, not v{version}.",
                    package.project.version
                ));
            }
        }

        return Ok((branch, package));
    }

    if let Some(version) = requested_version {
        let mut candidates: Vec<String> = vec![format!("v{version}"), version.to_string()];

        for branch in dependencies::DEFAULT_BRANCHES.iter() {
            if !candidates
                .iter()
                .any(|candidate| candidate.as_str() == *branch)
            {
                candidates.push((*branch).to_string());
            }
        }

        let mut resolved: Option<(String, config::Manifest)> = None;

        for candidate in candidates.iter() {
            if resolved.is_none() {
                if let Ok(Some(remote)) = source.fetch_manifest(candidate) {
                    if remote.get_project_type() == config::ProjectType::Library
                        && remote.get_version() == version
                    {
                        resolved = Some(self::clone_branch(source, Some(candidate), workspace)?);
                    }
                }
            }
        }

        for candidate in candidates.iter() {
            if resolved.is_none() {
                workspace.reset()?;

                if dependencies::Git::clone(
                    source.get_clone_url(),
                    Some(candidate),
                    workspace.get_path(),
                )
                .is_ok()
                {
                    let package: config::Manifest = config::load_from(workspace.get_path())?;

                    if package.project.project_type == config::ProjectType::Library
                        && &package.project.version == version
                    {
                        resolved = Some((candidate.clone(), package));
                    }
                }
            }
        }

        return resolved.ok_or_else(|| {
            format!(
                "No branch publishes version v{version} for '{}'. Tried: {}.",
                source.get_clone_url(),
                candidates.join(", ")
            )
        });
    }

    let mut resolved: Option<(String, config::Manifest)> = None;

    for branch in dependencies::DEFAULT_BRANCHES.iter() {
        if resolved.is_none() {
            if let Ok(Some(remote)) = source.fetch_manifest(branch) {
                if remote.get_project_type() != config::ProjectType::Library {
                    return Err(format!(
                        "The torio.yml in branch '{branch}' declares type 'executable'; third-party dependencies must be libraries."
                    ));
                }

                resolved = Some(self::clone_branch(source, Some(branch), workspace)?);
            }
        }
    }

    if resolved.is_none() {
        resolved = Some(self::clone_branch(source, None, workspace)?);
    }

    resolved.ok_or_else(|| "Cannot locate the repository.".to_string())
}

pub fn add(
    url: &str,
    requested_branch: Option<&str>,
    requested_version: Option<&str>,
) -> Result<(), String> {
    let (project_root, manifest): (std::path::PathBuf, config::Manifest) = config::load()?;

    let thirdparty: std::path::PathBuf = self::create_third_party_folder(&project_root)?;
    let source: dependencies::RemoteSource = dependencies::RemoteSource::parse(url)?;
    let version: Option<semver::Version> = match requested_version {
        Some(value) => Some(
            semver::Version::parse(value.trim_start_matches('v'))
                .map_err(|error| format!("Invalid version '{value}': {error}."))?,
        ),
        None => None,
    };

    dependencies::Git::ensure_available()?;

    let mut workspace: dependencies::Workspace = dependencies::Workspace::create(&thirdparty, "add")?;
    let (branch, package): (String, config::Manifest) =
        self::locate_package(&source, requested_branch, version.as_ref(), &mut workspace)?;
    let name: String = package.project.name.clone();
    let installed_version: semver::Version = package.project.version.clone();
    let normalized_url: &str = source.get_normalized_url();
    let same_source: bool = manifest.dependencies.iter().any(|dependency| {
        dependency.name == name
            && dependencies::RemoteSource::parse(&dependency.url)
                .is_ok_and(|candidate| candidate.get_normalized_url() == normalized_url)
    });

    if same_source {
        return Err(format!(
            "{name} is already installed from this URL. Run 'torio update {name}' or 'torio remove {name}'."
        ));
    }

    let plain_taken: bool = thirdparty.join(&name).exists()
        || manifest
            .dependencies
            .iter()
            .any(|dependency| dependency.directory == name || dependency.name == name);

    let directory: String = if plain_taken {
        format!("{name}-{}", source.hash())
    } else {
        name.clone()
    };

    let hashed_taken: bool = thirdparty.join(&directory).exists()
        || manifest
            .dependencies
            .iter()
            .any(|dependency| dependency.directory == directory);

    if hashed_taken {
        return Err(format!(
            "Cannot choose a folder for '{name}': 'thirdparty/{directory}' is already taken."
        ));
    }

    dependencies::reject_symbolic_links(workspace.get_path())?;
    dependencies::Git::discard_history(workspace.get_path())?;

    let destination: std::path::PathBuf = thirdparty.join(&directory);

    std::fs::rename(workspace.get_path(), &destination).map_err(|error| {
        format!(
            "Cannot move the cloned library to '{}': {error}.",
            destination.display()
        )
    })?;

    let entry: config::DependencyConfiguration = config::DependencyConfiguration {
        name: name.clone(),
        version: installed_version.clone(),
        url: source.get_clone_url().to_string(),
        branch: branch.clone(),
        directory: directory.clone(),
    };
    let mut dependencies: Vec<config::DependencyConfiguration> = manifest.dependencies.clone();

    dependencies.push(entry);

    if let Err(error) = config::write_dependencies(&project_root, &dependencies) {
        let _ = std::fs::remove_dir_all(&destination);

        return Err(error);
    }

    println!("Added {name} v{installed_version} from {branch} to thirdparty/{directory}.");

    Ok(())
}

fn update_package(
    entry: &config::DependencyConfiguration,
    branch: &str,
    folder: &std::path::Path,
    workspace: &mut dependencies::Workspace,
) -> Result<(semver::Version, bool, usize, usize, usize), String> {
    let source: dependencies::RemoteSource = dependencies::RemoteSource::parse(&entry.url)?;

    if !folder.is_dir() {
        return Err(format!(
            "The folder '{}' does not exist. Run 'torio add {}' first.",
            folder.display(),
            entry.name
        ));
    }

    let metadata: std::fs::Metadata = std::fs::symlink_metadata(folder)
        .map_err(|error| format!("Cannot inspect '{}': {error}.", folder.display()))?;

    if metadata.file_type().is_symlink() {
        return Err(format!(
            "'{}' is a symbolic link; refusing to update it.",
            folder.display()
        ));
    }

    if let Ok(Some(remote)) = source.fetch_manifest(branch) {
        if remote.get_project_type() != config::ProjectType::Library {
            return Err(format!(
                "The torio.yml in branch '{branch}' declares type 'executable'; third-party dependencies must be libraries."
            ));
        }

        if remote.get_version() < &entry.version {
            return Err(format!(
                "Remote {} is v{}, older than the installed v{}. Use 'torio downgrade {} --version {}'.",
                entry.name,
                remote.get_version(),
                entry.version,
                entry.name,
                remote.get_version()
            ));
        }
    }

    workspace.reset()?;

    let (_resolved_branch, package): (String, config::Manifest) =
        self::clone_branch(&source, Some(branch), workspace)?;

    if package.project.name != entry.name {
        return Err(format!(
            "Branch '{branch}' declares '{}', not '{}'.",
            package.project.name, entry.name
        ));
    }

    if package.project.version < entry.version {
        return Err(format!(
            "Remote {} is v{}, older than the installed v{}. Use 'torio downgrade {} --version {}'.",
            entry.name, package.project.version, entry.version, entry.name, package.project.version
        ));
    }

    let plan: dependencies::DependencySync = dependencies::DependencySync::between(folder, workspace.get_path())?;
    let updated: bool = !plan.is_empty() || package.project.version != entry.version;

    if updated {
        plan.apply(folder, workspace.get_path())?;
    }

    Ok((
        package.project.version.clone(),
        updated,
        plan.get_replace_count(),
        plan.get_add_count(),
        plan.get_delete_count(),
    ))
}

pub fn update(name: Option<&str>, requested_branch: Option<&str>) -> Result<(), String> {
    let (project_root, mut manifest): (std::path::PathBuf, config::Manifest) = config::load()?;
    let thirdparty: std::path::PathBuf = self::create_third_party_folder(&project_root)?;

    if manifest.dependencies.is_empty() {
        return Err("No third-party dependencies are installed in this project.".to_string());
    }

    dependencies::Git::ensure_available()?;

    let indices: Vec<usize> = match name {
        Some(name) => vec![self::select_dependency_index(&manifest, name)?],
        None => (0..manifest.dependencies.len()).collect(),
    };
    let mut workspace: dependencies::Workspace = dependencies::Workspace::create(&thirdparty, "update")?;
    let mut failures: Vec<String> = Vec::new();
    let mut changed: bool = false;

    for index in indices {
        let entry: config::DependencyConfiguration = manifest.dependencies[index].clone();
        let branch: String = requested_branch
            .map(str::to_string)
            .unwrap_or_else(|| entry.branch.clone());
        let folder: std::path::PathBuf = thirdparty.join(&entry.directory);

        match self::update_package(&entry, &branch, &folder, &mut workspace) {
            Ok((version, updated, replaced, added, deleted)) => {
                if updated {
                    manifest.dependencies[index].version = version.clone();
                    manifest.dependencies[index].branch = branch;

                    changed = true;

                    if replaced + added + deleted == 0 {
                        println!("Updated {} v{} to v{version}.", entry.name, entry.version);
                    } else {
                        println!(
                            "Updated {} v{} to v{version}: {replaced} replaced, {added} added, {deleted} deleted.",
                            entry.name, entry.version
                        );
                    }
                } else {
                    println!("{} v{} is already up to date.", entry.name, entry.version);
                }
            }
            Err(error) => failures.push(error),
        }
    }

    if changed {
        config::write_dependencies(&project_root, &manifest.dependencies)?;
    }

    if failures.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Some dependencies could not be updated: {}",
            failures.join(" ")
        ))
    }
}

pub fn remove(name: &str) -> Result<(), String> {
    let (project_root, manifest): (std::path::PathBuf, config::Manifest) = config::load()?;
    let index: usize = self::select_dependency_index(&manifest, name)?;
    let entry: config::DependencyConfiguration = manifest.dependencies[index].clone();
    let thirdparty: std::path::PathBuf = project_root.join("thirdparty");
    let folder: std::path::PathBuf = thirdparty.join(&entry.directory);

    if !folder.exists() {
        return Err(format!("The folder '{}' does not exist.", folder.display()));
    }

    let metadata: std::fs::Metadata = std::fs::symlink_metadata(&folder)
        .map_err(|error| format!("Cannot inspect '{}': {error}.", folder.display()))?;

    if metadata.file_type().is_symlink() {
        return Err(format!(
            "'{}' is a symbolic link; refusing to remove it.",
            folder.display()
        ));
    }

    if !metadata.is_dir() {
        return Err(format!("'{}' is not a directory.", folder.display()));
    }

    let canonical_thirdparty: std::path::PathBuf = thirdparty
        .canonicalize()
        .map_err(|error| format!("Cannot resolve '{}': {error}.", thirdparty.display()))?;
    let canonical_folder: std::path::PathBuf = folder
        .canonicalize()
        .map_err(|error| format!("Cannot resolve '{}': {error}.", folder.display()))?;

    if !canonical_folder.starts_with(&canonical_thirdparty) {
        return Err(format!("'{}' is outside thirdparty.", folder.display()));
    }

    std::fs::remove_dir_all(&folder)
        .map_err(|error| format!("Cannot remove '{}': {error}.", folder.display()))?;

    let mut dependencies: Vec<config::DependencyConfiguration> = manifest.dependencies.clone();

    dependencies.remove(index);

    config::write_dependencies(&project_root, &dependencies)?;

    println!(
        "Removed {} from thirdparty/{}.",
        entry.name, entry.directory
    );

    Ok(())
}

fn select_dependency_index(manifest: &config::Manifest, name: &str) -> Result<usize, String> {
    let exact: Vec<usize> = manifest
        .dependencies
        .iter()
        .enumerate()
        .filter(|(_, dependency)| dependency.directory == name)
        .map(|(index, _)| index)
        .collect();

    if exact.len() == 1 {
        return Ok(exact[0]);
    }

    let matches: Vec<usize> = manifest
        .dependencies
        .iter()
        .enumerate()
        .filter(|(_, dependency)| dependency.name == name)
        .map(|(index, _)| index)
        .collect();

    if matches.len() == 1 {
        return Ok(matches[0]);
    }

    if matches.is_empty() {
        return Err(format!(
            "No dependency named '{name}' is installed in this project."
        ));
    }

    let directories: Vec<String> = matches
        .iter()
        .map(|index| manifest.dependencies[*index].directory.clone())
        .collect();

    Err(format!(
        "The name '{name}' matches several dependencies: {}. Pass one of those directories.",
        directories.join(", ")
    ))
}

fn create_third_party_folder(root: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let thirdparty: std::path::PathBuf = root.join("thirdparty");

    if thirdparty.exists() {
        let metadata: std::fs::Metadata = std::fs::symlink_metadata(&thirdparty)
            .map_err(|error| format!("Cannot inspect '{}': {error}.", thirdparty.display()))?;

        if metadata.file_type().is_symlink() {
            return Err(format!(
                "'{}' cannot be a symbolic link.",
                thirdparty.display()
            ));
        }

        if !metadata.is_dir() {
            return Err(format!("'{}' is not a directory.", thirdparty.display()));
        }
    }

    std::fs::create_dir_all(&thirdparty)
        .map_err(|error| format!("Cannot create '{}': {error}.", thirdparty.display()))?;

    Ok(thirdparty)
}

fn clone_branch(
    source: &dependencies::RemoteSource,
    branch: Option<&str>,
    workspace: &mut dependencies::Workspace,
) -> Result<(String, config::Manifest), String> {
    dependencies::Git::clone(source.get_clone_url(), branch, workspace.get_path())?;

    let branch: String = match branch {
        Some(branch) => branch.to_string(),
        None => dependencies::Git::current_branch(workspace.get_path())?,
    };

    let package: config::Manifest = config::load_from(workspace.get_path())?;

    if package.project.project_type != config::ProjectType::Library {
        return Err(
            "The torio.yml declares type 'executable'; third-party dependencies must be libraries."
                .to_string(),
        );
    }

    Ok((branch, package))
}
