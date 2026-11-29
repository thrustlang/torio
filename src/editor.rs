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

pub fn install_editors(lsp_directory: &std::path::Path) {
    let vsix: Option<std::path::PathBuf> =
        std::fs::read_dir(lsp_directory).ok().and_then(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .find(|path| {
                    path.file_name().is_some_and(|name| {
                        name.to_string_lossy().starts_with("thrustlang-vscode-")
                    }) && path
                        .extension()
                        .is_some_and(|extension| extension == "vsix")
                })
        });

    let Some(vsix) = vsix else {
        eprintln!(
            "warning: no VS Code extension was found in '{}'.",
            lsp_directory.display()
        );
        return;
    };

    let editors: [&str; 4] = ["code", "code-insiders", "codium", "vscodium"];

    for editor in editors {
        let detected: bool = std::process::Command::new(editor)
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success());

        if !detected {
            continue;
        }

        let installed: bool = std::process::Command::new(editor)
            .arg("--install-extension")
            .arg(&vsix)
            .arg("--force")
            .status()
            .is_ok_and(|status| status.success());

        if !installed {
            eprintln!("warning: {editor} could not install '{}'.", vsix.display());
        }
    }
}
