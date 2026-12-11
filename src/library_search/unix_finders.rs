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

use walkdir::WalkDir;

fn search_directory(
    directory: &Path,
    candidates: &[String],
    versioned_prefix: Option<&str>,
) -> Option<PathBuf> {
    if !directory.is_dir() {
        return None;
    }

    let is_64_bit: bool = cfg!(target_pointer_width = "64");

    let walker = WalkDir::new(directory)
        .follow_links(true)
        .into_iter()
        .filter_entry(move |entry| {
            if entry.depth() == 0 {
                return true;
            }

            !(is_64_bit && entry.file_name().to_string_lossy().as_ref() == "32")
        });

    for entry in walker {
        let Ok(entry) = entry else {
            continue;
        };

        let is_candidate: bool = entry.file_type().is_file() || entry.path_is_symlink();

        if !is_candidate {
            continue;
        }

        let Some(file_name) = entry.file_name().to_str() else {
            continue;
        };

        let matches: bool = candidates.iter().any(|candidate| file_name == candidate)
            || versioned_prefix.is_some_and(|prefix| file_name.starts_with(prefix));

        if matches {
            return Some(entry.into_path());
        }
    }

    None
}

fn search_directories(search_paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut directories: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();

    for path in search_paths.iter() {
        if seen.insert(path.clone()) {
            directories.push(path.clone());
        }
    }

    let variables: [&str; 4] = [
        "TORIO_LIBRARY_PATH",
        "LIBRARY_PATH",
        "LD_LIBRARY_PATH",
        "DYLD_LIBRARY_PATH",
    ];

    for variable in variables.iter() {
        let Ok(value) = std::env::var(variable) else {
            continue;
        };

        for path in std::env::split_paths(&value) {
            if seen.insert(path.clone()) {
                directories.push(path);
            }
        }
    }

    for path in self::default_library_paths() {
        if seen.insert(path.clone()) {
            directories.push(path);
        }
    }

    directories
}

pub fn default_library_paths() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = Vec::new();

    #[cfg(target_os = "macos")]
    {
        paths.push(PathBuf::from("/usr/lib"));
        paths.push(PathBuf::from("/usr/local/lib"));
        paths.push(PathBuf::from("/opt/homebrew/lib"));
        paths.push(PathBuf::from("/opt/local/lib"));
    }

    #[cfg(not(target_os = "macos"))]
    {
        paths.push(PathBuf::from("/usr/lib"));
        paths.push(PathBuf::from("/usr/lib64"));
        paths.push(PathBuf::from("/lib"));
        paths.push(PathBuf::from("/lib64"));
        paths.push(PathBuf::from("/usr/local/lib"));
        paths.push(PathBuf::from("/usr/local/lib64"));
        paths.push(PathBuf::from("/usr/lib/x86_64-linux-gnu"));
        paths.push(PathBuf::from("/usr/lib/aarch64-linux-gnu"));
    }

    paths
}

fn find_with_candidates(
    name: &str,
    search_paths: &[PathBuf],
    candidates: &[String],
    versioned_prefix: Option<&str>,
) -> Option<PathBuf> {
    let direct: PathBuf = PathBuf::from(name);

    if direct.is_file() {
        return Some(direct);
    }

    let directories: Vec<PathBuf> = self::search_directories(search_paths);

    for directory in directories.iter() {
        if let Some(found) = self::search_directory(directory, candidates, versioned_prefix) {
            return Some(found);
        }
    }

    None
}

pub fn find_system_libraries(search_paths: &[PathBuf]) -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    let names: Vec<&str> = vec!["m", "pthread", "dl", "rt", "c", "System"];

    #[cfg(not(target_os = "macos"))]
    let names: Vec<&str> = vec!["m", "pthread", "dl", "rt", "c"];

    let mut libraries: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();

    for name in names.iter() {
        if let Some(path) = self::find_shared_library(name, search_paths) {
            if seen.insert(path.clone()) {
                libraries.push(path);
            }
        }
    }

    libraries
}

pub fn find_shared_library(name: &str, search_paths: &[PathBuf]) -> Option<PathBuf> {
    let versioned_prefix: String = format!("lib{name}.so.");

    if let Some(found) = self::find_with_candidates(name, search_paths, &[], Some(&versioned_prefix))
    {
        return Some(found);
    }

    let candidates: Vec<String> = vec![format!("lib{name}.so"), format!("lib{name}.dylib")];

    self::find_with_candidates(name, search_paths, &candidates, None)
}

pub fn find_library(name: &str, search_paths: &[PathBuf]) -> Option<PathBuf> {
    let candidates: Vec<String> = vec![
        format!("lib{name}.so"),
        format!("lib{name}.dylib"),
        format!("lib{name}.tbd"),
        format!("lib{name}.a"),
    ];

    self::find_with_candidates(name, search_paths, &candidates, Some(&format!("lib{name}.so.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_versioned_shared_library() {
        let directory: PathBuf = std::env::temp_dir().join(format!(
            "torio-unix-finder-shared-{}",
            std::process::id()
        ));

        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("libtorio_test_shared.so.1"), b"").unwrap();

        let found: Option<PathBuf> = self::find_library("torio_test_shared", std::slice::from_ref(&directory));

        assert!(found.is_some());
        assert_eq!(
            found.unwrap().file_name().unwrap().to_string_lossy(),
            "libtorio_test_shared.so.1"
        );

        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn finds_archive_library() {
        let directory: PathBuf = std::env::temp_dir().join(format!(
            "torio-unix-finder-archive-{}",
            std::process::id()
        ));

        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("libtorio_test_archive.a"), b"").unwrap();

        let found: Option<PathBuf> = self::find_library("torio_test_archive", std::slice::from_ref(&directory));

        assert!(found.is_some());
        assert_eq!(
            found.unwrap().file_name().unwrap().to_string_lossy(),
            "libtorio_test_archive.a"
        );

        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn shared_finder_skips_archive_library() {
        let directory: PathBuf = std::env::temp_dir().join(format!(
            "torio-unix-finder-shared-only-{}",
            std::process::id()
        ));

        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("libtorio_test_shared_only.a"), b"").unwrap();

        let found: Option<PathBuf> =
            self::find_shared_library("torio_test_shared_only", std::slice::from_ref(&directory));

        assert!(found.is_none());

        let _ = std::fs::remove_dir_all(&directory);
    }
}
