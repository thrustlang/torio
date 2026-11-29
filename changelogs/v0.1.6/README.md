# Changelog

All notable changes to Torio are documented here.

## [0.1.6] - 2026-11-29

### Features
- **cli**: Feat(cli) Adding third-party dependency commands.

Add add, update, downgrade and remove for libraries cloned from GitHub, GitLab, Codeberg or any Git URL. Dependencies are recorded in torio.yml, vendored under thirdparty/ and refreshed with a full mirror. torio build now compiles thirdparty sources.

Library manifests can name their entry file in sources.lib, relative to sources.directory. The field is optional so existing manifests keep loading.

Update the lockfile to curl 8.22 and openssl-sys 0.9.118 for OpenSSL 4 compatibility. ([`5b132c2`](https://github.com/thrustlang/torio/commit/5b132c236802df096a75e1c90ce03cfbe995e7f9))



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
