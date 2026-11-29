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

use clap::{Args, Parser, Subcommand};

use crate::config::{BuildProfile, ProjectType};
use crate::variant::CompilerVariant;

#[derive(Debug, Parser)]
#[command(
    name = "torio",
    version,
    about = "Thrust Programming Language toolchain and project manager",
    long_about = "Torio creates Thrust projects, manages versioned compiler toolchains, builds executables and libraries, and runs compiled programs.",
    after_help = "Examples:\n  torio new hello\n  torio add https://github.com/example-org/examplelib\n  torio update examplelib\n  torio build --release\n  torio run -- argument\n  torio thrustc --version\n  torio toolchain install"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Create a new executable or library project.
    New(NewArguments),

    /// Clone a library from a Git repository into thirdparty/.
    Add(AddArguments),

    /// Refresh installed third-party libraries.
    Update(UpdateArguments),

    /// Replace an installed library with an older version.
    Downgrade(DowngradeArguments),

    /// Remove an installed third-party library.
    Remove(RemoveArguments),

    /// Compile the current project into dist/dev or dist/release.
    Build(BuildArguments),

    /// Build and run the current executable project.
    Run(RunArguments),

    /// Invoke the compiler from the active toolchain directly.
    Thrustc(ThrustcArguments),

    /// Invoke the stripped compiler from the active toolchain directly.
    ThrustcStripped(ThrustcArguments),

    /// Install, update, select, list or remove compiler toolchains.
    Toolchain(ToolchainArguments),

    /// Print the installed Torio version.
    Version,
}

#[derive(Debug, Args)]
#[command(
    after_help = "Examples:\n  torio new hello\n  torio new math --lib\n  torio new application --executable"
)]
struct NewArguments {
    /// Project name and destination directory.
    #[arg(value_name = "NAME")]
    name: String,

    /// Create an executable project. This is the default project type.
    #[arg(long, conflicts_with = "library")]
    executable: bool,

    /// Create a library project under lib/. The entry file is named after the project.
    #[arg(long = "lib")]
    library: bool,
}

#[derive(Debug, Args)]
#[command(
    after_help = "Examples:\n  torio add https://github.com/example-org/examplelib\n  torio add https://github.com/example-org/examplelib --branch main\n  torio add https://github.com/example-org/examplelib --version 1.2.2"
)]
struct AddArguments {
    /// Clone URL of the library repository.
    #[arg(value_name = "URL")]
    url: String,

    /// Branch to clone. Defaults to master or main.
    #[arg(long, value_name = "BRANCH")]
    branch: Option<String>,

    /// Version that the branch torio.yml must declare.
    #[arg(long, value_name = "VERSION")]
    version: Option<String>,
}

#[derive(Debug, Args)]
#[command(
    after_help = "Examples:\n  torio update\n  torio update examplelib\n  torio update examplelib --branch main"
)]
struct UpdateArguments {
    /// Dependency name or directory. Updates every dependency when omitted.
    #[arg(value_name = "NAME")]
    name: Option<String>,

    /// Branch to track instead of the recorded one.
    #[arg(long, value_name = "BRANCH")]
    branch: Option<String>,
}

#[derive(Debug, Args)]
#[command(
    after_help = "Examples:\n  torio downgrade examplelib --version 1.1.0\n  torio downgrade examplelib --version 1.1.0 --branch v1.1.0"
)]
struct DowngradeArguments {
    /// Dependency name or directory.
    #[arg(value_name = "NAME")]
    name: String,

    /// Older version to install.
    #[arg(long, value_name = "VERSION")]
    version: String,

    /// Branch that publishes the version. Defaults to vVERSION or VERSION.
    #[arg(long, value_name = "BRANCH")]
    branch: Option<String>,
}

#[derive(Debug, Args)]
#[command(after_help = "Example:\n  torio remove examplelib")]
struct RemoveArguments {
    /// Dependency name or directory.
    #[arg(value_name = "NAME")]
    name: String,
}

#[derive(Debug, Args)]
#[command(
    after_help = "Examples:\n  torio build\n  torio build --release\n  torio build --cc-arg -lm --cc-arg -lpthread\n  torio build --compiler stripped"
)]
struct BuildArguments {
    /// Use the release profile and write the artifact under dist/release/.
    #[arg(long)]
    release: bool,

    /// Forward one argument to the C compiler through thrustc -cc-args.
    #[arg(long = "cc-arg", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    cc_args: Vec<String>,

    /// Compiler binary variant to use: release or stripped.
    #[arg(long = "compiler", value_name = "VARIANT")]
    compiler: Option<CompilerVariant>,
}

impl BuildArguments {
    #[inline]
    fn get_compiler(&self) -> Option<CompilerVariant> {
        self.compiler
    }
}

impl BuildArguments {
    #[inline]
    fn get_mut_compiler(&mut self) -> &mut Option<CompilerVariant> {
        &mut self.compiler
    }
}

impl BuildArguments {
    #[inline]
    fn set_compiler(&mut self, compiler: Option<CompilerVariant>) {
        self.compiler = compiler;
    }
}

#[derive(Debug, Args)]
#[command(
    after_help = "Examples:\n  torio run\n  torio run --release\n  torio run -- input.txt --verbose\n  torio run --compiler stripped -- value"
)]
struct RunArguments {
    /// Use the release profile before running the program.
    #[arg(long)]
    release: bool,

    /// Forward one argument to the C compiler through thrustc -cc-args.
    #[arg(long = "cc-arg", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    cc_args: Vec<String>,

    /// Compiler binary variant to use: release or stripped.
    #[arg(long = "compiler", value_name = "VARIANT")]
    compiler: Option<CompilerVariant>,

    /// Arguments passed unchanged to the compiled program after --.
    #[arg(last = true, allow_hyphen_values = true)]
    arguments: Vec<std::ffi::OsString>,
}

impl RunArguments {
    #[inline]
    fn get_compiler(&self) -> Option<CompilerVariant> {
        self.compiler
    }
}

impl RunArguments {
    #[inline]
    fn get_mut_compiler(&mut self) -> &mut Option<CompilerVariant> {
        &mut self.compiler
    }
}

impl RunArguments {
    #[inline]
    fn set_compiler(&mut self, compiler: Option<CompilerVariant>) {
        self.compiler = compiler;
    }
}

#[derive(Debug, Args)]
#[command(
    disable_help_flag = true,
    disable_version_flag = true,
    trailing_var_arg = true,
    after_help = "Examples:\n  torio thrustc --help\n  torio thrustc --version\n  torio thrustc -emit llvm-ir main.thrust"
)]
struct ThrustcArguments {
    /// Arguments passed unchanged to thrustc from the active toolchain.
    #[arg(allow_hyphen_values = true)]
    arguments: Vec<std::ffi::OsString>,
}

#[derive(Debug, Args)]
#[command(
    after_help = "Examples:\n  torio toolchain install\n  torio toolchain install 0.2.2\n  torio toolchain update\n  torio toolchain list\n  torio toolchain use 0.2.2"
)]
struct ToolchainArguments {
    #[command(subcommand)]
    command: ToolchainCommand,
}

#[derive(Debug, Subcommand)]
enum ToolchainCommand {
    /// Install and activate a complete compiler, LSP and VS Code toolchain.
    #[command(after_help = "Examples:\n  torio toolchain install\n  torio toolchain install 0.2.2")]
    Install {
        /// Exact version to install. The latest stable version is used when omitted.
        #[arg(value_name = "VERSION")]
        version: Option<String>,
    },

    /// Update the active toolchain and Torio to the latest stable releases.
    #[command(after_help = "Example:\n  torio toolchain update")]
    Update,

    /// List installed toolchain versions and mark the active version.
    #[command(after_help = "Example:\n  torio toolchain list")]
    List,

    /// Activate an already installed toolchain version.
    #[command(after_help = "Example:\n  torio toolchain use 0.2.2")]
    Use {
        /// Installed version to activate.
        #[arg(value_name = "VERSION")]
        version: String,
    },

    /// Remove an installed toolchain version that is not active.
    #[command(after_help = "Example:\n  torio toolchain remove 0.2.1")]
    Remove {
        /// Installed version to remove.
        #[arg(value_name = "VERSION")]
        version: String,
    },

    /// Show or switch the compiler binary variant between release and stripped.
    #[command(
        after_help = "Examples:\n  torio toolchain compiler\n  torio toolchain compiler release\n  torio toolchain compiler stripped"
    )]
    Compiler {
        /// Variant to activate. The current variant is printed when omitted.
        #[arg(value_name = "VARIANT")]
        variant: Option<CompilerVariant>,
    },
}

pub fn execute() -> Result<i32, String> {
    let cli: Cli = Cli::parse();

    match cli.command {
        Command::New(arguments) => {
            let project_type: ProjectType = if arguments.library {
                ProjectType::Library
            } else {
                ProjectType::Executable
            };

            crate::commands::project::create(&arguments.name, project_type)?;

            Ok(0)
        }
        Command::Add(arguments) => {
            crate::commands::dependency::add(
                &arguments.url,
                arguments.branch.as_deref(),
                arguments.version.as_deref(),
            )?;

            Ok(0)
        }
        Command::Update(arguments) => {
            crate::commands::dependency::update(
                arguments.name.as_deref(),
                arguments.branch.as_deref(),
            )?;

            Ok(0)
        }
        Command::Downgrade(arguments) => {
            crate::commands::dependency::downgrade(
                &arguments.name,
                &arguments.version,
                arguments.branch.as_deref(),
            )?;

            Ok(0)
        }
        Command::Remove(arguments) => {
            crate::commands::dependency::remove(&arguments.name)?;

            Ok(0)
        }
        Command::Build(arguments) => {
            let profile: BuildProfile = if arguments.release {
                BuildProfile::Release
            } else {
                BuildProfile::Dev
            };

            let compiler: Option<CompilerVariant> = arguments.get_compiler();

            crate::commands::build::execute(profile, arguments.cc_args, compiler)?;

            Ok(0)
        }
        Command::Run(arguments) => {
            let profile: BuildProfile = if arguments.release {
                BuildProfile::Release
            } else {
                BuildProfile::Dev
            };

            let compiler: Option<CompilerVariant> = arguments.get_compiler();

            crate::commands::run::execute(profile, arguments.cc_args, compiler, arguments.arguments)
        }
        Command::Thrustc(arguments) => {
            crate::commands::compiler::execute(arguments.arguments, None)
        }
        Command::ThrustcStripped(arguments) => {
            crate::commands::compiler::execute(arguments.arguments, Some(CompilerVariant::Stripped))
        }
        Command::Toolchain(arguments) => match arguments.command {
            ToolchainCommand::Install { version } => {
                crate::toolchain::install(version.as_deref())?;

                Ok(0)
            }
            ToolchainCommand::Update => {
                crate::toolchain::update()?;

                Ok(0)
            }
            ToolchainCommand::List => {
                crate::toolchain::list()?;

                Ok(0)
            }
            ToolchainCommand::Use { version } => {
                crate::toolchain::use_version(&version)?;

                Ok(0)
            }
            ToolchainCommand::Remove { version } => {
                crate::toolchain::remove(&version)?;

                Ok(0)
            }

            ToolchainCommand::Compiler { variant } => {
                match variant {
                    Some(variant) => {
                        crate::toolchain::set_compiler_variant(variant)?;

                        println!("Using the {variant} compiler variant.");
                    }
                    None => {
                        println!(
                            "Compiler variant: {}",
                            crate::toolchain::compiler_variant()?
                        );
                    }
                }

                Ok(0)
            }
        },
        Command::Version => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
    }
}
