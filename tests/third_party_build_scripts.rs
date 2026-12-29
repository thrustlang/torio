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

#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[derive(Debug)]
struct Invocation {
    mode: String,
    cwd: PathBuf,
    manifest_dir: PathBuf,
    out_dir: PathBuf,
    project_name: String,
    profile: String,
    arguments: Vec<String>,
}

impl Invocation {
    fn from_log(path: &Path) -> Self {
        let content: String = std::fs::read_to_string(path).unwrap();
        let mut invocation: Self = Self {
            mode: String::new(),
            cwd: PathBuf::new(),
            manifest_dir: PathBuf::new(),
            out_dir: PathBuf::new(),
            project_name: String::new(),
            profile: String::new(),
            arguments: Vec::new(),
        };

        for line in content.lines() {
            if let Some(value) = line.strip_prefix("MODE=") {
                invocation.mode = value.to_string();
            } else if let Some(value) = line.strip_prefix("CWD=") {
                invocation.cwd = PathBuf::from(value);
            } else if let Some(value) = line.strip_prefix("ENV_MANIFEST_DIR=") {
                invocation.manifest_dir = PathBuf::from(value);
            } else if let Some(value) = line.strip_prefix("ENV_OUT_DIR=") {
                invocation.out_dir = PathBuf::from(value);
            } else if let Some(value) = line.strip_prefix("ENV_PROJECT_NAME=") {
                invocation.project_name = value.to_string();
            } else if let Some(value) = line.strip_prefix("ENV_PROFILE=") {
                invocation.profile = value.to_string();
            } else if let Some(value) = line.strip_prefix("ARG=") {
                invocation.arguments.push(value.to_string());
            }
        }

        invocation
    }
}

impl Invocation {
    fn get_cc_arguments(&self) -> Vec<String> {
        let mut result: Vec<String> = Vec::new();
        let mut previous: String = String::new();

        for argument in self.arguments.iter() {
            if previous == "-cc-args" {
                result.extend(
                    argument
                        .split(';')
                        .map(|value| value.trim_matches('"').to_string()),
                );

                break;
            }

            previous = argument.clone();
        }

        result
    }
}

#[derive(Debug)]
struct TestEnvironment {
    root: PathBuf,
    home: PathBuf,
    project: PathBuf,
    logs: PathBuf,
}

impl TestEnvironment {
    fn new() -> Self {
        let unique: u128 = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root: PathBuf = std::env::temp_dir().join(format!(
            "torio-build-scripts-{}-{unique}",
            std::process::id()
        ));
        let home: PathBuf = root.join("home");
        let project: PathBuf = root.join("app");
        let logs: PathBuf = root.join("logs");
        let compiler: PathBuf = home
            .join(".thrustlang")
            .join("compiler")
            .join("v0.2.4")
            .join("thrustc");

        std::fs::create_dir_all(compiler.parent().unwrap()).unwrap();
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::create_dir_all(project.join("src")).unwrap();
        std::fs::write(
            home.join(".thrustlang").join("settings.yml"),
            "active: 0.2.4\ncompiler-variant: release\n",
        )
        .unwrap();

        let compiler_script: String = r#"#!/bin/sh
log_dir='@LOG_DIR@'
mkdir -p "$log_dir"
log_file="$log_dir/$(date +%s%N)-$$.log"
{
  printf 'CWD=%s\n' "$PWD"
  printf 'ENV_MANIFEST_DIR=%s\n' "${TORIO_MANIFEST_DIR-}"
  printf 'ENV_OUT_DIR=%s\n' "${TORIO_OUT_DIR-}"
  printf 'ENV_PROJECT_NAME=%s\n' "${TORIO_PROJECT_NAME-}"
  printf 'ENV_PROFILE=%s\n' "${TORIO_PROFILE-}"
  for arg in "$@"; do
    printf 'ARG=%s\n' "$arg"
  done
} > "$log_file"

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
printf 'MODE=%s\n' "$mode" >> "$log_file"
if [ "$mode" = 'jit' ]; then
  if [ -f "$script" ]; then
    while IFS= read -r line; do
      case "$line" in
        '// torio-test:cc-arg='*)
          printf 'torio:cc-arg=%s\n' "${line#// torio-test:cc-arg=}"
          ;;
        '// torio-test:fail'*)
          printf 'forced build script failure\n' >&2
          exit 17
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
  cat > "$artifact" <<'ARTIFACT'
#!/bin/sh
exit 0
ARTIFACT
  chmod +x "$artifact"
fi
exit 0
"#
        .replace("@LOG_DIR@", &logs.to_string_lossy());

        std::fs::write(&compiler, compiler_script).unwrap();
        std::fs::set_permissions(&compiler, std::fs::Permissions::from_mode(0o755)).unwrap();

        let environment: Self = Self {
            root,
            home,
            project,
            logs,
        };

        environment.write(
            "torio.yml",
            "schema: 1\nproject:\n  name: app\n  version: 0.1.0\n  type: executable\ntoolchain:\n  version: 0.2.4\nsources:\n  directory: src\ncompiler:\n  warnings: false\nlinker:\n  compiler: auto\nbuild:\n  script: build.thrust\n  enabled: true\n  auto-link: true\n  compilation-method: jit\n  search-paths: []\n  libraries: []\n  arguments: []\n  environment: {}\nprofiles:\n  dev:\n    optimization: O0\n    debug: true\n    compiler-args: []\n    cc-args: []\n  release:\n    optimization: O3\n    debug: false\n    compiler-args: []\n    cc-args: []\ndependencies:\n  - name: dep\n    version: 0.1.0\n    url: https://example.invalid/dep\n    branch: main\n    directory: dep\n",
        );
        environment.write("src/main.thrust", "fn main() s32 @public { return 0; }\n");
        environment.write(
            "thirdparty/dep/lib/dep.thrust",
            "fn depValue() s32 @public { return 1; }\n",
        );
        environment.write(
            "thirdparty/dep/torio.yml",
            "schema: 1\nproject:\n  name: dep\n  version: 0.1.0\n  type: library\ntoolchain:\n  version: 0.2.4\nsources:\n  directory: lib\n  lib: dep.thrust\ncompiler:\n  warnings: false\nlinker:\n  compiler: auto\nbuild:\n  compilation-method: jit\nprofiles:\n  dev:\n    optimization: O0\n    debug: true\n    compiler-args: []\n    cc-args: []\n  release:\n    optimization: O3\n    debug: false\n    compiler-args: []\n    cc-args: []\n",
        );

        environment
    }
}

impl TestEnvironment {
    fn write(&self, relative: impl AsRef<Path>, content: &str) {
        let path: PathBuf = self.project.join(relative);

        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
}

impl TestEnvironment {
    fn run_torio(&self, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_torio"))
            .args(arguments)
            .current_dir(&self.project)
            .env("HOME", &self.home)
            .output()
            .unwrap()
    }
}

impl TestEnvironment {
    fn torio_ok(&self, arguments: &[&str]) -> Output {
        let output: Output = self.run_torio(arguments);

        assert!(
            output.status.success(),
            "torio {arguments:?} failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );

        output
    }
}

impl TestEnvironment {
    fn get_invocations(&self) -> Vec<Invocation> {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&self.logs)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();

        paths.sort();

        paths
            .iter()
            .map(|path| Invocation::from_log(path))
            .collect()
    }
}

impl Drop for TestEnvironment {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn runs_dependency_build_script_and_links_its_output() {
    let environment: TestEnvironment = TestEnvironment::new();

    environment.write("build.thrust", "// torio-test:cc-arg=/root/libroot.a\n");
    environment.write(
        "thirdparty/dep/build.thrust",
        "// torio-test:cc-arg=/dep/libdep.a\n",
    );

    environment.torio_ok(&["build"]);

    let invocations: Vec<Invocation> = environment.get_invocations();
    let dependency_script: &Invocation = invocations
        .iter()
        .find(|invocation| invocation.mode == "jit" && invocation.project_name == "dep")
        .expect("dependency build script was not executed");
    let root_script: &Invocation = invocations
        .iter()
        .find(|invocation| invocation.mode == "jit" && invocation.project_name == "app")
        .expect("root build script was not executed");
    let compile: &Invocation = invocations
        .iter()
        .find(|invocation| invocation.mode == "compile")
        .expect("final compilation was not executed");

    assert_eq!(
        dependency_script.manifest_dir,
        environment.project.join("thirdparty/dep")
    );
    assert_eq!(dependency_script.cwd, dependency_script.manifest_dir);
    assert_eq!(
        dependency_script.out_dir,
        environment.project.join("dist/dev/deps/dep/build-script")
    );
    assert_eq!(
        root_script.out_dir,
        environment.project.join("dist/dev/build-script")
    );
    assert!(!environment.project.join("thirdparty/dep/dist").exists());

    let cc_arguments: Vec<String> = compile.get_cc_arguments();
    let root_index: usize = cc_arguments
        .iter()
        .position(|argument| argument == "/root/libroot.a")
        .expect("root build script argument was not linked");
    let dependency_index: usize = cc_arguments
        .iter()
        .position(|argument| argument == "/dep/libdep.a")
        .expect("dependency build script argument was not linked");

    assert!(root_index < dependency_index);
    assert!(environment.project.join("dist/dev/app").is_file());
}

#[test]
fn ignores_dependency_files_outside_declared_sources() {
    let environment: TestEnvironment = TestEnvironment::new();

    environment.write("thirdparty/dep/build.thrust", "// no-op\n");
    environment.write(
        "thirdparty/dep/lib/extra.thrust",
        "fn extra() s32 { return 2; }\n",
    );
    environment.write(
        "thirdparty/dep/tools/tool.thrust",
        "fn main() s32 @public { return 0; }\n",
    );
    environment.write(
        "thirdparty/dep/tests/dep_test.thrust",
        "fn main() s32 @public { return 0; }\n",
    );
    environment.write(
        "thirdparty/dep/examples/main.thrust",
        "fn main() s32 @public { return 0; }\n",
    );

    environment.torio_ok(&["build"]);

    let invocations: Vec<Invocation> = environment.get_invocations();
    let compile: &Invocation = invocations
        .iter()
        .find(|invocation| invocation.mode == "compile")
        .expect("final compilation was not executed");
    let arguments: &Vec<String> = &compile.arguments;

    assert!(
        arguments
            .iter()
            .any(|argument| argument.ends_with("src/main.thrust"))
    );
    assert!(
        arguments
            .iter()
            .any(|argument| argument.ends_with("thirdparty/dep/lib/dep.thrust"))
    );
    assert!(
        arguments
            .iter()
            .any(|argument| argument.ends_with("thirdparty/dep/lib/extra.thrust"))
    );
    assert!(
        !arguments
            .iter()
            .any(|argument| argument.contains("thirdparty/dep/build.thrust"))
    );
    assert!(
        !arguments
            .iter()
            .any(|argument| argument.contains("thirdparty/dep/tools/"))
    );
    assert!(
        !arguments
            .iter()
            .any(|argument| argument.contains("thirdparty/dep/tests/"))
    );
    assert!(
        !arguments
            .iter()
            .any(|argument| argument.contains("thirdparty/dep/examples/"))
    );
}

#[test]
fn root_build_script_options_are_not_forwarded_to_dependency() {
    let environment: TestEnvironment = TestEnvironment::new();

    environment.write("build.thrust", "// root\n");
    environment.write("thirdparty/dep/build.thrust", "// dependency\n");

    environment.torio_ok(&["build", "--build-script-arg", "root-only"]);

    let invocations: Vec<Invocation> = environment.get_invocations();
    let root_script: &Invocation = invocations
        .iter()
        .find(|invocation| invocation.mode == "jit" && invocation.project_name == "app")
        .expect("root build script was not executed");
    let dependency_script: &Invocation = invocations
        .iter()
        .find(|invocation| invocation.mode == "jit" && invocation.project_name == "dep")
        .expect("dependency build script was not executed");

    assert!(
        root_script
            .arguments
            .iter()
            .any(|argument| argument == "root-only")
    );
    assert!(
        !dependency_script
            .arguments
            .iter()
            .any(|argument| argument == "root-only")
    );
}

#[test]
fn accepts_dependency_without_build_script() {
    let environment: TestEnvironment = TestEnvironment::new();

    environment.torio_ok(&["build"]);

    let invocations: Vec<Invocation> = environment.get_invocations();

    assert!(
        !invocations
            .iter()
            .any(|invocation| invocation.mode == "jit" && invocation.project_name == "dep")
    );

    let compile: &Invocation = invocations
        .iter()
        .find(|invocation| invocation.mode == "compile")
        .expect("final compilation was not executed");

    assert!(
        compile
            .arguments
            .iter()
            .any(|argument| argument.ends_with("thirdparty/dep/lib/dep.thrust"))
    );
    assert!(environment.project.join("dist/dev/app").is_file());
}

#[test]
fn test_command_runs_dependency_build_script() {
    let environment: TestEnvironment = TestEnvironment::new();

    environment.write(
        "thirdparty/dep/build.thrust",
        "// torio-test:cc-arg=/dep/libtests.a\n",
    );
    environment.write(
        "tests/smoke.thrust",
        "fn main() s32 @public { return 0; }\n",
    );

    let output: Output = environment.torio_ok(&["test"]);

    assert!(String::from_utf8_lossy(&output.stdout).contains("test result: ok"));

    let invocations: Vec<Invocation> = environment.get_invocations();

    assert!(
        invocations
            .iter()
            .any(|invocation| invocation.mode == "jit" && invocation.project_name == "dep")
    );

    let compile: &Invocation = invocations
        .iter()
        .find(|invocation| invocation.mode == "compile")
        .expect("test compilation was not executed");

    assert!(
        compile
            .get_cc_arguments()
            .iter()
            .any(|argument| argument == "/dep/libtests.a")
    );
}

#[test]
fn dependency_build_script_failure_stops_build() {
    let environment: TestEnvironment = TestEnvironment::new();

    environment.write("thirdparty/dep/build.thrust", "// torio-test:fail\n");

    let output: Output = environment.run_torio(&["build"]);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("dep"));

    let invocations: Vec<Invocation> = environment.get_invocations();

    assert!(
        !invocations
            .iter()
            .any(|invocation| invocation.mode == "compile")
    );
    assert!(!environment.project.join("dist/dev/app").exists());
}

#[test]
fn no_build_script_flag_skips_dependency_scripts() {
    let environment: TestEnvironment = TestEnvironment::new();

    environment.write(
        "thirdparty/dep/build.thrust",
        "// torio-test:cc-arg=/dep/libskipped.a\n",
    );

    environment.torio_ok(&["build", "--no-build-script"]);

    let invocations: Vec<Invocation> = environment.get_invocations();

    assert!(
        !invocations
            .iter()
            .any(|invocation| invocation.mode == "jit")
    );

    let compile: &Invocation = invocations
        .iter()
        .find(|invocation| invocation.mode == "compile")
        .expect("final compilation was not executed");

    assert!(
        !compile
            .get_cc_arguments()
            .iter()
            .any(|argument| argument == "/dep/libskipped.a")
    );
}
