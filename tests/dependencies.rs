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

// End-to-end coverage for the dependency commands over a local git daemon.
// The test only runs on Linux; other targets compile it out.

#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[derive(Debug)]
struct Environment {
    root: PathBuf,
    home: PathBuf,
    repositories: PathBuf,
    serve: PathBuf,
    port: u16,
    daemon_pid: Option<u32>,
}

impl Environment {
    fn new() -> Option<Self> {
        let available: bool = Command::new("git")
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success());

        if !available {
            eprintln!("skipping: git is not available");

            return None;
        }

        let unique: u128 = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root: PathBuf = std::env::temp_dir().join(format!(
            "torio-integration-{}-{unique}",
            std::process::id()
        ));
        let home: PathBuf = root.join("home");
        let repositories: PathBuf = root.join("repositories");
        let serve: PathBuf = root.join("serve");
        let toolchain: PathBuf = home.join(".thrustlang");

        std::fs::create_dir_all(&toolchain).unwrap();
        std::fs::create_dir_all(&repositories).unwrap();
        std::fs::create_dir_all(&serve).unwrap();
        std::fs::write(
            toolchain.join("settings.yml"),
            "active: 0.2.4\ncompiler-variant: release\n",
        )
        .unwrap();

        let listener: std::net::TcpListener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port: u16 = listener.local_addr().unwrap().port();

        drop(listener);

        let mut environment: Self = Self {
            root,
            home,
            repositories,
            serve,
            port,
            daemon_pid: None,
        };

        if !environment.start_daemon() {
            eprintln!("skipping: git daemon could not start");

            return None;
        }

        Some(environment)
    }
}

impl Environment {
    fn start_daemon(&mut self) -> bool {
        let pid_file: PathBuf = self.root.join("daemon.pid");
        let base: String = self.serve.to_string_lossy().to_string();
        let mut command: Command = Command::new("git");

        command
            .arg("daemon")
            .arg("--detach")
            .arg("--reuseaddr")
            .arg("--export-all")
            .arg("--informative-errors")
            .arg("--listen=127.0.0.1")
            .arg(format!("--base-path={base}"))
            .arg(format!("--port={}", self.port))
            .arg(format!("--pid-file={}", pid_file.display()))
            .arg(&base)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());

        let started: bool = command
            .status()
            .is_ok_and(|status| status.success());
        let connected: bool = (0..50).any(|_| {
            if std::net::TcpStream::connect(("127.0.0.1", self.port)).is_ok() {
                true
            } else {
                std::thread::sleep(std::time::Duration::from_millis(100));

                false
            }
        });

        self.daemon_pid = std::fs::read_to_string(&pid_file)
            .ok()
            .and_then(|content| content.trim().parse::<u32>().ok());

        started && connected
    }
}

impl Environment {
    fn url(&self, directory: &str) -> String {
        format!("git://127.0.0.1:{}/{directory}.git", self.port)
    }

    fn manifest(&self, project: &Path) -> String {
        std::fs::read_to_string(project.join("torio.yml")).unwrap()
    }

    fn create_application(&self, name: &str) -> PathBuf {
        let directory: PathBuf = self.root.join(name);

        self.torio_ok(&self.root, &["new", name]);

        directory
    }

    fn create_library_project(&self, name: &str) -> PathBuf {
        let directory: PathBuf = self.root.join(name);

        self.torio_ok(&self.root, &["new", name, "--lib"]);

        directory
    }
}

impl Environment {
    fn install_fake_compiler(&self) {
        let compiler: PathBuf = self
            .home
            .join(".thrustlang")
            .join("compiler")
            .join("v0.2.4")
            .join("thrustc");
        let log: PathBuf = self.root.join("compiler.log");

        std::fs::create_dir_all(compiler.parent().unwrap()).unwrap();

        let script: String = r#"#!/bin/sh
log='@LOG@'
{
  printf 'INVOCATION\n'
  printf 'CWD=%s\n' "$PWD"
  for arg in "$@"; do
    printf 'ARG=%s\n' "$arg"
  done
} >> "$log"

mode='compile'
script=''
previous=''
for arg in "$@"; do
  if [ "$arg" = '-jit' ]; then
    mode='jit'
  fi
  if [ "$previous" = '-jit' ]; then
    script="$arg"
  fi
  previous="$arg"
done
if [ "$mode" = 'jit' ]; then
  if [ -f "$script" ]; then
    while IFS= read -r line; do
      case "$line" in
        '// torio-test:cc-arg='*)
          printf 'torio:cc-arg=%s\n' "${line#// torio-test:cc-arg=}"
          ;;
      esac
    done < "$script"
  fi
  exit 0
fi

cc_args=''
previous=''
for arg in "$@"; do
  if [ "$previous" = '-cc-args' ]; then
    cc_args="$arg"
  fi
  previous="$arg"
done
artifact=''
previous=''
old_ifs="$IFS"
IFS=';'
set -- $cc_args
IFS="$old_ifs"
for arg in "$@"; do
  clean="${arg#\"}"
  clean="${clean%\"}"
  if [ "$previous" = '-o' ]; then
    artifact="$clean"
  fi
  previous="$clean"
done
if [ -n "$artifact" ]; then
  mkdir -p "$(dirname "$artifact")"
  printf '#!/bin/sh\nexit 0\n' > "$artifact"
  chmod +x "$artifact"
fi
exit 0
"#
        .replace("@LOG@", &log.to_string_lossy());

        std::fs::write(&compiler, script).unwrap();
        std::fs::set_permissions(&compiler, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

impl Environment {
    fn run_torio(&self, working_directory: &Path, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_torio"))
            .args(arguments)
            .current_dir(working_directory)
            .env("HOME", &self.home)
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .unwrap()
    }

    fn torio_ok(&self, working_directory: &Path, arguments: &[&str]) -> Output {
        let output: Output = self.run_torio(working_directory, arguments);

        assert!(
            output.status.success(),
            "torio {arguments:?} failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );

        output
    }

    fn torio_err(&self, working_directory: &Path, arguments: &[&str]) -> Output {
        let output: Output = self.run_torio(working_directory, arguments);

        assert!(
            !output.status.success(),
            "torio {arguments:?} unexpectedly succeeded"
        );

        output
    }

    fn git(&self, working_directory: &Path, arguments: &[&str]) -> Output {
        let output: Output = Command::new("git")
            .args(arguments)
            .current_dir(working_directory)
            .env("GIT_AUTHOR_NAME", "torio-tests")
            .env("GIT_AUTHOR_EMAIL", "tests@example.com")
            .env("GIT_COMMITTER_NAME", "torio-tests")
            .env("GIT_COMMITTER_EMAIL", "tests@example.com")
            .output()
            .unwrap();

        assert!(
            output.status.success(),
            "git {arguments:?} failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );

        output
    }
}

impl Environment {
    fn library_manifest(
        &self,
        project_name: &str,
        version: &str,
        lib_entry: Option<&str>,
    ) -> String {
        let lib_line: String = match lib_entry {
            Some(entry) => format!("  lib: {entry}\n"),
            None => String::new(),
        };

        format!(
            "schema: 1\nproject:\n  name: {project_name}\n  version: {version}\n  type: library\ntoolchain:\n  version: 0.2.4\nsources:\n  directory: lib\n{lib_line}\ncompiler:\n  warnings: false\nlinker:\n  compiler: auto\nbuild:\n  compilation-method: jit\nprofiles:\n  dev:\n    optimization: O0\n    debug: true\n  release:\n    optimization: O3\n    debug: false\n"
        )
    }

    fn write_repository(
        &self,
        directory: &str,
        manifest: &str,
        source_name: &str,
        source: &str,
    ) {
        let repository: PathBuf = self.repositories.join(directory);

        std::fs::create_dir_all(repository.join("lib")).unwrap();
        std::fs::write(repository.join("torio.yml"), manifest).unwrap();
        std::fs::write(repository.join("lib").join(source_name), source).unwrap();
    }

    fn commit_repository(&self, directory: &str) -> String {
        let repository: PathBuf = self.repositories.join(directory);

        self.git(&repository, &["init", "-q", "-b", "main"]);
        self.git(&repository, &["add", "-A"]);
        self.git(&repository, &["commit", "-q", "-m", "release"]);

        let output: Output = self.git(&repository, &["rev-parse", "HEAD"]);

        String::from_utf8_lossy(&output.stdout).trim().to_string()
    }

    fn publish_repository(&self, directory: &str) {
        let repository: PathBuf = self.repositories.join(directory);
        let bare: PathBuf = self.serve.join(format!("{directory}.git"));
        let bare_text: String = bare.to_string_lossy().to_string();

        self.git(&repository, &["clone", "-q", "--bare", ".", &bare_text]);
    }

    fn publish_changes(&self, directory: &str) {
        let repository: PathBuf = self.repositories.join(directory);
        let bare: PathBuf = self.serve.join(format!("{directory}.git"));
        let bare_text: String = bare.to_string_lossy().to_string();

        self.git(&repository, &["add", "-A"]);
        self.git(&repository, &["commit", "-q", "-m", "update"]);
        self.git(&repository, &["push", "-q", &bare_text, "main"]);
    }

    fn create_version_branch(&self, directory: &str, branch: &str, commit: &str) {
        let repository: PathBuf = self.repositories.join(directory);
        let bare: PathBuf = self.serve.join(format!("{directory}.git"));
        let bare_text: String = bare.to_string_lossy().to_string();

        self.git(&repository, &["branch", branch, commit]);
        self.git(&repository, &["push", "-q", &bare_text, branch]);
    }
}

impl Drop for Environment {
    fn drop(&mut self) {
        if let Some(pid) = self.daemon_pid {
            let _ = Command::new("kill").arg(pid.to_string()).status();
        }

        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn manages_third_party_libraries_with_a_git_daemon() {
    let Some(environment) = Environment::new() else {
        return;
    };
    let application: PathBuf = environment.create_application("app");
    let library_project: PathBuf = environment.create_library_project("mathVec3D");

    assert!(
        library_project
            .join("lib")
            .join("mathVec3D.thrust")
            .is_file()
    );
    assert!(
        environment
            .manifest(&library_project)
            .contains("lib: mathVec3D.thrust")
    );

    environment.write_repository(
        "vec3",
        &environment.library_manifest("vec3", "1.0.0", Some("vec3.thrust")),
        "vec3.thrust",
        "fn dot() s32 @public { return 42; }\n",
    );

    let first_commit: String = environment.commit_repository("vec3");

    environment.publish_repository("vec3");
    environment.create_version_branch("vec3", "v1.0.0", &first_commit);

    environment.write_repository(
        "legacy",
        &environment.library_manifest("legacy", "1.0.0", None),
        "lib.thrust",
        "fn legacyValue() s32 @public { return 9; }\n",
    );
    environment.commit_repository("legacy");
    environment.publish_repository("legacy");

    environment.write_repository(
        "vec3-copy",
        &environment.library_manifest("vec3", "2.0.0", Some("vec3.thrust")),
        "vec3.thrust",
        "fn other() s32 @public { return 7; }\n",
    );
    environment.commit_repository("vec3-copy");
    environment.publish_repository("vec3-copy");

    environment.write_repository(
        "broken",
        &environment.library_manifest("broken", "1.0.0", Some("missing.thrust")),
        "other.thrust",
        "fn other() s32 @public { return 0; }\n",
    );
    environment.commit_repository("broken");
    environment.publish_repository("broken");

    environment.write_repository(
        "vec3",
        &environment.library_manifest("vec3", "1.1.0", Some("vec3.thrust")),
        "vec3.thrust",
        "fn dot() s32 @public { return 43; }\n",
    );
    environment.publish_changes("vec3");

    environment.torio_ok(&application, &["add", &environment.url("vec3")]);
    environment.torio_ok(&application, &["add", &environment.url("legacy")]);

    let manifest: String = environment.manifest(&application);

    assert!(manifest.contains("directory: vec3"));
    assert!(manifest.contains("directory: legacy"));
    assert!(
        application
            .join("thirdparty")
            .join("vec3")
            .join("lib")
            .join("vec3.thrust")
            .is_file()
    );
    assert!(!application.join("thirdparty").join("vec3").join(".git").exists());

    environment.torio_ok(&application, &["add", &environment.url("vec3-copy")]);

    let manifest: String = environment.manifest(&application);
    let copy_directory: String = manifest
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("directory: vec3-"))
        .and_then(|line| line.strip_prefix("directory: "))
        .map(str::to_string)
        .unwrap();

    assert!(
        application
            .join("thirdparty")
            .join(&copy_directory)
            .join("lib")
            .join("vec3.thrust")
            .is_file()
    );

    let output: Output = environment.torio_err(&application, &["add", &environment.url("broken")]);

    assert!(String::from_utf8_lossy(&output.stderr).contains("sources.lib"));

    environment.torio_ok(&application, &["update", "vec3"]);

    let manifest: String = environment.manifest(&application);

    assert!(manifest.contains("version: 1.1.0"));
    assert!(
        std::fs::read_to_string(
            application
                .join("thirdparty")
                .join("vec3")
                .join("lib")
                .join("vec3.thrust")
        )
        .unwrap()
        .contains("return 43")
    );

    environment.torio_ok(
        &application,
        &["downgrade", "vec3", "--version", "1.0.0"],
    );

    let manifest: String = environment.manifest(&application);

    assert!(manifest.contains("version: 1.0.0"));
    assert!(
        std::fs::read_to_string(
            application
                .join("thirdparty")
                .join("vec3")
                .join("lib")
                .join("vec3.thrust")
        )
        .unwrap()
        .contains("return 42")
    );

    environment.torio_ok(&application, &["remove", "legacy"]);
    environment.torio_ok(&application, &["remove", &copy_directory]);
    environment.torio_ok(&application, &["remove", "vec3"]);

    let manifest: String = environment.manifest(&application);

    assert!(manifest.contains("dependencies: []"));
    assert!(
        std::fs::read_dir(application.join("thirdparty"))
            .unwrap()
            .next()
            .is_none()
    );

    environment.torio_ok(
        &application,
        &["add", &environment.url("vec3"), "--version", "1.1.0"],
    );

    assert!(environment.manifest(&application).contains("version: 1.1.0"));

    environment.torio_ok(&application, &["remove", "vec3"]);

    assert!(
        environment
            .manifest(&application)
            .contains("dependencies: []")
    );
}

#[test]
fn builds_remote_dependency_with_build_script() {
    let Some(environment) = Environment::new() else {
        return;
    };

    environment.install_fake_compiler();

    environment.write_repository(
        "withscript",
        &environment.library_manifest("withscript", "1.0.0", Some("withscript.thrust")),
        "withscript.thrust",
        "fn value() s32 @public { return 1; }\n",
    );

    let repository: PathBuf = environment.repositories.join("withscript");

    std::fs::write(
        repository.join("build.thrust"),
        "// torio-test:cc-arg=/dep/remote.a\n",
    )
    .unwrap();
    environment.commit_repository("withscript");
    environment.publish_repository("withscript");

    let application: PathBuf = environment.create_application("app-with-build");

    environment.torio_ok(&application, &["add", &environment.url("withscript")]);
    environment.torio_ok(&application, &["build"]);

    assert!(application.join("dist/dev/app-with-build").is_file());
    assert!(!application
        .join("thirdparty/withscript/dist")
        .exists());

    let log: String = std::fs::read_to_string(environment.root.join("compiler.log")).unwrap();

    assert!(log.contains("thirdparty/withscript/build.thrust"));
    assert!(log.contains("/dep/remote.a"));
}
