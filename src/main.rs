mod cpp_parse;
mod cpp_signature;
mod ts_ast;
mod generate;
mod model;
mod types;
pub mod docs;
pub mod site;

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use generate::GenOptions;

#[derive(Debug, Parser)]
#[command(name = "solstub", version, about = "Generate LuaLS stubs from a sol2 API dump")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Generate .lua stubs from a JSON API dump produced by the C++ bridge.
    Generate {
        /// JSON file emitted by solstub::describe().
        input: PathBuf,
        /// Destination .lua file.
        output: PathBuf,
        /// Module name used in `---@meta <name>`.
        #[arg(long)]
        module: Option<String>,
        /// Do not emit runtime values (class tables, constants).
        #[arg(long)]
        types_only: bool,
    },
    /// Generate .lua stubs directly from a plain C++ sol2 registration file.
    /// No solstub header, Options or describe() call is needed in the C++ file.
    FromCpp {
        /// C++ source files, directories or glob-like paths containing sol2 registrations.
        #[arg(required = true, num_args = 1..)]
        input: Vec<PathBuf>,
        /// Destination .lua file.
        output: PathBuf,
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
        /// Skip files whose path contains this substring (repeatable).
        #[arg(long = "exclude", value_name = "PATTERN")]
        excludes: Vec<String>,
        /// Print statistics instead of writing the output file.
        #[arg(long)]
        dry_run: bool,
        /// Write the generated stub to stdout instead of a file.
        #[arg(long)]
        stdout: bool,
        /// Print discovered source files and include roots.
        #[arg(long)]
        verbose: bool,
    },
    /// Validate C++ sources and show what solstub would generate.
    CheckCpp {
        /// C++ source files or directories.
        #[arg(required = true, num_args = 1..)]
        input: Vec<PathBuf>,
        /// Additional include search directory (repeatable).
        #[arg(long = "include-dir", value_name = "DIR")]
        include_dirs: Vec<PathBuf>,
        /// Skip files whose path contains this substring (repeatable).
        #[arg(long = "exclude", value_name = "PATTERN")]
        excludes: Vec<String>,
        /// Print discovered source files and include roots.
        #[arg(long)]
        verbose: bool,
    },
    /// Validate a JSON API dump without generating anything.
    Check {
        input: PathBuf,
    },
    /// Build the documentation site into a directory (default: site).
    Docs {
        /// Output directory.
        #[arg(default_value = "site")]
        out: PathBuf,
        /// Also run `cargo doc` into the `out/rustdoc` directory.
        #[arg(long)]
        rustdoc: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Generate { input, output, module, types_only } => {
            let text = std::fs::read_to_string(&input)
                .with_context(|| format!("reading {}", input.display()))?;
            let mut api = model::Api::from_json(&text)
                .with_context(|| format!("parsing {}", input.display()))?;
            if let Some(m) = module {
                api.module = m;
            }
            let opts = GenOptions {
                emit_values: !types_only,
                ..GenOptions::default()
            };
            let lua = generate::generate(&api, &opts);
            std::fs::write(&output, &lua)
                .with_context(|| format!("writing {}", output.display()))?;
            println!("wrote {} ({} bytes)", output.display(), lua.len());
        }
        Command::FromCpp {
            input, output, module, types_only, header_note, include_dirs,
            excludes, dry_run, stdout, verbose,
        } => {
            if verbose { print_discovery(&input, &include_dirs, &excludes); }
            let mut api = cpp_parse::parse_cpp_files_with(&input, &include_dirs, &excludes)
                .with_context(|| format!("parsing inputs: {:?}", input))?;
            if let Some(m) = module {
                api.module = m;
            }
            let mut opts = GenOptions {
                emit_values: !types_only,
                ..GenOptions::default()
            };
            if let Some(note) = header_note { opts.header_note = note; }
            let lua = generate::generate(&api, &opts);
            if stdout {
                print!("{}", lua);
            } else if dry_run {
                print_summary(&api, &lua);
            } else {
                std::fs::write(&output, &lua)
                    .with_context(|| format!("writing {}", output.display()))?;
                println!("wrote {} ({} bytes)", output.display(), lua.len());
            }
        }
        Command::CheckCpp { input, include_dirs, excludes, verbose } => {
            if verbose { print_discovery(&input, &include_dirs, &excludes); }
            let api = cpp_parse::parse_cpp_files_with(&input, &include_dirs, &excludes)
                .with_context(|| format!("parsing inputs: {:?}", input))?;
            print_summary(&api, "");
        }
        Command::Docs { out, rustdoc } => {
            site::build(&out)?;
            if rustdoc { site::build_rustdoc(&out)?; }
            println!("wrote documentation site to {}", out.display());
        }
        Command::Check { input } => {
            let text = std::fs::read_to_string(&input)
                .with_context(|| format!("reading {}", input.display()))?;
            let api = model::Api::from_json(&text)
                .with_context(|| format!("parsing {}", input.display()))?;
            println!(
                "ok: {} functions, {} types, {} constants",
                api.functions.len(),
                api.types.len(),
                api.constants.len()
            );
        }
    }
    Ok(())
}

fn print_discovery(inputs: &[PathBuf], include_dirs: &[PathBuf], excludes: &[String]) {
    match cpp_parse::discover_cpp_files_with(inputs, include_dirs, excludes) {
        Ok((files, roots)) => {
            println!("include roots:");
            for root in roots { println!("  {}", root.display()); }
            println!("source files:");
            for file in files { println!("  {}", file.display()); }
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
                input, module, types_only, header_note, include_dirs,
                excludes, dry_run, verbose, ..
            } => {
                assert_eq!(input.len(), 2);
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

    #[test]
    fn parse_check_cpp() {
        let cli = Cli::try_parse_from(["solstub", "check-cpp", "src/a.cpp"]).unwrap();
        assert!(matches!(cli.command, Command::CheckCpp { .. }));
    }

    #[test]
    fn parse_generate() {
        let cli = Cli::try_parse_from([
            "solstub", "generate", "api.json", "api.lua", "--module", "demo",
        ])
        .unwrap();
        match cli.command {
            Command::Generate { module, .. } => assert_eq!(module.as_deref(), Some("demo")),
            _ => panic!("wrong command"),
        }
    }
}
