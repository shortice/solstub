mod config;
mod cpp_parse;
mod cpp_signature;
mod generate;
mod model;
mod paths;
mod pattern;
mod ts_ast;
mod types;
pub mod docs;
pub mod site;

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};

use config::LoadedConfig;
use generate::GenOptions;
use pattern::PathFilter;

#[derive(Debug, Parser)]
#[command(name = "solstub", version, about = "Generate LuaLS stubs from sol2 C++ registration code")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Generate .lua stubs directly from a plain C++ sol2 registration file.
    ///
    /// Point it at a project directory containing `solstub.yaml` and the
    /// config supplies the output, module name and include/exclude patterns,
    /// so the project path is the only argument you need.
    FromCpp {
        /// C++ source files, project directories or glob-like paths.
        ///
        /// A trailing `*.lua` path is read as OUTPUT, which keeps the
        /// historical `from-cpp src/host.cpp api.lua` form working.
        #[arg(required = true, num_args = 1..)]
        paths: Vec<PathBuf>,
        /// Destination .lua file. Defaults to `output:` in the config.
        #[arg(short = 'o', long = "output", value_name = "FILE")]
        output: Option<PathBuf>,
        /// Config file to use instead of auto-discovery.
        #[arg(long, value_name = "FILE")]
        config: Option<PathBuf>,
        /// Module name used in `---@meta <name>`.
        #[arg(long)]
        module: Option<String>,
        /// Do not emit runtime values (class tables, constants).
        #[arg(long)]
        types_only: bool,
        /// Override the generated header note.
        #[arg(long)]
        header_note: Option<String>,
        /// Additional include search directory (repeatable).
        #[arg(long = "include-dir", value_name = "DIR")]
        include_dirs: Vec<PathBuf>,
        /// Skip files matching this pattern (repeatable).
        #[arg(long = "exclude", value_name = "PATTERN")]
        excludes: Vec<String>,
        /// Print statistics instead of writing the output file.
        #[arg(long)]
        dry_run: bool,
        /// Write the generated stub to stdout instead of a file.
        #[arg(long)]
        stdout: bool,
        /// Print discovered source files, patterns and include roots.
        #[arg(long)]
        verbose: bool,
    },
    /// Validate C++ sources and show what solstub would generate.
    CheckCpp {
        /// C++ source files or project directories.
        #[arg(required = true, num_args = 1..)]
        input: Vec<PathBuf>,
        /// Config file to use instead of auto-discovery.
        #[arg(long, value_name = "FILE")]
        config: Option<PathBuf>,
        /// Additional include search directory (repeatable).
        #[arg(long = "include-dir", value_name = "DIR")]
        include_dirs: Vec<PathBuf>,
        /// Skip files matching this pattern (repeatable).
        #[arg(long = "exclude", value_name = "PATTERN")]
        excludes: Vec<String>,
        /// Print discovered source files, patterns and include roots.
        #[arg(long)]
        verbose: bool,
    },
    /// Build the documentation site into a directory (default: site).
    Docs {
        /// Output directory.
        #[arg(default_value = "site")]
        out: PathBuf,
    },
}

/// Everything the parser needs after CLI flags and the config are merged.
struct Inputs {
    filter: PathFilter,
    include_dirs: Vec<PathBuf>,
    /// Label used by the provenance header, e.g. "the project root".
    root_label: Option<String>,
}

/// Split a trailing `*.lua` positional from the inputs.
///
/// `from-cpp src/host.cpp api.lua` is the historical form and must keep
/// working, but a variadic input followed by an optional positional is
/// ambiguous for the argument parser. A C++ input never ends in `.lua`, so
/// the suffix is an unambiguous separator.
fn split_output(
    mut paths: Vec<PathBuf>,
    explicit: Option<PathBuf>,
) -> Result<(Vec<PathBuf>, Option<PathBuf>)> {
    if explicit.is_some() {
        return Ok((paths, explicit));
    }
    let trailing_lua = paths.len() > 1
        && paths.last().is_some_and(|path| {
            path.extension().and_then(|ext| ext.to_str()) == Some("lua")
        });
    if trailing_lua {
        let output = paths.pop();
        return Ok((paths, output));
    }
    Ok((paths, None))
}

/// Pick the config file: explicit `--config` wins, otherwise a directory
/// input that contains one is used. Plain file inputs never auto-discover.
fn load_config(explicit: Option<&Path>, inputs: &[PathBuf]) -> Result<Option<LoadedConfig>> {
    if let Some(path) = explicit {
        return LoadedConfig::load(path).map(Some);
    }
    for input in inputs {
        if !input.is_dir() {
            continue;
        }
        if let Some(found) = LoadedConfig::discover(input)? {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

/// Merge CLI flags with the config file into one discovery/parsing request.
fn resolve_inputs(
    config: Option<&LoadedConfig>,
    cli_include_dirs: &[PathBuf],
    cli_excludes: &[String],
) -> Result<Inputs> {
    let mut include_dirs: Vec<PathBuf> = Vec::new();
    let mut excludes: Vec<String> = Vec::new();
    let mut include: Vec<String> = Vec::new();
    let mut root: Option<PathBuf> = None;
    let mut root_label: Option<String> = None;

    if let Some(loaded) = config {
        include_dirs.extend(loaded.include_dirs());
        excludes.extend(loaded.config.exclude.iter().cloned());
        include.extend(loaded.config.include.iter().cloned());
        root = Some(loaded.root.clone());
        root_label = Some("the project root".to_owned());
    }
    include_dirs.extend(cli_include_dirs.iter().map(|d| paths::normalize(d)));
    excludes.extend(cli_excludes.iter().cloned());

    let filter = PathFilter::new(root, &include, &excludes)?;
    // Without a config the paths are relative to the working directory, and
    // the header should say so instead of implying a project root.
    let root_label = Some(root_label.unwrap_or_else(|| "the working directory".to_owned()));
    Ok(Inputs { filter, include_dirs, root_label })
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::FromCpp {
            paths, output, config, module, types_only, header_note,
            include_dirs, excludes, dry_run, stdout, verbose,
        } => {
            let (input, output) = split_output(paths, output)?;
            let loaded = load_config(config.as_deref(), &input)?;
            let request = resolve_inputs(loaded.as_ref(), &include_dirs, &excludes)?;
            if verbose {
                print_discovery(&input, &request, loaded.as_ref());
            }
            let output = match output {
                Some(path) => path,
                None => match loaded.as_ref().and_then(|c| c.output()) {
                    Some(path) => path,
                    None => bail!(
                        "no output file: pass OUTPUT, set `output:` in solstub.yaml, \
                         or run `solstub from-cpp <project-dir>`"
                    ),
                },
            };
            let (mut api, files) = cpp_parse::parse_cpp_files_detailed(
                &input, &request.include_dirs, &request.filter,
            )
            .with_context(|| format!("parsing inputs: {:?}", input))?;

            if let Some(name) = module.or_else(|| loaded.as_ref().and_then(|c| c.config.module.clone())) {
                api.module = name;
            }
            let mut opts = GenOptions {
                emit_values: !(types_only
                    || loaded.as_ref().and_then(|c| c.config.types_only).unwrap_or(false)),
                source_root: request.root_label.clone(),
                ..GenOptions::default()
            };
            if let Some(note) = header_note
                .or_else(|| loaded.as_ref().and_then(|c| c.config.header_note.clone()))
            {
                opts.header_note = note;
            }
            opts.sources = files.iter().map(|f| request.filter.relative(f)).collect();

            let lua = generate::generate(&api, &opts);
            if stdout {
                print!("{}", lua);
            } else if dry_run {
                print_summary(&api, &lua);
            } else {
                if let Some(parent) = output.parent() {
                    if !parent.as_os_str().is_empty() {
                        std::fs::create_dir_all(parent)
                            .with_context(|| format!("creating {}", parent.display()))?;
                    }
                }
                std::fs::write(&output, &lua)
                    .with_context(|| format!("writing {}", output.display()))?;
                println!("wrote {} ({} bytes, {} sources)", output.display(), lua.len(), files.len());
            }
        }
        Command::CheckCpp { input, config, include_dirs, excludes, verbose } => {
            let loaded = load_config(config.as_deref(), &input)?;
            let request = resolve_inputs(loaded.as_ref(), &include_dirs, &excludes)?;
            if verbose {
                print_discovery(&input, &request, loaded.as_ref());
            }
            let api = cpp_parse::parse_cpp_files_with(&input, &request.include_dirs, &request.filter)
                .with_context(|| format!("parsing inputs: {:?}", input))?;
            print_summary(&api, "");
        }
        Command::Docs { out } => {
            site::build(&out)?;
            println!("wrote documentation site to {}", out.display());
        }
    }
    Ok(())
}

fn print_discovery(inputs: &[PathBuf], request: &Inputs, loaded: Option<&LoadedConfig>) {
    match loaded {
        Some(config) => println!("config: {}", config.path.display()),
        None => println!("config: none"),
    }
    if let Some(root) = request.filter.root() {
        println!("project root: {}", root.display());
    }
    match cpp_parse::discover_cpp_files_with(inputs, &request.include_dirs, &request.filter) {
        Ok((files, roots)) => {
            println!("include roots:");
            for root in roots { println!("  {}", root.display()); }
            println!("source files:");
            for file in files { println!("  {}", request.filter.relative(&file)); }
        }
        Err(err) => println!("discovery failed: {}", err),
    }
}

fn print_summary(api: &model::Api, lua: &str) {
    println!("functions: {}", api.functions.len());
    println!("types: {}", api.types.len());
    println!("constants: {}", api.constants.len());
    if !lua.is_empty() {
        println!("generated bytes: {}", lua.len());
    }
}

#[cfg(test)]
mod cli_tests {
    use super::*;

    #[test]
    fn parse_from_cpp_flags() {
        let cli = Cli::try_parse_from([
            "solstub", "from-cpp", "src/a.cpp", "src/b.cpp", "out.lua",
            "--module", "demo", "--types-only", "--header-note", "NOTE",
            "--include-dir", "include", "--exclude", "vendor", "--dry-run",
            "--verbose",
        ]).unwrap();
        match cli.command {
            Command::FromCpp {
                paths, output, module, types_only, header_note, include_dirs,
                excludes, dry_run, verbose, ..
            } => {
                assert_eq!(paths.len(), 3);
                assert_eq!(output, None);
                assert_eq!(module.as_deref(), Some("demo"));
                assert!(types_only);
                assert_eq!(header_note.as_deref(), Some("NOTE"));
                assert_eq!(include_dirs, vec![PathBuf::from("include")]);
                assert_eq!(excludes, vec!["vendor".to_owned()]);
                assert!(dry_run);
                assert!(verbose);
            }
            _ => panic!("wrong command"),
        }
    }

    /// With a config the project path is the only argument needed.
    #[test]
    fn parse_from_cpp_project_only() {
        let cli = Cli::try_parse_from(["solstub", "from-cpp", "."]).unwrap();
        match cli.command {
            Command::FromCpp { paths, output, config, .. } => {
                assert_eq!(paths, vec![PathBuf::from(".")]);
                assert_eq!(output, None);
                assert_eq!(config, None);
            }
            _ => panic!("wrong command"),
        }
    }

    #[test]
    fn parse_explicit_config() {
        let cli = Cli::try_parse_from([
            "solstub", "from-cpp", ".", "--config", "solstub.yaml",
        ]).unwrap();
        match cli.command {
            Command::FromCpp { config, output, .. } => {
                assert_eq!(config, Some(PathBuf::from("solstub.yaml")));
                assert_eq!(output, None);
            }
            _ => panic!("wrong command"),
        }
    }

    #[test]
    fn parse_output_flag() {
        let cli = Cli::try_parse_from([
            "solstub", "from-cpp", ".", "-o", "api.lua",
        ]).unwrap();
        match cli.command {
            Command::FromCpp { paths, output, .. } => {
                assert_eq!(paths, vec![PathBuf::from(".")]);
                assert_eq!(output, Some(PathBuf::from("api.lua")));
            }
            _ => panic!("wrong command"),
        }
    }

    #[test]
    fn parse_check_cpp() {
        let cli = Cli::try_parse_from(["solstub", "check-cpp", "src/a.cpp"]).unwrap();
        assert!(matches!(cli.command, Command::CheckCpp { .. }));
    }

    #[test]
    fn parse_docs_default() {
        let cli = Cli::try_parse_from(["solstub", "docs"]).unwrap();
        match cli.command {
            Command::Docs { out } => assert_eq!(out, PathBuf::from("site")),
            _ => panic!("wrong command"),
        }
    }

    #[test]
    fn legacy_trailing_lua_is_the_output() {
        let (input, output) = split_output(
            vec![PathBuf::from("src/host.cpp"), PathBuf::from("api.lua")],
            None,
        ).unwrap();
        assert_eq!(input, vec![PathBuf::from("src/host.cpp")]);
        assert_eq!(output, Some(PathBuf::from("api.lua")));
    }

    #[test]
    fn project_only_has_no_output() {
        let (input, output) = split_output(vec![PathBuf::from(".")], None).unwrap();
        assert_eq!(input, vec![PathBuf::from(".")]);
        assert_eq!(output, None);
    }

    #[test]
    fn explicit_output_flag_wins() {
        let (input, output) = split_output(
            vec![PathBuf::from("src/host.cpp"), PathBuf::from("api.lua")],
            Some(PathBuf::from("chosen.lua")),
        ).unwrap();
        assert_eq!(input.len(), 2, "an explicit flag leaves the paths alone");
        assert_eq!(output, Some(PathBuf::from("chosen.lua")));
    }

    #[test]
    fn several_cpp_inputs_keep_every_path() {
        let (input, output) = split_output(
            vec![PathBuf::from("a.cpp"), PathBuf::from("b.cpp")],
            None,
        ).unwrap();
        assert_eq!(input.len(), 2);
        assert_eq!(output, None);
    }
}
