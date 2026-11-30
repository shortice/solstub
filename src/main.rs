mod cpp_parse;
mod cpp_signature;
mod generate;
mod model;
mod types;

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
    },
    /// Validate a JSON API dump without generating anything.
    Check {
        input: PathBuf,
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
        Command::FromCpp { input, output, module, types_only } => {
            let mut api = cpp_parse::parse_cpp_files(&input)
                .with_context(|| format!("parsing inputs: {:?}", input))?;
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

#[cfg(test)]
mod cli_tests {
    use super::*;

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
