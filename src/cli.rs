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

use crate::commands::{build, compiler, dependency, project, run, test};
use crate::{compilation, config, toolchain, variant};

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

    /// Compile and run every test under tests/.
    Test(TestArguments),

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
pub struct BuildScriptArguments {
    /// Build script to execute with the JIT instead of the default build.thrust.
    #[arg(
        long = "build-script",
        value_name = "PATH",
        conflicts_with = "no_build_script"
    )]
    script: Option<std::path::PathBuf>,

    /// Skip the build script for this invocation.
    #[arg(long = "no-build-script")]
    no_build_script: bool,

    /// Add a directory used to resolve build libraries.
    #[arg(long = "link-search", value_name = "DIR", action = clap::ArgAction::Append)]
    link_search: Vec<std::path::PathBuf>,

    /// Add a library name resolved by Torio and passed to the linker.
    #[arg(long = "link-lib", value_name = "NAME", action = clap::ArgAction::Append)]
    link_lib: Vec<String>,

    /// Add a library path passed directly to the linker.
    #[arg(long = "link-lib-path", value_name = "PATH", action = clap::ArgAction::Append)]
    link_lib_path: Vec<std::path::PathBuf>,

    /// Disable automatic library name resolution.
    #[arg(long = "no-auto-link")]
    no_auto_link: bool,

    /// Forward one argument to the build script.
    #[arg(
        long = "build-script-arg",
        value_name = "ARG",
        action = clap::ArgAction::Append,
        allow_hyphen_values = true
    )]
    build_script_arg: Vec<String>,

    /// Forward one environment variable to the build script as KEY=VALUE.
    #[arg(
        long = "build-script-env",
        value_name = "KEY=VALUE",
        action = clap::ArgAction::Append
    )]
    build_script_env: Vec<String>,

    /// Compile and run the build script with AOT or JIT.
    #[arg(long = "compilation-method", value_name = "METHOD")]
    compilation_method: Option<compilation::CompilationMethod>,
}

impl BuildScriptArguments {
    pub fn for_dependency(&self) -> Self {
        Self {
            script: None,
            no_build_script: self.no_build_script,
            link_search: Vec::new(),
            link_lib: Vec::new(),
            link_lib_path: Vec::new(),
            no_auto_link: false,
            build_script_arg: Vec::new(),
            build_script_env: Vec::new(),
            compilation_method: self.compilation_method,
        }
    }
}

impl BuildScriptArguments {
    #[inline]
    pub fn is_no_build_script(&self) -> bool {
        self.no_build_script
    }

    #[inline]
    pub fn is_no_auto_link(&self) -> bool {
        self.no_auto_link
    }
}

impl BuildScriptArguments {
    #[inline]
    pub fn get_script(&self) -> &Option<std::path::PathBuf> {
        &self.script
    }

    #[inline]
    pub fn get_link_search(&self) -> &[std::path::PathBuf] {
        &self.link_search
    }

    #[inline]
    pub fn get_link_lib(&self) -> &[String] {
        &self.link_lib
    }

    #[inline]
    pub fn get_link_lib_path(&self) -> &[std::path::PathBuf] {
        &self.link_lib_path
    }

    #[inline]
    pub fn get_build_script_arg(&self) -> &[String] {
        &self.build_script_arg
    }

    #[inline]
    pub fn get_build_script_env(&self) -> &[String] {
        &self.build_script_env
    }

    #[inline]
    pub fn get_compilation_method(&self) -> Option<compilation::CompilationMethod> {
        self.compilation_method
    }
}

impl BuildScriptArguments {
    #[inline]
    pub fn get_script_mut(&mut self) -> &mut Option<std::path::PathBuf> {
        &mut self.script
    }

    #[inline]
    pub fn get_no_build_script_mut(&mut self) -> &mut bool {
        &mut self.no_build_script
    }

    #[inline]
    pub fn get_link_search_mut(&mut self) -> &mut Vec<std::path::PathBuf> {
        &mut self.link_search
    }

    #[inline]
    pub fn get_link_lib_mut(&mut self) -> &mut Vec<String> {
        &mut self.link_lib
    }

    #[inline]
    pub fn get_link_lib_path_mut(&mut self) -> &mut Vec<std::path::PathBuf> {
        &mut self.link_lib_path
    }

    #[inline]
    pub fn get_no_auto_link_mut(&mut self) -> &mut bool {
        &mut self.no_auto_link
    }

    #[inline]
    pub fn get_build_script_arg_mut(&mut self) -> &mut Vec<String> {
        &mut self.build_script_arg
    }

    #[inline]
    pub fn get_build_script_env_mut(&mut self) -> &mut Vec<String> {
        &mut self.build_script_env
    }

    #[inline]
    pub fn get_compilation_method_mut(&mut self) -> &mut Option<compilation::CompilationMethod> {
        &mut self.compilation_method
    }
}

impl BuildScriptArguments {
    #[inline]
    pub fn set_script(&mut self, value: Option<std::path::PathBuf>) {
        self.script = value;
    }

    #[inline]
    pub fn set_no_build_script(&mut self, value: bool) {
        self.no_build_script = value;
    }

    #[inline]
    pub fn set_link_search(&mut self, value: Vec<std::path::PathBuf>) {
        self.link_search = value;
    }

    #[inline]
    pub fn set_link_lib(&mut self, value: Vec<String>) {
        self.link_lib = value;
    }

    #[inline]
    pub fn set_link_lib_path(&mut self, value: Vec<std::path::PathBuf>) {
        self.link_lib_path = value;
    }

    #[inline]
    pub fn set_no_auto_link(&mut self, value: bool) {
        self.no_auto_link = value;
    }

    #[inline]
    pub fn set_build_script_arg(&mut self, value: Vec<String>) {
        self.build_script_arg = value;
    }

    #[inline]
    pub fn set_build_script_env(&mut self, value: Vec<String>) {
        self.build_script_env = value;
    }

    #[inline]
    pub fn set_compilation_method(&mut self, value: Option<compilation::CompilationMethod>) {
        self.compilation_method = value;
    }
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
    compiler: Option<variant::CompilerVariant>,

    #[command(flatten)]
    build_script: BuildScriptArguments,
}

impl BuildArguments {
    #[inline]
    fn get_compiler(&self) -> Option<variant::CompilerVariant> {
        self.compiler
    }
}

impl BuildArguments {
    #[inline]
    fn get_mut_compiler(&mut self) -> &mut Option<variant::CompilerVariant> {
        &mut self.compiler
    }
}

impl BuildArguments {
    #[inline]
    fn set_compiler(&mut self, compiler: Option<variant::CompilerVariant>) {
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
    compiler: Option<variant::CompilerVariant>,

    /// Arguments passed unchanged to the compiled program after --.
    #[arg(last = true, allow_hyphen_values = true)]
    arguments: Vec<std::ffi::OsString>,

    #[command(flatten)]
    build_script: BuildScriptArguments,
}

impl RunArguments {
    #[inline]
    fn get_compiler(&self) -> Option<variant::CompilerVariant> {
        self.compiler
    }
}

impl RunArguments {
    #[inline]
    fn get_mut_compiler(&mut self) -> &mut Option<variant::CompilerVariant> {
        &mut self.compiler
    }
}

impl RunArguments {
    #[inline]
    fn set_compiler(&mut self, compiler: Option<variant::CompilerVariant>) {
        self.compiler = compiler;
    }
}

#[derive(Debug, Args)]
#[command(
    after_help = "Examples:\n  torio test\n  torio test --release\n  torio test --compiler stripped\n  torio test --cc-arg -lm"
)]
struct TestArguments {
    /// Use the release profile.
    #[arg(long)]
    release: bool,

    /// Forward one argument to the C compiler through thrustc -cc-args.
    #[arg(long = "cc-arg", action = clap::ArgAction::Append, allow_hyphen_values = true)]
    cc_args: Vec<String>,

    /// Compiler binary variant to use: release or stripped.
    #[arg(long = "compiler", value_name = "VARIANT")]
    compiler: Option<variant::CompilerVariant>,

    #[command(flatten)]
    build_script: BuildScriptArguments,
}

impl TestArguments {
    #[inline]
    fn get_compiler(&self) -> Option<variant::CompilerVariant> {
        self.compiler
    }
}

impl TestArguments {
    #[inline]
    fn get_mut_compiler(&mut self) -> &mut Option<variant::CompilerVariant> {
        &mut self.compiler
    }
}

impl TestArguments {
    #[inline]
    fn set_compiler(&mut self, compiler: Option<variant::CompilerVariant>) {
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
    /// Install and activate a complete compiler, ARC runtime, LSP and VS Code toolchain.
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
        variant: Option<variant::CompilerVariant>,
    },
}

pub fn execute() -> Result<i32, String> {
    let cli: Cli = Cli::parse();

    match cli.command {
        Command::New(arguments) => {
            let project_type: config::ProjectType = if arguments.library {
                config::ProjectType::Library
            } else {
                config::ProjectType::Executable
            };

            project::create(&arguments.name, project_type)?;

            Ok(0)
        }
        Command::Add(arguments) => {
            dependency::add(
                &arguments.url,
                arguments.branch.as_deref(),
                arguments.version.as_deref(),
            )?;

            Ok(0)
        }
        Command::Update(arguments) => {
            dependency::update(arguments.name.as_deref(), arguments.branch.as_deref())?;

            Ok(0)
        }
        Command::Downgrade(arguments) => {
            dependency::downgrade(
                &arguments.name,
                &arguments.version,
                arguments.branch.as_deref(),
            )?;

            Ok(0)
        }
        Command::Remove(arguments) => {
            dependency::remove(&arguments.name)?;

            Ok(0)
        }
        Command::Build(arguments) => {
            let profile: config::BuildProfile = if arguments.release {
                config::BuildProfile::Release
            } else {
                config::BuildProfile::Dev
            };

            let compiler: Option<variant::CompilerVariant> = arguments.get_compiler();

            build::execute(profile, arguments.cc_args, compiler, arguments.build_script)?;

            Ok(0)
        }
        Command::Run(arguments) => {
            let profile: config::BuildProfile = if arguments.release {
                config::BuildProfile::Release
            } else {
                config::BuildProfile::Dev
            };

            let compiler: Option<variant::CompilerVariant> = arguments.get_compiler();

            run::execute(
                profile,
                arguments.cc_args,
                compiler,
                arguments.build_script,
                arguments.arguments,
            )
        }
        Command::Test(arguments) => {
            let profile: config::BuildProfile = if arguments.release {
                config::BuildProfile::Release
            } else {
                config::BuildProfile::Dev
            };

            let compiler: Option<variant::CompilerVariant> = arguments.get_compiler();

            test::execute(profile, arguments.cc_args, compiler, arguments.build_script)
        }
        Command::Thrustc(arguments) => compiler::execute(arguments.arguments, None),
        Command::ThrustcStripped(arguments) => compiler::execute(
            arguments.arguments,
            Some(variant::CompilerVariant::Stripped),
        ),
        Command::Toolchain(arguments) => match arguments.command {
            ToolchainCommand::Install { version } => {
                toolchain::install(version.as_deref())?;

                Ok(0)
            }
            ToolchainCommand::Update => {
                toolchain::update()?;

                Ok(0)
            }
            ToolchainCommand::List => {
                toolchain::list()?;

                Ok(0)
            }
            ToolchainCommand::Use { version } => {
                toolchain::use_version(&version)?;

                Ok(0)
            }
            ToolchainCommand::Remove { version } => {
                toolchain::remove(&version)?;

                Ok(0)
            }

            ToolchainCommand::Compiler { variant } => {
                match variant {
                    Some(variant) => {
                        toolchain::set_compiler_variant(variant)?;

                        println!("Using the {variant} compiler variant.");
                    }
                    None => {
                        println!("Compiler variant: {}", toolchain::compiler_variant()?);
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
