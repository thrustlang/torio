# Changelog

All notable changes to Torio are documented here.

## [0.2.4] - 2026-12-29

### Bug Fixes
- **project**: Fix(project) Adding some tests to third party buiold script testing. ([`f4e6176`](https://github.com/thrustlang/torio/commit/f4e617669c8ac0c5dac1d1187626c2c1a4f3988d))


### Features
- **logic**: Feat(logic) Adding the possibility of build scripts being executed in
thirdparty libraries by torio. ([`09ee4f7`](https://github.com/thrustlang/torio/commit/09ee4f7e29d61319863dc27f22f48183d0e73aac))


## [torio-aarch64-macos-v0.2.3] - 2026-12-25

### Bug Fixes
- **project**: Fix(project) Fixing macos-15 workflow strange stall ([`4485f48`](https://github.com/thrustlang/torio/commit/4485f482b8f66eedb3678ee7dbb34912287254a8))



## Command Line
```console
Torio creates Thrust projects, manages versioned compiler toolchains, builds executables and libraries, and runs compiled programs.

Usage: torio <COMMAND>

Commands:
  new               Create a new executable or library project
  add               Clone a library from a Git repository into thirdparty/
  update            Refresh installed third-party libraries
  downgrade         Replace an installed library with an older version
  remove            Remove an installed third-party library
  build             Compile the current project into dist/dev or dist/release
  run               Build and run the current executable project
  test              Compile and run every test under tests/
  thrustc           Invoke the compiler from the active toolchain directly
  thrustc-stripped  Invoke the stripped compiler from the active toolchain directly
  toolchain         Install, update, select, list or remove compiler toolchains
  version           Print the installed Torio version
  help              Print this message or the help of the given subcommand(s)

Options:
  -h, --help
          Print help (see a summary with '-h')

  -V, --version
          Print version

Examples:
  torio new hello
  torio add https://github.com/example-org/examplelib
  torio update examplelib
  torio build --release
  torio run -- argument
  torio thrustc --version
  torio toolchain install
```

---
*Torio Changelog*
