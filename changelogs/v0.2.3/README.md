# Changelog

All notable changes to Torio are documented here.

## [0.2.3] - 2026-12-25

### Bug Fixes
- Fix(test) Include project sources in test compilation and bump to 0.1.9 ([`d84d304`](https://github.com/thrustlang/torio/commit/d84d304fb78948fc3a9e7638695ec3563d5c4477))


### Features
- **logic**: Feat(logic) Adding libthrustc_arc_runtime for ARC runtime required library installation. ([`8736840`](https://github.com/thrustlang/torio/commit/87368401317a6a21a311aac73faf55305c6ef478))


### Project
- **project**: Feat(project) Bumping v0.2.3 version. ([`3b3cbb6`](https://github.com/thrustlang/torio/commit/3b3cbb62f81c01661d6e8b8827f04f520be21b6e))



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
