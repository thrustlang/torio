<img src= "https://github.com/thrustlang/.github/blob/main/assets/logos/new%20logo/thrustlang-logo-banner-text-italic.png" alt= "logo" style= "width: 80%; height: 80%;"></img>

# The Thrust Package Manager 

<img src= "https://github.com/thrustlang/.github/blob/main/assets/standard-text-separator.png" alt= "standard-separator" style= "width: 1hv;"> </img>

Torio is the high-level project and toolchain manager for the Thrust compiler. It installs versioned compiler and LSP components, creates projects, and drives reproducible builds through `thrustc`.

## Commands

```console
torio toolchain install [version]
torio toolchain update
torio toolchain list
torio toolchain use <version>
torio toolchain remove <version>
torio toolchain compiler [release|stripped]
torio new <name> [--executable|--lib]
torio add <url> [--branch <branch>] [--version <version>]
torio update [name] [--branch <branch>]
torio downgrade <name> --version <version> [--branch <branch>]
torio remove <name>
torio build [--release] [--compiler <variant>] [--cc-arg <argument>]
torio run [--release] [--compiler <variant>] [--cc-arg <argument>] [-- <program arguments>]
torio test [--release] [--compiler <variant>] [--cc-arg <argument>]
torio thrustc-stripped [arguments]
```

Projects are configured through `torio.yml`.

## Releases

**Torio** is released across multiple systems and architectures.

Supported operating systems and architectures:

- Linux x64 (GNU)
- Windows x64 (MSVC)
- MacOS aarch64 (Apple Silicon)
- MacOS x64 (Intel)
