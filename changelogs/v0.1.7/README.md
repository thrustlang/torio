# Changelog

All notable changes to Torio are documented here.

## [0.1.7] - 2026-12-08

### Features
- **logic**: Feat(logic) Adding 'test' subcommand. ([`686114c`](https://github.com/thrustlang/torio/commit/686114cff10f3a2670e254b0af5974bc55ac9517))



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
