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

fn search_directories(search_paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut directories: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();

    for path in search_paths.iter() {
        if seen.insert(path.clone()) {
            directories.push(path.clone());
        }
    }

    let variables: [&str; 3] = ["TORIO_LIBRARY_PATH", "LIB", "PATH"];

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

fn search_directory(directory: &Path, candidates: &[String]) -> Option<PathBuf> {
    if !directory.is_dir() {
        return None;
    }

    for entry in WalkDir::new(directory).follow_links(true) {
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

        if candidates
            .iter()
            .any(|candidate| file_name.eq_ignore_ascii_case(candidate))
        {
            return Some(entry.into_path());
        }
    }

    None
}

pub fn find_system_libraries(search_paths: &[PathBuf]) -> Vec<PathBuf> {
    let names: [&str; 7] = [
        "kernel32",
        "user32",
        "advapi32",
        "ws2_32",
        "bcrypt",
        "ole32",
        "shell32",
    ];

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

fn find_with_candidates(
    name: &str,
    search_paths: &[PathBuf],
    candidates: &[String],
) -> Option<PathBuf> {
    let direct: PathBuf = PathBuf::from(name);

    if direct.is_file() {
        return Some(direct);
    }

    let directories: Vec<PathBuf> = self::search_directories(search_paths);

    for directory in directories.iter() {
        if let Some(found) = self::search_directory(directory, candidates) {
            return Some(found);
        }
    }

    None
}

pub fn find_library(name: &str, search_paths: &[PathBuf]) -> Option<PathBuf> {
    let candidates: Vec<String> = vec![
        format!("{name}.lib"),
        format!("{name}.dll"),
        format!("lib{name}.a"),
        format!("{name}.dll.a"),
        format!("lib{name}.dll"),
    ];

    self::find_with_candidates(name, search_paths, &candidates)
}

pub fn default_library_paths() -> Vec<PathBuf> {
    let root: String =
        std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());

    vec![
        PathBuf::from(&root).join("System32"),
        PathBuf::from(&root).join("SysWOW64"),
    ]
}

pub fn find_shared_library(name: &str, search_paths: &[PathBuf]) -> Option<PathBuf> {
    let candidates: Vec<String> = vec![format!("{name}.dll"), format!("lib{name}.dll")];

    self::find_with_candidates(name, search_paths, &candidates)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_import_library() {
        let directory: PathBuf = std::env::temp_dir().join(format!(
            "torio-windows-finder-import-{}",
            std::process::id()
        ));

        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("torio_test_import.lib"), b"").unwrap();

        let found: Option<PathBuf> = self::find_library("torio_test_import", std::slice::from_ref(&directory));

        assert!(found.is_some());
        assert_eq!(
            found.unwrap().file_name().unwrap().to_string_lossy(),
            "torio_test_import.lib"
        );

        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn finds_system_library_case_insensitively() {
        let directory: PathBuf = std::env::temp_dir().join(format!(
            "torio-windows-finder-system-{}",
            std::process::id()
        ));

        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("TORIO_TEST_SYSTEM.DLL"), b"").unwrap();

        let found: Option<PathBuf> = self::find_library("torio_test_system", std::slice::from_ref(&directory));

        assert!(found.is_some());
        assert_eq!(
            found.unwrap().file_name().unwrap().to_string_lossy(),
            "TORIO_TEST_SYSTEM.DLL"
        );

        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn shared_finder_skips_import_library() {
        let directory: PathBuf = std::env::temp_dir().join(format!(
            "torio-windows-finder-shared-only-{}",
            std::process::id()
        ));

        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("torio_test_shared_only.lib"), b"").unwrap();

        let found: Option<PathBuf> =
            self::find_shared_library("torio_test_shared_only", std::slice::from_ref(&directory));

        assert!(found.is_none());

        let _ = std::fs::remove_dir_all(&directory);
    }
}
